//! The icons (Hugeicons, MIT) from `assets/icons`, drawn the way each interface draws. They take
//! the colour of the text around them unless given one. The few that matter most (play, next,
//! waiting) are not icons at all: every interface has its own in `scenes/signs.wgsl`.

use super::fade::{still, Fade};
use super::scene::{scene, waits, Kind};
use crate::face::{self, Face};
use iced::advanced::layout::{self, Layout};
use iced::advanced::svg::{Handle, Renderer as _, Svg};
use iced::advanced::widget::{tree, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Shell};
use iced::{window, Color, Element, Event, Length, Radians, Rectangle, Renderer, Size};
use std::cell::RefCell;
use std::collections::HashMap;
use std::time::{Duration, Instant};

const MORPH: f32 = 0.3;
const TURN: Duration = Duration::from_millis(300);

include!(concat!(env!("OUT_DIR"), "/icons.rs"));

/// The icon in the hand of the interface that is worn. Each is drawn once, when it is first seen.
fn handle(name: &str) -> Option<Handle> {
    thread_local! {
        static DRAWN: RefCell<HashMap<(Face, &'static str), Handle>> = RefCell::default();
    }
    let (name, plain) = ICONS.iter().find(|(n, _)| *n == name)?;
    let face = face::now();
    DRAWN.with_borrow_mut(|all| {
        let draw = || Handle::from_memory(super::hand::drawn(face, name, plain));
        Some(all.entry((face, name)).or_insert_with(draw).clone())
    })
}

#[derive(Debug, Clone, PartialEq)]
enum Shape {
    /// Play, or pause if it is true. One shape that turns into the other.
    Play(bool),
    /// A sign by its number in the shader.
    Sign(u8),
    Drawn(String),
}
const WAIT: u8 = 3;
const SOUNDS: u8 = 4;

impl Shape {
    fn of(name: &str) -> Shape {
        match name {
            "play" | "pause" => Shape::Play(name == "pause"),
            "next" => Shape::Sign(1),
            "previous" => Shape::Sign(2),
            "loading" => Shape::Sign(WAIT),
            "sounds" => Shape::Sign(SOUNDS),
            n => Shape::Drawn(n.into()),
        }
    }
    /// The same sign with another detail, like a speaker with and without its sound.
    fn kin(&self, other: &Shape) -> bool {
        let (Shape::Drawn(a), Shape::Drawn(b)) = (self, other) else { return false };
        let more = |a: &str, b: &str| a.strip_prefix(b).is_some_and(|x| x.starts_with('-'));
        more(a, b) || more(b, a)
    }
}

pub struct Icon {
    shape: Shape,
    handle: Option<Handle>,
    size: f32,
    color: Option<Color>,
    live: bool,
}

pub fn icon(name: &str, size: f32) -> Icon {
    let shape = Shape::of(name);
    let handle = if matches!(shape, Shape::Drawn(_)) { handle(name) } else { None };
    let live = shape == Shape::Sign(WAIT);
    Icon { shape, handle, size, color: None, live }
}

impl Icon {
    pub fn color(mut self, c: Color) -> Self {
        self.color = Some(c);
        self
    }
    /// Moves with the sound.
    pub fn live(mut self, on: bool) -> Self {
        self.live = on;
        self
    }
}

/// When the icon changes, the old one turns away and the new one turns in. If only a detail is
/// different it stays where it is and the detail fades.
struct State {
    now: (Shape, Option<Handle>),
    was: Option<(Shape, Option<Handle>)>,
    since: Option<Instant>,
    t: f32,
    /// From play to pause.
    turned: Fade,
}

impl<Message, Theme> Widget<Message, Theme, Renderer> for Icon {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State {
            now: (self.shape.clone(), self.handle.clone()),
            was: None,
            since: None,
            t: 1.0,
            turned: Fade::resting(self.shape == Shape::Play(true)),
        })
    }
    fn diff(&self, tree: &mut Tree) {
        let s = tree.state.downcast_mut::<State>();
        let new = (self.shape.clone(), self.handle.clone());
        if s.now.0 == new.0 {
            // Another interface draws it differently, but it is still the same icon.
            s.now = new;
            return;
        }
        let both = matches!((&s.now.0, &new.0), (Shape::Play(_), Shape::Play(_)));
        let was = std::mem::replace(&mut s.now, new);
        if !both {
            s.turned = Fade::resting(self.shape == Shape::Play(true));
            (s.was, s.since) = (Some(was), None);
            s.t = if still() { 1.0 } else { 0.0 };
        }
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(self.size), Length::Fixed(self.size))
    }
    fn layout(&mut self, _: &mut Tree, _: &Renderer, _: &layout::Limits) -> layout::Node {
        layout::Node::new(Size::new(self.size, self.size))
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        _: mouse::Cursor,
        _: &Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let Event::Window(window::Event::RedrawRequested(now)) = event else { return };
        let s = tree.state.downcast_mut::<State>();
        let seen = layout.bounds().intersects(viewport);
        if s.t < 1.0 {
            let since = *s.since.get_or_insert(*now);
            s.t = (now.saturating_duration_since(since).as_secs_f32() / MORPH).min(1.0);
            if s.t >= 1.0 || !seen {
                (s.t, s.was) = (1.0, None);
            }
            shell.request_redraw();
        }
        let turns = s.turned.step(self.shape == Shape::Play(true), *now, TURN);
        let sign = !matches!(self.shape, Shape::Drawn(_));
        if turns || sign && seen && waits(Kind::Sign) {
            shell.request_redraw();
        }
        if self.live && seen && !still() {
            if self.shape == Shape::Sign(WAIT) {
                shell.request_redraw();
            } else if let Some(a) = crate::ui::viz::beat(true, event) {
                shell.request_redraw_at(a.into_inner().1);
            }
        }
    }
    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        _theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let color = super::hover::chosen(self.color.unwrap_or(style.text_color));
        let b = layout.bounds();
        if !b.intersects(viewport) {
            return;
        }
        let s = tree.state.downcast_ref::<State>();
        let kin = s.was.as_ref().is_some_and(|w| w.0.kin(&s.now.0));
        let mut one = |(shape, handle): &(Shape, Option<Handle>), k: f32, turn: f32| {
            // Between two pixels a thin line can disappear, so use whole ones.
            let mut size =
                if k < 1.0 && !kin { (b.width * (0.5 + 0.5 * k)).round() } else { b.width };
            if face::now() == Face::Arcade && matches!(shape, Shape::Drawn(_)) {
                // Squares are only sharp if each has the same whole number of pixels.
                let n = super::hand::SQUARES;
                size = ((b.width + 6.0) / n).floor().max(1.0) * n;
            }
            let gap = (b.width - size) / 2.0;
            let at = Rectangle {
                x: (b.x + gap).round(),
                y: (b.y + gap).round(),
                width: size,
                height: size,
            };
            let number = match shape {
                Shape::Play(_) => 0,
                Shape::Sign(n) => *n,
                Shape::Drawn(_) => {
                    let Some(handle) = handle.clone() else { return };
                    let (color, rotation) = (Some(color), Radians(turn));
                    let svg = Svg { handle, color, rotation, opacity: k };
                    return renderer.draw_svg(svg, at, *viewport);
                }
            };
            let p = [number as f32, s.turned.at, face::now() as u8 as f32];
            let ink = Color { a: color.a * k, ..color };
            scene(Kind::Sign, &p, &[ink]).live(self.live && !still()).paint(renderer, at);
        };
        let turn = match face::now() {
            Face::Arcade | Face::Minimal | Face::Magazine | Face::Metro => 0.0,
            _ => 1.2,
        };
        if let Some(was) = s.was.as_ref().filter(|_| kin && s.t < 1.0) {
            // Together they stay as bright as one.
            let (new, old) = (s.t * std::f32::consts::FRAC_PI_2).sin_cos();
            one(was, old, 0.0);
            one(&s.now, new, 0.0);
        } else if s.t < 0.4 {
            if let Some(was) = &s.was {
                let k = 1.0 - s.t / 0.4;
                one(was, k, turn * (1.0 - k));
            }
        } else {
            let k = 1.0 - (1.0 - (s.t - 0.4) / 0.6).powi(3);
            one(&s.now, k, -turn * (1.0 - k));
        }
    }
}

impl<'a, Message: 'a, Theme: 'a> From<Icon> for Element<'a, Message, Theme, Renderer> {
    fn from(i: Icon) -> Self {
        Element::new(i)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_a_detail_changes_between_kin() {
        let kin = |a, b| super::Shape::of(a).kin(&super::Shape::of(b));
        assert!(kin("volume", "volume-mute") && kin("repeat-one", "repeat"));
        assert!(!kin("heart", "download") && !kin("volume", "volume"));
    }
    #[test]
    fn every_icon_the_ui_names_exists() {
        for n in [
            "play",
            "pause",
            "next",
            "previous",
            "shuffle",
            "repeat",
            "repeat-one",
            "undo",
            "queue",
            "mic",
            "volume",
            "volume-mute",
            "heart",
            "download",
            "search",
            "home",
            "radio",
            "library",
            "settings",
            "spotify",
            "soundcloud",
            "tidal",
            "youtube-music",
            "sidebar",
            "panel",
            "sound",
            "expand",
            "account",
            "group",
            "discord",
            "dashboard",
            "minimize",
            "infinity",
            "close",
            "add",
        ] {
            let drawn = !matches!(super::Shape::of(n), super::Shape::Drawn(_));
            assert!(drawn || super::handle(n).is_some(), "missing icon {n}");
        }
    }
}

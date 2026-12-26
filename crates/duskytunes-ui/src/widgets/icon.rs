//! The icons (Hugeicons, MIT) from `assets/icons`. They take the colour of the text around them
//! unless given one.

use super::fade::still;
use crate::face::{self, Face};
use iced::advanced::layout::{self, Layout};
use iced::advanced::svg::{self, Handle, Svg};
use iced::advanced::widget::{tree, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Shell};
use iced::{window, Color, Element, Event, Length, Radians, Rectangle, Size};
use std::collections::HashMap;
use std::sync::OnceLock;
use std::time::Instant;

const MORPH: f32 = 0.3;

include!(concat!(env!("OUT_DIR"), "/icons.rs"));

fn handles() -> &'static HashMap<&'static str, Handle> {
    static H: OnceLock<HashMap<&'static str, Handle>> = OnceLock::new();
    H.get_or_init(|| ICONS.iter().map(|(n, b)| (*n, Handle::from_memory(*b))).collect())
}

pub struct Icon {
    handle: Option<Handle>,
    size: f32,
    color: Option<Color>,
}

pub fn icon(name: &str, size: f32) -> Icon {
    Icon { handle: handles().get(name).cloned(), size, color: None }
}

impl Icon {
    pub fn color(mut self, c: Color) -> Self {
        self.color = Some(c);
        self
    }
}

/// When the icon changes, like play to pause, the old one turns away and the new one turns in.
#[derive(Default)]
struct State {
    now: Option<Handle>,
    was: Option<Handle>,
    since: Option<Instant>,
    t: f32,
}

impl<Message, Theme, R: svg::Renderer> Widget<Message, Theme, R> for Icon {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State { now: self.handle.clone(), t: 1.0, ..State::default() })
    }
    fn diff(&self, tree: &mut Tree) {
        let s = tree.state.downcast_mut::<State>();
        if s.now.as_ref().map(Handle::id) != self.handle.as_ref().map(Handle::id) {
            let was = std::mem::replace(&mut s.now, self.handle.clone());
            (s.was, s.since) = (was, None);
            s.t = if still() { 1.0 } else { 0.0 };
        }
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(self.size), Length::Fixed(self.size))
    }
    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &R,
        _limits: &layout::Limits,
    ) -> layout::Node {
        layout::Node::new(Size::new(self.size, self.size))
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        _: mouse::Cursor,
        _: &R,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let Event::Window(window::Event::RedrawRequested(now)) = event else { return };
        let s = tree.state.downcast_mut::<State>();
        if s.t < 1.0 {
            let since = *s.since.get_or_insert(*now);
            s.t = (now.saturating_duration_since(since).as_secs_f32() / MORPH).min(1.0);
            if s.t >= 1.0 || !layout.bounds().intersects(viewport) {
                (s.t, s.was) = (1.0, None);
            }
            shell.request_redraw();
        }
    }
    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut R,
        _theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let color = Some(self.color.unwrap_or(style.text_color));
        let b = layout.bounds();
        let mut one = |h: &Handle, k: f32, turn: f32| {
            // Between two pixels a thin line can disappear, so use whole ones.
            let size = if k < 1.0 { (b.width * (0.5 + 0.5 * k)).round() } else { b.width };
            let gap = (b.width - size) / 2.0;
            let at = Rectangle {
                x: (b.x + gap).round(),
                y: (b.y + gap).round(),
                width: size,
                height: size,
            };
            let svg = Svg { handle: h.clone(), color, rotation: Radians(turn), opacity: k };
            renderer.draw_svg(svg, at, *viewport);
        };
        let s = tree.state.downcast_ref::<State>();
        let turn = match face::now() {
            Face::Arcade | Face::Minimal | Face::Magazine => 0.0,
            _ => 1.2,
        };
        if s.t < 0.4 {
            if let Some(h) = &s.was {
                let k = 1.0 - s.t / 0.4;
                one(h, k, turn * (1.0 - k));
            }
        } else if let Some(h) = &self.handle {
            let k = 1.0 - (1.0 - (s.t - 0.4) / 0.6).powi(3);
            one(h, k, -turn * (1.0 - k));
        }
    }
}

impl<'a, Message: 'a, Theme: 'a, R: svg::Renderer + 'a> From<Icon>
    for Element<'a, Message, Theme, R>
{
    fn from(i: Icon) -> Self {
        Element::new(i)
    }
}

#[cfg(test)]
mod tests {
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
            assert!(super::handles().contains_key(n), "missing icon {n}");
        }
    }
}

//! iced's button, but it moves smoothly from one look to the next.

use super::fade::{along, still, Fade, QUICK};
use super::scene::{scene, waits, Kind};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Operation, Tree, Widget};
use iced::advanced::{mouse, overlay, renderer, Clipboard, Renderer as _, Shell};
use iced::border::Radius;
use iced::widget::button::{Status, Style};
use iced::{
    window, Background, Border, Color, Element, Event, Length, Padding, Rectangle, Renderer, Size,
    Theme, Transformation, Vector,
};
use std::time::{Duration, Instant};

const SHAPE: Duration = Duration::from_millis(300);

type Looks<'a> = Box<dyn Fn(&Theme, Status) -> Style + 'a>;

pub struct Button<'a, M> {
    content: Element<'a, M>,
    on_press: Option<M>,
    width: Length,
    height: Length,
    padding: Padding,
    style: Looks<'a>,
    quiet: bool,
    grounded: bool,
    seal: Option<Seal>,
}

/// The round (or not so round) button behind play. Every interface has its own shape for it.
#[derive(Debug, Clone, Copy)]
pub struct Seal {
    /// The ground, the line around it, the sign on it, and the ground while music plays.
    pub inks: [Color; 4],
    pub playing: bool,
}
/// The picture is larger than the button, for whatever stands out of it.
const SEAL: f32 = 24.0 / 19.2;

pub fn button<'a, M>(content: impl Into<Element<'a, M>>) -> Button<'a, M> {
    let content = content.into();
    let size = content.as_widget().size_hint();
    Button {
        content,
        on_press: None,
        width: size.width.fluid(),
        height: size.height.fluid(),
        padding: Padding::ZERO,
        style: Box::new(|_, _| Style::default()),
        quiet: false,
        grounded: false,
        seal: None,
    }
}

impl<'a, M> Button<'a, M> {
    pub fn width(mut self, w: impl Into<Length>) -> Self {
        self.width = w.into();
        self
    }
    pub fn height(mut self, h: impl Into<Length>) -> Self {
        self.height = h.into();
        self
    }
    pub fn padding(mut self, p: impl Into<Padding>) -> Self {
        self.padding = p.into();
        self
    }
    pub fn on_press(mut self, m: M) -> Self {
        self.on_press = Some(m);
        self
    }
    pub fn on_press_maybe(mut self, m: Option<M>) -> Self {
        self.on_press = m;
        self
    }
    pub fn seal(mut self, s: Seal) -> Self {
        self.seal = Some(s);
        self
    }
    /// No click effect, what is inside has its own.
    pub fn quiet(mut self, on: bool) -> Self {
        self.quiet = on;
        self
    }
    /// It lies on something solid, so a highlight behind it does not colour its words.
    pub fn grounded(mut self) -> Self {
        self.grounded = true;
        self
    }
    pub fn style(mut self, f: impl Fn(&Theme, Status) -> Style + 'a) -> Self {
        self.style = Box::new(f);
        self
    }
}

#[derive(Default)]
struct State {
    pressed: bool,
    status: Option<Status>,
    goal: Option<Style>,
    from: Style,
    since: Option<Instant>,
    shown: Style,
    give: Fade,
    near: Fade,
    plays: Fade,
}

const GIVE: f32 = 0.07;
const SOFT: Duration = Duration::from_millis(170);

fn blend(a: Color, b: Color, t: f32) -> Color {
    crate::theme::mix(a, b, t)
}

fn fill(a: Option<Background>, b: Option<Background>, t: f32) -> Option<Background> {
    let clear = |c: Color| Color { a: 0.0, ..c };
    match (a, b) {
        (Some(Background::Color(a)), Some(Background::Color(b))) => Some(blend(a, b, t).into()),
        (Some(Background::Color(a)), None) => Some(blend(a, clear(a), t).into()),
        (None, Some(Background::Color(b))) => Some(blend(clear(b), b, t).into()),
        (_, b) => b,
    }
}

fn corners(a: Radius, b: Radius, t: f32) -> Radius {
    let part = |a: f32, b: f32| {
        let plain = |c: f32| (0.0..1.0e4).contains(&c);
        if plain(a) && plain(b) {
            a + (b - a) * t
        } else {
            b
        }
    };
    Radius {
        top_left: part(a.top_left, b.top_left),
        top_right: part(a.top_right, b.top_right),
        bottom_right: part(a.bottom_right, b.bottom_right),
        bottom_left: part(a.bottom_left, b.bottom_left),
    }
}

fn between(a: &Style, b: &Style, t: f32) -> Style {
    let line = |s: &Style| if s.border.width > 0.0 { s.border.color } else { Color::TRANSPARENT };
    let width = if t < 1.0 { a.border.width.max(b.border.width) } else { b.border.width };
    Style {
        background: fill(a.background, b.background, t),
        text_color: blend(a.text_color, b.text_color, t),
        border: Border {
            color: blend(line(a), line(b), t),
            width,
            radius: corners(a.border.radius, b.border.radius, t),
        },
        shadow: b.shadow,
        snap: b.snap,
    }
}

impl State {
    fn step(&mut self, goal: Style, now: Instant) -> bool {
        match self.goal {
            None => {
                (self.goal, self.shown) = (Some(goal), goal);
                return false;
            }
            Some(g) if g != goal => {
                (self.from, self.goal, self.since) = (self.shown, Some(goal), Some(now));
            }
            _ => {}
        }
        let Some(since) = self.since else { return false };
        let shape = self.from.border.radius != goal.border.radius;
        let t = along(since, now, if shape { SHAPE } else { QUICK });
        self.shown = if t < 1.0 { between(&self.from, &goal, t) } else { goal };
        if t >= 1.0 {
            self.since = None;
        }
        self.since.is_some()
    }
}

impl<M> Button<'_, M> {
    /// The sun turns by itself, and light runs over the gold.
    fn turns(&self) -> bool {
        use crate::face::Face;
        let alive =
            matches!(crate::face::now(), Face::Cosmos | Face::Deco | Face::Cinema | Face::Chrono);
        alive && self.seal.is_some_and(|s| s.playing) && !still()
    }
}

impl<M: Clone> Widget<M, Theme, Renderer> for Button<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        let plays = Fade::resting(self.seal.is_some_and(|s| s.playing));
        tree::State::new(State { plays, ..State::default() })
    }
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }
    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }
    fn size(&self) -> Size<Length> {
        Size::new(self.width, self.height)
    }
    fn layout(&mut self, tree: &mut Tree, r: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::padded(limits, self.width, self.height, self.padding, |limits| {
            self.content.as_widget_mut().layout(&mut tree.children[0], r, limits)
        })
    }
    fn operate(&mut self, tree: &mut Tree, l: Layout<'_>, r: &Renderer, op: &mut dyn Operation) {
        op.container(None, l.bounds());
        op.traverse(&mut |op| {
            if let Some(inner) = l.children().next() {
                self.content.as_widget_mut().operate(&mut tree.children[0], inner, r, op);
            }
        });
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        r: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        if let Some(inner) = layout.children().next() {
            self.content.as_widget_mut().update(
                &mut tree.children[0],
                event,
                inner,
                cursor,
                r,
                clipboard,
                shell,
                viewport,
            );
        }
        if shell.is_event_captured() {
            return;
        }
        let state = tree.state.downcast_mut::<State>();
        let over = cursor.is_over(layout.bounds());
        if let (Event::Mouse(ev), Some(msg)) = (event, &self.on_press) {
            match ev {
                mouse::Event::ButtonPressed(mouse::Button::Left) if over => {
                    state.pressed = true;
                    super::anchor::note(cursor.position(), layout.bounds());
                    if self.quiet {
                        super::tap::hush();
                    } else if let Some(at) = cursor.position() {
                        let round = state.shown.border.radius.top_left.max(0.0);
                        super::tap::tapped(at, layout.bounds(), round);
                    }
                    shell.capture_event();
                }
                mouse::Event::ButtonReleased(mouse::Button::Left) if state.pressed => {
                    state.pressed = false;
                    if over {
                        shell.publish(msg.clone());
                    }
                    shell.capture_event();
                }
                _ => {}
            }
        }
        let status = match () {
            () if self.on_press.is_none() => Status::Disabled,
            () if over && state.pressed => Status::Pressed,
            () if over => Status::Hovered,
            () => Status::Active,
        };
        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            state.status = Some(status);
            // iced's own theme colours are not used, styles bring theirs from our skin.
            let goal = (self.style)(&Theme::Dark, status);
            let gives = state.give.step(status == Status::Pressed, *now, SOFT);
            let mut moves = state.step(goal, *now) || gives;
            if let Some(seal) = self.seal {
                let near = matches!(status, Status::Hovered | Status::Pressed);
                moves |= state.near.step(near, *now, SOFT);
                moves |= state.plays.step(seal.playing, *now, SHAPE);
                moves |= waits(Kind::Sign);
            }
            if layout.bounds().intersects(viewport) {
                if moves {
                    shell.request_redraw();
                } else if self.turns() {
                    if let Some(a) = crate::ui::viz::beat(true, event) {
                        shell.request_redraw_at(a.into_inner().1);
                    }
                }
            }
        } else if state.status.is_some_and(|s| s != status) {
            shell.request_redraw();
        }
    }
    fn draw(
        &self,
        tree: &Tree,
        r: &mut Renderer,
        theme: &Theme,
        _: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_ref::<State>();
        let s = match state.goal {
            Some(_) => state.shown,
            None => (self.style)(theme, state.status.unwrap_or(Status::Active)),
        };
        // Something that stands out is pushed in, and what is on it goes along.
        let pushed = s.border.radius.top_left == crate::face::RAISED
            && s.border.width > 0.0
            && state.status == Some(Status::Pressed);
        let mut s = s;
        if pushed {
            s.border.radius = crate::face::SUNK.into();
        }
        let opaque =
            self.grounded || matches!(s.background, Some(Background::Color(c)) if c.a > 0.6);
        let desktop = crate::face::now() == crate::face::Face::Desktop;
        let face = |r: &mut Renderer| {
            if let Some(seal) = &self.seal {
                let b = layout.bounds();
                let b = b.expand(b.width * (SEAL - 1.0) / 2.0);
                let b = Rectangle { x: b.x.round(), y: b.y.round(), ..b };
                let face = crate::face::now() as u8 as f32;
                let p = [5.0, state.plays.at, face, state.near.at, state.give.at];
                scene(Kind::Sign, &p, &seal.inks).live(self.turns()).paint(r, b);
            }
            if s.background.is_some() || s.border.width > 0.0 || s.shadow.color.a > 0.0 {
                r.fill_quad(
                    renderer::Quad {
                        bounds: layout.bounds(),
                        border: s.border,
                        shadow: s.shadow,
                        snap: s.snap,
                    },
                    s.background.unwrap_or(Background::Color(Color::TRANSPARENT)),
                );
            }
            if let Some(inner) = layout.children().next() {
                let style = renderer::Style { text_color: s.text_color };
                let c = self.content.as_widget();
                let mut draw = |r: &mut Renderer| {
                    c.draw(&tree.children[0], r, theme, &style, inner, cursor, viewport);
                };
                let mut moved = |r: &mut Renderer| match pushed {
                    true => r.with_translation(Vector::new(1.0, 1.0), &mut draw),
                    false => draw(r),
                };
                // On a row that is selected or lit it keeps its own colours.
                match opaque {
                    true if desktop => super::hover::lit(0.0, || moved(r)),
                    true => iced_wgpu::shining::unlit(|| moved(r)),
                    false => moved(r),
                }
            }
        };
        let k = state.give.at;
        if k <= 0.0 {
            return face(r);
        }
        // Long rows shrink by a few pixels when pressed, not by a percentage.
        let (b, most) = (layout.bounds(), 7.0);
        let size = 1.0 - k * GIVE.min(most / b.width.max(1.0));
        let c = b.center();
        let to = Transformation::translate(c.x, c.y)
            * Transformation::scale(size)
            * Transformation::translate(-c.x, -c.y);
        r.with_transformation(to, face);
    }
    fn mouse_interaction(
        &self,
        _: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _: &Rectangle,
        _: &Renderer,
    ) -> mouse::Interaction {
        if self.on_press.is_some() && cursor.is_over(layout.bounds()) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }
    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        r: &Renderer,
        viewport: &Rectangle,
        t: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        let inner = layout.children().next()?;
        self.content.as_widget_mut().overlay(&mut tree.children[0], inner, r, viewport, t)
    }
}

impl<'a, M: Clone + 'a> From<Button<'a, M>> for Element<'a, M> {
    fn from(b: Button<'a, M>) -> Self {
        Element::new(b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    #[test]
    fn a_new_look_is_reached_and_then_no_more_frames_are_asked_for() {
        let (red, clear) = (Color::from_rgb(1.0, 0.0, 0.0), Style::default());
        let hot = Style { background: Some(red.into()), ..clear };
        let (t, mut s) = (Instant::now(), State::default());
        assert!(!s.step(clear, t), "the first look is simply there");
        assert!(s.step(hot, t) && s.step(hot, t + Duration::from_millis(30)));
        let Some(Background::Color(c)) = s.shown.background else { panic!() };
        assert!(c.r == 1.0 && c.a > 0.0 && c.a < 1.0, "fades in without a grey step: {c:?}");
        assert!(!s.step(hot, t + QUICK));
        assert_eq!(s.shown, hot);
        assert!(!s.step(hot, t + QUICK * 2));
    }
}

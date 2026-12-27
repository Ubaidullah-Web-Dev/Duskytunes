//! A window on the desktop: a grey frame with light and dark edges, a bar with its name and up to
//! three keys, and what is in it. The first key rolls it up until only the bar is left.

use super::fade::{Fade, QUICK};
use crate::app::Message;
use crate::face::{RAISED, SUNK};
use crate::theme::{luma, mix};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Operation, Tree, Widget};
use iced::advanced::{mouse, overlay, renderer, Clipboard, Renderer as _, Shell};
use iced::{
    gradient, window, Background, Border, Color, Element, Event, Length, Point, Radians, Rectangle,
    Renderer, Size, Theme, Vector,
};
use std::time::Duration;

/// How thick the frame is, and how high the bar with the name.
pub const EDGE: f32 = 6.0;
pub const BAR: f32 = 34.0;
const KEY: Size = Size::new(27.0, 24.0);
const ROLL: Duration = Duration::from_millis(260);

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Sign {
    Low,
    Large,
    Small,
    Cross,
}

#[derive(Debug, Clone, Copy)]
pub struct Inks {
    pub face: Color,
    pub ink: Color,
    /// The two ends of the bar.
    pub bar: [Color; 2],
}

pub struct Pane<'a> {
    parts: [Element<'a, Message>; 2],
    size: (Length, Length),
    inks: Inks,
    /// Without a message the key rolls the window up.
    keys: Vec<(Sign, Option<Message>)>,
}

pub fn pane<'a>(
    name: impl Into<Element<'a, Message>>,
    body: impl Into<Element<'a, Message>>,
    size: (impl Into<Length>, impl Into<Length>),
    inks: Inks,
) -> Pane<'a> {
    let size = (size.0.into(), size.1.into());
    Pane { parts: [name.into(), body.into()], size, inks, keys: Vec::new() }
}
impl Pane<'_> {
    pub fn key(mut self, s: Sign, m: Option<Message>) -> Self {
        self.keys.push((s, m));
        self
    }
    fn place(&self, b: Rectangle, i: usize) -> Rectangle {
        let n = (self.keys.len() - i) as f32;
        let x = b.x + b.width - EDGE - 5.0 - n * KEY.width - (n - 1.0) * 5.0;
        let y = b.y + EDGE + (BAR - KEY.height) / 2.0;
        Rectangle::new(Point::new(x.round(), y.round()), KEY)
    }
}

struct State {
    open: bool,
    roll: Fade,
    hot: Fade,
    over: Option<usize>,
    inside: bool,
    held: Option<usize>,
}

fn quad(r: &mut Renderer, bounds: Rectangle, c: impl Into<Background>, border: Border) {
    r.fill_quad(renderer::Quad { bounds, border, ..renderer::Quad::default() }, c.into());
}

fn sign(r: &mut Renderer, k: Rectangle, s: Sign, c: Color) {
    let mut dot = |x: f32, y: f32, w: f32, h: f32| {
        let bounds = Rectangle { x: k.x + x, y: k.y + y, width: w, height: h };
        quad(r, bounds, c, Border::default());
    };
    match s {
        Sign::Low => dot(8.0, 15.0, 8.0, 2.0),
        Sign::Large => {
            dot(8.0, 6.0, 11.0, 2.0);
            dot(8.0, 16.0, 11.0, 1.0);
            dot(8.0, 6.0, 1.0, 11.0);
            dot(18.0, 6.0, 1.0, 11.0);
        }
        // Two windows, one behind the other.
        Sign::Small => {
            for (x, y) in [(11.0, 5.0), (7.0, 10.0)] {
                dot(x, y, 9.0, 2.0);
                dot(x, y + 6.0, 9.0, 1.0);
                dot(x, y, 1.0, 7.0);
                dot(x + 8.0, y, 1.0, 7.0);
            }
        }
        Sign::Cross => {
            for i in 0..9 {
                let i = i as f32;
                dot(8.0 + i, 7.0 + i, 2.0, 1.0);
                dot(16.0 - i, 7.0 + i, 2.0, 1.0);
            }
        }
    }
}

impl Widget<Message, Theme, Renderer> for Pane<'_> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State {
            open: true,
            roll: Fade::resting(true),
            hot: Fade::default(),
            over: None,
            inside: false,
            held: None,
        })
    }
    fn children(&self) -> Vec<Tree> {
        self.parts.iter().map(Tree::new).collect()
    }
    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.parts);
    }
    fn size(&self) -> Size<Length> {
        Size::new(self.size.0, self.size.1)
    }
    fn layout(&mut self, tree: &mut Tree, r: &Renderer, limits: &layout::Limits) -> layout::Node {
        let k = tree.state.downcast_ref::<State>().roll.at;
        let limits = limits.width(self.size.0).height(self.size.1);
        let full = limits.max();
        let w = match self.size.0 {
            Length::Fixed(w) => w.min(full.width),
            _ => full.width,
        };
        let room = (w - 2.0 * EDGE).max(0.0);
        let keys = self.keys.len() as f32 * (KEY.width + 5.0) + 14.0;
        let bar = layout::Limits::new(Size::ZERO, Size::new((room - keys).max(0.0), BAR));
        let name = self.parts[0].as_widget_mut().layout(&mut tree.children[0], r, &bar);
        let down = (BAR - name.size().height) / 2.0;
        let name = name.move_to(Point::new(EDGE + 8.0, EDGE + down));
        let above = 2.0 * EDGE + BAR;
        let shrinks = matches!(self.size.1, Length::Shrink);
        let tall = if shrinks { f32::INFINITY } else { (full.height - above).max(0.0) };
        let least = if shrinks { 0.0 } else { tall };
        let body = layout::Limits::new(Size::new(room, least), Size::new(room, tall));
        let body = self.parts[1].as_widget_mut().layout(&mut tree.children[1], r, &body);
        let h = body.size().height;
        let body = body.move_to(Point::new(EDGE, EDGE + BAR));
        layout::Node::with_children(Size::new(w, above + h * k), vec![name, body])
    }
    fn operate(&mut self, tree: &mut Tree, l: Layout<'_>, r: &Renderer, op: &mut dyn Operation) {
        op.container(None, l.bounds());
        op.traverse(&mut |op| {
            for ((p, t), l) in self.parts.iter_mut().zip(&mut tree.children).zip(l.children()) {
                p.as_widget_mut().operate(t, l, r, op);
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
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let b = layout.bounds();
        let at = cursor.position_over(b).filter(|p| viewport.contains(*p));
        let over = at.and_then(|p| (0..self.keys.len()).find(|i| self.place(b, *i).contains(p)));
        let s = tree.state.downcast_mut::<State>();
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if over.is_some() => {
                s.held = over;
                super::anchor::note(at, over.map_or(b, |i| self.place(b, i)));
                shell.capture_event();
                shell.request_redraw();
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if s.held.is_some() => {
                let i = s.held.take().filter(|i| over == Some(*i));
                match i.map(|i| &self.keys[i].1) {
                    Some(Some(m)) => shell.publish(m.clone()),
                    Some(None) => s.open = !s.open,
                    None => {}
                }
                shell.capture_event();
                shell.request_redraw();
            }
            Event::Window(window::Event::RedrawRequested(now)) => {
                (s.over, s.inside) = (over, at.is_some());
                let was = s.roll.at;
                let mut more = s.roll.step(s.open, *now, ROLL);
                if s.roll.at != was {
                    shell.invalidate_layout();
                }
                more |= s.hot.step(s.inside, *now, QUICK);
                if more {
                    shell.request_redraw();
                }
            }
            _ if over != s.over || at.is_some() != s.inside => shell.request_redraw(),
            _ => {}
        }
        // What is rolled up hears nothing.
        let shut = s.roll.at < 0.5;
        let kids = self.parts.iter_mut().zip(&mut tree.children).zip(layout.children());
        for (i, ((p, t), l)) in kids.enumerate() {
            if i == 1 && shut && !matches!(event, Event::Window(_)) {
                continue;
            }
            let w = p.as_widget_mut();
            w.update(t, event, l, cursor, r, clipboard, shell, viewport);
        }
    }
    fn draw(
        &self,
        tree: &Tree,
        r: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let s = tree.state.downcast_ref::<State>();
        let b = layout.bounds();
        if !b.intersects(viewport) {
            return;
        }
        let edge =
            |radius: f32, width: f32| Border { color: self.inks.ink, width, radius: radius.into() };
        quad(r, b, self.inks.face, edge(RAISED, 2.0));
        let bar =
            Rectangle { x: b.x + EDGE, y: b.y + EDGE, width: b.width - 2.0 * EDGE, height: BAR };
        // It lights up under the pointer.
        let [from, to] = self.inks.bar;
        let light = gradient::Linear::new(Radians(std::f32::consts::FRAC_PI_2))
            .add_stop(0.0, mix(from, to, 0.3 * s.hot.at))
            .add_stop(1.0, mix(to, Color::WHITE, 0.16 * s.hot.at));
        quad(r, bar, Background::Gradient(light.into()), Border::default());
        for (i, (what, _)) in self.keys.iter().enumerate() {
            let k = self.place(b, i);
            let down = s.held == Some(i) && s.over == Some(i);
            let lit = if s.over == Some(i) { 0.3 } else { 0.0 };
            let face = mix(self.inks.face, Color::WHITE, lit);
            quad(r, k, face, edge(if down { SUNK } else { RAISED }, 1.0));
            let by = if down { Vector::new(1.0, 1.0) } else { Vector::ZERO };
            let dark = luma(self.inks.face) < 0.35;
            let ink = if dark { mix(self.inks.face, Color::WHITE, 0.86) } else { self.inks.ink };
            sign(r, k + by, *what, ink);
        }
        let mut kids = layout.children();
        let (Some(name), Some(body)) = (kids.next(), kids.next()) else { return };
        let c = self.parts[0].as_widget();
        c.draw(&tree.children[0], r, theme, style, name, cursor, viewport);
        let c = self.parts[1].as_widget();
        if s.roll.at >= 1.0 {
            return c.draw(&tree.children[1], r, theme, style, body, cursor, viewport);
        }
        let open = Rectangle { height: body.bounds().height * s.roll.at, ..body.bounds() };
        let Some(clip) = open.intersection(viewport).filter(|c| c.height >= 1.0) else { return };
        r.with_layer(clip, |r| {
            c.draw(&tree.children[1], r, theme, style, body, cursor, &clip);
        });
    }
    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        r: &Renderer,
    ) -> mouse::Interaction {
        let b = layout.bounds();
        let on_key = |p| (0..self.keys.len()).any(|i| self.place(b, i).contains(p));
        if cursor.position_over(b).is_some_and(on_key) {
            return mouse::Interaction::Pointer;
        }
        let kids = self.parts.iter().zip(&tree.children).zip(layout.children());
        kids.map(|((p, t), l)| p.as_widget().mouse_interaction(t, l, cursor, viewport, r))
            .max()
            .unwrap_or_default()
    }
    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        r: &Renderer,
        viewport: &Rectangle,
        t: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        overlay::from_children(&mut self.parts, tree, layout, r, viewport, t)
    }
}

impl<'a> From<Pane<'a>> for Element<'a, Message> {
    fn from(p: Pane<'a>) -> Self {
        Element::new(p)
    }
}

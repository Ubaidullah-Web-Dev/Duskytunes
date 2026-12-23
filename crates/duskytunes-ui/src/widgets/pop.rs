//! Something that opens over the page and closes again: a menu, a dialog, a whole window's content.
//! It grows out of the point it belongs to and clears from a veil; closing, it goes back there.

use super::fade::along;
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Operation, Tree, Widget};
use iced::advanced::{mouse, overlay, renderer, Clipboard, Renderer as _, Shell};
use iced::border::Radius;
use iced::{
    window, Border, Color, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme,
    Transformation, Vector,
};
use std::time::{Duration, Instant};

pub const OPEN: Duration = Duration::from_millis(210);
pub const CLOSE: Duration = Duration::from_millis(130);

pub struct Pop<'a, M> {
    content: Element<'a, M>,
    /// Where it grows from, as parts of its width and height.
    from: (f32, f32),
    small: f32,
    veil: Option<(Color, Radius)>,
    closing: bool,
    over: Duration,
}

pub fn pop<'a, M>(content: impl Into<Element<'a, M>>) -> Pop<'a, M> {
    Pop {
        content: content.into(),
        from: (0.5, 0.5),
        small: 0.93,
        veil: None,
        closing: false,
        over: OPEN,
    }
}

impl<M> Pop<'_, M> {
    pub fn from(mut self, x: f32, y: f32) -> Self {
        self.from = (x, y);
        self
    }
    /// How large it is before it has opened.
    pub fn small(mut self, k: f32) -> Self {
        self.small = k;
        self
    }
    pub fn veil(mut self, c: Color, radius: impl Into<Radius>) -> Self {
        self.veil = Some((c, radius.into()));
        self
    }
    /// On its way out: it is only looked at from now on.
    pub fn closing(mut self, on: bool) -> Self {
        self.closing = on;
        self.over = if on { CLOSE } else { self.over };
        self
    }
    pub fn over(mut self, d: Duration) -> Self {
        self.over = d;
        self
    }
}

struct State {
    closing: bool,
    since: Option<Instant>,
    /// 0 gone, 1 there.
    at: f32,
}

impl<M> Widget<M, Theme, Renderer> for Pop<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        let at = if self.closing { 1.0 } else { 0.0 };
        tree::State::new(State { closing: self.closing, since: None, at })
    }
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }
    fn diff(&self, tree: &mut Tree) {
        let s = tree.state.downcast_mut::<State>();
        if s.closing != self.closing {
            *s = State { closing: self.closing, since: None, at: s.at };
        }
        tree.diff_children(std::slice::from_ref(&self.content));
    }
    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }
    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }
    fn layout(&mut self, tree: &mut Tree, r: &Renderer, limits: &layout::Limits) -> layout::Node {
        self.content.as_widget_mut().layout(&mut tree.children[0], r, limits)
    }
    fn operate(&mut self, tree: &mut Tree, l: Layout<'_>, r: &Renderer, op: &mut dyn Operation) {
        self.content.as_widget_mut().operate(&mut tree.children[0], l, r, op);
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
        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            let s = tree.state.downcast_mut::<State>();
            let end = if s.closing { 0.0 } else { 1.0 };
            if s.at != end {
                let k = along(*s.since.get_or_insert(*now), *now, self.over);
                s.at = if s.closing { 1.0 - k } else { k };
                if s.at != end {
                    shell.request_redraw();
                }
            }
        }
        if self.closing {
            return;
        }
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            r,
            clipboard,
            shell,
            viewport,
        );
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
        let k = tree.state.downcast_ref::<State>().at;
        let (c, t) = (self.content.as_widget(), &tree.children[0]);
        if k >= 1.0 {
            return c.draw(t, r, theme, style, layout, cursor, viewport);
        }
        if k <= 0.0 {
            return;
        }
        let b = layout.bounds();
        let at = Point::new(b.x + b.width * self.from.0, b.y + b.height * self.from.1);
        let size = self.small + (1.0 - self.small) * k;
        let place = Transformation::translate(at.x, at.y)
            * Transformation::scale(size)
            * Transformation::translate(-at.x, -at.y);
        r.with_layer(*viewport, |r| {
            r.with_transformation(place, |r| {
                c.draw(t, r, theme, style, layout, mouse::Cursor::Unavailable, viewport);
            });
        });
        if let Some((v, radius)) = self.veil {
            r.with_layer(*viewport, |r| {
                r.with_transformation(place, |r| {
                    let border = Border { radius, ..Border::default() };
                    let q = renderer::Quad { bounds: b, border, ..renderer::Quad::default() };
                    r.fill_quad(q, Color { a: v.a * (1.0 - k), ..v });
                });
            });
        }
    }
    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        r: &Renderer,
    ) -> mouse::Interaction {
        if self.closing {
            return mouse::Interaction::default();
        }
        self.content.as_widget().mouse_interaction(&tree.children[0], layout, cursor, viewport, r)
    }
    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        r: &Renderer,
        viewport: &Rectangle,
        t: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(&mut tree.children[0], layout, r, viewport, t)
    }
}

impl<'a, M: 'a> From<Pop<'a, M>> for Element<'a, M> {
    fn from(p: Pop<'a, M>) -> Self {
        Element::new(p)
    }
}

/// A flat colour over everything that comes and goes with what it is behind.
pub struct Shade {
    color: Color,
    closing: bool,
}
pub fn shade(color: Color, closing: bool) -> Shade {
    Shade { color, closing }
}

impl<M> Widget<M, Theme, Renderer> for Shade {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        let at = if self.closing { 1.0 } else { 0.0 };
        tree::State::new(State { closing: self.closing, since: None, at })
    }
    fn diff(&self, tree: &mut Tree) {
        let s = tree.state.downcast_mut::<State>();
        if s.closing != self.closing {
            *s = State { closing: self.closing, since: None, at: s.at };
        }
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }
    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::atomic(limits, Length::Fill, Length::Fill)
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        _: Layout<'_>,
        _: mouse::Cursor,
        _: &Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        _: &Rectangle,
    ) {
        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            let s = tree.state.downcast_mut::<State>();
            let end = if s.closing { 0.0 } else { 1.0 };
            if s.at != end {
                let over = if s.closing { CLOSE } else { OPEN };
                let k = along(*s.since.get_or_insert(*now), *now, over);
                s.at = if s.closing { 1.0 - k } else { k };
                if s.at != end {
                    shell.request_redraw();
                }
            }
        }
    }
    fn draw(
        &self,
        tree: &Tree,
        r: &mut Renderer,
        _: &Theme,
        _: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
    ) {
        let k = tree.state.downcast_ref::<State>().at;
        let c = Color { a: self.color.a * k, ..self.color };
        if c.a > 0.0 {
            let q = renderer::Quad { bounds: layout.bounds(), ..renderer::Quad::default() };
            r.fill_quad(q, c);
        }
    }
}

impl<'a, M: 'a> From<Shade> for Element<'a, M> {
    fn from(s: Shade) -> Self {
        Element::new(s)
    }
}

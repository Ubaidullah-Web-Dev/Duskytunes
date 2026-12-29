//! The bar of the piano. On the home page the keys are large and there are no buttons, on every other
//! page it is the other way round, and on the way between both it grows and shrinks.

use super::fade::still;
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Operation, Tree, Widget};
use iced::advanced::{mouse, overlay, renderer, Clipboard, Renderer as _, Shell};
use iced::time::Instant;
use iced::{window, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, Vector};

pub struct Bed<'a, M> {
    /// The wood, what moves in it with the sound, the buttons, the keys.
    parts: [Element<'a, M>; 4],
    /// The row with the buttons, and the keys at their largest and smallest.
    row: f32,
    keys: (f32, f32),
    /// 0 with large keys, 1 with buttons.
    to: f32,
}
pub fn bed<'a, M>(parts: [Element<'a, M>; 4], row: f32, keys: (f32, f32), to: f32) -> Bed<'a, M> {
    Bed { parts, row, keys, to }
}

struct State {
    at: f32,
    /// It is on its way to another page. A page that is scrolled is followed at once.
    goes: bool,
    last: Option<Instant>,
}

impl State {
    fn step(&mut self, to: f32, now: Instant) {
        let gone = self.last.map_or(0.0, |l| now.saturating_duration_since(l).as_secs_f32());
        let far = (to - self.at).abs();
        self.goes = (self.goes || far > 0.2) && far > 0.002 && !still();
        if self.goes {
            self.at += (to - self.at) * (1.0 - (-gone.min(0.05) * 13.0).exp());
            self.last = Some(now);
        } else {
            (self.at, self.last) = (to, None);
        }
    }
}

impl<M> Bed<'_, M> {
    fn heights(&self, k: f32) -> (f32, f32) {
        let (large, small) = self.keys;
        ((self.row * k).round(), (large + (small - large) * k).round())
    }
}

impl<M> Widget<M, Theme, Renderer> for Bed<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State { at: self.to, goes: false, last: None })
    }
    fn children(&self) -> Vec<Tree> {
        self.parts.iter().map(Tree::new).collect()
    }
    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.parts);
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }
    fn layout(&mut self, tree: &mut Tree, r: &Renderer, limits: &layout::Limits) -> layout::Node {
        let (up, keys) = self.heights(tree.state.downcast_ref::<State>().at);
        let w = limits.max().width;
        // The buttons keep their size, and are covered from below.
        let places = [(0.0, up + keys), (0.0, up), (0.0, self.row), (up, keys)];
        let nodes = self.parts.iter_mut().zip(&mut tree.children).zip(places);
        let nodes = nodes.map(|((e, t), (y, h))| {
            let limits = layout::Limits::new(Size::new(w, 0.0), Size::new(w, h));
            e.as_widget_mut().layout(t, r, &limits).move_to(Point::new(0.0, y))
        });
        layout::Node::with_children(Size::new(w, up + keys), nodes.collect())
    }
    fn operate(&mut self, tree: &mut Tree, l: Layout<'_>, r: &Renderer, op: &mut dyn Operation) {
        for ((e, t), l) in self.parts.iter_mut().zip(&mut tree.children).zip(l.children()) {
            e.as_widget_mut().operate(t, l, r, op);
        }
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
        let s = tree.state.downcast_mut::<State>();
        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            let was = self.heights(s.at);
            s.step(self.to, *now);
            if s.goes {
                shell.request_redraw();
            }
            if self.heights(s.at) != was {
                shell.invalidate_layout();
            }
        }
        let row = layout.bounds().y + self.heights(s.at).0;
        let covered = cursor.position().is_some_and(|p| p.y >= row);
        let all = self.parts.iter_mut().zip(&mut tree.children).zip(layout.children());
        for (i, ((e, t), l)) in all.enumerate() {
            let cursor = if i == 2 && covered { mouse::Cursor::Unavailable } else { cursor };
            e.as_widget_mut().update(t, event, l, cursor, r, clipboard, shell, viewport);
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
        let row = layout.bounds().y + self.heights(tree.state.downcast_ref::<State>().at).0;
        let covered = cursor.position().is_some_and(|p| p.y >= row);
        let all = self.parts.iter().zip(&tree.children).zip(layout.children()).enumerate();
        all.filter(|(i, _)| *i != 2 || !covered)
            .map(|(_, ((e, t), l))| e.as_widget().mouse_interaction(t, l, cursor, viewport, r))
            .max()
            .unwrap_or_default()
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
        let (up, _) = self.heights(tree.state.downcast_ref::<State>().at);
        let all = self.parts.iter().zip(&tree.children).zip(layout.children());
        for (i, ((e, t), l)) in all.enumerate() {
            let draw = |r: &mut Renderer, view: &Rectangle| {
                e.as_widget().draw(t, r, theme, style, l, cursor, view);
            };
            if i == 1 || i == 2 {
                let row = Rectangle { height: up, ..layout.bounds() };
                let Some(row) = row.intersection(viewport) else { continue };
                // Only on its way it has to be cut off.
                if up < self.row {
                    r.with_layer(row, |r| draw(r, &row));
                } else {
                    draw(r, viewport);
                }
            } else {
                draw(r, viewport);
            }
        }
    }
    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        r: &Renderer,
        viewport: &Rectangle,
        by: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        overlay::from_children(&mut self.parts, tree, layout, r, viewport, by)
    }
}

impl<'a, M: 'a> From<Bed<'a, M>> for Element<'a, M> {
    fn from(b: Bed<'a, M>) -> Self {
        Element::new(b)
    }
}

/// Comes up from the lower edge of the window as far as `to` says: 0 is out of sight.
pub struct Rise<'a, M> {
    inside: Element<'a, M>,
    height: f32,
    to: f32,
}
pub fn rise<'a, M>(inside: impl Into<Element<'a, M>>, height: f32, to: f32) -> Rise<'a, M> {
    Rise { inside: inside.into(), height, to }
}

impl<M> Widget<M, Theme, Renderer> for Rise<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State { at: self.to, goes: false, last: None })
    }
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.inside)]
    }
    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.inside));
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fixed(self.height))
    }
    fn layout(&mut self, tree: &mut Tree, r: &Renderer, limits: &layout::Limits) -> layout::Node {
        let at = tree.state.downcast_ref::<State>().at;
        let size = Size::new(limits.max().width, self.height);
        let limits = layout::Limits::new(size, size);
        let node = self.inside.as_widget_mut().layout(&mut tree.children[0], r, &limits);
        let down = (self.height * (1.0 - at)).round();
        layout::Node::with_children(size, vec![node.move_to(Point::new(0.0, down))])
    }
    fn operate(&mut self, tree: &mut Tree, l: Layout<'_>, r: &Renderer, op: &mut dyn Operation) {
        let Some(inside) = l.children().next() else { return };
        self.inside.as_widget_mut().operate(&mut tree.children[0], inside, r, op);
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
            let was = s.at;
            s.step(self.to, *now);
            if s.goes {
                shell.request_redraw();
            }
            if s.at != was {
                shell.invalidate_layout();
            }
        }
        let Some(l) = layout.children().next() else { return };
        let inside = &mut tree.children[0];
        self.inside.as_widget_mut().update(inside, event, l, cursor, r, clipboard, shell, viewport);
    }
    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        r: &Renderer,
    ) -> mouse::Interaction {
        let Some(l) = layout.children().next() else { return mouse::Interaction::None };
        self.inside.as_widget().mouse_interaction(&tree.children[0], l, cursor, viewport, r)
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
        let Some(l) = layout.children().next() else { return };
        if l.bounds().y < viewport.y + viewport.height - 0.5 {
            self.inside.as_widget().draw(&tree.children[0], r, theme, style, l, cursor, viewport);
        }
    }
    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        r: &Renderer,
        viewport: &Rectangle,
        by: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        let l = layout.children().next()?;
        self.inside.as_widget_mut().overlay(&mut tree.children[0], l, r, viewport, by)
    }
}

impl<'a, M: 'a> From<Rise<'a, M>> for Element<'a, M> {
    fn from(r: Rise<'a, M>) -> Self {
        Element::new(r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn it_follows_the_page_and_grows_between_pages() {
        let now = Instant::now();
        let mut s = State { at: 0.0, goes: false, last: None };
        s.step(0.1, now);
        assert_eq!((s.at, s.goes), (0.1, false));
        let mut at = now;
        for _ in 0..5 {
            at += Duration::from_millis(16);
            s.step(1.0, at);
        }
        assert!(s.goes && s.at > 0.4 && s.at < 0.9, "{}", s.at);
        for _ in 0..60 {
            at += Duration::from_millis(16);
            s.step(1.0, at);
        }
        assert_eq!((s.at, s.goes), (1.0, false));
    }
}

//! Shows something while the pointer is over a widget, like the play button on a card.

use super::fade::{Fade, QUICK};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Operation, Tree, Widget};
use iced::advanced::{mouse, overlay, renderer, Clipboard, Renderer as _, Shell};
use iced::{
    window, Border, Color, Element, Event, Length, Rectangle, Renderer, Size, Theme, Vector,
};

pub struct Reveal<'a, M> {
    base: Element<'a, M>,
    top: Element<'a, M>,
    from: Vector,
    lift: f32,
    ring: Option<Border>,
}

pub fn reveal<'a, M>(
    base: impl Into<Element<'a, M>>,
    top: impl Into<Element<'a, M>>,
) -> Reveal<'a, M> {
    Reveal { base: base.into(), top: top.into(), from: Vector::ZERO, lift: 0.0, ring: None }
}

impl<M> Reveal<'_, M> {
    pub fn from(mut self, x: f32, y: f32) -> Self {
        self.from = Vector::new(x, y);
        self
    }
    pub fn lift(mut self, px: f32) -> Self {
        self.lift = px;
        self
    }
    pub fn ring(mut self, b: Border) -> Self {
        self.ring = Some(b);
        self
    }
}

#[derive(Default)]
struct State {
    hot: Fade,
    over: bool,
}

impl<M> Widget<M, Theme, Renderer> for Reveal<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.base), Tree::new(&self.top)]
    }
    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&[&self.base, &self.top]);
    }
    fn size(&self) -> Size<Length> {
        self.base.as_widget().size()
    }
    fn size_hint(&self) -> Size<Length> {
        self.base.as_widget().size_hint()
    }
    fn layout(&mut self, tree: &mut Tree, r: &Renderer, limits: &layout::Limits) -> layout::Node {
        let base = self.base.as_widget_mut().layout(&mut tree.children[0], r, limits);
        let room = layout::Limits::new(Size::ZERO, base.size());
        let top = self.top.as_widget_mut().layout(&mut tree.children[1], r, &room);
        layout::Node::with_children(base.size(), vec![base, top])
    }
    fn operate(&mut self, tree: &mut Tree, l: Layout<'_>, r: &Renderer, op: &mut dyn Operation) {
        let parts = [&mut self.base, &mut self.top].into_iter().zip(l.children());
        for ((part, l), t) in parts.zip(&mut tree.children) {
            part.as_widget_mut().operate(t, l, r, op);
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
        let over = cursor.is_over(layout.bounds());
        let state = tree.state.downcast_mut::<State>();
        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            state.over = over;
            if state.hot.step(over, *now, QUICK) && layout.bounds().intersects(viewport) {
                shell.request_redraw();
            }
        } else if over != state.over {
            shell.request_redraw();
        }
        let shown = over || state.hot.at > 0.0;
        let mut parts = layout.children();
        let (Some(base), Some(top)) = (parts.next(), parts.next()) else { return };
        // A button must also hear about a release outside of it.
        let ends = matches!(
            event,
            Event::Mouse(mouse::Event::CursorMoved { .. } | mouse::Event::ButtonReleased(_))
        );
        if shown || ends {
            self.top.as_widget_mut().update(
                &mut tree.children[1],
                event,
                top,
                cursor,
                r,
                clipboard,
                shell,
                viewport,
            );
            if shell.is_event_captured() {
                return;
            }
        }
        self.base.as_widget_mut().update(
            &mut tree.children[0],
            event,
            base,
            cursor,
            r,
            clipboard,
            shell,
            viewport,
        );
        if let Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) = event {
            if let Some(at) = cursor.position_over(layout.bounds()) {
                // If a button in it was pressed, that one has already told it.
                let round = self.ring.map_or(0.0, |b| b.radius.top_left.max(0.0));
                super::tap::tapped(at, layout.bounds(), round);
                shell.request_redraw();
            }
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
        let k = tree.state.downcast_ref::<State>().hot.at;
        let mut parts = layout.children();
        let (Some(base), Some(top)) = (parts.next(), parts.next()) else { return };
        let face = self.base.as_widget();
        if k <= 0.0 {
            return face.draw(&tree.children[0], r, theme, style, base, cursor, viewport);
        }
        let up = Vector::new(0.0, -self.lift * k);
        r.with_translation(up, |r| {
            super::hover::lit(k, || {
                face.draw(&tree.children[0], r, theme, style, base, cursor, viewport);
            });
            let Some(clip) = top.bounds().intersection(&(*viewport - up)) else { return };
            r.with_layer(clip, |r| {
                iced_wgpu::fading::faded(k, || {
                    r.with_translation(self.from * (1.0 - k), |r| {
                        let c = self.top.as_widget();
                        c.draw(&tree.children[1], r, theme, style, top, cursor, viewport);
                    });
                });
                if let Some(b) = self.ring {
                    let border = Border { color: Color { a: b.color.a * k, ..b.color }, ..b };
                    let q = renderer::Quad {
                        bounds: top.bounds(),
                        border,
                        ..renderer::Quad::default()
                    };
                    r.fill_quad(q, Color::TRANSPARENT);
                }
            });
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
        let mut parts = layout.children();
        let (Some(base), Some(top)) = (parts.next(), parts.next()) else {
            return mouse::Interaction::default();
        };
        let c = self.top.as_widget();
        match c.mouse_interaction(&tree.children[1], top, cursor, viewport, r) {
            mouse::Interaction::None => {
                let c = self.base.as_widget();
                c.mouse_interaction(&tree.children[0], base, cursor, viewport, r)
            }
            i => i,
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
        let parts = [&mut self.base, &mut self.top].into_iter().zip(layout.children());
        let all = parts
            .zip(&mut tree.children)
            .filter_map(|((p, l), s)| p.as_widget_mut().overlay(s, l, r, viewport, t))
            .collect::<Vec<_>>();
        (!all.is_empty()).then(|| overlay::Group::with_children(all).overlay())
    }
}

impl<'a, M: 'a> From<Reveal<'a, M>> for Element<'a, M> {
    fn from(r: Reveal<'a, M>) -> Self {
        Element::new(r)
    }
}

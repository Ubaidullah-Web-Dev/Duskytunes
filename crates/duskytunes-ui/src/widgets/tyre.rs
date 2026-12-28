//! A cover with a tyre behind it, which rolls out when the pointer comes.

use super::fade::Fade;
use super::scene::{scene, waits, Kind};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Operation, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Renderer as _, Shell};
use iced::{
    window, Color, Element, Event, Length, Rectangle, Renderer, Shadow, Size, Theme, Vector,
};
use std::time::Duration;

pub struct Rolled<'a, M> {
    pub cover: Element<'a, M>,
    pub px: f32,
    /// Rubber, the ring that tells how soft it is, dark and bright metal.
    pub inks: [Color; 4],
}

impl<M> Rolled<'_, M> {
    /// All of it is this much wider than the cover.
    pub const WIDE: f32 = 1.3;
}

#[derive(Default)]
struct State {
    out: Fade,
    over: bool,
}

impl<M> Widget<M, Theme, Renderer> for Rolled<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.cover)]
    }
    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.cover));
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(self.px * Self::WIDE), Length::Fixed(self.px))
    }
    fn layout(&mut self, tree: &mut Tree, r: &Renderer, _: &layout::Limits) -> layout::Node {
        let limits = layout::Limits::new(Size::ZERO, Size::new(self.px, self.px));
        let n = self.cover.as_widget_mut().layout(&mut tree.children[0], r, &limits);
        layout::Node::with_children(Size::new(self.px * Self::WIDE, self.px), vec![n])
    }
    fn operate(&mut self, tree: &mut Tree, l: Layout<'_>, r: &Renderer, op: &mut dyn Operation) {
        if let Some(l) = l.children().next() {
            self.cover.as_widget_mut().operate(&mut tree.children[0], l, r, op);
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
        let b = layout.bounds();
        // The words below the cover belong to it.
        let near = Rectangle { height: b.height + 60.0, ..b };
        let over = cursor.position_over(near).is_some();
        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            s.over = over;
            let moves = s.out.step(over, *now, Duration::from_millis(420));
            if b.intersects(viewport) && (moves || waits(Kind::Tyre)) {
                shell.request_redraw();
            }
        } else if over != s.over {
            shell.request_redraw();
        }
        if let Some(l) = layout.children().next() {
            let c = self.cover.as_widget_mut();
            c.update(&mut tree.children[0], event, l, cursor, r, clipboard, shell, viewport);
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
        let (b, k) = (layout.bounds(), tree.state.downcast_ref::<State>().out.at);
        let Some(clip) = b.intersection(viewport) else { return };
        let d = self.px * 0.94;
        // It rolls as far as its edge turns.
        let gone = self.px * 0.13 * k;
        let at = Vector::new(self.px * (Self::WIDE - 0.13) - d + gone, (self.px - d) / 2.0);
        let turned = gone / (d * std::f32::consts::PI);
        let area = Rectangle::new(b.position() + at, Size::new(d, d));
        r.with_layer(clip, |r| {
            scene(Kind::Tyre, &[turned + 0.08, 1.0, 1.0], &self.inks).paint(r, area);
        });
        r.with_layer(clip, |r| {
            let bounds = Rectangle { width: self.px, ..b };
            let shadow = Shadow {
                color: Color { a: 0.4, ..Color::BLACK },
                offset: Vector::new(2.0, 0.0),
                blur_radius: 10.0,
            };
            let q = renderer::Quad { bounds, shadow, ..renderer::Quad::default() };
            r.fill_quad(q, self.inks[0]);
            if let Some(l) = layout.children().next() {
                let e = self.cover.as_widget();
                e.draw(&tree.children[0], r, theme, style, l, cursor, viewport);
            }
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
        let Some(l) = layout.children().next() else { return mouse::Interaction::default() };
        self.cover.as_widget().mouse_interaction(&tree.children[0], l, cursor, viewport, r)
    }
}

impl<'a, M: 'a> From<Rolled<'a, M>> for Element<'a, M> {
    fn from(w: Rolled<'a, M>) -> Self {
        Element::new(w)
    }
}

//! A camera that never stands quite still: the picture inside grows slowly and wanders a little.

use super::fade::still;
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Operation, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Renderer as _, Shell};
use iced::{
    window, Element, Event, Length, Rectangle, Renderer, Size, Theme, Transformation, Vector,
};
use std::time::Instant;

pub struct Roam<'a, M> {
    pic: Element<'a, M>,
    live: bool,
}
/// `live`: whether the camera moves right now. It stops where it is.
pub fn roam<'a, M: 'a>(live: bool, pic: impl Into<Element<'a, M>>) -> Element<'a, M> {
    Element::new(Roam { pic: pic.into(), live })
}

#[derive(Default)]
struct State {
    at: f32,
    last: Option<Instant>,
}

impl<M> Widget<M, Theme, Renderer> for Roam<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.pic)]
    }
    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.pic));
    }
    fn size(&self) -> Size<Length> {
        self.pic.as_widget().size()
    }
    fn layout(&mut self, tree: &mut Tree, r: &Renderer, limits: &layout::Limits) -> layout::Node {
        self.pic.as_widget_mut().layout(&mut tree.children[0], r, limits)
    }
    fn operate(&mut self, tree: &mut Tree, l: Layout<'_>, r: &Renderer, op: &mut dyn Operation) {
        self.pic.as_widget_mut().operate(&mut tree.children[0], l, r, op);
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
            if self.live && !still() {
                // What lives in front of it asks for the frames, this only follows.
                let gone = s.last.map_or(0.0, |l| now.saturating_duration_since(l).as_secs_f32());
                s.at += gone.min(0.2);
                s.last = Some(*now);
            } else {
                s.last = None;
            }
        }
        let pic = self.pic.as_widget_mut();
        pic.update(&mut tree.children[0], event, layout, cursor, r, clipboard, shell, viewport);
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
        let b = layout.bounds();
        let Some(clip) = b.intersection(viewport) else { return };
        let t = tree.state.downcast_ref::<State>().at;
        let pic = self.pic.as_widget();
        if t <= 0.0 {
            return pic.draw(&tree.children[0], r, theme, style, layout, cursor, viewport);
        }
        let grown = 0.045 * (1.0 - (t * 0.11).cos());
        let by = Vector::new((t * 0.083).sin(), (t * 0.061).sin() * 0.7) * (b.width * grown * 0.3);
        let c = b.center();
        let to = Transformation::translate(c.x + by.x, c.y + by.y)
            * Transformation::scale(1.0 + grown)
            * Transformation::translate(-c.x, -c.y);
        r.with_layer(clip, |r| {
            r.with_transformation(to, |r| {
                // The same edge, seen from inside.
                let seen = clip * to.inverse();
                pic.draw(&tree.children[0], r, theme, style, layout, cursor, &seen);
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
        self.pic.as_widget().mouse_interaction(&tree.children[0], layout, cursor, viewport, r)
    }
}

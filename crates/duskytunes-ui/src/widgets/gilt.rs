//! A double frame of gold with a step in every corner. Light runs over it when the pointer comes,
//! and when its key changes.

use super::fade::still;
use super::scene::{scene, waits, Kind};
use crate::app::Message;
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Operation, Tree, Widget};
use iced::advanced::{mouse, overlay, renderer, Clipboard, Renderer as _, Shell};
use iced::{window, Color, Element, Event, Length, Rectangle, Renderer, Size, Theme, Vector};
use std::time::Instant;

const RUNS: f32 = 0.95;

pub struct Gilt<'a> {
    content: Element<'a, Message>,
    cut: f32,
    thick: f32,
    gap: f32,
    eight: bool,
    inks: [Color; 4],
    key: u64,
    late: f32,
}

/// How large the step is, how thick the outer line, and how far in the second one. `inks`: light,
/// plain and dark gold, and what is between the lines.
pub fn gilt<'a>(
    content: impl Into<Element<'a, Message>>,
    (cut, thick, gap): (f32, f32, f32),
    inks: [Color; 4],
) -> Gilt<'a> {
    let content = content.into();
    Gilt { content, cut, thick, gap, eight: false, inks, key: 0, late: 0.0 }
}

impl Gilt<'_> {
    /// With eight straight sides.
    pub fn eight(mut self) -> Self {
        self.eight = true;
        self
    }
    /// A new key lets the light run once, this many seconds later.
    pub fn key(mut self, k: u64, late: f32) -> Self {
        (self.key, self.late) = (k, late);
        self
    }
}

struct State {
    key: u64,
    over: bool,
    since: Option<Instant>,
    late: f32,
    asked: bool,
    /// How far the light has run. 0 when it does not.
    at: f32,
}

impl Widget<Message, Theme, Renderer> for Gilt<'_> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        let key = self.key;
        tree::State::new(State { key, over: false, since: None, late: 0.0, asked: false, at: 0.0 })
    }
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }
    fn diff(&self, tree: &mut Tree) {
        let s = tree.state.downcast_mut::<State>();
        if s.key != self.key {
            (s.key, s.late, s.asked, s.since) = (self.key, self.late, true, None);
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
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let s = tree.state.downcast_mut::<State>();
        let b = layout.bounds();
        let seen = b.intersects(viewport);
        let over = seen && cursor.position_over(b).is_some_and(|p| viewport.contains(p));
        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            if over && !s.over && s.since.is_none() {
                (s.asked, s.late) = (true, 0.0);
            }
            s.over = over;
            if std::mem::take(&mut s.asked) && !still() {
                s.since = Some(*now);
            }
            if let Some(t) = s.since {
                let gone = now.saturating_duration_since(t).as_secs_f32() - s.late;
                s.at = (gone / RUNS).clamp(0.0, 1.0);
                if s.at >= 1.0 {
                    (s.since, s.at) = (None, 0.0);
                }
                if seen {
                    shell.request_redraw();
                }
            }
            if seen && waits(Kind::Gilt) {
                shell.request_redraw();
            }
        } else if over != s.over {
            shell.request_redraw();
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
        let s = tree.state.downcast_ref::<State>();
        let b = layout.bounds();
        let c = self.content.as_widget();
        c.draw(&tree.children[0], r, theme, style, layout, cursor, viewport);
        let Some(clip) = b.expand(1.0).intersection(viewport) else { return };
        r.with_layer(clip, |r| {
            let eight = f32::from(self.eight);
            let p = [self.cut, self.thick, self.gap, eight, s.at, 0.0];
            scene(Kind::Gilt, &p, &self.inks).paint(r, b);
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
        self.content.as_widget().mouse_interaction(&tree.children[0], layout, cursor, viewport, r)
    }
    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        r: &Renderer,
        viewport: &Rectangle,
        t: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(&mut tree.children[0], layout, r, viewport, t)
    }
}

impl<'a> From<Gilt<'a>> for Element<'a, Message> {
    fn from(g: Gilt<'a>) -> Self {
        Element::new(g)
    }
}

//! A cover in square dots of two colours. Under the pointer the real picture comes through, dot by
//! dot from the middle.

use super::cover::draw;
use super::fade::{still, Fade};
use crate::app::Message;
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Shell};
use iced::widget::image::{FilterMethod, Handle};
use iced::{window, Element, Event, Length, Padding, Rectangle, Renderer, Size, Theme};
use iced_wgpu::dotting::{self, cleared};
use std::time::Duration;

const COMES: Duration = Duration::from_millis(520);

pub struct Dots {
    pub handle: Handle,
    pub size: Size,
    pub dots: dotting::Dots,
    /// What else counts as pointing at it.
    pub near: Padding,
    /// It gets brighter with the bass.
    pub live: bool,
}

struct State {
    hot: Fade,
    over: bool,
    /// Shown without dots for as long as it asks for it.
    own: Fade,
}

fn touched(b: Rectangle, p: Padding, cursor: mouse::Cursor) -> bool {
    cursor.is_over(Rectangle {
        x: b.x - p.left,
        y: b.y - p.top,
        width: b.width + p.left + p.right,
        height: b.height + p.top + p.bottom,
    })
}

impl Widget<Message, Theme, Renderer> for Dots {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        let own = Fade::resting(self.dots.clear >= 1.0);
        tree::State::new(State { hot: Fade::default(), over: false, own })
    }
    fn size(&self) -> Size<Length> {
        Size::new(self.size.width.into(), self.size.height.into())
    }
    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::atomic(limits, self.size.width, self.size.height)
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _: &Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let s = tree.state.downcast_mut::<State>();
        let b = layout.bounds();
        // Also when the page moved under a pointer that did not.
        let over = touched(b, self.near, cursor) && cursor.is_over(*viewport);
        if over != s.over {
            s.over = over;
            shell.request_redraw();
        }
        match event {
            Event::Window(window::Event::RedrawRequested(now)) => {
                let moves = s.hot.step(s.over, *now, COMES);
                let own = s.own.step(self.dots.clear >= 1.0, *now, COMES);
                if moves || own {
                    shell.request_redraw();
                }
                if self.live && !still() && b.intersects(viewport) {
                    if let Some(a) = crate::ui::viz::beat(true, event) {
                        shell.request_redraw_at(a.into_inner().1);
                    }
                }
            }
            _ => {}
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
        viewport: &Rectangle,
    ) {
        let b = layout.bounds();
        if !b.intersects(viewport) {
            return;
        }
        let s = tree.state.downcast_ref::<State>();
        let mut d = self.dots;
        if self.live && !still() {
            let all = crate::ui::viz::flowing();
            let low = &all[..all.len().min(6)];
            let bass = low.iter().sum::<f32>() / low.len().max(1) as f32;
            d.gain *= 0.94 + 0.3 * bass.clamp(0.0, 1.0);
        }
        let k = s.hot.at.max(s.own.at);
        draw(r, &self.handle, FilterMethod::Linear, b, cleared(d.corners(), k), 1.0);
    }
}

impl<'a> From<Dots> for Element<'a, Message> {
    fn from(d: Dots) -> Self {
        Element::new(d)
    }
}

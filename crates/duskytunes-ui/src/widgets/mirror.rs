//! The mirror image of a cover in polished lacquer. It fades the further down it is.

use super::fade::still;
use crate::app::Message;
use iced::advanced::image::{Handle, Image, Renderer as _};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Shell};
use iced::{window, Color, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme};
use iced_wgpu::posing::{posed, Posed};
use iced_wgpu::slicing::Cut;
use std::f32::consts::FRAC_PI_2;
use std::time::Instant;

const LASTS: f32 = 0.45;

pub struct Mirror {
    pic: Option<Handle>,
    /// How large the cover is, and how much of it is mirrored.
    px: f32,
    high: f32,
    /// What it is mirrored in, and how clearly.
    ground: Color,
    see: f32,
}
pub fn mirror(pic: Option<Handle>, px: f32, high: f32, ground: Color, see: f32) -> Mirror {
    Mirror { pic, px, high, ground, see }
}

struct State {
    shown: Option<Handle>,
    last: Option<Handle>,
    since: Option<Instant>,
    at: f32,
}

impl Mirror {
    fn lay(&self, r: &mut Renderer, pic: &Handle, b: Rectangle, see: f32) {
        let Some(size) = r.measure_image(pic) else { return };
        let (w, h) = (size.width as f32, size.height as f32);
        if w <= 0.0 || h <= 0.0 || see <= 0.003 {
            return;
        }
        let px = self.px;
        let mut p = Posed::flat(Point::new(b.center_x(), b.y + px / 2.0));
        p.rows[1][1] = -1.0;
        p.tint = [self.ground.r, self.ground.g, self.ground.b, 0.3];
        let k = (px / w).max(px / h);
        let all = Rectangle { x: -w * k / 2.0, y: -h * k / 2.0, width: w * k, height: h * k };
        let flat = Rectangle { x: -px / 2.0, y: -px / 2.0, width: px, height: px };
        let to = self.high - px / 2.0;
        let mut pic = Image::new(pic.clone()).opacity(see);
        pic.border_radius =
            Cut::Wipe { angle: -FRAC_PI_2, to, soft: self.high }.corners(1.0, all.height / 2.0);
        posed(p, || r.draw_image(pic, all, flat));
    }
}

impl Widget<Message, Theme, Renderer> for Mirror {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State { shown: self.pic.clone(), last: None, since: None, at: 1.0 })
    }
    fn diff(&self, tree: &mut Tree) {
        let s = tree.state.downcast_mut::<State>();
        if self.pic.is_some() && self.pic != s.shown {
            s.last = s.shown.take();
            s.shown = self.pic.clone();
            (s.since, s.at) = (None, if s.last.is_some() && !still() { 0.0 } else { 1.0 });
        }
    }
    fn size(&self) -> Size<Length> {
        Size::new(self.px.into(), self.high.into())
    }
    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::atomic(limits, self.px, self.high)
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        _: Layout<'_>,
        _: mouse::Cursor,
        _: &Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _: &Rectangle,
    ) {
        let s = tree.state.downcast_mut::<State>();
        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            if s.at < 1.0 {
                let since = *s.since.get_or_insert(*now);
                s.at = (now.saturating_duration_since(since).as_secs_f32() / LASTS).min(1.0);
                if s.at >= 1.0 {
                    s.last = None;
                }
                shell.request_redraw();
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
        viewport: &Rectangle,
    ) {
        let (s, b) = (tree.state.downcast_ref::<State>(), layout.bounds());
        if !b.intersects(viewport) {
            return;
        }
        let k = s.at * s.at * (3.0 - 2.0 * s.at);
        if let Some(h) = s.last.as_ref().filter(|_| k < 1.0) {
            self.lay(r, h, b, self.see * (1.0 - k));
        }
        if let Some(h) = &s.shown {
            self.lay(r, h, b, self.see * k);
        }
    }
}

impl<'a> From<Mirror> for Element<'a, Message> {
    fn from(m: Mirror) -> Self {
        Element::new(m)
    }
}

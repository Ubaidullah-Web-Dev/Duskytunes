//! The night sky behind Cosmos. It turns a little when another page opens and when one scrolls, as
//! if a telescope were moved.

use super::fade::still;
use super::scene::{scene, waits, Kind};
use crate::app::Message;
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Shell};
use iced::{window, Color, Element, Event, Length, Rectangle, Renderer, Size, Theme};
use std::time::Instant;

pub struct Heavens {
    pub at: (f32, f32),
    pub many: f32,
    pub band: f32,
    pub inks: [Color; 2],
    pub live: bool,
    /// How bright the stars are. On pages full of words they stay behind them.
    pub bright: f32,
}

#[derive(Default)]
struct State {
    at: Option<[f32; 3]>,
    last: Option<Instant>,
}

/// Brightness is counted like pixels, so all three come to rest together.
const BRIGHT: f32 = 100.0;

impl Heavens {
    fn goal(&self) -> [f32; 3] {
        [self.at.0, self.at.1, self.bright * BRIGHT]
    }
}

impl Widget<Message, Theme, Renderer> for Heavens {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State::default())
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
        shell: &mut Shell<'_, Message>,
        _: &Rectangle,
    ) {
        let Event::Window(window::Event::RedrawRequested(now)) = event else { return };
        let s = tree.state.downcast_mut::<State>();
        let dt = s.last.map_or(0.016, |l| now.saturating_duration_since(l).as_secs_f32());
        s.last = Some(*now);
        let goal = self.goal();
        let at = s.at.get_or_insert(goal);
        let k = 1.0 - (-4.6 * dt.min(0.034)).exp();
        let off: f32 = at.iter().zip(goal).map(|(a, to)| (to - a).abs()).sum();
        at.iter_mut().zip(goal).for_each(|(a, to)| *a += (to - *a) * k);
        if still() || off < 0.4 {
            *at = goal;
        } else {
            shell.request_redraw();
        }
        if waits(Kind::Sky) {
            shell.request_redraw();
        }
        if self.live {
            if let Some(a) = crate::ui::viz::beat(true, event) {
                shell.request_redraw_at(a.into_inner().1);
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
        let [x, y, bright] = tree.state.downcast_ref::<State>().at.unwrap_or(self.goal());
        let mut inks = self.inks;
        inks[0].a *= bright / BRIGHT;
        let sky = scene(Kind::Sky, &[x, y, self.many, self.band], &inks);
        sky.live(self.live).paint(r, layout.bounds());
    }
}

impl<'a> From<Heavens> for Element<'a, Message> {
    fn from(h: Heavens) -> Self {
        Element::new(h)
    }
}

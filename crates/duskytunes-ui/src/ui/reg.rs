//! Reg.qml: the faint registration marks behind the "rich" decor.

use super::kit::El;
use crate::app::Message;
use iced::widget::canvas::{self, Frame, Geometry};
use iced::{mouse, Color, Fill, Point, Rectangle, Renderer, Size};

pub fn marks<'a>(opacity: f32) -> El<'a> {
    canvas::Canvas::new(Marks(opacity)).width(Fill).height(Fill).into()
}

struct Marks(f32);

impl canvas::Program<Message> for Marks {
    /// Painted once per size.
    type State = canvas::Cache;
    fn draw(
        &self,
        cache: &Self::State,
        r: &Renderer,
        _: &iced::Theme,
        b: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<Geometry> {
        vec![cache.draw(r, b.size(), |f: &mut Frame| {
            const CELL: f32 = 46.0;
            const INSET: f32 = 18.0;
            let ink = |a: f32| Color::from_rgba8(205, 196, 186, a * self.0);
            let mut dot = |x: f32, y: f32, w: f32, h: f32, a: f32| {
                f.fill_rectangle(Point::new(x, y), Size::new(w, h), ink(a));
            };
            for gy in 0..=(b.height / CELL) as u32 {
                for gx in 0..=(b.width / CELL) as u32 {
                    let (x, y) = (gx as f32 * CELL, gy as f32 * CELL);
                    if gx % 4 == 0 && gy % 4 == 0 {
                        dot(x - 3.0, y, 7.0, 1.0, 0.13);
                        dot(x, y - 3.0, 1.0, 7.0, 0.13);
                    } else {
                        dot(x, y, 1.0, 1.0, 0.07);
                    }
                }
            }
            for x in [INSET, b.width - INSET] {
                for y in [INSET, b.height - INSET] {
                    dot(x - 7.0, y, 15.0, 1.0, 0.32);
                    dot(x, y - 7.0, 1.0, 15.0, 0.32);
                }
            }
        })]
    }
}

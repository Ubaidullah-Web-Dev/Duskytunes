//! The window as it looked before its interface, skin or colours changed, lying over the new look
//! and drawing back from the place that was pressed (`shed.wgsl`). It exists for as long as that
//! takes: a picture of the window is a few megabytes.

use super::film::Press;
use crate::face::Face;
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Renderer as _, Shell};
use iced::{window, Color, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme};
use iced_wgpu::graphics::Viewport;
use iced_wgpu::primitive::{Pipeline, Primitive, Renderer as _};
use iced_wgpu::wgpu;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const LASTS: Duration = Duration::from_millis(820);

/// The old picture. Its bytes go to the graphics card once, and are not kept here.
#[derive(Debug, Clone)]
pub struct Shot {
    bytes: Arc<Mutex<Option<window::Screenshot>>>,
    size: Size<u32>,
}
impl Shot {
    pub fn new(s: window::Screenshot) -> Shot {
        Shot { size: s.size, bytes: Arc::new(Mutex::new(Some(s))) }
    }
}

pub struct Shed<M> {
    pub shot: Shot,
    pub at: Point,
    pub face: Face,
    pub rim: Color,
    pub done: M,
}

#[derive(Default)]
struct State {
    since: Option<Instant>,
    t: f32,
    said: bool,
}

/// Slow to start, quick, slow to end.
fn eased(t: f32) -> f32 {
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (2.0 - 2.0 * t).powi(3) / 2.0
    }
}

impl<M: Clone> Widget<M, Theme, Renderer> for Shed<M> {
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
        shell: &mut Shell<'_, M>,
        _: &Rectangle,
    ) {
        let Event::Window(window::Event::RedrawRequested(now)) = event else { return };
        let s = tree.state.downcast_mut::<State>();
        let since = *s.since.get_or_insert(*now);
        s.t = (now.saturating_duration_since(since).as_secs_f32() / LASTS.as_secs_f32()).min(1.0);
        if s.t < 1.0 {
            shell.request_redraw();
        } else if !s.said {
            s.said = true;
            shell.publish(self.done.clone());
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
        let s = tree.state.downcast_ref::<State>();
        if s.t >= 1.0 {
            return;
        }
        let b = layout.bounds();
        let c = self.rim;
        let numbers =
            [self.at.x, self.at.y, eased(s.t), self.face as u8 as f32, c.r, c.g, c.b, c.a];
        r.with_layer(b, |r| r.draw_primitive(b, Old { shot: self.shot.clone(), numbers }));
    }
}

impl<'a, M: Clone + 'a> From<Shed<M>> for Element<'a, M> {
    fn from(s: Shed<M>) -> Self {
        Element::new(s)
    }
}

#[derive(Debug)]
struct Old {
    shot: Shot,
    numbers: [f32; 8],
}

struct Table {
    press: Press,
    old: Option<(wgpu::Texture, wgpu::BindGroup)>,
    idle: u32,
}

impl Pipeline for Table {
    fn new(device: &wgpu::Device, _: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let press = Press::new(device, format, include_str!("shed.wgsl"), 64, 1);
        Table { press, old: None, idle: 0 }
    }
    fn trim(&mut self) {
        self.idle += 1;
        if self.idle > 2 {
            self.old = None;
        }
    }
}

impl Primitive for Old {
    type Pipeline = Table;

    fn prepare(
        &self,
        table: &mut Table,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        bounds: &Rectangle,
        viewport: &Viewport,
    ) {
        table.idle = 0;
        if let Some(s) = self.shot.bytes.lock().ok().and_then(|mut b| b.take()) {
            let Size { width, height } = self.shot.size;
            let size = wgpu::Extent3d { width, height, depth_or_array_layers: 1 };
            let whole = s.rgba.len() >= width as usize * height as usize * 4 && width > 0;
            if whole && width.max(height) <= device.limits().max_texture_dimension_2d {
                let (texture, skin) = table.press.picture(device, size);
                queue.write_texture(
                    texture.as_image_copy(),
                    &s.rgba,
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(width * 4),
                        rows_per_image: None,
                    },
                    size,
                );
                table.old = Some((texture, skin));
            }
        }
        let k = viewport.scale_factor() as f32;
        let mut n = vec![bounds.x * k, bounds.y * k, bounds.width * k, bounds.height * k];
        n.extend(self.numbers);
        n.extend([k, 0.0, 0.0, 0.0]);
        table.press.numbers(queue, 0, &n);
    }

    fn draw(&self, table: &Table, pass: &mut wgpu::RenderPass<'_>) -> bool {
        if let Some((_, skin)) = &table.old {
            table.press.draw(0, skin, pass);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_shader_is_sound() {
        let module = naga::front::wgsl::parse_str(include_str!("shed.wgsl")).expect("it reads");
        let (flags, can) = (naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all());
        naga::valid::Validator::new(flags, can).validate(&module).expect("it is valid");
        for f in 1..8 {
            assert!(include_str!("shed.wgsl").contains(&format!("case {f}:")), "{f}");
        }
        assert_eq!(Face::Ink as u8, 7);
    }
    #[test]
    fn it_begins_and_ends_where_it_should() {
        assert!(eased(0.0) == 0.0 && (eased(1.0) - 1.0).abs() < 1e-6 && eased(0.5) == 0.5);
    }
}

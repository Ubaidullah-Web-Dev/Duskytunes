//! Backgrounds drawn by the graphics card (comic rays, the arcade landscape, ink mountains) in one
//! shader, `scene.wgsl`. No pictures have to be kept in memory.

use crate::app::Message;
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Shell};
use iced::{window, Color, Element, Event, Length, Rectangle, Renderer, Size, Theme};
use iced_wgpu::graphics::Viewport;
use iced_wgpu::primitive::{Pipeline, Primitive, Renderer as _};
use iced_wgpu::wgpu;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Instant;

/// What each picture's numbers mean is written next to its function in `scene.wgsl`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Rays,
    Dots,
    Burst,
    Sheet,
    Bubble,
    Stripes,
    Light,
    Pane,
    Bars,
    Thread,
    Stems,
    Cookie,
    Wave,
    Land,
    Map,
    Hills,
    Enso,
    Toggle,
    Open,
    Blade,
    Stroke,
    Tap,
    Heart,
    Track,
    Net,
    Ticket,
}

#[derive(Debug, Clone)]
pub struct Scene {
    kind: Kind,
    p: [f32; 8],
    inks: [Color; 8],
    round: f32,
    width: Length,
    height: Length,
    live: bool,
}

pub fn scene(kind: Kind, p: &[f32], inks: &[Color]) -> Scene {
    let mut s = Scene {
        kind,
        p: [0.0; 8],
        inks: [Color::TRANSPARENT; 8],
        round: 0.0,
        width: Length::Fill,
        height: Length::Fill,
        live: false,
    };
    s.p[..p.len()].copy_from_slice(p);
    s.inks[..inks.len()].copy_from_slice(inks);
    s
}

impl Scene {
    pub fn round(mut self, r: f32) -> Self {
        self.round = r;
        self
    }
    pub fn faint(mut self, k: f32) -> Self {
        self.inks.iter_mut().for_each(|c| c.a *= k);
        self
    }
    pub fn size(mut self, w: impl Into<Length>, h: impl Into<Length>) -> Self {
        (self.width, self.height) = (w.into(), h.into());
        self
    }
    pub fn live(mut self, on: bool) -> Self {
        self.live = on;
        self
    }
    pub fn paint(&self, r: &mut Renderer, bounds: Rectangle) {
        if bounds.width < 1.0 || bounds.height < 1.0 {
            return;
        }
        static START: OnceLock<Instant> = OnceLock::new();
        let (mut f, seen) = ([0.0f32; FLOATS], iced_wgpu::fading::seen() * arrived());
        // Kind and visibility share a number. Fading each ink instead would leave the pictures
        // with several layers visible for longer than the rest.
        f[4] = self.kind as u8 as f32 + seen * 0.5;
        f[6] = if self.live {
            START.get_or_init(Instant::now).elapsed().as_secs_f32() % 3600.0
        } else {
            0.0
        };
        f[7] = self.round;
        f[8..16].copy_from_slice(&self.p);
        for (i, c) in self.inks.iter().enumerate() {
            f[16 + i * 4..20 + i * 4].copy_from_slice(&[c.r, c.g, c.b, c.a]);
        }
        if self.live {
            let levels = crate::ui::viz::levels();
            if !levels.is_empty() {
                for (i, slot) in f[48..].iter_mut().enumerate() {
                    *slot = levels[i * levels.len() / 32].clamp(0.0, 1.0);
                }
            }
        }
        r.draw_primitive(bounds, Sheet { floats: Box::new(f), slot: AtomicU32::new(0) });
    }
}

impl Widget<Message, Theme, Renderer> for Scene {
    fn size(&self) -> Size<Length> {
        Size::new(self.width, self.height)
    }
    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::atomic(limits, self.width, self.height)
    }
    fn update(
        &mut self,
        _: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        _: mouse::Cursor,
        _: &Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let waits =
            arrived() < 1.0 && matches!(event, Event::Window(window::Event::RedrawRequested(_)));
        if waits {
            shell.request_redraw();
        }
        if self.live && layout.bounds().intersects(viewport) {
            if let Some(a) = crate::ui::viz::beat(true, event) {
                shell.request_redraw_at(a.into_inner().1);
            }
        }
    }
    fn draw(
        &self,
        _: &Tree,
        r: &mut Renderer,
        _: &Theme,
        _: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        if layout.bounds().intersects(viewport) {
            self.paint(r, layout.bounds());
        }
    }
}

impl<'a> From<Scene> for Element<'a, Message> {
    fn from(s: Scene) -> Self {
        Element::new(s)
    }
}

const FLOATS: usize = 80;
const BYTES: u64 = (FLOATS * 4) as u64;

#[derive(Debug)]
struct Sheet {
    floats: Box<[f32; FLOATS]>,
    slot: AtomicU32,
}

/// Set once the shader is ready, for the whole program.
static READY: OnceLock<Instant> = OnceLock::new();
static ASKED: OnceLock<Instant> = OnceLock::new();

/// Fades the pictures in if they had to wait for the shader. 1 when it was quick.
fn arrived() -> f32 {
    match (ASKED.get(), READY.get()) {
        (Some(a), Some(r)) if *r - *a > std::time::Duration::from_millis(90) => {
            (r.elapsed().as_secs_f32() / 0.35).min(1.0)
        }
        (_, Some(_)) => 1.0,
        _ => 0.0,
    }
}

struct Press {
    pipeline: Arc<OnceLock<wgpu::RenderPipeline>>,
    layout: wgpu::BindGroupLayout,
    buffer: wgpu::Buffer,
    group: wgpu::BindGroup,
    step: u64,
    room: u32,
    used: u32,
    written: Vec<u8>,
}

fn hold(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    size: u64,
) -> (wgpu::Buffer, wgpu::BindGroup) {
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("duskytunes scenes"),
        size,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("duskytunes scenes"),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer: &buffer,
                offset: 0,
                size: wgpu::BufferSize::new(BYTES),
            }),
        }],
    });
    (buffer, group)
}

impl Pipeline for Press {
    fn new(device: &wgpu::Device, _: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("duskytunes scenes"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: wgpu::BufferSize::new(BYTES),
                },
                count: None,
            }],
        });
        let all = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("duskytunes scenes"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        // The very first time, before the graphics driver knows it, this takes about a second. The
        // window must not stand still for that.
        let pipeline = Arc::new(OnceLock::new());
        let (slot, gpu) = (pipeline.clone(), device.clone());
        ASKED.get_or_init(Instant::now);
        std::thread::spawn(move || {
            let device = gpu;
            let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("duskytunes scenes"),
                source: wgpu::ShaderSource::Wgsl(include_str!("scene.wgsl").into()),
            });
            let made = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("duskytunes scenes"),
                layout: Some(&all),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
                cache: None,
            });
            let _ = slot.set(made);
            READY.get_or_init(Instant::now);
        });
        let least = device.limits().min_uniform_buffer_offset_alignment as u64;
        let (step, room) = (BYTES.next_multiple_of(least.max(16)), 32);
        let (buffer, group) = hold(device, &layout, step * room as u64);
        Press { pipeline, layout, buffer, group, step, room, used: 0, written: Vec::new() }
    }
    fn trim(&mut self) {
        self.used = 0;
        self.written.clear();
    }
}

impl Primitive for Sheet {
    type Pipeline = Press;

    fn prepare(
        &self,
        press: &mut Press,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        bounds: &Rectangle,
        viewport: &Viewport,
    ) {
        if press.used == press.room {
            press.room *= 2;
            let size = press.step * press.room as u64;
            (press.buffer, press.group) = hold(device, &press.layout, size);
            queue.write_buffer(&press.buffer, 0, &press.written);
        }
        let k = viewport.scale_factor() as f32;
        let mut f = *self.floats;
        f[..4].copy_from_slice(&[bounds.x * k, bounds.y * k, bounds.width * k, bounds.height * k]);
        f[5] = k;
        let from = press.written.len();
        press.written.extend(f.iter().flat_map(|v| v.to_ne_bytes()));
        press.written.resize(from + press.step as usize, 0);
        queue.write_buffer(&press.buffer, from as u64, &press.written[from..]);
        self.slot.store(press.used, Ordering::Relaxed);
        press.used += 1;
    }

    fn draw(&self, press: &Press, pass: &mut wgpu::RenderPass<'_>) -> bool {
        let at = self.slot.load(Ordering::Relaxed) as u64 * press.step;
        let Some(pipeline) = press.pipeline.get() else { return true };
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &press.group, &[at as u32]);
        pass.draw(0..3, 0..1);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_picture_has_its_place_in_the_shader() {
        let text = include_str!("scene.wgsl");
        for k in 0..Kind::Tap as u8 {
            assert!(text.contains(&format!("case {k}:")), "{k}");
        }
        assert_eq!(FLOATS, 4 * (4 + 8 + 8));
    }
    /// A shader mistake would otherwise only show by crashing the window.
    #[test]
    fn the_shader_is_sound() {
        let module = naga::front::wgsl::parse_str(include_str!("scene.wgsl")).expect("it reads");
        let (flags, can) = (naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all());
        naga::valid::Validator::new(flags, can).validate(&module).expect("it is valid");
    }
}

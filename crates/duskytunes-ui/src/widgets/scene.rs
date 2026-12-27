//! Backgrounds drawn by the graphics card (comic rays, the arcade landscape, ink mountains). No
//! pictures have to be kept in memory. The shaders are in `scenes`: one book of pictures for the
//! first eight interfaces and one for each of the others, compiled when it is first needed.

use crate::app::Message;
use crate::face::{self, Face};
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

/// The order counts: those of the first book are found by their place in this list.
/// What each picture's numbers mean is written next to its function in `scenes`.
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
    Sign,
    Open,
    Blade,
    Stroke,
    Tap,
    Heart,
    Track,
    Net,
    Ticket,
    Run,
    Sky,
    Dial,
    Figure,
    Plate,
    Moon,
    Ruler,
    Star,
    Comet,
    Grid,
    Snap,
    Note,
    Tape,
    Mixtape,
    Pen,
    Squiggle,
    Marker,
    Pencil,
    Flick,
    Film,
    Hatch,
    Fan,
    Gilt,
    Door,
    Gems,
    Gem,
    Gauge,
    Beams,
    Tower,
    Ornament,
    Floor,
    Mark,
}

/// The interfaces that share the first book.
const FIRST: usize = 8;
/// The last two have the signs of all interfaces, and small pictures of the later ones for the
/// settings.
const BOOKS: usize = Face::ALL.len() - FIRST + 3;
fn book(i: usize) -> &'static str {
    macro_rules! bound {
        ($f:literal) => {
            concat!(include_str!("scenes/common.wgsl"), include_str!(concat!("scenes/", $f)))
        };
    }
    match i {
        0 => bound!("first.wgsl"),
        1 => bound!("metro.wgsl"),
        2 => bound!("cosmos.wgsl"),
        3 => bound!("scrapbook.wgsl"),
        4 => bound!("deco.wgsl"),
        i if i == BOOKS - 2 => bound!("signs.wgsl"),
        _ => bound!("marks.wgsl"),
    }
}

impl Kind {
    /// Its book and its number in there. Every book has the first four itself.
    fn place(self) -> (usize, u8) {
        let own = (face::now() as usize + 1).saturating_sub(FIRST);
        match self {
            Kind::Tap if own > 0 => (own, 0),
            Kind::Heart if own > 0 => (own, 1),
            Kind::Open if own > 0 => (own, 2),
            Kind::Sign => (BOOKS - 2, 0),
            Kind::Floor => (BOOKS - 2, 1),
            Kind::Track => (1, 4),
            Kind::Net => (1, 5),
            Kind::Ticket => (1, 6),
            Kind::Run => (1, 7),
            Kind::Sky => (2, 4),
            Kind::Dial => (2, 5),
            Kind::Figure => (2, 6),
            Kind::Plate => (2, 7),
            Kind::Moon => (2, 8),
            Kind::Ruler => (2, 9),
            Kind::Star => (2, 10),
            Kind::Comet => (2, 11),
            Kind::Grid => (3, 4),
            Kind::Snap => (3, 5),
            Kind::Note => (3, 6),
            Kind::Tape => (3, 7),
            Kind::Mixtape => (3, 8),
            Kind::Pen => (3, 9),
            Kind::Squiggle => (3, 10),
            Kind::Marker => (3, 11),
            Kind::Pencil => (3, 12),
            Kind::Flick => (3, 13),
            Kind::Film => (3, 14),
            Kind::Hatch => (3, 15),
            Kind::Fan => (4, 4),
            Kind::Gilt => (4, 5),
            Kind::Door => (4, 6),
            Kind::Gems => (4, 7),
            Kind::Gem => (4, 8),
            Kind::Gauge => (4, 9),
            Kind::Beams => (4, 10),
            Kind::Tower => (4, 11),
            Kind::Ornament => (4, 12),
            Kind::Mark => (BOOKS - 1, 0),
            _ => (0, self as u8),
        }
    }
}

/// True while the picture still waits for its shader.
pub fn waits(kind: Kind) -> bool {
    arrived(kind.place().0) < 1.0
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

/// Stars joined by a line, at most twelve. The places go where the other pictures have more colours.
pub fn figure(at: &[iced::Point], p: [f32; 7], [line, stars]: [Color; 2]) -> Scene {
    let at = &at[..at.len().min(12)];
    let [drawn, size, thick, dots, loud, fades, ahead] = p;
    let all = [at.len() as f32, drawn, size, thick, dots, loud, fades, ahead];
    let mut s = scene(Kind::Figure, &all, &[line, stars]);
    for (two, slot) in at.chunks(2).zip(&mut s.inks[2..]) {
        let b = two.get(1).unwrap_or(&two[0]);
        *slot = Color { r: two[0].x, g: two[0].y, b: b.x, a: b.y };
    }
    s
}

impl Scene {
    /// Below 0 the corners have a step.
    pub fn round(mut self, r: f32) -> Self {
        self.round = r;
        self
    }
    /// Changes one of its numbers.
    pub fn with(mut self, i: usize, v: f32) -> Self {
        self.p[i] = v;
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
        let (book, number) = self.kind.place();
        let (mut f, seen) = ([0.0f32; FLOATS], iced_wgpu::fading::seen() * arrived(book));
        // Kind and visibility share a number. Fading each ink instead would leave the pictures
        // with several layers visible for longer than the rest.
        f[4] = number as f32 + seen * 0.5;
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
        r.draw_primitive(bounds, Sheet { book, floats: Box::new(f), slot: AtomicU32::new(0) });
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
        if !layout.bounds().intersects(viewport) {
            return;
        }
        let frame = matches!(event, Event::Window(window::Event::RedrawRequested(_)));
        if frame && waits(self.kind) {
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
    book: usize,
    floats: Box<[f32; FLOATS]>,
    slot: AtomicU32,
}

/// When each book was asked for and when it was ready, for the whole program.
static READY: [OnceLock<Instant>; BOOKS] = [const { OnceLock::new() }; BOOKS];
static ASKED: [OnceLock<Instant>; BOOKS] = [const { OnceLock::new() }; BOOKS];

/// Fades the pictures in if they had to wait for the shader. 1 when it was quick.
fn arrived(book: usize) -> f32 {
    match (ASKED[book].get(), READY[book].get()) {
        (Some(a), Some(r)) if *r - *a > std::time::Duration::from_millis(90) => {
            (r.elapsed().as_secs_f32() / 0.35).min(1.0)
        }
        (_, Some(_)) => 1.0,
        _ => 0.0,
    }
}

struct Press {
    books: [Option<Arc<OnceLock<wgpu::RenderPipeline>>>; BOOKS],
    format: wgpu::TextureFormat,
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

impl Press {
    fn open(&mut self, i: usize, device: &wgpu::Device) {
        if self.books[i].is_some() {
            return;
        }
        let all = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("duskytunes scenes"),
            bind_group_layouts: &[&self.layout],
            push_constant_ranges: &[],
        });
        // The very first time, before the graphics driver knows it, this takes about a second. The
        // window must not stand still for that.
        let pipeline = Arc::new(OnceLock::new());
        self.books[i] = Some(pipeline.clone());
        let (slot, gpu) = (pipeline, device.clone());
        let format = self.format;
        ASKED[i].get_or_init(Instant::now);
        std::thread::spawn(move || {
            let device = gpu;
            let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("duskytunes scenes"),
                source: wgpu::ShaderSource::Wgsl(book(i).into()),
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
            READY[i].get_or_init(Instant::now);
        });
    }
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
        let least = device.limits().min_uniform_buffer_offset_alignment as u64;
        let (step, room) = (BYTES.next_multiple_of(least.max(16)), 32);
        let (buffer, group) = hold(device, &layout, step * room as u64);
        Press {
            books: [const { None }; BOOKS],
            format,
            layout,
            buffer,
            group,
            step,
            room,
            used: 0,
            written: Vec::new(),
        }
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
        press.open(self.book, device);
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
        let Some(pipeline) = press.books[self.book].as_ref().and_then(|b| b.get()) else {
            return true;
        };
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
        let text = include_str!("scenes/first.wgsl");
        // The signs have a book of their own.
        for k in (0..Kind::Heart as u8).filter(|k| *k != Kind::Sign as u8) {
            assert!(text.contains(&format!("case {k}:")), "{k}");
        }
        assert_eq!(FLOATS, 4 * (4 + 8 + 8));
        assert_eq!(Face::Ink as usize, FIRST - 1);
    }
    /// A shader mistake would otherwise only show by crashing the window.
    #[test]
    fn the_shaders_are_sound() {
        for i in 0..BOOKS {
            let module = naga::front::wgsl::parse_str(book(i));
            let module = module.unwrap_or_else(|e| panic!("{i}: {}", e.emit_to_string(book(i))));
            let (flags, can) =
                (naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all());
            let mut check = naga::valid::Validator::new(flags, can);
            check.validate(&module).unwrap_or_else(|e| panic!("{i}: {e:?}"));
        }
    }
    #[test]
    fn a_later_interface_has_its_own_book() {
        for f in Face::ALL {
            face::put_on(f);
            let own = (f as usize + 1).saturating_sub(FIRST);
            for k in [Kind::Tap, Kind::Heart, Kind::Open] {
                assert_eq!(k.place().0, own);
            }
        }
    }
}

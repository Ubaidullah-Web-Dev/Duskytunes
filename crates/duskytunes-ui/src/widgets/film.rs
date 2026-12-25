//! The moving picture of a music video. A helper process (`crates/player/src/video.rs`) draws it
//! into shared memory; from there it goes to the graphics card as it is, once for each new picture,
//! and into whatever place asks for it. While no video is on, nothing of this exists.

use iced::border::Radius;
use iced::{Rectangle, Renderer};
use iced_wgpu::graphics::{color, Viewport};
use iced_wgpu::primitive::{Pipeline, Primitive, Renderer as _};
use iced_wgpu::wgpu;
use std::os::fd::AsRawFd;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// As the helper writes it: see `HEAD`, `MAGIC` and `PICTURES` there.
const HEAD: usize = 64;
const MAGIC: u32 = 0x4456_4944;
const PICTURES: usize = 3;

/// The shared memory, given back when nobody shows it any more.
#[derive(Debug)]
pub struct Reel {
    map: *mut libc::c_void,
    len: usize,
    /// How far apart the pictures lie.
    step: usize,
}
// The memory is only read, and what may change meanwhile is read as atomics.
unsafe impl Send for Reel {}
unsafe impl Sync for Reel {}
impl Drop for Reel {
    fn drop(&mut self) {
        unsafe { libc::munmap(self.map, self.len) };
    }
}

#[derive(Debug, Clone, Copy)]
struct Shot {
    w: u32,
    h: u32,
    line: u32,
    slot: usize,
    count: u32,
}

impl Reel {
    /// The file the helper made for pictures of up to `w` by `h`.
    pub fn open(file: &std::path::Path, w: usize, h: usize) -> Option<Reel> {
        let f = std::fs::File::open(file).ok()?;
        let len = f.metadata().ok()?.len() as usize;
        let step = (w * 4).next_multiple_of(64) * h;
        if len < HEAD + PICTURES * step {
            return None;
        }
        let map = unsafe {
            let how = (libc::PROT_READ, libc::MAP_SHARED);
            libc::mmap(std::ptr::null_mut(), len, how.0, how.1, f.as_raw_fd(), 0)
        };
        if map == libc::MAP_FAILED {
            return None;
        }
        let reel = Reel { map, len, step };
        (reel.head(0) == MAGIC).then_some(reel)
    }
    fn head(&self, i: usize) -> u32 {
        unsafe { &*(self.map as *const AtomicU32).add(i) }.load(Ordering::Acquire)
    }
    fn shot(&self) -> Option<Shot> {
        let count = self.head(5);
        let s = Shot {
            w: self.head(1),
            h: self.head(2),
            line: self.head(3),
            slot: self.head(4) as usize,
            count,
        };
        // Numbers from another process are not taken on trust.
        let fits = s.slot < PICTURES
            && (2..=4096).contains(&s.w)
            && (2..=4096).contains(&s.h)
            && s.line >= s.w * 4
            && s.line as usize * s.h as usize <= self.step;
        (count > 0 && fits).then_some(s)
    }
    fn bytes(&self, s: Shot) -> &[u8] {
        let at = HEAD + s.slot * self.step;
        unsafe {
            let from = (self.map as *const u8).add(at);
            std::slice::from_raw_parts(from, s.line as usize * s.h as usize)
        }
    }
    fn fps(&self) -> f32 {
        let f = self.head(6) as f32 / 1000.0;
        if (5.0..=60.0).contains(&f) {
            f
        } else {
            30.0
        }
    }
}

static REEL: Mutex<Option<Arc<Reel>>> = Mutex::new(None);
static MOVING: AtomicBool = AtomicBool::new(false);
/// When a place last asked for it, in ms since the first time.
static SEEN: AtomicU64 = AtomicU64::new(0);

fn clock() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}
fn reel() -> Option<Arc<Reel>> {
    REEL.lock().ok()?.clone()
}

/// What is shown from now on.
pub fn put(r: Option<Reel>) {
    if let Ok(mut at) = REEL.lock() {
        *at = r.map(Arc::new);
    }
    SEEN.store(clock(), Ordering::Relaxed);
}
/// There is a picture.
pub fn here() -> bool {
    reel().is_some_and(|r| r.shot().is_some())
}
/// Whether the song plays, and with it the video.
pub fn moves(on: bool) {
    MOVING.store(on, Ordering::Relaxed);
}
/// How long nobody has looked at it.
pub fn unseen() -> Duration {
    Duration::from_millis(clock().saturating_sub(SEEN.load(Ordering::Relaxed)))
}
/// A place shows it: when to draw the next picture.
pub fn beat(now: Instant) -> Instant {
    SEEN.store(clock(), Ordering::Relaxed);
    now + match reel() {
        Some(r) if MOVING.load(Ordering::Relaxed) => Duration::from_secs_f32(0.98 / r.fps()),
        // Waiting for the first one, or for the one a seek brings.
        _ => Duration::from_millis(120),
    }
}

/// Draws the newest picture into `b`, clear by `a`; `whole` leaves black where it does not fit.
pub fn paint(r: &mut Renderer, b: Rectangle, radius: Radius, a: f32, whole: bool) {
    if b.width < 1.0 || b.height < 1.0 {
        return;
    }
    let Some(reel) = reel() else { return };
    let corners = [radius.top_left, radius.top_right, radius.bottom_right, radius.bottom_left];
    r.draw_primitive(b, Picture { reel, corners, a, whole, slot: AtomicU32::new(0) });
}

#[derive(Debug)]
struct Picture {
    reel: Arc<Reel>,
    corners: [f32; 4],
    a: f32,
    whole: bool,
    slot: AtomicU32,
}

const BYTES: u64 = 48;
/// More places than ever show it at once.
const PLACES: u32 = 8;

/// What a small program over one picture needs on the graphics card.
pub struct Press {
    pipeline: wgpu::RenderPipeline,
    skin: wgpu::BindGroupLayout,
    soft: wgpu::Sampler,
    buffer: wgpu::Buffer,
    group: wgpu::BindGroup,
    step: u64,
}

/// How a picture's bytes are meant.
const FORMAT: wgpu::TextureFormat = if color::GAMMA_CORRECTION {
    wgpu::TextureFormat::Rgba8UnormSrgb
} else {
    wgpu::TextureFormat::Rgba8Unorm
};

impl Press {
    /// `source` finds its numbers (`bytes` of them) in group 0, the picture and its sampler in 1.
    pub fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        source: &'static str,
        bytes: u64,
        places: u32,
    ) -> Press {
        let label = Some("duskytunes film");
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label,
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let numbers = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label,
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: wgpu::BufferSize::new(bytes),
                },
                count: None,
            }],
        });
        let skin = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label,
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let all = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label,
            bind_group_layouts: &[&numbers, &skin],
            push_constant_ranges: &[],
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label,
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
        let least = device.limits().min_uniform_buffer_offset_alignment as u64;
        let step = bytes.next_multiple_of(least.max(16));
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label,
            size: step * places as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label,
            layout: &numbers,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &buffer,
                    offset: 0,
                    size: wgpu::BufferSize::new(bytes),
                }),
            }],
        });
        let soft = device.create_sampler(&wgpu::SamplerDescriptor {
            label,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Press { pipeline, skin, soft, buffer, group, step }
    }
    /// An empty picture of that size, and how the program gets at it.
    pub fn picture(
        &self,
        device: &wgpu::Device,
        size: wgpu::Extent3d,
    ) -> (wgpu::Texture, wgpu::BindGroup) {
        let label = Some("duskytunes film");
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label,
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let skin = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label,
            layout: &self.skin,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.soft),
                },
            ],
        });
        (texture, skin)
    }
    pub fn numbers(&self, queue: &wgpu::Queue, slot: u32, numbers: &[f32]) {
        let bytes: Vec<u8> = numbers.iter().flat_map(|v| v.to_ne_bytes()).collect();
        queue.write_buffer(&self.buffer, slot as u64 * self.step, &bytes);
    }
    pub fn draw(&self, slot: u32, skin: &wgpu::BindGroup, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.group, &[(slot as u64 * self.step) as u32]);
        pass.set_bind_group(1, skin, &[]);
        pass.draw(0..3, 0..1);
    }
}

struct Screen {
    press: Press,
    used: u32,
    film: Option<(wgpu::Texture, wgpu::BindGroup, *const Reel, u32)>,
    /// Frames since it was last drawn.
    idle: u32,
}
// The pointer only tells one reel from the next; it is never followed.
unsafe impl Send for Screen {}
unsafe impl Sync for Screen {}

impl Pipeline for Screen {
    fn new(device: &wgpu::Device, _: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let press = Press::new(device, format, include_str!("film.wgsl"), BYTES, PLACES);
        Screen { press, used: 0, film: None, idle: 0 }
    }
    fn trim(&mut self) {
        self.idle = if self.used > 0 { 0 } else { self.idle + 1 };
        self.used = 0;
        if self.idle > 2 {
            self.film = None;
        }
    }
}

impl Primitive for Picture {
    type Pipeline = Screen;

    fn prepare(
        &self,
        screen: &mut Screen,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        bounds: &Rectangle,
        viewport: &Viewport,
    ) {
        let slot = screen.used.min(PLACES - 1);
        self.slot.store(slot, Ordering::Relaxed);
        screen.used += 1;
        let Some(shot) = self.reel.shot() else { return };
        let me = Arc::as_ptr(&self.reel);
        let size = wgpu::Extent3d { width: shot.w, height: shot.h, depth_or_array_layers: 1 };
        if screen.film.as_ref().is_none_or(|f| f.0.size() != size) {
            let (texture, skin) = screen.press.picture(device, size);
            screen.film = Some((texture, skin, std::ptr::null(), 0));
        }
        if let Some((texture, _, of, count)) = &mut screen.film {
            if (*of, *count) != (me, shot.count) {
                (*of, *count) = (me, shot.count);
                queue.write_texture(
                    texture.as_image_copy(),
                    self.reel.bytes(shot),
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(shot.line),
                        rows_per_image: None,
                    },
                    size,
                );
            }
        }
        let k = viewport.scale_factor() as f32;
        let [tl, tr, br, bl] = self.corners;
        let numbers: [f32; 12] = [
            bounds.x * k,
            bounds.y * k,
            bounds.width * k,
            bounds.height * k,
            tl,
            tr,
            br,
            bl,
            k,
            self.a,
            shot.w as f32 / shot.h as f32,
            self.whole as u8 as f32,
        ];
        screen.press.numbers(queue, slot, &numbers);
    }

    fn draw(&self, screen: &Screen, pass: &mut wgpu::RenderPass<'_>) -> bool {
        let Some((_, skin, ..)) = &screen.film else { return true };
        screen.press.draw(self.slot.load(Ordering::Relaxed), skin, pass);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_shader_is_sound() {
        let module = naga::front::wgsl::parse_str(include_str!("film.wgsl")).expect("it reads");
        let (flags, can) = (naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all());
        naga::valid::Validator::new(flags, can).validate(&module).expect("it is valid");
    }
    #[test]
    fn only_a_sound_reel_is_shown() {
        let file = std::env::temp_dir().join(format!("dt-reel-{}", std::process::id()));
        let line = (64usize * 4).next_multiple_of(64);
        let mut b = vec![0u8; HEAD + PICTURES * line * 36];
        let put = |b: &mut Vec<u8>, i: usize, v: u32| {
            b[i * 4..i * 4 + 4].copy_from_slice(&v.to_ne_bytes());
        };
        std::fs::write(&file, &b).unwrap();
        assert!(Reel::open(&file, 64, 36).is_none(), "nobody has drawn yet");
        for (i, v) in [MAGIC, 64, 36, line as u32, 1, 1, 25000].into_iter().enumerate() {
            put(&mut b, i, v);
        }
        b[HEAD + line * 36] = 7;
        std::fs::write(&file, &b).unwrap();
        assert!(Reel::open(&file, 640, 360).is_none(), "too small for that");
        let r = Reel::open(&file, 64, 36).unwrap();
        let s = r.shot().unwrap();
        assert_eq!((r.bytes(s).len(), r.bytes(s)[0], r.fps()), (line * 36, 7, 25.0));
        put(&mut b, 1, 5000);
        std::fs::write(&file, &b).unwrap();
        assert!(Reel::open(&file, 64, 36).unwrap().shot().is_none(), "larger than its place");
        let _ = std::fs::remove_file(file);
    }
}

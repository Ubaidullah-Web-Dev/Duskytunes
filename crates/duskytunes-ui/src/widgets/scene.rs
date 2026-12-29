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
use iced_wgpu::posing;
use iced_wgpu::primitive::{Pipeline, Primitive, Renderer as _};
use iced_wgpu::wgpu;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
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
    Wall,
    Thing,
    Meter,
    Ants,
    Lens,
    Holes,
    Clap,
    Ray,
    Watch,
    Tally,
    Hands,
    Bezel,
    Strap,
    Scale,
    Rosette,
    Lap,
    Case,
    Circuit,
    Racer,
    Straight,
    Slant,
    Revs,
    Tyre,
    Leaf,
    Spread,
    Suit,
    Chips,
    Stack,
    Chip,
    Lattice,
    Paper,
    Draft,
    Edges,
    Dim,
    Rule,
    Caliper,
    Hub,
    Section,
    Round,
    Crossed,
    Contact,
    Shade,
    Ridge,
    Solid,
    Sift,
    Toggle,
    Veil,
    Crowd,
    Swell,
    Ring,
    Stream,
    Rim,
    Strand,
    Blob,
    Bead,
    Joins,
    Wet,
    Spreads,
    Splash,
    Column,
    Flow,
    Room,
    Hung,
    Visit,
    Nail,
    Work,
    Beam,
    Dimmer,
    Lamps,
    Plinth,
    Medal,
    Pool,
    Bound,
    Water,
    Deck,
    Raft,
    Towel,
    Lane,
    Buoys,
    Basin,
    Lifebuoy,
    Wash,
    Paddling,
    Filled,
    Plank,
    Dive,
    Around,
    Rack,
    Hull,
    Runway,
    Thrust,
    Trunk,
    Belt,
    Porthole,
    Pass,
    Gate,
    Terminal,
    Tarmac,
    Turned,
    Flap,
    Arrow,
    Heap,
    Passing,
    Luggage,
    Lacquer,
    Keys,
    Stand,
    Score,
    Medallion,
    Ivory,
    Strings,
    Pedal,
    Hammer,
    Lid,
    Chord,
    Gleam,
    Stave,
    Swing,
    Sharp,
    Range,
    Air,
    Route,
    Drift,
    Fold,
    Patch,
    Post,
    Prints,
    Link,
    Cord,
    Blaze,
    Tops,
    Gust,
    Pennant,
    Crest,
    Slab,
    Shine,
    Shaft,
    Hoop,
    Floor,
    Mark,
}

/// The interfaces that share the first book.
const FIRST: usize = 8;
/// The last three have the room of the moving lyrics, the signs of all interfaces, and small pictures
/// of the later ones for the settings.
const BOOKS: usize = Face::ALL.len() - FIRST + 4;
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
        5 => bound!("desktop.wgsl"),
        6 => bound!("cinema.wgsl"),
        7 => bound!("chrono.wgsl"),
        8 => bound!("prix.wgsl"),
        9 => bound!("cards.wgsl"),
        10 => bound!("blueprint.wgsl"),
        11 => bound!("dither.wgsl"),
        12 => bound!("mercury.wgsl"),
        13 => bound!("gallery.wgsl"),
        14 => bound!("pool.wgsl"),
        15 => bound!("departures.wgsl"),
        16 => bound!("piano.wgsl"),
        17 => bound!("summit.wgsl"),
        i if i == BOOKS - 3 => bound!("stage.wgsl"),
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
            Kind::Wall => (5, 4),
            Kind::Thing => (5, 5),
            Kind::Meter => (5, 6),
            Kind::Ants => (5, 7),
            Kind::Lens => (6, 4),
            Kind::Holes => (6, 5),
            Kind::Clap => (6, 6),
            Kind::Ray => (6, 7),
            Kind::Watch => (7, 4),
            Kind::Hands => (7, 5),
            Kind::Bezel => (7, 6),
            Kind::Strap => (7, 7),
            Kind::Scale => (7, 8),
            Kind::Rosette => (7, 9),
            Kind::Lap => (7, 10),
            Kind::Case => (7, 11),
            Kind::Tally => (7, 12),
            Kind::Circuit => (8, 4),
            Kind::Racer => (8, 5),
            Kind::Straight => (8, 6),
            Kind::Slant => (8, 7),
            Kind::Revs => (8, 8),
            Kind::Tyre => (8, 9),
            Kind::Leaf => (9, 4),
            Kind::Spread => (9, 5),
            Kind::Suit => (9, 6),
            Kind::Chips => (9, 7),
            Kind::Stack => (9, 8),
            Kind::Chip => (9, 9),
            Kind::Lattice => (9, 10),
            Kind::Paper => (10, 4),
            Kind::Draft => (10, 5),
            Kind::Edges => (10, 6),
            Kind::Dim => (10, 7),
            Kind::Rule => (10, 8),
            Kind::Caliper => (10, 9),
            Kind::Hub => (10, 10),
            Kind::Section => (10, 11),
            Kind::Round => (10, 12),
            Kind::Crossed => (10, 13),
            Kind::Contact => (10, 14),
            Kind::Shade => (11, 4),
            Kind::Ridge => (11, 5),
            Kind::Solid => (11, 6),
            Kind::Sift => (11, 7),
            Kind::Toggle => (11, 8),
            Kind::Veil => (11, 9),
            Kind::Crowd => (11, 10),
            Kind::Swell => (11, 11),
            Kind::Ring => (12, 4),
            Kind::Stream => (12, 5),
            Kind::Rim => (12, 6),
            Kind::Strand => (12, 7),
            Kind::Blob => (12, 8),
            Kind::Bead => (12, 9),
            Kind::Joins => (12, 10),
            Kind::Wet => (12, 11),
            Kind::Spreads => (12, 12),
            Kind::Splash => (12, 13),
            Kind::Column => (12, 14),
            Kind::Flow => (12, 15),
            Kind::Room => (13, 4),
            Kind::Hung => (13, 5),
            Kind::Visit => (13, 6),
            Kind::Nail => (13, 7),
            Kind::Work => (13, 8),
            Kind::Beam => (13, 9),
            Kind::Dimmer => (13, 10),
            Kind::Lamps => (13, 11),
            Kind::Plinth => (13, 12),
            Kind::Medal => (13, 13),
            Kind::Pool => (13, 14),
            Kind::Bound => (13, 15),
            Kind::Water => (14, 4),
            Kind::Deck => (14, 5),
            Kind::Raft => (14, 6),
            Kind::Towel => (14, 7),
            Kind::Lane => (14, 8),
            Kind::Buoys => (14, 9),
            Kind::Basin => (14, 10),
            Kind::Lifebuoy => (14, 11),
            Kind::Wash => (14, 12),
            Kind::Paddling => (14, 13),
            Kind::Filled => (14, 14),
            Kind::Plank => (14, 15),
            Kind::Dive => (14, 16),
            Kind::Around => (14, 17),
            Kind::Rack => (15, 4),
            Kind::Hull => (15, 5),
            Kind::Runway => (15, 6),
            Kind::Thrust => (15, 7),
            Kind::Trunk => (15, 8),
            Kind::Belt => (15, 9),
            Kind::Porthole => (15, 10),
            Kind::Pass => (15, 11),
            Kind::Gate => (15, 12),
            Kind::Terminal => (15, 13),
            Kind::Tarmac => (15, 14),
            Kind::Turned => (15, 15),
            Kind::Flap => (15, 16),
            Kind::Arrow => (15, 17),
            Kind::Heap => (15, 18),
            Kind::Passing => (15, 19),
            Kind::Luggage => (15, 20),
            Kind::Lacquer => (16, 4),
            Kind::Keys => (16, 5),
            Kind::Stand => (16, 6),
            Kind::Score => (16, 7),
            Kind::Medallion => (16, 8),
            Kind::Ivory => (16, 9),
            Kind::Strings => (16, 10),
            Kind::Pedal => (16, 11),
            Kind::Hammer => (16, 12),
            Kind::Lid => (16, 13),
            Kind::Chord => (16, 14),
            Kind::Gleam => (16, 15),
            Kind::Stave => (16, 16),
            Kind::Swing => (16, 17),
            Kind::Sharp => (16, 18),
            Kind::Range => (17, 4),
            Kind::Air => (17, 5),
            Kind::Route => (17, 6),
            Kind::Drift => (17, 7),
            Kind::Fold => (17, 8),
            Kind::Patch => (17, 9),
            Kind::Post => (17, 10),
            Kind::Prints => (17, 11),
            Kind::Link => (17, 12),
            Kind::Cord => (17, 13),
            Kind::Blaze => (17, 14),
            Kind::Tops => (17, 15),
            Kind::Gust => (17, 16),
            Kind::Pennant => (17, 17),
            Kind::Crest => (17, 18),
            Kind::Slab => (BOOKS - 3, 4),
            Kind::Shine => (BOOKS - 3, 5),
            Kind::Shaft => (BOOKS - 3, 6),
            Kind::Hoop => (BOOKS - 3, 7),
            Kind::Mark => (BOOKS - 1, 0),
            _ => (0, self as u8),
        }
    }
}

/// Whether the pattern of an interface follows every sound, so that it needs every frame.
pub fn jumps(f: Face) -> bool {
    use Face::*;
    matches!(
        f,
        Magazine
            | Comic
            | Deco
            | Desktop
            | Cinema
            | Chrono
            | Prix
            | Cards
            | Blueprint
            | Dither
            | Mercury
            | Gallery
            | Pool
            | Departures
            | Piano
            | Summit
    )
}

/// How long a large picture that moves can stay as it is, in seconds. Nobody sees the difference
/// in what is slow, but working it out is most of what the graphics card has to do.
fn stays(kind: Kind) -> f32 {
    match kind {
        // Its grain changes twelve times in a second.
        Kind::Lens => 0.08,
        Kind::Sky => 0.066,
        // Clouds and washes.
        Kind::Floor if matches!(face::now(), Face::Ink | Face::Cosmos) => 0.066,
        // It needs every frame. Only where half the size is enough a copy still saves time.
        Kind::Floor if jumps(face::now()) => match store(kind) {
            Store::Whole => 0.0,
            _ => 0.012,
        },
        // Mist and flakes. Half as many pictures are enough for them.
        Kind::Air => 0.03,
        Kind::Hills | Kind::Land | Kind::Light | Kind::Floor | Kind::Water => 0.024,
        _ => 0.0,
    }
}

/// How a kept picture is stored. Soft things and grain look the same at half the size, which takes
/// a quarter of the memory and of the work.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Store {
    Whole,
    /// Enlarged softly.
    Half,
    /// Enlarged in hard steps, so that grain stays grain.
    Coarse,
}
fn store(kind: Kind) -> Store {
    match kind {
        Kind::Lens => Store::Coarse,
        Kind::Light | Kind::Water | Kind::Air => Store::Half,
        Kind::Floor
            if matches!(
                face::now(),
                Face::Cinema
                    | Face::Ink
                    | Face::Glass
                    | Face::Mercury
                    | Face::Gallery
                    | Face::Pool
                    | Face::Material
                    | Face::Cosmos
            ) =>
        {
            Store::Half
        }
        _ => Store::Whole,
    }
}

/// True while the picture still waits for its shader.
pub fn waits(kind: Kind) -> bool {
    arrived(kind.place().0) < 1.0
}

/// The clock of the water in Pool. It slows down with the music, so that nothing jumps when the song
/// goes on.
mod tide {
    use std::cell::Cell;
    use std::time::{Duration, Instant};

    #[derive(Clone, Copy)]
    struct Tide {
        at: f32,
        rate: f32,
        goes: bool,
        last: Option<Instant>,
    }
    thread_local! {
        static TIDE: Cell<Tide> =
            const { Cell::new(Tide { at: 40.0, rate: 0.0, goes: false, last: None }) };
    }
    pub fn set(goes: bool) {
        TIDE.with(|t| t.set(Tide { goes, ..t.get() }));
    }
    pub fn moves() -> bool {
        TIDE.with(|t| t.get().rate > 0.0)
    }
    pub fn now() -> f32 {
        TIDE.with(|t| {
            let mut v = t.get();
            let now = Instant::now();
            let gone = v.last.map_or(Duration::ZERO, |l| now.saturating_duration_since(l));
            if gone > Duration::from_millis(2) || v.last.is_none() {
                let dt = gone.as_secs_f32().min(0.05);
                let to = if v.goes { 1.0 } else { 0.0 };
                v.rate += (to - v.rate) * (1.0 - (-dt * 2.2).exp());
                if !v.goes && v.rate < 0.02 || crate::widgets::fade::still() {
                    v.rate = 0.0;
                }
                v.at = (v.at + dt * v.rate) % 36_000.0;
                v.last = Some(now);
                t.set(v);
            }
            v.at
        })
    }
}
/// Whether the water moves, or comes to rest.
pub fn flood(goes: bool) {
    tide::set(goes);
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
    more: Option<Box<[f32; 32]>>,
    lengths: Option<Box<[f32; 32]>>,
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
        more: None,
        lengths: None,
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
    /// Changes one of its colours.
    pub fn ink(mut self, i: usize, c: Color) -> Self {
        self.inks[i] = c;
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
    /// More numbers. They take the place of the sound, so such a picture cannot be live.
    pub fn more(mut self, all: [f32; 32]) -> Self {
        self.more = Some(Box::new(all));
        self
    }
    /// Even more of them, which can be there together with the sound.
    pub fn lengths(mut self, all: [f32; 32]) -> Self {
        self.lengths = Some(Box::new(all));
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
        let wet = book == Face::Pool as usize + 1 - FIRST;
        f[6] = if wet {
            tide::now()
        } else if self.live {
            START.get_or_init(Instant::now).elapsed().as_secs_f32() % 3600.0
        } else {
            0.0
        };
        f[7] = self.round;
        f[8..16].copy_from_slice(&self.p);
        for (i, c) in self.inks.iter().enumerate() {
            f[16 + i * 4..20 + i * 4].copy_from_slice(&[c.r, c.g, c.b, c.a]);
        }
        if let Some(all) = &self.more {
            f[48..80].copy_from_slice(&all[..]);
        } else if self.live {
            let levels = crate::ui::viz::flowing();
            if !levels.is_empty() {
                for (i, slot) in f[48..80].iter_mut().enumerate() {
                    *slot = levels[i * levels.len() / 32].clamp(0.0, 1.0);
                }
            }
        }
        if let Some(all) = &self.lengths {
            f[80..112].copy_from_slice(&all[..]);
        }
        let mut bounds = bounds;
        let mut stays = match self.kind {
            // Cheap enough, and a copy of a whole page would take a lot of memory.
            Kind::Deck => 0.0,
            kind if self.live || wet && tide::moves() => stays(kind),
            _ => f32::INFINITY,
        };
        if let Some(p) = posing::now() {
            // The box it is drawn into, and the picture in there. How large the picture itself is
            // stands where the place of the others does.
            let half = (bounds.width / 2.0, bounds.height / 2.0);
            let Some(b) = p.around(half).and_then(|b| b.intersection(&posing::screen())) else {
                return;
            };
            if b.width < 1.0 || b.height < 1.0 {
                return;
            }
            let mid = p.rows[2][2].max(0.02);
            for i in 0..3 {
                let w = p.rows[2][i];
                f[112 + i] = (p.rows[0][i] - b.x * w) / b.width;
                f[116 + i] = (p.rows[1][i] - b.y * w) / b.height;
                f[120 + i] = w;
            }
            (f[115], f[0], f[1]) = (1.0, bounds.width, bounds.height);
            // How much larger it is seen, so that its edges stay sharp.
            f[5] = p.rows[0][0].hypot(p.rows[1][0]) / mid;
            (bounds, stays) = (b, 0.0);
        }
        let steps =
            matches!(self.kind, Kind::Range | Kind::Air | Kind::Light | Kind::Water | Kind::Mark);
        let (slot, kept) = (AtomicU32::new(0), AtomicU64::new(0));
        r.draw_primitive(
            bounds,
            Sheet { book, floats: Box::new(f), stays, store: store(self.kind), steps, slot, kept },
        );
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
        if frame && self.kind == Kind::Water && !self.live && tide::moves() {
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

const FLOATS: usize = 124;
const BYTES: u64 = (FLOATS * 4) as u64;

#[derive(Debug)]
struct Sheet {
    book: usize,
    floats: Box<[f32; FLOATS]>,
    /// How old a kept copy of it may be.
    stays: f32,
    store: Store,
    slot: AtomicU32,
    /// Moves in whole pixels, so that its copy still fits.
    steps: bool,
    /// Which copy to show instead, 0 for none.
    kept: AtomicU64,
}

impl Sheet {
    /// The same number for the same picture. Time and music are not part of it.
    fn name(&self, f: &[f32; FLOATS]) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (self.book, f[4] as u32).hash(&mut h);
        let place = [f[0] - f[0].floor(), f[1] - f[1].floor()];
        // The ground of a bar also gets how far the song is, which is another kind of time.
        let past = if self.book == BOOKS - 2 { 9 } else { usize::MAX };
        for v in place.iter().chain(&f[2..4]).chain(&f[5..6]) {
            v.to_bits().hash(&mut h);
        }
        for (_, v) in (7..48).zip(&f[7..48]).filter(|(i, _)| *i != past) {
            v.to_bits().hash(&mut h);
        }
        // Without sound there may be something else in its place.
        if f[6] == 0.0 {
            f[48..].iter().for_each(|v| v.to_bits().hash(&mut h));
        }
        h.finish() | 1
    }
}

/// From this size on (in real pixels) a picture is kept.
const LARGE: f32 = 300_000.0;
/// A circuit takes much more work, and so do sculptures, so small ones are kept as well.
fn large(book: usize, f: &[f32; FLOATS]) -> bool {
    // The pictures of the interfaces follow rays into small scenes.
    let much = circuit(book, f) || works(book, f) || book == BOOKS - 1;
    f[2] * f[3] >= if much { 6_000.0 } else { LARGE }
}
fn works(book: usize, f: &[f32; FLOATS]) -> bool {
    // The sculptures, and the wall with its floor, which a bar has as well.
    book == 13 && matches!(f[4] as u32, 4 | 8)
}
fn circuit(book: usize, f: &[f32; FLOATS]) -> bool {
    book == 8 && f[4] as u32 == 4
}
/// How many frames a copy waits for somebody to need it again.
const FORGOTTEN: u32 = 20;

/// A finished large picture, so that it is not worked out again for every frame.
struct Copy {
    name: u64,
    made: Instant,
    unused: u32,
    size: (u32, u32),
    view: wgpu::TextureView,
    group: wgpu::BindGroup,
}
const COPY: &str = "
@group(1) @binding(0) var kept: texture_2d<f32>;
@group(1) @binding(1) var soft: sampler;
@fragment
fn copied(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    // How large it is stored. Below 0 the steps stay visible.
    let k = abs(s.a.z);
    var at = (pos.xy - floor(s.rect.xy)) * k;
    if (s.a.z < 0.0) { at = floor(at) + 0.5; }
    let size = vec2<f32>(textureDimensions(kept));
    return textureSampleLevel(kept, soft, at / size, 0.0) * fract(s.a.x) * 2.0;
}
";
/// The part of `common.wgsl` that a copy needs.
fn copying() -> String {
    let all = include_str!("scenes/common.wgsl");
    let end = all.find("fn hash").unwrap_or(all.len());
    format!("{}{COPY}", &all[..end])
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
    copier: Option<(wgpu::RenderPipeline, wgpu::BindGroupLayout)>,
    copies: Vec<Copy>,
    /// The large pictures of this frame and of the one before.
    names: [Vec<u64>; 2],
    /// Draws the copies of this frame.
    copying: Option<wgpu::CommandEncoder>,
}

/// Compiles a shader. Handed over finished where that is possible, because wgpu otherwise keeps what
/// it found out about it, which is much larger than the shader.
pub fn shader(device: &wgpu::Device, label: &str, source: &str) -> wgpu::ShaderModule {
    let can = device.features().contains(wgpu::Features::EXPERIMENTAL_PASSTHROUGH_SHADERS);
    if let Some(words) = can.then(|| finished(source)).flatten() {
        // SAFETY: naga has checked it and written it, with every index kept inside its array.
        return unsafe {
            device.create_shader_module_passthrough(wgpu::ShaderModuleDescriptorPassthrough {
                label: Some(label),
                spirv: Some(words.into()),
                ..Default::default()
            })
        };
    }
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    })
}
fn finished(source: &str) -> Option<Vec<u32>> {
    use naga::back::spv;
    use naga::proc::BoundsCheckPolicy::Restrict;
    use naga::valid::{Capabilities, ValidationFlags, Validator};
    let module = naga::front::wgsl::parse_str(source).ok()?;
    let mut judge = Validator::new(ValidationFlags::all(), Capabilities::empty());
    let info = judge.validate(&module).ok()?;
    let how = spv::Options {
        lang_version: (1, 0),
        flags: spv::WriterFlags::LABEL_VARYINGS,
        bounds_check_policies: naga::proc::BoundsCheckPolicies {
            index: Restrict,
            buffer: Restrict,
            image_load: Restrict,
            binding_array: Restrict,
        },
        // All loops here count to a number.
        force_loop_bounding: false,
        ..Default::default()
    };
    spv::write_vec(&module, &info, &how, None).ok()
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

fn printing(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    fragment: &str,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("duskytunes scenes"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(fragment),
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
    })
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
            let shader = shader(&device, "duskytunes scenes", &book(i));
            let made = printing(&device, &all, &shader, "fs", format);
            let _ = slot.set(made);
            READY[i].get_or_init(Instant::now);
        });
    }
}

impl Press {
    /// Writes the numbers of one picture and says where they are.
    fn note(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, f: &[f32; FLOATS]) -> u32 {
        if self.used == self.room {
            // Copies of this frame may already point into the old one.
            queue.write_buffer(&self.buffer, 0, &self.written);
            self.room *= 2;
            let size = self.step * self.room as u64;
            (self.buffer, self.group) = hold(device, &self.layout, size);
        }
        let from = self.written.len();
        self.written.extend(f.iter().flat_map(|v| v.to_ne_bytes()));
        self.written.resize(from + self.step as usize, 0);
        self.used += 1;
        self.used - 1
    }

    fn copier(&mut self, device: &wgpu::Device) -> &(wgpu::RenderPipeline, wgpu::BindGroupLayout) {
        let (format, first) = (self.format, &self.layout);
        self.copier.get_or_insert_with(|| {
            let second = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("duskytunes copies"),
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
                label: Some("duskytunes copies"),
                bind_group_layouts: &[first, &second],
                push_constant_ranges: &[],
            });
            let shader = shader(device, "duskytunes copies", &copying());
            (printing(device, &all, &shader, "copied", format), second)
        })
    }

    /// Makes a copy of a large picture that looks the same as in the last frame, or takes the one
    /// there is. 0 if it has to be drawn itself.
    fn keep(
        &mut self,
        sheet: &Sheet,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        f: &[f32; FLOATS],
    ) -> u64 {
        if sheet.stays <= 0.0 || !large(sheet.book, f) {
            return 0;
        }
        let half = if sheet.store == Store::Whole { 1.0 } else { 0.5 };
        // Measured from the whole pixel before, also above the upper edge.
        let part = |at: f32| at - at.floor();
        let long = |at: f32, wide: f32| ((part(at) + wide) * half).ceil() as u32;
        let size = (long(f[0], f[2]), long(f[1], f[3]));
        if size.0.max(size.1) > device.limits().max_texture_dimension_2d {
            return 0;
        }
        let name = sheet.name(f);
        self.names[0].push(name);
        let found = self.copies.iter().position(|c| c.name == name);
        if let Some(c) = found.map(|i| &mut self.copies[i]) {
            c.unused = 0;
            if c.made.elapsed().as_secs_f32() < sheet.stays {
                return name;
            }
        } else if !self.names[1].contains(&name) {
            return 0;
        }
        let ready = self.books[sheet.book].as_ref().and_then(|b| b.get()).is_some();
        if !ready {
            return 0;
        }
        let i = match found {
            Some(i) => i,
            None => {
                let old = self.copies.iter().position(|c| c.unused > 1 && c.size == size);
                let (view, group) = match old.map(|i| self.copies.swap_remove(i)) {
                    Some(c) => (c.view, c.group),
                    None => self.paper(device, size),
                };
                let made = Instant::now();
                self.copies.push(Copy { name, made, unused: 0, size, view, group });
                self.copies.len() - 1
            }
        };
        let mut own = *f;
        (own[0], own[1]) = (part(f[0]) * half, part(f[1]) * half);
        (own[2], own[3], own[5]) = (f[2] * half, f[3] * half, f[5] * half);
        own[4] = f[4].floor() + 0.5;
        let at = self.note(device, queue, &own) as u64 * self.step;
        let Some(pipeline) = self.books[sheet.book].as_ref().and_then(|b| b.get()) else {
            return 0;
        };
        let all =
            self.copying.get_or_insert_with(|| device.create_command_encoder(&Default::default()));
        let mut pass = all.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("duskytunes copies"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &self.copies[i].view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &self.group, &[at as u32]);
        pass.draw(0..3, 0..1);
        drop(pass);
        self.copies[i].made = Instant::now();
        name
    }

    fn paper(
        &mut self,
        device: &wgpu::Device,
        (width, height): (u32, u32),
    ) -> (wgpu::TextureView, wgpu::BindGroup) {
        let format = self.format;
        let view = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("duskytunes copies"),
                size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let soft = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("duskytunes copies"),
            layout: &self.copier(device).1,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&soft),
                },
            ],
        });
        (view, group)
    }
}

impl Pipeline for Press {
    fn new(device: &wgpu::Device, _: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("duskytunes scenes"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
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
            copier: None,
            copies: Vec::new(),
            names: Default::default(),
            copying: None,
        }
    }
    fn ahead(&mut self, queue: &wgpu::Queue) -> Option<wgpu::CommandBuffer> {
        if !self.written.is_empty() {
            queue.write_buffer(&self.buffer, 0, &self.written);
        }
        self.copying.take().map(|all| all.finish())
    }
    fn trim(&mut self) {
        self.used = 0;
        self.written.clear();
        self.names.swap(0, 1);
        self.names[0].clear();
        self.copies.retain_mut(|c| {
            c.unused += 1;
            c.unused < FORGOTTEN
        });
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
        let k = viewport.scale_factor();
        let mut f = *self.floats;
        f[..4].copy_from_slice(&[bounds.x * k, bounds.y * k, bounds.width * k, bounds.height * k]);
        if f[115] > 0.5 {
            // Its numbers count in points, the shader in pixels.
            (f[2], f[3], f[119]) = (self.floats[0] * k, self.floats[1] * k, k);
            for i in [112, 113, 116, 117, 120, 121] {
                f[i] /= k;
            }
            f[5] = k * self.floats[5];
        } else {
            f[5] = k;
        }
        if self.steps || circuit(self.book, &f) {
            // Always on whole pixels, so that one picture is enough while the page slides.
            (f[0], f[1]) = (f[0].round(), f[1].round());
        }
        let kept = press.keep(self, device, queue, &f);
        if kept != 0 {
            // The copy does not need the time, but how it is stored.
            f[6] = match self.store {
                Store::Whole => 1.0,
                Store::Half => 0.5,
                Store::Coarse => -0.5,
            };
        }
        self.kept.store(kept, Ordering::Relaxed);
        self.slot.store(press.note(device, queue, &f), Ordering::Relaxed);
    }

    fn draw(&self, press: &Press, pass: &mut wgpu::RenderPass<'_>) -> bool {
        let at = self.slot.load(Ordering::Relaxed) as u64 * press.step;
        let kept = self.kept.load(Ordering::Relaxed);
        let copy = press.copies.iter().find(|c| kept != 0 && c.name == kept);
        if let (Some(c), Some((copier, _))) = (copy, &press.copier) {
            pass.set_pipeline(copier);
            pass.set_bind_group(0, &press.group, &[at as u32]);
            pass.set_bind_group(1, &c.group, &[]);
            pass.draw(0..3, 0..1);
            return true;
        }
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
        assert_eq!(FLOATS, 4 * (4 + 8 + 8 + 8 + 3));
        assert_eq!(Face::Ink as usize, FIRST - 1);
    }
    /// A shader mistake would otherwise only show by crashing the window.
    #[test]
    fn the_shaders_are_sound() {
        for i in 0..=BOOKS {
            let text = if i < BOOKS { book(i).to_string() } else { copying() };
            let module = naga::front::wgsl::parse_str(&text);
            let module = module.unwrap_or_else(|e| panic!("{i}: {}", e.emit_to_string(&text)));
            let (flags, can) =
                (naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all());
            let mut check = naga::valid::Validator::new(flags, can);
            check.validate(&module).unwrap_or_else(|e| panic!("{i}: {e:?}"));
        }
    }
    #[test]
    fn a_copy_is_only_used_for_the_same_picture() {
        let sheet = |f: &[f32; FLOATS]| Sheet {
            book: 0,
            floats: Box::new(*f),
            store: Store::Whole,
            stays: 1.0,
            slot: AtomicU32::new(0),
            steps: false,
            kept: AtomicU64::new(0),
        };
        let mut f = [0.25f32; FLOATS];
        f[4] = 6.5;
        let one = sheet(&f).name(&f);
        // Later, with other music, half faded and somewhere else on the screen.
        (f[6], f[50], f[4], f[0]) = (9.0, 1.0, 6.2, 40.25);
        assert_eq!(sheet(&f).name(&f), one);
        for i in [2, 3, 5, 7, 8, 16, 47] {
            let was = std::mem::replace(&mut f[i], 0.75);
            assert_ne!(sheet(&f).name(&f), one, "{i}");
            f[i] = was;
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

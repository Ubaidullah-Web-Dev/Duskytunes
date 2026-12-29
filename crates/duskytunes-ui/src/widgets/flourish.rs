//! Each interface's own animations. `opened` uncovers a new page (Ink cuts it open, Comic uses
//! shrinking dots, Magazine turns a page). `moment` announces a new song.

use super::fade::still;
use super::scene::{scene, Kind};
use crate::face::{self, Face};
use iced::advanced::layout::{self, Layout};
use iced::advanced::text::{self, Renderer as _};
use iced::advanced::widget::{tree, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Renderer as _, Shell};
use iced::alignment::Vertical;
use iced::{
    window, Border, Color, Element, Event, Font, Length, Pixels, Point, Rectangle, Renderer, Size,
    Theme, Transformation, Vector,
};
use std::cell::Cell;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::time::{Duration, Instant};

fn key_of(k: impl Hash) -> u64 {
    let mut h = DefaultHasher::new();
    k.hash(&mut h);
    h.finish()
}

#[derive(Debug, Clone)]
enum Act {
    Page,
    Boom {
        word: String,
        at: (f32, f32),
        size: f32,
        font: Font,
    },
    Stage {
        word: String,
        font: Font,
    },
    Cuts,
    /// A star falls.
    Falls,
    /// The pen draws one line with loops through the window.
    Signed,
    /// Two searchlights cross over the page.
    Crossed,
    /// A clapperboard comes up from below, claps and goes. `up`: where the lower edge is.
    Claps {
        title: String,
        by: String,
        up: f32,
    },
    /// A small window in steel comes up, and the name rolls into it like the date.
    Dates {
        title: String,
        by: String,
        up: f32,
    },
    /// A card is dealt, turned over, and the name comes out from below it.
    Deals(Box<Dealt>),
    /// The title block of a drawing is ruled and filled in.
    Signs(Box<Block>),
    /// A wave of dots runs out from the player. `up`: how far its middle is from the lower edge.
    Swells {
        up: f32,
    },
    /// Somebody has jumped in, at this place of the window.
    Dives {
        x: f32,
        y: f32,
    },
    /// The wind takes snow across the window.
    Gusts,
    /// Light runs over the lacquer.
    Gleams,
    /// A plane takes off from this place of the window and flies over it.
    Leaves {
        x: f32,
        y: f32,
    },
    /// The lamps go out, and come back on one after the other.
    Lamps,
    /// A ring of metal runs out from the player and breaks into drops. `up`: how far its middle is
    /// from the lower edge.
    Splashes {
        up: f32,
    },
    /// The plate of a timing screen: a number races in, and the name opens up behind it.
    Leads {
        n: usize,
        title: String,
        by: String,
        up: f32,
    },
    /// A train runs through, this far above the lower edge.
    Passes {
        up: f32,
    },
    /// The bar of a window flies into the taskbar.
    Lands {
        word: String,
        font: Font,
        to: Rectangle,
    },
}

pub struct Flourish {
    key: u64,
    act: Act,
    inks: [Color; 3],
}

pub fn opened(key: impl Hash, inks: [Color; 3]) -> Flourish {
    Flourish { key: key_of(key), act: Act::Page, inks }
}
pub fn boom(
    key: impl Hash,
    word: impl Into<String>,
    at: (f32, f32),
    size: f32,
    font: Font,
    inks: [Color; 3],
) -> Flourish {
    Flourish { key: key_of(key), act: Act::Boom { word: word.into(), at, size, font }, inks }
}
pub fn stage(key: impl Hash, word: impl Into<String>, font: Font, inks: [Color; 3]) -> Flourish {
    Flourish { key: key_of(key), act: Act::Stage { word: word.into(), font }, inks }
}
pub fn cuts(key: impl Hash, inks: [Color; 3]) -> Flourish {
    Flourish { key: key_of(key), act: Act::Cuts, inks }
}

pub fn falls(key: impl Hash, inks: [Color; 3]) -> Flourish {
    Flourish { key: key_of(key), act: Act::Falls, inks }
}
pub fn signed(key: impl Hash, inks: [Color; 3]) -> Flourish {
    Flourish { key: key_of(key), act: Act::Signed, inks }
}

pub fn crossed(key: impl Hash, inks: [Color; 3]) -> Flourish {
    Flourish { key: key_of(key), act: Act::Crossed, inks }
}

/// The bar of a window with the name of the song flies down into its key in the taskbar. `to`: where
/// that is, from the lower left corner.
pub fn lands(
    key: impl Hash,
    word: impl Into<String>,
    font: Font,
    to: Rectangle,
    inks: [Color; 3],
) -> Flourish {
    Flourish { key: key_of(key), act: Act::Lands { word: word.into(), font, to }, inks }
}

pub fn claps(
    key: impl Hash,
    title: impl Into<String>,
    by: impl Into<String>,
    up: f32,
    inks: [Color; 3],
) -> Flourish {
    Flourish { key: key_of(key), act: Act::Claps { title: title.into(), by: by.into(), up }, inks }
}

pub fn leads(
    key: impl Hash,
    n: usize,
    title: impl Into<String>,
    by: impl Into<String>,
    up: f32,
    inks: [Color; 3],
) -> Flourish {
    let (title, by) = (title.into(), by.into());
    Flourish { key: key_of(key), act: Act::Leads { n, title, by, up }, inks }
}

/// Where the middle of the card lies above the lower edge.
fn up_of(d: &Dealt) -> f32 {
    d.up + 58.0
}
fn swing(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
#[derive(Debug, Clone)]
pub struct Dealt {
    pub card: (u8, u8),
    pub art: Option<iced::widget::image::Handle>,
    pub inks: super::deck::Inks,
    pub title: String,
    pub by: String,
    pub up: f32,
}
pub fn deals(key: impl Hash, card: Dealt, inks: [Color; 3]) -> Flourish {
    Flourish { key: key_of(key), act: Act::Deals(Box::new(card)), inks }
}

#[derive(Debug, Clone)]
pub struct Block {
    pub title: String,
    pub by: String,
    pub scale: String,
    pub sheet: usize,
    pub up: f32,
}
/// `inks`: the paper, the words and the lines.
pub fn signs(key: impl Hash, block: Block, inks: [Color; 3]) -> Flourish {
    Flourish { key: key_of(key), act: Act::Signs(Box::new(block)), inks }
}

pub fn swells(key: impl Hash, up: f32, inks: [Color; 3]) -> Flourish {
    Flourish { key: key_of(key), act: Act::Swells { up }, inks }
}

pub fn dives(key: impl Hash, (x, y): (f32, f32), [foam, shade]: [Color; 2]) -> Flourish {
    Flourish { key: key_of(key), act: Act::Dives { x, y }, inks: [foam, shade, foam] }
}

pub fn gusts(key: impl Hash, inks: [Color; 3]) -> Flourish {
    Flourish { key: key_of(key), act: Act::Gusts, inks }
}
pub fn gleams(key: impl Hash, inks: [Color; 3]) -> Flourish {
    Flourish { key: key_of(key), act: Act::Gleams, inks }
}

pub fn takes_off(key: impl Hash, (x, y): (f32, f32), inks: [Color; 3]) -> Flourish {
    Flourish { key: key_of(key), act: Act::Leaves { x, y }, inks }
}

pub fn lamps(key: impl Hash, [dark, light]: [Color; 2]) -> Flourish {
    Flourish { key: key_of(key), act: Act::Lamps, inks: [dark, light, light] }
}

pub fn splashes(key: impl Hash, up: f32, [dark, bright]: [Color; 2]) -> Flourish {
    Flourish { key: key_of(key), act: Act::Splashes { up }, inks: [dark, bright, bright] }
}

pub fn dates(
    key: impl Hash,
    title: impl Into<String>,
    by: impl Into<String>,
    up: f32,
    inks: [Color; 3],
) -> Flourish {
    Flourish { key: key_of(key), act: Act::Dates { title: title.into(), by: by.into(), up }, inks }
}

pub fn passes(key: impl Hash, up: f32, inks: [Color; 3]) -> Flourish {
    Flourish { key: key_of(key), act: Act::Passes { up }, inks }
}

/// The same song always gets the same word.
pub fn bang_word(key: impl Hash) -> &'static str {
    const WORDS: [&str; 9] =
        ["KABOOM!", "POW!", "WHAM!", "BAM!", "ZAP!", "BOOM!", "KRAK!", "THWACK!", "SMASH!"];
    WORDS[(key_of(key) % WORDS.len() as u64) as usize]
}

thread_local! {
    /// The page that was opened last, and in which interface.
    static PAGE: Cell<Option<(Face, u64)>> = const { Cell::new(None) };
}

impl Flourish {
    /// Notes the page, and tells whether it is another one than before in the same interface.
    fn turned(&self) -> bool {
        if !matches!(self.act, Act::Page) {
            return false;
        }
        let now = (face::now(), self.key);
        PAGE.replace(Some(now)).is_some_and(|(f, key)| f == now.0 && key != now.1)
    }
    fn lasts(&self) -> Duration {
        Duration::from_millis(match &self.act {
            Act::Page => match face::now() {
                Face::Ink => 620,
                Face::Metro => 640,
                Face::Cosmos => 900,
                Face::Scrapbook => 720,
                Face::Deco => 860,
                Face::Desktop => 520,
                Face::Cinema => 780,
                Face::Summit => 1000,
                Face::Piano => 900,
                Face::Departures => 720,
                Face::Pool => 900,
                Face::Gallery => 820,
                Face::Mercury => 760,
                Face::Dither => 720,
                Face::Blueprint => 780,
                Face::Cards => 820,
                Face::Prix => 700,
                Face::Chrono => 760,
                Face::Magazine | Face::Glass => 560,
                Face::Arcade => 420,
                _ => 460,
            },
            Act::Boom { .. } => 900,
            Act::Stage { .. } => 1500,
            Act::Cuts => 640,
            Act::Passes { .. } => 1500,
            Act::Falls => 1400,
            Act::Signed => 1500,
            Act::Crossed => 1900,
            Act::Claps { .. } => 1900,
            Act::Deals(_) => 2900,
            Act::Swells { .. } => 1700,
            Act::Dives { .. } => 1900,
            Act::Gusts => 1500,
            Act::Gleams => 1500,
            Act::Leaves { .. } => 2300,
            Act::Lamps => 1700,
            Act::Splashes { .. } => 1500,
            Act::Signs(_) => 3000,
            Act::Leads { .. } => 2600,
            Act::Dates { .. } => 2300,
            Act::Lands { .. } => 560,
        })
    }
}

struct State {
    key: u64,
    since: Option<Instant>,
    t: f32,
}

impl<M> Widget<M, Theme, Renderer> for Flourish {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        // Do not animate what was there from the start. But some pages are built so differently that
        // this starts anew between them, and then the page has changed all the same.
        let turned = self.turned() && !still();
        tree::State::new(State { key: self.key, since: None, t: if turned { 0.0 } else { 1.0 } })
    }
    fn diff(&self, tree: &mut Tree) {
        let s = tree.state.downcast_mut::<State>();
        if s.key != self.key {
            // With another interface the whole window changes already.
            let page = matches!(self.act, Act::Page);
            let turned = self.turned();
            let rests = still() || (page && !turned);
            *s = State { key: self.key, since: None, t: if rests { 1.0 } else { 0.0 } };
        }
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
        if s.t < 1.0 {
            let since = *s.since.get_or_insert(*now);
            let gone = now.saturating_duration_since(since).as_secs_f32();
            s.t = (gone / self.lasts().as_secs_f32()).min(1.0);
            shell.request_redraw();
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
        let s = tree.state.downcast_ref::<State>();
        let b = layout.bounds();
        let Some(clip) = b.intersection(viewport).filter(|_| s.t < 1.0) else { return };
        let seed = (s.key % 97) as f32;
        r.with_layer(clip, |r| match &self.act {
            Act::Page => {
                let p = [s.t, face::now() as u8 as f32, seed];
                scene(Kind::Open, &p, &self.inks).paint(r, b);
            }
            Act::Boom { word, at, size, font } => {
                let k = pop(s.t);
                let mid = Point::new(b.x + b.width * at.0, b.y + b.height * at.1);
                let (w, h) = (size * (1.9 + 0.66 * word.len() as f32), size * 3.3);
                let to = Transformation::translate(mid.x, mid.y) * Transformation::scale(k);
                let a = 1.0 - ((s.t - 0.82) / 0.18).clamp(0.0, 1.0);
                let area = Rectangle { x: -w / 2.0, y: -h / 2.0, width: w, height: h };
                r.with_transformation(to, |r| {
                    let c = [fade(self.inks[1], a), fade(self.inks[2], a)];
                    scene(Kind::Burst, &[15.0, 0.68, size * 0.1], &c).paint(r, area);
                });
                r.with_layer(clip, |r| {
                    r.with_transformation(to, |r| {
                        let room = area.expand(size * 2.0);
                        let edge = size * 0.075;
                        for i in 0..10 {
                            let t = i as f32 / 10.0 * std::f32::consts::TAU;
                            let by = Point::new(t.cos() * edge, t.sin() * edge + edge * 0.5);
                            r.fill_text(words(word, *size, *font), by, fade(self.inks[2], a), room);
                        }
                        let at = Point::ORIGIN;
                        r.fill_text(words(word, *size, *font), at, fade(self.inks[0], a), room);
                    });
                });
            }
            Act::Stage { word, font } => {
                let open = ((s.t * 9.0).min((1.0 - s.t) * 9.0).min(1.0) * 6.0).floor() / 6.0;
                let tall = 150.0 * open;
                let y = b.y + b.height * 0.42;
                let band = |r: &mut Renderer, tall: f32, c: Color| {
                    let bounds =
                        Rectangle { x: b.x, y: y - tall / 2.0, width: b.width, height: tall };
                    r.fill_quad(renderer::Quad { bounds, ..renderer::Quad::default() }, c);
                };
                band(r, tall + 12.0 * open, self.inks[1]);
                band(r, tall, self.inks[0]);
                if open < 1.0 {
                    return;
                }
                r.with_layer(clip, |r| {
                    let x = b.center_x();
                    let size = (b.width * 0.032).clamp(20.0, 40.0);
                    let at = Point::new(x, y - 22.0);
                    r.fill_text(words(word, size, *font), at, self.inks[2], clip);
                    if (s.t * 14.0) as i32 % 2 == 0 {
                        let at = Point::new(x, y + 36.0);
                        r.fill_text(words("READY!", size * 0.6, *font), at, self.inks[1], clip);
                    }
                });
            }
            Act::Passes { up } => {
                let tall = (b.width * 0.055).clamp(56.0, 96.0);
                let thick = tall * 0.2;
                let area = Rectangle {
                    // The track lies right on the player: the picture has room for stations below it.
                    y: b.y + b.height - up - tall * 1.12 - thick,
                    height: tall * 1.12 + thick * 1.65,
                    ..b
                };
                let long = tall * 8.2;
                let front = (b.width + long + tall * 4.0) * s.t;
                let [accent, ink, paper] = self.inks;
                let a = ((1.0 - s.t) * 6.0).min(1.0);
                let light = Color::from_rgb8(255, 232, 178);
                let p = [front, thick, tall, 0.0, b.width, 1.0, 0.0, 2.0];
                let inks = [fade(accent, a), fade(accent, 0.0), ink, paper, Color::WHITE, light];
                scene(Kind::Track, &p, &inks).paint(r, area);
            }
            Act::Lands { word, font, to } => {
                let (w, h) = ((b.width * 0.3).clamp(220.0, 460.0), 34.0);
                let start = [b.x + (b.width - w) / 2.0, b.y + b.height * 0.36, w, h];
                let end = [b.x + to.x, b.y + b.height - to.y, to.width, to.height];
                let at = |t: f32| {
                    let t = t.clamp(0.0, 1.0);
                    let k = t * t * (3.0 - 2.0 * t);
                    let v = |i: usize| (start[i] + (end[i] - start[i]) * k).round();
                    Rectangle { x: v(0), y: v(1), width: v(2), height: v(3) }
                };
                let t = s.t * 1.35;
                for i in (1..7).rev() {
                    let t = t - 0.07 * i as f32;
                    if !(0.0..1.0).contains(&t) {
                        continue;
                    }
                    let color = fade(self.inks[2], 1.0 - 0.13 * i as f32);
                    let border = Border { color, width: 1.0, ..Border::default() };
                    let q = renderer::Quad { bounds: at(t), border, ..renderer::Quad::default() };
                    r.fill_quad(q, Color::TRANSPARENT);
                }
                if t < 1.0 {
                    let bounds = at(t);
                    let g = iced::gradient::Linear::new(iced::Radians(std::f32::consts::FRAC_PI_2))
                        .add_stop(0.0, self.inks[0])
                        .add_stop(1.0, self.inks[1]);
                    let q = renderer::Quad { bounds, ..renderer::Quad::default() };
                    r.fill_quad(q, iced::Background::from(g));
                    r.with_layer(bounds, |r| {
                        let at = Point::new(bounds.center_x(), bounds.center_y());
                        r.fill_text(words(word, 16.0, *font), at, Color::WHITE, bounds);
                    });
                }
            }
            Act::Deals(d) => {
                let [ground, ink, line] = self.inks;
                let chars = |s: &str| s.chars().count() as f32;
                let size = iced::Size::new(76.0, 106.0);
                let most = (b.width - 170.0).clamp(140.0, 460.0);
                let long = (chars(&d.title) * 11.6).max(chars(&d.by) * 7.8) + 74.0;
                let w = long.clamp(190.0, most);
                let out = |t: f32| 1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(4);
                let come = out(s.t / 0.2);
                let over = 1.0 - swing((s.t - 0.1) / 0.16);
                let open = out((s.t - 0.2) / 0.16) * (1.0 - swing((s.t - 0.84) / 0.07));
                let go = ((s.t - 0.9) / 0.1).clamp(0.0, 1.0).powi(2);
                let side = super::super::ui::faces::side(b.width).max(20.0);
                // It comes out of the middle of the table and is pushed away to the side.
                let rest =
                    Point::new(b.x + side + size.width / 2.0 + 6.0, b.y + b.height - up_of(d));
                let far = Vector::new(b.width * 0.34, -b.height * 0.3) * (1.0 - come);
                let mid = rest + far - Vector::new((side + size.width * 1.6) * go, 0.0);
                let angle = -0.07 + 1.9 * (1.0 - come) - 0.5 * go;
                if open > 0.02 {
                    let name = Rectangle {
                        x: rest.x,
                        y: rest.y - 35.0,
                        width: size.width / 2.0 + w * open,
                        height: 70.0,
                    };
                    let border = iced::Border { color: line, width: 1.0, radius: 9.0.into() };
                    let shadow = iced::Shadow {
                        color: d.inks[5],
                        offset: Vector::new(0.0, 6.0),
                        blur_radius: 20.0,
                    };
                    let q = renderer::Quad { bounds: name, border, shadow, ..Default::default() };
                    r.fill_quad(q, ground);
                    let left = name.x + size.width / 2.0 + 18.0;
                    let cut =
                        Rectangle { x: left, width: name.width - size.width / 2.0 - 26.0, ..name };
                    if let Some(cut) = cut.intersection(&clip) {
                        r.with_layer(cut, |r| {
                            let slip = -24.0 * (1.0 - open);
                            let mut put = |s: &str, size: f32, font, y: f32, c| {
                                let mut t = words(s, size, font);
                                t.align_x = text::Alignment::Default;
                                r.fill_text(t, Point::new(left + slip, name.y + y), c, cut);
                            };
                            put(&d.title, 23.0, face::CARD, 25.0, ink);
                            put(&d.by, 16.0, face::TABLE, 49.0, fade(ink, 0.74));
                        });
                    }
                }
                r.with_layer(clip, |r| {
                    super::deck::one(r, (mid, size, angle), over, d.card, d.art.as_ref(), &d.inks);
                });
            }
            Act::Swells { up } => {
                let side = super::super::ui::faces::side(b.width) + 32.0;
                for (ink, late, a) in [(self.inks[1], 0.12, 0.4), (self.inks[0], 0.0, 0.85)] {
                    let t = ((s.t - late) / (1.0 - late)).clamp(0.0, 1.0);
                    if t > 0.0 {
                        let p = [t, side, b.height - up, 4.0];
                        scene(Kind::Swell, &p, &[fade(ink, a)]).paint(r, b);
                    }
                }
            }
            Act::Dives { x, y } => {
                let p = [s.t, b.width * x, b.height * y];
                scene(Kind::Dive, &p, &self.inks).paint(r, b);
            }
            Act::Gusts => {
                scene(Kind::Gust, &[s.t, 1.0], &self.inks).paint(r, b);
            }
            Act::Gleams => {
                scene(Kind::Gleam, &[s.t, 1.0], &self.inks).paint(r, b);
            }
            Act::Leaves { x, y } => {
                let long = (b.width * 0.13).clamp(90.0, 190.0);
                let p = [s.t, b.width * x, b.height * y, long];
                let [plane, paint, shade] = self.inks;
                scene(Kind::Passing, &p, &[plane, paint, shade, plane]).paint(r, b);
            }
            Act::Lamps => {
                let w = b.width;
                scene(Kind::Lamps, &[s.t, w * 0.16, w * 0.55, w * 0.9], &self.inks).paint(r, b);
            }
            Act::Splashes { up } => {
                let side = super::super::ui::faces::side(b.width) + 32.0;
                let p = [s.t, side, b.height - up];
                scene(Kind::Splash, &p, &self.inks).paint(r, b);
            }
            Act::Signs(d) => {
                let [ground, ink, line] = self.inks;
                let chars = |s: &str| s.chars().count() as f32;
                let out = |t: f32| 1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3);
                let gone = 1.0 - swing((s.t - 0.88) / 0.12);
                let side = super::super::ui::faces::side(b.width).max(20.0);
                let most = (b.width - 2.0 * side).clamp(200.0, 560.0);
                let small = most < 400.0;
                // The length and the number of the sheet have boxes of their own.
                let boxes = if small { 0.0 } else { 216.0 };
                let long = (chars(&d.title) * 13.2).max(chars(&d.by) * 8.2 + boxes) + 44.0;
                let size = Size::new(long.clamp(230.0f32.max(boxes + 120.0).min(most), most), 84.0);
                let at = Point::new(
                    b.x + b.width - side - size.width,
                    b.y + b.height - d.up - size.height,
                );
                let plate = Rectangle::new(at, size);
                const ROOM: f32 = 12.0;
                let p = [ROOM, 7.0, out(s.t / 0.16) * gone, 1.6];
                scene(Kind::Crossed, &p, &[ink, ground]).paint(r, plate.expand(ROOM));
                let rule = out((s.t - 0.09) / 0.12) * gone;
                r.with_layer(clip, |r| {
                    let mut thin = |x: f32, y: f32, width: f32, height: f32| {
                        let bounds = Rectangle { x: at.x + x, y: at.y + y, width, height };
                        r.fill_quad(renderer::Quad { bounds, ..renderer::Quad::default() }, line);
                    };
                    thin(0.0, 48.0, size.width * rule, 1.0);
                    if !small {
                        thin(size.width - boxes, 48.0, 1.0, 36.0 * rule);
                        thin(size.width - 92.0, 48.0, 1.0, 36.0 * rule);
                    }
                });
                // Written from left to right, the name first.
                let mut put = |s_: &str, x: f32, y: f32, wide: f32, size: f32, font, late: f32| {
                    let k = out((s.t - late) / 0.14) * gone;
                    let cut = Rectangle {
                        x: at.x + x - 1.0,
                        y: at.y + y - 24.0,
                        width: wide * k,
                        height: 48.0,
                    };
                    let Some(cut) = cut.intersection(&clip).filter(|c| c.width >= 1.0) else {
                        return;
                    };
                    r.with_layer(cut, |r| {
                        let mut t = words(s_, size, font);
                        t.align_x = text::Alignment::Default;
                        r.fill_text(t, Point::new(at.x + x, at.y + y), ink, cut);
                    });
                };
                let (w, plain) = (size.width, face::PLAN);
                put(&d.title, 14.0, 25.0, w - 24.0, 23.0, face::PLAN_BOLD, 0.16);
                put(&d.by, 14.0, 66.0, w - boxes - 22.0, 15.5, plain, 0.21);
                if !small {
                    put(&d.scale, w - boxes + 12.0, 66.0, 110.0, 15.5, plain, 0.25);
                    put(&format!("Sheet {}", d.sheet), w - 80.0, 66.0, 78.0, 15.5, plain, 0.29);
                }
            }
            Act::Leads { n, title, by, up } => {
                let [accent, dark, light] = self.inks;
                let chars = |s: &str| s.chars().count() as f32;
                let (h, lean) = (64.0, 15.0);
                let most = (b.width - 150.0).clamp(160.0, 520.0);
                let long = (chars(title) * 12.0).max(chars(by) * 7.6) + 64.0;
                let w = long.clamp(190.0, most);
                let out = |t: f32| 1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(4);
                let come = out(s.t / 0.14);
                let open = out((s.t - 0.09) / 0.16);
                let shut = ((s.t - 0.86) / 0.07).clamp(0.0, 1.0).powi(2);
                let go = ((s.t - 0.91) / 0.09).clamp(0.0, 1.0).powi(2);
                let side = super::super::ui::faces::side(b.width).max(20.0);
                let x = b.x + side - (side + 110.0) * (1.0 - come) - (side + 110.0) * go;
                let y = b.y + b.height - up - h;
                let first = Rectangle { x, y, width: 84.0, height: h };
                let open = open * (1.0 - shut);
                let name = Rectangle { x: x + 84.0 - lean, width: w * open + lean, ..first };
                if open > 0.02 {
                    scene(Kind::Slant, &[lean], &[dark]).paint(r, name);
                    // What the front leaves behind while it opens.
                    let front =
                        Rectangle { x: name.x + name.width - lean, width: lean + 5.0, ..name };
                    scene(Kind::Slant, &[lean], &[accent]).paint(r, front);
                }
                scene(Kind::Slant, &[lean], &[accent]).paint(r, first);
                let Some(cut) = Rectangle { width: name.width - lean, ..name }.intersection(&clip)
                else {
                    return;
                };
                r.with_layer(clip, |r| {
                    let c = face::on(accent);
                    let no =
                        words(&n.to_string(), if *n < 100 { 44.0 } else { 33.0 }, face::RACE_LOUD);
                    r.fill_text(
                        no,
                        Point::new(first.center_x() - 1.0, first.center_y() + 1.0),
                        c,
                        clip,
                    );
                });
                r.with_layer(cut, |r| {
                    let mut put = |s: &str, size: f32, font, y: f32, dx: f32, c| {
                        let mut t = words(s, size, font);
                        t.align_x = text::Alignment::Default;
                        r.fill_text(t, Point::new(name.x + lean + 16.0 + dx, name.y + y), c, cut);
                    };
                    let slip = -26.0 * (1.0 - open);
                    put(title, 28.0, face::RACE_LOUD, 23.0, slip + 4.0, light);
                    put(by, 18.0, face::RACE_BOLD, 46.0, slip, fade(light, 0.7));
                });
            }
            Act::Dates { title, by, up } => {
                let [steel, dial, print] = self.inks;
                let chars = |s: &str| s.chars().count() as f32 * 0.47;
                let w =
                    (chars(title) * 27.0 + 56.0).clamp(230.0, (b.width - 40.0).clamp(230.0, 460.0));
                let h = 58.0;
                let come = 1.0 - (1.0 - (s.t / 0.14).min(1.0)).powi(3);
                let go = ((s.t - 0.86) / 0.14).clamp(0.0, 1.0).powi(2);
                let foot = b.y + b.height - up;
                let area = Rectangle {
                    x: b.center_x() - w / 2.0,
                    y: foot - (h + 16.0) * (come - go),
                    width: w,
                    height: h,
                };
                let Some(room) = clip.intersection(&Rectangle { height: b.height - up, ..b })
                else {
                    return;
                };
                let plate = |r: &mut Renderer, bounds: Rectangle, c: Color, round: f32| {
                    let border = iced::Border { radius: round.into(), ..Default::default() };
                    let q = renderer::Quad { bounds, border, snap: false, ..Default::default() };
                    r.fill_quad(q, c);
                };
                let inside = area.shrink(6.0);
                r.with_layer(room, |r| {
                    plate(r, area.expand(1.0), fade(Color::BLACK, 0.35), 9.0);
                    plate(r, area, steel, 8.0);
                    let lit = crate::theme::mix(steel, Color::WHITE, 0.55);
                    plate(r, Rectangle { height: 1.5, ..area.shrink([0.0, 8.0]) }, lit, 0.0);
                    plate(r, inside, dial, 3.0);
                });
                let Some(cut) = inside.intersection(&room) else { return };
                r.with_layer(cut, |r| {
                    // Two turns of the wheel: the name, then who it is by. Each flies past its
                    // place a little and falls back.
                    let turn = |from: f32| {
                        let t = ((s.t - from) / 0.13).clamp(0.0, 1.0) - 1.0;
                        1.0 + 2.1 * t.powi(3) + 1.1 * t.powi(2)
                    };
                    let at = turn(0.13) + turn(0.52);
                    let pitch = inside.height;
                    for (i, s) in ["Next", title, by].into_iter().enumerate() {
                        let y = inside.center_y() + (at - i as f32) * pitch;
                        if (y - inside.center_y()).abs() >= pitch {
                            continue;
                        }
                        let size = (inside.width / (chars(s) + 0.6).max(0.1)).clamp(15.0, 27.0);
                        let c = if i == 1 { print } else { fade(print, 0.72) };
                        let mut t = words(s, size, face::DIAL);
                        let mut to = Point::new(inside.center_x(), y);
                        if chars(s) * size > inside.width - 8.0 {
                            t.align_x = text::Alignment::Default;
                            to.x = inside.x + 8.0;
                        }
                        r.fill_text(t, to, c, cut);
                    }
                    // The edge of the window throws its shade on the wheel.
                    for i in 0..4 {
                        let y = inside.y + i as f32 * 1.5;
                        let shade = Rectangle { y, height: 1.5, ..inside };
                        plate(r, shade, fade(Color::BLACK, 0.22 - 0.05 * i as f32), 0.0);
                    }
                });
            }
            Act::Claps { title, by, up } => {
                let w = (b.width * 0.2).clamp(210.0, 300.0);
                let (u, h) = (w / 300.0, w * 0.76);
                let t = s.t;
                let come = 1.0 - (1.0 - (t / 0.2).min(1.0)).powi(3);
                let go = ((t - 0.8) / 0.2).clamp(0.0, 1.0).powi(2);
                // It opens, waits a moment, and falls shut faster than it opened.
                let lift = {
                    let open = ((t - 0.1) / 0.18).clamp(0.0, 1.0);
                    let shut = ((t - 0.36) / 0.045).clamp(0.0, 1.0);
                    0.44 * open * open * (3.0 - 2.0 * open) * (1.0 - shut * shut)
                };
                let hit = ((t - 0.4) / 0.26).clamp(0.0, 1.0);
                // The blow goes through the hand that holds it.
                let knock = if hit > 0.0 { 5.0 * u * (1.0 - hit).powi(4) } else { 0.0 };
                let foot = b.y + b.height - up;
                let area = Rectangle {
                    x: (b.x + b.width * 0.72 - w / 2.0).min(b.x + b.width - w - 20.0),
                    y: foot - (h + 18.0) * come + (h + 18.0) * go + knock,
                    width: w,
                    height: h,
                };
                let Some(room) = clip.intersection(&Rectangle { height: b.height - up, ..b })
                else {
                    return;
                };
                r.with_layer(room, |r| {
                    let area = Rectangle { y: area.y - w * 0.3, height: h + w * 0.3, ..area };
                    scene(Kind::Clap, &[lift, hit, w * 0.3 / u], &self.inks).paint(r, area);
                });
                r.with_layer(room, |r| {
                    let inside = Rectangle {
                        x: area.x + 34.0 * u,
                        y: area.y + 96.0 * u,
                        width: 232.0 * u,
                        height: 110.0 * u,
                    };
                    let Some(cut) = inside.intersection(&room) else { return };
                    let n = title.chars().count().max(1) as f32;
                    let size = (inside.width / (n * 0.37)).clamp(26.0 * u, 50.0 * u);
                    let long = n * 0.37 * size > inside.width;
                    let mut put = |s: &str, size: f32, font, y: f32, c, left: bool| {
                        let mut t = words(s, size, font);
                        let mut at = Point::new(inside.center_x(), area.y + y * u);
                        if left {
                            t.align_x = text::Alignment::Default;
                            at.x = inside.x;
                        }
                        r.fill_text(t, at, c, cut);
                    };
                    put(title, size, face::TITLE, 132.0, self.inks[2], long);
                    let dim = fade(self.inks[2], 0.72);
                    let long = by.chars().count() as f32 * 9.0 * u > inside.width;
                    put(by, 18.0 * u, face::ORBIT, 178.0, dim, long);
                });
            }
            Act::Falls => {
                let p = [s.t, 0.82 + 0.16 * (seed / 97.0), seed];
                scene(Kind::Comet, &p, &self.inks[..2]).paint(r, b);
            }
            Act::Signed => {
                let p = [s.t, 0.5 + 0.24 * (seed / 97.0), seed];
                scene(Kind::Flick, &p, &self.inks[..1]).paint(r, b);
            }
            Act::Crossed => {
                scene(Kind::Beams, &[s.t, seed], &self.inks[..2]).paint(r, b);
            }
            Act::Cuts => {
                for (from, tilt) in [(0.0, 0.62), (0.3, -0.5)] {
                    let t = (s.t - from) / 0.7;
                    if (0.0..1.0).contains(&t) {
                        blade(r, b, t, tilt, [self.inks[2], self.inks[1]]);
                    }
                }
            }
        });
    }
}

pub fn blade(r: &mut Renderer, b: Rectangle, t: f32, tilt: f32, [core, glow]: [Color; 2]) {
    scene(Kind::Blade, &[t, tilt], &[core, glow]).paint(r, b);
}

fn fade(c: Color, a: f32) -> Color {
    Color { a: c.a * a, ..c }
}
fn pop(t: f32) -> f32 {
    let k = if t < 0.16 {
        1.22 * (t / 0.16).powf(0.6)
    } else {
        let u = (t - 0.16) / 0.84;
        1.0 + 0.22 * (1.0 - u).powi(6) * (u * 26.0).cos() + 0.05 * u
    };
    ((k * 16.0).round() / 16.0).max(0.06)
}

pub fn words(s: &str, size: f32, font: Font) -> text::Text<String, Font> {
    text::Text {
        content: s.to_string(),
        bounds: Size::new(4000.0, 600.0),
        size: Pixels(size),
        line_height: text::LineHeight::Relative(1.0),
        font,
        align_x: text::Alignment::Center,
        align_y: Vertical::Center,
        shaping: text::Shaping::Advanced,
        wrapping: text::Wrapping::None,
    }
}
pub fn rises(r: &mut Renderer, s: &str, at: Point, size: f32, font: Font, c: Color, t: f32) {
    if (0.0..1.0).contains(&t) {
        let at = at - Vector::new(0.0, size * 1.6 * (1.0 - (1.0 - t).powi(2)));
        let room = Rectangle::new(at, Size::ZERO).expand(size * 6.0);
        r.fill_text(words(s, size, font), at, fade(c, 1.0 - t * t), room);
    }
}

impl<'a, M: 'a> From<Flourish> for Element<'a, M> {
    fn from(f: Flourish) -> Self {
        Element::new(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_page_opens_even_if_the_window_is_built_anew() {
        let page = |key: u32| opened(key, [Color::BLACK; 3]);
        page(1).turned();
        assert!(page(2).turned(), "another page");
        assert!(!page(2).turned(), "still the same one");
        assert!(!splashes(3, 0.0, [Color::BLACK; 2]).turned(), "a song is not a page");
    }
    #[test]
    fn a_star_jumps_out_and_stays_in_bounds() {
        assert!(pop(0.0) < 0.1);
        let all: Vec<f32> = (0..=100).map(|t| pop(t as f32 / 100.0)).collect();
        assert!(all.iter().all(|k| (0.06..1.3).contains(k)), "{all:?}");
        let mut sizes: Vec<u32> = all.iter().map(|k| k.to_bits()).collect();
        sizes.sort_unstable();
        sizes.dedup();
        assert!(sizes.len() <= 22, "its letters are cut at {} sizes", sizes.len());
        assert_eq!(bang_word("a song"), bang_word("a song"));
    }
}

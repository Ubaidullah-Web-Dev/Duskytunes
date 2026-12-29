//! The share cards of the recap. Every interface has its own ground, letters, picture frames and
//! rows, and they all hold the same facts.

use super::card::{self, Spec};
use super::print::{boxed, cookie, disc, draw, hills, lamps, land, rays, Block, Print, Rect, Side};
use crate::app::text;
use crate::face::{self, Face};
use crate::theme::{self, alpha, mix};
use crate::widgets::tally::grouped;
use iced::{Color, Font};
use image::RgbaImage;
use serde_json::Value;

pub const PAGES: [(&str, &str); 3] = [
    ("The whole recap", "Minutes, top songs and top artists"),
    ("Top songs", "The five most played, with their covers"),
    ("Top artists", "The five most heard, with their minutes"),
];
const M: f32 = 84.0;

type Pixels = (u32, u32, Vec<u8>);

#[derive(Debug, Clone, Default)]
struct Line {
    name: String,
    by: String,
    worth: String,
    url: String,
    pic: Option<Pixels>,
}

#[derive(Debug, Clone, Default)]
pub struct Sum {
    page: usize,
    over: String,
    minutes: i64,
    kind: &'static str,
    facts: String,
    songs: Vec<Line>,
    artists: Vec<Line>,
}

fn some(n: i64, one: &str) -> String {
    format!("{} {one}{}", grouped(n), if n == 1 { "" } else { "s" })
}

impl Sum {
    pub fn from(d: &Value, page: usize) -> Self {
        let num = |v: &Value, k: &str| v.get(k).and_then(Value::as_i64).unwrap_or(0);
        let list = |k: &str| d.get(k).and_then(Value::as_array).into_iter().flatten().take(5);
        let period = text(d, "period");
        let over = match period {
            super::recap::WEEK => "My week".to_string(),
            p => format!("My {}", super::recap::name(p)),
        };
        Sum {
            page,
            over,
            minutes: num(d, "secs") / 60,
            kind: super::recap::listener(d),
            facts: format!(
                "{}, {}, {} in a row",
                some(num(d, "songs"), "song"),
                some(num(d, "artists"), "artist"),
                some(num(d, "streak"), "day")
            ),
            songs: list("topSongs")
                .map(|r| Line {
                    name: text(&r["song"], "title").into(),
                    by: text(&r["song"], "artists").into(),
                    worth: some(num(r, "plays"), "play"),
                    url: text(&r["song"], "thumbnail").into(),
                    pic: None,
                })
                .collect(),
            artists: list("topArtists")
                .map(|r| Line {
                    name: text(r, "name").into(),
                    by: some(num(r, "plays"), "play"),
                    worth: some((num(r, "secs") + 30) / 60, "minute"),
                    url: text(r, "picture").into(),
                    pic: None,
                })
                .collect(),
        }
    }
    pub async fn load(&mut self) {
        // The first of the top songs that has a cover.
        let first = self.songs.iter().position(|l| !l.url.is_empty()).unwrap_or(0);
        let (lines, px) = match self.page {
            0 => (self.songs.get_mut(first..=first).unwrap_or_default(), 720.0),
            1 => (&mut self.songs[..], 240.0),
            _ => (&mut self.artists[..], 240.0),
        };
        for l in lines.iter_mut().filter(|l| !l.url.is_empty()) {
            l.pic = crate::art::picture(crate::art::thumb(&l.url, px)).await;
        }
    }
}

/// How an interface writes and frames things on its card.
struct Dress {
    area: Rect,
    head: Font,
    body: Font,
    ink: Color,
    quiet: Color,
    accent: Color,
    /// For small numbers. Large cuts lose their thin strokes there.
    num: Font,
    /// Wide letters are set smaller.
    k: f32,
    /// Thin handwriting is set larger.
    tall: f32,
    upper: bool,
    /// Lettering with this line around it.
    line: Option<Color>,
    /// Behind every row.
    plate: Option<Color>,
}

impl Dress {
    fn of(p: &mut Print<'_>, s: &Spec) -> Self {
        let (w, h) = (p.w, p.h);
        let plain = |head, body| Dress {
            area: (M, M, w - 2.0 * M, h - 2.0 * M),
            head,
            body,
            num: head,
            ink: s.ink,
            quiet: mix(s.ink, s.paper, 0.4),
            accent: s.accent,
            k: 1.0,
            tall: 1.0,
            upper: false,
            line: None,
            plate: None,
        };
        match s.face {
            // The accent is the colour of the sun behind the words.
            Face::Lithic => Dress {
                accent: s.ink,
                quiet: mix(s.ink, s.paper, 0.22),
                ..plain(theme::display(), theme::ui())
            },
            Face::Minimal => plain(face::TIGHT, face::GROTESK),
            Face::Material => {
                let [ground, on, plate, _] = s.tones;
                p.all(|_, _| (ground, 1.0));
                let r = w * 0.3;
                p.fill(
                    (w - r * 1.2, -r * 0.6, 2.0 * r, 2.0 * r),
                    cookie(w - r * 0.2, r * 0.4, r),
                    alpha(s.accent, 0.22),
                );
                p.fill(
                    (-r * 0.9, h - r * 1.1, 2.0 * r, 2.0 * r),
                    cookie(r * 0.1, h - r * 0.1, r),
                    alpha(s.accent, 0.16),
                );
                let m = 68.0;
                Dress {
                    area: (m, m, w - 2.0 * m, h - 2.0 * m),
                    ink: on,
                    quiet: mix(on, ground, 0.3),
                    accent: if theme::contrast(s.accent, ground) > 2.6 { s.accent } else { on },
                    plate: Some(plate),
                    ..plain(face::FLEX_BOLD, face::FLEX)
                }
            }
            Face::Glass => {
                let (x, y, pw, ph) = lamps(p, s);
                Dress {
                    area: (x + 50.0, y + 46.0, pw - 100.0, ph - 92.0),
                    quiet: alpha(s.ink, 0.74),
                    accent: s.ink,
                    plate: Some(alpha(Color::WHITE, if s.light { 0.34 } else { 0.1 })),
                    ..plain(face::ROUND_BOLD, face::ROUND)
                }
            }
            Face::Magazine => {
                let m = 64.0;
                let wide = w - 2.0 * m;
                let at = (wide, 260.0);
                let (mast, size) =
                    p.fit("DUSKYTUNES", face::DIDONE_LARGE, at, 210.0, 1.0, Side::Middle);
                p.put(&mast, m, 34.0, s.ink);
                let y = 34.0 + size * 1.08;
                p.rect((m, y, wide, 7.0), s.ink);
                let top = y + 30.0;
                Dress {
                    area: (m, top, wide, h - top - 60.0),
                    num: face::DIDONE,
                    ..plain(face::DIDONE_LARGE, face::DIDONE)
                }
            }
            Face::Arcade => {
                land(p, s, h * 0.86);
                let b = (40.0, 40.0, w - 80.0, h - 80.0);
                p.rect((b.0, b.1 + 12.0, b.2, b.3), Color { a: 0.45, ..Color::BLACK });
                p.rect(b, s.ink);
                let inner = |d: f32| (b.0 + d, b.1 + d, b.2 - 2.0 * d, b.3 - 2.0 * d);
                p.rect(inner(8.0), alpha(s.paper, 0.94));
                Dress { area: inner(46.0), k: 0.6, upper: true, ..plain(face::PRESS, face::PRESS) }
            }
            Face::Comic => {
                rays(p, s);
                let black = Color::from_rgb8(17, 17, 17);
                let white = Color::from_rgb8(255, 253, 244);
                let m = 58.0;
                Dress {
                    area: (m, m, w - 2.0 * m, h - 2.0 * m),
                    ink: black,
                    quiet: mix(black, white, 0.28),
                    accent: s.chord[2],
                    line: Some(black),
                    plate: Some(white),
                    ..plain(face::BANG, face::COMIC)
                }
            }
            Face::Ink => {
                hills(p, s);
                // Paler where the words stand.
                let from = h * if s.sum.as_ref().is_some_and(|s| s.page > 0) { 0.2 } else { 0.5 };
                p.all(|_, y| (s.paper, ((y - from) / (h * 0.12)).clamp(0.0, 1.0) * 0.66));
                plain(face::MINCHO_BOLD, face::MINCHO)
            }
            Face::Cosmos => {
                super::print::night(p, s);
                plain(face::STARS, face::ORBIT)
            }
            Face::Scrapbook => {
                super::print::squares(p, s);
                Dress {
                    num: face::TYPED,
                    tall: 1.5,
                    plate: Some(mix(
                        s.paper,
                        if s.light { Color::WHITE } else { s.ink },
                        0.09 + 0.7 * f32::from(s.light),
                    )),
                    ..plain(face::PEN, face::TYPED)
                }
            }
            Face::Deco => {
                super::print::stage(p, s, h);
                let e = 40.0;
                let at = (e, e, w - 2.0 * e, h - 2.0 * e);
                // Inside the frame the light is low, so that small words can be read.
                let calm = alpha(mix(s.paper, s.chord[1], if s.light { 0.06 } else { 0.14 }), 0.86);
                p.fill(at, super::print::notched(at, 34.0), calm);
                super::print::gilt(p, s, at, 34.0, 6.0, 15.0);
                let m = 98.0;
                Dress {
                    area: (m, m - 6.0, w - 2.0 * m, h - 2.0 * m + 12.0),
                    num: face::DECO_BOLD,
                    k: 1.0,
                    ..plain(face::MARQUEE, face::DECO)
                }
            }
            Face::Summit => {
                // The whole mountain, washed out behind the rows, and the way to its top.
                let m = super::print::mountain(p, s, h * 0.8, h * 0.95, 0.0);
                super::print::climbs(p, s, m, 0.62, 1.3);
                let m = 80.0;
                Dress {
                    area: (m, m - 10.0, w - 2.0 * m, h * 0.68 - 6.0 - m),
                    num: face::PEAK,
                    ..plain(face::PEAK, face::TRAIL)
                }
            }
            Face::Piano => {
                // Lacquer above the keys, and the rows lie on nothing but light.
                let deep = if h > w * 1.6 { 240.0 } else { 128.0 };
                let high = super::print::lacquered(p, s, deep);
                let m = 80.0;
                Dress {
                    area: (m, m - 10.0, w - 2.0 * m, high - m - 16.0),
                    num: face::SCORE_BOLD,
                    ..plain(face::GRAND, face::SCORE)
                }
            }
            Face::Departures => {
                // One large board on the wall of the hall.
                super::print::apron(p, s, h + 40.0);
                let g = face::airport(s.paper, s.ink, s.accent);
                let e = 40.0;
                super::print::panel(p, s, (e, e, w - 2.0 * e, h - 2.0 * e));
                let m = 96.0;
                Dress {
                    area: (m, m - 6.0, w - 2.0 * m, h - 2.0 * m + 12.0),
                    ink: g.letter,
                    quiet: mix(g.letter, g.board, 0.34),
                    accent: g.bright,
                    num: face::GATE_BOLD,
                    ..plain(face::FLAP, face::GATE)
                }
            }
            Face::Pool => {
                // Deep water, so that small words can be read, and a rope above and below them.
                super::print::water(p, s, h + 40.0, |_, _| 1.0);
                let g = face::basin(s.paper, s.ink, s.accent);
                p.fill((0.0, 0.0, w, h), |_, _| -1.0, alpha(g.deep, 0.56));
                super::print::rope(p, s, 46.0, w * 0.62);
                Dress {
                    area: (M, M + 6.0, w - 2.0 * M, h - 2.0 * M),
                    ink: g.white,
                    quiet: mix(g.white, g.deep, 0.22),
                    accent: g.sun,
                    num: face::LANE_BOLD,
                    ..plain(face::SWIM, face::LANE)
                }
            }
            Face::Gallery => {
                // One large picture, and the words are what it shows.
                super::print::museum(p, s, 0.0, [0.16, 0.5, 0.84]);
                let g = face::hall(s.paper, s.ink, s.accent);
                let e = 44.0;
                for i in 0..8 {
                    let k = 5.0 * i as f32;
                    let at = (
                        e + 10.0 - k,
                        e + 22.0 - k * 0.5,
                        w - 2.0 * e - 20.0 + 2.0 * k,
                        h - 2.0 * e + k,
                    );
                    p.plate(at, 8.0 + k, alpha(Color::BLACK, 0.04));
                }
                p.rect((e, e, w - 2.0 * e, h - 2.0 * e), g.frame);
                let i = e + 18.0;
                p.rect((i, i, w - 2.0 * i, h - 2.0 * i), g.mat);
                let m = i + 42.0;
                let ink = face::on(g.mat);
                Dress {
                    area: (m, m - 8.0, w - 2.0 * m, h - 2.0 * m + 14.0),
                    ink,
                    quiet: mix(ink, g.mat, 0.36),
                    accent: crate::theme::deep(s.accent, 4.6),
                    num: face::LABEL_BOLD,
                    tall: 1.16,
                    ..plain(face::WALL, face::LABEL)
                }
            }
            Face::Mercury => {
                super::print::stream(p, (M, M - 34.0, w - 2.0 * M), 0.36, s.accent);
                Dress { num: face::SHADE_BOLD, ..plain(face::CHROME_LIGHT, face::SHADE) }
            }
            Face::Dither => {
                // The sheet starts in colour and runs out into dots before the first words.
                super::print::dotted(p, (0.0, 0.0, w, M), 6, s.accent, |x, y| {
                    1.25 - 1.5 * y / (M - 18.0) - 0.5 * x / w
                });
                Dress { num: face::SHADE_BOLD, ..plain(face::GRAIN, face::SHADE) }
            }
            Face::Blueprint => {
                let (x, y, w, h) = super::print::squared(p, s);
                Dress {
                    area: (x + 44.0, y + 40.0, w - 88.0, h - 80.0),
                    quiet: mix(s.ink, s.paper, 0.24),
                    num: face::PLAN_BOLD,
                    ..plain(face::PLAN_BOLD, face::PLAN)
                }
            }
            Face::Cards => {
                let (x, y, w, h) = super::print::card_on_cloth(p, s, "A", 1);
                let paper = if s.light { Color::WHITE } else { mix(s.ink, Color::WHITE, 0.32) };
                let black = mix(if s.light { s.ink } else { s.paper }, Color::BLACK, 0.5);
                Dress {
                    area: (x + 30.0, y + 28.0, w - 60.0, h - 54.0),
                    ink: black,
                    quiet: mix(black, paper, 0.34),
                    accent: super::faces::cards::rich(s.accent, 5.2),
                    num: face::CARD,
                    tall: 1.2,
                    ..plain(face::CARD, face::TABLE)
                }
            }
            Face::Prix => {
                let top = super::print::programme(p, s);
                Dress {
                    area: (M, top + 40.0, w - 2.0 * M, h - top - 40.0 - M + 20.0),
                    num: face::RACE_BOLD,
                    k: 1.0,
                    tall: 1.2,
                    ..plain(face::RACE_LOUD, face::RACE)
                }
            }
            Face::Chrono => {
                super::print::waves(p, s, (w * 0.5, h * 0.46), 0.07);
                super::print::scale(p, s);
                plain(face::DIAL, face::DIAL)
            }
            Face::Cinema => {
                let pic = s.sum.as_ref().and_then(|s| s.songs.iter().find_map(|l| l.pic.as_ref()));
                let rim = 52.0;
                super::print::picture_house(p, s, pic, rim, 0.8);
                let (white, dark, lamp) = super::print::hall(s);
                let m = rim + 42.0;
                Dress {
                    area: (M, m, w - 2.0 * M, h - 2.0 * m),
                    ink: white,
                    quiet: mix(white, dark, 0.34),
                    accent: lamp,
                    tall: 1.3,
                    num: face::ORBIT,
                    ..plain(face::TITLE, face::ORBIT)
                }
            }
            Face::Desktop => {
                let foot = super::print::wall(p, s);
                let (m, top) = (54.0, 48.0);
                let name = s.sum.as_ref().map_or("Recap", |s| s.over.as_str());
                let at = (m, top, w - 2.0 * m, foot - top - 44.0);
                let (x, y, iw, ih) = super::print::window(p, s, at, name);
                let (grey, _, bar) = super::print::system(s);
                let field = if s.light { mix(s.paper, Color::WHITE, 0.6) } else { s.paper };
                Dress {
                    area: (x + 26.0, y + 14.0, iw - 52.0, ih - 26.0),
                    quiet: mix(s.ink, grey, 0.34),
                    accent: if s.light { bar } else { mix(s.accent, Color::WHITE, 0.3) },
                    plate: Some(field),
                    ..plain(face::SYSTEM_BOLD, face::SYSTEM)
                }
            }
            Face::Metro => {
                let x = super::print::lines(p, s, &[M + 28.0, h - M - 20.0]);
                Dress {
                    area: (x, M, w - M - x, h - 2.0 * M),
                    ..plain(face::SIGNS_BOLD, face::SIGNS)
                }
            }
        }
    }

    fn say(&self, s: &str) -> String {
        if self.upper {
            s.to_uppercase()
        } else {
            s.to_string()
        }
    }
    /// One line, cut off where it has no room.
    fn one(&self, p: &mut Print<'_>, s: &str, f: Font, size: f32, w: f32, side: Side) -> Block {
        let k = if f == self.head && f != self.body { self.tall } else { 1.0 };
        let said = if f == face::TITLE { s.to_uppercase() } else { self.say(s) };
        p.one(&said, f, size * self.k * k, w, side)
    }
    /// All of a name: smaller, or on two lines, if it is too long for one.
    fn snug(&self, p: &mut Print<'_>, s: &str, size: f32, (w, h): (f32, f32)) -> Block {
        let (f, tall) = (self.head, if self.head != self.body { self.tall } else { 1.0 });
        let said = if f == face::TITLE { s.to_uppercase() } else { self.say(s) };
        let most = size * self.k * tall;
        let (b, got) = p.fit(&said, f, (w, h.max(most * 1.2)), most, 1.1, Side::Left);
        if got == most && b.tall < most * 1.5 {
            return self.one(p, s, f, size, w, Side::Left);
        }
        b
    }
    /// Lettering in the manner of the interface.
    fn put(&self, p: &mut Print<'_>, b: &Block, x: f32, y: f32, c: Color, thick: f32) {
        match self.line {
            Some(line) => p.shout(b, x, y, c, line, thick),
            None => p.put(b, x, y, c),
        }
    }
}

/// A picture in the frame of the interface.
fn frame(p: &mut Print<'_>, s: &Spec, pic: Option<&Pixels>, (x, y, n): (f32, f32, f32)) {
    let at = (x, y, n, n);
    let (cx, cy, r) = (x + n / 2.0, y + n / 2.0, n / 2.0);
    let empty = mix(s.paper, s.ink, 0.14);
    match s.face {
        Face::Material => p.picture(pic, empty, at, cookie(cx, cy, r), 0),
        Face::Summit => {
            // It stands in the snow.
            p.plate((x + 2.0, y + 6.0, n, n), n * 0.02, alpha(Color::BLACK, 0.26));
            p.picture(pic, empty, at, super::print::boxed(at, 2.0), 0);
            let g = face::alp(s.paper, s.ink, s.accent);
            p.plate((x - n * 0.03, y + n - n * 0.035, n * 1.06, n * 0.07), n * 0.035, g.snow);
        }
        Face::Piano => {
            // On its own small ledge.
            p.plate((x, y + 6.0, n, n), n * 0.02, alpha(Color::BLACK, 0.3));
            p.picture(pic, empty, at, super::print::boxed(at, 2.0), 0);
            let g = face::grand(s.paper, s.ink, s.accent);
            p.rect((x - n * 0.05, y + n, n * 1.1, (n * 0.035).max(3.0)), g.brass);
        }
        Face::Departures => {
            p.plate(at, n * 0.03, face::airport(s.paper, s.ink, s.accent).gap);
            let t = (n * 0.028).clamp(2.0, 7.0);
            let at = (x + t, y + t, n - 2.0 * t, n - 2.0 * t);
            p.picture(pic, empty, at, super::print::boxed(at, 1.0), 0);
        }
        Face::Pool => {
            let g = face::basin(s.paper, s.ink, s.accent);
            p.plate(at, n * 0.05, Color { a: 1.0, ..g.white });
            let t = (n * 0.035).clamp(2.0, 9.0);
            let at = (x + t, y + t, n - 2.0 * t, n - 2.0 * t);
            p.picture(pic, empty, at, super::print::boxed(at, 2.0), 0);
        }
        Face::Gallery => {
            p.rect(at, face::hall(s.paper, s.ink, s.accent).frame);
            let t = (n * 0.03).clamp(2.0, 9.0);
            let at = (x + t, y + t, n - 2.0 * t, n - 2.0 * t);
            p.picture(pic, empty, at, super::print::boxed(at, 0.0), 0);
        }
        Face::Ink | Face::Mercury => p.picture(pic, empty, at, disc(cx, cy, r), 0),
        Face::Dither => {
            let cell = if n > 260.0 {
                6
            } else if n > 120.0 {
                3
            } else {
                2
            };
            super::print::halftone(p, s, pic, at, cell, 1.0)
        }
        Face::Glass => p.picture(pic, empty, at, boxed(at, n * 0.2), 0),
        // Something large gets the whole dial, a small one a ring.
        Face::Cosmos if n > 260.0 => {
            let r = r * 0.6;
            super::print::dial(p, s, (cx, cy + 10.0, r), 1.38);
            let at = (cx - r, cy + 10.0 - r, 2.0 * r, 2.0 * r);
            p.picture(pic, empty, at, disc(cx, cy + 10.0, r), 0);
        }
        Face::Cosmos => {
            let e = (n * 0.045).max(4.0);
            p.fill(at, super::print::hoop(cx, cy, r - 1.5, 2.2), s.accent);
            let at = (x + e, y + e, n - 2.0 * e, n - 2.0 * e);
            p.picture(pic, empty, at, disc(cx, cy, r - e), 0);
        }
        Face::Arcade => {
            let e = (n * 0.045).max(4.0).round();
            p.rect(at, s.wood.1);
            p.rect((x + e, y + e, n - 2.0 * e, n - 2.0 * e), s.wood.0);
            let at = (x + 2.0 * e, y + 2.0 * e, n - 4.0 * e, n - 4.0 * e);
            p.picture(pic, empty, at, boxed(at, 0.0), (n / 34.0).max(3.0) as u32);
        }
        Face::Deco => {
            let (e, cut) = ((n * 0.05).max(5.0), (n * 0.065).max(5.0));
            super::print::gilt(p, s, at, cut, (n * 0.014).max(2.0), e - 2.0);
            let at = (x + e, y + e, n - 2.0 * e, n - 2.0 * e);
            p.picture(pic, empty, at, super::print::notched(at, cut), 0);
        }
        Face::Desktop => {
            super::print::bevelled(p, at, s.paper, false, 5.0);
            let at = (x + 8.0, y + 8.0, n - 16.0, n - 16.0);
            p.picture(pic, empty, at, boxed(at, 0.0), 0);
        }
        Face::Scrapbook => {
            let (px, turn) = (n * 0.84, if n > 260.0 { -3.0 } else { ((y * 0.37) % 5.0) - 2.5 });
            super::print::polaroid(p, s, pic, px, (cx, cy), turn, None);
            if n > 260.0 {
                let at = (cx - n * 0.03, y + n * 0.045);
                super::print::tape(p, at, (n * 0.3, n * 0.075), -5.0, s.chord[4]);
            }
        }
        Face::Comic => {
            let black = Color::from_rgb8(17, 17, 17);
            let e = (n * 0.02).max(4.0);
            p.rect((x + e * 1.4, y + e * 1.6, n, n), black);
            p.rect(at, black);
            let at = (x + e, y + e, n - 2.0 * e, n - 2.0 * e);
            p.picture(pic, empty, at, boxed(at, 0.0), 0);
        }
        _ => p.picture(pic, empty, at, boxed(at, 0.0), 0),
    }
}

pub fn paint(s: &Spec) -> Option<RgbaImage> {
    let sum = s.sum.as_ref()?;
    let c = |v: f32| (v * 255.0).round() as u8;
    let blank = image::Rgba([c(s.paper.r), c(s.paper.g), c(s.paper.b), 255]);
    let ground = match s.face {
        Face::Lithic => card::ground(s)?,
        _ => RgbaImage::from_pixel(s.size.0, s.size.1, blank),
    };
    draw(ground, |p| {
        let d = Dress::of(p, s);
        if s.face == Face::Lithic {
            // The rows stand in front of the statue.
            let (h, some) = (p.h, sum.page > 0);
            let from = if some { 0.13 } else { 0.4 };
            p.all(|_, y| {
                (s.paper, ((y / h - from) / 0.14).clamp(0.0, 1.0) * if some { 0.8 } else { 0.62 })
            });
        }
        let under = head(p, &d, sum);
        match sum.page {
            0 => whole(p, s, &d, sum, under),
            1 => rows(p, s, &d, "Top songs", &sum.songs, under),
            _ => rows(p, s, &d, "Top artists", &sum.artists, under),
        }
    })
}

/// "My December 2026" and the name of the app. Returns where the rest begins.
fn head(p: &mut Print<'_>, d: &Dress, sum: &Sum) -> f32 {
    let (x, y, w, _) = d.area;
    let t = d.snug(p, &sum.over, 46.0, (w * 0.7, 0.0));
    // The masthead of Magazine and the strip of Grand Prix say it already.
    let name = if d.num == face::DIDONE || d.num == face::RACE_BOLD { "" } else { "Duskytunes" };
    let brand = d.one(p, name, d.body, 28.0, w * 0.28, Side::Right);
    if d.line.is_some() {
        d.put(p, &t, x, y, Color::WHITE, 5.0);
        d.put(p, &brand, x + w * 0.72, y + 12.0, Color::WHITE, 3.0);
    } else {
        p.put(&t, x, y, d.ink);
        p.put(&brand, x + w * 0.72, y + (t.tall - brand.tall) / 2.0, d.quiet);
    }
    y + 46.0 * 1.2 + 30.0
}

fn whole(p: &mut Print<'_>, s: &Spec, d: &Dress, sum: &Sum, top: f32) {
    let (x, y, w, h) = d.area;
    let foot = y + h;
    let tall = h > w * 1.6;
    let facts = 62.0;
    // The statue is the picture of Lithic.
    let bare = s.face == Face::Lithic;
    let all = foot - facts - top;
    let n = match (bare, tall) {
        (true, _) => 0.0,
        (_, true) => (all * 0.42).min(w * 0.8),
        _ => (all - 5.0 * 44.0 - 74.0 - 30.0).min(w * 0.5),
    };
    // The lists take what the picture leaves.
    let words = if tall && !bare { 330.0 } else { 0.0 };
    let row = ((all - n.max(330.0) - words - 74.0 - 40.0) / 5.0).clamp(42.0, 74.0);
    let lists = row * 5.0 + 74.0;
    let from = foot - facts - lists;
    let room = from - 30.0 - top;
    if n > 0.0 {
        let pic = sum.songs.iter().find_map(|l| l.pic.as_ref());
        frame(p, s, pic, (x, top, n));
    }
    let (nx, ny, nw, nh) = match (bare, tall) {
        (true, _) => (x, top, w * 0.62, room),
        (_, true) => (x, top + n + 34.0, w, room - n - 34.0),
        _ => (x + n + 44.0, top, w - n - 44.0, n),
    };
    let digits = d.say(&grouped(sum.minutes));
    let most = if tall { 250.0 } else { 210.0 } * d.tall;
    let space = (nw, (nh - 112.0 * d.tall).max(60.0));
    let (big, size) = p.fit(&digits, d.head, space, most, 1.0, Side::Left);
    let unit = d.snug(p, "minutes of music", 42.0, (nw, 0.0));
    let kind = d.one(p, sum.kind, d.head, 42.0, nw, Side::Left);
    let flaps = s.face == Face::Departures;
    // On flaps it is measured by them.
    let high = if flaps { super::print::flap_tall(&digits, (nw, most)) + 14.0 } else { big.tall };
    let all = high + unit.tall + kind.tall + 12.0;
    let mut at = ny + ((nh - all) / 2.0).max(0.0);
    if tall || bare {
        at = ny;
    }
    // The sun of Ink stands right behind it.
    let c = if s.face == Face::Ink { d.ink } else { d.accent };
    if flaps {
        super::print::on_flaps(p, s, &digits, (nx, at), (nw, most));
    } else {
        d.put(p, &big, nx, at, c, (size * 0.045).max(5.0));
    }
    at += high + 6.0;
    let words = if d.line.is_some() { Color::WHITE } else { d.ink };
    d.put(p, &unit, nx, at, words, 5.0);
    d.put(p, &kind, nx, at + unit.tall + 6.0, d.accent, 5.0);

    let gap = 32.0;
    let half = (w - gap) / 2.0;
    for (i, (name, lines)) in
        [("Top songs", &sum.songs), ("Top artists", &sum.artists)].into_iter().enumerate()
    {
        let x = x + i as f32 * (half + gap);
        let mut inset = 0.0;
        if let Some(c) = d.plate {
            let at = (x, from - 8.0, half, lists + 8.0);
            panel(p, s, at, c);
            inset = 24.0;
        } else {
            p.rect((x, from, half, if s.face == Face::Magazine { 4.0 } else { 2.0 }), d.ink);
        }
        let (x, wide) = (x + inset, half - 2.0 * inset);
        let t = d.one(p, name, d.head, 36.0, wide, Side::Left);
        p.put(
            &t,
            x,
            from + 14.0
                - (d.tall - 1.0) * 26.0
                - if matches!(s.face, Face::Deco | Face::Cinema) { 6.0 } else { 0.0 },
            if d.plate.is_some() { d.ink } else { d.accent },
        );
        for (i, l) in lines.iter().enumerate() {
            let y = from + 68.0 + i as f32 * row;
            let size = (row * 0.5).clamp(28.0, 33.0);
            let no = d.one(p, &(i + 1).to_string(), d.num, size, 40.0, Side::Left);
            p.put(&no, x, y, d.quiet);
            let t = d.one(p, &l.name, d.body, size, wide - 44.0, Side::Left);
            p.put(&t, x + 44.0, y, d.ink);
        }
    }
    let t = d.one(p, &sum.facts, d.body, 28.0, w, Side::Left);
    let c = if d.line.is_some() { Color::WHITE } else { d.quiet };
    d.put(p, &t, x, foot - t.tall, c, 3.0);
}

fn panel(p: &mut Print<'_>, s: &Spec, at: Rect, c: Color) {
    if s.face == Face::Scrapbook {
        let (x, y, w, h) = at;
        for i in 0..7 {
            let d = i as f32 * 1.6;
            let shade = Color { a: 0.035, ..Color::BLACK };
            p.plate((x - d * 0.6, y + 3.0, w + d * 1.2, h + d), 5.0, shade);
        }
        p.plate(at, 2.0, c);
        let k = (y * 0.013 + x * 0.01) as usize;
        let strip = s.chord[[3, 4, 2, 5][k % 4]];
        // Over the names of a row there is no room for it.
        let (at, size, turn) = if w > 3.0 * h {
            ((x + 7.0, y + 7.0), (74.0, 23.0), -42.0)
        } else {
            ((x + w * 0.5, y), (104.0, 27.0), -1.5)
        };
        return super::print::tape(p, at, size, turn, strip);
    }
    if s.face == Face::Desktop {
        return super::print::bevelled(p, at, c, false, 4.0);
    }
    if s.face != Face::Comic {
        let round: f32 = if s.face == Face::Material { 36.0 } else { 30.0 };
        return p.plate(at, round.min(at.3 / 2.0), c);
    }
    let black = Color::from_rgb8(17, 17, 17);
    let (x, y, w, h) = at;
    p.rect((x + 8.0, y + 9.0, w, h), black);
    p.rect(at, black);
    p.rect((x + 5.0, y + 5.0, w - 10.0, h - 10.0), c);
}

fn rows(p: &mut Print<'_>, s: &Spec, d: &Dress, name: &str, lines: &[Line], top: f32) {
    let (x, y, w, h) = d.area;
    let size = if h > w * 1.6 { 150.0 } else { 108.0 } * d.tall;
    let head = if s.face == Face::Departures {
        super::print::on_flaps(p, s, name, (x, top + 6.0), (w, size)) + 6.0
    } else {
        let (t, _) = p.fit(&d.say(name), d.head, (w, size * 1.3), size, 1.0, Side::Left);
        d.put(p, &t, x, top, d.accent, 8.0);
        t.tall
    };
    // The sun of Ink stands above the list.
    let sun = if s.face == Face::Ink && h > w * 1.6 { 78.0 } else { 0.0 };
    let from = top + head + 34.0 + sun;
    let gap = if d.plate.is_some() { 16.0 } else { 0.0 };
    let tall = ((y + h - from + gap) / 5.0).min(270.0);
    // A story has room for larger names.
    let more = (tall / 210.0).clamp(1.0, 1.2);
    for (i, l) in lines.iter().enumerate() {
        let y = from + i as f32 * tall;
        let row = tall - gap;
        let mut inset = 0.0;
        if let Some(c) = d.plate {
            panel(p, s, (x, y, w, row), c);
            inset = 22.0;
        } else if i > 0 {
            p.rect((x, y, w, 2.0), alpha(d.ink, 0.18));
        }
        let (x, w) = (x + inset, w - 2.0 * inset);
        let mid = y + row / 2.0;
        let no = d.one(p, &(i + 1).to_string(), d.num, 52.0, 70.0, Side::Left);
        p.put(&no, x, mid - no.tall / 2.0, if i == 0 { best(d) } else { d.quiet });
        let n = (row * 0.8).min(200.0);
        frame(p, s, l.pic.as_ref(), (x + 62.0, mid - n / 2.0, n));
        let side = 27.0 * d.k * theme::letter(d.body) * l.worth.chars().count() as f32 * 1.16 + 8.0;
        let worth = d.one(p, &l.worth, d.body, 27.0, side, Side::Right);
        p.put(&worth, x + w - side, mid - worth.tall / 2.0, d.quiet);
        let from = x + 62.0 + n + 28.0;
        let room = x + w - side - 16.0 - from;
        let by = d.one(p, &l.by, d.body, 28.0 * more, room, Side::Left);
        let apart = if d.upper { 12.0 } else { 2.0 };
        let t = d.snug(p, &l.name, 41.0 * more, (room, row - by.tall - apart - 10.0));
        let at = mid - (t.tall + by.tall + apart) / 2.0;
        p.put(&t, from, at, d.ink);
        p.put(&by, from, at + t.tall + apart, d.quiet);
    }
}
fn best(d: &Dress) -> Color {
    // The accent of Comic is only for lettering with a line around it.
    if d.line.is_some() {
        d.ink
    } else {
        d.accent
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use serde_json::json;
    use std::path::PathBuf;

    pub fn sum(page: usize) -> Sum {
        let names = [
            ("Do I Wanna Know?", "Arctic Monkeys"),
            ("Somebody That I Used to Know (feat. Kimbra)", "Gotye"),
            ("Midnight City", "M83"),
            ("Blinding Lights", "The Weeknd"),
            ("Teardrop", "Massive Attack"),
        ];
        let songs: Vec<Value> = names
            .iter()
            .enumerate()
            .map(|(i, (t, a))| json!({ "song": { "title": t, "artists": a }, "plays": 42 - i * 7 }))
            .collect();
        let artists: Vec<Value> = names
            .iter()
            .enumerate()
            .map(|(i, (_, a))| json!({ "name": a, "plays": 61 - i * 9, "secs": 14_000 - i * 2000 }))
            .collect();
        let d = json!({ "period": "2026-12", "secs": 104_520, "songs": 214, "artists": 63,
            "streak": 9, "hours": [900, 800], "topSongs": songs, "topArtists": artists });
        let mut s = Sum::from(&d, page);
        // `CARD_ART` is one cover out of a folder of them, and the rows take the ones beside it.
        let folder = std::env::var("CARD_ART")
            .ok()
            .and_then(|p| Some(PathBuf::from(p).parent()?.to_owned()));
        let mut covers: Vec<PathBuf> = folder
            .and_then(|f| std::fs::read_dir(f).ok())
            .map(|d| d.flatten().map(|f| f.path()).collect())
            .unwrap_or_default();
        covers.sort();
        for (i, l) in s.songs.iter_mut().chain(&mut s.artists).enumerate() {
            let art = covers.get(i % 5 + 1).and_then(|p| image::open(p).ok());
            let green = || RgbaImage::from_pixel(60, 40, image::Rgba([0, 255, 0, 255]));
            let art = art.map_or_else(green, |a| a.thumbnail(480, 480).to_rgba8());
            l.pic = Some((art.width(), art.height(), art.into_raw()));
        }
        s
    }

    #[test]
    fn the_facts_are_read_from_the_recap() {
        let s = sum(0);
        assert_eq!((s.over.as_str(), s.minutes, s.kind), ("My December 2026", 1742, "Night owl"));
        assert_eq!(s.facts, "214 songs, 63 artists, 9 days in a row");
        assert_eq!(
            (s.songs[0].worth.as_str(), s.artists[4].worth.as_str()),
            ("42 plays", "100 minutes")
        );
        assert!(Sum::from(&json!({ "period": "week" }), 1).songs.is_empty());
    }
}

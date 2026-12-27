//! The recap of a week, a month or a year: how long, what and when. Its share cards are drawn in
//! `sheet`.

use super::frame::hscroll;
use super::kit::*;
use super::media::{centred, scroll};
use crate::app::{text, App, Message, Page, Pending};
use crate::face::{self, Face};
use crate::playback::ToastKind;
use crate::theme::{self, alpha, fs};
use crate::widgets::chart::{chart, Bar, Look as Inks};
use crate::widgets::tally::{grouped, tally};
use crate::widgets::{arrive, label};
use iced::widget::{column, container, row, space, text as para};
use iced::{Center, Fill, Task};
use serde_json::{json, Value};

pub const WEEK: &str = "week";
const NIGHT: [usize; 7] = [22, 23, 0, 1, 2, 3, 4];

#[derive(Default)]
pub struct Recap {
    /// `week`, `2026-12` or `2026`. Empty until the page is opened.
    pub period: String,
    pub data: Option<Value>,
    error: String,
}

#[derive(Debug, Clone)]
pub enum R {
    Period(String),
    /// Plays the top songs from this one on.
    Play(usize),
    Artist(usize),
    Share,
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
fn month(period: &str) -> Option<&'static str> {
    MONTHS.get(period.get(5..7)?.parse::<usize>().ok()?.checked_sub(1)?).copied()
}
/// `December 2026`
pub fn name(period: &str) -> String {
    match month(period) {
        Some(m) => format!("{m} {}", &period[..4]),
        None if period == WEEK => "This week".into(),
        None => period.into(),
    }
}
fn arr<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    v.get(k).and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default()
}
fn num(v: &Value, k: &str) -> i64 {
    v.get(k).and_then(Value::as_i64).unwrap_or(0)
}
fn some(n: i64, one: &str) -> String {
    format!("{} {one}{}", grouped(n), if n == 1 { "" } else { "s" })
}

/// `2 days and 5 hours`
fn span(secs: i64) -> String {
    let (d, h, m) = (secs / 86_400, secs % 86_400 / 3600, secs % 3600 / 60);
    let parts = match (d, h, m) {
        (0, 0, m) => [(m, "minute"), (0, "")],
        (0, h, m) => [(h, "hour"), (m, "minute")],
        (d, h, _) => [(d, "day"), (h, "hour")],
    };
    let of = |(n, what): (i64, &str)| (n > 0).then(|| some(n, what));
    let parts: Vec<String> = parts.into_iter().filter_map(of).collect();
    if parts.is_empty() {
        "less than a minute".into()
    } else {
        parts.join(" and ")
    }
}

fn hours(d: &Value) -> Vec<i64> {
    arr(d, "hours").iter().map(|h| h.as_i64().unwrap_or(0)).collect()
}
fn share(of: &[i64], which: &[usize]) -> i64 {
    let all: i64 = of.iter().sum();
    let part: i64 = which.iter().filter_map(|h| of.get(*h)).sum();
    part * 100 / all.max(1)
}
/// What kind of listener this is, and why.
pub fn kind(hours: &[i64]) -> (&'static str, String) {
    let range = |a: usize, b: usize| (a..b).collect::<Vec<_>>();
    let kinds = [
        ("Night owl", NIGHT.to_vec(), "after 22:00"),
        ("Early bird", range(5, 11), "before 11:00"),
        ("Daydreamer", range(11, 17), "between 11:00 and 17:00"),
        ("Evening listener", range(17, 22), "between 17:00 and 22:00"),
    ];
    let shares = kinds.map(|(name, which, when)| (share(hours, &which), name, when));
    let best = shares.into_iter().max_by_key(|s| s.0).unwrap_or((0, "", ""));
    (best.1, format!("{} % of it played {}", best.0, best.2))
}
pub fn late(d: &Value) -> i64 {
    let h = hours(d);
    NIGHT.iter().filter_map(|i| h.get(*i)).sum()
}
pub fn listener(d: &Value) -> &'static str {
    kind(&hours(d)).0
}

/// "2026" is a year. "week" is as long, but isn't one.
fn is_year(period: &str) -> bool {
    period.len() == 4 && period.bytes().all(|b| b.is_ascii_digit())
}

/// How it stands next to the period before.
fn compared(d: &Value) -> Option<String> {
    let (period, today) = (text(d, "period"), text(d, "today"));
    let (now, before) = (num(d, "secs"), num(d, "before"));
    if before < 60 {
        return None;
    }
    let year = is_year(period);
    let last = if year {
        (period.parse::<i64>().ok()? - 1).to_string()
    } else {
        let m = MONTHS.iter().position(|m| Some(*m) == month(period))?;
        MONTHS[(m + 11) % 12].to_string()
    };
    // Not finished yet, so more or less would say nothing.
    if today.starts_with(period) {
        return Some(format!("All of {last} had {}.", some(before / 60, "minute")));
    }
    let more = (now - before) * 100 / before;
    Some(match more {
        0 => format!("Just as much as in {last}."),
        1.. => format!("{} % more than in {last}.", grouped(more)),
        _ => format!("{} % less than in {last}.", -more),
    })
}

/// Every day of the month, or every month of the year, with what was heard in it.
fn along(d: &Value) -> Vec<Bar> {
    let period = text(d, "period");
    let heard: Vec<(&str, i64)> = arr(d, "days")
        .iter()
        .filter_map(|p| Some((p.get(0)?.as_str()?, p.get(1)?.as_i64()?)))
        .collect();
    let slots: Vec<(String, String, String)> = if period == WEEK {
        let mut day = text(d, "today").to_string();
        let mut week = Vec::new();
        for _ in 0..7 {
            week.push((day.clone(), written(&day), written(&day)));
            day = day_before(&day);
        }
        week.reverse();
        week
    } else if is_year(period) {
        (1..=12)
            .map(|m| {
                let long = MONTHS[m - 1];
                (format!("{period}-{m:02}"), long[..3].to_string(), long.to_string())
            })
            .collect()
    } else {
        let year: i64 = period.get(..4).and_then(|y| y.parse().ok()).unwrap_or(2000);
        let m: usize = period.get(5..).and_then(|m| m.parse().ok()).unwrap_or(1);
        (1..=days_in(year, m))
            .map(|n| {
                let under = if n == 1 || n % 5 == 0 { n.to_string() } else { String::new() };
                let day = format!("{period}-{n:02}");
                let long = written(&day);
                (day, under, long)
            })
            .collect()
    };
    let sums: Vec<i64> = slots
        .iter()
        .map(|(key, ..)| heard.iter().filter(|h| h.0.starts_with(key)).map(|h| h.1).sum())
        .collect();
    let most = sums.iter().copied().max().unwrap_or(0);
    slots
        .into_iter()
        .zip(sums)
        .map(|((_, under, long), secs)| Bar {
            worth: secs as f32,
            under,
            tip: format!("{long}: {}", if secs > 0 { span(secs) } else { "nothing".into() }),
            loud: secs > 0 && secs == most,
        })
        .collect()
}
fn days_in(year: i64, month: usize) -> u32 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}
fn day_before(day: &str) -> String {
    let part = |r| day.get(r).and_then(|p: &str| p.parse::<i64>().ok()).unwrap_or(1);
    let (y, m, d) = (part(0..4), part(5..7), part(8..10));
    let (y, m, d) = match (m, d) {
        (1, 1) => (y - 1, 12, 31),
        (m, 1) => (y, m - 1, days_in(y, m as usize - 1) as i64),
        _ => (y, m, d - 1),
    };
    format!("{y:04}-{m:02}-{d:02}")
}
/// `2026-12-06` as `6 Dec`.
fn written(day: &str) -> String {
    let n = day.get(8..).unwrap_or_default().trim_start_matches('0');
    format!("{n} {}", month(day).map_or("", |m| &m[..3]))
}

impl App {
    pub fn load_recap(&mut self) {
        if self.recap.period.is_empty() {
            self.recap.period = crate::clock::month();
        }
        let period = self.recap.period.clone();
        self.request("get_recap", json!({ "period": period }), Pending::Recap(period));
    }
    pub fn recap_came(&mut self, period: String, res: Result<Value, String>) {
        if period != self.recap.period {
            return;
        }
        match res {
            Ok(d) => {
                // Opened on the first of the month, there is only the last one to look at.
                let last = arr(&d, "months").first().and_then(Value::as_str);
                let first_look = self.recap.data.is_none() && num(&d, "plays") == 0;
                if let Some(last) = last.filter(|_| first_look) {
                    self.recap.period = last.into();
                    self.recap.data = Some(d);
                    return self.load_recap();
                }
                self.recap.error.clear();
                self.recap.data = Some(d);
            }
            Err(e) => self.recap.error = e,
        }
    }

    pub fn recap(&mut self, r: R) -> Task<Message> {
        match r {
            R::Period(p) => {
                self.recap.period = p;
                self.load_recap();
            }
            R::Play(from) => {
                let Some(d) = &self.recap.data else { return Task::none() };
                let songs: Vec<Value> =
                    arr(d, "topSongs").iter().filter_map(|s| s.get("song").cloned()).collect();
                if songs.is_empty() {
                    return self.say("There are no songs in this recap yet", ToastKind::Info);
                }
                let from_name = format!("Recap, {}", name(&self.recap.period));
                let p = json!({ "items": songs, "start": from, "sourceName": from_name,
                    "shuffle": false });
                self.request("play_playlist", p, Pending::Report);
            }
            R::Artist(i) => {
                let artist = self.recap.data.as_ref().and_then(|d| arr(d, "topArtists").get(i));
                let id = artist.map(|a| text(a, "id").to_string()).unwrap_or_default();
                if !id.is_empty() {
                    return self.apply(Message::Nav(Page::Artist, json!({ "id": id })));
                }
            }
            R::Share => return self.card(super::card::C::Recap),
        }
        Task::none()
    }
}

fn chips<'a>(app: &App, d: &Value) -> El<'a> {
    let l = &app.look;
    let now = &app.recap.period;
    let this_year = text(d, "today").get(..4).unwrap_or_default();
    let chip =
        |p: &str, words: &str| chip(l, words, now == p, Message::Recap(R::Period(p.to_string())));
    let mut all = row![chip(WEEK, "This week")].spacing(8);
    let months: Vec<&str> = arr(d, "months").iter().filter_map(Value::as_str).collect();
    let mut years: Vec<&str> = months.iter().filter_map(|m| m.get(..4)).collect();
    years.dedup();
    for y in years {
        for m in months.iter().filter(|m| m.starts_with(y)) {
            let long = name(m);
            all = all.push(chip(m, if y == this_year { month(m).unwrap_or(&long) } else { &long }));
        }
        all = all.push(chip(y, &format!("All of {y}")));
    }
    hscroll(l, all)
}

fn sheet<'a>(l: &crate::ui::kit::Look, n: usize, what: impl Into<El<'a>>) -> El<'a> {
    // These two have only a line above, so nothing has to keep away from an edge.
    let side = if matches!(face::now(), Face::Minimal | Face::Magazine) { 0.0 } else { 20.0 };
    let body = container(what).padding([20.0, side]).width(Fill);
    crate::ui::settings::page::surface(l, n, false, body)
}

/// The bar behind a row shows how much of the first one it has.
fn ranked<'a>(app: &App, part: f32, what: impl Into<El<'a>>) -> El<'a> {
    let l = &app.look;
    let filled = ((part * 1000.0) as u16).clamp(1, 1000);
    let under = row![
        container(space())
            .width(iced::FillPortion(filled))
            .height(Fill)
            .style(plate_bare(alpha(l.accent, 0.13), l.radius())),
        space().width(iced::FillPortion(1001 - filled))
    ];
    iced::widget::stack![what.into()].push_under(under).into()
}

pub fn view(app: &App) -> El<'_> {
    let l = &app.look;
    let edge = pad(16.0, 10.0, 80.0, 0.0);
    let Some(d) = &app.recap.data else {
        let (words, failed) = match app.recap.error.as_str() {
            "" => ("Adding it all up\u{2026}", false),
            e => (e, true),
        };
        return centred(app, words, failed);
    };
    let chips = chips(app, d);
    if num(d, "plays") == 0 {
        let none = centred(app, "Nothing here yet. Play some music and it fills itself in.", false);
        return column![chips, none].padding(pad(16.0, 0.0, 0.0, 0.0)).into();
    }
    let period = text(d, "period");
    let wide = super::home::page_width(app);
    let two = wide >= 760.0;
    let ink = l.p.ink;

    // --- the number
    let minutes = num(d, "secs") / 60;
    let digits = grouped(minutes).len() as f32;
    let share =
        |part: f32| (wide * part - 60.0) / (digits * theme::letter(theme::display()) * 1.12);
    let big = share(if two { 0.52 } else { 1.0 }).clamp(44.0, theme::head(132.0));
    let going = text(d, "today").starts_with(period);
    let when = if going { format!("{} so far", name(period)) } else { name(period) };
    let mut words = format!("That is {} of music.", span(num(d, "secs")));
    if let Some(more) = compared(d) {
        words = format!("{words} {more}");
    }
    let share_it = btn(l, Some("card"), "Share", true, Message::Recap(R::Share));
    let play = btn(l, Some("play"), "Play the top songs", false, Message::Recap(R::Play(0)));
    let count = column![
        label(when).size(fs::MD).color(l.ink_muted()),
        tally(minutes, big, theme::display(), l.accent),
        label(if minutes == 1 { "minute" } else { "minutes" })
            .font(theme::display())
            .size(theme::head(fs::XL))
            .color(ink),
        para(words).size(fs::MD).color(l.ink_muted()),
        space().height(6),
        row![share_it, play].spacing(8).wrap().vertical_spacing(8)
    ]
    .spacing(8);

    let (who, why) = kind(&hours(d));
    let fact = |value: String, what: &str| {
        column![
            label(value).font(theme::display()).size(theme::head(fs::XL)).color(ink),
            label(what).size(fs::SM).color(l.ink_muted()).fill()
        ]
        .spacing(2)
        .width(Fill)
    };
    let mut facts = vec![
        fact(grouped(num(d, "plays")), "songs played"),
        fact(grouped(num(d, "songs")), "different ones"),
        fact(grouped(num(d, "artists")), "artists"),
        fact(some(num(d, "streak"), "day"), "in a row"),
        fact(some((late(d) + 1800) / 3600, "hour"), "late at night"),
    ];
    if let Some(new) = d.get("newSongs").and_then(Value::as_i64).filter(|n| *n > 0) {
        facts.push(fact(grouped(new), "heard for the first time"));
    }
    let mut grid = column![].spacing(18);
    let mut facts = facts.into_iter().peekable();
    while facts.peek().is_some() {
        let mut line = row![].spacing(16);
        for _ in 0..2 {
            line = match facts.next() {
                Some(f) => line.push(f),
                None => line.push(space().width(Fill)),
            };
        }
        grid = grid.push(line);
    }
    let kind_of = column![
        label(who).font(theme::display()).size(theme::head(fs::XL)).color(l.accent),
        para(why).size(fs::SM).color(l.ink_muted())
    ]
    .spacing(4);
    let facts = sheet(l, 1, column![kind_of, hline(l.line_soft()), grid].spacing(18));
    let top: El = if two {
        row![
            container(count).width(iced::FillPortion(11)),
            container(facts).width(iced::FillPortion(9))
        ]
        .spacing(32)
        .align_y(Center)
        .into()
    } else {
        column![count, facts].spacing(24).into()
    };

    // --- songs and artists
    let title =
        |s: &str| label(s.to_string()).font(theme::display()).size(theme::head(fs::XL)).color(ink);
    let rank = |i: usize| {
        label((i + 1).to_string()).font(theme::mono()).size(fs::SM).color(l.ink_muted()).width(22)
    };
    let shape = |px: f32| -> iced::border::Radius {
        match face::now() {
            Face::Material => face::lobes(px / 2.0, 0.2),
            Face::Lithic | Face::Minimal | Face::Magazine | Face::Arcade | Face::Comic => {
                l.inner().into()
            }
            _ => (px / 2.0).into(),
        }
    };
    let rows = |of: &[Value], what: Lines| -> El<'_> {
        let most = of.first().map_or(1, |r| num(r, "plays")).max(1);
        let mut c = column![].spacing(6);
        for (i, r) in of.iter().enumerate() {
            let plays = num(r, "plays");
            let px = 44.0;
            let (pic, one, two, msg) = match what {
                Lines::Songs => {
                    let s = &r["song"];
                    let pic = artwork(app, text(s, "thumbnail"), px, l.inner(), "music");
                    (pic, text(s, "title"), text(s, "artists").to_string(), R::Play(i))
                }
                Lines::Artists => {
                    let pic = artwork(app, text(r, "picture"), px, shape(px), "user");
                    let heard = some((num(r, "secs") + 30) / 60, "minute");
                    (pic, text(r, "name"), heard, R::Artist(i))
                }
            };
            let words = column![
                label(one).size(fs::MD).color(ink).fill(),
                label(two).size(fs::SM).color(l.ink_muted()).fill()
            ]
            .spacing(2)
            .width(Fill);
            let line = row![
                rank(i),
                pic,
                words,
                label(some(plays, "play")).size(fs::SM).color(l.ink_muted())
            ]
            .spacing(12)
            .padding([0, 12])
            .align_y(Center);
            let line = row_btn(l, line, 60.0, None, None, Message::Recap(msg));
            c = c.push(ranked(app, plays as f32 / most as f32, line));
        }
        c.into()
    };
    let songs = column![title("Top songs"), rows(arr(d, "topSongs"), Lines::Songs)];
    let artists = column![title("Top artists"), rows(arr(d, "topArtists"), Lines::Artists)];
    let (songs, artists) = (songs.spacing(12).width(Fill), artists.spacing(12).width(Fill));
    let lists: El = if two {
        row![songs, artists].spacing(32).into()
    } else {
        column![songs, artists].spacing(28).into()
    };

    // --- when
    let look = || Inks {
        ink,
        quiet: l.ink_muted(),
        accent: l.accent,
        paper: l.p.paper,
        chord: face::chord(&l.t, l.accent),
    };
    let days = chart(along(d), look(), 190.0);
    let heard = hours(d);
    let clock = heard.iter().enumerate().map(|(h, secs)| Bar {
        worth: *secs as f32,
        under: if h % 6 == 0 || h == 23 { format!("{h}:00") } else { String::new() },
        tip: format!(
            "{h}:00 to {}:00: {}",
            (h + 1) % 24,
            if *secs > 0 { span(*secs) } else { "nothing".into() }
        ),
        loud: NIGHT.contains(&h),
    });
    let clock = chart(clock.collect(), look(), 190.0);
    let head = |a: &str, b: &str| {
        column![title(a), label(b.to_string()).size(fs::SM).color(l.ink_muted()).fill()].spacing(4)
    };
    let days_head = if is_year(period) { "Month by month" } else { "Day by day" };
    let best =
        if is_year(period) { "The fullest month stands out" } else { "The fullest day stands out" };
    let days = sheet(l, 2, column![head(days_head, best), days].spacing(12));
    let clock = sheet(
        l,
        3,
        column![head("Around the clock", "The hours of the night stand out"), clock].spacing(12),
    );
    let when: El = if wide >= 980.0 {
        row![days, clock].spacing(24).into()
    } else {
        column![days, clock].spacing(24).into()
    };

    let page = column![top, lists, when].spacing(44);
    let page = arrive(period.to_string(), (0.0, 18.0), None, page);
    scroll(app, column![chips, page].spacing(28).padding(edge))
}

#[derive(Clone, Copy)]
enum Lines {
    Songs,
    Artists,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_week_is_not_a_year() {
        assert!(is_year("2026"));
        assert!(!is_year(WEEK));
        assert!(!is_year("2026-12"));
    }

    #[test]
    fn times_and_names_read_well() {
        assert_eq!(span(59), "less than a minute");
        assert_eq!(span(3660), "1 hour and 1 minute");
        assert_eq!(span(7200), "2 hours");
        assert_eq!(span(86_400 * 2 + 3600 * 5 + 90), "2 days and 5 hours");
        assert_eq!(
            (name("2026-12"), name("2026"), name(WEEK)),
            ("December 2026".into(), "2026".into(), "This week".into())
        );
        assert_eq!(written("2026-02-06"), "6 Feb");
        assert_eq!(
            (day_before("2026-03-01"), day_before("2026-01-01")),
            ("2026-02-28".into(), "2025-12-31".into())
        );
        assert_eq!((days_in(2028, 2), days_in(2026, 2), days_in(2026, 11)), (29, 28, 30));
    }

    #[test]
    fn the_kind_of_listener_follows_the_clock() {
        let at = |h: usize| {
            let mut all = vec![1; 24];
            all[h] = 1000;
            kind(&all).0
        };
        assert_eq!(
            (at(1), at(7), at(13), at(20)),
            ("Night owl", "Early bird", "Daydreamer", "Evening listener")
        );
    }

    #[test]
    fn the_bars_cover_the_whole_period() {
        let d = json!({ "period": "2026-11", "days": [["2026-11-05", 600], ["2026-11-06", 60]] });
        let bars = along(&d);
        assert_eq!(bars.len(), 30);
        assert!(bars[4].loud && !bars[5].loud && bars[4].under == "5" && bars[5].under.is_empty());
        assert_eq!(bars[4].tip, "5 Nov: 10 minutes");
        assert_eq!(bars[0].tip, "1 Nov: nothing");
        let year =
            along(&json!({ "period": "2026", "days": [["2026-11-05", 600], ["2026-11-06", 60]] }));
        assert_eq!((year.len(), year[10].worth), (12, 660.0));
    }

    #[test]
    fn a_month_that_goes_on_is_not_called_less() {
        let mut d =
            json!({ "period": "2026-12", "today": "2026-12-26", "secs": 600, "before": 6000 });
        assert_eq!(compared(&d).unwrap(), "All of November had 100 minutes.");
        d["today"] = json!("2027-01-02");
        assert_eq!(compared(&d).unwrap(), "90 % less than in November.");
        d["before"] = json!(0);
        assert_eq!(compared(&d), None);
        let year = json!({ "period": "2026", "today": "2027-01-02", "secs": 300, "before": 100 });
        assert_eq!(compared(&year).unwrap(), "200 % more than in 2025.");
    }
}

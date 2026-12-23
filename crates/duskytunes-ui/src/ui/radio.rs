//! RadioPage.qml: live stations from the Radio Browser directory.

use super::frame::vscroll;
use super::home::page_width;
use super::kit::*;
use super::media::{hero, Hero};
use super::tracks;
use crate::app::{text, App, Message};
use crate::theme::{self, alpha, fs};
use crate::widgets::{icon, label};
use iced::widget::{column, container, row, space, stack, text as para};
use iced::{Center, Color, Fill};
use serde_json::{json, Value};

pub const PAGE: usize = 36;
const CELL: f32 = 296.0;

#[derive(Default)]
pub struct Radio {
    /// Which load the page is waiting for; an older one's reply is dropped.
    pub request: u64,
    pub input: String,
    pub query: String,
    pub stations: Vec<Value>,
    pub loading: bool,
    pub loading_more: bool,
    pub has_more: bool,
    pub error: String,
    /// The station being tuned in to.
    pub tuning: String,
}

/// "DE · MP3 · 128 kbps".
fn detail(s: &Value) -> String {
    let place =
        if text(s, "countryCode").is_empty() { text(s, "country") } else { text(s, "countryCode") };
    let rate =
        s.get("bitrate").and_then(Value::as_u64).filter(|b| *b > 0).map(|b| format!("{b} kbps"));
    let parts = [place.to_string(), text(s, "codec").to_string(), rate.unwrap_or_default()];
    let parts: Vec<String> = parts.into_iter().filter(|p| !p.is_empty()).collect();
    if parts.is_empty() {
        "Live stream".into()
    } else {
        parts.join(" \u{b7} ")
    }
}

fn tags(s: &Value) -> Vec<&str> {
    text(s, "tags").split(',').map(str::trim).filter(|t| !t.is_empty()).take(3).collect()
}

pub fn view(app: &App) -> El<'_> {
    let l = &app.look;
    let r = &app.radio;
    let what = if r.query.is_empty() {
        "Top stations".into()
    } else {
        format!("Results for \u{201c}{}\u{201d}", r.query)
    };
    let head = hero(
        app,
        Hero {
            eyebrow: "RADIO",
            title: "Airwaves",
            meta: format!("{what} \u{b7} {} stations", r.stations.len()),
            glyph: "radio",
            primary: Some(("Top stations", Message::RadioTop)),
            more: false,
            ..Hero::default()
        },
    );
    let bar = container(
        row![
            icon("search", fs::MD).color(l.ink_muted()),
            field(
                l,
                "stations",
                "Search stations by name\u{2026}",
                &r.input,
                fs::MD,
                Message::RadioInput,
                Message::RadioSearch
            )
        ]
        .spacing(8)
        .align_y(Center),
    )
    .padding([0, 12])
    .width(360)
    .height(40)
    .align_y(Center)
    .style(plate(l.p.paper_lift, l.line(), l.radius()));
    let search = row![
        typed(l, bar),
        pill(l, Some("search"), "Search", true, (!r.loading).then_some(Message::RadioSearch))
    ]
    .spacing(8);
    let mut col = column![head, search, hline(l.line())].spacing(16);
    if r.loading || r.stations.is_empty() {
        let (over, title, body) = match (r.loading, r.error.is_empty()) {
            (true, _) => (
                "TUNING",
                "Finding live stations.",
                "Trying available Radio Browser mirrors without blocking the player.",
            ),
            (_, false) => ("SIGNAL LOST", "Radio directory unavailable.", r.error.as_str()),
            _ => (
                "NO MATCH",
                "No stations found.",
                "Try a shorter station name or return to the popular directory.",
            ),
        };
        let mut c = column![
            eyebrow(over, l.ink_faint()),
            label(title).size(fs::MD).color(l.p.ink_dim),
            container(para(body).size(fs::SM).color(l.ink_muted())).max_width(560)
        ]
        .spacing(8);
        if !r.loading && !r.error.is_empty() {
            c = c.push(pill(l, None, "Try again", false, Some(Message::RadioSearch)));
        } else if !r.loading && !r.query.is_empty() {
            c = c.push(pill(l, None, "Top stations", false, Some(Message::RadioTop)));
        }
        return vscroll(l, "page", col.push(container(c).padding(pad(16.0, 0.0, 0.0, 0.0)))).into();
    }

    let w = page_width(app);
    let cols = ((w / 192.0).floor() as usize).max(1);
    let cell = ((w - 1.0) / cols as f32).floor();
    let rows: Vec<&[Value]> = r.stations.chunks(cols).collect();
    let shown = tracks::window(rows.len(), CELL, app.route().media.scroll, app.size.height);
    let mut grid = column![space().height(shown.start as f32 * CELL)];
    for chunk in &rows[shown.clone()] {
        grid = grid.push(row(chunk
            .iter()
            .map(|s| container(station(app, s)).padding(6).width(cell).height(CELL).into())));
    }
    grid = grid.push(space().height((rows.len() - shown.end) as f32 * CELL));
    let foot: El = if r.has_more {
        let name = if r.loading_more { "Finding more\u{2026}" } else { "Load more stations" };
        pill(l, None, name, false, (!r.loading_more).then_some(Message::RadioMore))
    } else {
        eyebrow("END OF THIS SIGNAL SET", l.ink_faint())
    };
    col = col.push(grid).push(container(foot).center_x(Fill).padding(pad(16.0, 0.0, 80.0, 0.0)));
    vscroll(l, "page", col)
        .on_scroll(|v| {
            let y = v.absolute_offset().y;
            Message::Scrolled(y, v.content_bounds().height - y - v.bounds().height)
        })
        .into()
}

fn station<'a>(app: &'a App, s: &'a Value) -> El<'a> {
    let l = &app.look;
    let live = container(eyebrow("LIVE", l.p.sun))
        .padding([2, 4])
        .style(plate_bare(alpha(l.p.paper, 0.82), 4.0));
    let art = stack![
        artwork(app, text(s, "favicon"), 96.0, l.radius(), "radio"),
        container(live).width(96).height(96).padding(4).align_y(iced::Bottom)
    ];
    let lh = theme::natural_line(theme::UI);
    let name = container(para(text(s, "name")).size(fs::MD).line_height(lh).color(l.p.ink))
        .clip(true)
        .max_height((fs::MD * lh * 2.0).ceil());
    let mut col = column![
        art,
        name,
        label(detail(s)).font(theme::MONO).size(fs::MICRO).color(l.ink_muted()).fill()
    ]
    .spacing(8)
    .width(Fill)
    .height(Fill);
    let tags = tags(s);
    if !tags.is_empty() {
        let chips = tags.into_iter().map(|t| {
            container(eyebrow(&t.to_uppercase(), l.ink_faint()))
                .padding([0, 6])
                .center_y(20)
                .style(plate(Color::TRANSPARENT, l.line_soft(), l.radius()))
                .into()
        });
        col = col.push(container(row(chips).spacing(4)).width(Fill).clip(true));
    }
    let id = text(s, "stationUuid");
    let name = if app.radio.tuning == id { "Tuning\u{2026}" } else { "Play" };
    let play =
        app.radio.tuning.is_empty().then(|| Message::RadioPlay(id.into(), text(s, "name").into()));
    let mut buttons = row![tight_pill(l, Some("play"), name, true, play)].spacing(8);
    if !text(s, "homepage").is_empty() {
        let open = Message::Call("open_external", json!({ "url": text(s, "homepage") }));
        buttons = buttons.push(tight_pill(l, Some("link"), "Site", false, Some(open)));
    }
    col = col.push(space::vertical()).push(buttons);
    container(col)
        .padding(12)
        .width(Fill)
        .height(Fill)
        .clip(true)
        .style(plate(l.p.paper_lift, l.line(), l.radius()))
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_station_says_what_it_knows() {
        assert_eq!(
            detail(
                &json!({ "countryCode": "DE", "country": "Germany", "codec": "MP3", "bitrate": 128 })
            ),
            "DE \u{b7} MP3 \u{b7} 128 kbps"
        );
        assert_eq!(detail(&json!({ "country": "Italy", "bitrate": 0 })), "Italy");
        assert_eq!(detail(&json!({})), "Live stream");
        assert_eq!(tags(&json!({ "tags": "jazz, ,rock,pop,dnb" })), ["jazz", "rock", "pop"]);
    }
}

//! TrackList.qml: the track table. Only the rows near the view are built, so a list of thousands
//! costs the same as a list of forty.

use super::home::page_width;
use super::kit::*;
use crate::app::{text, App, MenuFor, Message};
use crate::ids;
use crate::playback::Track;
use crate::theme::{self, fs, size, Theme};
use crate::widgets::{icon, label, reveal};
use iced::widget::{column, container, mouse_area, row, space, stack};
use iced::{Center, Fill};
use serde_json::Value;
use std::ops::Range;

#[derive(Clone)]
pub struct Opts {
    pub thumbs: bool,
    pub album: bool,
    /// Where these came from ("from" in the queue), and whether rows can be removed.
    pub source: String,
    pub removable: bool,
    /// Build only the rows around this scroll offset; `None` builds all.
    pub scroll: Option<f32>,
}

impl Default for Opts {
    fn default() -> Self {
        Self { thumbs: true, album: true, source: String::new(), removable: false, scroll: None }
    }
}

/// The rows to build for a scroll offset: the visible ones and a generous margin, which also
/// covers the page header above the table.
pub fn window(n: usize, row_h: f32, scroll: f32, view_h: f32) -> Range<usize> {
    let first = ((scroll - 600.0) / row_h).floor().max(0.0) as usize;
    let count = ((view_h + 1200.0) / row_h).ceil() as usize;
    let first = first.min(n);
    first..(first + count).min(n)
}

pub fn table<'a>(app: &'a App, songs: &[&Value], o: Opts, on: impl Fn(usize) -> Message) -> El<'a> {
    let l = &app.look;
    let wide = o.album && page_width(app) >= 900.0;
    let h = |s: &str| label(s).font(theme::mono()).size(fs::MICRO).color(l.ink_faint());
    let mut head = row![h("#").width(40).center()].spacing(12).align_y(Center);
    if o.thumbs {
        head = head.push(space().width(40));
    }
    head = head
        .push(container(h("Title")).width(iced::FillPortion(3)))
        .push(container(h("Artist")).width(iced::FillPortion(2)));
    if wide {
        head = head.push(h("Album").width(192));
    }
    head = head
        .push(h("Plays").width(88).align_right())
        .push(h("Length").width(56).align_right())
        .push(space().width(76));
    let head = column![container(head).padding([0, 8]).center_y(31), hline(l.line())];

    let n = songs.len();
    let shown = o.scroll.map_or(0..n, |y| window(n, size::ROW_H, y, app.size.height));
    let mut rows = column![space().height(shown.start as f32 * size::ROW_H)];
    for i in shown.clone() {
        rows = rows.push(track_row(app, songs[i], i, wide, &o, on(i)));
    }
    column![head, rows.push(space().height((n - shown.end) as f32 * size::ROW_H))].into()
}

fn track_row<'a>(
    app: &'a App,
    song: &Value,
    index: usize,
    wide: bool,
    o: &Opts,
    play: Message,
) -> El<'a> {
    let l = &app.look;
    let t = Track(song);
    let id = t.id();
    let on = app.pb.now.as_ref().is_some_and(|n| text(n, "videoId") == id);
    let lead: El = if on {
        icon("music", fs::MD).color(l.accent).into()
    } else {
        label((index + 1).to_string()).font(theme::mono()).size(fs::SM).color(l.ink_muted()).into()
    };
    let mut title =
        row![label(t.title()).size(fs::MD).color(if on { l.accent } else { l.p.ink }).fill()]
            .spacing(6)
            .align_y(Center);
    if t.explicit() {
        title = title.push(explicit(l));
    }
    let glyph = ids::source_glyph(&id);
    if !glyph.is_empty() {
        title = title.push(icon(glyph, 14.0).color(theme::provider_color(ids::provider_of(&id))));
    }
    let cell = |s: String| label(s).size(fs::SM).color(l.ink_muted());
    let mut r = row![container(lead).center_x(40)].spacing(12).align_y(Center);
    if o.thumbs {
        r = r.push(artwork(app, &t.thumbnail(), 40.0, l.radius(), "music"));
    }
    r = r
        .push(container(title).width(iced::FillPortion(3)))
        .push(cell(t.artists()).width(iced::FillPortion(2)));
    if wide {
        r = r.push(cell(t.album()).width(192));
    }
    r = r
        .push(
            label(text(song, "play_count"))
                .size(fs::SM)
                .color(l.ink_faint())
                .width(88)
                .align_right(),
        )
        .push(
            label(t.duration())
                .font(theme::mono())
                .size(fs::XS)
                .color(l.ink_faint())
                .width(56)
                .align_right(),
        )
        .push(space().width(76));

    let liked = app.ratings.get(&id).map(String::as_str).unwrap_or(text(song, "rating")) == "like";
    let can_rate = !ids::is_local(&id) && !ids::is_radio(&id);
    let heart = || -> El<'a> {
        if !can_rate {
            return space().into();
        }
        ib("heart")
            .size(fs::MD)
            .dia(36.0)
            .active(liked)
            .on(l, Some(Message::Rate(id.clone(), !liked)))
    };
    let h = size::ROW_H - 1.0;
    let tail = |more: El<'a>| {
        container(row![heart(), container(more).width(36)].spacing(4))
            .padding([0, 8])
            .width(Fill)
            .align_x(iced::Right)
            .center_y(h)
    };
    let menu = Message::OpenMenu(MenuFor::Track {
        song: song.clone(),
        source: o.source.clone(),
        remove: o.removable.then_some(index),
    });
    let base = row_btn(
        l,
        container(r).padding([0, 8]),
        h,
        on.then(|| Theme::accent_soft(l.accent)),
        None,
        play,
    );
    let base = if liked { over(base, tail(space().into())) } else { base };
    let hint: El = if on { space().into() } else { icon("play", fs::MD).color(l.p.ink).into() };
    let more = ib("more").size(fs::MD).dia(36.0).on(l, Some(menu.clone()));
    let top = stack![
        container(container(hint).center_x(40)).padding([0, 8]).width(Fill).center_y(h),
        tail(more)
    ];
    let line: El = if on {
        space().height(1).into()
    } else {
        container(hline(l.line_soft())).padding([0, 8]).into()
    };
    mouse_area(column![reveal(base, top).from(24.0, 0.0), line]).on_right_press(menu).into()
}

#[cfg(test)]
mod tests {
    use super::window;
    #[test]
    fn only_rows_near_the_view_are_built() {
        assert_eq!(window(10, 52.0, 0.0, 900.0), 0..10);
        let r = window(5000, 52.0, 52.0 * 1000.0, 900.0);
        assert!(r.len() < 50 && r.start < 1000 && r.end > 1018, "{r:?}");
        // Whatever the offset, the visible rows are inside, header or not (0..400 px of header).
        for y in (0..260_000).step_by(777) {
            let r = window(5000, 52.0, y as f32, 900.0);
            let first_visible = ((y as f32 - 400.0) / 52.0).max(0.0) as usize;
            assert!(
                r.start <= first_visible
                    && (r.end == 5000 || r.end as f32 * 52.0 >= y as f32 + 500.0)
            );
        }
        assert_eq!(window(0, 52.0, 9e5, 900.0), 0..0);
    }
}

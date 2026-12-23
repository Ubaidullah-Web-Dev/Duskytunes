//! A Wayland window can neither place itself nor stay on top. Under Hyprland its control socket can
//! do both for the mini player; anywhere else the mini player is an ordinary floating window.

use serde_json::Value;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

pub const MINI: &str = "duskytunes-mini";

async fn ask(cmd: &str) -> Option<String> {
    let sig = std::env::var("HYPRLAND_INSTANCE_SIGNATURE").ok()?;
    let run = std::env::var("XDG_RUNTIME_DIR").ok()?;
    let mut s =
        tokio::net::UnixStream::connect(format!("{run}/hypr/{sig}/.socket.sock")).await.ok()?;
    s.write_all(cmd.as_bytes()).await.ok()?;
    let mut out = String::new();
    tokio::time::timeout(Duration::from_secs(1), s.read_to_string(&mut out)).await.ok()?.ok()?;
    Some(out)
}

/// Hyprland takes Lua calls since its Lua configuration, and plain words before that.
async fn act(lua: &str, words: &str) {
    if ask(&format!("dispatch {lua}")).await.is_some_and(|r| r.trim() != "ok") {
        let _ = ask(&format!("dispatch {words}")).await;
    }
}

async fn json(cmd: &str) -> Option<Value> {
    serde_json::from_str(&ask(&format!("j/{cmd}")).await?).ok()
}

fn num(v: &Value, k: &str) -> f64 {
    v.get(k).and_then(Value::as_f64).unwrap_or(0.0)
}

/// `(x, y, width, height)` of the window and of its screen, in the same coordinates.
type Rect = (f64, f64, f64, f64);

/// The mini player, its screen, and whether it floats.
fn find(clients: &Value, monitors: &Value) -> Option<(Rect, Rect, bool)> {
    let c = clients.as_array()?.iter().find(|c| c["class"] == MINI)?;
    let m = monitors.as_array()?.iter().find(|m| m["id"] == c["monitor"])?;
    let pair = |k: &str| Some((c[k][0].as_f64()?, c[k][1].as_f64()?));
    let ((x, y), (w, h)) = (pair("at")?, pair("size")?);
    let scale = num(m, "scale").max(0.1);
    let turned = num(m, "transform") as i64 % 2 == 1;
    let (mw, mh) = if turned {
        (num(m, "height"), num(m, "width"))
    } else {
        (num(m, "width"), num(m, "height"))
    };
    let floats = c["floating"].as_bool().unwrap_or(false);
    Some(((x, y, w, h), (num(m, "x"), num(m, "y"), mw / scale, mh / scale), floats))
}

/// The window's top left when its gaps to the right and bottom edges are these.
fn corner(win: Rect, mon: Rect, right: f64, bottom: f64) -> (i64, i64) {
    let x = (mon.0 + mon.2 - win.2 - right).clamp(mon.0, (mon.0 + mon.2 - win.2).max(mon.0));
    let y = (mon.1 + mon.3 - win.3 - bottom).clamp(mon.1, (mon.1 + mon.3 - win.3).max(mon.1));
    (x.round() as i64, y.round() as i64)
}

/// Tell Hyprland, for this session only, that the mini player floats: before it opens, or it is
/// tiled first and shows at the size of the screen. Hyprland without Lua is left to [`settle`].
pub async fn prepare() {
    let _ = ask(&format!(
        "eval hl.window_rule({{ name = '{MINI}', match = {{ class = '^({MINI})$' }}, \
         float = true, pin = true, rounding = 16, border_size = 0 }})"
    ))
    .await;
}

/// Float the mini player over every workspace at `size`, `right` and `bottom` from the screen's
/// corner. A busy desktop can take a while to show it, or tile it first and hand it that size, so
/// this looks again until it is as asked.
pub async fn settle(right: f32, bottom: f32, size: iced::Size) {
    let w = format!("class:^({MINI})$");
    let (sw, sh) = (size.width.round() as f64, size.height.round() as f64);
    let mut dressed = false;
    let since = std::time::Instant::now();
    while since.elapsed() < Duration::from_secs(15) {
        let (Some(c), Some(m)) = (json("clients").await, json("monitors").await) else {
            // Not Hyprland: give the compositor time to take the fixed size in.
            return tokio::time::sleep(Duration::from_millis(400)).await;
        };
        let Some((win, mon, floats)) = find(&c, &m) else {
            tokio::time::sleep(Duration::from_millis(50)).await;
            continue;
        };
        let (x, y) = corner((win.0, win.1, sw, sh), mon, right as f64, bottom as f64);
        let near = |a: f64, b: f64| (a - b).abs() <= 2.0;
        let sized = near(win.2, sw) && near(win.3, sh);
        if dressed && floats && sized && near(win.0, x as f64) && near(win.1, y as f64) {
            return;
        }
        if !floats {
            act(
                &format!("hl.dsp.window.float({{ action = 'enable', window = '{w}' }})"),
                &format!("setfloating {w}"),
            )
            .await;
        }
        act(
            &format!(
                "hl.dsp.window.resize({{ x = {sw}, y = {sh}, relative = false, window = '{w}' }})"
            ),
            &format!("resizewindowpixel exact {sw} {sh},{w}"),
        )
        .await;
        act(
            &format!("hl.dsp.window.move({{ x = {x}, y = {y}, window = '{w}' }})"),
            &format!("movewindowpixel exact {x} {y},{w}"),
        )
        .await;
        if !dressed {
            dressed = true;
            // `pin` toggles where there is no Lua: only once, on a window just opened.
            act(
                &format!("hl.dsp.window.pin({{ action = 'enable', window = '{w}' }})"),
                &format!("pin {w}"),
            )
            .await;
            // The card draws its own round corners and border.
            for (prop, v) in [("rounding", "16"), ("border_size", "0")] {
                act(
                    &format!(
                        "hl.dsp.window.set_prop({{ prop = '{prop}', value = '{v}', window = '{w}' }})"
                    ),
                    &format!("setprop {w} {prop} {v}"),
                )
                .await;
            }
        }
        tokio::time::sleep(Duration::from_millis(80)).await;
    }
}

/// How the mini player was left.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Left {
    /// Its gaps to the screen's right and bottom edges.
    At(f32, f32),
    /// Tiled: its size and place are the compositor's, not the user's.
    Tiled,
    /// The compositor does not say.
    Unknown,
}

pub async fn mini_corner() -> Left {
    let (Some(c), Some(m)) = (json("clients").await, json("monitors").await) else {
        return Left::Unknown;
    };
    left(find(&c, &m))
}

fn left(found: Option<(Rect, Rect, bool)>) -> Left {
    match found {
        Some(((x, y, w, h), m, true)) => Left::At(
            (m.0 + m.2 - x - w).round().max(0.0) as f32,
            (m.1 + m.3 - y - h).round().max(0.0) as f32,
        ),
        Some(_) => Left::Tiled,
        None => Left::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn the_mini_player_is_found_and_kept_on_its_screen() {
        let c = json!([{ "class": "x", "monitor": 0 }, { "class": MINI, "monitor": 1, "at": [2000, 100], "size": [724, 356], "floating": true }]);
        let m = json!([{ "id": 0 }, { "id": 1, "x": 1920, "y": 0, "width": 2560, "height": 1440, "scale": 1.25, "transform": 0 }]);
        let (win, mon, floats) = find(&c, &m).unwrap();
        assert!(floats);
        assert_eq!(left(find(&c, &m)), Left::At(1244.0, 696.0));
        let tiled = json!([{ "class": MINI, "monitor": 1, "at": [1920, 0], "size": [2048, 1152], "floating": false }]);
        assert_eq!(left(find(&tiled, &m)), Left::Tiled);
        assert_eq!(mon, (1920.0, 0.0, 2048.0, 1152.0));
        assert_eq!(corner(win, mon, 24.0, 24.0), (1920 + 2048 - 724 - 24, 1152 - 356 - 24));
        assert_eq!(corner(win, mon, 9000.0, -50.0), (1920, 1152 - 356));
        assert!(find(&json!([]), &m).is_none());
    }
}

//! The numbers behind the equaliser: what its filters do to every frequency, ready-made curves, and
//! curves from elsewhere (AutoEq, Equalizer APO, ArchiveTune) fitted to its bands.

use super::{Band, Eq, Fx, BANDS};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::OnceLock;

const RATE: f64 = 48_000.0;
pub const MOST: f64 = 12.0;

/// |H| in dB of a two-pole filter at `hz`.
fn response(b: [f64; 3], a: [f64; 3], hz: f64) -> f64 {
    let w = std::f64::consts::TAU * hz.min(RATE * 0.49) / RATE;
    let size = |c: [f64; 3]| {
        let re = c[0] + c[1] * w.cos() + c[2] * (2.0 * w).cos();
        let im = c[1] * w.sin() + c[2] * (2.0 * w).sin();
        re * re + im * im
    };
    10.0 * (size(b) / size(a)).log10()
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Peak,
    Low,
    High,
}
/// One filter of the usual cookbook, as the daemon runs them.
fn filter(kind: Kind, f: f64, gain: f64, q: f64, hz: f64) -> f64 {
    if gain == 0.0 {
        return 0.0;
    }
    let w = std::f64::consts::TAU * f / RATE;
    let (c, k, amp) = (w.cos(), w.sin() / (2.0 * q), 10f64.powf(gain / 40.0));
    if kind == Kind::Peak {
        let b = [1.0 + k * amp, -2.0 * c, 1.0 - k * amp];
        return response(b, [1.0 + k / amp, -2.0 * c, 1.0 - k / amp], hz);
    }
    // The high shelf is the low one seen from the other end.
    let (c, turn) = if kind == Kind::Low { (c, 1.0) } else { (-c, -1.0) };
    let (up, down, k) = (amp + 1.0, amp - 1.0, 2.0 * amp.sqrt() * k);
    let b =
        [amp * (up - down * c + k), turn * 2.0 * amp * (down - up * c), amp * (up - down * c - k)];
    let a = [up + down * c + k, turn * -2.0 * (down + up * c), up + down * c - k];
    response(b, a, hz)
}

/// What the bands add up to at a frequency.
pub fn db_at(bands: &[Band], hz: f64) -> f64 {
    bands.iter().map(|b| filter(Kind::Peak, b.frequency, b.gain, b.q, hz)).sum()
}

/// Everything that is boosted: the bands while they are on, and the bass.
pub fn whole(fx: &Fx, hz: f64) -> f64 {
    let eq = if fx.eq.enabled { db_at(&fx.eq.bands, hz) } else { 0.0 };
    eq + filter(Kind::Low, 110.0, fx.bass, 0.6, hz)
}
/// What the daemon sets aside for it, in dB.
pub fn headroom(fx: &Fx) -> f64 {
    let at = |i: i32| 20.0 * 1000f64.powf(i as f64 / 240.0);
    let most = (0..=240).map(|i| whole(fx, at(i))).fold(0.0, f64::max);
    if fx.headroom {
        most * 0.65
    } else {
        0.0
    }
}

/// Turn the bands' gains until together they follow `goal`. Neighbours overlap, so it goes round
/// them, each correcting what the others leave at its place; a little is let go so that they do
/// not work against each other.
fn fit(bands: &mut [Band], goal: impl Fn(f64) -> f64) {
    let goal: Vec<f64> = bands.iter().map(|b| goal(b.frequency)).collect();
    for _ in 0..12 {
        for i in 0..bands.len() {
            let left = goal[i] - db_at(bands, bands[i].frequency);
            let b = &mut bands[i];
            b.gain = (b.gain + left - 0.03 * b.gain).clamp(-MOST, MOST);
        }
    }
    for b in bands {
        b.gain = (b.gain * 10.0).round() / 10.0;
        if b.gain.abs() < 0.05 {
            b.gain = 0.0;
        }
    }
}

/// Fresh bands that follow `goal`: narrower than flat ones, to follow it closely.
fn drawn(goal: impl Fn(f64) -> f64) -> Eq {
    let mut bands = BANDS.map(|frequency| Band { frequency, gain: 0.0, q: 1.8 }).to_vec();
    fit(&mut bands, goal);
    Eq { enabled: true, bands }
}

/// Between points given as frequency and dB, straight on the musical scale.
fn through(points: &[(f64, f64)], hz: f64) -> f64 {
    let i = points.partition_point(|p| p.0 < hz);
    match (i.checked_sub(1).and_then(|i| points.get(i)), points.get(i)) {
        (Some(a), Some(z)) => {
            let t = (hz / a.0).ln() / (z.0 / a.0).ln();
            a.1 + (z.1 - a.1) * t
        }
        (Some(p), None) | (None, Some(p)) => p.1,
        (None, None) => 0.0,
    }
}

const POINTS: [f64; 10] =
    [32.0, 64.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0];
const CURVES: [(&str, [f64; 10]); 13] = [
    ("Flat", [0.0; 10]),
    ("Bass", [6.0, 5.5, 4.0, 1.5, 0.0, 0.0, 0.0, 0.0, 0.5, 0.5]),
    ("Deep bass", [8.0, 6.5, 2.0, -0.5, -1.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
    ("Punch", [5.0, 4.5, 2.0, -1.0, -2.0, -1.0, 0.5, 2.5, 4.0, 4.5]),
    ("Warm", [3.0, 3.0, 2.5, 1.5, 0.5, 0.0, -1.0, -1.5, -2.0, -2.0]),
    ("Clear", [-1.0, -1.0, -0.5, 0.0, 0.0, 0.5, 1.5, 3.0, 4.0, 4.5]),
    ("Vocal", [-3.0, -2.0, -1.0, 0.5, 2.0, 3.5, 3.5, 2.0, 0.5, 0.0]),
    ("Hip-hop", [6.0, 5.5, 3.0, 1.0, -1.0, -0.5, 1.0, 0.5, 2.0, 3.0]),
    ("Electronic", [5.5, 5.0, 1.5, 0.0, -1.5, 1.0, 0.5, 1.5, 3.5, 4.5]),
    ("Rock", [4.5, 3.5, 2.0, -0.5, -1.5, -0.5, 1.5, 3.0, 3.5, 3.5]),
    ("Acoustic", [3.0, 2.5, 2.0, 0.5, 1.0, 0.5, 1.5, 2.0, 2.5, 1.5]),
    ("Classical", [3.0, 2.5, 1.5, 1.0, -0.5, -0.5, 0.0, 1.5, 2.5, 3.0]),
    ("Late night", [-5.0, -4.0, -1.0, 1.0, 2.0, 2.5, 2.0, 1.0, -1.0, -3.0]),
];

pub fn presets() -> &'static [(&'static str, Eq)] {
    static P: OnceLock<Vec<(&str, Eq)>> = OnceLock::new();
    P.get_or_init(|| {
        CURVES
            .iter()
            .map(|(name, c)| {
                let points: Vec<_> = POINTS.into_iter().zip(*c).collect();
                (*name, drawn(|hz| through(&points, hz)))
            })
            .collect()
    })
}

pub fn alike(a: &Eq, b: &Eq) -> bool {
    a.bands.len() == b.bands.len()
        && a.bands.iter().zip(&b.bands).all(|(a, b)| {
            let still = a.gain == 0.0 && b.gain == 0.0;
            still
                || ((a.gain - b.gain).abs() < 0.06
                    && (a.q - b.q).abs() < 0.06
                    && (a.frequency - b.frequency).abs() < 1.5)
        })
}

/// Bass, middle and treble: how much of a frequency belongs to each.
pub fn share(tone: usize, hz: f64) -> f64 {
    let rise = |from: f64, to: f64| {
        let t = ((hz / from).ln() / (to / from).ln()).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let (bass, treble) = (1.0 - rise(130.0, 420.0), rise(2200.0, 6000.0));
    [bass, 1.0 - bass - treble, treble][tone]
}
pub fn tone(bands: &[Band], tone: usize) -> f64 {
    let (sum, all) = bands.iter().fold((0.0, 0.0), |(sum, all), b| {
        let k = share(tone, b.frequency);
        (sum + db_at(bands, b.frequency) * k, all + k)
    });
    if all > 0.0 {
        sum / all
    } else {
        0.0
    }
}
/// Bring one of the three to `to`, keeping the shape of the curve within it.
pub fn set_tone(bands: &mut [Band], which: usize, to: f64) {
    let shares: Vec<f64> = bands.iter().map(|b| share(which, b.frequency)).collect();
    let (one, two): (f64, f64) = shares.iter().fold((0.0, 0.0), |(a, b), k| (a + k, b + k * k));
    let more = (to - tone(bands, which)) * if two > 0.0 { one / two } else { 0.0 };
    if bands.iter().all(|b| b.gain == 0.0 && b.q == 1.0) {
        // Untouched: the narrower ones follow a curve without working against each other.
        bands.iter_mut().for_each(|b| b.q = 1.8);
    }
    let was = bands.to_vec();
    fit(bands, |hz| db_at(&was, hz) + more * share(which, hz));
}

/// A sound somebody kept: the equaliser and what goes with it, but not tempo, pitch or reverb.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    pub fx: Fx,
}
impl Profile {
    pub fn of(name: &str, fx: &Fx) -> Self {
        let keep = Fx { speed: 1.0, semitones: 0, reverb: 0.0, ..fx.clone() };
        Profile { name: name.trim().chars().take(40).collect(), fx: keep }
    }
    /// Over what is set now.
    pub fn put_on(&self, fx: &mut Fx) {
        *fx = Fx { speed: fx.speed, semitones: fx.semitones, reverb: fx.reverb, ..self.fx.clone() };
        fx.eq.enabled = true;
    }
    pub fn is_on(&self, fx: &Fx) -> bool {
        let same = |a: f64, b: f64| (a - b).abs() < 0.01;
        alike(&self.fx.eq, &fx.eq)
            && same(self.fx.bass, fx.bass)
            && same(self.fx.width, fx.width)
            && same(self.fx.crossfeed, fx.crossfeed)
            && same(self.fx.preamp, fx.preamp)
    }
}

/// Profiles as ArchiveTune writes them, which therefore can read ours; what it has no word for
/// goes along under our own name.
pub fn export(all: &[Profile]) -> String {
    let all: Vec<Value> = all
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let bands = &p.fx.eq.bands;
            json!({
                "id": format!("duskytunes-{i}"),
                "name": p.name,
                "bandCenterFreqHz": bands.iter().map(|b| b.frequency.round() as i64).collect::<Vec<_>>(),
                "bandLevelsMb": bands.iter().map(|b| (b.gain * 100.0).round() as i64).collect::<Vec<_>>(),
                "outputGainMb": (p.fx.preamp * 100.0).round() as i64,
                "outputGainEnabled": p.fx.preamp != 0.0,
                "bassBoostStrength": (p.fx.bass.max(0.0) / MOST * 1000.0).round() as i64,
                "bassBoostEnabled": p.fx.bass > 0.0,
                "virtualizerStrength": (p.fx.width * 1000.0).round() as i64,
                "virtualizerEnabled": p.fx.width > 0.0,
                "autoHeadroomEnabled": p.fx.headroom,
                "duskytunes": p.fx,
            })
        })
        .collect();
    serde_json::to_string_pretty(&json!({ "profiles": all })).unwrap_or_default()
}

/// Curves written by this app, ArchiveTune, AutoEq or Equalizer APO. Empty if it is none of them.
pub fn import(text: &str, name: &str) -> Vec<Profile> {
    if let Ok(v) = serde_json::from_str::<Value>(text.trim()) {
        let one = [v.clone()];
        let all = v.get("profiles").unwrap_or(&v).as_array().map_or(&one[..], Vec::as_slice);
        return all.iter().take(100).filter_map(from_json).collect();
    }
    let fx = |eq| Fx { eq, ..Fx::default() };
    let made =
        |eq| vec![Profile::of(if name.trim().is_empty() { "Imported" } else { name }, &fx(eq))];
    if let Some(line) = text.lines().find_map(|l| l.trim().strip_prefix("GraphicEQ:")) {
        let mut points: Vec<(f64, f64)> = line
            .split(';')
            .filter_map(|p| {
                let mut p = p.split_whitespace().map(str::parse::<f64>);
                Some((p.next()?.ok()?, p.next()?.ok()?))
            })
            .filter(|p| p.0 > 0.0 && p.0.is_finite() && p.1.is_finite())
            .collect();
        points.sort_by(|a, b| a.0.total_cmp(&b.0));
        points.dedup_by(|a, b| a.0 == b.0);
        if points.len() < 2 {
            return Vec::new();
        }
        // Such curves are written downwards from their highest point; the room is made for us.
        let mid = through(&points, 1000.0);
        return made(drawn(|hz| through(&points, hz) - mid));
    }
    let filters: Vec<_> = text.lines().filter_map(apo).take(64).collect();
    if filters.is_empty() {
        return Vec::new();
    }
    made(drawn(|hz| filters.iter().map(|(k, f, g, q)| filter(*k, *f, *g, *q, hz)).sum()))
}

/// `Filter 1: ON PK Fc 105 Hz Gain -2.2 dB Q 0.70`
fn apo(line: &str) -> Option<(Kind, f64, f64, f64)> {
    let words: Vec<&str> = line.trim().strip_prefix("Filter")?.split_whitespace().collect();
    if !words.contains(&"ON") {
        return None;
    }
    let after = |k: &str| {
        let i = words.iter().position(|w| *w == k)?;
        words.get(i + 1)?.replace(',', ".").parse::<f64>().ok().filter(|v| v.is_finite())
    };
    let kind = words.iter().find_map(|w| match *w {
        "PK" | "PEQ" | "Modal" => Some(Kind::Peak),
        "LS" | "LSC" | "LSQ" => Some(Kind::Low),
        "HS" | "HSC" | "HSQ" => Some(Kind::High),
        _ => None,
    })?;
    let f = after("Fc").filter(|f| (10.0..=23_000.0).contains(f))?;
    let q = after("Q").unwrap_or(0.7).clamp(0.1, 20.0);
    Some((kind, f, after("Gain")?.clamp(-30.0, 30.0), q))
}

fn from_json(v: &Value) -> Option<Profile> {
    let name = v.get("name").and_then(Value::as_str).unwrap_or("Imported");
    if let Some(fx) = v.get("duskytunes").or_else(|| v.get("fx")) {
        let fx: Fx = serde_json::from_value(fx.clone()).ok()?;
        return Some(Profile::of(name, &fx.tidy()?));
    }
    let list = |k: &str| -> Vec<f64> {
        let l = v.get(k).and_then(Value::as_array);
        l.into_iter().flatten().filter_map(Value::as_f64).collect()
    };
    let num = |k: &str| v.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    let on = |k: &str| v.get(k).and_then(Value::as_bool) != Some(false);
    let mut points: Vec<(f64, f64)> = list("bandCenterFreqHz")
        .into_iter()
        .zip(list("bandLevelsMb").into_iter().map(|mb| mb / 100.0))
        .filter(|p| p.0 > 0.0)
        .collect();
    points.sort_by(|a, b| a.0.total_cmp(&b.0));
    points.dedup_by(|a, b| a.0 == b.0);
    if points.is_empty() {
        return None;
    }
    let part = |k: &str, flag: &str| if on(flag) { (num(k) / 1000.0).clamp(0.0, 1.0) } else { 0.0 };
    let gain = if on("outputGainEnabled") { num("outputGainMb") / 100.0 } else { 0.0 };
    let fx = Fx {
        eq: drawn(|hz| through(&points, hz)),
        bass: (part("bassBoostStrength", "bassBoostEnabled") * MOST).round(),
        width: part("virtualizerStrength", "virtualizerEnabled"),
        preamp: gain.clamp(-MOST, MOST),
        ..Fx::default()
    };
    Some(Profile::of(name, &fx))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_do_what_they_are_named_for() {
        let near = |a: f64, b: f64, by: f64| assert!((a - b).abs() < by, "{a} is not {b}");
        near(filter(Kind::Peak, 1000.0, 6.0, 1.0, 1000.0), 6.0, 1e-6);
        near(filter(Kind::Peak, 1000.0, 6.0, 1.0, 40.0), 0.0, 0.1);
        near(filter(Kind::Low, 100.0, 5.0, 0.7, 20.0), 5.0, 0.3);
        near(filter(Kind::Low, 100.0, 5.0, 0.7, 8000.0), 0.0, 0.05);
        near(filter(Kind::High, 8000.0, -4.0, 0.7, 20000.0), -4.0, 0.3);
        near(filter(Kind::High, 8000.0, -4.0, 0.7, 100.0), 0.0, 0.05);
    }

    #[test]
    fn presets_follow_their_curves() {
        for ((name, eq), (_, curve)) in presets().iter().zip(CURVES) {
            for (hz, want) in POINTS.into_iter().zip(curve) {
                let got = db_at(&eq.bands, hz);
                assert!((got - want).abs() < 1.0, "{name} at {hz}: {got} for {want}");
            }
        }
        // And are told apart.
        let all = presets();
        for (i, a) in all.iter().enumerate() {
            assert_eq!(all.iter().position(|b| alike(&a.1, &b.1)), Some(i));
        }
        assert!(alike(&Eq::default(), &all[0].1), "flat is flat however wide the bands");
    }

    #[test]
    fn tones_move_their_own_part() {
        let mut eq = Eq::default();
        set_tone(&mut eq.bands, 0, 6.0);
        assert!((tone(&eq.bands, 0) - 6.0).abs() < 0.8, "{}", tone(&eq.bands, 0));
        assert!(tone(&eq.bands, 2).abs() < 0.3);
        set_tone(&mut eq.bands, 2, -4.0);
        assert!((tone(&eq.bands, 2) + 4.0).abs() < 0.8 && tone(&eq.bands, 0) > 5.0);
        for hz in [30.0, 300.0, 1000.0, 3000.0, 9000.0] {
            assert!(((0..3).map(|t| share(t, hz)).sum::<f64>() - 1.0).abs() < 1e-9);
        }
    }

    #[test]
    fn profiles_from_elsewhere_are_read() {
        let auto = "Preamp: -6.0 dB\nFilter 1: ON LSC Fc 105 Hz Gain 5.5 dB Q 0.70\n\
                    Filter 2: ON PK Fc 2100 Hz Gain -4.0 dB Q 1.40\nFilter 3: OFF PK Fc 50 Hz Gain 9 dB Q 1";
        let p = &import(auto, "HD 600")[0];
        assert_eq!(p.name, "HD 600");
        assert!((db_at(&p.fx.eq.bands, 40.0) - 5.3).abs() < 1.0);
        assert!((db_at(&p.fx.eq.bands, 2000.0) + 4.0).abs() < 1.0);

        let p = &import("GraphicEQ: 20 -2.0; 100 -2.0; 1000 -6.0; 10000 -6.0; 20000 -9", "")[0];
        assert_eq!(p.name, "Imported");
        assert!((db_at(&p.fx.eq.bands, 64.0) - 4.0).abs() < 1.0);

        let theirs = r#"{"profiles":[{"id":"1","name":"Car","bandCenterFreqHz":[60,230,910,3600,14000],
            "bandLevelsMb":[600,200,0,100,400],"bassBoostStrength":500,"virtualizerStrength":300,
            "virtualizerEnabled":false,"outputGainMb":-200}]}"#;
        let p = &import(theirs, "")[0];
        assert_eq!((p.name.as_str(), p.fx.bass, p.fx.width, p.fx.preamp), ("Car", 6.0, 0.0, -2.0));
        assert!((db_at(&p.fx.eq.bands, 64.0) - 5.8).abs() < 1.0);

        for bad in ["", "hello", "{}", "[1]", "Filter 1: ON PK Fc x Hz", "GraphicEQ: ;"] {
            assert!(import(bad, "").is_empty(), "{bad}");
        }
    }

    #[test]
    fn ours_come_back_as_they_went() {
        let mut fx = Fx { bass: 4.0, width: 0.3, crossfeed: 0.5, speed: 1.5, ..Fx::default() };
        fx.eq = presets()[3].1.clone();
        let p = Profile::of(" Mine ", &fx);
        assert_eq!((p.name.as_str(), p.fx.speed), ("Mine", 1.0));
        assert_eq!(import(&export(std::slice::from_ref(&p)), ""), [p.clone()]);
        let mut now = Fx { speed: 0.8, ..Fx::default() };
        assert!(!p.is_on(&now));
        p.put_on(&mut now);
        assert!(p.is_on(&now) && now.speed == 0.8);
        // What the daemon would refuse is not taken in.
        let wild = export(&[p]).replace("\"bass\": 4.0", "\"bass\": 400.0");
        assert_eq!(import(&wild, "")[0].fx.bass, MOST);
    }
}

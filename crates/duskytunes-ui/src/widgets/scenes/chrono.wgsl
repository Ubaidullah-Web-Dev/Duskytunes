// Chrono: a watch. The case and its dial, the hands over them, smaller watches of all kinds, and the
// scale a song runs along. Metal is brushed around the middle, so its light only depends on the angle.

const ROUNDS_ITSELF = -1;

fn draw(kind: i32, at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    switch kind {
        case 0: { return tapped(at); }
        case 1: { return hearted(at, size); }
        case 2: { return open(at, size); }
        case 4: { return watch(at, size); }
        case 5: { return hands(at, size); }
        case 6: { return bezel(at, size); }
        case 7: { return strapped(at, size); }
        case 8: { return scale(at, size); }
        case 10: { return lap(at, size); }
        case 11: { return square(at, size); }
        case 12: { return tally(at, size); }
        default: { return rosette(at, size); }
    }
}

/// How far around the dial, 0 to 1 from the top and to the right.
fn round_at(v: vec2<f32>) -> f32 {
    return fract(atan2(v.x, -v.y) / (2.0 * PI) + 1.0);
}
/// One of `n` marks around the middle, from `near` to `far`, `wide` across. Returns its distance.
fn marks(v: vec2<f32>, n: f32, near: f32, far: f32, wide: f32) -> f32 {
    let r = length(v);
    let side = abs(fract(round_at(v) * n + 0.5) - 0.5) / n * 2.0 * PI * r - wide * 0.5;
    return max(side, abs(r - (near + far) * 0.5) - (far - near) * 0.5);
}
/// Light on metal that is brushed in circles: `dark` and `bright` follow each other around.
fn brushed(v: vec2<f32>, dark: vec3<f32>, bright: vec3<f32>) -> vec3<f32> {
    let a = atan2(v.y, v.x);
    let k = 0.5 + 0.30 * cos(4.0 * a + 0.9) + 0.20 * cos(6.0 * a - 1.7);
    return mix(dark, bright, clamp(k, 0.0, 1.0));
}
/// A leaf-shaped hand that points at `turned`, from a little behind the middle to `long`.
fn leaf(v: vec2<f32>, turned: f32, long: f32, wide: f32) -> f32 {
    let q = turn(v, turned * 2.0 * PI);
    let y = -q.y / long;
    let half = wide * select(mix(0.35, 1.0, clamp((y + 0.16) / 0.78, 0.0, 1.0)),
        max(1.0 - (y - 0.62) / 0.38, 0.0), y > 0.62);
    return max(abs(q.x) - half, max(-y - 0.16, y - 1.0) * long);
}

// ---- what happens ----

/// A ring of seconds runs once around the pointer.
fn tapped(at: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let slow = 1.0 - pow(1.0 - t, 3.0);
    let v = at - s.p.zw;
    let r = 8.0 + 14.0 * slow;
    let behind = slow * 1.15 - round_at(v);
    let there = step(0.0, behind) * (1.0 - smoothstep(0.35, 1.0, t));
    var c = over(vec4(0.0), s.ink[0], edge(marks(v, 24.0, r - 2.0, r + 2.5, 1.4)) * there);
    return over(c, s.ink[1], edge(leaf(v, slow * 1.15, r - 3.0, 1.5)) * (1.0 - t));
}

/// The heart fills as a hand goes round behind it, and the minutes stand around it for a moment.
fn hearted(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let u = s.p.z / 24.0;
    let up = s.p.w > 0.5;
    let v = at - size * 0.5;
    let slow = 1.0 - pow(1.0 - t, 2.4);
    let k = select(1.0 - slow, slow, up);
    let a = round_at(v + vec2(0.0, 1.0) * u);
    var c = over(vec4(0.0), s.ink[1], edge(abs(heart(v, u)) - 0.75 * u));
    let part = select(0.0, 1.0, a <= k || k >= 0.999);
    c = over(c, s.ink[0], edge(body(v, u, 1.0)) * part);
    if (up) {
        let far = u * 15.0;
        let shown = step(a, k) * (1.0 - smoothstep(0.55, 1.0, t));
        c = over(c, s.ink[2], edge(marks(v, 12.0, far - 1.6 * u, far + 1.6 * u, 1.5 * u)) * shown);
    }
    return c;
}

/// A hand sweeps once around the page and takes the old one with it.
fn open(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let k = t * t * (3.0 - 2.0 * t) * 1.02;
    let v = at - size * 0.5;
    let a = round_at(v);
    let ahead = (a - k) * 2.0 * PI * length(v);
    var c = vec4(s.ink[0].rgb, s.ink[0].a * edge(-ahead));
    let q = turn(v, k * 2.0 * PI);
    let hand = max(abs(q.x) - 1.1, q.y);
    // A faint shine follows the hand.
    let after = clamp(1.0 - (k - a) * 9.0, 0.0, 1.0) * step(a, k);
    c = over(c, s.ink[2], after * after * 0.10 * (1.0 - t));
    return over(c, s.ink[2], edge(hand) * min((1.0 - t) * 5.0, 1.0));
}

// ---- the watch ----

/// The case and the dial, without the scale of the song. q: how large the cover is, 1 with a crown,
/// how far the upper and the lower pusher are pressed.
/// ink: dark and bright metal, dark and bright dial, print on the dial, the ring.
fn watch(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let v = at - size * 0.5;
    let all = min(size.x, size.y) * 0.5;
    let r0 = all * 0.90;
    let r = length(v);
    let a = round_at(v);
    // What it throws on the table. It ends before the picture does.
    let fall = length(v - vec2(0.0, all * 0.035)) - r0;
    var c = vec4(0.0, 0.0, 0.0, 0.5 * (1.0 - smoothstep(-all * 0.04, all * 0.062, fall)));
    let metal = brushed(v, s.ink[0].rgb, s.ink[1].rgb);
    if (s.q.y > 0.5) {
        // Two pushers and the crown between them.
        for (var i = -1; i <= 1; i++) {
            let q = turn(v, PI * 0.5 + f32(i) * 0.5);
            let half = vec2(select(0.040, 0.058, i == 0), select(0.040, 0.050, i == 0)) * all;
            let low = select(select(s.q.w, s.q.z, i < 0), 0.0, i == 0) * half.y * 0.9;
            let d = box(q + vec2(0.0, r0 + half.y * 0.8 - low), half, all * 0.010);
            let over_it = 0.5 + 0.5 * cos(q.x / half.x * 2.2);
            var m = mix(s.ink[0].rgb, s.ink[1].rgb, over_it);
            if (i == 0) { m *= 0.78 + 0.22 * smoothstep(0.25, 0.5, abs(fract(q.x / half.x * 4.5) - 0.5) * 2.0); }
            c = over(c, vec4(m, 1.0), edge(d));
        }
    }
    c = over(c, vec4(metal, 1.0), edge(r - r0));
    // Polished edges between the parts.
    c = over(c, s.ink[1], edge(abs(r - r0 * 0.992) - 0.5) * 0.7);
    // The ring with the minutes of the song.
    let ring = s.ink[5].rgb * (0.86 + 0.34 * smoothstep(r0 * 0.82, r0 * 0.97, r));
    c = over(c, vec4(ring, 1.0), edge(r - r0 * 0.965));
    // The dial, with its own rim.
    c = over(c, vec4(brushed(turn(v, 0.7), s.ink[0].rgb, s.ink[1].rgb), 1.0), edge(r - r0 * 0.845));
    let face = brushed(turn(v, 0.35), s.ink[2].rgb, s.ink[3].rgb);
    c = over(c, vec4(face, 1.0), edge(r - r0 * 0.825));
    // The rim stands higher and shades the dial from above.
    let shade = smoothstep(-r0 * 0.035, 0.0, length(v + vec2(0.0, -r0 * 0.02)) - r0 * 0.825);
    c = over(c, vec4(0.0, 0.0, 0.0, 0.22), shade * edge(r - r0 * 0.825));
    let print = s.ink[4];
    c = over(c, print, edge(marks(v, 60.0, r0 * 0.79, r0 * 0.815, 1.0)) * 0.9);
    // Twelve polished batons, half of each in the shade. The small dials take the place of two.
    let i = floor(a * 12.0 + 0.5) % 12.0;
    if (!(i == 3.0 || i == 9.0)) {
        let q = turn(v, i / 12.0 * 2.0 * PI);
        let half = vec2(select(0.013, 0.021, i % 3.0 == 0.0), 0.060) * r0;
        let p = q + vec2(0.0, r0 * 0.715);
        let under = box(p - turn(vec2(0.0, r0 * 0.008), i / 12.0 * 2.0 * PI), half, 1.0);
        c = over(c, vec4(0.0, 0.0, 0.0, 0.34), 1.0 - smoothstep(-r0 * 0.008, r0 * 0.012, under));
        let m = mix(s.ink[1].rgb, s.ink[0].rgb * 0.86, edge(-p.x));
        c = over(c, vec4(m, 1.0), edge(box(p, half, 1.0)));
    }
    // The small dials: volume on the left, the queue on the right.
    for (var j = 0; j < 2; j++) {
        let left = j == 0;
        let q = v - vec2(select(0.605, -0.605, left) * r0, 0.0);
        let d = length(q);
        let rr = r0 * 0.165;
        if (d > rr + 2.0) { continue; }
        c = over(c, vec4(mix(s.ink[2].rgb, s.ink[3].rgb, 0.25), 1.0), edge(d - rr));
        let groove = abs(fract(d / 2.6) - 0.5) * 2.0;
        c = over(c, print, smoothstep(0.55, 1.0, groove) * 0.10 * edge(d - rr * 0.80));
        c = over(c, print, edge(abs(d - rr) - 0.7) * 0.45);
        let fine = 20.0;
        c = over(c, print, edge(marks(q, fine, rr * 0.87, rr * 0.94, 1.0)) * 0.8);
        c = over(c, print, edge(marks(q, 4.0, rr * 0.78, rr * 0.94, 1.8)));
    }
    // The seat of the cover.
    let seat = s.q.x * r0;
    c = over(c, print, edge(abs(r - seat * 1.075) - 0.5) * 0.35);
    c = over(c, vec4(metal, 1.0), edge(abs(r - seat * 1.010) - seat * 0.012));
    return c;
}

/// The scale of the song on its ring. It is drawn on its own, since it may move with the music. p: how
/// far the song is, how many marks it has, how many of them one large one stands for, how far the
/// ring is turned; q: 1 to have larger marks. ink: marks, what has been played.
fn tally(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let v = at - size * 0.5;
    let r0 = min(size.x, size.y) * 0.45;
    let r = length(v);
    if (r < r0 * 0.80 || r > r0 * 0.93) { return vec4(0.0); }
    let a = round_at(turn(v, s.p.w * 2.0 * PI));
    let n = max(s.p.y, 1.0);
    let w = a * n;
    let near = floor(w + 0.5);
    let whole = abs(near / s.p.z - floor(near / s.p.z + 0.5)) < 0.01;
    let side = abs(w - near) / n * 2.0 * PI * r;
    var loud = 0.0;
    if (s.a.z > 0.0) { loud = heard(abs(a * 2.0 - 1.0) * 0.8); }
    let inner = select(0.889 - 0.030 * loud, 0.862 - 0.006 * loud, whole) - 0.04 * s.q.x;
    let thick = 1.0 + 1.4 * s.q.x;
    let mark = max(side - select(0.8, 1.7, whole) * thick, max(r - r0 * 0.915, r0 * inner - r));
    let played = near / n <= s.p.x + 0.0001;
    let tone = select(s.ink[0], s.ink[1], played);
    // What is left over at the end of the song has no mark of its own beside the first one.
    let there = step(near, n - 0.3);
    return over(vec4(0.0), tone, edge(mark) * there * select(0.62 + 0.38 * loud, 1.0, played || whole));
}

/// All that lies over the cover: the hands, and what they throw. p: where the large hand points, the
/// hand for the hours or below 0, the volume, how far the queue is; q: how long the large hand is.
/// ink: the hands, metal, the shade.
fn hands(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let v = at - size * 0.5;
    let r0 = min(size.x, size.y) * 0.45;
    let long = r0 * s.q.x;
    let wide = max(r0 * 0.016, 2.2);
    var c = vec4(0.0);
    // Most of the picture is empty.
    let along = turn(v, s.p.x * 2.0 * PI);
    let aside = min(length(v - vec2(0.605 * r0, 0.0)), length(v + vec2(0.605 * r0, 0.0)));
    if (s.p.y < 0.0 && abs(along.x) > wide + r0 * 0.045 && length(v) > r0 * 0.05 && aside > r0 * 0.17) { return c; }
    // The small ones first. Both start at the lower left, as gauges do.
    for (var j = 0; j < 2; j++) {
        let left = j == 0;
        let q = v - vec2(select(0.605, -0.605, left) * r0, 0.0);
        if (length(q) > r0 * 0.17) { continue; }
        let to = 0.625 + 0.75 * select(s.p.w, s.p.z, left);
        c = over(c, s.ink[2], (1.0 - smoothstep(-1.0, 2.0, leaf(q - vec2(0.0, 1.5), to, r0 * 0.125, wide * 0.42))) * 0.4);
        c = over(c, s.ink[0], edge(leaf(q, to, r0 * 0.125, wide * 0.42)));
        c = over(c, s.ink[0], edge(length(q) - wide * 0.62));
    }
    let to = s.p.x;
    if (s.p.y >= 0.0) {
        let low = leaf(v - vec2(0.0, r0 * 0.010), s.p.y, r0 * 0.50, wide * 1.5);
        c = over(c, s.ink[2], (1.0 - smoothstep(-r0 * 0.008, r0 * 0.014, low)) * 0.4);
        c = over(c, s.ink[0], edge(leaf(v, s.p.y, r0 * 0.50, wide * 1.5)));
    }
    let below = leaf(v - vec2(0.0, r0 * 0.014), to, long, wide);
    c = over(c, s.ink[2], (1.0 - smoothstep(-r0 * 0.008, r0 * 0.016, below)) * 0.45);
    let d = leaf(v, to, long, wide);
    // Blued steel is ground to a ridge: one side catches the light.
    let q = turn(v, to * 2.0 * PI);
    let lit = mix(s.ink[0].rgb, vec3(1.0), 0.20 * edge(q.x));
    c = over(c, vec4(lit, s.ink[0].a), edge(d));
    c = over(c, s.ink[2], (1.0 - smoothstep(-1.0, 3.0, length(v - vec2(0.0, 2.0)) - r0 * 0.030)) * 0.4);
    c = over(c, vec4(brushed(v, s.ink[1].rgb * 0.72, s.ink[1].rgb), 1.0), edge(length(v) - r0 * 0.030));
    return over(c, s.ink[0], edge(length(v) - r0 * 0.013));
}

/// A small watch around a picture: metal, then a coloured ring with minutes. p: how wide the ring
/// is, how far something in it is or below 0, how much the marks are lit, how far it is turned.
/// If it is higher than wide it is a pocket watch, and hangs on a ring.
/// ink: dark and bright metal, the ring, the marks, what has been played.
fn bezel(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let more = max(size.y - size.x, 0.0);
    let v = at - vec2(size.x * 0.5, size.y - size.x * 0.5);
    let r0 = min(size.x, size.y) * 0.5 - 0.5;
    let r = length(v);
    let inner = r0 - s.p.x;
    let rim = max(r0 * 0.035, 1.6);
    var c = vec4(0.0);
    if (more > 1.0) {
        let up = v + vec2(0.0, r0 + more * 0.36);
        let bow = abs(length(up * vec2(0.82, 1.0) + vec2(0.0, more * 0.16)) - more * 0.42) - more * 0.075;
        c = over(c, vec4(brushed(up, s.ink[0].rgb, s.ink[1].rgb), s.ink[0].a), edge(bow));
        let q = v + vec2(0.0, r0 + more * 0.10);
        let half = vec2(more * 0.34, more * 0.22);
        let flute = 0.8 + 0.2 * cos(q.x / half.x * 18.0);
        let m = mix(s.ink[0].rgb, s.ink[1].rgb, 0.5 + 0.5 * cos(q.x / half.x * 2.0)) * flute;
        c = over(c, vec4(m, s.ink[0].a), edge(box(q, half, 2.0)));
    }
    c = over(c, vec4(brushed(v, s.ink[0].rgb, s.ink[1].rgb), s.ink[0].a), edge(abs(r - r0 + rim * 0.5) - rim * 0.5));
    let ring = max(r - r0 + rim, inner - r);
    c = over(c, s.ink[2], edge(ring));
    let mid = (r0 - rim + inner) * 0.5;
    let half = (r0 - rim - inner) * 0.5;
    let q = turn(v, s.p.w * 2.0 * PI);
    let n = select(60.0, 36.0, r0 < 40.0);
    let fine = marks(q, n, mid - half * 0.30, mid + half * 0.42, max(r0 * 0.011, 0.9));
    let bold = marks(q, 12.0, mid - half * 0.55, mid + half * 0.42, max(r0 * 0.026, 1.7));
    let on = s.p.y >= 0.0 && round_at(v) <= s.p.y;
    let tone = select(s.ink[3], s.ink[4], on);
    c = over(c, tone, max(edge(fine) * (0.55 + 0.45 * s.p.z), edge(bold)));
    return over(c, vec4(brushed(turn(v, 0.8), s.ink[0].rgb, s.ink[1].rgb), s.ink[0].a), edge(abs(r - inner) - 0.7));
}

/// A watch on its strap, upright. The picture lies in it. p: how wide its ring is, how much the marks
/// are lit, a number of its own, how far it is turned.
/// ink: dark and bright metal, the ring, the marks, leather, its seam.
fn strapped(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let v = at - size * 0.5;
    let r0 = size.x * 0.5 * 0.92;
    let r = length(v);
    let up = abs(v.y);
    // Leather gets narrower on its way out, and is cut off round at the lower end.
    let far = size.y * 0.5;
    let half = size.x * (0.315 - 0.055 * smoothstep(0.6, 1.0, up / far));
    let low = select(0.0, half * 0.8, v.y > 0.0);
    let leather = max(box(v, vec2(half, far - 1.0), select(4.0, half * 0.62, v.y > 0.0)), r0 * 0.7 - up);
    let bent = 1.0 - 0.34 * pow(abs(v.x) / half, 3.0);
    let near = 1.0 - 0.38 * (1.0 - smoothstep(0.0, r0 * 0.32, up - sqrt(max(r0 * r0 - v.x * v.x, 0.0))));
    // The grain of leather: soft bumps, finer towards the edges.
    let g = noise(v.x * 0.55 + s.p.z * 9.0, floor(v.y * 0.42) + s.p.z) * 0.5
          + noise(v.y * 0.62, floor(v.x * 0.40) + s.p.z * 3.0) * 0.5;
    var c = over(vec4(0.0), vec4(s.ink[4].rgb * bent * near * (0.9 + 0.2 * g), 1.0), edge(leather));
    let seam = max(abs(half - abs(v.x) - size.x * 0.034) - 0.8, max(abs(fract(v.y / 7.0) - 0.5) * 7.0 - 2.2, up - far + 9.0 + low));
    c = over(c, s.ink[5], edge(seam) * 0.75);
    if (v.y > 0.0) {
        // Holes for the buckle.
        let i = clamp(floor((far - v.y - half * 0.62) / 15.0), 0.0, 2.0);
        let hole = length(vec2(v.x, far - v.y - half * 0.62 - 7.5 - i * 15.0)) - 2.1;
        c = over(c, vec4(0.0, 0.0, 0.0, 0.6), edge(hole));
    }
    // Lugs hold the strap, and the crown stands on the right.
    let metal = brushed(v, s.ink[0].rgb, s.ink[1].rgb);
    let lug = box(vec2(abs(v.x) - half - size.x * 0.028, up - r0 * 0.86), vec2(size.x * 0.026, r0 * 0.20), 3.0);
    c = over(c, vec4(mix(s.ink[0].rgb, s.ink[1].rgb, 0.35 + 0.5 * step(0.0, -v.y)), 1.0), edge(lug));
    let q = vec2(v.x - r0 - size.x * 0.018, v.y);
    let ribs = 0.72 + 0.28 * cos(q.y * 2.2);
    c = over(c, vec4(mix(s.ink[0].rgb, s.ink[1].rgb, 0.6) * ribs, 1.0), edge(box(q, vec2(size.x * 0.020, size.x * 0.045), 1.6)));
    c = over(c, vec4(0.0, 0.0, 0.0, 0.42), (1.0 - smoothstep(0.0, r0 * 0.10, length(v - vec2(0.0, r0 * 0.03)) - r0)) * edge(min(leather, lug)));
    let rim = r0 * 0.060;
    c = over(c, vec4(metal, 1.0), edge(r - r0));
    c = over(c, s.ink[1], edge(abs(r - r0 + 1.0) - 0.5) * 0.8);
    c = over(c, s.ink[2], edge(r - r0 + rim));
    let inner = r0 - s.p.x;
    let mid = (r0 - rim + inner) * 0.5;
    let wide = (r0 - rim - inner) * 0.5;
    let w = turn(v, s.p.w * 2.0 * PI);
    let fine = marks(w, 60.0, mid - wide * 0.15, mid + wide * 0.50, max(r0 * 0.010, 0.8));
    let bold = marks(w, 12.0, mid - wide * 0.55, mid + wide * 0.50, max(r0 * 0.026, 1.8));
    c = over(c, s.ink[3], max(edge(fine) * (0.5 + 0.5 * s.p.y), edge(bold)));
    return over(c, vec4(brushed(turn(v, 0.8), s.ink[0].rgb, s.ink[1].rgb), 1.0), edge(abs(r - inner) - 0.8));
}

/// A stop watch as small as a letter, that says how long something is. p: where its hand points, from
/// 0 to 1, how much of a song has been played or below 0, how thick lines are.
/// ink: the ring, the field that is taken, the hand.
fn lap(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let u = size.y / 34.0;
    let v = at - vec2(size.x * 0.5, size.y - 15.5 * u);
    let r = length(v);
    let r0 = 13.4 * u;
    let line = max(s.p.z, 0.5);
    let a = round_at(v);
    var c = over(vec4(0.0), s.ink[1], edge(r - r0 + 2.4 * u) * step(a, s.p.x));
    c = over(c, s.ink[0], edge(abs(r - r0) - line * 0.5));
    // Its key on top, and a mark at every quarter.
    c = over(c, s.ink[0], edge(box(v + vec2(0.0, r0 + 2.3 * u), vec2(2.4 * u, 1.3 * u), 0.6)));
    c = over(c, s.ink[0], edge(marks(v, 4.0, r0 - 3.2 * u, r0, line)) * 0.8);
    if (s.p.y >= 0.0) {
        c = over(c, s.ink[2], edge(max(abs(r - r0) - line * 1.3, 0.0)) * step(a, s.p.y));
    }
    let to = select(s.p.x, s.p.y, s.p.y >= 0.0);
    c = over(c, s.ink[2], edge(leaf(v, to, r0 * 0.80, max(1.25 * u, 0.9))));
    return over(c, s.ink[2], edge(length(v) - 1.7 * u));
}

/// A watch with four corners around a picture. p: how wide the ring is, how much the marks are lit.
/// ink: dark and bright metal, the ring, the marks.
fn square(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let mid = size * 0.5;
    let v = at - mid;
    let u = min(size.x, size.y);
    let half = mid - vec2(u * 0.022 + 0.5, 0.5);
    let k = u * 0.085;
    let d = box(v, half, k);
    // The crown on its side.
    let q = v - vec2(half.x + u * 0.008, 0.0);
    let ribs = 0.72 + 0.28 * cos(q.y * 2.2);
    var c = over(vec4(0.0), vec4(mix(s.ink[0].rgb, s.ink[1].rgb, 0.55) * ribs, 1.0), edge(box(q, vec2(u * 0.020, u * 0.045), 1.5)));
    // Four sides that are polished in four directions.
    let e = abs(v) - half;
    let way = select(select(0.30, 0.86, v.y < 0.0), select(0.16, 0.66, v.x < 0.0), e.x > e.y);
    let shine = 0.10 * cos((v.x + v.y) / u * 9.0);
    c = over(c, vec4(mix(s.ink[0].rgb, s.ink[1].rgb, clamp(way + shine, 0.0, 1.0)), 1.0), edge(d));
    c = over(c, s.ink[1], edge(abs(d + 1.0) - 0.5) * 0.8);
    let rim = max(u * 0.030, 3.0);
    c = over(c, s.ink[2], edge(box(v, half - rim, max(k - rim, 0.0))));
    // Minutes along the sides, longer at every fifth.
    let inner = half - s.p.x;
    let ring = (s.p.x - rim) * 0.5;
    let far = select(half.y, half.x, e.x > e.y);
    let along = select(v.x, v.y, e.x > e.y);
    let room = select(half.x, half.y, e.x > e.y) - s.p.x;
    let step_ = room / 7.0;
    let i = floor(along / step_ + 0.5);
    let bold = abs(i / 5.0 - floor(i / 5.0 + 0.5)) < 0.01;
    let depth = far - rim - select(abs(v.y), abs(v.x), e.x > e.y);
    let deep = ring * select(1.0, 1.4, bold);
    let mark = max(abs(along - i * step_) - select(0.45, 0.95, bold), abs(depth - ring) - deep * 0.5);
    c = over(c, s.ink[3], edge(mark) * step(abs(i), 7.5) * select(0.55 + 0.45 * s.p.y, 1.0, bold));
    return over(c, vec4(mix(s.ink[0].rgb, s.ink[1].rgb, 0.4), 1.0), edge(abs(box(v, inner, 2.0)) - 0.7));
}

/// The scale of a song, laid out straight. p: how far it is, how many minutes, how much it is
/// touched, 0 to 1, where the pointer is or below 0; q: where the line lies, how high marks are, how
/// far below the line the hand is held. Without minutes it takes as many marks as fit.
/// ink: marks, what has been played, the hand, the shade.
fn scale(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let room = 7.0;
    let long = max(size.x - 2.0 * room, 1.0);
    let x = at.x - room;
    let y = at.y - s.q.x;
    var minutes = s.p.y;
    if (minutes <= 0.0) { minutes = max(round(long / 84.0), 0.5); }
    // As many marks as there is room for, but always parts of a minute.
    var parts = 12.0;
    if (long / max(minutes * 12.0, 1.0) < 5.0) { parts = 6.0; }
    if (long / max(minutes * 6.0, 1.0) < 5.0) { parts = 2.0; }
    if (long / max(minutes * 2.0, 1.0) < 5.0) { parts = 1.0; }
    let pitch = long / max(minutes * parts, 1.0);
    let i = floor(x / pitch + 0.5);
    let whole = abs(i / parts - floor(i / parts + 0.5)) < 0.01;
    let half_of = abs(i / parts * 2.0 - floor(i / parts * 2.0 + 0.5)) < 0.01;
    let there = step(-0.5, i) * step(i * pitch, long + 0.5);
    let done = s.p.x * long;
    let played = i * pitch <= done + 0.5;
    var high = s.q.y * select(select(0.46, 0.66, half_of), 1.0, whole);
    if (s.a.z > 0.0) { high *= 0.72 + 0.75 * heard(clamp(x / long, 0.0, 1.0) * 0.85); }
    // Marks rise a little around the pointer.
    if (s.p.w >= 0.0) { high *= 1.0 + 0.45 * s.p.z * exp(-pow((i * pitch - s.p.w * long) / 26.0, 2.0)); }
    let mark = max(abs(x - i * pitch) - select(0.55, 1.0, whole), max(y, -y - high));
    var c = over(vec4(0.0), select(s.ink[0], s.ink[1], played), edge(mark) * there * select(0.75, 1.0, whole || played));
    let base = max(abs(y - 0.5) - 0.5, abs(x - long * 0.5) - long * 0.5);
    c = over(c, select(s.ink[0], s.ink[1], x <= done), edge(base) * select(0.55, 1.0, x <= done));
    // The hand is seen from its side, and stands on the scale.
    let v = vec2(x - done, y - s.q.z);
    let tall = s.q.y + 2.2 * s.q.z + 1.0 + 2.0 * s.p.z;
    let wide = clamp(s.q.y * 0.17, 1.4, 2.6) + 0.7 * s.p.z;
    c = over(c, s.ink[3], (1.0 - smoothstep(-0.5, 2.5, leaf(v - vec2(1.0, 1.5), 0.0, tall, wide))) * 0.35);
    c = over(c, s.ink[2], edge(leaf(v, 0.0, tall, wide)));
    return over(c, s.ink[2], edge(length(v) - wide * 1.3));
}

/// Fine waves cut by a machine, as on the back of a dial. p: the middle, how strong they are, how
/// far they have turned; q: how far the light reaches. ink: the ground, its light, the line.
fn rosette(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let v = at - s.p.xy;
    let r = length(v);
    let a = atan2(v.y, v.x);
    var c = mix(s.ink[1], s.ink[0], smoothstep(0.0, 1.0, r / max(s.q.x, 1.0)));
    let wave = r + 5.0 * sin(a * 24.0 + s.p.w) * smoothstep(20.0, 260.0, r);
    let line = abs(fract(wave / 11.0) - 0.5) * 11.0;
    let light = 0.5 + 0.5 * cos(2.0 * a + 0.8);
    c = over(c, s.ink[2], edge(line - 0.45) * s.p.z * (0.35 + 0.65 * light));
    // Without it the wide soft light would show in steps.
    let g = (hash(at + fract(s.p.w)) - 0.5) / 255.0;
    return vec4(c.rgb + g, c.a);
}

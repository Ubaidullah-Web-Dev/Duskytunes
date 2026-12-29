// The small signs every interface draws in its own hand: play and pause, next, previous, waiting,
// and the mark of the song that plays. Drawn in a square of 24 units, the middle being (12, 12).
//
// p: which sign, how far play has turned into pause, which interface. ink[0]: its colour.
// The button behind play has two more numbers: how near the pointer is, and how far it is pressed.
// Its inks: the ground, the line, the sign on it, the ground while music plays.

const ROUNDS_ITSELF = -1;
/// How many pixels one unit has.
var<private> u: f32;
/// Without its extra line, where another one stands beside it.
var<private> bare: bool;

fn draw(kind: i32, at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    if (kind == 1) { return floor_of(i32(s.p.x), at, size, s.p.y, s.p.z, s.a.z); }
    u = size.x / 24.0;
    bare = false;
    let face = i32(s.p.z);
    var v = at / u;
    if (i32(s.p.x) == 5) { return button(face, v, s.p.y, s.p.w, s.q.x, s.a.z); }
    if (face == 5) { v = pixel(v); }
    var a = 0.0;
    switch i32(s.p.x) {
        case 0: { a = turning(face, v, s.p.y); }
        case 1: { a = skip(face, v); }
        case 2: { a = skip(face, vec2(24.0 - v.x, v.y)); }
        case 3: { a = wait(face, v, s.a.z); }
        default: { a = sounds(face, v, s.a.z); }
    }
    return over(vec4(0.0), s.ink[0], a);
}

fn e(d: f32) -> f32 { return edge(d * u); }
fn thin(r: f32) -> f32 { return max(r, 0.5 / u); }
fn ease(a: f32, b: f32, x: f32) -> f32 { return smoothstep(a, b, x); }
/// The middle of the square pixel `v` is in. They are always whole pixels of the screen.
fn pixel(v: vec2<f32>) -> vec2<f32> {
    let c = max(round(u * 1.7), 1.0) / u;
    return (floor((v - 12.0) / c + 0.001) + 0.5) * c + 12.0;
}
fn fog(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let k = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), k.x),
               mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), k.x), k.y);
}
/// A star with four points that are `r` away from the middle.
fn spark(q: vec2<f32>, r: vec2<f32>, power: f32) -> f32 {
    let a = pow(abs(q) / r + 0.0001, vec2(power));
    let f = a.x + a.y;
    let g = power * a / max(abs(q), vec2(0.05));
    return (f - 1.0) / max(length(g), 0.02);
}
/// Outside of the wide circle that runs through both corners and bends in by `h`.
fn hollow(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, h: f32) -> f32 {
    let l = length(b - a);
    let r = (l * l * 0.25 + h * h) / (2.0 * h);
    let out = vec2(b.y - a.y, a.x - b.x) / l;
    return r - length(p - (a + b) * 0.5 - out * (r - h));
}

// ---- play and pause ----

fn turning(face: i32, v: vec2<f32>, k: f32) -> f32 {
    switch face {
        case 0: { return stone(v, k); }
        case 1: { return hairs(v, k); }
        case 2: { return e(pair(v, k, 2.6)); }
        case 3: { return lens(pair(v, k, 1.7), v); }
        case 4: { return serif(v, k); }
        case 5: { return blocks(v, k); }
        case 6: { return bold(v, k); }
        case 7: { return brush(v, k); }
        case 8: { return line(v, k); }
        case 9: { return rays(v, k); }
        case 11: { return marquee(v, k); }
        case 12: { return plain(v, k); }
        case 13: { return film(v, k); }
        case 14: { return index(v, k); }
        case 15: { return race(v, k); }
        case 16: { return facet(v, k); }
        case 17: { return drafted(v, k); }
        case 18: { return strips(v, k); }
        case 19: { return drops(v, k); }
        case 20: { return framed(v, k); }
        case 21: { return rolling(v, k); }
        case 22: { return flown(v, k); }
        case 23: { return hammered(v, k); }
        case 24: { return planted(v, k); }
        default: { return by_pen(v, k); }
    }
}

/// An arrowhead of two cut faces, and two columns.
fn stone(v: vec2<f32>, k: f32) -> f32 {
    let a = four(v, mix(vec2(6.8, 4.0), vec2(6.5, 5.0), k), mix(vec2(19.8, 12.0), vec2(9.5, 5.0), k),
                    mix(vec2(19.8, 12.0), vec2(9.7, 19.0), k), mix(vec2(6.8, 12.0), vec2(6.3, 19.0), k));
    let b = four(v, mix(vec2(6.8, 12.0), vec2(14.5, 5.0), k), mix(vec2(19.8, 12.0), vec2(17.5, 5.0), k),
                    mix(vec2(19.8, 12.0), vec2(17.7, 19.0), k), mix(vec2(6.8, 20.0), vec2(14.3, 19.0), k));
    let q = vec2(abs(v.x - 12.0) - 4.0, abs(v.y - 12.0) - 7.2);
    let g = ease(0.55, 1.0, k);
    let ends = select(99.0, box(q, vec2(2.7 * g, 0.85), 0.0), g > 0.0);
    // Each column has a groove, as soon as there is room for one.
    let cut = e(max(abs(q.x) - 0.32, abs(v.y - 12.0) - 5.6)) * g * ease(1.0, 1.6, u) * 0.6;
    let body = max(e(a), e(b) * mix(0.58, 1.0, k)) * (1.0 - cut);
    return max(body, e(ends));
}

/// From 0 to 1, when the dot at this place comes.
fn order(i: vec2<f32>) -> f32 {
    let x = u32(i32(i.x) & 7);
    let y = u32(i32(i.y) & 7);
    let a = x ^ y;
    let v = ((a & 1u) << 5u) | ((y & 1u) << 4u) | ((a & 2u) << 2u) | ((y & 2u) << 1u) | ((a & 4u) >> 1u) | ((y & 4u) >> 2u);
    return (f32(v) + 0.5) / 64.0;
}
/// Two drops that run together when they are nearer than `k`.
fn melt(a: f32, b: f32, k: f32) -> f32 {
    let h = max(k - abs(a - b), 0.0) / k;
    return min(a, b) - h * h * k * 0.25;
}
/// A soft triangle that parts into two long drops.
fn drops(v: vec2<f32>, k: f32) -> f32 {
    let y = sqrt((v.y - 12.0) * (v.y - 12.0) + 1.2) - 1.0;
    let slant = dot(vec2(v.x - 18.8, y), normalize(vec2(6.6, 10.0)));
    let play = -melt(v.x - 6.2, -slant, 3.6);
    let pause = min(reach(v, vec2(8.4, 7.2), vec2(8.4, 16.8)), reach(v, vec2(15.6, 7.2), vec2(15.6, 16.8))) - 2.35;
    // Halfway they hang together.
    let d = mix(play, melt(pause, length((v - 12.0) * vec2(0.8, 1.0)) - 4.4 * (1.0 - k), 5.0 * (1.0 - k) + 0.01), ease(0.1, 0.9, k));
    return e(d - 0.6 * sin(PI * k));
}
/// A flag on its pole, which is rolled up until two poles stand there.
fn planted(v: vec2<f32>, k: f32) -> f32 {
    let g = ease(0.0, 0.85, k);
    let pole = box(v - vec2(mix(6.9, 8.1, g), 12.0), vec2(mix(1.15, 2.15, g), mix(9.3, 8.0, g)), mix(1.1, 0.7, g));
    // It flutters while it gets shorter.
    let w = sin(v.x * 0.9 - k * 9.0) * 1.3 * sin(PI * g) * clamp((v.x - 8.0) / 6.0, 0.0, 1.0);
    let p = vec2(v.x, v.y + w);
    let a = mix(vec2(7.4, 3.2), vec2(13.8, 4.0), g);
    let b = mix(vec2(20.8, 10.9), vec2(18.0, 4.0), g);
    let c_ = mix(vec2(20.8, 10.9), vec2(18.0, 20.0), g);
    let d_ = mix(vec2(7.4, 18.6), vec2(13.8, 20.0), g);
    let sail = four(p, a, b, c_, d_) - mix(0.5, 0.15, g);
    return e(min(pole, sail));
}
/// The open lid of a grand, and two black keys. They are round where the finger is.
fn hammered(v: vec2<f32>, k: f32) -> f32 {
    let a = vec2(6.6, 3.2);
    let b = vec2(20.6, 12.0);
    let c_ = vec2(6.6, 20.8);
    let play = max(four(v, a, b, b, c_) - 0.35, hollow(v, b, c_, 1.7) - 0.35);
    // One key goes down a moment before the other one.
    let low = vec2(sin(PI * ease(0.3, 0.9, k)), sin(PI * ease(0.45, 1.0, k))) * 1.5;
    let l = vec2(v.x - 8.2, v.y - 12.0 - low.x);
    let r = vec2(v.x - 15.8, v.y - 12.0 - low.y);
    let half = vec2(2.4, 8.2);
    let keys = min(max(box(l + vec2(0.0, 2.0), half + vec2(0.0, 2.0), 1.7), -8.2 - l.y),
                   max(box(r + vec2(0.0, 2.0), half + vec2(0.0, 2.0), 1.7), -8.2 - r.y));
    let d = mix(play, keys, ease(0.12, 0.88, k));
    // The flat front of the keys, where there is room for it.
    let p = vec2(abs(v.x - 12.0) - 3.8, v.y - 17.0);
    let line = e(max(abs(p.y) - max(0.28, 0.35 / u), abs(p.x) - 1.5)) * ease(0.85, 1.0, k) * ease(1.0, 1.6, u);
    return e(d) * (1.0 - 0.75 * line);
}
/// A swept wing, and two bars cut at the same slant. It turns over a hinge between the two.
fn flown(v: vec2<f32>, k: f32) -> f32 {
    let a = PI * ease(0.0, 1.0, k);
    let up = v.y < 12.0;
    // What comes is there above first, and what was stays below for longer.
    let falls = cos(a);
    let q = vec2(v.x, 12.0 + (v.y - 12.0) / max(abs(falls), 0.03));
    var bars = !up && k >= 1.0 || up && k > 0.0;
    var p = v;
    if (k > 0.0 && k < 1.0) {
        let on = select(falls < 0.0, falls >= 0.0, up);
        if (on && abs(q.y - 12.0) < 9.0) { p = q; bars = falls < 0.0; }
    }
    let wing = four(p, vec2(6.2, 4.2), vec2(9.8, 4.2), vec2(20.2, 12.0), vec2(9.9, 12.0));
    let low = four(p, vec2(9.9, 12.0), vec2(20.2, 12.0), vec2(9.8, 19.8), vec2(6.2, 19.8));
    let s_ = (12.0 - p.y) * 0.12;
    let two = min(box(p - vec2(8.4 + s_, 12.0), vec2(2.1, 7.2), 0.5), box(p - vec2(15.6 + s_, 12.0), vec2(2.1, 7.2), 0.5));
    let d = select(min(wing, low) - 0.3, two, bars);
    let line = e(abs(v.y - 12.0) - max(0.3, 0.35 / u));
    return e(d) * (1.0 - line * ease(0.9, 1.3, u) * 0.8);
}
/// A soft pennant with a wave through its middle, which parts into two bars.
fn rolling(v: vec2<f32>, k: f32) -> f32 {
    let play = four(v, vec2(8.4, 6.4), vec2(18.2, 12.0), vec2(18.2, 12.0), vec2(8.4, 17.6)) - 2.0;
    let bars = min(reach(v, vec2(8.2, 7.0), vec2(8.2, 17.0)), reach(v, vec2(15.8, 7.0), vec2(15.8, 17.0))) - 2.5;
    let d = mix(play, bars, ease(0.0, 1.0, k)) - 0.8 * sin(PI * k);
    if (bare) { return e(d); }
    let y = 12.0 + 1.05 * sin(v.x * 0.86 + 0.6 + 3.0 * k);
    let groove = e(abs(v.y - y) - max(0.62, 0.5 / u));
    return e(d) * (1.0 - groove * ease(0.75, 1.1, u));
}
/// A pennant in a thin frame of its own, that is cut into two tall pictures.
fn framed(v: vec2<f32>, k: f32) -> f32 {
    let a = four(v, mix(vec2(6.6, 4.4), vec2(5.6, 4.6), k), mix(vec2(13.2, 8.2), vec2(10.6, 4.6), k),
                    mix(vec2(13.2, 15.8), vec2(10.6, 19.4), k), mix(vec2(6.6, 19.6), vec2(5.6, 19.4), k));
    let b = four(v, mix(vec2(13.0, 8.1), vec2(13.4, 4.6), k), mix(vec2(19.8, 11.95), vec2(18.4, 4.6), k),
                    mix(vec2(19.8, 12.05), vec2(18.4, 19.4), k), mix(vec2(13.0, 15.9), vec2(13.4, 19.4), k));
    // One shape while they still touch, so that no seam is seen between them.
    let one = four(v, vec2(6.6, 4.4), vec2(19.8, 11.95), vec2(19.8, 12.05), vec2(6.6, 19.6));
    let d = mix(one, min(a, b), ease(0.0, 0.25, k));
    let groove = e(abs(d + 1.35) - thin(0.32));
    return e(d) * (1.0 - groove * ease(0.9, 1.3, u) * 0.85);
}
/// Six strips that get shorter to the right. For pause they close up into two bars.
fn strips(v: vec2<f32>, k: f32) -> f32 {
    var d = 99.0;
    for (var i = 0; i < 6; i++) {
        let n = f32(i);
        let late = ease(0.05 * n, 0.72 + 0.05 * n, k);
        let x = mix(6.5 + 2.45 * n, select(13.9, 7.2, i < 3) + 1.45 * f32(i % 3), late);
        let half = mix(8.6 * (1.0 - n / 6.6), 7.1, late);
        d = min(d, box(v - vec2(x, 12.0), vec2(mix(0.82, 0.78, late), half), 0.0));
    }
    return e(d);
}
/// One line of a drawing, which runs on a little after both ends.
fn ruled(v: vec2<f32>, a: vec2<f32>, b: vec2<f32>, out: f32) -> f32 {
    let l = length(b - a);
    if (l < 0.6) { return 99.0; }
    let e = (b - a) / l * out;
    return reach(v, a - e, b + e) - thin(0.62);
}
/// Outlines whose lines cross at every corner. The line through the middle of play becomes the space
/// between the two bars of pause.
fn drafted(v: vec2<f32>, k: f32) -> f32 {
    let a0 = mix(vec2(6.6, 4.4), vec2(6.2, 5.2), k);
    let a1 = mix(vec2(19.4, 12.0), vec2(9.9, 5.2), k);
    let a2 = mix(vec2(19.4, 12.0), vec2(9.9, 18.8), k);
    let a3 = mix(vec2(6.6, 12.0), vec2(6.2, 18.8), k);
    let b0 = mix(vec2(6.6, 12.0), vec2(14.1, 5.2), k);
    let b1 = mix(vec2(19.4, 12.0), vec2(17.8, 5.2), k);
    let b2 = mix(vec2(19.4, 12.0), vec2(17.8, 18.8), k);
    let b3 = mix(vec2(6.6, 19.6), vec2(14.1, 18.8), k);
    let out = 1.7 * (1.0 - k);
    var d = min(ruled(v, a0, a1, out), ruled(v, a3, a0, out));
    d = min(d, min(ruled(v, b2, b3, out), ruled(v, b3, b0, out)));
    let late = min(min(ruled(v, a1, a2, out), ruled(v, b1, b2, out)), min(ruled(v, a2, a3, out), ruled(v, b0, b1, out)));
    let full = max(e(four(v, a0, a1, a2, a3)), e(four(v, b0, b1, b2, b3)));
    // Too many lines so close together would look like a fence, so pause is filled in.
    return max(max(e(d), e(late) * ease(0.1, 0.5, k)), full * mix(0.3, 1.0, k));
}

/// Half a diamond, whose sides are hollow like on a card. Pause is two bars cut the same way.
fn facet(v: vec2<f32>, k: f32) -> f32 {
    let a = (v.x - 6.6) / 13.4;
    let b = abs(v.y - 12.0) / 9.0;
    let one = max((a + b - 1.0 + 0.62 * a * b) * 6.4, 6.6 - v.x);
    let y = (v.y - 12.0) / 8.0;
    let two = max(abs(abs(v.x - 12.0) - 4.1) - 1.75 - 0.95 * y * y, abs(v.y - 12.0) - 8.0);
    return e(mix(one, two, k));
}

/// It leans forward, with a cut through it like on the side of a car. The two parts become the bars
/// of the pause.
fn race(v: vec2<f32>, k: f32) -> f32 {
    let w = vec2(v.x + (v.y - 12.0) * 0.24, v.y);
    let cut = select(0.7 * ease(0.8, 1.2, u), -0.1, bare);
    let x = vec2(11.3 - cut, 11.3 + cut);
    let y = 4.0 + (x - 6.6) * 0.645;
    let a = four(w, mix(vec2(6.6, 4.0), vec2(6.5, 4.6), k), mix(vec2(x.x, y.x), vec2(10.5, 4.6), k),
                    mix(vec2(x.x, 24.0 - y.x), vec2(10.5, 19.4), k), mix(vec2(6.6, 20.0), vec2(6.5, 19.4), k));
    let b = four(w, mix(vec2(x.y, y.y), vec2(13.7, 4.6), k), mix(vec2(19.0, 11.95), vec2(17.7, 4.6), k),
                    mix(vec2(19.0, 12.05), vec2(17.7, 19.4), k), mix(vec2(x.y, 24.0 - y.y), vec2(13.7, 19.4), k));
    return e(min(a, b));
}

/// The mark at twelve, with light in its middle. It folds up into a baton, and that parts into two.
fn index(v: vec2<f32>, k: f32) -> f32 {
    let one = ease(0.0, 0.5, k);
    var p = v;
    if (k > 0.5) { p.x = 12.0 + abs(v.x - 12.0) - 4.1 * ease(0.5, 1.0, k); }
    let d = four(p, mix(vec2(7.2, 4.4), vec2(9.8, 4.8), one), mix(vec2(19.8, 12.0), vec2(14.2, 4.8), one),
                    mix(vec2(19.8, 12.0), vec2(14.2, 19.2), one), mix(vec2(7.2, 19.6), vec2(9.8, 19.2), one));
    return e(d) * (1.0 - e(abs(d + 1.34) - 0.32) * ease(0.95, 1.6, u) * 0.85);
}

/// One line around the triangle. It opens into two.
fn hairs(v: vec2<f32>, k: f32) -> f32 {
    let r = thin(0.6);
    let a = mix(vec2(7.8, 5.2), vec2(8.6, 5.2), k);
    let tip = mix(vec2(18.8, 12.0), vec2(15.4, 12.0), k);
    let b = mix(vec2(7.8, 5.2), vec2(15.4, 5.2), k);
    let w = vec2(v.x, 12.0 - abs(v.y - 12.0));
    return e(min(reach(w, a, vec2(a.x, 12.0)), reach(w, b, tip)) - r);
}

/// Two soft halves of a triangle that part into two pills.
fn pair(v: vec2<f32>, k: f32, r: f32) -> f32 {
    let i = r - 1.7;
    let a = four(v, mix(vec2(7.7 + i, 5.6 + i * 1.5), vec2(7.9, 5.8 + i), k),
                    mix(vec2(14.6, 9.8 + i * 0.5), vec2(8.4, 5.8 + i), k),
                    mix(vec2(14.6, 14.2 - i * 0.5), vec2(8.4, 18.2 - i), k),
                    mix(vec2(7.7 + i, 18.4 - i * 1.5), vec2(7.9, 18.2 - i), k));
    let b = four(v, mix(vec2(11.5, 7.9 + i), vec2(15.6, 5.8 + i), k),
                    mix(vec2(18.4 - i, 11.95), vec2(16.1, 5.8 + i), k),
                    mix(vec2(18.4 - i, 12.05), vec2(16.1, 18.2 - i), k),
                    mix(vec2(11.5, 16.1 - i), vec2(15.6, 18.2 - i), k));
    return min(a, b) - r;
}

/// Clear in the middle, bright at the rim, and lit from above.
fn lens(d: f32, v: vec2<f32>) -> f32 {
    let w = thin(0.5);
    let light = 0.5 - 0.28 * clamp((v.y - 5.0) / 14.0, 0.0, 1.0);
    return max(e(d) * light, e(abs(d + w) - w));
}

/// Thick and thin, like the strokes of the headlines.
fn serif(v: vec2<f32>, k: f32) -> f32 {
    let d = four(v, mix(vec2(9.0, 4.6), vec2(13.0, 4.6), k), mix(vec2(20.4, 12.0), vec2(18.2, 4.6), k),
                    mix(vec2(20.4, 12.0), vec2(18.2, 19.4), k), mix(vec2(9.0, 19.4), vec2(13.0, 19.4), k));
    if (bare) { return e(d); }
    let w = thin(0.4);
    let x = mix(6.0, 7.3, k);
    let hair = box(v - vec2(x, 12.0), vec2(w, 7.4), 0.0);
    let g = ease(0.6, 1.0, k);
    let foot = vec2(abs(v.y - 12.0) - 7.4 + w, 0.0).x;
    let ends = max(abs(foot) - w, min(abs(v.x - x), abs(v.x - 15.6) - 2.6) - 1.7 * g);
    return max(e(min(d, hair)), e(ends) * g);
}

/// Squares, with a darker row of them below.
fn blocks(v: vec2<f32>, k: f32) -> f32 {
    let step = floor(k * 4.0 + 0.5) / 4.0;
    let c = max(round(u * 1.7), 1.0) / u;
    if (steps(v, step) <= 0.0) { return 1.0; }
    return select(0.0, 0.42, steps(v - vec2(0.0, c), step) <= 0.0);
}
fn steps(v: vec2<f32>, k: f32) -> f32 {
    let a = four(v, mix(vec2(6.0, 3.0), vec2(5.4, 4.4), k), mix(vec2(12.6, 7.4), vec2(10.4, 4.4), k),
                    mix(vec2(12.6, 16.6), vec2(10.4, 19.6), k), mix(vec2(6.0, 21.0), vec2(5.4, 19.6), k));
    let b = four(v, mix(vec2(11.6, 6.7), vec2(13.6, 4.4), k), mix(vec2(19.6, 12.0), vec2(18.6, 4.4), k),
                    mix(vec2(19.6, 12.0), vec2(18.6, 19.6), k), mix(vec2(11.6, 17.3), vec2(13.6, 19.6), k));
    return min(a, b);
}

/// Cut out by hand, no side like the other, with a shadow.
fn bold(v: vec2<f32>, k: f32) -> f32 {
    let q = v - vec2(-0.5, -0.5);
    return max(e(cut(q, k)), e(cut(q - 1.7, k)) * 0.32);
}
fn cut(v: vec2<f32>, k: f32) -> f32 {
    let a = four(v, mix(vec2(6.2, 3.2), vec2(5.2, 4.8), k), mix(vec2(14.5, 7.65), vec2(10.0, 3.6), k),
                    mix(vec2(14.6, 15.7), vec2(10.5, 19.4), k), mix(vec2(7.6, 21.0), vec2(6.5, 20.8), k));
    let b = four(v, mix(vec2(11.5, 6.05), vec2(13.6, 3.8), k), mix(vec2(20.8, 11.0), vec2(18.9, 5.0), k),
                    mix(vec2(20.8, 11.2), vec2(17.7, 20.6), k), mix(vec2(11.8, 17.95), vec2(13.7, 19.2), k));
    return min(a, b) - 0.5;
}

/// Pressed down with a wet brush that runs dry towards the end of the stroke.
fn brush(v: vec2<f32>, k: f32) -> f32 {
    let a = four(v, mix(vec2(7.4, 4.8), vec2(7.0, 5.0), k), mix(vec2(14.6, 9.2), vec2(9.7, 4.2), k),
                    mix(vec2(14.6, 14.6), vec2(8.9, 19.6), k), mix(vec2(8.2, 19.0), vec2(8.1, 19.4), k));
    let b = four(v, mix(vec2(11.5, 7.3), vec2(15.0, 4.4), k), mix(vec2(19.2, 12.0), vec2(17.9, 5.2), k),
                    mix(vec2(19.2, 12.0), vec2(17.0, 18.6), k), mix(vec2(11.5, 16.9), vec2(16.0, 20.0), k));
    let wet = (fog(v * 0.42 + 4.0) - 0.5) * 1.5 + (fog(v * 1.15) - 0.5) * 0.7;
    let d = min(a, b) - mix(0.9, 0.55, k) + wet * 0.8;
    // The hairs of the brush follow the stroke: to the right in play, down in pause.
    let along = mix(v.x - 6.0, v.y - 5.0, k) / 14.0;
    let side = mix(v.y, v.x, k);
    let hair = fog(vec2(side * 2.6, along * 2.2 + 9.0));
    let dry = ease(0.35, 1.0, along) * ease(0.44, 0.7, hair);
    return e(d) * (1.0 - 0.78 * dry);
}

/// A line of the map, always at 45 degrees, with its stop.
fn line(v: vec2<f32>, k: f32) -> f32 {
    let r = mix(1.25, 1.45, k);
    let x = mix(7.6, 7.9, k);
    let tip = mix(vec2(15.6, 12.0), vec2(16.1, 12.0), k);
    let b = mix(vec2(7.6, 4.0), vec2(16.1, 4.8), k);
    let w = vec2(v.x, 12.0 - abs(v.y - 12.0));
    let way = min(reach(w, vec2(x, mix(4.0, 4.8, k)), vec2(x, 12.0)), reach(w, b, tip)) - r;
    let stop = length(v - tip);
    let other = length(v - vec2(x, 12.0)) + (1.0 - k) * 3.0;
    let round = min(stop, other);
    return max(e(way), e(round - 2.8)) * (1.0 - e(round - 1.25));
}

/// Sides that bend in like the rays of a star, and two stars that are nothing but tall.
fn rays(v: vec2<f32>, k: f32) -> f32 {
    let a = vec2(6.4, 3.2);
    let b = vec2(21.2, 12.0);
    let c = vec2(6.4, 20.8);
    let flat = four(v, a, b, b, c);
    let play = max(max(flat, hollow(v, a, b, 1.25)), max(hollow(v, b, c, 1.25), hollow(v, c, a, 1.25)));
    let q = vec2(abs(v.x - 12.0) - 4.1, v.y - 12.0);
    return e(mix(play, spark(q, vec2(2.7, 9.6), 0.86), k));
}

/// Coloured in by hand, with an outline that does not quite meet it.
fn by_pen(v: vec2<f32>, k: f32) -> f32 {
    let shake = vec2(fog(v * 0.55 + 3.0) - 0.5, fog(v * 0.55 + 21.0) - 0.5) * 1.5;
    let d = scrap(v + shake, k);
    if (u < 1.0) { return e(d - 0.3); }
    let line = abs(scrap(v - vec2(0.75, -0.6) - shake * 0.7, k) - 0.5) - thin(0.36);
    let hatch = abs(fract((v.x + v.y * 0.7) / 3.1) - 0.5) * 3.1;
    let light = 0.22 * e(0.42 - hatch) * ease(1.4, 2.4, u);
    return max(e(d) * (1.0 - light), e(line));
}
fn scrap(v: vec2<f32>, k: f32) -> f32 {
    let a = four(v, mix(vec2(6.6, 4.0), vec2(6.3, 4.6), k), mix(vec2(13.4, 8.0), vec2(9.8, 4.9), k),
                    mix(vec2(13.4, 16.0), vec2(10.1, 19.2), k), mix(vec2(7.0, 20.2), vec2(6.7, 19.5), k));
    let b = four(v, mix(vec2(11.4, 6.8), vec2(14.2, 4.8), k), mix(vec2(19.6, 11.6), vec2(17.6, 4.4), k),
                    mix(vec2(19.6, 12.2), vec2(17.3, 19.4), k), mix(vec2(11.4, 17.4), vec2(13.9, 19.0), k));
    return min(a, b) - 0.3;
}

fn eight(p: vec2<f32>, r: f32) -> f32 {
    let a = abs(p);
    return max(max(a.x, a.y) - r, (a.x + a.y - r * 1.41421) * 0.70711);
}
/// A solid shape and a thin line beside it, as in the letters over a theatre.
fn marquee(v: vec2<f32>, k: f32) -> f32 {
    let play = four(v, vec2(8.6, 3.4), vec2(20.8, 12.0), vec2(20.8, 12.0), vec2(8.6, 20.6));
    let q = vec2(abs(v.x - 12.0), abs(v.y - 12.0));
    // Bars with a step at both ends.
    var bar = box(vec2(q.x - 4.9, q.y), vec2(2.2, 6.9), 0.0);
    bar = min(bar, box(vec2(q.x - 4.9, q.y), vec2(1.15, 8.7), 0.0));
    if (bare) { return mix(e(play), e(bar), k); }
    // The triangle closes to a line, and out of it the bars open.
    let a = 1.0 - ease(0.0, 0.5, k);
    let b = ease(0.5, 1.0, k);
    let w = vec2((v.x - 12.0) / max(a, 0.02) + 12.0, v.y);
    let z = vec2((v.x - 12.0) / max(b, 0.02) + 12.0, v.y);
    let q2 = vec2(abs(z.x - 12.0), q.y);
    var bars = box(vec2(q2.x - 4.9, q2.y), vec2(2.2, 6.9), 0.0);
    bars = min(bars, box(vec2(q2.x - 4.9, q2.y), vec2(1.15, 8.7), 0.0));
    let tri = min(four(w, vec2(8.6, 3.4), vec2(20.8, 12.0), vec2(20.8, 12.0), vec2(8.6, 20.6)),
                  box(vec2(w.x - 5.6, w.y - 12.0), vec2(thin(0.55), 8.6), 0.0));
    return max(e(tri * max(a, 0.1)) * step(0.02, a), e(bars * max(b, 0.1)) * step(0.02, b));
}

/// Out of whole squares, as on the keys of an old player.
fn plain(v: vec2<f32>, k: f32) -> f32 {
    let g = max(round(u), 1.0) / u;
    let w = (floor((v - 12.0) / g + 0.001) + 0.5) * g;
    // The triangle is pushed together from the right, and parts into two bars.
    let x = w.x + 5.0;
    let to = 11.4 - abs(w.y) * mix(1.42, 0.0, ease(0.0, 0.6, k)) - 0.6 * k;
    let tall = abs(w.y) - 7.9 + 0.6 * k;
    let gap = ease(0.45, 1.0, k) * 1.75;
    let d = max(max(-x, x - to), max(tall, gap - abs(w.x)));
    return select(0.0, 1.0, d < 0.0);
}

/// Two strips of film. Cut slanting and pushed together they are the arrow.
fn film(v: vec2<f32>, k: f32) -> f32 {
    let go = ease(0.0, 1.0, k);
    let a = four(v, mix(vec2(6.0, 3.4), vec2(5.2, 3.6), go), mix(vec2(12.2, 7.4), vec2(10.4, 3.6), go),
                    mix(vec2(12.2, 16.6), vec2(10.4, 20.4), go), mix(vec2(6.0, 20.6), vec2(5.2, 20.4), go));
    let b = four(v, mix(vec2(12.0, 7.3), vec2(13.6, 3.6), go), mix(vec2(20.0, 12.0), vec2(18.8, 3.6), go),
                    mix(vec2(20.0, 12.0), vec2(18.8, 20.4), go), mix(vec2(12.0, 16.7), vec2(13.6, 20.4), go));
    let d = min(a, b) - 0.25;
    if (u < 0.95) { return e(d); }
    // The holes run along the left edge, and along both strips once they are apart.
    let y = abs(fract((v.y - 12.0) / 4.0 + 0.5) - 0.5) * 4.0;
    let tall = 0.95;
    var hole = max(abs(v.x - 7.8) - 0.75, y - tall);
    hole = min(hole, max(abs(v.x - 16.2) - 0.75, y - tall) + (1.0 - go) * 9.0);
    return e(max(d, -hole - (1.0 - ease(0.95, 1.4, u)) * 0.6));
}

// ---- next and previous ----

fn skip(face: i32, v: vec2<f32>) -> f32 {
    // In print, and where everything is loud, two arrows say it better.
    if (face == 5 || face == 6) {
        let a = turning(face, (v - vec2(8.0, 12.0)) / 0.74 + 12.0, 0.0);
        return max(a, turning(face, (v - vec2(16.6, 12.0)) / 0.74 + 12.0, 0.0));
    }
    if (face == 10) {
        // An arrow in one stroke, against a line.
        let w = v + vec2(fog(v * 0.4) - 0.5, fog(v * 0.4 + 9.0) - 0.5) * 1.1;
        var d = min(reach(w, vec2(2.6, 13.4), vec2(8.6, 11.6)), reach(w, vec2(8.6, 11.6), vec2(16.0, 12.2)));
        d = min(d, min(reach(w, vec2(11.0, 6.9), vec2(16.4, 12.2)), reach(w, vec2(16.4, 12.2), vec2(10.8, 17.0))));
        return e(min(d, reach(w, vec2(20.4, 5.8), vec2(20.0, 18.4))) - max(1.0, 0.75 / u));
    }
    bare = true;
    let arrow = turning(face, (v - vec2(9.8, 12.0)) / 0.84 + 12.0, 0.0);
    // A groove in so small a column would only look broken.
    bare = face == 21;
    var column = 15.9;
    if (face == 4) { column = 7.3; }
    if (abs(v.x - 19.0) > 2.9) { return arrow; }
    return max(arrow * step(v.x, 21.0), turning(face, (v - vec2(19.0, 12.0)) / 0.84 + vec2(column, 12.0), 1.0));
}

// ---- the button behind play ----

/// Lighter (above 0) or darker (below 0).
fn lit(c: vec4<f32>, k: f32) -> vec4<f32> {
    return vec4(mix(c.rgb, vec3(step(0.0, k)), abs(k)), c.a);
}
fn burst(q: vec2<f32>, n: f32, inner: f32, outer: f32, seed: f32) -> f32 {
    let w = (atan2(q.x, -q.y) / (2.0 * PI) + 1.0) * n;
    let half = PI / n;
    let a = (fract(w) - 0.5) * 2.0 * half;
    let far = mix(inner, outer, 0.55 + 0.45 * hash(vec2(floor(w) % n, seed)));
    let o = vec2(abs(sin(a)), cos(a)) * length(q);
    return turned_out(o, vec2(0.0, far), vec2(sin(half), cos(half)) * inner);
}

/// Its body is 19.2 units wide, what stands out of it may use the rest. `k`: 1 while music plays,
/// `h`: under the pointer, `down`: pressed.
fn button(face: i32, v: vec2<f32>, k: f32, h: f32, down: f32, t: f32) -> vec4<f32> {
    let q = v - 12.0;
    let ground = mix(s.ink[0], s.ink[3], k);
    let none = vec4(ground.rgb, 0.0);
    switch face {
        case 0: {
            // A tablet with its edges cut off, lit from the upper left.
            let a = abs(q);
            let d = max(max(a.x, a.y) - 9.6, (a.x + a.y - 14.6) * 0.7071);
            var dir = vec2(sign(q.x) * step(a.y, a.x), sign(q.y) * step(a.x, a.y));
            if ((a.x + a.y - 14.6) * 0.7071 > max(a.x, a.y) - 9.6) { dir = sign(q) * 0.7071; }
            let light = -dot(dir, vec2(0.6, 0.8)) * (1.0 - 1.7 * down);
            let rim = e(d) * e(-d - 1.5);
            var c = over(none, lit(ground, 0.1 * h), e(d));
            c = over(c, lit(ground, light * 0.42), rim);
            return over(c, lit(ground, -0.35), e(abs(d + 2.6) - 0.22) * 0.8);
        }
        case 2: {
            // A cookie while it rests, a soft square while it plays.
            let w = atan2(q.x, -q.y) + h * 0.35;
            let cookie = length(q) - 9.35 - 0.75 * cos(w * 9.0);
            let d = mix(cookie, box(q, vec2(9.0), 5.2), k);
            return over(none, lit(ground, 0.1 * h), e(d));
        }
        case 3: {
            // A lens: bright above, a clear ring around it.
            let p = q * q * q * q;
            let d = pow(p.x + p.y, 0.25) - 9.3;
            let halo = 1.1 + 0.9 * h;
            var c = over(none, vec4(ground.rgb, ground.a * 0.3), e(d - halo));
            let deep = clamp(q.y / 19.0 + 0.5, 0.0, 1.0);
            c = over(c, vec4(ground.rgb, ground.a * mix(0.98, 0.74, deep)), e(d));
            let shine = e(length(vec2(q.x, (q.y + 8.4) * 1.9)) - 8.2) * e(d + 0.8);
            c = over(c, lit(ground, 0.8), shine * 0.35);
            return over(c, lit(ground, 0.65), e(abs(d + 0.35) - 0.35) * (1.0 - deep * 0.7));
        }
        case 4: {
            // A block of colour and a hairline that was printed next to it.
            let off = 1.05 * (1.0 - h);
            var c = over(none, ground, e(box(q - off, vec2(8.7), 0.0)));
            let w = thin(0.28);
            return over(c, s.ink[1], e(abs(box(q + off * 1.1, vec2(8.7 + 0.9 * h), 0.0)) - w));
        }
        case 5: {
            // A key of squares that goes down.
            let c0 = max(round(u * 1.4), 1.0) / u;
            let p = (floor(q / c0 + 0.001) + 0.5) * c0;
            let low = round(2.0 * down / c0) * c0;
            let a = keycap(p - vec2(0.0, low - 1.0));
            let b = keycap(p - vec2(0.0, 1.4));
            var c = over(none, lit(ground, -0.45), step(b, 0.0));
            c = over(c, lit(ground, 0.12 * h), step(a, 0.0));
            // Lit along the upper edge.
            let above = keycap(p - vec2(0.0, low - 1.0 + c0));
            c = over(c, lit(ground, 0.5), step(a, 0.0) * step(0.0, above));
            return over(c, s.ink[1], step(min(a, b) - c0, 0.0) * step(0.0, min(a, b)));
        }
        case 6: {
            // Bang.
            let i = floor(h * 3.0);
            let g = turn(q, -0.12 * h) / (1.0 + 0.05 * h);
            let d = burst(g, 13.0, 8.4, 10.9, 3.0 + i);
            var c = over(none, s.ink[1], e(burst(g - 0.9, 13.0, 8.4, 10.9, 3.0 + i)));
            c = over(c, s.ink[1], e(d));
            return over(c, lit(ground, 0.12 * h), e(d + 1.15));
        }
        case 7: {
            // A stamp, never quite even. It is pressed harder under the pointer.
            let rough = (fog(v * 0.5 + 2.0) - 0.5) * 1.3 + (fog(v * 1.5) - 0.5) * 0.7;
            let d = box(q, vec2(9.0), 1.7) + rough * 0.7;
            let frame = abs(box(q, vec2(7.3), 0.8) + rough * 0.35) - 0.28;
            let bare = ease(0.62, 0.86, fog(v * 1.9 + 7.0) * 0.6 + fog(v * 0.6 + 1.0) * 0.4);
            let ink = e(d) * (1.0 - bare * 0.75 * (1.0 - h)) * (1.0 - e(frame) * ease(1.6, 2.6, u) * 0.8);
            return vec4(ground.rgb, ground.a * ink);
        }
        case 8: {
            // This way, and stop.
            let a = abs(q);
            let way = max(max(-9.4 - q.x, a.y - 7.7), (q.x - 11.4 + a.y * 0.72) * 0.812);
            let stop = max(max(a.x, a.y) - 9.6, (a.x + a.y) * 0.7071 - 9.6);
            let d = mix(way, stop, k) - 0.3 * h;
            let c = over(none, lit(ground, 0.12 * h), e(d));
            return over(c, s.ink[2], e(abs(d + 1.35) - thin(0.36)) * 0.9);
        }
        case 9: {
            // The sun of an old map. Its rays go round while music plays.
            let g = turn(q, t * 0.12);
            let w = (atan2(g.x, -g.y) / (2.0 * PI) + 1.0) * 16.0 + 0.5;
            let a = (fract(w) - 0.5) * PI / 8.0;
            let o = vec2(abs(sin(a)), cos(a)) * length(q);
            let long = select(10.4, 11.8, (i32(w) & 1) == 0) - 0.4 + 0.4 * h - 0.6 * down;
            let ray = max((o.x - 1.25 * (long - o.y) / (long - 8.6)) * 0.85, 8.6 - length(q));
            let c = over(none, ground, e(ray));
            return over(c, lit(ground, 0.12 * h), e(length(q) - 7.9));
        }
        case 11: {
            // A key of gold with eight sides. It turns by one side when music starts.
            let g = turn(q, k * PI / 4.0) / (1.0 + 0.03 * h - 0.05 * down);
            let d = eight(g, 8.3);
            let way = clamp((q.x + q.y) / 26.0 + 0.5, 0.0, 1.0);
            let gleam = exp(-pow((way - fract(t * 0.13) * 3.0 + 1.0) * 7.0, 2.0)) * step(0.001, t);
            let band = smoothstep(0.0, 0.34, way) * (1.0 - smoothstep(0.42, 1.0, way));
            var c = over(none, lit(ground, -0.24), e(d));
            c = over(c, lit(ground, 0.42 + 0.12 * h), e(d) * band);
            c = over(c, vec4(1.0), e(d) * gleam * 0.5);
            c = over(c, s.ink[1], e(abs(eight(g, 9.9 + 0.6 * h)) - thin(0.24)));
            return over(c, s.ink[2], e(abs(d + 1.15) - thin(0.14)) * ease(1.4, 2.4, u) * 0.5);
        }
        case 12: {
            // A square key. It stays down while music plays, and comes up a little under the pointer.
            let g = max(round(u * 0.62), 1.0) / u;
            let d = box(q, vec2(9.4), 0.0);
            let low = max(k, down);
            let there = e(d);
            var c = over(none, lit(ground, 0.1 * h + 0.06 * k), there);
            let side = max(q.x, q.y) > -min(q.x, q.y);
            let near = 9.4 - max(abs(q.x), abs(q.y));
            let line = floor(near / g);
            let pressed = low > 0.5;
            if (near > 0.0 && line < 1.0) {
                c = over(c, select(vec4(1.0), vec4(0.0, 0.0, 0.0, 1.0), side != pressed), select(0.5, 0.72, side != pressed));
            } else if (near > 0.0 && line < 2.0) {
                if (side != pressed) { c = over(c, vec4(0.0, 0.0, 0.0, 1.0), 0.28); }
                else if (!pressed) { c = over(c, vec4(1.0), 0.16); }
            }
            // The dotted line of what is chosen.
            let i = floor(q / g);
            let ring = abs(box(q, vec2(9.4 - 3.4 * g), 0.0)) < 0.5 * g;
            if (ring && (i32(i.x + i.y) & 1) == 0) { c = over(c, s.ink[2], 0.55 * h); }
            return c;
        }
        case 24: {
            // A mountain. While the pointer is near another one comes up behind it, and the snow
            // reaches further down.
            let v_ = q / (1.0 + 0.03 * h - 0.05 * down);
            var c = none;
            let other = four(v_, vec2(5.7, mix(4.0, -6.6, h)), vec2(10.7, 8.0), vec2(0.0, 8.0), vec2(0.0, 8.0)) - 0.9;
            c = over(c, lit(ground, 0.42), e(other) * ground.a * step(0.01, h));
            let d = four(v_, vec2(-0.2, -10.2), vec2(10.6, 8.6), vec2(-10.9, 8.6), vec2(-10.9, 8.6)) - 1.2;
            let near = 1.0 - clamp((d + 0.3) / 1.8, 0.0, 1.0);
            c = over(c, vec4(0.0, 0.0, 0.0, 1.0), near * near * 0.2 * ground.a * step(-1.0, v_.y + 11.0));
            c = over(c, ground, e(d));
            // The side in the shade begins at a crooked ridge.
            let ridge_ = v_.x - 0.17 * (v_.y + 10.0) - 0.9 * sin(v_.y * 0.9) * smoothstep(-9.0, 0.0, v_.y);
            c = over(c, lit(ground, -0.2), e(max(d, -ridge_)));
            let zig = (abs(fract(v_.x * 0.24 + 0.1) - 0.5) * 4.0 - 1.0) * 0.95;
            let far = -6.1 + 2.1 * h + 0.35 * k * sin(t * 1.7) + zig;
            let snow = max(d + 0.05, v_.y - far);
            let white = mix(vec3(1.0), ground.rgb, 0.04);
            return over(c, vec4(mix(white, ground.rgb, 0.24 * e(-ridge_)), ground.a), e(snow));
        }
        case 23: {
            // A grand piano from above, with its keys towards you. They run from left to right when it
            // is touched, and move with the bass while it plays.
            let v_ = q / (1.0 + 0.03 * h - 0.05 * down);
            let x_ = clamp((v_.y + 11.8) / 16.4, 0.0, 1.0);
            let bend = mix(0.4, 9.8, x_ * x_ * (3.0 - 2.0 * x_));
            let slope = 9.4 * 6.0 * x_ * (1.0 - x_) / 16.4;
            let rim_ = (v_.x - bend) / sqrt(1.0 + slope * slope);
            let block = box(v_, vec2(9.8, 10.5), 2.4);
            let m = max(2.2 - abs(rim_ - block), 0.0) / 2.2;
            let d = max(rim_, block) + m * m * 0.55;
            var c = none;
            let near = 1.0 - clamp((d + 0.3) / 2.0, 0.0, 1.0);
            c = over(c, vec4(0.0, 0.0, 0.0, 1.0), near * near * (0.34 + 0.12 * h) * ground.a);
            c = over(c, lit(ground, -0.32), e(d));
            // The lid lies on it, a little smaller, with one band of light.
            let way = v_.x * 0.8 + v_.y - 3.0 + 7.0 * h;
            let top_ = lit(ground, 0.05 + 0.3 * exp(-way * way / 9.0) - 0.07 * smoothstep(-4.0, 9.0, v_.y));
            c = over(c, top_, e(d + 0.75));
            // The keys.
            let key = vec2((v_.x + 8.4) / 1.68, v_.y - 8.1);
            let i = floor(key.x);
            if (i >= 0.0 && i < 10.0) {
                let run = max(h * exp(-pow((i - fract(t * 0.55) * 16.0 + 2.0) * 0.8, 2.0)), k * band(i32(i) * 3) * step(0.5, hash(vec2(i, floor(t * 2.4)))));
                let f = (fract(key.x) - 0.5) * 1.68;
                let there = e(max(abs(f) - 0.76, abs(key.y) - 1.55)) * e(d + 1.0);
                c = over(c, vec4(0.05, 0.045, 0.05, 1.0), e(max(abs(v_.x) - 8.6, abs(key.y) - 1.75)));
                c = over(c, vec4(mix(vec3(0.985, 0.965, 0.92), ground.rgb * 0.9, clamp(run, 0.0, 1.0) * 0.75), 1.0), there);
                let o = i32(i) % 7;
                if (o != 2 && o != 6 && i < 9.0) { c = over(c, vec4(0.07, 0.06, 0.07, 1.0), e(max(abs(f - 0.84) - 0.45, abs(key.y + 0.95) - 0.8))); }
                if (o != 3 && o != 0) { c = over(c, vec4(0.07, 0.06, 0.07, 1.0), e(max(abs(f + 0.84) - 0.45, abs(key.y + 0.95) - 0.8))); }
            }
            return c;
        }
        case 22: {
            // Two flaps in a dark box. Touched, the upper one lifts a little.
            let v_ = q / (1.0 - 0.035 * down);
            let half = vec2(9.9, 9.9);
            let d = box(v_, half + 1.0, 2.6);
            var c = none;
            let near = 1.0 - clamp(box(v_ - vec2(0.0, 0.8), half + 0.6, 2.6) / 1.5, 0.0, 1.0);
            c = over(c, vec4(0.0, 0.0, 0.0, 1.0), near * near * 0.4 * ground.a);
            c = over(c, vec4(0.05, 0.053, 0.06, 1.0), e(d) * ground.a);
            c = over(c, vec4(1.0), e(d) * e(-d - 0.4) * step(v_.y, -8.0) * 0.22);
            let flap = box(v_, half - 0.3, 1.6);
            let up = v_.y < 0.0;
            let turn_ = 1.0 - 0.07 * h * (0.6 + 0.4 * sin(t * 3.0));
            let lifted = box(vec2(v_.x, v_.y / turn_), half - 0.3, 1.6);
            c = over(c, lit(ground, -0.3), e(flap));
            c = over(c, lit(ground, select(-0.09 + 0.06 * v_.y / 9.6, 0.05 - 0.05 * (v_.y + 9.6) / 9.6 + 0.07 * h, up)), e(select(flap, lifted, up)));
            c = over(c, lit(ground, -0.24), e(flap) * exp(-max(v_.y, 0.0) * 1.3) * step(0.0, v_.y) * 0.8);
            c = over(c, lit(ground, 0.4), e(abs(lifted + 0.35) - 0.25) * step(v_.y, -7.4) * 0.8);
            c = over(c, vec4(0.05, 0.053, 0.06, 1.0), e(flap) * e(abs(v_.y) - max(0.26, 0.4 / u)));
            return over(c, vec4(0.05, 0.053, 0.06, 1.0), e(box(vec2(abs(v_.x) - 9.3, v_.y), vec2(0.7, 1.7), 0.2)));
        }
        case 21: {
            // A board to swim with. It lies in the water and bobs with the music.
            let sway = 0.05 * sin(t * 1.9) * k * (0.6 + 0.8 * bass());
            let p = turn(q - vec2(0.0, 0.35 * sin(t * 1.5) * k), -0.09 * (1.0 - h) + sway);
            let big = 1.0 + 0.035 * h - 0.05 * down;
            let v_ = p / big;
            // Round where the arms lie, and nearly straight at the other end.
            let d = box(v_, vec2(8.7, 9.7), select(3.4, 7.6, v_.y < 0.0)) * big;
            // Rings around it.
            var c = none;
            if (d > 0.0) {
                let near = 1.0 - clamp(d / 1.9, 0.0, 1.0);
                c = over(c, vec4(0.0, 0.0, 0.0, 1.0), near * near * 0.28 * ground.a);
                c = over(c, ground, e(abs(d - 1.3) - 0.22) * (0.25 + 0.4 * h) * (0.55 + 0.45 * sin(t * 3.0 + q.x)));
            }
            c = over(c, lit(ground, 0.05 * h), e(d));
            // Foam in two layers: light above, dark below, and a stripe across its foot.
            let rim = e(d) * e(-d - 0.9);
            c = over(c, lit(ground, 0.34), rim * (1.0 - ease(-6.0, 4.0, v_.y)));
            c = over(c, lit(ground, -0.2), rim * ease(1.0, 9.0, v_.y));
            return over(c, lit(ground, -0.17), e(abs(v_.y - 7.5) - 0.55) * e(d + 1.6));
        }
        case 20: {
            // A small picture. It hangs a little crooked until somebody comes near.
            let p = turn(q, -0.05 * (1.0 - h) * (1.0 - 0.6 * k));
            let r = 10.3 + 0.35 * h - 0.5 * down;
            let d = box(p, vec2(r), 0.35);
            let far = 1.0 - clamp((box(p - vec2(0.0, 0.9 + 0.5 * h), vec2(r), 0.5)) / 1.5, 0.0, 1.0);
            var c = over(none, vec4(0.0, 0.0, 0.0, 1.0), far * far * 0.3 * ground.a);
            c = over(c, ground, e(d));
            // The four strips of its frame, each in its own light.
            let a = abs(p);
            var l = select(-0.24, 0.3, p.y < 0.0);
            if (a.x > a.y) { l = select(-0.1, 0.14, p.x < 0.0); }
            c = over(c, lit(ground, l), e(d) * e(-d - 2.1));
            c = over(c, lit(ground, -0.42), e(abs(d + 2.3) - 0.24) * 0.9);
            // The lamp above it: on while it plays, and brighter with the music.
            let y = p.y + r;
            let cone = exp(-pow(p.x / (3.0 + y * 0.36), 2.0)) * (1.0 - y / (2.1 * r));
            let on = 0.22 * h + k * (0.16 + 0.3 * bass());
            return over(c, vec4(1.0, 0.96, 0.86, 1.0), clamp(cone * on, 0.0, 1.0) * e(d + 2.4) * ground.a);
        }
        case 19: {
            // A drop that is never still: metal at its edge, and calm in its middle.
            let a = atan2(q.y, q.x);
            let loud = k * bass();
            let wob = 0.34 * sin(a * 2.0 + t * 1.1) + 0.24 * sin(a * 3.0 - t * 1.7) + loud * 0.75 * sin(a * 4.0 + t * 2.3);
            var d = length(q) - 9.5 - 0.35 * h + 0.6 * down - wob * (0.6 + 0.5 * k + 0.5 * h);
            // Under the pointer a small one comes out of it.
            let o = vec2(cos(-0.8 + 0.5 * h), sin(-0.8 + 0.5 * h)) * (7.5 + 3.4 * h);
            d = melt(d, length(q - o) - 1.5 * h, 2.6);
            let inside = over(none, ground, e(d));
            let n = q / max(length(q), 0.01);
            let r = clamp(-d / 2.5, 0.0, 1.0);
            let bend = 1.0 - 2.0 * r;
            let m = n.y * bend + 0.25 * n.x * bend + 0.12 * sin(a * 2.0 + t * 0.5);
            var v_ = smoothstep(-0.05, -0.45, m) + 0.85 * smoothstep(0.12, 0.7, m);
            v_ = clamp(v_, 0.0, 1.0);
            let ring = e(d) * e(-d - 2.5);
            return over(inside, vec4(mix(vec3(0.04, 0.045, 0.07), vec3(0.97, 0.98, 1.0), v_), 1.0), ring * ground.a);
        }
        case 18: {
            // A sun: full in its middle, and dots around it that go out with the bass.
            let c = max(round(u * 0.62), 1.0) / u;
            let i = floor(q / c);
            let r = length((i + 0.5) * c);
            let out = 0.35 * h - 0.5 * down + 1.3 * k * bass();
            let full = 7.7 + 0.5 * h - 0.35 * down;
            let much = 1.0 - smoothstep(full, 11.4 + out, r);
            return vec4(ground.rgb, ground.a * f32(much > order(i)) * step(r, 11.9));
        }
        case 17: {
            // A nut from above. It is turned on when the song changes from play to pause, and a little
            // under the pointer, where its cut face is hatched.
            let p = turn(q, k * PI / 3.0 + h * PI / 6.0 - 0.12 * down);
            let b = abs(p);
            let d = max(b.x, b.x * 0.5 + b.y * 0.8660254) - 9.3 + 0.3 * down;
            let r = length(q);
            let hole = 7.0 - 0.3 * down;
            var c = over(none, vec4(ground.rgb, ground.a * (0.07 + 0.05 * h)), e(d));
            let slant = abs(fract((q.x + q.y) / 2.1) - 0.5) * 1.485 - thin(0.14);
            let cut = max(max(slant, d), hole - r);
            c = over(c, ground, e(cut) * 0.7 * step((q.x - q.y) / 30.0 + 0.5, h));
            c = over(c, ground, e(abs(d) - thin(0.55)));
            c = over(c, ground, e(abs(r - hole) - thin(0.34)) * 0.9);
            // The lines through its middle stay where they are.
            let axis = max(min(abs(q.x), abs(q.y)) - thin(0.24), abs(max(abs(q.x), abs(q.y)) - 11.35) - 0.65);
            return over(c, ground, e(axis) * 0.8);
        }
        case 16: {
            // A card that stands upright, with the back of the next one behind it. They are fanned
            // while music plays, and a little further under the pointer.
            let paper = ground;
            let red = s.ink[2];
            var c = none;
            let half = vec2(6.9, 9.7);
            for (var i = 1; i >= 0; i--) {
                let side = f32(i) * 2.0 - 1.0;
                let open = 0.09 + 0.12 * k + 0.09 * h - 0.05 * down;
                if (i == 0 && k + h < 0.02) { continue; }
                let a = side * open * select(min(k + h, 1.0) * 0.8, 1.0, i == 1);
                let p = turn(q - vec2(0.0, 9.0), a) + vec2(0.0, 9.0);
                let d = box(p, half - 0.35, 1.5);
                c = over(c, vec4(0.0, 0.0, 0.0, 0.28 * paper.a), 1.0 - smoothstep(-0.8, 1.2, box(p - vec2(0.0, 0.6), half - 0.35, 1.5)));
                c = over(c, paper, e(d));
                c = over(c, red, e(d + 0.95));
                let z = vec2(p.x + p.y, p.x - p.y) / 3.1;
                let net = min(abs(fract(z.x) - 0.5), abs(fract(z.y) - 0.5)) * 2.19 - thin(0.12);
                c = over(c, vec4(paper.rgb, paper.a * 0.6), e(max(net, d + 1.5)));
            }
            let p = q - vec2(0.0, 0.35 * down - 0.35 * h);
            let d = box(p, half, 1.6);
            c = over(c, vec4(0.0, 0.0, 0.0, 0.34 * paper.a), 1.0 - smoothstep(-1.0, 1.4, box(p - vec2(0.0, 0.7), half, 1.6)));
            c = over(c, lit(paper, -0.06 * down), e(d));
            c = over(c, vec4(0.0, 0.0, 0.0, 0.14), e(abs(d + 0.1) - 0.1));
            // Its suit in both corners, as soon as there is room.
            let m = select(p, -p, p.y > 0.0) + half;
            return over(c, red, e(suit(m - vec2(2.1, 2.4), 1, 1.15)) * ease(1.4, 2.0, u));
        }
        case 15: {
            // A plate that leans forward. Air runs through it under the pointer, and the flag is out
            // at its end while music plays.
            let x = q.x + q.y * 0.26 - 0.5 * h + 0.5 * down;
            let d = max((abs(x) - 8.9) * 0.968, abs(q.y) - 8.7 + 0.35 * down);
            var c = over(none, lit(ground, 0.1 * h), e(d));
            c = over(c, lit(ground, -0.3), e(max(d, 7.4 - q.y)));
            let cell = 1.45;
            let g = vec2(x - 8.9 + cell * 2.0, q.y + 8.7) / cell;
            let dark = (i32(floor(g.x)) + i32(floor(g.y))) % 2 == 0;
            if (g.x > 0.0 && q.y < 7.4) {
                c = over(c, select(vec4(1.0), vec4(0.06, 0.06, 0.07, 1.0), dark), e(d) * k);
            }
            for (var i = 0; i < 3; i++) {
                let y = -4.7 + 4.0 * f32(i);
                let run = 0.5 + 0.5 * sin(t * 9.0 + f32(i) * 2.1);
                let long = (2.4 + 1.5 * f32((i + 1) % 2) + 1.2 * run) * h;
                let air = max(abs(q.y - y) - 0.62, x + 8.9 - long);
                c = vec4(c.rgb, c.a * (1.0 - e(air) * step(0.01, h)));
            }
            return c;
        }
        case 14: {
            // The crown that winds the watch. It turns while music plays.
            let r = length(q);
            let g = turn(q, t * 0.42 + k * 0.9 + h * 0.16);
            let big = 9.75 + 0.25 * h - 0.45 * down;
            let tooth = 0.5 + 0.5 * cos(atan2(g.y, g.x) * 36.0);
            let a = atan2(q.y, q.x);
            let light = 0.5 + 0.5 * cos(2.0 * a + 1.9);
            var c = over(none, lit(ground, -0.34 + 0.24 * tooth), e(r - big + 0.55 * (1.0 - tooth)));
            c = over(c, lit(ground, 0.42), e(r - big + 0.5) * tooth * light * 0.7);
            // Its polished face.
            let sheen = 0.5 + 0.30 * cos(4.0 * a + 0.9) + 0.20 * cos(6.0 * a - 1.7);
            let low = 7.95 - 0.25 * down;
            c = over(c, lit(ground, -0.05 + 0.07 * h), e(r - low));
            c = over(c, lit(ground, 0.34), e(r - low) * clamp(sheen, 0.0, 1.0) * 0.62);
            return over(c, lit(ground, 0.55), e(abs(r - low) - thin(0.14)) * light);
        }
        case 13: {
            // A reel of film. It turns while music plays, and winds up a little when it starts.
            let r = length(q);
            let w = turn(q, t * 0.9 + k * 1.05 + h * 0.25);
            let big = 9.5 + 0.35 * h - 0.4 * down;
            var c = over(none, lit(ground, 0.1 * h), e(r - big));
            // Six windows, through which one sees the film.
            let a = (fract(atan2(w.y, w.x) / (2.0 * PI) * 6.0) - 0.5) * PI / 3.0;
            let p = vec2(cos(a), sin(a)) * r;
            let gap = length(p - vec2(big - 1.55, 0.0)) - 0.95;
            c = over(c, s.ink[2], e(gap) * 0.88 * ease(1.1, 1.7, u));
            return over(c, s.ink[1], e(abs(r - big - 1.25 - 0.4 * h) - thin(0.24)));
        }
        default: {
            // A postage stamp. It comes loose under the pointer, and is cancelled when music plays.
            let g = turn(q, 0.07 * h - 0.035 * k) / (1.0 + 0.03 * h - 0.04 * down);
            let low = 0.2 + 0.5 * h;
            var c = over(none, vec4(0.0, 0.0, 0.0, 0.22), e(stamp(g - vec2(low, 0.5 + low))) );
            let paper = stamp(g);
            c = over(c, lit(ground, 0.12 * h), e(paper));
            let field = box(g, vec2(7.35), 0.0) + (fog(g * 1.3) - 0.5) * 0.25;
            c = over(c, s.ink[2], e(abs(field) - thin(0.2)) * ease(1.2, 2.0, u) * 0.85);
            // The postmark: two rings and the waves beside them.
            let m = g - vec2(6.6, 6.4);
            let r = length(m) + (fog(g * 0.8) - 0.5) * 0.5;
            var ink = min(abs(r - 5.4), abs(r - 3.9)) - 0.22;
            let wave = m.y - 0.7 * sin(m.x * 1.1);
            ink = min(ink, max(abs(fract(wave / 2.1) - 0.5) * 2.1 - 0.2, max(m.x + 5.6, abs(m.y) - 4.0)));
            let dry = ease(0.25, 0.6, fog(g * 1.6 + 5.0));
            return over(c, vec4(0.0, 0.0, 0.0, 0.32), e(max(ink, paper)) * dry * k * ease(1.5, 2.4, u));
        }
    }
}
fn keycap(p: vec2<f32>) -> f32 {
    let a = abs(p);
    return max(max(a.x, a.y) - 9.0, (a.x + a.y - 15.2) * 0.7071);
}

/// Paper with half holes along its edges.
fn stamp(p: vec2<f32>) -> f32 {
    let a = abs(p);
    let along = select(p.x, p.y, a.x > a.y);
    let g = 2.66;
    let i = clamp(floor(along / g + 0.5), -3.0, 3.0) * g;
    let hole = length(vec2(max(a.x, a.y) - 9.55, along - i)) - 0.78;
    return max(max(a.x, a.y) - 9.3, -hole);
}

// ---- what the player bar lies on ----

fn lump(p: vec2<f32>) -> f32 {
    return fog(p) * 0.55 + fog(turn(p, 0.9) * 2.1 + 5.0) * 0.3 + fog(turn(p, 2.0) * 4.3 + 9.0) * 0.15;
}
fn cookie_at(q: vec2<f32>, r: f32, n: f32, by: f32) -> f32 {
    return length(q) - r * (1.0 + 0.075 * cos((atan2(q.x, -q.y) + by) * n));
}

/// How high the line of a lap is at `x`. It is slow in the corners and fast where the music is loud.
fn lap(x: f32, w: f32, h: f32, t: f32, before: bool) -> f32 {
    let z = clamp(x / w, 0.0, 1.0);
    // Round where both halves meet.
    let v = z - select(0.5, 0.38, before);
    let far = (sqrt(v * v + 0.0009) - 0.03) * select(1.5, 1.3, before);
    let loud = 1.12 * flows(0.02 + far);
    let bend = 0.5 + 0.5 * sin(z * 21.0 + select(0.0, 1.3, before)) * sin(z * 8.0 + 1.0);
    let fine = 0.02 * sin(x / 23.0 + t * 1.7 + select(0.0, 2.0, before)) * sin(x / 61.0 - t * 0.9);
    return h - 3.0 - h * 0.86 * clamp(0.05 + loud * (0.45 + 0.55 * bend) + fine * loud * 2.0, 0.0, 1.0);
}
/// `x`: how much of the song has played, `k`: how strong. ink[0] and ink[1]: the two colours.
/// Dust that floats in light: soft, of different sizes, each on its own slow way.
fn motes(at: vec2<f32>, g: f32, t: f32) -> f32 {
    let p = at - vec2(t * 5.0, 0.0);
    let i = floor(p / g);
    let a = hash(i + 3.0);
    let b = hash(i + 7.0);
    let way = vec2(sin(t * (0.21 + 0.2 * a) + a * 40.0), cos(t * (0.17 + 0.2 * b) + b * 40.0));
    let v = p - (i + 0.5 + 0.2 * (vec2(b, hash(i + 13.0)) - 0.5) + 0.2 * way) * g;
    let r = 1.1 + 3.0 * a * a;
    let blink = 0.55 + 0.45 * sin(t * (0.5 + b) + a * 30.0);
    return exp(-dot(v, v) / (r * r)) * blink * step(0.62, b) * (1.15 - 0.7 * a);
}

fn floor_of(face: i32, at: vec2<f32>, size: vec2<f32>, x: f32, k: f32, t: f32) -> vec4<f32> {
    let a = s.ink[0];
    let b = s.ink[1];
    let low = bass();
    let h = size.y;
    let w = size.x;
    var c = vec4(a.rgb, 0.0);
    switch face {
        case 0: {
            // Light that comes in from the side and moves over the stone.
            let lean = at.x + at.y * 0.9;
            let ray = pow(0.5 + 0.5 * sin(lean * 0.0052 - t * 0.16 + sin(lean * 0.0021 + t * 0.07) * 2.0), 3.0);
            let grain = 0.8 + 0.4 * hash(floor(at));
            c = over(c, a, ray * (0.13 + 0.16 * low) * k * grain);
            return over(c, b, (1.0 - ray) * 0.05 * k * (at.x / w));
        }
        case 1: {
            // Nothing but the colour, as far as the song has come.
            return over(c, a, 0.13 * k * (1.0 - smoothstep(x * w - 260.0, x * w, at.x)));
        }
        case 2: {
            // Large soft shapes that turn slowly.
            var far = array<vec2<f32>, 4>(vec2(0.07, 1.05), vec2(0.37, -0.1), vec2(0.66, 1.15), vec2(0.95, 0.1));
            for (var i = 0; i < 4; i++) {
                let j = f32(i);
                let mid = far[i] * size + vec2(sin(t * 0.2 + j * 2.0) * 26.0, cos(t * 0.17 + j) * 8.0);
                let r = h * (0.78 + 0.16 * sin(j * 5.0)) * (1.0 + 0.12 * low);
                let d = cookie_at(at - mid, r, 7.0 + j, t * select(-0.12, 0.12, i % 2 == 0) + low * 0.25);
                c = over(c, select(b, a, i % 2 == 0), edge(d) * select(0.26, 0.16, i % 2 == 0) * k);
            }
            return c;
        }
        case 3: {
            // The colours of the cover behind the glass.
            for (var i = 0; i < 4; i++) {
                let j = f32(i);
                let mid = vec2((0.12 + 0.26 * j + 0.05 * sin(t * 0.23 + j * 2.4)) * w,
                               h * (0.5 + 0.5 * sin(t * 0.31 + j * 1.9)));
                let d = length((at - mid) / vec2(2.1, 1.0)) / (h * (0.85 + 0.3 * low));
                c = over(c, select(b, a, i % 2 == 0), exp(-d * d * 2.2) * 0.52 * k);
            }
            return c;
        }
        case 4: {
            // Ruled lines that swell, like shading in an engraving.
            let g = 9.0;
            let i = floor(at.x / g);
            let y = at.x / w;
            let loud = heard(clamp(0.02 + 0.7 * abs(y * 2.0 - 1.0), 0.0, 1.0));
            let thick = 0.25 + (g * 0.34) * loud * (0.3 + 0.7 * (at.y / h));
            let d = abs(at.x - (i + 0.5) * g) - thick;
            let near = 1.0 - smoothstep(x * w - 40.0, x * w + 40.0, at.x);
            return over(c, mix(b, a, near), edge(d) * mix(0.10, 0.22, near) * k);
        }
        case 5: {
            // A skyline of squares.
            let g = 12.0;
            let i = floor(at.x / g);
            let far = abs(i * g / w * 2.0 - 1.0);
            let loud = heard(clamp(0.02 + 0.75 * far, 0.0, 1.0)) * (0.75 + 0.5 * hash(vec2(i, 4.0)));
            let rows = floor(h / g);
            let top = floor(loud * rows + 0.4);
            let j = floor((h - at.y) / g);
            let inside = step(1.0, at.x - i * g) * step(1.0, (h - at.y) - j * g);
            c = over(c, a, step(j, top - 1.0) * inside * (0.10 + 0.13 * j / rows) * k);
            return over(c, b, step(abs(j - top), 0.1) * inside * 0.42 * k);
        }
        case 6: {
            // Dots, larger where it is louder.
            let g = 13.0;
            let p = turn(at, 0.6);
            let q = p - (floor(p / g) + 0.5) * g;
            let y = at.x / w;
            let wave = heard(clamp(0.03 + 0.7 * y, 0.0, 1.0));
            let r = g * (0.10 + 0.36 * (1.0 - y) * (0.6 + 0.4 * at.y / h) + 0.34 * wave);
            return over(c, mix(a, b, smoothstep(0.2, 0.9, y)), edge(length(q) - r) * 0.3 * k);
        }
        case 7: {
            // A wash that runs over the paper as far as the song has come.
            let n = lump(at * 0.012 + vec2(t * 0.012, 0.0));
            let to = x * w + (n - 0.5) * 210.0 + low * 26.0;
            let there = 1.0 - smoothstep(to - 26.0, to + 3.0, at.x);
            // It dries darker at its edge.
            let rim = there * smoothstep(to - 34.0, to - 8.0, at.x);
            let much = there * (0.13 + 0.2 * lump(at * 0.02 + 20.0)) + rim * 0.17;
            c = over(c, a, much * k);
            let other = smoothstep(0.52, 0.74, lump(at * 0.009 + vec2(40.0, t * 0.01)));
            return over(c, b, other * 0.13 * k);
        }
        case 8: {
            // The tiles of a station, and the light of a train that goes along them.
            let g = vec2(46.0, 18.0);
            let row = floor(at.y / g.y);
            let p = vec2(at.x + select(0.0, g.x * 0.5, i32(row) % 2 == 0), at.y);
            let i = floor(p / g);
            let q = p - (i + 0.5) * g;
            let tile = edge(box(q, g * 0.5 - 0.8, 1.6));
            let mid = (i.x + 0.5) * g.x;
            let ahead = (mid - x * w) / (w * 0.17);
            let light = exp(-ahead * ahead * select(9.0, 1.6, ahead > 0.0)) * (0.75 + 0.5 * low);
            let odd = hash(i + 3.0);
            c = over(c, a, tile * (0.05 + 0.06 * odd + 0.30 * light) * k);
            // One row has the second colour, as lines have in the real ones.
            return over(c, b, tile * select(0.0, 0.24, row == floor(h / g.y) - 1.0) * (0.55 + 0.45 * odd) * k);
        }
        case 9: {
            // A cloud of gas, brightest where the star of the song is.
            let p = at * 0.0052 + vec2(t * 0.012, 0.0);
            let n = lump(p + lump(p * 1.7 + 3.0) * 0.9);
            let m = lump(p * 1.2 + vec2(30.0, -t * 0.01));
            let d = (at.x - x * w) / (w * 0.24);
            let near = exp(-d * d) * (0.8 + 0.8 * low);
            c = over(c, b, smoothstep(0.42, 0.86, m) * 0.36 * k);
            return over(c, a, smoothstep(0.34, 0.85, n) * (0.1 + 0.3 * near) * k);
        }
        case 11: {
            // The rays of the stage, from where the song is, each as bright as its note is loud.
            let v = at - vec2(x * w, h * 1.35);
            let r = length(v);
            let n = 54.0;
            let p = (atan2(v.x, -v.y) / PI + 1.0) * 0.5 * n;
            let i = floor(p);
            let part = abs((i + 0.5) / n * 2.0 - 1.0) * 2.0;
            let loud = heard(clamp(part, 0.0, 1.0));
            let ray = edge((abs(fract(p) - 0.5) - 0.25) * 2.0 * PI / n * r);
            let far = exp(-r / (w * (0.16 + 0.34 * loud)));
            c = over(c, b, 0.16 * (1.0 - abs(at.x / w * 2.0 - 1.0)) * k);
            return over(c, a, ray * (0.05 + 0.42 * far * (0.45 + 0.8 * loud)) * k);
        }
        case 12: {
            // Blocks fill the bar as far as the song is, and each is as high as its note is loud.
            let g = vec2(12.0, 6.0);
            let i = floor(at / g);
            let q = at - i * g;
            let mid = (i.x + 0.5) * g.x;
            let near = step(mid, x * w);
            let loud = heard(clamp(0.03 + 0.7 * abs(mid / w * 2.0 - 1.0), 0.0, 1.0));
            let rows = floor(h / g.y);
            let row = floor((h - at.y) / g.y);
            let on = step(row, floor(loud * rows * 0.9));
            let block = step(q.x, g.x - 2.0) * step(q.y, g.y - 2.0);
            c = over(c, a, block * near * (0.05 + 0.17 * on) * k);
            return over(c, b, block * (1.0 - near) * (0.02 + 0.09 * on) * k);
        }
        case 24: {
            // Lines of a map. The land rises with the sound, and the lines wander over it.
            let e_ = 1.5;
            var f = vec3(0.0);
            for (var i = 0; i < 3; i++) {
                let p = at + vec2(select(0.0, e_, i == 1), select(0.0, e_, i == 2));
                let own = flows(0.03 + 0.9 * p.x / w);
                let up = 1.0 - 0.75 * abs(p.y / h - 0.7);
                f[i] = 2.4 * own * up + 2.6 * fog(p * vec2(0.0062, 0.0125) + vec2(t * 0.016, 3.0)) + 0.9 * fog(p * 0.021 + 9.0);
            }
            let n = 3.2;
            let g = length(vec2(f.y - f.x, f.z - f.x)) * n / e_;
            let away = abs(fract(f.x * n) - 0.5) / max(g, 0.012);
            let fifth = select(0.0, 0.5, i32(floor(f.x * n)) % 5 == 0);
            let near = 1.0 - smoothstep(x * w - 40.0, x * w + 40.0, at.x);
            return over(c, mix(b, a, near), edge(away - 0.35 - fifth) * mix(0.15, 0.3, near) * (0.7 + 0.6 * fifth) * k);
        }
        case 23: {
            // The strings of a grand run side by side, and each one swings as loud as its part of the sound.
            let n = 11.0;
            let g = h / n;
            let i = clamp(floor(at.y / g), 0.0, n - 1.0);
            let y = at.y / g - i - 0.5;
            let own = flows(0.05 + 0.8 * i / n);
            let run = at.x / w;
            let swing = 0.42 * own * sin(PI * run) * sin(run * (9.0 + 3.1 * i) + i * 1.7) * sin(t * (17.0 + 1.3 * i));
            let d = abs(y - swing) * g - 0.45;
            let near = 1.0 - smoothstep(x * w - 30.0, x * w + 30.0, at.x);
            // Where it is the whole picture, the strings are thicker and catch more light.
            let full = smoothstep(240.0, 620.0, h);
            let line = edge(d - 0.35 * full) * (0.1 + 0.42 * own);
            let on = (line + 0.12 * own * exp(-max(d, 0.0) * mix(0.9, 0.22, full))) * (1.0 + 0.9 * full);
            return over(c, mix(b, a, near), on * mix(0.5, 1.0, near) * k);
        }
        case 22: {
            // The lamps of an approach: they stand in rows, and light runs along them to where the song is.
            let cell = vec2(30.0, h / 5.0);
            let i = floor(at / cell);
            let v = at - (i + 0.5) * cell;
            let far = abs(i.y - 2.0) / 2.0;
            let loud = flows(0.04 + 0.7 * far + 0.2 * hash(i));
            let run = fract(at.x / w * 1.4 - t * 0.32 + far * 0.08);
            let on = (0.14 + 0.95 * loud) * (0.35 + 0.65 * pow(run, 5.0));
            let l = length(v);
            c = over(c, a, edge(l - 1.5 - 0.9 * loud) * on * k);
            c = over(c, a, exp(-l * l / 40.0) * on * 0.42 * k);
            return over(c, b, edge(max(abs(at.x - x * w) - 0.8, abs(at.y - h * 0.5) - h * 0.32)) * 0.3 * k);
        }
        case 21: {
            // Waves that run along the bar, each one as high as its part of the sound.
            let y = at.y / h;
            var l = 0.0;
            for (var i = 0; i < 4; i++) {
                let n = f32(i);
                let far = abs(at.x / w - 0.5) * 2.0;
                let loud = flows(0.03 + 0.24 * n + 0.2 * far);
                let up = (0.012 + 0.2 * loud) * sin(at.x * (0.012 + 0.004 * n) - t * (1.5 - 0.22 * n) + n * 2.1);
                let more = 0.03 * sin(at.x * 0.031 + t * 1.1 + n);
                let d = (y - 0.2 - 0.2 * n - up - more * (0.3 + loud)) * h;
                // Sharp above, and soft below it.
                let line = edge(abs(d) - 0.7) * 0.5 + exp(-max(d, 0.0) / 9.0) * step(0.0, d) * 0.24;
                l += line * (0.2 + 0.95 * loud);
            }
            let done = 1.0 - 0.5 * smoothstep(-90.0, 90.0, at.x - x * w);
            return over(c, a, l * 0.6 * k * done);
        }
        case 20: {
            // Lamps in a row, and each one is as bright as its part of the sound.
            let n = clamp(round(w / 250.0), 3.0, 8.0);
            let i = floor(at.x / w * n);
            var l = 0.0;
            for (var j = -1; j < 2; j++) {
                let m = (i + f32(j) + 0.5) / n;
                if (m < 0.0 || m > 1.0) { continue; }
                let loud = flows(0.03 + 0.93 * abs(m - 0.5) * 2.0);
                let y = at.y / h;
                let d = (at.x - m * w) / (w / n * (0.13 + 0.4 * y));
                l += exp(-d * d * 1.5) * (0.12 + 0.95 * loud) * (1.0 - 0.6 * y);
            }
            let done = 1.0 - 0.45 * smoothstep(-90.0, 90.0, at.x - x * w);
            return over(c, mix(a, vec4(1.0, 0.95, 0.84, 1.0), 0.55), l * 0.34 * k * done);
        }
        case 19: {
            // A pool, and the sound moves its surface.
            let far = abs(at.x / w - 0.5) * 2.0;
            let up = 0.07 + 0.62 * flows(0.02 + 0.94 * far);
            let wave_ = 0.02 * sin(at.x * 0.011 + t * 0.7) + 0.013 * sin(at.x * 0.027 - t * 1.1);
            let y = h * (1.0 - up * 0.8 - wave_);
            let d = y - at.y;
            let deep = clamp(-d / max(h - y, 1.0), 0.0, 1.0);
            // The skin of the metal mirrors the room, below it there is only shade.
            let skin = clamp(-d / clamp(h * 0.09, 5.0, 30.0), 0.0, 1.0);
            let m = 0.5 + 0.5 * cos(skin * 6.2);
            let done = 1.0 - 0.45 * smoothstep(-90.0, 90.0, at.x - x * w);
            let body_ = over(c, a, edge(d) * (0.1 + 0.1 * deep) * k * done);
            return over(body_, mix(b, a, m), edge(d) * (1.0 - skin) * 0.5 * k * done);
        }
        case 18: {
            // The sound as light from below, in dots.
            let cell = max(round(3.0 * s.a.y), 1.0) / s.a.y;
            let i = floor(vec2(at.x, h - at.y) / cell);
            let m = (i + 0.5) * cell;
            let far = abs(m.x / w - 0.5) * 2.0;
            let tall = h * (0.1 + 0.8 * flows(0.02 + 0.94 * far));
            let much = 0.78 * (1.0 - m.y / tall);
            let done = select(0.4, 1.0, m.x < x * w);
            // Faint where the words of the bar stand.
            let low = mix(1.0, 0.3, smoothstep(14.0, 30.0, m.y));
            return over(c, a, f32(much > order(i)) * 0.46 * low * k * done);
        }
        case 17: {
            // The sound, plotted on the squares of the paper: a point on every line, joined by hand.
            let cell = 20.0;
            let i = floor(at.x / cell);
            var spots: array<vec2<f32>, 4>;
            for (var j = 0; j < 4; j++) {
                let px = (i + f32(j) - 1.0) * cell;
                let far = abs(px / w - 0.5) * 2.0;
                // Low in the middle, high to both sides, and never the same on two neighbours.
                let own = 0.72 + 0.28 * hash(vec2(i + f32(j), 3.0));
                spots[j] = vec2(px, h - 6.0 - h * 0.62 * clamp(flows(0.02 + 0.94 * far) * own * 1.15, 0.0, 1.0));
            }
            let near = select(spots[1], spots[2], at.x - i * cell > cell * 0.5);
            let y = mix(spots[1].y, spots[2].y, fract(at.x / cell));
            let done = select(0.42, 1.0, at.x < x * w);
            let v = at - near;
            let ring = length(v);
            // Below it the paper is hatched.
            let slant = abs(fract((at.x + at.y) / 9.0) - 0.5) * 6.36 - 0.5;
            c = over(c, a, edge(slant) * step(y, at.y) * 0.13 * k * done);
            c = over(c, a, edge(abs(v.x) - 0.5) * step(near.y + 3.5, at.y) * step(fract(at.y / 6.0), 0.55) * 0.3 * k * done);
            let line = min(reach(at, spots[0], spots[1]), min(reach(at, spots[1], spots[2]), reach(at, spots[2], spots[3])));
            c = over(c, a, edge(line - 0.75) * step(3.2, ring) * 0.62 * k * done);
            return over(c, b, edge(abs(ring - 3.0) - 0.7) * 0.8 * k * done);
        }
        case 16: {
            // The lattice of a card's back. Its diamonds light up with the music.
            let cell = 25.0;
            let z = vec2(at.x + at.y * 0.72, at.x - at.y * 0.72) / cell;
            let i = floor(z);
            let g = abs(fract(z) - 0.5) * 2.0;
            let mid = (i.x + i.y + 1.0) * 0.5 * cell;
            let n = hash(i);
            let slow = 0.5 + 0.5 * sin(t * (0.5 + n) + n * 40.0);
            let loud = heard(0.03 + 0.9 * abs(mid / w - 0.5)) * (0.55 + 0.45 * slow);
            let on = smoothstep(n * 0.6, n * 0.6 + 0.24, loud);
            let far = max(g.x, g.y);
            let ink = select(a, b, n > 0.72);
            let done = select(0.45, 1.0, mid < x * w);
            c = over(c, ink, edge((far - 0.76) * cell * 0.5) * on * 0.2 * k * done);
            return over(c, a, edge((0.94 - far) * cell * 0.5) * 0.09 * k);
        }
        case 15: {
            // What the engineers see: how fast this lap is, and the one before.
            for (var i = 0; i < 2; i++) {
                let two = i == 0;
                let g = 1.5;
                let y0 = lap(at.x - g, w, h, t, two);
                let y1 = lap(at.x + g, w, h, t, two);
                let y = (y0 + y1) * 0.5;
                let slope = (y1 - y0) / (2.0 * g);
                let d = abs(at.y - y) / sqrt(1.0 + slope * slope);
                let ink = select(a, b, two);
                let done = select(0.45, 1.0, at.x < x * w);
                let deep = clamp((at.y - y) / (h * 0.7), 0.0, 1.0);
                if (!two) { c = over(c, ink, step(y, at.y) * (1.0 - deep) * 0.16 * k * done); }
                c = over(c, ink, edge(d - select(0.9, 0.6, two)) * select(0.62, 0.3, two) * k * done);
            }
            return c;
        }
        case 14: {
            // Fine waves cut by a machine. Light runs over them from where the song is.
            let v = at - vec2(x * w, h * 0.5);
            let r = length(v);
            let b2 = atan2(v.y, v.x);
            let line = abs(fract((r + 3.0 * sin(b2 * 16.0 + t * 0.35)) / 9.0 - t * 0.12) - 0.5) * 9.0;
            let far = exp(-r / (w * 0.17));
            let lit_ = 0.45 + 0.55 * cos(2.0 * b2 + t * 0.2);
            let done = select(0.4, 1.0, at.x < x * w);
            c = over(c, a, far * (0.08 + 0.10 * low) * k);
            c = over(c, a, edge(line - 0.55) * done * (0.05 + 0.34 * far * (0.5 + 0.9 * low) * lit_) * k);
            // And a mark at the lower edge for every part of the song, as high as it is loud.
            let g = w / 120.0;
            let i = floor(at.x / g);
            let loud = heard(clamp(0.03 + 0.7 * abs((i + 0.5) / 60.0 - 1.0), 0.0, 1.0));
            let up = select(3.0, 5.0, i % 5.0 == 0.0) + 15.0 * loud;
            let mark = max(abs(at.x - (i + 0.5) * g) - 0.55, h - up - at.y);
            return over(c, select(b, a, (i + 0.5) * g < x * w), edge(mark) * 0.5 * k);
        }
        case 13: {
            // The light of a projector from the left, as far as the song has come. Dust floats in it.
            let v = at - vec2(-h * 0.35, h * 0.5);
            let spread = abs(v.y) / (h * 0.16 + v.x * 0.085);
            let beam = (1.0 - smoothstep(0.55, 1.05, spread)) * (0.72 + 0.28 * noise(t * 11.0, 2.0));
            let to = x * w;
            let far = 1.0 - smoothstep(to - h * 0.7, to + 6.0, at.x);
            let rays = 0.72 + 0.28 * fog(vec2(v.y / (h * 0.16 + v.x * 0.085) * 7.0, t * 0.7));
            c = over(c, a, beam * far * rays * (0.15 + 0.17 * low) * k);
            c = over(c, b, (1.0 - far) * 0.045 * k * (1.0 - abs(at.y / h * 2.0 - 1.0)));
            let on = beam * far * k;
            if (on < 0.004) { return c; }
            return over(c, a, (motes(at, 58.0, t) + motes(at + 71.0, 93.0, t * 0.7)) * on * 0.6);
        }
        default: {
            // Coloured in with two pencils, higher where it is louder.
            let g = 6.4;
            let p = at.x + (at.y - h) * 0.62 + (fog(at * 0.05) - 0.5) * 5.0;
            let i = floor(p / g);
            let odd = hash(vec2(i, 5.0));
            let loud = heard(clamp(0.03 + 0.6 * abs(at.x / w * 2.0 - 1.0), 0.0, 1.0));
            let top = h * (1.0 - (0.34 + 0.62 * loud) * (0.62 + 0.55 * odd));
            let near = 1.0 - smoothstep(x * w - 14.0, x * w + 14.0, at.x + (odd - 0.5) * 60.0);
            let stroke = abs(fract(p / g) - 0.5) * g - 1.7 - 0.9 * odd;
            let rough = 0.45 + 0.75 * fog(vec2(at.x * 0.9, at.y * 0.9));
            let there = clamp((at.y - top) / 16.0, 0.0, 1.0) * edge(stroke) * rough;
            return over(c, mix(b, a, near), there * mix(0.15, 0.30, near) * k);
        }
    }
}

// ---- waiting ----

/// How far outside of the line from `a` to `b`.
fn turned_out(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    return -turned(p, a, b) / length(b - a);
}

fn wait(face: i32, v: vec2<f32>, t: f32) -> f32 {
    let q = v - 12.0;
    let turned = atan2(q.x, -q.y) / (2.0 * PI);
    switch face {
        case 0: {
            // A key pattern is cut, one line after the other.
            var p = array<vec2<f32>, 7>(vec2(3.0, 21.0), vec2(3.0, 3.0), vec2(21.0, 3.0), vec2(21.0, 17.0),
                                        vec2(9.0, 17.0), vec2(9.0, 9.0), vec2(15.0, 9.0));
            let head = fract(t * 0.42) * 118.0;
            var gone = 0.0;
            var a = 0.0;
            for (var i = 0; i < 6; i++) {
                let l = length(p[i + 1] - p[i]);
                let dir = (p[i + 1] - p[i]) / l;
                let x = clamp(dot(v - p[i], dir), 0.0, l);
                let lit = clamp(head - gone - x, 0.0, 1.0) * clamp((gone + x + 46.0 - head) / 30.0, 0.0, 1.0);
                let m = (p[i] + p[i + 1]) * 0.5;
                let half = abs(dir) * l * 0.5 + 1.1;
                a = max(a, e(box(v - m, half, 0.0)) * (0.18 + 0.82 * lit));
                gone += l;
            }
            return a;
        }
        case 1: {
            let x = fract(t * 0.55);
            let start = 2.0 + 20.0 * pow(x, 2.6);
            let to = 2.0 + 20.0 * (1.0 - pow(1.0 - x, 2.6));
            let r = thin(0.5);
            return max(e(box(q, vec2(10.0, r), 0.0)) * 0.2,
                       e(box(v - vec2((start + to) * 0.5, 12.0), vec2((to - start) * 0.5, r), 0.0)));
        }
        case 2: {
            // One soft shape turns into the next.
            let i = floor(t * 1.5);
            let k = 1.0 - pow(1.0 - fract(t * 1.5), 4.0);
            let w = turned * 2.0 * PI + t * 1.2 + (i + k) * 1.05;
            let n = 3.0 + (i % 4.0) * 1.0;
            let m = 3.0 + ((i + 1.0) % 4.0) * 1.0;
            let r = 8.6 + mix(cos(w * n) * 5.0 / (n + 1.0), cos(w * m) * 5.0 / (m + 1.0), k);
            return e(length(q) - r);
        }
        case 3: {
            let x = vec2(sin(t * 2.4) * 4.2, cos(t * 2.4) * 1.2);
            let a = lens(length(q - x) - 6.0, v);
            let b = lens(length(q + x) - 6.0, v);
            return 1.0 - (1.0 - a * 0.9) * (1.0 - b * 0.9);
        }
        case 4: {
            // A paragraph is set, line by line.
            let i = clamp(floor(v.y / 5.4), 0.0, 3.0);
            let x = fract(t * 0.4) * 6.4 - i;
            let long = select(20.0, 12.0, i == 3.0);
            let to = 2.0 + long * ease(0.0, 1.0, x);
            let gone = 1.0 - ease(5.4, 6.2, fract(t * 0.4) * 6.4);
            let y = 3.9 + i * 5.4;
            let w = thin(0.65);
            let bar = max(max(2.0 - v.x, v.x - to), abs(v.y - y) - w);
            return max(e(max(max(2.0 - v.x, v.x - 2.0 - long), abs(v.y - y) - w)) * 0.16, e(bar) * gone);
        }
        case 5: {
            // A snake that goes round.
            let c = floor(v / 8.0);
            if (all(c == vec2(1.0))) { return 0.0; }
            var ring = array<f32, 9>(0.0, 1.0, 2.0, 7.0, 0.0, 3.0, 6.0, 5.0, 4.0);
            let i = ring[i32(clamp(c.x + c.y * 3.0, 0.0, 8.0))];
            let behind = (floor(t * 10.0) - i) % 8.0;
            let inside = all(abs(v - c * 8.0 - 4.0) < vec2(3.1));
            return select(0.0, max(1.0 - behind * 0.22, 0.14), inside);
        }
        case 6: {
            // A bang that jumps from picture to picture.
            let i = floor(t * 7.0);
            let w = (turned + hash(vec2(i, 3.0))) * 11.0;
            let half = PI / 11.0;
            let a = (fract(w) - 0.5) * 2.0 * half;
            let far = 11.6 - 3.4 * hash(vec2(floor(w) % 11.0, i));
            let o = vec2(abs(sin(a)), cos(a)) * length(q);
            let d = turned_out(o, vec2(0.0, far), vec2(sin(half), cos(half)) * 5.9);
            return max(e(d + 1.5) * 0.3, e(abs(d + 0.8) - 0.8));
        }
        case 7: {
            // One round stroke, again and again.
            let x = fract(t * 0.52);
            let head = 1.0 - pow(1.0 - min(x * 1.5, 1.0), 2.2);
            let w = fract(turned + 0.36);
            let press = 1.7 * (1.0 - 0.62 * w) * ease(0.0, 0.05, w);
            let d = abs(length(q) - 8.0 + sin(w * 5.0) * 0.5) - press + (fog(v * 0.9) - 0.5) * 1.3;
            let dry = ease(0.45, 0.95, w) * ease(0.42, 0.66, fog(vec2(length(q) * 3.4, w * 9.0)));
            let there = 1.0 - ease(head - 0.02, head + 0.01, w * 0.95);
            return e(d) * there * (1.0 - 0.8 * dry) * (1.0 - ease(0.78, 1.0, x));
        }
        case 8: {
            // The train runs round the circle line and waits at every stop.
            let i = t * 0.9;
            let head = (floor(i) + ease(0.0, 0.8, fract(i))) * 0.25;
            let r = length(q);
            // Along the line, measured from the middle of the train.
            let off = (fract(head - turned + 0.5) - 0.5) * 2.0 * PI * 9.0;
            let train = e(box(vec2(off, r - 9.0), vec2(4.2, 2.0), 1.3));
            let stop = min(length(vec2(abs(q.x) - 9.0, q.y)), length(vec2(q.x, abs(q.y) - 9.0)));
            let way = e(abs(r - 9.0) - 0.75) * 0.32 * (1.0 - e(stop - 1.9));
            return max(max(way, e(abs(stop - 1.8) - 0.6) * 0.75), train);
        }
        case 9: {
            // A planet on its way round a star.
            let head = fract(t * 0.42);
            let behind = fract(head - turned);
            let r = length(q);
            let at = vec2(sin(head * 2.0 * PI), -cos(head * 2.0 * PI)) * 9.2;
            let trail = e(abs(r - 9.2) - thin(0.45)) * (0.2 + 0.8 * pow(1.0 - behind, 3.0));
            let star = e(spark(q, vec2(5.4 + 0.7 * sin(t * 3.0)), 0.62));
            return max(max(trail, star), e(length(q - at) - 2.2));
        }
        case 11: {
            // A fan opens and folds up again, one ray after the other.
            let p = v - vec2(12.0, 17.8);
            let a = atan2(-p.y, p.x) / PI * 7.0;
            let i = floor(a);
            let x = fract(t * 0.55) * 2.0;
            let head = x * 8.5;
            let on = clamp(head - (6.0 - i), 0.0, 1.0) * (1.0 - clamp(head - 8.5 - (6.0 - i), 0.0, 1.0));
            let r = length(p);
            let long = select(9.8, 11.4, (i32(i) & 1) == 0);
            let ray = max((abs(fract(a) - 0.5) - 0.3) * PI / 7.0 * r, max(4.4 - r, r - long));
            let foot = max(r - 2.7, p.y);
            return max(e(max(ray, p.y)) * (0.16 + 0.84 * on), e(foot));
        }
        case 12: {
            // An hourglass. The sand runs, then it is turned over.
            let x = fract(t * 0.42);
            let run = min(x / 0.78, 1.0);
            let over_ = ease(0.8, 1.0, x);
            let p = turn(q, over_ * PI);
            let y = abs(p.y);
            let cap = box(vec2(p.x, y - 9.6), vec2(6.8, 1.0), 0.0);
            let half = 0.9 + 4.6 * ease(0.4, 6.4, y);
            let glass = max(abs(p.x) - half, y - 8.8);
            let wall = max(abs(glass + 0.35) - thin(0.5), y - 8.8);
            var sand = max(glass + 1.2, max(-7.4 + 7.0 * run - p.y, p.y));
            let foot = 8.2 - 5.6 * run + abs(p.x) * 0.5;
            sand = min(sand, max(glass + 1.2, foot - p.y));
            if (run < 1.0) { sand = min(sand, max(abs(p.x) - thin(0.4), max(-p.y - 0.5, p.y - 8.0))); }
            return max(max(e(cap), e(wall)), e(sand) * 0.8);
        }
        case 24: {
            // Somebody walks over a ridge again and again: only the last part of the way is seen.
            var p = array<vec2<f32>, 5>(vec2(1.5, 19.0), vec2(7.0, 11.0), vec2(10.0, 14.6), vec2(16.0, 4.0), vec2(22.5, 19.0));
            let head = fract(t * 0.62) * 62.0;
            var gone = 0.0;
            var out = 0.0;
            for (var i = 0; i < 4; i++) {
                let l = length(p[i + 1] - p[i]);
                let dir = (p[i + 1] - p[i]) / l;
                let x = clamp(dot(v - p[i], dir), 0.0, l);
                let on = smoothstep(head - 26.0, head, gone + x) * step(gone + x, head);
                out = max(out, e(length(v - p[i] - dir * x) - thin(1.15)) * (0.2 + 0.8 * on));
                gone += l;
            }
            return out;
        }
        case 23: {
            // A hand runs over five keys.
            var out = 0.0;
            for (var i = 0; i < 5; i++) {
                let a = fract(t * 0.8 - f32(i) * 0.13);
                let on = ease(0.0, 0.1, a) * (1.0 - ease(0.16, 0.5, a));
                let p = vec2(q.x - (f32(i) - 2.0) * 4.5, q.y + 1.0 - 2.4 * on);
                out = max(out, e(max(box(p + vec2(0.0, 2.0), vec2(1.85, 9.0), 1.0), -6.6 - p.y)) * (0.36 + 0.64 * on));
            }
            return out;
        }
        case 22: {
            // Three flaps that turn one after the other.
            var out = 0.0;
            for (var i = 0; i < 3; i++) {
                let x_ = q.x - (f32(i) - 1.0) * 7.2;
                let a = fract(t * 0.85 - f32(i) * 0.16);
                let f = clamp(a / 0.45, 0.0, 1.0);
                let c = cos(PI * f * f);
                out = max(out, e(box(vec2(x_, q.y), vec2(2.9, 7.6), 0.8)) * 0.34);
                let own = select(step(0.0, q.y), step(q.y, 0.0), c > 0.0);
                out = max(out, e(box(vec2(x_, q.y / max(abs(c), 0.06)), vec2(2.9, 7.6), 0.8) * max(abs(c), 0.06)) * own);
                out *= 1.0 - e(max(abs(q.y) - 0.35, abs(x_) - 3.4)) * 0.85;
            }
            return out;
        }
        case 21: {
            // Four balls on a rope, and a wave runs through below them.
            var out = 0.0;
            for (var i = 0; i < 4; i++) {
                let x_ = (f32(i) - 1.5) * 5.5;
                let y_ = 3.3 * sin(t * 4.2 - f32(i) * 1.05);
                out = max(out, e(length(q - vec2(x_, y_)) - 2.35) * select(1.0, 0.5, (i & 1) == 1));
            }
            let y = 3.3 * sin(t * 4.2 - (q.x / 5.5 + 1.5) * 1.05);
            return max(out, e(max(abs(q.y - y) - thin(0.4), abs(q.x) - 10.6)) * 0.5);
        }
        case 20: {
            // Four strips are put together to a frame, and taken away again in the same order.
            let r = 8.4;
            let go = fract(t * 0.42) * 8.0;
            var p = array<vec2<f32>, 5>(vec2(-r, -r), vec2(r, -r), vec2(r, r), vec2(-r, r), vec2(-r, -r));
            var out = e(box(q, vec2(3.2), 0.3)) * (0.35 + 0.65 * ease(3.4, 4.2, go) * (1.0 - ease(7.2, 8.0, go)));
            for (var i = 0; i < 4; i++) {
                let on = ease(0.0, 1.0, go - f32(i));
                let off = ease(0.0, 1.0, go - 4.0 - f32(i));
                if (on <= off) { continue; }
                let d = reach(q, mix(p[i], p[i + 1], off), mix(p[i], p[i + 1], on)) - 1.15;
                out = max(out, e(d));
            }
            return out;
        }
        case 19: {
            // Two drops go round each other, run together and part.
            let a = t * 2.6;
            let far = 4.4 + 3.0 * sin(t * 2.1);
            let o = vec2(cos(a), sin(a)) * far;
            return e(melt(length(q - o) - 3.5, length(q + o * 0.9) - 2.7, 6.5));
        }
        case 18: {
            // Sixteen squares, one after the other in the order of the dots, and out again.
            let i = floor((v - 12.0) / 4.6 + 2.0);
            if (min(i.x, i.y) < 0.0 || max(i.x, i.y) > 3.0) { return 0.0; }
            let m = (i - 1.5) * 4.6;
            let o = order(i * 2.0);
            let go = fract(t * 0.55) * 2.3;
            let on = ease(o, o + 0.16, go) - ease(o + 1.0, o + 1.16, go);
            return max(e(box(q - m, vec2(1.75), 0.0)) * on, e(box(q - m, vec2(0.6), 0.0)) * 0.45);
        }
        case 17: {
            // A compass draws a circle, and it is rubbed out again from its beginning.
            let r = length(q);
            let go = fract(t * 0.46);
            let head = ease(0.0, 0.72, go);
            let tail = ease(0.3, 1.0, go);
            let f = fract(turned + 1.0);
            let to = vec2(sin(head * 2.0 * PI), -cos(head * 2.0 * PI)) * 8.6;
            var a = e(abs(r - 8.6) - thin(0.3)) * 0.28;
            a = max(a, e(abs(r - 8.6) - thin(0.85)) * step(tail, f) * step(f, head));
            a = max(a, e(reach(q, vec2(0.0), to) - thin(0.42)) * 0.75);
            return max(a, max(e(r - 1.35), e(length(q - to) - 1.7)));
        }
        case 16: {
            // A card is turned over again and again, and shows another suit every time.
            let go = t * 0.95;
            let p = q / vec2(max(abs(cos(PI * go)), 0.06), 1.0);
            let slim = mix(max(abs(cos(PI * go)), 0.06), 1.0, 0.35);
            let line = abs(box(p, vec2(6.4, 9.0), 1.6)) * slim - thin(0.6);
            let n = i32(floor(go + 0.5)) % 4;
            return max(e(line), e(suit(p, n, 4.6) * slim));
        }
        case 15: {
            // The start: five lights come on one after the other, and then all go out.
            let i = clamp(floor(v.x / 4.8), 0.0, 4.0);
            let p = vec2(v.x - 4.8 * (i + 0.5), q.y);
            let now = fract(t * 0.42) * 7.4;
            let on = ease(i + 0.1, i + 0.3, now) * (1.0 - ease(5.9, 6.0, now));
            let r = length(p);
            return max(e(abs(r - 1.72) - thin(0.24)) * 0.45, e(r - 1.95) * on);
        }
        case 14: {
            // The balance of a watch swings to and fro, and its spring breathes with it.
            let swing = sin(t * 5.2);
            let g = turn(q, swing * 1.9);
            let r = length(q);
            var d = abs(r - 9.3) - thin(0.85);
            for (var i = 0; i < 3; i++) {
                let w = f32(i) * 2.0944;
                let to = vec2(sin(w), -cos(w));
                d = min(d, reach(g, vec2(0.0), to * 9.0) - thin(0.45));
                d = min(d, length(g - to * 10.5) - 0.95);
            }
            let w = atan2(g.y, g.x) / (2.0 * PI);
            let pitch = 1.75 + 0.16 * swing;
            let coil = max(abs(fract(r / pitch - w) - 0.5) * pitch - thin(0.22), max(r - 7.0, 1.6 - r));
            return max(max(e(d), e(coil) * 0.6), e(r - 1.5));
        }
        case 13: {
            // The clock before a film begins: a hand goes round, and leaves the field darker.
            let head = fract(t * 0.8);
            let r = length(q);
            let on = step(fract(turned), head);
            let field = e(r - 7.4) * mix(0.16, 0.5, on);
            let far = abs(fract(turned - head + 0.5) - 0.5) * 2.0 * PI * r;
            let hand = e(max(far - thin(0.6), r - 10.6));
            let ring = e(min(abs(r - 7.4), abs(r - 10.4)) - thin(0.45));
            let cross = e(max(min(abs(q.x), abs(q.y)) - thin(0.25), max(r - 11.6, 10.4 - r)));
            return max(max(field, hand), max(ring, cross * 0.7));
        }
        default: {
            // The pen goes round and round, as one does to make it write.
            let head = fract(t * 0.36) * 4.4;
            var a = 0.0;
            for (var i = 0; i < 3; i++) {
                let j = f32(i);
                let w = fract(turned) + j;
                let p = q - vec2(cos(j * 2.3), sin(j * 2.3)) * 0.9;
                let r = 7.9 + 0.55 * j - 0.5 + 0.8 * sin((turned + j * 0.3) * 2.0 * PI * 2.0 + j);
                let there = step(w, head) * (1.0 - ease(3.2, 4.4, head));
                a = max(a, e(abs(length(p) - r) - max(0.7, 0.6 / u)) * there);
            }
            return a;
        }
    }
}

// ---- the song that plays ----

fn sounds(face: i32, v: vec2<f32>, t: f32) -> f32 {
    let q = v - 12.0;
    let i = clamp(floor(v.x / 8.0), 0.0, 2.0);
    let loud = 0.22 + 0.78 * heard(0.06 + 0.26 * i);
    let x = v.x - 4.0 - i * 8.0;
    switch face {
        case 12: {
            // Three columns of lamps.
            let row = floor((21.0 - v.y) / 3.6);
            let y = 21.0 - v.y - row * 3.6;
            let on = step(row, floor(loud * 5.0)) * step(0.0, row) * step(row, 4.0);
            return e(max(abs(x) - 2.8, abs(y - 1.6) - 1.2)) * mix(0.14, 1.0, on) * step(0.0, row) * step(row, 4.0);
        }
        case 24: {
            // Three mountains side by side, as high as it is loud.
            let high = 4.5 + 13.5 * loud;
            let p = vec2(abs(x), 20.6 - v.y);
            let side = normalize(vec2(high, 3.9));
            return e(max(dot(vec2(p.x, p.y - high), side), -p.y));
        }
        case 23: {
            // Three black keys that go down as far as it is loud.
            let long = 6.5 + 12.5 * loud;
            let p = vec2(x, v.y - 2.6);
            return e(max(box(p - vec2(0.0, long * 0.5 - 2.0), vec2(2.7, long * 0.5 + 2.0), 1.3), -p.y));
        }
        case 22: {
            // Three stacks of flaps, and the upper one of each is just falling.
            let high = 2.0 + 16.0 * loud;
            let y = 21.0 - v.y;
            let row = floor(y / 3.4);
            let f = y - row * 3.4;
            let on = step(0.0, y) * step(y, high + 1.2);
            return e(max(abs(x) - 2.9, abs(f - 1.6) - 1.3)) * on * mix(1.0, 0.62, step(high - 2.6, row * 3.4));
        }
        case 21: {
            // Three waves, as high as it is loud.
            var d = 99.0;
            for (var j = 0; j < 3; j++) {
                let l = heard(0.05 + 0.27 * f32(j));
                let y = 6.0 + 6.0 * f32(j) + (0.5 + 2.7 * l) * sin(v.x * 0.78 - t * (3.2 - 0.5 * f32(j)) + f32(j) * 1.7);
                d = min(d, abs(v.y - y) * 0.8 - 1.0);
            }
            return e(max(d, abs(v.x - 12.0) - 9.6));
        }
        case 20: {
            // Three lamps, and their light reaches as far as it is loud.
            let bar_ = e(box(vec2(x, v.y - 3.2), vec2(2.5, 1.0), 0.4));
            let long = 3.0 + 14.5 * heard(0.06 + 0.28 * i);
            let y = v.y - 5.2;
            let cone = max(abs(x) - 1.3 - y * 0.14, max(-y, y - long));
            return max(bar_, e(cone) * (0.95 - 0.4 * clamp(y / long, 0.0, 1.0)));
        }
        case 19: {
            // Three drops rise out of one pool, as high as it is loud.
            var d = box(v - vec2(12.0, 21.0), vec2(8.6, 0.7), 0.7);
            for (var j = 0; j < 3; j++) {
                let l = heard(0.06 + 0.28 * f32(j));
                let x_ = 5.4 + 6.6 * f32(j);
                d = melt(d, reach(v, vec2(x_, 20.0), vec2(x_, 19.0 - 13.0 * l)) - 1.75, 4.0);
            }
            return e(d);
        }
        case 18: {
            // Four columns of squares, as many as the music is loud.
            let i = vec2(floor((v.x - 2.0) / 5.0), floor((21.6 - v.y) / 4.0));
            if (min(i.x, i.y) < 0.0 || i.x > 3.0 || i.y > 4.0) { return 0.0; }
            let m = vec2(4.5 + 5.0 * i.x, 19.6 - 4.0 * i.y);
            let on = step(i.y, 4.6 * heard(0.05 + 0.24 * i.x));
            return e(box(v - m, vec2(1.8, 1.45), 0.0)) * on;
        }
        case 17: {
            // Four measures that get as long as the music is loud.
            let j = clamp(floor(v.x / 6.0), 0.0, 3.0);
            let p = vec2(v.x - 3.0 - 6.0 * j, abs(q.y));
            let half = 2.4 + 7.4 * heard(0.05 + 0.24 * j);
            let line = max(abs(p.x) - thin(0.6), p.y - half);
            let stop = max(abs(p.y - half) - thin(0.6), abs(p.x) - 2.1);
            return max(e(line), e(stop));
        }
        case 16: {
            // Three cards in a hand, which are pulled up as loud as the music is.
            var a = 0.0;
            for (var j = 0; j < 3; j++) {
                let up = 3.4 * heard(0.06 + 0.26 * f32(j));
                let p = turn(v - vec2(12.0, 23.0), (f32(j) - 1.0) * 0.42) + vec2(0.0, 11.2 + up);
                let d = box(p, vec2(4.1, 5.9), 1.1);
                a = mix(a, max(e(abs(d + 0.5) - thin(0.55)), e(suit(p, 1 + 2 * (j % 2), 2.3))), e(d));
            }
            return a;
        }
        case 15: {
            // The flag waves as loud as the music is.
            let pole = reach(v, vec2(3.4, 3.2), vec2(5.6, 21.6)) - thin(0.75);
            let x = (v.x - 4.6) / 16.4;
            let w = sin(x * 5.4 - t * 7.0) * (0.5 + 2.4 * bass()) * clamp(x * 1.5, 0.0, 1.0);
            let y = v.y - 3.6 - w;
            let d = max(max(-x, x - 1.0) * 16.4, abs(y - 5.4) - 5.4);
            let cell = vec2(floor(x * 4.0), floor(y / 3.6));
            let dark = (i32(cell.x) + i32(cell.y)) % 2 == 0;
            return max(e(pole), e(d) * select(0.26, 1.0, dark));
        }
        case 14: {
            // A gauge whose hand swings with the sound.
            let p = v - vec2(12.0, 18.6);
            let r = length(p);
            let a = atan2(p.x, -p.y);
            let w = a / 0.36;
            let i = floor(w + 0.5);
            let tick = max(abs(w - i) * 0.36 * r - select(0.55, 0.85, i == 0.0), abs(r - 12.4) - 1.6);
            let to = -1.1 + 2.2 * clamp(bass() * 0.6 + heard(0.25) * 0.55, 0.0, 1.0);
            let hand = reach(p, vec2(0.0), vec2(sin(to), -cos(to)) * 13.2) - 0.75;
            return max(e(max(tick, abs(i) - 3.2)) * 0.62, e(min(hand, r - 2.1)));
        }
        case 13: {
            // A lamp and its light, which flickers with the sound.
            let lamp = box(v - vec2(4.6, 12.0), vec2(3.0, 3.5), 0.9);
            let lens = box(v - vec2(8.6, 12.0), vec2(1.1, 2.1), 0.0);
            var a = max(e(lamp), e(lens));
            let y = q.y / max(v.x - 6.6, 0.1) * 2.0;
            let j = clamp(floor(y * 2.5 + 2.5), 0.0, 4.0);
            let ray = max(abs(fract(y * 2.5) - 0.5) - 0.34, abs(y) - 1.0) * (v.x - 6.6) * 0.2;
            let to = 12.4 + 11.0 * heard(0.05 + 0.13 * j);
            return max(a, e(max(ray, max(11.2 - v.x, v.x - to))));
        }
        case 0: {
            // Three columns on a step.
            let top = 19.0 - 15.0 * loud;
            let shaft = max(abs(x) - 1.7, max(top - v.y, v.y - 19.0));
            let head = box(vec2(x, v.y - top), vec2(2.8, 0.9), 0.0);
            return e(min(min(shaft, head), box(v - vec2(12.0, 20.4), vec2(11.0, 1.0), 0.0)));
        }
        case 1: {
            let much = 0.6 + 7.5 * heard(0.15);
            let y = sin(v.x * 0.62 + t * 5.0) * much * sin(clamp(v.x - 1.5, 0.0, 21.0) / 21.0 * PI);
            let steep = length(vec2(1.0, 0.45 * much));
            return e(max(abs(q.y - y) / steep - thin(0.6), abs(q.x) - 10.5));
        }
        case 2: { return e(box(vec2(x, q.y), vec2(2.7, 2.7 + 7.6 * loud), 2.7)); }
        case 3: {
            let r = 3.2 + 2.6 * bass();
            let far = fract(t * 0.6);
            let ring = e(abs(length(q) - r - far * 6.0) - 0.7) * (1.0 - far) * 0.7;
            return max(ring, lens(length(q) - r, v));
        }
        case 4: {
            // Thick and thin next to each other.
            let j = clamp(floor(v.x / 6.0), 0.0, 3.0);
            let w = select(thin(0.45), 1.7, j % 2.0 == 0.0);
            let top = 20.0 - 16.0 * (0.25 + 0.75 * heard(0.05 + 0.2 * j));
            return e(max(abs(v.x - 3.0 - j * 6.0) - w, max(top - v.y, v.y - 20.0)));
        }
        case 5: {
            let j = clamp(floor(v.x / 6.0), 0.0, 3.0);
            let top = 21.0 - 18.0 * (0.2 + 0.8 * heard(0.05 + 0.2 * j));
            return select(0.0, 1.0, abs(v.x - 3.0 - j * 6.0) < 2.2 && v.y > top && v.y < 21.0);
        }
        case 6: {
            let much = 3.0 + 7.0 * heard(0.12);
            let w = abs(fract(v.x / 8.0 + floor(t * 7.0) * 0.5) * 2.0 - 1.0) * 2.0 - 1.0;
            return e(max(abs(q.y - w * much) / length(vec2(1.0, much * 0.5)) - 1.5, abs(q.x) - 10.5));
        }
        case 7: {
            // Drops of ink.
            let d = length(vec2(x, q.y)) - 1.6 - 1.9 * loud + (fog(v * 0.45 + i * 5.0) - 0.5) * 1.8;
            return e(d) * (0.8 + 0.2 * ease(-2.0, 0.0, d));
        }
        case 8: {
            // On every line the stop is where the sound is.
            let y = 20.0 - 16.0 * loud;
            let stop = length(vec2(x, v.y - y));
            return max(e(box(vec2(x, q.y), vec2(0.95, 10.5), 0.95)), e(stop - 3.0)) * (1.0 - e(stop - 1.35));
        }
        case 9: {
            let at = vec2(sin(t * 1.7), -cos(t * 1.7)) * 9.4;
            let star = spark(q, vec2(5.6 + 5.0 * bass()), 0.62);
            return max(e(star), e(length(q - at) - 1.6) * 0.85);
        }
        case 11: {
            // Five rays of the sun, as long as they are loud.
            let p = v - vec2(12.0, 17.6);
            let a = atan2(-p.y, p.x) / PI * 5.0;
            let j = clamp(floor(a), 0.0, 4.0);
            let r = length(p);
            let long = 5.6 + 5.8 * heard(0.05 + 0.13 * j);
            let ray = max((abs(fract(a) - 0.5) - 0.3) * PI / 5.0 * r, max(4.2 - r, r - long));
            return max(e(max(ray, p.y)), e(max(r - 2.6, p.y)));
        }
        default: {
            // One line of the pen, up and down as loud as it is.
            var d = 99.0;
            var old = vec2(-10.6, 0.0);
            for (var j = 1; j <= 8; j++) {
                let w = f32(j);
                let up = select(-1.0, 1.0, j % 2 == 0);
                let much = 1.6 + 8.0 * heard(0.04 + 0.07 * abs(w - 4.0)) * (1.0 - 0.14 * abs(w - 4.0));
                let next = select(vec2(-10.6 + w * 2.65, up * much), vec2(10.6, 0.0), j == 8);
                d = min(d, reach(q, old, next));
                old = next;
            }
            return e(d - max(0.85, 0.7 / u));
        }
    }
}

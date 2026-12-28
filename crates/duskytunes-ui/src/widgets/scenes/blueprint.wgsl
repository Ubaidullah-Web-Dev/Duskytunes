// Blueprint: everything is drawn with one pen on blue paper, and measured.

const ROUNDS_ITSELF = -1;

fn draw(kind: i32, at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    switch kind {
        case 0: { return tapped(at); }
        case 1: { return hearted(at, size); }
        case 2: { return open(at, size); }
        case 4: { return paper(at); }
        case 5: { return draft(at, size); }
        case 6: { return edges(at); }
        case 7: { return dim(at, size); }
        case 8: { return rule(at, size); }
        case 9: { return caliper(at, size); }
        case 10: { return hub(at); }
        case 11: { return section(at, size); }
        case 12: { return round_(at, size); }
        case 14: { return contact_(at, size); }
        default: { return crossed(at, size); }
    }
}

/// How dark a line of this width is at this distance. It never gets thinner than a pixel.
fn pen(d: f32, wide: f32) -> f32 {
    return edge(abs(d) - max(wide, 1.0 / s.a.y) * 0.5);
}
/// How far around the middle this is, clockwise from the top, from 0 to 1.
fn around(p: vec2<f32>) -> f32 {
    return fract(atan2(p.x, -p.y) / (2.0 * PI));
}
/// Long, gap, short, gap: the line through the middle of round things.
fn dashes(x: f32) -> f32 {
    let t = fract(x / 22.0) * 22.0;
    return step(t, 12.0) + step(15.0, t) * step(t, 18.0);
}
/// The head of an arrow whose tip is at zero. `x` runs back along its line, `y` across.
fn arrow(x: f32, y: f32) -> f32 {
    return max(max(-x, x - 11.0), (abs(y) - x * 0.32) * 0.95);
}
/// A line with a head at both ends and room for a word in its middle. It grows from there.
fn measure(x: f32, y: f32, half: f32, gap: f32, k: f32) -> f32 {
    let far = max(half * k, gap + 1.0);
    let line = pen(y, 1.3) * step(gap, abs(x)) * step(abs(x), far - 1.0);
    return max(line, edge(arrow(far - abs(x), y))) * smoothstep(0.0, 0.15, k);
}

/// Paper with a fine and a coarse grid, and a few fibres. p: the two cells. ink: paper, line.
fn paper(at: vec2<f32>) -> vec4<f32> {
    let fine = min(abs(fract(at.x / s.p.x + 0.5) - 0.5), abs(fract(at.y / s.p.x + 0.5) - 0.5)) * s.p.x;
    let wide = min(abs(fract(at.x / s.p.y + 0.5) - 0.5), abs(fract(at.y / s.p.y + 0.5) - 0.5)) * s.p.y;
    let cloud = noise(at.x / 210.0, floor(at.y / 160.0)) - 0.5;
    var c = s.ink[0];
    c = vec4(c.rgb * (1.0 + 0.012 * cloud + 0.018 * (hash(floor(at * 0.7)) - 0.5)), c.a);
    c = over(c, s.ink[1], pen(fine, 1.0) * 0.45);
    return over(c, s.ink[1], pen(wide, 1.0));
}

// --- The instruments, in a square of 200 -----------------------------------------------------------

/// What was drawn so far, how large a unit is, and how far the pen is.
var<private> A: f32;
var<private> U: f32;
var<private> K: f32;

/// One stroke. `f`: where on it this is, `from_` and `to`: when it is drawn.
fn stroke(d: f32, wide: f32, begins: f32, ends: f32, f: f32) {
    let k = clamp((K - begins) / (ends - begins), 0.0, 1.0);
    if (k <= 0.0 || f > k) { return; }
    A = max(A, edge(abs(d) * U - max(wide * U * 0.5, 0.55)));
}
fn ring(p: vec2<f32>, r: f32, wide: f32, a: f32, b: f32) {
    stroke(length(p) - r, wide, a, b, around(p));
}
fn rect(p: vec2<f32>, half: vec2<f32>, r: f32, wide: f32, a: f32, b: f32) {
    stroke(box(p, half, r), wide, a, b, around(p));
}
fn line(p: vec2<f32>, u: vec2<f32>, v: vec2<f32>, wide: f32, a: f32, b: f32) {
    let e = v - u;
    stroke(reach(p, u, v), wide, a, b, clamp(dot(p - u, e) / dot(e, e), 0.0, 1.0));
}
/// The lines through the middle.
fn cross_(p: vec2<f32>, r: f32) {
    let k = clamp((K - 0.05) / 0.4, 0.0, 1.0) * r;
    let x = pen(p.y * U, 1.0) * step(abs(p.x), k) * dashes(p.x * U + 6.0);
    let y = pen(p.x * U, 1.0) * step(abs(p.y), k) * dashes(p.y * U + 6.0);
    A = max(A, max(x, y) * 0.6);
}

/// p: which one, how far it is drawn, how far its moving parts have turned (seconds), how loud.
/// ink: line.
fn draft(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    U = min(size.x, size.y) / 200.0;
    A = 0.0;
    K = s.p.y;
    let p = (at - size * 0.5) / U + 100.0;
    let t = s.p.z;
    let loud = s.p.w;
    switch i32(s.p.x) {
        // A record player.
        case 0: {
            let m = p - vec2(84.0, 100.0);
            rect(p - vec2(100.0, 100.0), vec2(82.0, 64.0), 8.0, 2.0, 0.0, 0.35);
            ring(m, 50.0, 2.0, 0.2, 0.55);
            ring(m, 42.0, 1.0, 0.3, 0.65);
            ring(m, 34.0, 1.0, 0.35, 0.7);
            ring(m, 17.0, 2.0, 0.4, 0.75);
            ring(m, 3.0, 2.0, 0.5, 0.8);
            cross_(m, 62.0);
            // A scratch and the print on its label show that it goes round.
            let q = turn(m, t * 3.49);
            line(q, vec2(0.0, -8.0), vec2(0.0, -13.0), 2.4, 0.7, 0.9);
            line(q, vec2(24.0, 0.0), vec2(31.0, 0.0), 1.4, 0.7, 0.9);
            line(q, vec2(-38.0, 0.0), vec2(-46.0, 0.0), 1.4, 0.7, 0.9);
            // The arm lies on the edge, and moves inwards while it plays.
            let a = turn(p - vec2(158.0, 58.0), 0.16 * smoothstep(0.0, 0.8, t) + 0.05 * sin(t * 0.4));
            ring(a, 10.0, 2.0, 0.5, 0.75);
            line(a, vec2(0.0), vec2(0.0, 54.0), 3.0, 0.6, 0.85);
            line(a, vec2(0.0, 54.0), vec2(-24.0, 70.0), 3.0, 0.8, 1.0);
            rect(p - vec2(158.0, 148.0), vec2(12.0, 5.0), 2.0, 1.5, 0.75, 1.0);
        }
        // A loudspeaker. Its cones move with the sound.
        case 1: {
            let push = loud * 3.4;
            rect(p - vec2(100.0, 101.0), vec2(48.0, 83.0), 6.0, 2.0, 0.0, 0.35);
            ring(p - vec2(100.0, 64.0), 22.0, 2.0, 0.2, 0.5);
            ring(p - vec2(100.0, 64.0), 8.0 + push * 0.4, 2.0, 0.35, 0.65);
            ring(p - vec2(100.0, 132.0), 36.0, 2.0, 0.3, 0.7);
            ring(p - vec2(100.0, 132.0), 28.0 + push, 1.0, 0.4, 0.8);
            ring(p - vec2(100.0, 132.0), 11.0 + push, 2.0, 0.5, 0.85);
            cross_(p - vec2(100.0, 132.0), 46.0);
            cross_(p - vec2(100.0, 64.0), 30.0);
            for (var i = 0; i < 4; i++) {
                let c = vec2(select(60.0, 140.0, i % 2 == 1), select(26.0, 176.0, i > 1));
                ring(p - c, 2.6, 1.4, 0.7, 1.0);
            }
        }
        // Headphones, with waves inside while they play.
        case 2: {
            let m = p - vec2(100.0, 104.0);
            let up = step(p.y, 104.0);
            if (up > 0.5) {
                let f = fract(around(m) + 0.25) * 2.0;
                stroke(length(m) - 66.0, 2.0, 0.0, 0.4, f);
                stroke(length(m) - 56.0, 1.4, 0.1, 0.5, f);
            }
            for (var i = 0; i < 2; i++) {
                let x = select(-1.0, 1.0, i == 1);
                rect(m - vec2(63.0 * x, 25.0), vec2(13.0, 29.0), 10.0, 2.0, 0.35, 0.75);
                rect(m - vec2(46.0 * x, 25.0), vec2(6.0, 23.0), 5.0, 1.4, 0.5, 0.9);
                let q = m - vec2(38.0 * x, 25.0);
                for (var j = 0; j < 3; j++) {
                    let r = 9.0 + 7.0 * fract(t * 0.8 + f32(j) / 3.0) * 3.0;
                    let on = step(q.x * x, -abs(q.y) * 0.9) * min(loud * 4.0, 1.0) * (1.0 - smoothstep(12.0, 30.0, r));
                    A = max(A, pen((length(q) - r) * U, 1.2) * on);
                }
            }
            cross_(m, 78.0);
        }
        // A microphone.
        case 3: {
            let m = p - vec2(100.0, 59.0);
            rect(m, vec2(28.0, 43.0), 28.0, 2.0, 0.0, 0.4);
            for (var i = 0; i < 6; i++) {
                let y = -25.0 + 11.0 * f32(i);
                let w = sqrt(max(784.0 - pow(max(abs(y) - 15.0, 0.0), 2.0), 0.0)) - 1.0;
                line(m, vec2(-w, y), vec2(w, y), 1.0, 0.3 + 0.05 * f32(i), 0.5 + 0.06 * f32(i));
            }
            let c = p - vec2(100.0, 82.0);
            if (c.y > 0.0) { stroke(length(c) - 46.0, 2.0, 0.45, 0.8, 1.0 - fract(around(c) - 0.25) * 2.0); }
            line(p, vec2(100.0, 128.0), vec2(100.0, 166.0), 3.0, 0.7, 0.9);
            line(p, vec2(66.0, 168.0), vec2(134.0, 168.0), 3.0, 0.8, 1.0);
            cross_(p - vec2(100.0, 82.0), 60.0);
            for (var j = 0; j < 3; j++) {
                let r = 40.0 + 44.0 * fract(t * 0.5 + f32(j) / 3.0);
                let on = step(abs(m.y), abs(m.x) * 0.5) * min(loud * 4.0, 1.0) * (1.0 - smoothstep(50.0, 84.0, r));
                A = max(A, pen((length(m) - r) * U, 1.2) * on);
            }
        }
        // A cassette. Its reels turn.
        case 4: {
            rect(p - vec2(100.0, 100.0), vec2(84.0, 54.0), 10.0, 2.0, 0.0, 0.35);
            rect(p - vec2(100.0, 88.0), vec2(68.0, 28.0), 4.0, 1.4, 0.2, 0.55);
            rect(p - vec2(100.0, 88.0), vec2(16.0, 10.0), 2.0, 1.2, 0.4, 0.7);
            for (var i = 0; i < 2; i++) {
                let m = p - vec2(select(66.0, 134.0, i == 1), 88.0);
                ring(m, 15.0, 2.0, 0.4, 0.8);
                ring(m, 6.0, 1.4, 0.5, 0.85);
                cross_(m, 24.0);
                let q = turn(m, t * 2.1);
                let a = (around(q) * 6.0 - floor(around(q) * 6.0 + 0.5)) / 6.0 * 2.0 * PI;
                let v = vec2(sin(a), cos(a)) * length(q);
                line(v, vec2(0.0, 6.0), vec2(0.0, 10.0), 2.2, 0.7, 0.95);
            }
            line(p, vec2(52.0, 154.0), vec2(62.0, 128.0), 2.0, 0.6, 0.75);
            line(p, vec2(62.0, 128.0), vec2(138.0, 128.0), 2.0, 0.7, 0.9);
            line(p, vec2(138.0, 128.0), vec2(148.0, 154.0), 2.0, 0.85, 1.0);
        }
        // A guitar. Its strings swing.
        case 5: {
            let m = turn(p - vec2(89.0, 110.0), 0.5);
            let low = length(m - vec2(0.0, 38.0)) - 40.0;
            let high = length(m - vec2(0.0, -14.0)) - 27.0;
            let h = clamp(0.5 + 0.5 * (high - low) / 12.0, 0.0, 1.0);
            let shape = mix(high, low, h) - 12.0 * h * (1.0 - h);
            stroke(shape, 2.0, 0.0, 0.5, around(m - vec2(0.0, 18.0)));
            ring(m - vec2(0.0, 18.0), 12.0, 2.0, 0.3, 0.6);
            line(m, vec2(-13.0, 50.0), vec2(13.0, 50.0), 2.4, 0.5, 0.7);
            let neck = m - vec2(0.0, -57.0);
            if (shape > 0.0) { rect(neck, vec2(6.0, 40.0), 1.5, 1.8, 0.4, 0.75); }
            rect(m - vec2(0.0, -106.0), vec2(9.5, 11.0), 3.0, 1.8, 0.6, 0.85);
            for (var i = 0; i < 6; i++) {
                let y = -92.0 + 10.0 * f32(i);
                line(m, vec2(-6.0, y), vec2(6.0, y), 1.0, 0.6, 0.8);
            }
            let swing = sin(PI * clamp((m.y + 96.0) / 146.0, 0.0, 1.0)) * sin(t * 40.0) * 1.7 * min(loud * 3.0, 1.0);
            for (var i = -1; i < 2; i++) {
                let x = f32(i) * 3.2 + swing * (1.0 - 0.3 * f32(i));
                line(m, vec2(x, -96.0), vec2(x, 50.0), 0.9, 0.7, 1.0);
            }
        }
        // A radio, with its hand on the way across the dial.
        case 6: {
            rect(p - vec2(100.0, 108.0), vec2(84.0, 52.0), 8.0, 2.0, 0.0, 0.35);
            line(p, vec2(140.0, 56.0), vec2(168.0, 18.0), 2.0, 0.3, 0.5);
            ring(p - vec2(58.0, 112.0), 29.0, 2.0, 0.2, 0.6);
            ring(p - vec2(58.0, 112.0), 20.0 + loud * 3.0, 1.0, 0.35, 0.7);
            ring(p - vec2(58.0, 112.0), 6.0 + loud * 2.0, 1.4, 0.45, 0.8);
            cross_(p - vec2(58.0, 112.0), 36.0);
            rect(p - vec2(136.0, 88.0), vec2(36.0, 14.0), 3.0, 1.4, 0.4, 0.7);
            for (var i = 0; i < 8; i++) {
                let x = 107.0 + 8.3 * f32(i);
                line(p, vec2(x, 98.0), vec2(x, select(93.0, 89.0, i % 2 == 0)), 1.0, 0.6, 0.8);
            }
            let x = 136.0 + 27.0 * sin(t * 0.9 + 0.5);
            line(p, vec2(x, 77.0), vec2(x, 99.0), 2.2, 0.7, 0.9);
            let k = turn(p - vec2(118.0, 134.0), 0.8 * sin(t * 0.9));
            ring(k, 11.0, 2.0, 0.6, 0.85);
            line(k, vec2(0.0, -3.0), vec2(0.0, -10.0), 1.8, 0.8, 1.0);
            ring(p - vec2(154.0, 134.0), 11.0, 2.0, 0.65, 0.9);
        }
        // A metronome.
        default: {
            line(p, vec2(78.0, 24.0), vec2(122.0, 24.0), 2.0, 0.0, 0.15);
            line(p, vec2(122.0, 24.0), vec2(152.0, 164.0), 2.0, 0.1, 0.35);
            line(p, vec2(152.0, 164.0), vec2(48.0, 164.0), 2.0, 0.3, 0.5);
            line(p, vec2(48.0, 164.0), vec2(78.0, 24.0), 2.0, 0.45, 0.65);
            line(p, vec2(55.0, 132.0), vec2(145.0, 132.0), 1.4, 0.5, 0.7);
            rect(p - vec2(100.0, 172.0), vec2(62.0, 8.0), 2.0, 2.0, 0.5, 0.8);
            for (var i = 0; i < 7; i++) {
                let y = 50.0 + 11.0 * f32(i);
                line(p, vec2(95.0, y), vec2(105.0, y), 1.0, 0.6, 0.8);
            }
            let a = turn(p - vec2(100.0, 132.0), 0.42 * sin(t * 4.2));
            line(a, vec2(0.0), vec2(0.0, -100.0), 2.4, 0.65, 0.9);
            line(a, vec2(-8.0, -74.0), vec2(8.0, -74.0), 2.0, 0.8, 0.9);
            line(a, vec2(8.0, -74.0), vec2(5.0, -60.0), 2.0, 0.85, 0.93);
            line(a, vec2(5.0, -60.0), vec2(-5.0, -60.0), 2.0, 0.9, 0.96);
            line(a, vec2(-5.0, -60.0), vec2(-8.0, -74.0), 2.0, 0.93, 1.0);
            ring(p - vec2(100.0, 132.0), 4.0, 2.0, 0.7, 0.9);
        }
    }
    return vec4(s.ink[0].rgb, s.ink[0].a * A);
}

// --- What is measured -------------------------------------------------------------------------------

/// The edge around a picture, the lines that lead away from its corners, and its two measures below
/// and beside it. p: where the picture is. q: how far it is drawn, the room for both words, and how
/// far the measures are away (0 leaves them out). ink: line, the thin ones.
fn edges(at: vec2<f32>) -> vec4<f32> {
    let half = s.p.zw * 0.5;
    let p = at - s.p.xy - half;
    let k = s.q.x;
    let k1 = clamp(k / 0.55, 0.0, 1.0);
    let k2 = clamp((k - 0.35) / 0.35, 0.0, 1.0);
    let k3 = clamp((k - 0.55) / 0.45, 0.0, 1.0);
    let away = s.q.w;
    let outer = box(p, half + min(8.0, half.x * 0.05 + 2.0), 0.0);
    var c = over(vec4(0.0), s.ink[0], pen(outer, 2.0) * step(around(p), k1));
    // Straight on from every corner.
    let q = abs(p) - half;
    let gap = min(14.0, half.x * 0.07 + 4.0);
    let far = gap + 30.0 * k2;
    let more = select(far, (away + 7.0) * k2, away > 0.0);
    let low = select(far, more, p.y > 0.0);
    let side = select(far, more, p.x > 0.0);
    let x = pen(q.x, 1.0) * step(gap, q.y) * step(q.y, low);
    let y = pen(q.y, 1.0) * step(gap, q.x) * step(q.x, side);
    c = over(c, s.ink[1], max(x, y) * step(0.001, k2));
    if (away <= 0.0) { return c; }
    c = over(c, s.ink[0], measure(p.x, p.y - half.y - away, half.x, s.q.y, k3));
    return over(c, s.ink[0], measure(p.y, p.x - half.x - away, half.y, s.q.z, k3));
}

/// One measure across. p: the room for its word, how far it is drawn, upright. ink: line.
fn dim(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    var p = at - size * 0.5;
    var half = size.x * 0.5;
    if (s.p.z > 0.5) { p = p.yx; half = size.y * 0.5; }
    let stop = pen(abs(p.x) - half + 0.7, 1.3) * step(abs(p.y), 7.0) * step(0.98, s.p.y);
    let a = max(measure(p.x, p.y, half - 1.0, s.p.x, s.p.y), stop);
    return vec4(s.ink[0].rgb, s.ink[0].a * a);
}

/// The time of the song on a ruler. p: how far it is, its minutes, how strong the pointer is there
/// and where. q: how low the line is, how long the longest mark, how thick the line, the room at both
/// ends. ink: line, done, marker, what is behind it.
fn rule(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let wide = size.x - 2.0 * s.q.w;
    let now = s.q.w + wide * s.p.x;
    let y = at.y - s.q.x;
    let inside = step(s.q.w - 0.8, at.x) * step(at.x, size.x - s.q.w + 0.8);
    let one = wide / max(s.p.y * 60.0, 1.0);
    // As many marks as there is room for.
    var unit = 60.0;
    var all = array<f32, 5>(30.0, 15.0, 10.0, 5.0, 1.0);
    for (var i = 0; i < 5; i++) { if (one * all[i] >= 5.0) { unit = all[i]; } }
    let t = (at.x - s.q.w) / one;
    let n = round(t / unit) * unit;
    let whole = abs(n / 60.0 - round(n / 60.0)) < 0.001;
    let half = abs(n / 30.0 - round(n / 30.0)) < 0.001;
    let long = s.q.y * select(select(0.4, 0.68, half), 1.0, whole);
    // Those around the pointer get longer.
    let near = s.p.z * exp(-pow((at.x - s.p.w) / 26.0, 2.0));
    let marks = pen((t - n) * one, select(1.0, 1.8, whole)) * step(0.0, y) * step(y, long * (1.0 + 0.5 * near)) * step(n, s.p.y * 60.0 + 0.01);
    let done = step(at.x, now);
    var c = over(vec4(0.0), mix(s.ink[0], s.ink[1], done), marks * inside);
    c = over(c, s.ink[0], pen(y, 1.5) * inside);
    c = over(c, s.ink[1], edge(max(abs(y) - s.q.z * 0.5, at.x - now)) * inside);
    // Where a click would lead to.
    let f = clamp(s.q.y / 18.0, 0.42, 1.15);
    if (s.p.z > 0.01 && abs(s.p.w - now) > 14.0) {
        c = over(c, s.ink[2], pen(marker(vec2(at.x - s.p.w, y) / f) * f, 1.2) * s.p.z * 0.8);
    }
    let up = 1.0 + 0.16 * s.p.z;
    let m = marker(vec2(at.x - now, y) / (f * up)) * f * up;
    c = over(c, s.ink[3], edge(m - 1.8));
    return over(c, s.ink[2], edge(m));
}
/// A pointer that stands on its tip.
fn marker(p: vec2<f32>) -> f32 {
    let x = abs(p.x);
    let top = box(p - vec2(0.0, -17.5), vec2(8.5, 5.5), 1.5);
    let tip = max((x - (2.0 - p.y) * 0.62) * 0.85, -12.5 - p.y);
    return min(top, max(tip, x - 8.5));
}

/// A caliper: what is set lies between its jaws. p: where the way begins and ends, where it is, how
/// much it is touched. q: upright, where it starts from (below 0: at the beginning). ink: done, line,
/// ground, handle.
fn caliper(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    var p = at;
    var mid = size.y * 0.5;
    if (s.q.x > 0.5) { p = vec2(size.y - at.y, at.x); mid = size.x * 0.5; }
    let y = p.y - mid;
    let lo = s.p.x;
    let hi = s.p.y;
    let x = s.p.z;
    let inside = step(lo - 0.7, p.x) * step(p.x, hi + 0.7);
    var c = over(vec4(0.0), s.ink[1], pen(y, 1.2) * inside);
    // Ten parts, with longer marks at the ends and in the middle.
    let n = select(10.0, 20.0, hi - lo > 220.0);
    let i = round(clamp((p.x - lo) / (hi - lo), 0.0, 1.0) * n);
    let long = select(3.0, 5.5, i % (n * 0.5) == 0.0);
    c = over(c, s.ink[1], pen(p.x - lo - (hi - lo) * i / n, 1.0) * step(abs(y), long));
    var rest = lo;
    if (s.q.y >= 0.0) { rest = mix(lo, hi, s.q.y); }
    let a = min(rest, x);
    let b = max(rest, x);
    c = over(c, s.ink[0], edge(max(abs(y) - 1.4, abs(p.x - (a + b) * 0.5) - (b - a) * 0.5)));
    // The fixed jaw, and the one that is pushed.
    c = over(c, s.ink[0], pen(p.x - rest, 1.6) * step(abs(y), 7.0) * step(1.0, b - a));
    let k = s.p.w;
    let half = vec2(4.6 + 0.8 * k, 7.0 + 1.0 * k);
    let d = box(vec2(p.x - x, y), half, 1.0);
    c = over(c, s.ink[2], edge(d - 1.5));
    c = over(c, mix(s.ink[2], s.ink[0], 0.9 * k), edge(d));
    c = over(c, s.ink[3], pen(d + 0.6, 1.4));
    return over(c, mix(s.ink[3], s.ink[2], k), pen(p.x - x, 1.2) * step(abs(y), half.y + 4.0 * (1.0 - k)));
}

/// The moods around the listener. p: where the middle is, how far it reaches, how many. q: which is
/// touched, how much, how far it is drawn, the angle of the first. ink: line, thin, touched, ground.
fn hub(at: vec2<f32>) -> vec4<f32> {
    let p = at - s.p.xy;
    let r = s.p.z;
    let k = s.q.z;
    let far = length(p);
    let turn_ = around(p);
    var c = over(vec4(0.0), s.ink[0], pen(far - r * 0.36, 2.0) * step(turn_, k * 1.6));
    let dash = step(fract(turn_ * floor(r * 0.7 * 2.0 * PI / 13.0)), 0.62);
    let dots = step(fract(turn_ * floor(r * 2.0 * PI / 8.0)), 0.38);
    c = over(c, s.ink[1], pen(far - r * 0.7, 1.0) * dash * step(turn_, k * 1.3));
    c = over(c, s.ink[1], pen(far - r, 1.0) * dots * step(turn_, k * 1.1));
    let m = r * 1.14;
    let x = pen(p.y, 1.0) * step(abs(p.x), m) * dashes(p.x + 6.0);
    let y = pen(p.x, 1.0) * step(abs(p.y), m) * dashes(p.y + 6.0);
    c = over(c, s.ink[1], max(x, y) * step(r * 0.36, far) * 0.8);
    for (var i = 0; i < i32(s.p.w); i++) {
        let a = s.q.w + f32(i) / s.p.w * 2.0 * PI;
        let way = vec2(cos(a), sin(a));
        let go = clamp(k * 1.8 - 0.5 - 0.3 * f32(i) / s.p.w, 0.0, 1.0);
        if (go <= 0.0) { continue; }
        let hot = select(0.0, s.q.y, i == i32(s.q.x));
        let ink = mix(s.ink[0], s.ink[2], hot);
        let end = way * r * mix(0.36, 1.0, go);
        let side = select(-1.0, 1.0, way.x > -0.1);
        c = over(c, ink, pen(reach(p, way * r * 0.36, end), 1.4 + hot));
        if (go >= 1.0) { c = over(c, ink, pen(reach(p, end, end + vec2(30.0 * side, 0.0)), 1.4 + hot)); }
        c = over(c, s.ink[3], edge(length(p - end) - 5.0));
        c = over(c, ink, max(pen(length(p - end) - 5.0, 1.8), edge(length(p - end) - 5.0 * hot)));
    }
    return c;
}

/// A cut surface: slanted lines, which are drawn from one corner to the other. p: how far they are
/// apart, how far they are drawn, how thick. ink: ground, lines.
fn section(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let along = (at.x + at.y) / (size.x + size.y);
    let on = edge((along - s.p.y) * (size.x + size.y) * 0.7);
    let d = (abs(fract((at.x - at.y) / s.p.x) - 0.5)) * s.p.x * 0.7071;
    let c = over(s.ink[0], s.ink[1], pen(d, s.p.z));
    return vec4(c.rgb, c.a * on);
}

/// A circle with the lines through its middle. p: how large it is, how far it is drawn. ink: line,
/// thin.
fn round_(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let p = at - size * 0.5;
    let r = s.p.x;
    var c = over(vec4(0.0), s.ink[0], pen(length(p) - r, 2.0) * step(around(p), s.p.y));
    let k = clamp(s.p.y * 2.0 - 1.0, 0.0, 1.0);
    let q = abs(p);
    let x = pen(p.y, 1.0) * step(r + 4.0, q.x) * step(q.x, r + 4.0 + 12.0 * k);
    let y = pen(p.x, 1.0) * step(r + 4.0, q.y) * step(q.y, r + 4.0 + 12.0 * k);
    return over(c, s.ink[1], max(x, y) * step(0.001, k));
}

/// A box whose lines run on a little after every corner. p: how far it is from the edge, how far the
/// lines run on, how far it is drawn, how thick. ink: line, ground.
fn crossed(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let half = size * 0.5 - s.p.x;
    let p = abs(at - size * 0.5);
    let k = s.p.z;
    let on = k * (half + s.p.y);
    var c = over(vec4(0.0), s.ink[1], edge(max(p.x - half.x, p.y - half.y)) * k);
    let x = pen(p.y - half.y, s.p.w) * step(p.x, on.x);
    let y = pen(p.x - half.x, s.p.w) * step(p.y, on.y);
    return over(c, s.ink[0], max(x, y));
}

/// A switch as on a circuit diagram. p: how far it is closed, how near the pointer is, held. ink:
/// line, closed, ground.
fn contact_(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let k = s.p.x;
    let y = size.y * mix(0.66, 0.5, k);
    let a = vec2(16.0, y);
    let b = vec2(size.x - 16.0, y);
    let ink = mix(s.ink[0], s.ink[1], k);
    let p = at - size * 0.5;
    let frame = max(abs(p.x) - size.x * 0.5, abs(p.y) - size.y * 0.5) + 0.7;
    var c = over(vec4(0.0), mix(vec4(s.ink[2].rgb, s.ink[2].a * 0.6), s.ink[1], 0.16 * k), edge(frame));
    c = over(c, ink, pen(frame, 1.2) * (0.5 + 0.3 * s.p.y + 0.2 * k));
    let thick = 1.7 + 0.5 * s.p.z;
    let wire = pen(at.y - y, thick) * max(step(at.x, a.x - 2.6), step(b.x + 2.6, at.x));
    c = over(c, ink, wire * step(1.0, at.x) * step(at.x, size.x - 1.0));
    // The lever closes, and springs a little as it lands.
    let w = -(1.0 - k) * (0.52 - 0.1 * s.p.y - 0.08 * s.p.z);
    let to = a + vec2(cos(w), sin(w)) * (b.x - a.x + 1.5);
    c = over(c, ink, edge(reach(at, a, to) - thick * 0.5 - 0.15));
    for (var i = 0; i < 2; i++) {
        let d = length(at - select(a, b, i == 1)) - 2.8;
        c = over(c, vec4(s.ink[2].rgb, 1.0), edge(d));
        c = over(c, ink, max(pen(d, 1.5), edge(d) * k));
    }
    return c;
}

// --- What answers -----------------------------------------------------------------------------------

/// A compass is set down and draws a circle.
fn tapped(at: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let v = at - s.p.zw;
    let k = 1.0 - pow(1.0 - min(t / 0.6, 1.0), 2.0);
    let gone = 1.0 - smoothstep(0.6, 1.0, t);
    let r = 23.0;
    let f = around(v);
    var c = over(vec4(0.0), s.ink[0], pen(length(v) - r, 1.6) * step(f, k) * gone);
    let mid = max(pen(v.x, 1.0) * step(abs(v.y), 6.0), pen(v.y, 1.0) * step(abs(v.x), 6.0));
    c = over(c, s.ink[1], mid * gone * smoothstep(0.0, 0.08, t));
    // Its leg, while it draws.
    let a = k * 2.0 * PI;
    let end = vec2(sin(a), -cos(a)) * r;
    let leg = pen(reach(v, vec2(0.0), end), 1.0) * (1.0 - smoothstep(0.55, 0.7, t));
    return over(c, s.ink[1], leg * 0.8);
}

/// The circles a heart is made of are drawn, then its line, and it is shaded in.
fn hearted(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let u = s.p.z / 24.0;
    let up = s.p.w > 0.5;
    let v = at - size * 0.5;
    let line = heart(v, u);
    let full = body(v, u, 1.0);
    if (!up) {
        // Rubbed out from one side to the other.
        let k = smoothstep(0.0, 0.5, t);
        let left = step(k * 26.0 - 13.0, (v.x - v.y) / u);
        let c = over(vec4(0.0), s.ink[1], pen(line, 1.5 * u));
        return over(c, s.ink[0], edge(full) * left);
    }
    let first = clamp(t / 0.35, 0.0, 1.0);
    let gone = 1.0 - smoothstep(0.62, 0.95, t);
    var c = vec4(0.0);
    for (var i = 0; i < 2; i++) {
        let m = v - vec2(select(-4.9, 4.9, i == 1), -3.4) * u;
        c = over(c, s.ink[2], pen(length(m) - 5.1 * u, 1.0) * step(around(m), first) * gone * 0.8);
    }
    let axis = pen(v.x, 1.0) * step(abs(v.y), 17.0 * u * first) * dashes(v.y + 6.0);
    c = over(c, s.ink[2], axis * gone * 0.8);
    c = over(c, s.ink[1], pen(line, 1.5 * u) * (1.0 - smoothstep(0.7, 0.8, t)));
    c = over(c, s.ink[0], pen(line, 1.6 * u) * step(around(v), clamp((t - 0.2) / 0.35, 0.0, 1.0)));
    let k = clamp((t - 0.42) / 0.33, 0.0, 1.0);
    let sweep = step((v.x - v.y) / u, k * 28.0 - 14.0);
    let hatch = pen((abs(fract((v.x + v.y) / (2.6 * u)) - 0.5)) * 2.6 * u, 1.1 * u);
    let solid = smoothstep(0.68, 0.86, t);
    return over(c, s.ink[0], edge(full) * sweep * max(hatch, solid));
}

/// The old sheet is taken away square by square, each with a pen along its edge.
fn open(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let one = 100.0;
    let i = floor(at / one);
    let v = at - i * one;
    let n = size / one;
    let late = (i.x / n.x + i.y / n.y) * 0.5 * 0.7 + 0.3 * hash(i);
    let k = clamp((t - late * 0.6) / 0.4, 0.0, 1.0);
    let e = k * k * (3.0 - 2.0 * k);
    if (e >= 1.0) { return vec4(0.0); }
    let side = select(v.x, v.y, hash(i + 7.0) > 0.5);
    var c = s.ink[0];
    let fine = min(abs(fract(at.x / 20.0 + 0.5) - 0.5), abs(fract(at.y / 20.0 + 0.5) - 0.5)) * 20.0;
    c = over(c, s.ink[1], pen(fine, 1.0) * 0.1);
    c = over(c, s.ink[1], pen(min(min(v.x, one - v.x), min(v.y, one - v.y)), 1.0) * (0.2 + 0.8 * smoothstep(0.0, 0.1, k)));
    c = vec4(c.rgb, c.a * step(e * one, side));
    return over(c, s.ink[1], pen(side - e * one, 1.8) * step(0.001, k));
}

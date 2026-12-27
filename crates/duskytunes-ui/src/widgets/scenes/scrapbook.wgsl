// Scrapbook: squared paper, polaroids, tape, torn notes, cassettes, and everything drawn by pen.

const ROUNDS_ITSELF = -1;
/// Room around a sheet for its shadow and for the corners that turn.
const ROOM = 32.0;

fn draw(kind: i32, at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    switch kind {
        case 0: { return tapped(at); }
        case 1: { return hearted(at, size); }
        case 2: { return leaf(at, size); }
        case 4: { return squared(at, size); }
        case 5: { return snap(at, size); }
        case 6: { return note(at, size); }
        case 7: { return tape_alone(at, size); }
        case 8: { return cassette(at, size); }
        case 9: { return drawn(at, size); }
        case 10: { return scribble_rail(at, size); }
        case 11: { return marker(at, size); }
        case 12: { return pencil(at, size); }
        case 13: { return flick(at, size); }
        case 14: { return film(at, size); }
        default: { return hatched(at, size); }
    }
}

fn wob(x: f32, row: f32) -> f32 {
    return noise(x, row) * 2.0 - 1.0;
}
fn grain(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x),
               mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), u.x), u.y);
}
/// A drawing that lives is drawn again a few times a second, never quite the same.
fn again() -> f32 {
    return floor(s.a.z * 5.0) % 4.0;
}
fn shade(c: vec4<f32>, k: f32) -> vec4<f32> {
    return vec4(mix(c.rgb, vec3(step(0.0, k)), abs(k)), c.a);
}

// ---- paper ----

/// p: how far it is moved (x, y), how strong, how far down it fades in. ink: lines, specks.
fn squared(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let v = at + s.p.xy;
    let g = 40.0;
    let q = abs(fract(v / g) - 0.5) * g;
    let px = 1.0 / s.a.y;
    let near = g * 0.5 - max(q.x, q.y);
    let faded = 0.75 + 0.5 * grain(v * 0.02);
    var c = vec4(s.ink[0].rgb, 0.0);
    c = over(c, s.ink[0], clamp((max(px, 1.0) * 0.5 - near) / px + 0.5, 0.0, 1.0) * faded);
    // Small fibres in the paper.
    let i = floor(v / 26.0);
    let h = hash(i + 7.0);
    let w = (fract(v / 26.0) - vec2(0.2 + 0.6 * hash(i + 11.0), 0.2 + 0.6 * hash(i + 17.0))) * 26.0;
    let f = turn(w, h * 6.3);
    let hair = box(f, vec2(0.8 + 3.0 * h * h, 0.35), 0.0);
    c = over(c, s.ink[1], edge(hair) * step(0.55, h) * h);
    let down = select(1.0, clamp(at.y / max(s.p.w, 1.0), 0.0, 1.0), s.p.w > 0.0);
    c.a *= s.p.z * down;
    return c;
}

/// Soft below, darker close to the sheet. `up`: how far it is lifted.
fn shadow(q: vec2<f32>, half: vec2<f32>, up: f32) -> f32 {
    let far = 13.0 + 11.0 * up;
    let d = box(q - vec2(0.0, 4.0 + 6.0 * up), half - 3.0, 3.0);
    let k = clamp(1.0 - d / far, 0.0, 1.0);
    let close = clamp(1.0 - box(q - vec2(0.0, 1.0), half, 1.0) / 2.5, 0.0, 1.0);
    return k * k * k * 0.6 + close * 0.22;
}

/// A strip of paper tape around the middle `q`. `r`: half its size.
fn tape(q: vec2<f32>, r: vec2<f32>, c: vec4<f32>, seed: f32) -> vec4<f32> {
    // Both ends are cut in small teeth.
    let teeth = abs(fract(q.y / 6.0 + seed * 0.37) - 0.5) * 3.4;
    let d = max(abs(q.x) + teeth - r.x, abs(q.y) - r.y);
    let k = edge(d);
    if (k <= 0.0) { return vec4(c.rgb, 0.0); }
    let fibre = grain(vec2(q.x * 0.11 + seed * 9.0, q.y * 1.3)) * 0.5 + grain(q * 0.4 + seed) * 0.5;
    let ends = smoothstep(0.55, 1.0, abs(q.x) / r.x);
    var o = shade(c, 0.10 * (fibre - 0.4) + 0.22 * ends);
    o.a = c.a * (0.80 + 0.12 * fibre) * k;
    return o;
}
fn tape_alone(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let q = turn(at - size * 0.5, s.p.x);
    let r = vec2(s.p.z, s.p.w) * 0.5;
    let under = clamp(1.0 - box(q - vec2(0.0, 1.0), r, 1.0) / 3.0, 0.0, 1.0);
    let c = vec4(s.ink[1].rgb, s.ink[1].a * under * under * 0.5);
    let t = tape(q, r, s.ink[0], s.p.y);
    return over(c, vec4(t.rgb, 1.0), t.a);
}

/// p: turned by, width and height of the card, how far it is lifted.
/// q: how wide the tape is, how wide the white is around the picture, how wide and how high that is.
/// ink: paper, shadow, tape, the film before there is a picture.
fn snap(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let q = turn(at - size * 0.5, s.p.x);
    let half = s.p.yz * 0.5;
    var c = vec4(s.ink[1].rgb, s.ink[1].a * shadow(q, half, s.p.w));
    let d = box(q, half, 2.0);
    let k = edge(d);
    if (k > 0.0) {
        let soft = (grain(q * 0.7) - 0.5) * 0.02 + (0.5 - (q.y + half.y) / s.p.z) * 0.035;
        c = over(c, shade(vec4(s.ink[0].rgb, 1.0), soft), k * s.ink[0].a);
        // The edge catches the light above and loses it below.
        c = over(c, vec4(0.0, 0.0, 0.0, 0.16), edge(abs(d + 0.5) - 0.5) * smoothstep(-0.6, 1.0, q.y / half.y));
        let up = vec2(0.0, -half.y + s.q.y + s.q.w * 0.5);
        let pic = box(q - up, vec2(s.q.z, s.q.w) * 0.5, 0.5);
        c = over(c, shade(s.ink[3], 0.10 * (grain(q * 0.02 + 3.0) - 0.3)), edge(pic));
        c = over(c, vec4(0.0, 0.0, 0.0, 0.22), edge(abs(pic - 0.5) - 0.5));
    }
    if (s.q.x > 0.0) {
        let tall = clamp(s.q.x * 0.3, 14.0, 34.0);
        let v = turn(q + vec2(0.0, half.y - tall * 0.02), 0.05 - s.p.x * 1.4);
        let t = tape(v, vec2(s.q.x, tall) * 0.5, s.ink[2], s.p.x * 13.0 + s.p.y);
        c = over(c, vec4(t.rgb, 1.0), t.a);
    }
    return c;
}

/// p: turned by, seed, how many strips of tape, how it is torn (0 not, 1 below, 2 also above,
/// 3 out of a spiral pad). q: how far apart its lines are, where they start, lifted, margin.
/// ink: paper, shadow, tape, the other tape, lines.
fn note(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let q = turn(at - size * 0.5, s.p.x);
    let half = size * 0.5 - ROOM;
    let seed = s.p.y;
    let torn = i32(s.p.w);
    // A torn edge lies a little higher than the sheet ends.
    let low = select(0.0, 3.0, torn == 1 || torn == 2);
    var c = vec4(s.ink[1].rgb, s.ink[1].a * shadow(q + vec2(0.0, low), half - vec2(0.0, low), s.q.z));
    var d = max(abs(q.x + wob(q.y * 0.03, seed) * 0.7) - half.x, abs(q.y) - half.y);
    var white = 0.0;
    if (torn == 1 || torn == 2) {
        let bite = 5.0 * noise(q.x * 0.085, seed) + 3.4 * noise(q.x * 0.32, seed + 3.0);
        let below = q.y - half.y + bite;
        d = max(d, below);
        white = clamp(1.0 + (below + 2.6 * noise(q.x * 0.5, seed + 9.0)) / 1.6, 0.0, 1.0);
    }
    if (torn == 2) {
        let bite = 4.0 * noise(q.x * 0.1, seed + 5.0) + 3.0 * noise(q.x * 0.36, seed + 6.0);
        let high = -half.y - q.y + bite;
        d = max(d, high);
        white = max(white, clamp(1.0 + (high + 2.0) / 1.6, 0.0, 1.0));
    }
    if (torn == 3) {
        // Holes along the upper edge, some of them torn open.
        let i = round(q.x / 22.0);
        let hole = vec2(q.x - i * 22.0, q.y + half.y - 10.0);
        d = max(d, 3.6 - length(hole));
        if (hash(vec2(i, seed)) > 0.62) { d = max(d, -max(abs(hole.x) - 1.3, hole.y)); }
    }
    let k = edge(d);
    if (k > 0.0) {
        let paper = shade(vec4(s.ink[0].rgb, 1.0), (grain(q * 0.6 + seed) - 0.5) * 0.02);
        c = over(c, paper, k * s.ink[0].a);
        c = over(c, shade(s.ink[0], 0.5), k * white * 0.8);
        let v = q + half;
        if (s.q.x > 0.0 && v.y > s.q.y - 2.0) {
            let line = abs(fract((v.y - s.q.y) / s.q.x + 0.5) - 0.5) * s.q.x;
            c = over(c, s.ink[4], edge(line - 0.5) * k);
        }
        if (s.q.w > 0.0) {
            c = over(c, vec4(s.ink[2].rgb, 0.75), edge(abs(v.x - s.q.w) - 0.6) * k);
        }
    }
    let many = i32(s.p.z);
    for (var i = 0; i < many; i++) {
        let side = f32(i) * 2.0 - 1.0;
        let w = min(half.x * 0.5, 58.0);
        var mid = vec2(0.0, -half.y + 1.0);
        var lean = 0.05 - hash(vec2(seed, 4.0)) * 0.1;
        if (many == 2) {
            mid = vec2(side * (half.x - w * 0.62), -half.y + 5.0);
            lean = side * 0.42;
        }
        let ink = select(s.ink[2], s.ink[3], i == 1);
        let t = tape(turn(q - mid, lean), vec2(w, 13.0), ink, seed + f32(i) * 3.0);
        c = over(c, vec4(t.rgb, 1.0), t.a);
    }
    return c;
}

/// p: turned by, how far the tape is wound (0..1), lifted. ink: shell, label, the dark of the window.
fn cassette(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let q = turn(at - size * 0.5, s.p.x);
    let half = size * 0.5 - ROOM;
    let u = half.x / 100.0;
    let shell = s.ink[0];
    let dark = s.ink[2];
    var c = vec4(s.ink[3].rgb, s.ink[3].a * shadow(q, half, s.p.z));
    let d = box(q, half, 6.0 * u);
    c = over(c, shade(shell, 0.08 - 0.13 * (q.y / half.y * 0.5 + 0.5)), edge(d));
    c = over(c, shade(shell, 0.35), edge(abs(d + 1.1) - 0.6) * smoothstep(0.4, -1.0, q.y / half.y));
    c = over(c, shade(shell, -0.35), edge(abs(d + 0.5) - 0.5) * smoothstep(-0.2, 1.0, q.y / half.y) * 0.7);
    // Screws in the corners.
    let far = abs(q) - half + 6.5 * u;
    let screw = length(far) - 2.3 * u;
    c = over(c, shade(shell, -0.3), edge(screw));
    c = over(c, shade(shell, 0.25), edge(max(length(far) - 1.7 * u, abs(far.x - far.y) - 0.35 * u)));
    // The label.
    let mid = q - vec2(0.0, -0.18 * half.y);
    let sheet = box(mid, vec2(87.0 * u, half.y * 0.67), 3.0 * u);
    c = over(c, shade(s.ink[1], (grain(q * 0.7) - 0.5) * 0.02), edge(sheet));
    let low = mid.y / (half.y * 0.67);
    let band = step(0.06, low);
    c = over(c, vec4(shell.rgb, 0.42), edge(sheet) * band);
    c = over(c, vec4(shell.rgb, 0.85), edge(sheet) * step(0.06, low) * step(low, 0.10));
    // The window with both reels.
    let w = q - vec2(0.0, 0.12 * half.y);
    let pane = box(w, vec2(62.0, 15.5) * u, 15.0 * u);
    c = over(c, dark, edge(pane));
    let wound = s.p.y;
    for (var i = 0; i < 2; i++) {
        let side = f32(i) * 2.0 - 1.0;
        let v = w - vec2(side * 42.0 * u, 0.0);
        let r = length(v);
        let full = mix(12.5, 40.0, select(wound, 1.0 - wound, i == 0)) * u;
        c = over(c, shade(dark, 0.16), edge(max(r - full, pane + 1.2 * u)));
        let a = turn(v, s.a.z * 1.7 + side);
        let wheel = r - 11.0 * u;
        c = over(c, s.ink[1], edge(wheel));
        c = over(c, dark, edge(r - 6.6 * u));
        // Six teeth look inwards.
        let w6 = (fract(atan2(a.y, a.x) / (2.0 * PI) * 6.0) - 0.5) * PI / 3.0;
        let tooth = box(vec2(cos(w6), sin(w6)) * r - vec2(6.2 * u, 0.0), vec2(2.4, 1.15) * u, 0.3 * u);
        c = over(c, s.ink[1], edge(tooth));
    }
    let glass = clamp((w.x * 0.8 + w.y + 26.0 * u) / (30.0 * u), 0.0, 1.0);
    c = over(c, vec4(1.0, 1.0, 1.0, 0.11), edge(pane + 1.0) * glass * step(w.x * 0.8 + w.y, 4.0 * u));
    // The thicker part below, with its holes.
    let y = (q.y - half.y * 0.62) / (half.y * 0.38);
    let foot = max(abs(q.x) - (56.0 + 7.0 * y) * u, -y * half.y * 0.38);
    let part = max(foot, d);
    c = over(c, vec4(0.0, 0.0, 0.0, 0.17), edge(part));
    let h = vec2(abs(q.x), q.y - half.y * 0.84);
    let holes = min(length(h - vec2(36.0 * u, 0.0)) - 3.2 * u, length(h - vec2(16.0 * u, 1.5 * u)) - 2.2 * u);
    c = over(c, vec4(0.0, 0.0, 0.0, 0.45), edge(holes));
    return c;
}

// ---- by pen ----

fn corner_of(i: i32) -> vec2<f32> {
    let a = f32(i) * 2.0 * PI * 0.4 - PI * 0.5;
    return vec2(cos(a), sin(a) + 0.08);
}
/// Where the pen is after `t` of the way, between -1 and 1.
fn way(which: i32, t: f32) -> vec2<f32> {
    switch which {
        // Around something, a little more than once.
        case 0: {
            let a = -2.3 + t * 2.0 * PI * 1.13;
            return vec2(cos(a), sin(a)) * (0.93 + 0.07 * t);
        }
        // Under something, there and back.
        case 1: {
            if (t < 0.6) { return vec2(-1.0 + t / 0.6 * 2.0, 0.1 - 0.5 * t); }
            let k = (t - 0.6) / 0.4;
            return vec2(1.0 - k * 1.25, -0.2 + 0.85 * k);
        }
        case 2: {
            let k = clamp(t, 0.0, 0.9999) * 5.0;
            let i = i32(k);
            return mix(corner_of(i), corner_of(i + 1), fract(k));
        }
        case 3: {
            let a = (t * 1.04 + 0.5) * 2.0 * PI;
            let x = sin(a);
            return vec2(x * x * x, -(13.0 * cos(a) - 5.0 * cos(2.0 * a) - 2.0 * cos(3.0 * a) - cos(4.0 * a)) / 15.5 - 0.1);
        }
        // An arrow, its head in one go.
        case 4: {
            if (t < 0.6) {
                let k = t / 0.6;
                return vec2(-1.0 + 1.95 * k, 0.55 * sin(k * PI) * (1.0 - k * 0.6) - 0.15);
            }
            if (t < 0.8) { return mix(vec2(0.5, -0.72), vec2(0.95, -0.15), (t - 0.6) / 0.2); }
            return mix(vec2(0.95, -0.15), vec2(0.42, 0.42), (t - 0.8) / 0.2);
        }
        case 5: {
            if (t < 0.32) { return mix(vec2(-0.85, 0.05), vec2(-0.25, 0.8), t / 0.32); }
            return mix(vec2(-0.25, 0.8), vec2(0.95, -0.9), (t - 0.32) / 0.68);
        }
        // A box that ends past its first corner.
        case 6: {
            let k = t * 4.12;
            if (k < 1.0) { return vec2(-1.0 + 2.0 * k, -0.97); }
            if (k < 2.0) { return vec2(0.98, -1.0 + 2.0 * (k - 1.0)); }
            if (k < 3.0) { return vec2(1.0 - 2.0 * (k - 2.0), 0.97); }
            return vec2(-0.97, 1.0 - 2.0 * (k - 3.0));
        }
        // Up and down.
        case 7: {
            let k = t * s.q.y;
            return vec2(-1.0 + 2.0 * t, (abs(fract(k) - 0.5) * 4.0 - 1.0) * (0.7 + 0.3 * hash(vec2(floor(k * 2.0), 3.0))));
        }
        case 8: {
            if (t < 0.5) { return mix(vec2(-0.8, -0.85), vec2(0.85, 0.8), t * 2.0); }
            return mix(vec2(0.8, -0.8), vec2(-0.85, 0.85), t * 2.0 - 1.0);
        }
        // Loops, one into the next.
        case 9: {
            let a = t * s.q.y * 2.0 * PI;
            return vec2(-0.92 + 1.84 * t - sin(a) * 1.05 / s.q.y, cos(a) * 0.8);
        }
        // A curly line that points down to something.
        default: {
            let a = t * 2.6 * PI;
            return vec2(-0.8 + 1.5 * t + 0.3 * sin(a) * (1.0 - t), -0.9 + 1.7 * t - 0.35 * sin(a * 0.9) * (1.0 - t));
        }
    }
}
fn lifts(which: i32, a: f32, b: f32) -> bool {
    if (which == 8) { return a < 0.5 && b > 0.5; }
    if (which == 4) { return a < 0.6 && b > 0.6; }
    return false;
}
/// How far a place is from the line of the pen, in pixels.
fn line_to(q: vec2<f32>, which: i32, half: vec2<f32>, seed: f32, shake: f32, until: f32, steps: i32) -> f32 {
    var d = 1.0e5;
    var old = vec2(0.0);
    let n = f32(steps);
    for (var i = 0; i <= steps; i++) {
        var t = f32(i) / n;
        let before = (f32(i) - 1.0) / n;
        if (before >= until) { break; }
        t = min(t, until);
        let p = way(which, t) * half + vec2(wob(t * 7.0, seed), wob(t * 7.0, seed + 5.0)) * shake;
        if (i > 0 && !lifts(which, before, t + 0.0001)) { d = min(d, reach(q, old, p)); }
        old = p;
    }
    return d;
}
/// p: which shape, how much of it is drawn, how thick the pen is, seed.
/// q: how many strokes (1 or 2), how many turns, how unsteady, turned by. ink: the pen, a filling.
fn drawn(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let which = i32(s.p.x);
    let thick = s.p.z;
    let q = turn(at - size * 0.5, s.q.w);
    let half = size * 0.5 - thick - 2.0 - s.q.z;
    let seed = s.p.w + again() * 11.0;
    var c = vec4(s.ink[0].rgb, 0.0);
    var steps = 26;
    if (which == 7 || which == 9) { steps = i32(min(s.q.y * select(2.0, 14.0, which == 9), 96.0)); }
    if (which == 6) { steps = 25; }
    if (which == 2) { steps = 20; }
    if (s.ink[1].a > 0.0) {
        // Coloured in with a broad pen, not quite inside the lines.
        let v = q - vec2(1.5, 1.0);
        var d = 1.0e5;
        if (which == 2) { d = star(v / half.y, 0.98) * half.y; }
        if (which == 0) { d = (length(v / half) - 0.95) * min(half.x, half.y); }
        if (which == 6) { d = box(v, half * 0.97, 1.0); }
        let hatch = abs(fract((v.x + v.y * 0.55) / 5.0 + wob(v.y * 0.05, seed) * 0.12) - 0.5) * 5.0;
        c = over(c, s.ink[1], edge(d + wob(v.x * 0.2, seed) * 0.8) * (0.86 + 0.14 * edge(hatch - 1.6)));
    }
    let two = s.q.x > 1.5;
    let first = select(s.p.y, min(s.p.y * 2.0, 1.0), two);
    let press = thick * (0.42 + 0.14 * noise(q.x * 0.11 + q.y * 0.07, seed));
    var d = line_to(q, which, half, seed, s.q.z, first, steps) - press;
    if (two && s.p.y > 0.5) {
        d = min(d, line_to(q, which, half * 0.985, seed + 17.0, s.q.z, s.p.y * 2.0 - 1.0, steps) - press * 0.9);
    }
    // Ink runs a little into the paper.
    let dry = 0.9 + 0.1 * grain(at * 1.7);
    return over(c, s.ink[0], edge(d) * dry);
}

/// A star with five points that reach `r` far.
fn star(p: vec2<f32>, r: f32) -> f32 {
    let a = vec2(0.809016994, -0.587785252);
    let b = vec2(-0.809016994, -0.587785252);
    var q = vec2(abs(p.x), -p.y);
    q -= 2.0 * max(dot(a, q), 0.0) * a;
    q -= 2.0 * max(dot(b, q), 0.0) * b;
    q = vec2(abs(q.x), q.y - r);
    let e = vec2(0.587785252, 0.809016994) * 0.42 - vec2(0.0, 1.0);
    let e2 = vec2(-e.x, e.y);
    let v = vec2(0.42 * 0.587785252, 0.42 * 0.809016994 - 1.0) * r;
    let h = clamp(dot(q, v) / dot(v, v), 0.0, 1.0);
    return length(q - v * h) * sign(q.y * v.x - q.x * v.y) + e2.x * 0.0;
}

/// The song: scribbled as far as it has come, one thin pencil line after that, a star in between.
/// p: where the star is, how near the pointer is, whether it plays, how high.
/// ink: pen, pencil, outline of the star, star.
fn scribble_rail(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let x = s.p.x;
    let mid = size.y * 0.5;
    let high = s.p.w;
    let v = vec2(at.x, at.y - mid);
    var c = vec4(s.ink[1].rgb, 0.0);
    let soft = 0.72 + 0.28 * grain(at * 1.3);
    let lead = abs(v.y - wob(at.x * 0.011, 4.0) * 1.3) - 0.8;
    let r = high * (1.0 + 0.16 * s.p.y);
    c = over(c, s.ink[1], edge(max(lead, max(x + r - at.x, at.x - size.x + 3.0))) * soft);
    // Up and down, never twice the same.
    let pitch = 5.2;
    let i = floor(at.x / pitch);
    var d = 1.0e5;
    for (var j = -1; j <= 1; j++) {
        let a = i + f32(j);
        if (a < 0.0 || a * pitch > x) { continue; }
        d = min(d, reach(v, peak(a, pitch, high), peak(a + 1.0, pitch, high)));
    }
    d = max(d - 1.35, at.x - x);
    c = over(c, s.ink[0], edge(d) * (0.9 + 0.1 * grain(at * 1.9)));
    let q = turn(v - vec2(x, 0.0), -0.12 + x * 0.011);
    let far = star(q + vec2(wob(q.y * 0.3, 2.0), wob(q.x * 0.3, 3.0)) * 0.5, r);
    c = over(c, s.ink[2], edge(far - 1.5));
    return over(c, s.ink[3], edge(far));
}
fn peak(i: f32, pitch: f32, high: f32) -> vec2<f32> {
    let up = select(-1.0, 1.0, i32(i) % 2 == 0);
    let loud = mix(0.3, 0.42 + 0.3 * heard(fract(i * 0.137)), s.p.z);
    return vec2(i * pitch + wob(i * 3.7, 8.0) * 1.2, up * high * loud * (0.7 + 0.6 * hash(vec2(i, 2.0))));
}

/// A stroke of a text marker. p: how much of it is drawn, seed, how rough its ends are.
fn marker(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let seed = s.p.y;
    let to = 2.0 + (size.x - 4.0) * s.p.x;
    let slant = (at.y / size.y - 0.5) * 7.0;
    let y = at.y + wob(at.x * 0.012, seed) * 1.6;
    let side = max(2.5 + wob(at.x * 0.05, seed + 2.0) * 0.8 - y, y - size.y + 2.5 + wob(at.x * 0.04, seed + 4.0));
    let bite = wob(at.y * 0.5, seed + 6.0) * s.p.z;
    let d = max(side, max(2.0 + bite - at.x - slant, at.x - to - slant * 0.6 - bite + 3.0));
    // Two strokes over each other, and both ends are wetter.
    let lap = smoothstep(-0.6, 0.6, (y / size.y - 0.52) * size.y * 0.5) * smoothstep(0.6, -0.6, (y / size.y - 0.6) * size.y * 0.5);
    let ends = smoothstep(9.0, 0.0, at.x) + smoothstep(9.0, 0.0, to - at.x);
    let streak = grain(vec2(at.x * 0.02, at.y * 0.9 + seed)) - 0.5;
    var c = s.ink[0];
    c.a = clamp(c.a * (0.92 + 0.16 * lap + 0.1 * ends + 0.12 * streak), 0.0, 1.0) * edge(d);
    return c;
}

/// Its point is at p.xy. p.z: how it leans. p.w: its size. ink: lacquer, wood, lead, metal, rubber.
fn pencil(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let u = s.p.w;
    // From here on x runs along the pencil, from its point.
    let q = turn(at - s.p.xy, s.p.z) / u;
    let w = 0.55;
    var c = vec4(s.ink[5].rgb, 0.0);
    let g = q - vec2(0.25, 0.42);
    let dim = clamp(1.0 - max(box(g - vec2(4.3, 0.0), vec2(4.1, w), 0.3), -g.x) / 0.7, 0.0, 1.0);
    c.a = dim * dim * 0.22 * s.ink[5].a;
    let cone = max(abs(q.y) - q.x * (w / 1.7), q.x - 1.75);
    let scallop = 1.62 + 0.13 * abs(sin(q.y * PI / w * 1.5));
    c = over(c, s.ink[1], edge(cone * u));
    c = over(c, s.ink[2], edge(max(cone, q.x - 0.62) * u));
    let body = max(max(abs(q.y) - w, scallop - q.x), q.x - 7.3);
    let side = select(select(0.0, -0.22, q.y > w * 0.34), 0.2, q.y < -w * 0.34);
    c = over(c, shade(s.ink[0], side), edge(body * u));
    let band = max(max(abs(q.y) - w, 7.3 - q.x), q.x - 8.0);
    c = over(c, shade(s.ink[3], select(0.0, -0.25, fract(q.x * 5.0) > 0.5)), edge(band * u));
    let end = box(q - vec2(8.1, 0.0), vec2(0.62, w), 0.34);
    return over(c, s.ink[4], edge(max(end, 8.0 - q.x) * u));
}

/// A box coloured in with slanted strokes. p: seed, whether it is full. ink: pencil, outline.
fn hatched(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let seed = s.p.x;
    let half = size * 0.5 - 3.0;
    let v = at - size * 0.5 + vec2(wob(at.y * 0.06, seed), wob(at.x * 0.06, seed + 2.0)) * 0.9;
    let d = box(v, half, 0.5);
    let lean = (v.x + v.y * 0.75) / 5.2 + wob(v.y * 0.04, seed + 5.0) * 0.3;
    let hatch = abs(fract(lean) - 0.5) * 5.2 - mix(1.25, 2.2, s.p.y);
    let over_it = 1.6 * hash(vec2(floor(lean), seed));
    var c = vec4(s.ink[0].rgb, 0.0);
    c = over(c, s.ink[0], edge(d - over_it) * 0.22);
    c = over(c, s.ink[0], edge(max(hatch, d - over_it)) * (0.72 + 0.28 * grain(at * 1.6)));
    return over(c, s.ink[1], edge(abs(d) - 0.7) * 0.85);
}

// ---- what happens ----

/// Short strokes fly from where it was pressed.
fn tapped(at: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let slow = 1.0 - pow(1.0 - t, 3.0);
    let v = at - s.p.zw;
    var c = vec4(s.ink[0].rgb, 0.0);
    for (var i = 0; i < 8; i++) {
        let j = f32(i);
        let a = j * PI / 4.0 + 0.3 * wob(j * 3.1, s.p.z);
        let dir = vec2(cos(a), sin(a));
        let long = 7.0 + 5.0 * hash(vec2(j, s.p.w));
        let head = 7.0 + (12.0 + long) * slow;
        let tail = 7.0 + (12.0 + long) * smoothstep(0.25, 1.0, t);
        let bend = vec2(-dir.y, dir.x) * wob(j, 7.0) * 1.5;
        let d = reach(v, dir * tail, dir * head + bend) - 1.1;
        c = over(c, select(s.ink[0], s.ink[2], i % 2 == 0), edge(d) * step(tail + 0.4, head));
    }
    return c;
}

/// The outline is drawn once more, and then it is coloured in.
fn hearted(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let u = s.p.z / 24.0;
    let up = s.p.w > 0.5;
    let v = at - size * 0.5;
    var c = over(vec4(0.0), s.ink[1], edge(abs(heart(v, u)) - 0.75 * u));
    let shape = body(v, u, 1.0);
    if (!up) {
        // Rubbed out from the right.
        let to = mix(12.0, -13.0, t) * u + wob(v.y / u * 0.6, floor(t * 9.0)) * 2.0 * u;
        return over(c, s.ink[0], edge(max(shape, v.x - to)));
    }
    let line = clamp(t / 0.42, 0.0, 1.0);
    let half = vec2(10.2, 9.2) * u;
    var d = 1.0e5;
    var old = way(3, 0.0) * half;
    for (var i = 1; i <= 26; i++) {
        let k = f32(i) / 26.0;
        if (k - 0.0385 > line) { break; }
        let p = way(3, min(k, line)) * half + vec2(wob(k * 8.0, 3.0), wob(k * 8.0, 5.0)) * u * 0.7;
        d = min(d, reach(v, old, p));
        old = p;
    }
    c = over(c, s.ink[0], edge(d - 0.9 * u));
    // Hatched from the upper left to the lower right.
    let along = (v.x + v.y * 0.6) / u;
    let to = mix(-17.0, 17.0, smoothstep(0.3, 0.86, t));
    let hatch = (abs(fract(along / 3.4) - 0.5) * 3.4 - mix(0.75, 2.2, smoothstep(0.7, 1.0, t))) * u;
    let zig = to + 2.5 * sin(v.y / u * 1.6);
    c = over(c, s.ink[0], edge(max(max(shape, hatch), (along - zig) * u * 0.8)) * step(0.3, t));
    // Three strokes on each side, as one draws them around something loud.
    let on = clamp((t - 0.5) / 0.5, 0.0, 1.0);
    if (on > 0.0) {
        for (var i = 0; i < 6; i++) {
            let side = select(-1.0, 1.0, i < 3);
            let a = side * (0.55 + 0.42 * f32(i % 3)) - PI * 0.5;
            let dir = vec2(cos(a), sin(a));
            let head = u * (13.0 + 8.0 * (1.0 - pow(1.0 - on, 3.0)));
            let tail = u * (13.0 + 8.0 * smoothstep(0.35, 1.0, on));
            c = over(c, s.ink[2], edge(reach(v, dir * tail, dir * head) - 0.8 * u) * step(tail + 0.3, head));
        }
    }
    return c;
}

/// The page before is turned over: its loose edge runs to the left.
fn leaf(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let k = 1.0 - pow(1.0 - t, 2.6);
    let lean = (at.y / size.y - 0.35) * size.x * 0.16 * (1.0 - k * 0.4);
    let fold = mix(size.x * 1.12, -size.x * 0.32, k) + lean;
    // What is turned over lies to the right of the fold and is as wide as what is gone.
    let wide = max(size.x * 0.24 * sin(clamp(t * 1.08, 0.0, 1.0) * PI), 0.0);
    let x = at.x - fold;
    var c = vec4(0.0);
    let gone = 1.0 - smoothstep(0.7, 1.0, t);
    if (x < 0.0) {
        let near = clamp(1.0 + x / 90.0, 0.0, 1.0);
        c = over(c, s.ink[0], edge(x));
        let q = abs(fract(at / 40.0) - 0.5) * 40.0;
        c = over(c, vec4(s.ink[2].rgb, 0.06), clamp(max(q.x, q.y) - 19.0, 0.0, 1.0));
        c = over(c, vec4(0.0, 0.0, 0.0, 0.12), near * near);
        return c;
    }
    let torn = wide + wob(at.y * 0.09, s.p.z) * 2.2 + wob(at.y * 0.33, s.p.z + 1.0) * 1.3;
    let off = x - torn;
    let fall = clamp(1.0 - off / 46.0, 0.0, 1.0);
    c = vec4(0.0, 0.0, 0.0, fall * fall * 0.2 * gone * step(1.0, wide));
    let round = x / max(wide, 1.0);
    let back = shade(vec4(s.ink[0].rgb, 1.0), 0.16 * sin(round * PI) - 0.2 * pow(1.0 - round, 6.0) - 0.05);
    return over(c, back, edge(off) * step(0.5, wide));
}

/// With a new song the pen draws one line with loops through the window.
/// p: how far along, how high it runs, seed. ink: the pen.
fn flick(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let head = 1.0 - pow(1.0 - clamp(t / 0.62, 0.0, 1.0), 1.7);
    let tail = smoothstep(0.42, 1.0, t);
    let high = min(size.x * 0.045, 62.0);
    let base = size.y * s.p.y;
    let wide = size.x * 1.16;
    // Only the part of the line near this place is looked at.
    let here = (at.x + size.x * 0.08) / wide;
    var d = 1.0e5;
    if (abs(at.y - base) < high * 3.0) {
        let n = 170.0;
        let first = max(floor((here - 0.085) * n), 0.0);
        var old = curl(first / n, wide, high, base, size.x);
        for (var i = 1; i <= 29; i++) {
            let k = (first + f32(i)) / n;
            let p = curl(k, wide, high, base, size.x);
            if (k <= head && k - 1.0 / n >= tail) { d = min(d, reach(at, old, p)); }
            old = p;
        }
    }
    let press = 1.4 + 0.7 * noise(at.x * 0.02, s.p.z);
    return over(vec4(s.ink[0].rgb, 0.0), s.ink[0], edge(d - press) * (0.9 + 0.1 * grain(at * 1.7)));
}
fn curl(k: f32, wide: f32, high: f32, base: f32, w: f32) -> vec2<f32> {
    let a = k * 2.0 * PI * 6.0;
    let loud = smoothstep(0.1, 0.3, k) * smoothstep(0.92, 0.6, k);
    return vec2(k * wide - w * 0.08 - sin(a) * high * 1.75 * loud,
                base + cos(a) * high * loud + sin(k * 5.0 + s.p.z) * high * 0.7);
}

/// A picture that is still developing. p: turned by, how far it has come. ink: the milky film.
fn film(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let q = turn(at - size * 0.5, s.p.x);
    let half = s.p.zw * 0.5;
    let blot = grain(q * 0.012 + 3.0) * 0.65 + grain(q * 0.03 + 9.0) * 0.35;
    // The middle comes first, the corners last.
    let late = length(q / half) * 0.25 + blot * 0.35;
    let k = 1.0 - smoothstep(late, late + 0.55, s.p.y * 1.15);
    return vec4(s.ink[0].rgb, s.ink[0].a * k * edge(box(q, half, 0.0)));
}

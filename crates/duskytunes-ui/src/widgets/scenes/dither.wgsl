// Dither: two colours and nothing in between. Every shade is a number of square dots, and which of
// them comes first is the order Bayer found in 1973.

const ROUNDS_ITSELF = -1;

fn draw(kind: i32, at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    switch kind {
        case 0: { return tapped(at); }
        case 1: { return hearted(at, size); }
        case 2: { return open(at, size); }
        case 4: { return shade(at, size); }
        case 5: { return ridge(at, size); }
        case 6: { return solid(at, size); }
        case 7: { return sift(at, size); }
        case 8: { return toggle(at, size); }
        case 9: { return veil(at); }
        case 10: { return crowd(at, size); }
        default: { return swell(at, size); }
    }
}

/// Dots are always whole pixels of the screen.
fn whole(cell: f32) -> f32 {
    return max(round(cell * s.a.y), 1.0) / s.a.y;
}
/// From 0 to 1, when the dot at this place comes.
fn order(i: vec2<f32>) -> f32 {
    let x = u32(i32(i.x) & 7);
    let y = u32(i32(i.y) & 7);
    let a = x ^ y;
    let v = ((a & 1u) << 5u) | ((y & 1u) << 4u) | ((a & 2u) << 2u) | ((y & 2u) << 1u) | ((a & 4u) >> 1u) | ((y & 4u) >> 2u);
    return (f32(v) + 0.5) / 64.0;
}
fn dot_(c: vec4<f32>, on: bool) -> vec4<f32> {
    return vec4(c.rgb, c.a * f32(on));
}

/// A field that goes from one shade to another. p: dot, first shade, last shade, the way (0 right,
/// 1 up, 2 left, 3 down, 4 out of the middle). q: how bent, how fast it drifts, how much it follows
/// the sound. ink: the dots, what is between them.
fn shade(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let cell = whole(s.p.x);
    let i = floor(at / cell);
    let m = (i + 0.5) * cell / size;
    var k = m.x;
    let way = i32(s.p.w);
    if (way == 1) { k = 1.0 - m.y; }
    if (way == 2) { k = 1.0 - m.x; }
    if (way == 3) { k = m.y; }
    if (way == 4) { k = clamp(length((m - 0.5) * 2.0), 0.0, 1.0); }
    var much = mix(s.p.y, s.p.z, pow(clamp(k, 0.0, 1.0), max(s.q.x, 0.05)));
    much += s.q.z * heard(m.x) * much;
    let on = much > order(i + vec2(0.0, floor(s.a.z * s.q.y)));
    return select(s.ink[1], s.ink[0], on);
}

/// How high the song is in this column, 0 to 1. Every song has its own.
fn height(i: f32, n: f32, seed: f32) -> f32 {
    let a = noise(i * 0.045, seed) * 0.46 + noise(i * 0.16, seed + 11.0) * 0.34 + noise(i * 0.7, seed + 23.0) * 0.2;
    let f = i / n;
    let ends = smoothstep(-0.01, 0.05, f) * smoothstep(-0.01, 0.06, 1.0 - f);
    return (0.2 + 0.8 * smoothstep(0.2, 0.78, a)) * mix(0.3, 1.0, ends);
}
/// The timeline. p: how far, touched, pointer (below 0 none), dot. q: seed, how alive, the room at both
/// ends. ink: played, to come, the place where it is.
fn ridge(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let cell = whole(s.p.w);
    let long = size.x - 2.0 * s.q.z;
    let x = at.x - s.q.z;
    let i = floor(x / cell);
    let n = floor(long / cell);
    if (i < 0.0 || i > n) { return vec4(0.0); }
    let row = floor((size.y - at.y) / cell);
    let rows = floor(size.y / cell);
    let head = round(s.p.x * n);
    let away = i - head;
    // Around the place where the song is, the music pushes it up.
    let near = exp(-away * away / 700.0);
    let push = near * s.q.y * heard(fract(abs(away) / 40.0 + 0.03)) * step(away, 0.5);
    let tall = max(rows * (height(i, n, s.q.x) * (0.74 + 0.1 * s.p.y) + 0.3 * push), 2.0);
    let on_head = abs(away) < 1.0;
    let mast = rows * mix(0.72, 1.0, s.p.y);
    if (on_head) { return dot_(s.ink[2], row < mast); }
    if (abs(away) < 2.0) { return vec4(0.0); }
    let k = (row + 0.5) / tall;
    if (k > 1.0) { return vec4(0.0); }
    var touch = 0.0;
    if (s.p.z >= 0.0) {
        let far = (at.x - s.p.z) / 34.0;
        touch = exp(-far * far) * s.p.y;
    }
    let past = away < 0.0;
    var much = select(0.17 + 0.07 * (1.0 - k) + 0.12 * s.p.y, 0.4 + 0.66 * k + 0.25 * push, past);
    much += 0.42 * touch;
    let c = select(s.ink[1], s.ink[0], past);
    return dot_(c, much > order(vec2(i, row)));
}

/// Things that are lit from one side. v: -1 to 1. Gives how bright it is, and whether it is there.
fn lit(n: i32, v: vec2<f32>, l: vec3<f32>, t: f32) -> vec2<f32> {
    let r = length(v);
    var m = vec3(0.0, 0.0, 1.0);
    var there = 1.0;
    var own = 1.0;
    switch n {
        // A ball.
        case 0: {
            there = step(r, 0.94);
            m = vec3(v / 0.94, sqrt(max(1.0 - r * r / 0.8836, 0.0)));
        }
        // A ring.
        case 1: {
            let d = (r - 0.62) / 0.33;
            there = step(abs(d), 1.0);
            m = vec3(v / max(r, 0.01) * d, sqrt(max(1.0 - d * d, 0.0)));
        }
        // A cube on its corner.
        case 2: {
            let a = abs(v.x) * 0.8660254 + abs(v.y) * 0.5;
            there = step(max(a, abs(v.y)), 0.9);
            if (v.y < -abs(v.x) * 0.577) { m = vec3(0.0, -0.82, 0.57); }
            else if (v.x < 0.0) { m = vec3(-0.71, 0.41, 0.57); }
            else { m = vec3(0.71, 0.41, 0.57); }
            own = 0.86 + 0.24 * fract(v.y * 0.5 + 0.5);
        }
        // A cone from above.
        case 3: {
            there = step(r, 0.94);
            m = normalize(vec3(v / max(r, 0.01), 0.55));
        }
        // Hills of cloth.
        case 4: {
            let a = v.x * 3.4 + v.y * 1.3 + t;
            let b = v.y * 4.2 - v.x * 1.1 + t * 0.7;
            m = normalize(vec3(-cos(a) * 1.0 + cos(b) * 0.3, -cos(b) * 0.9 - cos(a) * 0.35, 1.0));
        }
        // Rings on water.
        case 5: {
            let w = cos(r * 13.0 - t * 2.4) * smoothstep(1.35, 0.2, r);
            m = normalize(vec3(v / max(r, 0.01) * w * 1.5, 1.0));
        }
        // Pipes that stand beside each other.
        case 6: {
            let x = (fract(v.x * 2.0 + 0.5) - 0.5) * 2.0;
            let i = floor(v.x * 2.0 + 0.5);
            there = step(-0.86 + 0.24 * abs(i), v.y) * step(v.y, 0.9) * step(abs(v.x), 1.249);
            m = vec3(x, 0.0, sqrt(max(1.0 - x * x, 0.0)));
        }
        // A pyramid from above.
        default: {
            let a = abs(v);
            there = step(max(a.x, a.y), 0.86);
            m = select(vec3(0.0, sign(v.y) * 0.8, 0.6), vec3(sign(v.x) * 0.8, 0.0, 0.6), a.x > a.y);
            own = 0.82 + 0.3 * max(a.x, a.y);
        }
    }
    let light = max(dot(m, l), 0.0);
    // A little light comes back from below.
    let back = 0.1 * max(m.y, 0.0) * max(1.0 - m.z, 0.0);
    return vec2((0.05 + 0.98 * light + back) * own, there);
}
/// One of them. p: which, how far its light has gone round, touched, dot. q: how loud, how much of it is
/// there. ink: the light.
fn solid(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let cell = whole(s.p.w);
    let i = floor(at / cell);
    let v = ((i + 0.5) * cell - size * 0.5) / (min(size.x, size.y) * 0.5);
    let a = -2.3 + s.p.y * 0.8 + 0.5 * s.p.z;
    let l = normalize(vec3(cos(a) * 0.72, sin(a) * 0.72, 0.66));
    let b = lit(i32(s.p.x), v * (1.0 - 0.06 * s.q.x), l, s.p.y * 1.4);
    let come = clamp(s.q.y * 1.5 - 0.5 * (v.y * 0.5 + 0.5), 0.0, 1.0);
    let o = order(i);
    let on = b.x * (1.0 + 0.25 * s.q.x) > o && b.y > 0.5 && come > order(i.yx + 3.0) * 0.98;
    return dot_(s.ink[0], on);
}

/// A slider. p: first, last, where it is, touched. q: upright, its rest (below 0 none), dot. ink: filled,
/// empty, handle, ground.
fn sift(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let up = s.q.x > 0.5;
    let cell = whole(s.q.z);
    let along = select(at.x, size.y - at.y, up);
    let across = select(at.y - size.y * 0.5, at.x - size.x * 0.5, up);
    let i = floor(vec2(along - s.p.x, across) / cell);
    let m = (i + 0.5) * cell;
    let long = s.p.y - s.p.x;
    let x = s.p.z - s.p.x;
    var c = vec4(0.0);
    let half = 3.0 + 1.0 * s.p.w;
    let from0 = select(0.0, s.q.y - s.p.x, s.q.y >= 0.0);
    let lo = min(from0, x);
    let hi = max(from0, x);
    if (m.x >= 0.0 && m.x <= long && abs(m.y) < half + cell * 0.5) {
        let inside = m.x >= lo && m.x <= hi;
        // Thicker the further it goes.
        let k = abs(m.x - from0) / max(long, 1.0);
        let much = select(0.2, 0.42 + 0.7 * k + 0.2 * s.p.w, inside);
        c = dot_(select(s.ink[1], s.ink[0], inside), much > order(i));
    }
    if (s.q.y >= 0.0) { c = over(c, s.ink[1], edge(max(abs(along - s.q.y) - 0.75, abs(across) - 8.0))); }
    let v = vec2(along - s.p.z, across);
    let h = vec2(3.5 + 0.5 * s.p.w, 8.5 + 1.0 * s.p.w);
    let d = box(v, h, 0.0);
    c = vec4(c.rgb, c.a * (1.0 - edge(d - 2.0)));
    return over(c, s.ink[2], edge(d));
}

/// A switch. The dots gather on the side that is on. p: how far, touched, held. ink: line, on, ground.
fn toggle(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let k = s.p.x;
    let cell = whole(2.0);
    let i = floor(at / cell);
    let m = (i + 0.5) * cell;
    let p = at - size * 0.5;
    let frame = box(p, size * 0.5, 0.0);
    var c = vec4(0.0);
    let x = m.x / size.x;
    let much = mix(0.02 + 0.16 * (1.0 - x), 0.3 + 0.85 * (1.0 - x), k) + 0.1 * s.p.y;
    c = dot_(mix(s.ink[0], s.ink[1], k), much > order(i) && abs(frame) > 0.0 && frame < -2.0);
    c = over(c, mix(s.ink[0], s.ink[1], k), edge(abs(frame + 0.75) - 0.75));
    let half = size.y * 0.5 - 4.0;
    let q = p - vec2(mix(-1.0, 1.0, k) * (size.x * 0.5 - half - 4.0), 0.0);
    let wide = vec2(half + 1.5 * s.p.z, half);
    c = over(c, s.ink[2], edge(box(q, wide + 2.0, 0.0)));
    return over(c, mix(s.ink[0], s.ink[1], k), edge(box(q, wide, 0.0)));
}

/// Paper in dots, over words that are not sung yet. p: where it begins, how soft, dot, how thick.
fn veil(at: vec2<f32>) -> vec4<f32> {
    let cell = whole(s.p.z);
    let i = floor(at / cell);
    let x = (i.x + 0.5) * cell;
    let k = smoothstep(s.p.x - s.p.y * 0.3, s.p.x + s.p.y, x) * s.p.w;
    return dot_(s.ink[0], k > order(i));
}

/// Dots that gather around the pointer. p: pointer, how much, dot, how far. q: how thick, y of the
/// pointer. ink: the dots.
fn crowd(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let cell = whole(s.p.z);
    let i = floor(at / cell);
    let m = (i + 0.5) * cell;
    let far = vec2(m.x - s.p.x, (m.y - s.q.y) * 1.6) / s.p.w;
    let much = (0.1 + s.q.x * exp(-dot(far, far))) * s.p.y;
    return dot_(s.ink[0], much > order(i));
}

/// A wave of dots that runs out from a place. p: how far, the place, dot. ink: the dots.
fn swell(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let cell = whole(s.p.w);
    let i = floor(at / cell);
    let m = (i + 0.5) * cell;
    let v = m - s.p.yz;
    let far = length(max(s.p.yz, size - s.p.yz));
    let t = s.p.x;
    let r = far * 1.08 * (1.0 - pow(1.0 - t, 2.0));
    let d = (length(v) - r) / mix(40.0, 210.0, t);
    let much = 0.62 * exp(-d * d) * step(d, 1.4) * (1.0 - smoothstep(0.35, 1.0, t));
    return dot_(s.ink[0], much > order(i));
}

// --- What answers -----------------------------------------------------------------------------------

/// A drop falls into the dots.
fn tapped(at: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let cell = whole(2.0);
    let i = floor((at - s.p.zw) / cell);
    let r = length((i + 0.5) * cell);
    let k = 1.0 - pow(1.0 - t, 2.4);
    let d = (r - 4.0 - 24.0 * k) / mix(3.0, 8.0, k);
    let much = 1.1 * exp(-d * d) * (1.0 - smoothstep(0.3, 1.0, t));
    return dot_(select(s.ink[1], s.ink[0], d < 0.0), much > order(i));
}

/// It fills with dots from below, and some of them fly out of it.
fn hearted(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let u = s.p.z / 24.0;
    let up = s.p.w > 0.5;
    let v = at - size * 0.5;
    let cell = whole(max(u * 0.9, 1.0));
    let i = floor(v / cell);
    let m = (i + 0.5) * cell;
    let line = edge(abs(heart(v, u)) - 0.75 * u);
    let o = order(i);
    if (!up) {
        // It falls apart from above.
        let k = clamp(1.25 - t * 1.9 + 0.5 * m.y / (10.0 * u), 0.0, 1.0);
        let c = over(vec4(0.0), s.ink[1], line);
        return over(c, s.ink[0], edge(body(v, u, 1.0)) * f32(k > o));
    }
    let beat = 1.0 + 0.16 * sin(PI * clamp((t - 0.36) / 0.3, 0.0, 1.0));
    let full = body(v, u, beat);
    var c = over(vec4(0.0), s.ink[1], line * (1.0 - smoothstep(0.4, 0.5, t)));
    let k = t / 0.4 * 1.5 - 0.5 * (0.5 - m.y / (20.0 * u));
    c = over(c, s.ink[0], edge(full) * max(f32(k > o), smoothstep(0.42, 0.5, t)));
    let go = clamp((t - 0.38) / 0.62, 0.0, 1.0);
    let r = heart(m, u) - 15.0 * u * (1.0 - pow(1.0 - go, 2.0));
    let d = r / (3.4 * u);
    let much = 0.95 * exp(-d * d) * (1.0 - go) * step(0.001, go) * step(0.5 * u, full);
    return over(c, s.ink[0], f32(much > o));
}

/// The old page falls apart from one side to the other.
fn open(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let cell = whole(5.0);
    let i = floor(at / cell);
    let m = (i + 0.5) * cell / size;
    let much = 1.0 - clamp(s.p.x * 1.7 - 0.7 * (0.75 * m.x + 0.25 * m.y), 0.0, 1.0);
    return dot_(s.ink[0], much > order(i));
}

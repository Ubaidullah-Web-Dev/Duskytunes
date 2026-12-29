// The pictures of the interfaces, for the settings and the first start. Most of them stand in space:
// rays are followed into a small scene with a lamp above it on the left. p: which interface, how much it
// is touched, for how long, night. ink: paper, ink, accent, paper that lies higher.

const ROUNDS_ITSELF = -1;

var<private> W: i32;
var<private> H: f32;
var<private> T: f32;
var<private> N: f32;
/// How many pixels one of the hundred units of the height is.
var<private> U: f32;

fn draw(kind: i32, at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    W = i32(s.p.x);
    H = s.p.y;
    T = s.p.z;
    N = s.p.w;
    U = min(size.y, size.x / 1.45) / 100.0;
    let v = (at - size * 0.5) / U;
    let half = size * 0.5 / U;
    var c = vec3(0.0);
    switch W {
        case 3: { c = glass(v, half); }
        case 6: { c = comic(v, half); }
        case 7: { c = washed(v, half); }
        case 10: { c = scrapbook(v, half); }
        case 11: { c = deco(v, half); }
        case 13: { c = cinema(v, half); }
        case 14: { c = chrono(v, half); }
        case 16: { c = cards(v, half); }
        case 17: { c = blueprint(v, half); }
        case 18: { c = dither(at, size); }
        case 21: { c = pool(v, half); }
        case 22: { c = departures(v, half); }
        case 24: { c = summit(at, size); }
        default: {
            // Four rays for each pixel, or the edges would show steps.
            for (var i = 0; i < 4; i++) {
                let o = vec2(f32(i & 1) - 0.5, f32(i >> 1u) - 0.5) * 0.5 / s.a.y;
                c += space((at + o - size * 0.5) / U / 50.0) * 0.25;
            }
        }
    }
    return vec4(clamp(c, vec3(0.0), vec3(1.0)), 1.0);
}

fn rgb(h: i32) -> vec3<f32> {
    return vec3(f32((h >> 16u) & 255), f32((h >> 8u) & 255), f32(h & 255)) / 255.0;
}
/// `col` where the shape is that is `d` away, in units.
fn lay(c: vec3<f32>, col: vec3<f32>, d: f32, a: f32) -> vec3<f32> {
    return mix(c, col, edge(d * U) * a);
}
fn shade(c: vec3<f32>, d: f32, r: f32, a: f32) -> vec3<f32> {
    let k = 1.0 - clamp(d / r, 0.0, 1.0);
    return c * (1.0 - a * k * k);
}
fn spin(p: vec2<f32>, a: f32) -> vec2<f32> {
    return vec2(p.x * cos(a) - p.y * sin(a), p.x * sin(a) + p.y * cos(a));
}
fn cloud(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x), mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0)), u.x), u.y);
}
fn mist(p: vec2<f32>, n: i32) -> f32 {
    var q = p;
    var all = 0.0;
    var a = 0.5;
    for (var i = 0; i < n; i++) {
        all += a * cloud(q);
        q = vec2(q.x * 1.62 - q.y * 1.18 + 3.7, q.x * 1.18 + q.y * 1.62 + 1.3);
        a *= 0.5;
    }
    return all / (1.0 - a * 2.0 + 0.0001);
}
/// Slowly back and forth while it is touched.
fn sways(k: f32) -> f32 {
    return H * sin(T * k);
}

// --- In space --------------------------------------------------------------------------------------

struct Stuff {
    c: vec3<f32>,
    /// How sharp its light is, how strong, and how much it mirrors the room.
    hard: f32,
    shine: f32,
    metal: f32,
}

fn rbox(p: vec3<f32>, b: vec3<f32>, r: f32) -> f32 {
    let q = abs(p) - b + r;
    return length(max(q, vec3(0.0))) + min(max(q.x, max(q.y, q.z)), 0.0) - r;
}
fn rod(p: vec3<f32>, a: vec3<f32>, b: vec3<f32>, r: f32) -> f32 {
    let e = b - a;
    return length(p - a - e * clamp(dot(p - a, e) / dot(e, e), 0.0, 1.0)) - r;
}
/// Upright, with a rounded rim.
fn drum(p: vec3<f32>, r: f32, h: f32, e: f32) -> f32 {
    let d = vec2(length(p.xz) - r + e, abs(p.y) - h + e);
    return min(max(d.x, d.y), 0.0) + length(max(d, vec2(0.0))) - e;
}
fn hoop(p: vec3<f32>, r: f32, w: f32) -> f32 {
    return length(vec2(length(p.xz) - r, p.y)) - w;
}
fn first(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    return select(b, a, a.x < b.x);
}
fn melt(a: f32, b: f32, k: f32) -> f32 {
    let h = clamp(0.5 + 0.5 * (b - a) / k, 0.0, 1.0);
    return mix(b, a, h) - k * h * (1.0 - h);
}
/// A way of straight pieces on the ground.
fn track(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, c: vec2<f32>, d: vec2<f32>) -> f32 {
    return min(min(reach(p, a, b), reach(p, b, c)), reach(p, c, d));
}

fn lithic(p: vec3<f32>) -> vec2<f32> {
    let q = vec3(p.x - 0.05, p.y, p.z);
    let a = atan2(q.z, q.x) + 0.3 * sways(0.8);
    let r = 0.66 - 0.07 * q.y;
    let shaft = length(q.xz) - r + 0.075 * abs(sin(a * 9.0));
    let rough = 0.09 * (cloud(q.xz * 5.0) + 0.5 * cloud(q.xz * 11.0) - 0.7);
    let cut = dot(q, vec3(0.40, 0.90, 0.12)) - 1.62 + rough;
    var d = max(max(shaft, cut), 0.36 - q.y) * 0.75;
    d = min(d, hoop(q - vec3(0.0, 0.36, 0.0), 0.74, 0.10));
    d = min(d, hoop(q - vec3(0.0, 0.17, 0.0), 0.86, 0.12));
    d = min(d, rbox(q - vec3(0.0, 0.03, 0.0), vec3(1.05, 0.07, 1.05), 0.02));
    // What broke off lies next to it.
    let f = q - vec3(1.42, 0.16, 0.55);
    d = min(d, max(rbox(vec3(spin(f.xy, 0.5), f.z), vec3(0.26, 0.17, 0.2), 0.03), dot(f, vec3(0.5, 0.7, 0.5)) - 0.13 + rough));
    return vec2(d, 1.0);
}
fn minimal(p: vec3<f32>) -> vec2<f32> {
    return vec2(length(p - vec3(0.55 + 0.5 * sways(1.3), 0.56, 0.0)) - 0.56, 1.0);
}
fn material(p: vec3<f32>) -> vec2<f32> {
    let turn_ = 0.35 * H * T;
    let q = p - vec3(-0.75, 1.02, 0.0);
    let v = spin(q.xy, turn_);
    let a = atan2(v.y, v.x);
    let flat_ = length(v) - 0.88 - 0.075 * cos(a * 10.0);
    let e = vec2(flat_, abs(q.z) - 0.2) + 0.17;
    var c = vec2((length(max(e, vec2(0.0))) + min(max(e.x, e.y), 0.0) - 0.17) * 0.8, 1.0);
    c = first(c, vec2(rod(p, vec3(0.62, 0.36, 0.25), vec3(1.55, 0.36, 0.0), 0.36), 2.0));
    return first(c, vec2(length(p - vec3(1.1, 1.08 + 0.1 * abs(sways(3.0)), 0.1)) - 0.36, 3.0));
}
fn page_high(x: f32) -> f32 {
    let u = abs(x) / 1.6;
    return 0.10 + 0.30 * sqrt(clamp(u, 0.0, 1.0)) * (1.0 - 0.72 * u) + 0.02;
}
fn magazine(p: vec3<f32>) -> vec2<f32> {
    let h = page_high(p.x);
    let d = max(max(abs(p.x) - 1.6, abs(p.z) - 1.1), abs(p.y - h * 0.5) - h * 0.5);
    // The leaf that is being turned.
    let k = H * (0.5 + 0.5 * sin(T * 1.4 - 1.57));
    let w = spin(p.xy - vec2(0.0, 0.10), -k * 2.4);
    let leaf = max(max(abs(w.y - 0.22 * sin(clamp(w.x / 1.6, 0.0, 1.0) * 2.6)) - 0.008, abs(p.z) - 1.08), max(-w.x, w.x - 1.57));
    return first(vec2(d * 0.7, 1.0), vec2(leaf * 0.6 + step(H, 0.01) * 9.0, 2.0));
}
fn arcade(p: vec3<f32>) -> vec2<f32> {
    let lean = vec3(0.42 * sways(3.1), 0.0, 0.25 * sways(4.3));
    let foot = vec3(-0.62, 0.52, 0.05);
    let head = foot + vec3(0.0, 0.92, 0.0) + lean;
    var c = vec2(rbox(p - vec3(0.0, 0.25, 0.0), vec3(1.55, 0.27, 0.95), 0.12), 1.0);
    c = first(c, vec2(drum(p - foot, 0.34, 0.05, 0.04), 2.0));
    c = first(c, vec2(rod(p, foot, head, 0.075), 3.0));
    c = first(c, vec2(length(p - head) - 0.33, 4.0));
    let down = 0.07 * H * step(0.6, fract(T * 1.9));
    c = first(c, vec2(drum(p - vec3(0.42, 0.55 - down, 0.32), 0.23, 0.10, 0.05), 5.0));
    return first(c, vec2(drum(p - vec3(0.98, 0.55, -0.05), 0.23, 0.10, 0.05), 6.0));
}
fn metro(p: vec3<f32>) -> vec2<f32> {
    let q = p.xz;
    let r = 0.15;
    let tube = vec2(0.14, 0.14);
    let a = track(q, vec2(-4.0, 0.62), vec2(-0.7, 0.62), vec2(0.35, -0.43), vec2(4.0, -0.43));
    let b = track(q, vec2(-1.55, -4.0), vec2(-1.55, -0.55), vec2(-0.55, 0.45), vec2(-0.55, 4.0));
    let d = track(q, vec2(1.35, -4.0), vec2(1.35, 0.1), vec2(0.8, 0.65), vec2(-4.0, 0.98));
    var c = vec2(length(vec2(a, p.y - tube.x)) - r, 1.0);
    c = first(c, vec2(length(vec2(b, p.y - tube.x)) - r * 0.98, 2.0));
    c = first(c, vec2(length(vec2(d, p.y - tube.x + 0.012)) - r * 0.96, 3.0));
    var o = drum(p - vec3(-0.62, 0.18, 0.54), 0.31, 0.17, 0.05);
    o = min(o, drum(p - vec3(1.35, 0.18, -0.43), 0.31, 0.17, 0.05));
    c = first(c, vec2(o, 4.0));
    // The train.
    let x = fract(T * 0.16 + 0.80) * 5.2 - 2.6;
    let y = 0.62 - clamp(x + 0.7, 0.0, 1.05);
    return first(c, vec2(rbox(p - vec3(x, 0.36, y), vec3(0.30, 0.15, 0.17), 0.08), 5.0));
}
fn cosmos(p: vec3<f32>) -> vec2<f32> {
    var q = p;
    let t = spin(q.xy, 0.42);
    q = vec3(t, q.z);
    let k = spin(q.yz, 0.36 + 0.10 * sways(0.9));
    q = vec3(q.x, k);
    var c = vec2(length(p) - 0.78, 1.0);
    let r = length(q.xz);
    c = first(c, vec2(max(abs(q.y) - 0.006, max(1.02 - r, r - 1.72)) * 0.8 + 0.002, 2.0));
    let a = 0.7 + T * 0.7;
    return first(c, vec2(length(q - vec3(2.05 * cos(a), 0.0, 2.05 * sin(a))) - 0.12, 3.0));
}
fn desktop(p: vec3<f32>) -> vec2<f32> {
    let q = p - vec3(0.0, 1.2, 0.0);
    var body = rbox(q, vec3(1.18, 0.88, 0.42), 0.09);
    body = min(body, rbox(q - vec3(0.0, 0.0, -0.55), vec3(0.86, 0.66, 0.45), 0.2));
    body = max(body, -rbox(q - vec3(0.0, 0.07, 0.42), vec3(0.98, 0.68, 0.08), 0.06));
    body = min(body, drum(p - vec3(0.0, 0.22, -0.1), 0.42, 0.13, 0.04));
    body = min(body, rbox(p - vec3(0.0, 0.07, -0.05), vec3(0.72, 0.08, 0.55), 0.05));
    let glass_ = rbox(q - vec3(0.0, 0.07, 0.22 + 0.10 * (1.0 - 0.5 * dot(q.xy, q.xy))), vec3(0.97, 0.67, 0.05), 0.04);
    return first(vec2(body, 1.0), vec2(glass_ * 0.9, 2.0));
}
fn prix(p: vec3<f32>) -> vec2<f32> {
    let q = p - vec3(0.0, 1.0, 0.0);
    let r = length(q.xy);
    // Worn round at the shoulders, and hollow in the middle.
    let e = vec2(abs(r - 0.76) - 0.24, abs(q.z) - 0.40) + 0.13;
    var c = vec2(length(max(e, vec2(0.0))) + min(max(e.x, e.y), 0.0) - 0.13, 1.0);
    let v = spin(q.xy, -T * 2.2);
    let a = atan2(v.y, v.x);
    let n = 6.2831853 / 10.0;
    let b = (fract(a / n + 0.5) - 0.5) * n;
    let spoke = max(abs(r * sin(b)) - 0.034, r - 0.56);
    var rim = max(spoke, abs(q.z - 0.20 + 0.12 * r) - 0.05);
    rim = min(rim, length(vec2(r - 0.54, q.z - 0.26)) - 0.045);
    c = first(c, vec2(rim * 0.8, 2.0));
    c = first(c, vec2(max(r - 0.53, abs(q.z + 0.05) - 0.06), 3.0));
    let nut = vec2(r - 0.11, abs(q.z - 0.26) - 0.07);
    return first(c, vec2(max(nut.x, nut.y) - 0.015, 4.0));
}
fn mercury(p: vec3<f32>) -> vec2<f32> {
    let t = T * 0.9 * 1.0;
    let q = p - vec3(0.0, 1.0, 0.0);
    var d = length(q - vec3(-0.28 + 0.12 * sin(t), 0.02, 0.0)) - 0.62;
    d = melt(d, length(q - vec3(0.55 + 0.14 * sin(t * 1.3 + 1.0), 0.24 + 0.10 * sin(t * 0.9), 0.1)) - 0.40, 0.42);
    d = melt(d, length(q - vec3(-0.95 - 0.12 * sin(t * 1.1), -0.35 + 0.08 * cos(t), 0.15)) - 0.24, 0.40);
    d = melt(d, length(q - vec3(1.22 + 0.16 * sin(t * 0.8 + 2.0), -0.22 + 0.12 * sin(t * 1.2), 0.0)) - 0.17, 0.34);
    d = min(d, length(q - vec3(1.62, 0.52 + 0.1 * sin(t + 2.0), -0.1)) - 0.10);
    return vec2(d * 0.85, 1.0);
}
fn gallery(p: vec3<f32>) -> vec2<f32> {
    var c = vec2(p.z + 1.2, 1.0);
    c = first(c, vec2(p.y, 2.0));
    c = first(c, vec2(rbox(p - vec3(0.0, 0.07, -1.17), vec3(9.0, 0.10, 0.06), 0.02), 3.0));
    let q = p - vec3(0.35, 1.32, -1.12);
    let out_ = rbox(q, vec3(0.98, 0.72, 0.09), 0.02);
    c = first(c, vec2(max(out_, -rbox(q - vec3(0.0, 0.0, 0.1), vec3(0.89, 0.63, 0.12), 0.0)), 4.0));
    c = first(c, vec2(rbox(q, vec3(0.9, 0.64, 0.03), 0.0), 5.0));
    // Somebody looks at it, and steps from foot to foot.
    let m = p - vec3(-0.95 + 0.10 * sways(0.9), 0.0, 0.05);
    var b = rod(m, vec3(0.0, 0.62, 0.0), vec3(0.0, 0.86, 0.0), 0.135);
    b = melt(b, rod(m, vec3(-0.06, 0.06, 0.0), vec3(-0.05, 0.6, 0.0), 0.062), 0.06);
    b = melt(b, rod(m, vec3(0.07, 0.06, 0.03), vec3(0.05, 0.6, 0.0), 0.062), 0.06);
    b = min(b, length(m - vec3(0.02, 1.13, 0.0)) - 0.095);
    c = first(c, vec2(b, 6.0));
    return c;
}
const WHITE_KEY = 0.42;
fn pressed(i: f32) -> f32 {
    let one = select(0.0, 1.0, abs(i + 2.0) < 0.5);
    // While it is touched somebody plays.
    let k = floor(T * 3.2);
    let two = select(0.0, 1.0, abs(i - floor(hash(vec2(k, 3.0)) * 9.0 - 4.0)) < 0.5) * (1.0 - fract(T * 3.2));
    return mix(one, two, H);
}
fn piano(p: vec3<f32>) -> vec2<f32> {
    let i = floor(p.x / WHITE_KEY);
    var c = vec2(9.0, 1.0);
    let x = p.x - (i + 0.5) * WHITE_KEY;
    let q = vec3(x, p.y + 0.09 * pressed(i) * clamp((p.z + 1.4) / 2.6, 0.0, 1.0), p.z);
    c = vec2(rbox(q - vec3(0.0, 0.25, 0.0), vec3(WHITE_KEY * 0.5 - 0.010, 0.25, 1.3), 0.035), 1.0);
    let j = floor(p.x / WHITE_KEY + 0.5);
    let o = ((i32(j) % 7) + 7) % 7;
    if (o != 0 && o != 3) {
        let b = vec3(p.x - j * WHITE_KEY, p.y - 0.60, p.z + 0.52);
        c = first(c, vec2(rbox(vec3(b.x, b.y - 0.02 * b.z, b.z), vec3(0.125, 0.17, 0.80), 0.045), 2.0));
    }
    c = first(c, vec2(rbox(p - vec3(0.0, 0.62, -1.42), vec3(9.0, 0.06, 0.08), 0.03), 3.0));
    return first(c, vec2(rbox(p - vec3(0.0, 1.2, -1.75), vec3(9.0, 1.3, 0.25), 0.03), 4.0));
}

/// How far the next thing is, and what it is. 0 is the ground.
fn map(p: vec3<f32>) -> vec2<f32> {
    var c = vec2(p.y, 0.0);
    switch W {
        case 0: { c = first(c, lithic(p)); }
        case 1: { c = first(c, minimal(p)); }
        case 2: { c = first(c, material(p)); }
        case 4: { c = first(c, magazine(p)); }
        case 5: { c = first(c, arcade(p)); }
        case 8: { c = first(c, metro(p)); }
        case 9: { c = cosmos(p); }
        case 12: { c = first(c, desktop(p)); }
        case 15: { c = first(c, prix(p)); }
        case 19: { c = first(c, mercury(p)); }
        case 20: { c = gallery(p); }
        default: { c = first(c, piano(p)); }
    }
    return c;
}
fn normal(p: vec3<f32>) -> vec3<f32> {
    let e = vec2(0.0015, -0.0015);
    return normalize(e.xyy * map(p + e.xyy).x + e.yyx * map(p + e.yyx).x + e.yxy * map(p + e.yxy).x + e.xxx * map(p + e.xxx).x);
}
fn shadow(p: vec3<f32>, l: vec3<f32>, k: f32) -> f32 {
    var t = 0.03;
    var all = 1.0;
    for (var i = 0; i < 26; i++) {
        let d = map(p + l * t).x;
        all = min(all, k * d / t);
        t += clamp(d, 0.025, 0.28);
        if (all < 0.01 || t > 5.0) { break; }
    }
    let r = clamp(all, 0.0, 1.0);
    return r * r * (3.0 - 2.0 * r);
}
fn hollow(p: vec3<f32>, n: vec3<f32>) -> f32 {
    var all = 0.0;
    var k = 1.0;
    for (var i = 1; i < 5; i++) {
        let h = 0.075 * f32(i);
        all += (h - map(p + n * h).x) * k;
        k *= 0.7;
    }
    return clamp(1.0 - 1.9 * all, 0.0, 1.0);
}
/// The room a shiny thing mirrors: a large soft lamp above, a narrow one on the right, a dark floor.
fn room(r: vec3<f32>) -> f32 {
    var c = 0.10 + 0.42 * smoothstep(-0.25, 0.9, r.y);
    c += 1.25 * smoothstep(0.62, 0.80, dot(r, normalize(vec3(-0.45, 0.72, 0.55))));
    c += 0.75 * smoothstep(0.05, 0.10, r.y) * smoothstep(0.55, 0.50, r.y) * smoothstep(0.62, 0.72, r.x) * smoothstep(0.97, 0.90, r.x);
    return c * (1.0 - 0.55 * smoothstep(0.02, -0.12, r.y) * smoothstep(-0.5, -0.1, r.y));
}
fn stuff(m: i32, p: vec3<f32>, n: vec3<f32>) -> Stuff {
    let paper = s.ink[0].rgb;
    let ink = s.ink[1].rgb;
    let accent = s.ink[2].rgb;
    var o = Stuff(ink, 40.0, 0.25, 0.0);
    switch W * 10 + m {
        case 1: {
            let v = abs(cloud(p.xy * 2.3 + p.z * 1.7 + 2.0 * cloud(p.zy * 3.1)) - 0.5);
            let stone = mix(rgb(0xefe8dc), rgb(0xd9cfc0), cloud(p.xy * 4.0));
            o = Stuff(mix(stone * 0.72, stone, smoothstep(0.0, 0.07, v)), 24.0, 0.22, 0.0);
        }
        case 11: { o = Stuff(mix(ink, accent, 0.0), 90.0, 0.8, 0.0); }
        case 21: { o = Stuff(accent, 14.0, 0.16, 0.0); }
        case 22: { o = Stuff(mix(rgb(0xffd8e6), rgb(0xd77a9d), N * 0.6), 14.0, 0.16, 0.0); }
        case 23: { o = Stuff(mix(rgb(0xc9b6f2), rgb(0x9c86d6), N * 0.5), 14.0, 0.16, 0.0); }
        case 41: { o = Stuff(printed(p), 20.0, 0.10, 0.0); }
        case 42: { o = Stuff(rgb(0xf4f1ea), 20.0, 0.10, 0.0); }
        case 51: {
            let line = smoothstep(0.012, 0.0, abs(p.y - 0.24));
            o = Stuff(mix(rgb(0x3a2a86), accent, line * step(p.y, 0.4)), 60.0, 0.5, 0.0);
        }
        case 52: { o = Stuff(rgb(0x17113c), 40.0, 0.4, 0.0); }
        case 53: { o = Stuff(vec3(0.82, 0.84, 0.9), 80.0, 0.6, 0.85); }
        case 54: { o = Stuff(rgb(0xe8263f), 110.0, 1.0, 0.0); }
        case 55: { o = Stuff(rgb(0xffcf33), 70.0, 0.7, 0.0); }
        case 56: { o = Stuff(rgb(0x2fc4a5), 70.0, 0.7, 0.0); }
        case 81: { o = Stuff(rgb(0xe1251b), 60.0, 0.45, 0.0); }
        case 82: { o = Stuff(rgb(0x0a59c4), 60.0, 0.45, 0.0); }
        case 83: { o = Stuff(rgb(0xf7b500), 60.0, 0.45, 0.0); }
        case 84: {
            let a = length(p.xz - vec2(-0.62, 0.54));
            let r = min(a, length(p.xz - vec2(1.35, -0.43)));
            o = Stuff(mix(rgb(0xfafafa), rgb(0x17191d), smoothstep(0.20, 0.215, r)), 50.0, 0.4, 0.0);
        }
        case 85: {
            let pane = step(0.36, p.y) * step(p.y, 0.45) * step(0.3, fract(p.x * 5.0));
            o = Stuff(mix(rgb(0xf2f3f5), rgb(0x22262e), pane), 70.0, 0.6, 0.0);
        }
        case 91: {
            let y = spin(p.xy, 0.42).y;
            let b = mist(vec2(y * 7.0, 0.3 * p.x + T * 0.2), 3);
            o = Stuff(mix(mix(accent, rgb(0x8a4f22), 0.35), mix(accent, vec3(1.0), 0.45), smoothstep(0.3, 0.7, b)), 12.0, 0.12, 0.0);
        }
        case 92: {
            let r = length(p);
            let b = 0.35 + 0.65 * noise(r * 16.0, 4.0);
            let gap = smoothstep(0.02, 0.035, abs(r - 1.42));
            o = Stuff(mix(accent, vec3(1.0), 0.3) * b * mix(0.25, 1.0, gap), 10.0, 0.05, 0.0);
        }
        case 93: { o = Stuff(vec3(0.85, 0.87, 0.95), 10.0, 0.05, 0.0); }
        case 121: {
            let vent = step(0.7, fract(p.y * 9.0)) * step(p.z, -0.3);
            let lamp = 1.0 - smoothstep(0.028, 0.034, length(p.xy - vec2(1.0, 0.435)));
            o = Stuff(mix(mix(rgb(0xd9d3c2), rgb(0x8f8a7c), N * 0.55) * (1.0 - 0.4 * vent), rgb(0x3bd16f), lamp * step(0.4, p.z)), 26.0, 0.25, 0.0);
        }
        case 151: {
            let r = length(p.xy - vec2(0.0, 1.0));
            let stripe = smoothstep(0.012, 0.0, abs(r - 0.80) - 0.045) * step(0.2, abs(p.z));
            let a = atan2(p.y - 1.0, p.x) + T * 2.2;
            let gap = step(0.13, abs(fract(a / 3.14159) - 0.5));
            o = Stuff(mix(vec3(0.050, 0.052, 0.058), rgb(0xe0202c), stripe * gap), 9.0, 0.22, 0.0);
        }
        case 152: { o = Stuff(vec3(0.72, 0.74, 0.78), 60.0, 0.7, 0.8); }
        case 153: { o = Stuff(vec3(0.05), 20.0, 0.2, 0.0); }
        case 154: { o = Stuff(accent, 60.0, 0.6, 0.4); }
        case 191: { o = Stuff(vec3(0.95, 0.96, 1.0), 120.0, 0.6, 1.0); }
        case 201: { o = Stuff(mix(mix(rgb(0xd8d1c2), paper, 0.4), rgb(0x57524a), N), 8.0, 0.0, 0.0); }
        case 202: {
            let plank = floor(p.z * 5.0);
            let grain = noise(p.x * 1.6 + hash(vec2(plank, 1.0)) * 9.0, plank) * 0.22 + 0.10 * noise(p.x * 14.0, plank + 5.0);
            let gap = smoothstep(0.0, 0.05, abs(fract(p.z * 5.0) - 0.5) * 2.0 - 0.0);
            o = Stuff(mix(rgb(0x9b6b42), rgb(0x4a3222), N * 0.7) * (0.80 + grain) * mix(1.0, 0.75, 1.0 - gap), 40.0, 0.35, 0.10);
        }
        case 203: { o = Stuff(mix(rgb(0xf0ebe0), rgb(0x3a3630), N), 20.0, 0.1, 0.0); }
        case 204: { o = Stuff(mix(rgb(0x1d1a17), rgb(0xa98045), 0.25 + 0.6 * N), 50.0, 0.5, 0.2); }
        case 205: { o = Stuff(painting(p.xy - vec2(0.35, 1.32)), 10.0, 0.0, 0.0); }
        case 206: { o = Stuff(vec3(0.07, 0.065, 0.075), 14.0, 0.1, 0.0); }
        case 231: {
            let i = floor(p.x / WHITE_KEY);
            o = Stuff(mix(rgb(0xf6f1e6), accent, 0.75 * pressed(i)), 60.0, 0.5, 0.0);
        }
        case 232: { o = Stuff(vec3(0.035, 0.034, 0.038), 70.0, 0.9, 0.12); }
        case 233: { o = Stuff(rgb(0x8f1b2c), 6.0, 0.05, 0.0); }
        case 234: { o = Stuff(mix(vec3(0.045), rgb(0xf2ede3), 1.0 - N), 90.0, 0.9, 0.18); }
        default: { o.c = paper; }
    }
    return o;
}
/// What is on the two pages.
fn printed(p: vec3<f32>) -> vec3<f32> {
    let ink = rgb(0x111111);
    var c = rgb(0xf7f4ee);
    if (abs(p.x) > 1.57 || abs(p.z) > 1.07) { return c * 0.9; }
    if (p.x < 0.0) {
        let v = vec2(p.x + 0.82, p.z);
        // Stems of large letters, two rules, and columns.
        let i = floor((v.x + 0.6) / 0.15);
        let x = v.x + 0.6 - (i + 0.5) * 0.15;
        let fat = select(0.012, 0.046, hash(vec2(i, 4.0)) > 0.45);
        if (abs(v.y + 0.55) < 0.32 && abs(v.x) < 0.6 && abs(x) < fat) { c = ink; }
        if (abs(v.y + 0.12) < 0.022 && abs(v.x) < 0.6) { c = s.ink[2].rgb; }
        let row_ = fract(v.y * 9.0);
        let col = abs(abs(v.x) - 0.31);
        let long = 0.27 - 0.12 * step(0.75, hash(vec2(floor(v.y * 9.0), sign(v.x))));
        if (v.y > 0.02 && v.y < 0.88 && row_ < 0.34 && col < long) { c = mix(c, ink, 0.42); }
    } else {
        let v = vec2(p.x - 0.80, p.z);
        if (abs(v.x) < 0.62 && abs(v.y + 0.16) < 0.72) {
            c = s.ink[2].rgb;
            if (length(v - vec2(0.12, -0.2)) < 0.40) { c = rgb(0x17120f); }
            if (length(v - vec2(0.12, -0.2)) < 0.13) { c = rgb(0xf7f4ee); }
        }
        if (abs(v.y - 0.74) < 0.03 && v.x > -0.62 && v.x < 0.25) { c = ink; }
        if (abs(v.y - 0.88) < 0.015 && v.x > -0.62 && v.x < 0.05) { c = mix(c, ink, 0.45); }
    }
    return c;
}
fn painting(v: vec2<f32>) -> vec3<f32> {
    if (abs(v.x) > 0.72 || abs(v.y) > 0.46) { return mix(rgb(0xf6f2e9), rgb(0xcfc8ba), N * 0.4); }
    var c = mix(rgb(0xe9c49a), rgb(0x2f5c73), smoothstep(-0.3, 0.5, v.y + 0.05 * cloud(v * 6.0)));
    c = mix(c, s.ink[2].rgb, step(length(v - vec2(0.22, 0.08)), 0.19));
    let hill = -0.16 + 0.10 * sin(v.x * 4.0 + 1.0) + 0.03 * cloud(v * 9.0);
    c = mix(c, rgb(0x1f3440), step(v.y, hill));
    c = mix(c, rgb(0x0f1d26), step(v.y, -0.28 + 0.07 * sin(v.x * 6.0)));
    return c * (0.93 + 0.12 * cloud(v * vec2(60.0, 24.0)));
}
/// What the old screen shows. It gives light itself.
fn screen(v: vec2<f32>) -> vec3<f32> {
    var c = mix(rgb(0x1f7a78), rgb(0x175b5d), N);
    let bar = s.ink[2].rgb;
    let grey = rgb(0xc6c6c2);
    for (var k = 0; k < 2; k++) {
        let o = select(vec2(0.16, -0.08) + vec2(0.05 * sways(1.1), 0.0), vec2(-0.30, 0.16), k == 0);
        let q = v - o;
        let b = select(vec2(0.50, 0.36), vec2(0.42, 0.28), k == 0);
        if (abs(q.x - 0.03) < b.x && abs(q.y + 0.03) < b.y) { c *= 0.55; }
        if (abs(q.x) < b.x && abs(q.y) < b.y) {
            c = grey;
            if (q.x + q.y * 0.0 > b.x - 0.02 || q.y < 0.02 - b.y) { c = rgb(0x7d7d7a); }
            if (q.y > b.y - 0.13 && q.y < b.y - 0.02 && abs(q.x) < b.x - 0.03) {
                c = mix(rgb(0x0a1c7a), bar, 0.35);
                if (q.x > b.x - 0.12) { c = grey; }
            }
            if (q.y < b.y - 0.16 && q.y > 0.05 - b.y && abs(q.x) < b.x - 0.05) {
                c = vec3(0.98);
                let i = floor((q.x + b.x) / 0.075);
                let h = (0.16 + 0.75 * noise(T * 3.0 * (0.6 + hash(vec2(i, 2.0))) + i * 7.3, i)) * (2.0 * b.y - 0.25);
                if (k == 1 && fract((q.x + b.x) / 0.075) < 0.72 && q.y + b.y - 0.07 < h) { c = mix(rgb(0x1f7a78), bar, step(0.3, h)); }
            }
        }
    }
    return c * (0.92 + 0.08 * sin(v.y * 190.0));
}

fn space(uv: vec2<f32>) -> vec3<f32> {
    let paper = s.ink[0].rgb;
    let accent = s.ink[2].rgb;
    // Where one stands, where one looks, and how close it is.
    var from_ = vec3(0.0, 1.9, 6.2);
    var to = vec3(0.0, 0.85, 0.0);
    var near = 3.6;
    var way_ = 0.16 * sways(0.7);
    switch W {
        case 0: { from_ = vec3(0.0, 1.25, 6.4); to = vec3(0.0, 0.92, 0.0); near = 4.2; way_ = 0.5 + 0.12 * sways(0.7); }
        case 1: { from_ = vec3(0.0, 1.8, 6.2); to = vec3(0.0, 0.42, 0.0); near = 3.8; way_ = 0.0; }
        case 2: { from_ = vec3(0.0, 1.7, 6.4); to = vec3(0.1, 0.92, 0.0); near = 4.0; way_ = 0.12 + 0.12 * sways(0.7); }
        case 4: { from_ = vec3(0.0, 4.6, 4.3); to = vec3(0.0, 0.05, 0.02); near = 3.9; way_ = -0.22 + 0.05 * sways(0.7); }
        case 5: { from_ = vec3(0.0, 3.2, 5.6); to = vec3(0.0, 0.62, 0.0); near = 3.7; way_ = 0.35 + 0.10 * sways(0.7); }
        case 8: { from_ = vec3(0.0, 5.2, 3.6); to = vec3(0.0, 0.0, 0.12); near = 4.0; way_ = 0.0; }
        case 9: { from_ = vec3(0.0, 0.5, 6.4); to = vec3(0.0, 0.0, 0.0); near = 3.7; way_ = 0.0; }
        case 12: { from_ = vec3(0.0, 1.9, 6.4); to = vec3(0.0, 1.02, 0.0); near = 4.1; way_ = -0.42 + 0.14 * sways(0.7); }
        case 15: { from_ = vec3(0.0, 1.5, 6.2); to = vec3(0.0, 0.94, 0.0); near = 4.1; way_ = 0.62 + 0.10 * sways(0.7); }
        case 19: { from_ = vec3(0.0, 1.5, 6.4); to = vec3(0.1, 0.92, 0.0); near = 3.7; way_ = 0.0; }
        case 20: { from_ = vec3(0.0, 1.25, 5.2); to = vec3(0.0, 1.02, -0.6); near = 3.5; way_ = 0.10 + 0.05 * sways(0.6); }
        default: { from_ = vec3(0.0, 3.3, 3.9); to = vec3(0.0, 0.34, 0.04); near = 3.2; way_ = 0.34 + 0.05 * sways(0.6); }
    }
    let turned_ = spin(from_.xz, way_);
    let eye = vec3(turned_.x, from_.y, turned_.y);
    let f = normalize(to - eye);
    let r = normalize(cross(f, vec3(0.0, 1.0, 0.0)));
    let ray = normalize(f * near + r * uv.x - cross(r, f) * uv.y);

    // The back wall runs into the ground without an edge.
    let glow = exp(-dot(uv * vec2(0.55, 0.8) + vec2(0.25, 0.25), uv * vec2(0.55, 0.8) + vec2(0.25, 0.25)));
    var ground = paper;
    if (W == 5) { ground = mix(rgb(0x2a1760), rgb(0x170d3a), smoothstep(-0.9, 0.9, uv.y)); }
    if (W == 2) { ground = mix(rgb(0xf0e4ff), rgb(0x2a2038), N); }
    if (W == 9) { ground = paper; }
    if (W == 15) { ground = mix(paper, vec3(0.32, 0.33, 0.35), 0.55); }
    if (W == 8) { ground = mix(rgb(0xf4f3ef), rgb(0x1b1d22), N); }
    if (W == 23) { ground = vec3(0.1); }
    var back = ground * mix(0.88, 1.10, glow) + N * 0.035 * glow;
    if (W == 0) {
        // The red sun behind it.
        let d = length(uv - vec2(0.46, -0.22)) - 0.56;
        back = mix(back, accent * (1.0 - 0.18 * (uv.y + 0.7)), clamp(0.5 - d * U * 50.0 * s.a.y, 0.0, 1.0));
        back += accent * 0.20 * exp(-max(d, 0.0) * 3.2) * step(0.0, d);
    }
    if (W == 9) {
        let g = uv * 26.0;
        let h = hash(floor(g) + 3.0);
        let o = floor(g) + 0.25 + 0.5 * vec2(hash(floor(g)), hash(floor(g) + 9.0));
        back += step(0.80, h) * smoothstep(0.14, 0.0, length(g - o)) * (0.35 + 0.65 * hash(floor(g) + 5.0));
        back += accent * 0.06 * mist(uv * 1.7 + 4.0, 4);
        let q = length(uv * vec2(1.0, 1.9)) - 1.32;
        back = mix(back, accent, 0.35 * clamp(1.0 - abs(q) * 60.0, 0.0, 1.0));
    }

    var t = 2.0;
    var hit = vec2(1.0, -1.0);
    var found = false;
    for (var i = 0; i < 96; i++) {
        hit = map(eye + ray * t);
        if (hit.x < 0.0008 * t) { found = true; break; }
        t += hit.x * 0.92;
        if (t > 16.0) { break; }
    }
    if (!found) { return back; }
    let p = eye + ray * t;
    let m = i32(hit.y);
    let n = normal(p);
    let lamp = normalize(vec3(-0.62, 0.95, 0.70));
    let deep = hollow(p, n);
    let lit = shadow(p + n * 0.004, lamp, 9.0);
    if (m == 0) {
        // Under a thing it is dark, and everywhere else it looks like the wall.
        var c = ground;
        if (W == 15) {
            c *= 0.90 + 0.22 * cloud(p.xz * 34.0);
            let k = spin(p.xz, -0.62);
            if (k.y > 0.92 && k.y < 1.32) { c = mix(rgb(0xd8232f), vec3(0.94), step(0.5, fract(k.x * 1.25))) * mix(1.0, 0.72, N); }
        }
        if (W == 5) {
            let q = abs(fract(p.xz * 1.6) - 0.5);
            c += accent * 0.16 * smoothstep(0.03, 0.0, min(q.x, q.y)) * exp(-0.22 * dot(p.xz, p.xz));
        }
        c *= mix(1.0, mix(0.42, 0.55, N) + mix(0.58, 0.45, N) * lit, 1.0) * mix(0.72, 1.0, deep);
        let far_ = smoothstep(3.0, 7.0, length(p.xz));
        if (W == 19 || W == 1 || W == 12) {
            // A smooth floor mirrors a little.
            c += vec3(0.02 * N);
        }
        return mix(c * mix(0.88, 1.10, glow) + N * 0.035 * glow, back, far_);
    }
    if (W == 12 && m == 2) {
        let v = p.xy - vec2(0.0, 1.27);
        let shine = pow(max(dot(reflect(ray, n), normalize(vec3(-0.5, 0.75, 0.7))), 0.0), 18.0);
        return screen(v / vec2(0.97, 0.67) * vec2(0.86, 0.66)) * smoothstep(1.02, 0.94, max(abs(v.x) / 0.97, abs(v.y) / 0.67)) + 0.22 * shine;
    }
    let o = stuff(m, p, n);
    let bounce = reflect(ray, n);
    let sun_ = max(dot(n, lamp), 0.0) * lit;
    let sky = 0.5 + 0.5 * n.y;
    let rim = pow(1.0 - max(dot(n, -ray), 0.0), 4.0);
    var c = o.c * (0.98 * sun_ + (0.20 + 0.34 * sky) * deep + 0.10 * max(dot(n, normalize(vec3(0.8, 0.1, 0.2))), 0.0));
    if (W == 9) {
        // Only one sun out here.
        let far_sun = normalize(vec3(-0.75, 0.42, 0.62));
        let k = max(dot(n, far_sun), 0.0);
        c = o.c * (1.15 * smoothstep(0.0, 0.9, k) + 0.05);
        if (m == 2) {
            // The planet throws its shadow on the ring.
            let a = p - far_sun * dot(p, far_sun);
            let hid = smoothstep(0.80, 0.70, length(a)) * step(dot(p, far_sun), 0.0);
            c = o.c * mix(0.95, 0.12, hid);
        }
        return c + accent * 0.35 * rim * k;
    }
    if (W == 20) {
        // A lamp of its own for the picture.
        let pool_ = exp(-dot((p.xy - vec2(0.35, 1.45)) * vec2(0.75, 0.62), (p.xy - vec2(0.35, 1.45)) * vec2(0.75, 0.62)) * 1.5);
        c = o.c * (mix(0.50, 0.22, N) * deep * (0.6 + 0.4 * sky) + mix(0.52, 0.85, N) * pool_ * deep + 0.22 * sun_);
    }
    let mirrored = room(bounce) * mix(0.55, 1.0, deep);
    c = mix(c, o.c * mirrored * mix(0.75, 1.0, lit), o.metal);
    c += o.shine * pow(max(dot(bounce, lamp), 0.0), o.hard) * lit * mix(vec3(1.0), o.c, o.metal * 0.6);
    c += rim * (0.14 + 0.30 * o.metal) * deep * mix(1.0, 0.5, N) * o.shine * 2.0 * mix(vec3(1.0), o.c, 0.4);
    if (W == 19) {
        c = mix(c, c * mix(vec3(1.0), accent, 0.35), smoothstep(0.2, -0.6, n.y));
    }
    return c;
}

// --- On a flat ground -------------------------------------------------------------------------------

/// Clear panes over coloured light, which bend what is behind their edges.
fn lights(v: vec2<f32>) -> vec3<f32> {
    let t = T * 0.6;
    var c = mix(rgb(0x2b1b52), rgb(0x3a2470), smoothstep(-50.0, 50.0, v.y));
    c = mix(c, rgb(0xff3d81), exp(-dot(v - vec2(-52.0 + 9.0 * sin(t), -22.0), v - vec2(-52.0 + 9.0 * sin(t), -22.0)) / 1500.0));
    c = mix(c, rgb(0xff9a3d), exp(-dot(v - vec2(-14.0, 44.0 + 6.0 * cos(t)), v - vec2(-14.0, 44.0 + 6.0 * cos(t))) / 1100.0));
    c = mix(c, rgb(0x2f7bff), exp(-dot(v - vec2(56.0, 24.0 - 8.0 * sin(t)), v - vec2(56.0, 24.0 - 8.0 * sin(t))) / 1900.0));
    return mix(c, rgb(0x9b5cff), exp(-dot(v - vec2(30.0, -46.0), v - vec2(30.0, -46.0)) / 1200.0));
}
fn pane(v: vec2<f32>, c: vec3<f32>, m: vec2<f32>, b: vec2<f32>, r: f32) -> vec3<f32> {
    let q = v - m;
    let d = box(q, b, r);
    var o = shade(c, max(box(q - vec2(0.0, 5.0), b, r), 0.0), 16.0, 0.42 * step(0.0, d));
    if (d > 1.0) { return o; }
    let e = vec2(0.4, 0.0);
    let n = normalize(vec2(box(q + e.xy, b, r) - box(q - e.xy, b, r), box(q + e.yx, b, r) - box(q - e.yx, b, r)) + 1e-5);
    let rim = 1.0 - clamp(-d / 9.0, 0.0, 1.0);
    var g = lights(v - n * rim * rim * 26.0 - q * 0.12) * 1.06 + 0.09;
    // Light runs along the upper left edge, and leaves on the lower right one.
    let to = dot(n, normalize(vec2(-0.6, -0.8)));
    g += vec3(0.75) * pow(rim, 5.0) * (max(to, 0.0) + 0.45 * max(-to, 0.0));
    g += vec3(0.10) * smoothstep(0.0, -1.0, (q.x + q.y * 1.3) / b.x) * smoothstep(-2.2, -0.6, (q.x + q.y * 1.3) / b.x);
    return mix(o, g, edge(d * U));
}
fn glass(v: vec2<f32>, half: vec2<f32>) -> vec3<f32> {
    var c = lights(v);
    let k = 3.0 * sways(1.1);
    c = pane(v, c, vec2(-30.0, -10.0 + k), vec2(27.0, 27.0), 13.0);
    c = pane(v, c, vec2(20.0 + k, 14.0), vec2(38.0, 16.0), 16.0);
    let q = v - vec2(-30.0, -10.0 + k);
    c = lay(c, vec3(1.0), four(q, vec2(-5.5, -9.0), vec2(9.0, 0.0), vec2(9.0, 0.0), vec2(-5.5, 9.0)) - 1.4, 0.95);
    let w = v - vec2(20.0 + k, 14.0);
    c = lay(c, vec3(1.0), box(w - vec2(0.0, 0.0), vec2(26.0, 1.5), 1.5), 0.35);
    let far = -4.0 + 14.0 * sways(0.8);
    c = lay(c, vec3(1.0), box(w - vec2(0.5 * (far - 26.0), 0.0), vec2(0.5 * (far + 26.0), 1.5), 1.5), 0.95);
    return lay(c, vec3(1.0), length(w - vec2(far, 0.0)) - 4.4, 1.0);
}

/// A star that bursts out of the page, with dots and lines of speed.
fn burst(v: vec2<f32>, r: f32, deep: f32, n: f32, seed: f32) -> f32 {
    let a = atan2(v.y, v.x) / 6.2831853 * n;
    let i = floor(a);
    let f = abs(fract(a) - 0.5) * 2.0;
    let tip = r * (0.86 + 0.28 * hash(vec2((i + n) % n, seed)));
    return (length(v * vec2(0.80, 1.0)) - mix(tip * deep, tip, 1.0 - f * f * 0.0 - f)) * 0.62;
}
fn comic(v: vec2<f32>, half: vec2<f32>) -> vec3<f32> {
    let ink = rgb(0x111114);
    let m = v - vec2(-6.0, 2.0);
    let a = atan2(m.y, m.x);
    let r = length(m);
    var c = mix(rgb(0x17aef5), rgb(0x63cbfb), step(0.5, fract(a / 6.2831853 * 15.0 + 0.04 * T * H)));
    // Dots that grow towards the corner.
    let g = spin(v, 0.52) / 5.2;
    let size_ = 0.52 * smoothstep(20.0, 105.0, length(v - vec2(-half.x, half.y)) * -1.0 + 125.0);
    c = lay(c, rgb(0x0b74b8), (length(fract(g) - 0.5) - size_) * 5.2, 0.8);
    let pop = 1.0 + 0.10 * H * sin(T * 7.0) * exp(-fract(T * 0.7) * 3.0) + 0.05 * H;
    let s_ = m / pop;
    c = lay(c, ink, burst(s_ - vec2(2.2, 2.6), 46.0, 0.66, 15.0, 1.0), 1.0);
    c = lay(c, ink, burst(s_, 48.4, 0.68, 15.0, 1.0), 1.0);
    c = lay(c, rgb(0xffd22e), burst(s_, 45.0, 0.66, 15.0, 1.0), 1.0);
    c = lay(c, ink, burst(s_, 34.0, 0.66, 12.0, 6.0), 1.0);
    c = lay(c, s.ink[2].rgb, burst(s_, 31.4, 0.64, 12.0, 6.0), 1.0);
    let h = fract(spin(s_, 0.6) / 3.6) - 0.5;
    c = mix(c, rgb(0xffffff), 0.28 * edge((length(h) - 0.55 * smoothstep(8.0, -26.0, s_.x + s_.y)) * 3.6 * U) * edge(burst(s_, 31.4, 0.64, 12.0, 6.0) * U));
    // Two notes in the middle.
    let q = s_ - vec2(-1.0, 1.0);
    var d = min(length((q - vec2(-7.0, 9.0)) * vec2(0.85, 1.05)) - 4.4, length((q - vec2(8.0, 6.0)) * vec2(0.85, 1.05)) - 4.4);
    d = min(d, min(box(q - vec2(-3.4, -1.0), vec2(1.3, 10.0), 0.2), box(q - vec2(11.6, -4.0), vec2(1.3, 10.0), 0.2)));
    d = min(d, four(q, vec2(-4.7, -12.0), vec2(12.9, -15.0), vec2(12.9, -9.0), vec2(-4.7, -6.0)));
    c = lay(c, ink, d - 2.0, 1.0);
    c = lay(c, vec3(1.0), d, 1.0);
    // Somebody says so.
    let b = v - vec2(min(half.x - 24.0, 56.0), -29.0 + 1.5 * sways(4.0));
    var e = length(b * vec2(0.62, 1.0)) - 11.5;
    e = min(e, four(b, vec2(-12.0, 4.0), vec2(-3.0, 9.0), vec2(-19.0, 19.0), vec2(-19.0, 19.0)));
    c = lay(c, ink, e - 1.7, 1.0);
    c = lay(c, vec3(1.0), e, 1.0);
    for (var i = 0; i < 3; i++) { c = lay(c, ink, length(b - vec2(f32(i) * 7.0 - 7.0, 0.0)) - 1.9, 1.0); }
    return c;
}

/// Washed mountains behind each other, a red sun and its light on the water.
fn washed(v: vec2<f32>, half: vec2<f32>) -> vec3<f32> {
    let ink = s.ink[1].rgb;
    let paper = s.ink[0].rgb;
    let grain = mist(v * 0.9, 2) - 0.5;
    var c = paper * (1.0 + 0.05 * grain) - 0.03 * (1.0 - N) * mist(v * 0.05 + 3.0, 3);
    let o = v - vec2(13.0, -17.0);
    let d = length(o) - 15.5 + 1.1 * (cloud(v * 0.35) - 0.5);
    c = mix(c, s.ink[2].rgb, edge(d * U) * (0.90 - 0.22 * mist(v * 0.16, 3)));
    for (var i = 0; i < 4; i++) {
        let f = f32(i);
        let x = v.x + (1.5 + 1.5 * f) * sways(0.5) + f * 60.0;
        let up = 14.0 + 7.0 * f - (26.0 - 4.0 * f) * pow(mist(vec2(x * (0.026 + 0.004 * f), f * 9.0), 4), 1.5) * 1.35;
        let e = v.y - up;
        if (e > -1.0) {
            // Wet at the ridge, and gone further down.
            let dark = (0.24 + 0.19 * f) * exp(-e * (0.055 - 0.006 * f)) * (0.76 + 0.5 * mist(vec2(x * 0.22, v.y * 0.10), 3));
            let line = 0.30 * exp(-abs(e) * 0.9) * (0.3 + 0.2 * f);
            c = mix(c, ink, clamp(dark + line, 0.0, 0.94) * edge(-e * U));
        }
    }
    // Water: a few strokes, and the red in it.
    if (v.y > 34.0) {
        let y = (v.y - 34.0) / 4.0;
        let row_ = floor(y);
        let q = abs(fract(y) - 0.5);
        let w = noise(v.x * 0.05 + row_ * 7.0 + 0.5 * T * H, row_ + 40.0);
        c = mix(c, ink, 0.5 * smoothstep(0.55, 0.85, w) * smoothstep(0.22, 0.05, q));
        c = mix(c, s.ink[2].rgb, 0.65 * smoothstep(0.24, 0.08, q) * smoothstep(14.0 - row_ * 2.0, 4.0, abs(v.x - 13.0 + 5.0 * (w - 0.5))));
    }
    for (var i = 0; i < 3; i++) {
        let f = f32(i);
        let q = v - vec2(-22.0 - 9.0 * f + fract(T * 0.02) * 60.0 * H, -27.0 + 4.0 * abs(f - 1.0) + 2.0 * f);
        let flap = 0.5 + 0.35 * H * sin(T * 7.0 + f);
        c = mix(c, ink, 0.85 * edge((abs(q.y + flap * (2.2 - (abs(q.x) - 2.6) * (abs(q.x) - 2.6) * 0.33)) - 0.42 + max(abs(q.x) - 4.2, 0.0)) * U));
    }
    return c;
}

/// Photos on a page, taped and written on.
fn photo(v: vec2<f32>, c: vec3<f32>, m: vec2<f32>, a: f32, which: i32) -> vec3<f32> {
    let q = turn(v - m, a);
    let b = vec2(21.0, 25.0);
    var o = shade(c, max(box(turn(v - m - vec2(2.0, 3.5), a), b, 1.0), 0.0), 9.0, 0.42);
    o = lay(o, rgb(0xfbf8f1) * (0.98 + 0.03 * cloud(q * 0.7)) * mix(1.0, 0.86, N), box(q, b, 0.8), 1.0);
    let w = q - vec2(0.0, -4.0);
    let inner = box(w, vec2(17.6, 17.4), 0.4);
    if (inner < 1.0) {
        var i = mix(rgb(0x3f7fb8), rgb(0xf5cfa0), smoothstep(-17.0, 6.0, w.y));
        if (which == 1) { i = mix(rgb(0x8d3f5f), rgb(0xf3a65a), smoothstep(-17.0, 9.0, w.y)); }
        i = mix(i, rgb(0xfff2cf), edge((length(w - vec2(6.0, -4.0)) - 4.6) * U));
        let h1 = 3.0 - 7.0 * noise(w.x * 0.10 + f32(which) * 5.0, 2.0);
        i = mix(i, select(rgb(0x2f5a66), rgb(0x5b2a4e), which == 1), edge((h1 - w.y) * U));
        let h2 = 9.0 - 5.0 * noise(w.x * 0.16 + 3.0 + f32(which) * 5.0, 3.0);
        i = mix(i, select(rgb(0x173842), rgb(0x331633), which == 1), edge((h2 - w.y) * U));
        i *= 1.0 - 0.25 * smoothstep(-6.0, 0.0, inner);
        i += 0.10 * smoothstep(3.0, -3.0, abs(w.x + w.y * 0.7 + 8.0) - 5.0);
        o = mix(o, i, edge(inner * U));
    }
    let y = q.y - 19.0 + 0.9 * sin(q.x * 1.5) * exp(-abs(q.x) * 0.04);
    return lay(o, rgb(0x2747c8), max(abs(y) - 0.45, abs(q.x + 1.0) - 10.0), 0.85);
}
fn tape(v: vec2<f32>, c: vec3<f32>, m: vec2<f32>, a: f32, col: vec3<f32>) -> vec3<f32> {
    let q = turn(v - m, a);
    let jag = 0.7 * abs(fract(q.y * 0.8) - 0.5);
    let d = box(q, vec2(9.5 - jag, 3.4), 0.0);
    let o = shade(c, max(box(q - vec2(0.4, 0.9), vec2(9.2, 3.4), 0.0), 0.0), 2.0, 0.25);
    return mix(o, col * (0.94 + 0.10 * cloud(q * vec2(0.4, 2.2))), edge(d * U) * 0.80);
}
fn scrapbook(v: vec2<f32>, half: vec2<f32>) -> vec3<f32> {
    let paper = s.ink[0].rgb;
    var c = paper * (0.96 + 0.07 * mist(v * 0.5, 3));
    // Squared like a school book.
    let g = abs(fract(v / 9.0) - 0.5) * 9.0;
    c = mix(c, s.ink[1].rgb, 0.09 * edge((min(4.5 - g.x, 4.5 - g.y) - 0.22) * U));
    let k = 0.05 * sways(2.2);
    c = photo(v, c, vec2(-27.0, 1.0), 0.13 + k, 1);
    c = photo(v, c, vec2(14.0, 3.0 - 2.0 * H), -0.09 - k, 0);
    c = tape(v, c, vec2(-30.0, -24.0), 0.25 + k, rgb(0xf6cf4a));
    c = tape(v, c, vec2(16.0, -23.0 - 2.0 * H), -0.20 - k, rgb(0xf08a7a));
    // A star and an arrow, by hand.
    let w = v - vec2(52.0, -20.0);
    let a = atan2(w.y, w.x) + 0.3 * sways(3.0);
    let star = length(w) * cos((fract(a / 1.2566371 + 0.25) - 0.5) * 1.2566371 * 0.98 + 0.0) - 6.4 + 3.4 * abs(fract(a / 1.2566371 + 0.25) - 0.5) * 2.0;
    c = lay(c, s.ink[2].rgb, abs(star) - 0.7, 0.9);
    let q = v - vec2(52.0, 14.0);
    let bow = abs(length(q - vec2(2.0, -14.0)) - 16.0);
    c = lay(c, rgb(0x2747c8), max(bow - 0.7, max(-q.y - 4.0, q.x - 9.0)), 0.9);
    let tip = q - vec2(-10.0, -4.0);
    return lay(c, rgb(0x2747c8), min(reach(tip, vec2(0.0), vec2(0.5, 6.0)), reach(tip, vec2(0.0), vec2(6.0, 1.2))) - 0.75, 0.9);
}

/// Rays of gold with bevelled edges, and a cut emerald in the middle.
fn gold(n: vec2<f32>, k: f32) -> vec3<f32> {
    let l = 0.5 + 0.5 * dot(n, normalize(vec2(-0.6, -0.8)));
    let warm = mix(rgb(0x6e4716), rgb(0xc8953c), smoothstep(0.0, 0.55, l));
    return mix(warm, rgb(0xffeebb), smoothstep(0.62, 1.0, l)) * k;
}
fn deco(v: vec2<f32>, half: vec2<f32>) -> vec3<f32> {
    let green = mix(rgb(0x0f4a3c), rgb(0x08291f), N * 0.6);
    var c = green * (1.12 - 0.4 * length(v) / 90.0);
    let m = v - vec2(0.0, 34.0);
    let r = length(m);
    let a = atan2(m.x, -m.y);
    let n = 0.2617994;
    let i = floor(a / n + 0.5);
    let f = a / n + 0.5 - i - 0.5;
    let across = f * n * r;
    let wide = 0.5 * n * r * 0.66;
    let long = select(56.0, 70.0, (i32(i) & 1) == 0) + 2.5 * H * sin(T * 3.0 - abs(i) * 0.7);
    if (abs(a) < 1.75) {
        let d = max(max(abs(across) - wide, r - long), 27.0 - r);
        // Each ray is a roof: light on one side, shade on the other.
        let to = vec2(cos(a), sin(a)) * sign(f);
        let glint = 1.0 + 0.9 * H * exp(-pow((r - fract(T * 0.45) * 95.0) / 7.0, 2.0));
        c = shade(c, max(d, 0.0), 3.0, 0.5);
        c = mix(c, gold(to, (0.62 + 0.38 * smoothstep(20.0, 66.0, r)) * glint), edge(d * U));
        c = lay(c, rgb(0x2b1a06), max(abs(across) - 0.18, d), 0.5);
    }
    // Two arches around it.
    for (var k = 0; k < 2; k++) {
        let d = abs(r - 23.5 + 5.0 * f32(k)) - 1.1;
        c = mix(c, gold(m / max(r, 0.1) * sign(r - 23.5 + 5.0 * f32(k)), 1.0), edge(d * U));
    }
    c = lay(c, green * 0.55, r - 17.2, 1.0);
    // The stone: eight sides, a table, and facets between.
    let q = v - vec2(0.0, 26.0 - 0.0);
    let o = abs(q);
    let e = max(max(o.x - 13.0, o.y - 16.5), (o.x + o.y - 23.5) * 0.7071);
    let deep = clamp(-e / 6.0, 0.0, 1.0);
    var u = vec2(0.0);
    if ((o.x + o.y - 23.5) * 0.7071 > max(o.x - 13.0, o.y - 16.5)) { u = sign(q) * 0.7071; }
    else if (o.x - 13.0 > o.y - 16.5) { u = vec2(sign(q.x), 0.0); }
    else { u = vec2(0.0, sign(q.y)); }
    let l = 0.5 + 0.5 * dot(u, normalize(vec2(-0.6, -0.8)));
    var g = mix(rgb(0x04523c), rgb(0x6ff0bd), l * l) * (0.8 + 0.4 * step(0.5, fract(-e / 3.0)));
    let inside = abs(fract((q.x + q.y * 0.6 + 6.0 * sways(1.2)) / 11.0) - 0.5) * 2.0;
    g = mix(g, mix(rgb(0x0a7a57), rgb(0x9bffd6), smoothstep(0.72, 1.0, inside)), step(0.999, deep));
    c = lay(c, rgb(0xf4d890), e - 1.6, 1.0);
    c = lay(c, g, e, 1.0);
    // Steps at the foot.
    for (var k = 0; k < 3; k++) {
        let y = 41.0 + 3.4 * f32(k);
        c = lay(c, gold(vec2(0.0, -1.0), 0.9 - 0.18 * f32(k)), box(v - vec2(0.0, y), vec2(30.0 + 11.0 * f32(k), 0.8), 0.0), 1.0);
    }
    return c;
}

/// A dark hall, the light of the projector, and people in front of a wide picture.
fn cinema(v: vec2<f32>, half: vec2<f32>) -> vec3<f32> {
    var c = mix(rgb(0x14100f), rgb(0x060505), smoothstep(-50.0, 50.0, v.y));
    let q = v - vec2(0.0, -9.0);
    let b = vec2(min(half.x - 9.0, 66.0), 29.0);
    let d = box(q, b, 1.0);
    let x = q.x + 5.0 * sways(0.4);
    var p = mix(rgb(0x17506a), rgb(0xffb36a), smoothstep(-26.0, 9.0, q.y));
    p = mix(p, rgb(0xff7a45), 0.7 * smoothstep(2.0, 12.0, q.y));
    let o = vec2(x - 15.0, q.y - 2.0);
    p += rgb(0xffcf8a) * 0.5 * exp(-dot(o, o) / 420.0);
    p = mix(p, rgb(0xfff0cc), edge((length(o) - 8.0) * U));
    for (var i = 0; i < 3; i++) {
        let f = f32(i);
        let up = 6.0 + 5.0 * f - (13.0 - 2.0 * f) * mist(vec2((x + 9.0 * f * sways(0.4)) * (0.030 + 0.012 * f) + 7.0 * f, f * 3.0), 3) + 3.0;
        p = mix(p, mix(rgb(0xa8523f), rgb(0x1a1320), (f + 0.6) / 2.6), edge((up - q.y) * U));
    }
    p *= 1.0 - 0.30 * dot(q / b, q / b);
    // Its light falls into the hall.
    c += rgb(0xff9a5c) * 0.23 * exp(-max(d, 0.0) / 13.0);
    c = mix(c, p, edge(d * U));
    let m = v - vec2(half.x + 6.0, -half.y - 22.0);
    let a = atan2(m.y, -m.x);
    let beam = smoothstep(0.42, 0.52, a) * smoothstep(1.12, 0.98, a);
    let dust = 0.55 + 0.9 * mist(v * 0.06 + vec2(T * 0.25, -T * 0.1), 3);
    c += rgb(0xffe9c4) * 0.17 * beam * dust * smoothstep(150.0, 20.0, length(m));
    // Rows of seats, and heads in some of them.
    for (var i = 0; i < 2; i++) {
        let f = f32(i);
        let wide = 15.0 + 5.0 * f;
        let k = floor(v.x / wide + 0.5 * f);
        let u = v.x - (k + 0.5 - 0.5 * f) * wide;
        let y = v.y - 33.0 - 9.0 * f;
        let seat = box(vec2(u, y - 14.0), vec2(wide * 0.43, 14.0), 4.0);
        var body_ = seat;
        if (hash(vec2(k, f + 2.0)) > 0.45) {
            let n = vec2(u - 0.9 * H * sin(T * 0.9 + k * 2.0), y + 4.4);
            body_ = min(body_, min(length(n * vec2(1.12, 1.0)) - 4.4 - f, box(vec2(n.x, n.y - 9.0), vec2(6.5, 5.0), 4.0)));
        }
        let rim = smoothstep(-1.6, 0.0, body_) * smoothstep(3.0, -7.0, y);
        c = lay(c, mix(rgb(0x1b0c0d), rgb(0x070405), f) + rgb(0xff9a5c) * 0.30 * rim * (1.0 - 0.45 * f), body_, 1.0);
    }
    return c;
}

/// A fine watch: brushed dial, raised marks, blue hands with their shadows, polished case.
fn chrono(v: vec2<f32>, half: vec2<f32>) -> vec3<f32> {
    let paper = s.ink[0].rgb;
    var c = paper * (1.06 - 0.24 * length(v + vec2(30.0, 30.0)) / 110.0);
    let r = length(v);
    let a = atan2(v.x, -v.y);
    let l = normalize(vec2(-0.6, -0.8));
    c = shade(c, max(length(v - vec2(4.0, 7.0)) - 41.0, 0.0), 20.0, 0.5);
    // The strap goes on behind it.
    let strap = max(abs(v.x) - 21.0, 34.0 - abs(v.y));
    let hide = mix(rgb(0x3a2417), rgb(0x1a110c), N) * (0.85 + 0.25 * cloud(v * 0.9)) * (1.0 - 0.5 * pow(abs(v.x) / 21.0, 4.0));
    c = lay(c, hide, strap, 1.0);
    c = lay(c, rgb(0xd9c7a4), max(strap, abs(abs(v.x) - 18.0) - 0.28 + 9.0 * step(0.55, fract(v.y / 3.4))), 0.8);
    // Crown.
    c = lay(c, vec3(0.35 + 0.5 * abs(sin(v.y * 2.6))), box(v - vec2(45.5, 0.0), vec2(3.4, 4.6), 1.0), 1.0);
    // The case turns the light three times.
    let to = dot(v / max(r, 0.1), l);
    let bevel = select(to, -to, r < 40.0);
    let steel = 0.36 + 0.56 * smoothstep(-0.4, 1.0, bevel) + 0.20 * pow(abs(sin(a * 2.0 + 0.6)), 14.0);
    c = lay(c, vec3(steel) * vec3(0.98, 1.0, 1.04), r - 43.5, 1.0);
    c = lay(c, vec3(0.05), r - 36.8, 1.0);
    let dark = mix(rgb(0xf3f4f2), rgb(0x18243c), max(N, 0.0));
    let sun_ = 0.80 + 0.42 * pow(abs(cos(a - 0.72 - 0.25 * sways(0.8))), 5.0) + 0.02 * sin(a * 220.0);
    c = lay(c, dark * mix(1.0, sun_, 0.35 + 0.65 * N), r - 36.0, 1.0);
    c = shade(c, max(36.0 - r, 0.0), 5.0, 0.35 * step(r, 36.0));
    let ink = mix(rgb(0x1c222b), rgb(0xe9edf2), N);
    let n = 0.1047198;
    let i = floor(a / n + 0.5);
    let u = (a / n + 0.5 - i - 0.5) * n * r;
    if ((i32(i) + 60) % 5 != 0) { c = lay(c, ink, max(abs(u) - 0.24, abs(r - 32.8) - 1.4), 0.8); }
    let h = a / 0.5235988;
    let k = floor(h + 0.5);
    let w = (h - k) * 0.5235988 * r;
    let mark = max(abs(w) - 1.15, abs(r - 29.2) - 4.6);
    c = shade(c, max(mark, 0.0), 1.6, 0.35 * step(r, 35.0));
    c = lay(c, mix(rgb(0x8c97a4), vec3(1.0), 0.5 + 0.5 * sign(w)), mark, 1.0);
    // A small dial for the seconds.
    let z = v - vec2(0.0, 16.0);
    c = lay(c, dark * 0.86, length(z) - 8.6, 1.0);
    c = lay(c, ink, abs(length(z) - 8.6) - 0.22, 0.6);
    let y = T * 1.0471976;
    c = lay(c, s.ink[2].rgb, reach(z, vec2(0.0), vec2(sin(y), -cos(y)) * 7.0) - 0.42, 1.0);
    for (var j = 0; j < 2; j++) {
        let g = select(-1.02 + T * 0.02, 0.98 + T * 0.24, j == 1);
        let d = vec2(sin(g), -cos(g));
        let long = select(19.0, 30.0, j == 1);
        for (var m = 0; m < 2; m++) {
            let q = v - vec2(1.6, 2.4) * f32(1 - m);
            let along = dot(q, d);
            let side = q.x * d.y - q.y * d.x;
            let fat = select(1.9, 1.5, j == 1) * smoothstep(long, long * 0.72, along) + 0.12;
            let e = max(abs(side) - fat, max(-6.0 - along, along - long));
            if (m == 0) { c *= 1.0 - 0.34 * smoothstep(1.6, -0.6, e); }
            else { c = lay(c, mix(rgb(0x1a3f8f), rgb(0x6fa2ff), step(0.0, side * sign(d.y * l.x - d.x * l.y + 0.01)) * 0.75), e, 1.0); }
        }
    }
    c = lay(c, vec3(0.8), r - 2.3, 1.0);
    c = lay(c, vec3(0.35), r - 0.9, 1.0);
    // Glass over it.
    let shine = smoothstep(2.0, -2.0, abs(v.x + v.y * 0.8 + 21.0) - 7.0) + 0.6 * smoothstep(1.0, -1.0, abs(v.x + v.y * 0.8 + 6.0) - 2.2);
    return c + 0.075 * shine * step(r, 36.0);
}

/// A hand of cards on cloth. The heart on top is the song.
fn card(v: vec2<f32>, c: vec3<f32>, m: vec2<f32>, a: f32, n: i32) -> vec3<f32> {
    // They turn around a point far below, like in a hand.
    let q = turn(v - m, a) - vec2(0.0, -56.0);
    let b = vec2(19.5, 27.5);
    let d = box(q, b, 3.0);
    let far = box(turn(v - m - vec2(2.6, 3.4), a) - vec2(0.0, -56.0), b, 3.0);
    var o = shade(c, max(far, 0.0), 8.0, 0.40);
    if (d > 1.0) { return o; }
    let red = s.ink[2].rgb;
    var g = rgb(0xfdfbf6) * (1.0 - 0.07 * (q.y + 27.0) / 55.0);
    if (n < 0) {
        let k = abs(fract(vec2(q.x + q.y, q.x - q.y) / 6.4) - 0.5);
        let e = box(q, b - 2.6, 1.6);
        let pattern = mix(red * 0.62, mix(red, vec3(1.0), 0.25), smoothstep(0.06, 0.0, min(k.x, k.y) - 0.05));
        g = mix(g, pattern, edge(e * U));
        g = mix(g, vec3(0.98), edge((abs(e + 1.2) - 0.35) * U));
    } else {
        let col = select(rgb(0x17171b), red, (n & 1) == 1);
        g = mix(g, col, edge(suit(q - vec2(0.0, 1.0), n, 10.5) * U));
        let t = vec2(-abs(q.x), -abs(q.y)) * 1.0;
        let up = select(-1.0, 1.0, q.y < 0.0);
        if (q.x * up < 0.0) { g = mix(g, col, edge(suit((q - vec2(-14.2, -20.5) * up) * up, n, 3.2) * U)); }
        // Light on the lacquer.
        g += 0.05 * smoothstep(3.0, -3.0, abs(q.x + q.y * 0.6 + 8.0) - 6.0);
    }
    g *= 1.0 - 0.14 * smoothstep(-0.9, 0.0, d);
    return mix(o, g, edge(d * U));
}
fn cards(v: vec2<f32>, half: vec2<f32>) -> vec3<f32> {
    let cloth = mix(rgb(0x2f5f8f), rgb(0x16304d), N);
    var c = cloth * (0.92 + 0.10 * cloud(v * 2.4) + 0.05 * cloud(v * 0.3)) * (1.16 - 0.42 * length(v + vec2(22.0, 24.0)) / 90.0);
    let foot = vec2(-1.0, 60.0);
    let open_ = 0.235 + 0.075 * H;
    c = card(v, c, foot, open_ * 2.0, -1);
    c = card(v, c, foot, open_ * 1.0, 0);
    c = card(v, c, foot, 0.0, 2);
    c = card(v, c, foot + vec2(0.0, -4.0 * H), -open_ * 1.05, 1);
    return c;
}

/// A record player as a drawing that can be turned.
fn blueprint(v: vec2<f32>, half: vec2<f32>) -> vec3<f32> {
    let paper = mix(rgb(0x2558b0), rgb(0x123a7c), N);
    let ink = rgb(0xeef4ff);
    let red = rgb(0xffb454);
    let lamp = length((v + half * vec2(0.45, 0.5)) / half);
    var c = paper * (1.14 - 0.20 * lamp) + 0.05 * (mist(v * 0.6, 2) - 0.5);
    let g = abs(fract(v / 5.0 + 0.5) - 0.5) * 5.0;
    let g5 = abs(fract(v / 25.0 + 0.5) - 0.5) * 25.0;
    c = mix(c, ink, 0.10 * edge((min(g.x, g.y) - 0.12) * U) + 0.13 * edge((min(g5.x, g5.y) - 0.14) * U));
    let a = 0.62 + H * 0.5 * sin(T * 0.7);
    let k = 0.52;
    let up = 0.854;
    let e = vec2(33.0, 25.0);
    let m = v / 1.12 - vec2(0.0, 1.0);
    // The place on a level of the box that is seen here.
    let low = spin(vec2(m.x, (m.y - 6.0 * up) / k), a);
    let high = spin(vec2(m.x, (m.y + 6.0 * up) / k), a);
    let mid = spin(vec2(m.x, (m.y + 9.0 * up) / k), a);
    let thin = 0.42;
    var line = 1e3;
    var p = array<vec2<f32>, 8>();
    for (var i = 0; i < 4; i++) {
        let q = vec2(select(-e.x, e.x, i == 1 || i == 2), select(-e.y, e.y, i > 1));
        let o = spin(q, -a) * vec2(1.0, k);
        p[i] = o + vec2(0.0, 6.0 * up);
        p[i + 4] = o - vec2(0.0, 6.0 * up);
    }
    var back = 1e3;
    for (var i = 0; i < 4; i++) {
        let j = (i + 1) % 4;
        line = min(line, reach(m, p[i + 4], p[j + 4]));
        // What the box hides is dashed.
        let front = min(p[i].y, p[j].y);
        let d = min(reach(m, p[i], p[j]), reach(m, p[i], p[i + 4]));
        let hid = box(high, e, 0.0) < 0.0;
        if (hid) { back = min(back, d); } else { line = min(line, d); }
    }
    let top_ = box(high, e, 0.0) < 0.0;
    c = mix(c, ink, 0.07 * edge(box(high, e, 0.0) * k * U));
    let w = mid - vec2(-7.0, 0.0);
    let r = length(w);
    let slant = length(vec2(dot(spin(w, -a) / max(r, 0.01), vec2(1.0, 0.0)), dot(spin(w, -a) / max(r, 0.01), vec2(0.0, 1.0)) / k));
    c = mix(c, ink, 0.13 * edge((r - 21.0) / slant * U));
    for (var i = 0; i < 6; i++) {
        let one = select(9.0 + 3.0 * f32(i) - 0.0, 21.0, i == 5);
        c = mix(c, ink, select(0.45, 1.0, i == 5) * edge((abs(r - one) / slant - select(0.22, thin, i == 5)) * U));
    }
    c = mix(c, red, edge((abs(r - 6.0) / slant - thin) * U));
    c = mix(c, ink, edge((r - 1.1) / slant * U));
    // The arm.
    let j = vec2(24.0, -15.0);
    let arm = min(reach(mid, j, vec2(21.0, 6.0)), reach(mid, vec2(21.0, 6.0), vec2(9.0, 12.0)));
    c = mix(c, ink, edge((arm * 0.72 - 0.7) * U));
    c = mix(c, ink, edge((abs(length(mid - j) - 4.0) * 0.72 - thin) * U));
    c = mix(c, ink, edge((line - thin) * U));
    c = mix(c, ink, 0.45 * edge((back - 0.25 + step(0.55, fract((m.x + m.y * 1.7) / 3.4))) * U));
    // How long it is.
    let y = 41.5;
    let n = abs(spin(vec2(e.x, e.y), -a).x) + 0.0;
    let wide = max(abs(p[0].x), abs(p[1].x)) * 1.12;
    c = mix(c, red, edge((reach(v, vec2(-wide, y), vec2(wide, y)) - 0.32) * U));
    let x = vec2(wide - abs(v.x), v.y - y);
    c = mix(c, red, edge((min(reach(x, vec2(0.0), vec2(4.0, -1.7)), reach(x, vec2(0.0), vec2(4.0, 1.7))) - 0.32) * U));
    c = mix(c, red, 0.7 * edge((reach(x, vec2(0.0, -7.0), vec2(0.0, 3.0)) - 0.2) * U));
    // Where there is room: the same from the front and from above, as on a real sheet.
    if (half.x > 100.0) {
        let f = v - vec2(-half.x * 0.62, 2.0);
        var d = abs(box(f - vec2(0.0, 6.0), vec2(34.0, 7.0), 1.2));
        d = min(d, abs(box(f - vec2(-7.0, -3.4), vec2(21.0, 1.6), 0.4)));
        d = min(d, min(abs(box(f - vec2(-24.0, 16.0), vec2(4.0, 2.4), 0.6)), abs(box(f - vec2(24.0, 16.0), vec2(4.0, 2.4), 0.6))));
        d = min(d, min(reach(f, vec2(24.0, -1.0), vec2(24.0, -9.0)), reach(f, vec2(24.0, -9.0), vec2(-2.0, -7.0))));
        c = mix(c, ink, edge((d - thin) * U));
        c = mix(c, ink, 0.5 * edge((max(abs(f.x + 7.0) - 0.2, abs(f.y - 2.0) - 22.0) + step(0.6, fract(f.y / 5.0))) * U));
        let q = v - vec2(half.x * 0.62, 0.0);
        d = abs(box(q, vec2(33.0, 25.0), 1.5));
        let o = length(q - vec2(-7.0, 0.0));
        d = min(d, min(abs(o - 21.0), o - 1.0));
        d = min(d, min(reach(q, vec2(24.0, -15.0), vec2(21.0, 6.0)), reach(q, vec2(21.0, 6.0), vec2(9.0, 12.0))));
        c = mix(c, ink, edge((d - thin) * U));
        c = mix(c, ink, 0.45 * edge((min(abs(o - 17.0), abs(o - 12.5)) - 0.2) * U));
        c = mix(c, red, edge((abs(o - 6.0) - thin) * U));
        c = mix(c, red, 0.8 * edge((max(min(abs(q.y), abs(q.x + 7.0)) - 0.18, o - 27.0) + step(0.62, fract((q.x + q.y) / 6.0))) * U));
    }
    return c;
}

/// A planet over dunes, in two colours and nothing between.
fn dither(at: vec2<f32>, size: vec2<f32>) -> vec3<f32> {
    let cell = max(round(1.7 * s.a.y), 1.0) / s.a.y;
    let i = floor(at / cell);
    let v = ((i + 0.5) * cell - size * 0.5) / U;
    var c = array<i32, 16>(0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5);
    let k = vec2<i32>(i) & vec2(3);
    let step_ = (f32(c[k.y * 4 + k.x]) + 0.5) / 16.0;
    let half = size * 0.5 / U;
    // The night above, lighter towards the horizon.
    var l = 0.10 + 0.34 * smoothstep(-52.0, 34.0, v.y);
    l = max(l, step(0.985, hash(i + 7.0)) * 0.9 * step(v.y, 6.0));
    let q = (v - vec2(6.0, -9.0)) / 27.0;
    let d = dot(q, q);
    var on_ball = false;
    var ground_ = false;
    if (d < 1.0) {
        let n = vec3(q.x, -q.y, sqrt(1.0 - d));
        let a = -0.75 + 0.9 * sways(0.9);
        let sun_ = normalize(vec3(sin(a), 0.55, 0.62 * cos(a)));
        let t = n.x * 1.9 + T * 0.12;
        let crater = mist(vec2(t, n.y * 2.2) * 1.8, 4);
        l = max(dot(n, sun_), 0.0) * 1.15 + 0.03 - 0.45 * smoothstep(0.52, 0.72, crater) * max(dot(n, sun_), 0.0);
        on_ball = true;
    }
    for (var j = 0; j < 3; j++) {
        let f = f32(j);
        let x = v.x + 9.0 * f * 0.2 * sways(0.5);
        let up = 20.0 + 9.0 * f - (13.0 - 2.0 * f) * noise(x * (0.020 + 0.004 * f) + 5.0 * f, f + 1.0);
        if (v.y > up) {
            let g = noise((x + 3.0) * (0.020 + 0.004 * f) + 5.0 * f, f + 1.0) - noise((x - 3.0) * (0.020 + 0.004 * f) + 5.0 * f, f + 1.0);
            l = 0.50 - 2.6 * g + 0.16 * sin((v.y - up) * 1.1 + x * 0.12) - 0.012 * (v.y - up);
            on_ball = false;
            ground_ = true;
        }
    }
    let two = select(s.ink[1].rgb, s.ink[2].rgb, on_ball);
    if (N > 0.5) { return mix(s.ink[0].rgb, two, step(step_, l)); }
    if (on_ball) { return mix(two, s.ink[0].rgb, step(step_, l * 0.86)); }
    return mix(s.ink[1].rgb, s.ink[0].rgb, step(step_, select(1.04 - l * 0.42, 1.10 - l * 1.05, ground_)));
}

/// Water with the sun in it, a ring that floats there, and the edge of the pool.
fn wavy(p: vec2<f32>, t: f32) -> f32 {
    var q = p;
    var all = 0.0;
    for (var i = 0; i < 4; i++) {
        let f = f32(i);
        q += vec2(sin(q.y * 1.35 + t * (0.7 + 0.13 * f) + f * 2.1), cos(q.x * 1.25 - t * 0.6 + f * 1.3)) * 0.62;
        all += 1.0 / (0.32 + 5.2 * abs(sin(q.x * 0.9 + f) * 0.5 + sin(q.y * 1.1 - f) * 0.5));
    }
    return all * 0.25;
}
fn pool(v: vec2<f32>, half: vec2<f32>) -> vec3<f32> {
    let t = T * 1.1 + 3.0;
    let deep = mix(rgb(0x0d8fc4), rgb(0x05507d), N * 0.8);
    let lies = vec2(-6.0 + 3.0 * sways(0.9), -7.0 + 1.6 * sways(1.3));
    let q = v - lies;
    // The tiles on the bottom bend with the water.
    let bent = v + 1.7 * vec2(sin(v.y * 0.16 + t), cos(v.x * 0.14 + t * 0.8));
    let g = abs(fract(bent / 13.0) - 0.5) * 13.0;
    var c = mix(deep, deep * 1.25 + 0.03, 0.5 + 0.5 * sin(v.y * 0.03 + 1.0));
    c = mix(c, c * 0.80, edge((6.5 - max(g.x, g.y) - 0.45) * U) * 0.8);
    c += vec3(0.55, 0.92, 1.0) * 0.52 * smoothstep(0.42, 1.5, wavy(v * 0.075, t)) * mix(1.0, 0.75, N);
    // Its shadow lies on the bottom, further away.
    c *= 1.0 - 0.42 * smoothstep(5.0, -5.0, abs(length(q - vec2(11.0, 15.0)) - 20.5) - 8.0);
    let r = length(q);
    let d = abs(r - 20.5) - 9.5;
    if (d < 1.0) {
        let h = clamp((r - 20.5) / 9.5, -1.0, 1.0);
        let n = normalize(vec3(q / max(r, 0.1) * h, sqrt(max(1.0 - h * h, 0.0))));
        let l = normalize(vec3(-0.55, -0.65, 0.62));
        let a = atan2(q.y, q.x) + 0.35 * sways(0.6) + 0.4;
        let part = fract(a / 6.2831853 * 4.0);
        var ring = mix(rgb(0xfbf7ef), s.ink[2].rgb, smoothstep(0.0, 0.012, part) * smoothstep(0.5, 0.488, part));
        ring *= 0.52 + 0.62 * max(dot(n, l), 0.0);
        ring += 0.75 * pow(max(dot(reflect(vec3(0.0, 0.0, -1.0), n), l), 0.0), 26.0);
        ring += vec3(0.10, 0.22, 0.26) * smoothstep(0.4, 1.0, abs(h)) * wavy(v * 0.075, t);
        c = mix(c, ring, edge(d * U));
    }
    // The edge: a row of small tiles, a rounded stone, and the ground.
    let y = v.y - 33.0;
    let wall = mix(rgb(0x1a5f92), rgb(0x0a3553), N);
    c = mix(c, wall * (0.86 + 0.28 * hash(floor(vec2(v.x, y) / 4.0))) * (1.0 - 0.35 * edge((2.0 - max(abs(fract(v.x / 4.0) - 0.5), abs(fract(y / 4.0) - 0.5)) * 4.0 - 0.25) * U)), edge(-y * U));
    let stone = mix(rgb(0xf0e6d2), rgb(0x8d8474), N * 0.7) * (0.96 + 0.07 * mist(v * 0.7, 3));
    let e = y - 4.0;
    c = mix(c, stone * (0.80 + 0.28 * smoothstep(0.0, 3.0, e)), edge(-e * U));
    let gap = min(abs(fract(v.x / 34.0) - 0.5) * 34.0 - 0.0, abs(e - 11.0));
    return mix(c, stone * 0.72, step(4.0, y) * edge((gap - 0.35) * U) * 0.8);
}

/// Letters of five by six dots.
fn letter(n: i32, p: vec2<f32>) -> f32 {
    //  A          B(space)   I          K          O          P          R          S          T          Y          5          8
    var all = array<i32, 12>(0x1d18fe31, 0, 0x1c42108e, 0x232e4a31, 0x1d18c62e, 0x3d1f4210, 0x3d1f4a51, 0x1f07043e, 0x3e421084, 0x22a21084, 0x3f0f043e, 0x1d17462e);
    let q = p * vec2(5.0, 6.0) - 0.5;
    let i = floor(q);
    let f = q - i;
    var sum = 0.0;
    for (var k = 0; k < 4; k++) {
        let o = vec2(f32(k & 1), f32(k >> 1u));
        let c = vec2<i32>(i + o);
        if (c.x < 0 || c.x > 4 || c.y < 0 || c.y > 5) { continue; }
        let on = f32((all[n] >> u32(29 - c.y * 5 - c.x)) & 1);
        sum += on * mix(1.0 - f.x, f.x, o.x) * mix(1.0 - f.y, f.y, o.y);
    }
    return sum;
}
/// A board of falling letters under a yellow sign.
fn departures(v: vec2<f32>, half: vec2<f32>) -> vec3<f32> {
    let sign_ = mix(rgb(0xf7c21a), rgb(0xe0ab12), N);
    var c = mix(rgb(0x26282c), rgb(0x141518), smoothstep(-50.0, 50.0, v.y));
    c = lay(c, sign_, v.y + 27.0, 1.0);
    c = shade(c, max(v.y + 27.0, 0.0), 6.0, 0.6 * step(-27.0, v.y));
    // A plane that leaves, and where to go.
    let q = v - vec2(-49.0 + 3.0 * sways(1.2), -38.0 - 1.5 * abs(sways(1.2)));
    let w = turn(q, -0.5);
    var d = box(w, vec2(8.4, 1.15), 1.1);
    d = min(d, four(w, vec2(2.6, 0.0), vec2(-3.6, 8.2), vec2(-5.6, 8.2), vec2(-1.8, 0.0)));
    d = min(d, four(w, vec2(2.6, 0.0), vec2(-3.6, -8.2), vec2(-5.6, -8.2), vec2(-1.8, 0.0)));
    d = min(d, four(vec2(w.x, abs(w.y)), vec2(-6.0, 0.0), vec2(-9.4, 3.8), vec2(-10.4, 3.8), vec2(-8.6, 0.0)));
    c = lay(c, rgb(0x15161a), d, 1.0);
    c = lay(c, rgb(0x15161a), box(v - vec2(-12.0, -41.0), vec2(20.0, 2.1), 0.6), 1.0);
    c = lay(c, rgb(0x15161a), box(v - vec2(-18.0, -34.5), vec2(14.0, 1.1), 0.5), 0.7);
    var text = array<i32, 14>(5, 0, 6, 2, 7, 1, 10, 8, 4, 3, 9, 4, 1, 11);
    let cell = vec2(16.6, 29.0);
    let i = floor(vec2(v.x / cell.x + 3.5, (v.y + 17.5) / cell.y));
    if (i.y < 0.0 || i.y > 1.0 || v.y < -17.5) { return c; }
    let m = vec2((i.x - 3.5 + 0.5) * cell.x, -17.5 + (i.y + 0.5) * cell.y);
    let p = v - m;
    let b = cell * 0.5 - vec2(0.9, 1.7);
    let e = box(p, b, 1.8);
    c = lay(c, vec3(0.02), e - 0.9, 1.0);
    var n = 1;
    if (i.x >= 0.0 && i.x < 7.0) { n = text[i32(i.y * 7.0 + i.x)]; }
    // While it is touched the letters fall, one after the other.
    let run = fract(T * 0.22) * 9.0 - i.x * 0.45 - i.y * 0.9;
    var falls = 0.0;
    if (H > 0.02 && T > 0.02 && run > 0.0 && run < 2.4 && i.x >= 0.0 && i.x < 7.0) {
        n = i32(hash(vec2(floor(run * 7.0) + i.x * 3.0, i.y)) * 11.99);
        falls = fract(run * 7.0);
    }
    var flap = mix(rgb(0x33353a), rgb(0x212327), smoothstep(-b.y, b.y, p.y));
    flap *= select(1.0, 0.86, p.y > 0.0) * (1.0 - 0.45 * falls * step(p.y, 0.0));
    let col = select(rgb(0xf7f5ee), sign_, i.x > 5.5);
    let t = letter(n, (p + vec2(5.6, 9.4)) / vec2(11.2, 18.8));
    flap = mix(flap, col * select(0.86, 1.0, p.y < 0.0), smoothstep(0.50 - 0.35 / U, 0.50 + 0.35 / U, t));
    // The gap in the middle, with light on the lower edge.
    flap = mix(flap, vec3(0.03), edge((abs(p.y) - 0.45) * U));
    flap += 0.09 * edge((abs(p.y - 0.95) - 0.28) * U);
    flap = mix(flap, vec3(0.03), edge(box(vec2(abs(p.x) - b.x, p.y), vec2(1.1, 1.9), 0.3) * U));
    return mix(c, flap, edge(e * U));
}

// --- The mountain ----------------------------------------------------------------------------------

fn ridge(x: f32) -> f32 {
    var p = array<vec2<f32>, 9>(vec2(-190.0, 46.0), vec2(-90.0, 37.0), vec2(-50.0, 30.0), vec2(-22.0, 18.0),
        vec2(-4.0, 6.0), vec2(9.0, -14.0), vec2(20.0, -33.0), vec2(33.0, -8.0), vec2(190.0, 34.0));
    var y = 34.0;
    for (var i = 0; i < 8; i++) {
        if (x <= p[i + 1].x) { y = mix(p[i].y, p[i + 1].y, (x - p[i].x) / (p[i + 1].x - p[i].x)); break; }
    }
    let k = min(abs(x - 20.0) / 6.0, 1.0);
    return y - k * (5.0 * (noise(x * 0.13, 3.0) - 0.5) + 2.6 * (noise(x * 0.37, 5.0) - 0.5) + 1.2 * (noise(x * 0.95, 8.0) - 0.5));
}
fn rocks(p: vec2<f32>) -> f32 {
    var q = vec2(p.x, p.y * 0.55 + p.x * 0.25) * 0.085;
    var all = 0.0;
    var a = 0.5;
    for (var i = 0; i < 5; i++) {
        let one = 1.0 - abs(2.0 * cloud(q) - 1.0);
        all += a * one * one;
        q = vec2(q.x * 1.62 - q.y * 1.18 + 3.7, q.x * 1.18 + q.y * 1.62 + 1.3);
        a *= 0.5;
    }
    return all;
}
fn summit(at: vec2<f32>, size: vec2<f32>) -> vec3<f32> {
    let v = (at - size * vec2(0.5, 0.52)) / U;
    var c = mix(mix(rgb(0x5f93d6), rgb(0x0b1230), N), mix(rgb(0xf3d9cf), rgb(0x3a4577), N), smoothstep(-48.0, 26.0, v.y));
    let g = v * 0.36;
    c += N * step(0.93, hash(floor(g) + 3.0)) * smoothstep(0.24, 0.0, length(fract(g) - 0.5)) * smoothstep(10.0, -30.0, v.y);
    c = mix(c, mix(vec3(1.0), rgb(0x55619a), N), 0.5 * smoothstep(0.52, 0.85, mist(vec2(v.x * 0.022 + 0.05 * T * H, v.y * 0.07), 4)) * smoothstep(20.0, -20.0, v.y));
    let white = mix(rgb(0xfdfbfa), rgb(0xa9bbec), N);
    let blue = mix(rgb(0x6d8fc6), rgb(0x2a3768), N);
    for (var i = 0; i < 2; i++) {
        let far = i == 0;
        let up = select(ridge(v.x), 10.0 - 26.0 * pow(mist(vec2(v.x * 0.028 + 8.0, 2.0), 5), 1.3) + 0.05 * abs(v.x), far);
        let d = v.y - up;
        if (d < -1.0) { continue; }
        let p = vec2(v.x, d) + select(0.0, 90.0, far);
        let e = 0.8;
        let slope_ = (rocks(p + vec2(e, 0.0)) - rocks(p - vec2(e, 0.0))) * 1.5 + (rocks(p + vec2(0.0, e)) - rocks(p - vec2(0.0, e))) * 0.8;
        // One side of the top looks at the sun.
        let side = select(0.10 * sign(20.0 + d * 0.35 - v.x) * exp(-d * 0.03), 0.0, far);
        let l = smoothstep(0.18, 0.86, 0.54 + slope_ + side);
        var m = mix(blue, white, l);
        m = mix(m, mix(rgb(0x4b5165), rgb(0x141a35), N), 0.75 * smoothstep(0.24, 0.06, l) * smoothstep(1.0, 5.0, d));
        if (far) { m = mix(m, c, 0.55 + 0.35 * smoothstep(0.0, 30.0, d)); }
        c = mix(c, m, edge(-d * U));
    }
    // The way, red as far as somebody has come.
    let here = -30.0 + 42.0 * H * (0.5 - 0.5 * cos(T * 0.35));
    let y = (ridge(v.x - 0.8) + ridge(v.x + 0.8)) * 0.5;
    let n = sqrt(1.0 + pow((ridge(v.x + 0.8) - ridge(v.x - 0.8)) / 1.6, 2.0));
    let away = abs(v.y - y + 0.5) / n;
    let red = s.ink[2].rgb;
    let dark = mix(rgb(0x16233c), vec3(1.0), N);
    c = lay(c, red, max(away - 0.85, v.x - here), 1.0);
    let dots = fract((v.x - y * 1.3) / 3.6) - 0.5;
    c = lay(c, dark, max(max(away - 0.62, abs(dots) * 3.6 / n * 1.0 - 0.62), max(here + 3.0 - v.x, v.x - 19.4)), 1.0);
    // The flag.
    let f = v - vec2(20.0, ridge(20.0));
    c = lay(c, dark, box(f - vec2(0.0, -6.0), vec2(0.42, 6.5), 0.2), 1.0);
    let wave = 0.9 * sin(f.x * 0.75 - T * 5.0) * f.x / 9.0;
    c = lay(c, red * (1.0 + 0.16 * cos(f.x * 0.75 - T * 5.0)), max(abs(f.y + 9.6 + wave) - 2.9 + 0.08 * f.x, max(0.3 - f.x, f.x - 9.0)), 1.0);
    // Somebody.
    let o = v - vec2(here, ridge(here) - 0.4);
    let leg = 1.3 * sin(T * 6.0) * H + 1.2 * (1.0 - H);
    c = lay(c, dark, min(reach(o, vec2(-leg, 0.0), vec2(0.0, -3.4)), reach(o, vec2(leg, 0.0), vec2(0.0, -3.4))) - 0.55, 1.0);
    c = lay(c, red, reach(o, vec2(0.0, -3.8), vec2(0.7, -6.2)) - 1.1, 1.0);
    c = lay(c, rgb(0xf2b632), reach(o, vec2(-1.5, -4.2), vec2(-1.0, -6.2)) - 0.85, 1.0);
    c = lay(c, rgb(0xf6d9b8), length(o - vec2(1.2, -8.4)) - 1.05, 1.0);
    return lay(c, rgb(0xf2b632), max(length(o - vec2(1.1, -8.7)) - 1.25, o.y + 8.5), 1.0);
}

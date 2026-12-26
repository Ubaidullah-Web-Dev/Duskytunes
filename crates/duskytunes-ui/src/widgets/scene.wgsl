// Pictures that are worked out instead of stored: the grounds, light and marks of the interfaces.
// Everything is measured in the window's own pixels, `at` being the place inside the picture.

struct S {
    rect: vec4<f32>,               // x, y, width, height, in screen pixels
    a: vec4<f32>,                  // kind, scale, seconds, corner
    p: vec4<f32>,
    q: vec4<f32>,
    ink: array<vec4<f32>, 8>,
    level: array<vec4<f32>, 8>,
}
@group(0) @binding(0) var<uniform> s: S;

const PI = 3.14159265;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let c = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4(c * vec2(2.0, -2.0) + vec2(-1.0, 1.0), 0.0, 1.0);
}

fn hash(p: vec2<f32>) -> f32 {
    var q = fract(vec3(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}
fn noise(x: f32, row: f32) -> f32 {
    let i = floor(x);
    let f = x - i;
    return mix(hash(vec2(i, row)), hash(vec2(i + 1.0, row)), f * f * (3.0 - 2.0 * f));
}
/// The sound at 0..1 from low to high, eased from band to band.
fn heard(t: f32) -> f32 {
    let x = clamp(t * 32.0 - 0.5, 0.0, 31.0);
    let i = u32(x);
    let j = min(i + 1u, 31u);
    let f = x - f32(i);
    let a = s.level[i / 4u][i % 4u];
    let b = s.level[j / 4u][j % 4u];
    return mix(a, b, f * f * (3.0 - 2.0 * f));
}
fn band(i: i32) -> f32 {
    let j = u32(clamp(i, 0, 31));
    return s.level[j / 4u][j % 4u];
}
fn bass() -> f32 {
    return (s.level[0].x + s.level[0].y + s.level[0].z + s.level[0].w) * 0.25;
}
/// `c` over what is there, both with their own alpha.
fn over(under: vec4<f32>, c: vec4<f32>, a: f32) -> vec4<f32> {
    let k = c.a * clamp(a, 0.0, 1.0);
    let all = k + under.a * (1.0 - k);
    if (all <= 0.0) { return vec4(0.0); }
    return vec4((c.rgb * k + under.rgb * under.a * (1.0 - k)) / all, all);
}
/// Coverage of a shape from the signed distance to its edge.
fn edge(d: f32) -> f32 {
    return clamp(0.5 - d * s.a.y, 0.0, 1.0);
}
fn box(p: vec2<f32>, half: vec2<f32>, r: f32) -> f32 {
    let q = abs(p) - half + r;
    return min(max(q.x, q.y), 0.0) + length(max(q, vec2(0.0))) - r;
}
fn turn(p: vec2<f32>, a: f32) -> vec2<f32> {
    return vec2(p.x * cos(a) + p.y * sin(a), p.y * cos(a) - p.x * sin(a));
}

// --- comic ------------------------------------------------------------------------------------

/// Rays from a point, and printed dots over them. p: centre, how wide a ray is, dots on.
fn rays(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let v = at - s.p.xy * size;
    let wide = s.p.z;
    let t = (atan2(v.x, -v.y) + s.a.z * 0.05) / wide;
    let near = abs(fract(t) - 0.5) - 0.25;
    // The edge between two rays is a pixel wide wherever it is.
    let soft = 1.0 / max(length(v) * wide * s.a.y, 0.5);
    var c = mix(s.ink[0], s.ink[1], smoothstep(-soft, soft, near));
    return over(c, s.ink[2], dots(at) * s.p.w);
}
fn dots(at: vec2<f32>) -> f32 {
    let step = max(s.q.x, 6.0);
    let c = fract(at / step) - 0.5;
    return edge(length(c) * step - step * s.q.y);
}
/// A star with `p.x` points; its inner corners lie at `p.y` of the way out. The points grow with
/// the sound.
fn burst(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let half = size * 0.5;
    let v = at - half;
    let n = s.p.x;
    let line = s.p.z;
    let u = v / half;
    let step = PI / n;
    let t = atan2(u.y, u.x);
    let i = floor(t / step);
    let a0 = i * step;
    let odd = abs(i) % 2.0;
    let which = i + select(0.0, 1.0, odd > 0.5);
    let far = 0.86 + 0.14 * hash(vec2(which + 40.0, 3.0)) * 0.6 + 0.1 * heard(fract((which + 40.0) * 0.137));
    let r0 = select(far, s.p.y, odd > 0.5);
    let r1 = select(s.p.y, far, odd > 0.5);
    let p0 = vec2(cos(a0), sin(a0)) * r0 * half;
    let p1 = vec2(cos(a0 + step), sin(a0 + step)) * r1 * half;
    let e = normalize(p1 - p0);
    let d = dot(v - p0, vec2(e.y, -e.x));
    var c = over(vec4(0.0), s.ink[1], edge(d));
    return over(c, s.ink[0], edge(d + line));
}
/// A tilted sheet with a border and a hard shadow. p: angle, border, shadow; q.xy: its size.
fn sheet(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let v = at - size * 0.5 + s.p.z * 0.5;
    // Without a size of its own it is as large as fits.
    let lean = abs(sin(s.p.x)) * size.yx;
    let half = select(s.q.xy, size - lean - s.p.z - 1.0, s.q.x <= 0.0) * 0.5;
    var c = over(vec4(0.0), s.ink[1], edge(box(turn(v - s.p.z, s.p.x), half, 0.0)));
    c = over(c, s.ink[1], edge(box(turn(v, s.p.x), half, 0.0)));
    return over(c, s.ink[0], edge(box(turn(v, s.p.x), half - s.p.y, 0.0)));
}
/// A speech bubble. p: border, where the tail is, how long, which way it leans.
fn bubble(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let tail = s.p.z;
    let half = vec2(size.x, size.y - tail) * 0.5;
    let v = at - half;
    let line = s.p.x;
    let k = length(v / half);
    let g = length(v / (half * half));
    let d = select((k - 1.0) * k / max(g, 0.0001), -min(half.x, half.y), k < 0.02);
    // The tail: from two points on the lower edge to one below.
    let a = vec2(s.p.y * size.x - half.x, half.y * 0.72);
    let b = a + vec2(tail * 1.05, -tail * 0.12);
    let tip = vec2(a.x + s.p.w * tail, size.y - half.y - line);
    let t = max(side(v, b, tip), max(side(v, tip, a), side(v, a, b)));
    let all = min(d, t);
    var c = over(vec4(0.0), s.ink[1], edge(all));
    return over(c, s.ink[0], edge(all + line));
}
fn side(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let e = normalize(b - a);
    return dot(p - a, vec2(e.y, -e.x));
}
/// Slanted stripes in a rounded bar, filled up to p.x. p.y: the border, p.z: a stripe's width.
fn stripes(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let half = size * 0.5;
    let d = box(at - half, half, half.y);
    var c = over(vec4(0.0), s.ink[2], edge(d));
    let on = edge(d + s.p.y) * edge(at.x - s.p.x * size.x);
    let t = (at.x + at.y * 0.47) / s.p.z;
    let f = fract(t);
    let w = 1.0 / (s.p.z * s.a.y);
    let red = smoothstep(0.66 - w, 0.66 + w, f) * (1.0 - smoothstep(1.0 - w, 1.0, f));
    // Not filled, it is as the paper behind it.
    c.a *= 1.0 - edge(d + s.p.y);
    return over(c, mix(s.ink[0], s.ink[1], red), on);
}

// --- glass ------------------------------------------------------------------------------------

/// Coloured light on a wall: ink 0 is the wall, 1 to 6 shine from around it.
fn light(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    var c = s.ink[0].rgb;
    let u = at / vec2(size.x, max(size.y, 1.0));
    var where_ = array<vec4<f32>, 6>(
        vec4(0.04, 0.06, 0.48, 0.64), vec4(0.98, 0.16, 0.56, 0.80), vec4(0.82, 0.62, 0.50, 0.62),
        vec4(0.06, 0.70, 0.56, 0.74), vec4(0.94, 1.02, 0.56, 0.62), vec4(0.30, 1.04, 0.44, 0.50));
    let up = s.p.x;
    for (var i = 0; i < 6; i++) {
        let w = where_[i];
        let sway = vec2(sin(up * 0.7 + f32(i) * 2.1), cos(up * 0.5 + f32(i) * 1.3)) * 0.05;
        let v = (u - w.xy - sway) / (w.zw * (1.0 + 0.10 * bass()));
        let k = clamp(1.0 - length(v), 0.0, 1.0);
        c = mix(c, s.ink[i + 1].rgb, k * s.ink[i + 1].a);
    }
    // A little grain, or the long gradients show their steps.
    c += (hash(at * s.a.y) - 0.5) / 160.0;
    return vec4(c, 1.0);
}
/// A sheet of glass: brighter towards the light, lit along its upper edge.
fn pane(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let half = size * 0.5;
    let r = min(s.a.w, min(half.x, half.y));
    let d = box(at - half, half, r);
    let t = clamp(dot(at / size, vec2(0.57, 0.82)) / 1.39, 0.0, 1.0);
    let k = mix(mix(s.p.x, s.p.y, smoothstep(0.0, 0.45, t)), s.p.z, smoothstep(0.45, 1.0, t));
    var c = over(s.ink[1], s.ink[0], k);
    let below = box(at - half - vec2(0.0, 1.5), half, r);
    c = over(c, s.ink[0], (1.0 - edge(below)) * 0.35);
    c = over(c, s.ink[0], (1.0 - edge(d + 1.0)) * 0.14);
    c = over(c, s.ink[0], smoothstep(40.0, 0.0, size.y - at.y) * 0.05);
    return vec4(c.rgb, c.a * edge(d));
}
/// Round bars that stand on the floor. p: how many, how wide of their place, the least height.
fn bars(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let n = s.p.x;
    let slot = size.x / n;
    let i = floor(at.x / slot);
    let w = slot * s.p.y;
    let v = heard((i + 0.5) / n);
    let h = max(size.y * mix(s.p.z, 1.0, pow(v, 0.8)), w);
    let c = vec2((i + 0.5) * slot, select(size.y - h * 0.5, size.y * 0.5, s.p.w > 0.5));
    let d = box(at - c, vec2(w, h) * 0.5, w * 0.5 * s.q.x);
    var ink = mix(s.ink[0], s.ink[1], (i + 0.5) / n);
    ink.a *= mix(0.45, 1.0, v);
    return over(vec4(0.0), ink, edge(d));
}

// --- minimal and magazine ----------------------------------------------------------------------

/// One line drawn through the sound.
fn thread(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let t = at.x / size.x;
    let taper = smoothstep(0.0, 0.08, t) * smoothstep(1.0, 0.92, t);
    let f = height(t, size.y) * taper;
    let g = height(t + 1.0 / size.x, size.y) * smoothstep(0.0, 0.08, t + 1.0 / size.x) * smoothstep(1.0, 0.92, t + 1.0 / size.x);
    let y = size.y * 0.5 - f;
    let d = abs(at.y - y) / sqrt(1.0 + (g - f) * (g - f)) - s.p.x * 0.5;
    return over(vec4(0.0), s.ink[0], edge(d));
}
fn height(t: f32, h: f32) -> f32 {
    let x = t * 26.0;
    let up = select(-1.0, 1.0, fract(x * 0.5) < 0.5);
    let hump = sin(fract(x) * PI);
    return up * hump * heard(t) * h * 0.5;
}
/// Thick and thin, like the letters: every note is a stem, the louder the heavier.
fn stems(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let n = s.p.x;
    let slot = size.x / n;
    let i = floor(at.x / slot);
    let w = max(1.0, slot * 0.86 * pow(heard((i + 0.5) / n), 1.15));
    let d = abs(at.x - (i + 0.5) * slot) - w * 0.5;
    return over(vec4(0.0), s.ink[0], edge(d));
}

// --- material ----------------------------------------------------------------------------------

/// A scalloped disc that swells with the sound. p: how many lobes, how deep.
fn cookie(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let half = min(size.x, size.y) * 0.5;
    let v = at - size * 0.5;
    let t = atan2(v.y, v.x) + s.a.z * 0.12;
    let a = s.p.y + 0.05 * bass();
    let r = half * (1.0 - 2.0 * a + 2.0 * a * cos(s.p.x * t)) * (0.94 + 0.06 * bass());
    return over(vec4(0.0), s.ink[0], edge((length(v) - r) * 0.92));
}
/// The timeline as a wave: played part waves, the rest is a line, a bar stands between. The wave
/// lies down towards both ends, so it runs into the bar instead of being cut off by it.
fn wave(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let th = s.p.y;
    let r = th * 0.5;
    let x1 = clamp(s.p.x * size.x, r, size.x - r);
    let mid = size.y * 0.5;
    let gap = th * 1.3;
    let head = r;
    let to = x1 - gap - r;
    let x = clamp(at.x, head, max(to, head));
    let calm = smoothstep(0.0, 26.0, to - x) * smoothstep(0.0, 12.0, x - head);
    let amp = s.p.z * calm;
    let long = 7.0;
    // Two steps towards the nearest point of the curve, or its slopes would be thinner.
    var u = x;
    for (var i = 0; i < 2; i++) {
        let y = mid + amp * sin(u / long - s.q.x);
        let slope = amp / long * cos(u / long - s.q.x);
        u += ((at.x - u) + (at.y - y) * slope) / (1.0 + slope * slope);
        u = clamp(u, head, max(to, head));
    }
    // Beyond its ends the line is round.
    let played = length(at - vec2(u, mid + amp * sin(u / long - s.q.x))) - r;
    var c = over(vec4(0.0), s.ink[0], edge(played) * step(head, to));
    let a = x1 + gap;
    let rest = box(at - vec2((a + size.x) * 0.5, mid), vec2(max((size.x - a) * 0.5, 0.0), r), r);
    c = over(c, s.ink[1], edge(rest) * step(a + th, size.x));
    // Where the song ends.
    c = over(c, s.ink[0], edge(length(at - vec2(size.x - r, mid)) - r * 0.62) * step(a + th * 2.0, size.x));
    let grip = box(at - vec2(x1, mid), vec2(th * 0.42, size.y * 0.5 - 1.0), th * 0.42);
    return over(c, s.ink[0], edge(grip));
}

// --- every interface ---------------------------------------------------------------------------

/// Play (p.x = 0) and pause (1) as one shape: two halves of a triangle that part into two bars.
fn toggle(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let v = at / size * 24.0;
    let k = s.p.x;
    let r = 1.3;
    let a = four(v, mix(vec2(7.3, 5.2), vec2(6.8, 5.6), k), mix(vec2(13.4, 8.75), vec2(8.7, 5.6), k),
                    mix(vec2(13.4, 15.25), vec2(8.7, 18.4), k), mix(vec2(7.3, 18.8), vec2(6.8, 18.4), k));
    let b = four(v, mix(vec2(12.0, 7.93), vec2(15.3, 5.6), k), mix(vec2(18.8, 11.95), vec2(17.2, 5.6), k),
                    mix(vec2(18.8, 12.05), vec2(17.2, 18.4), k), mix(vec2(12.0, 16.07), vec2(15.3, 18.4), k));
    return over(vec4(0.0), s.ink[0], edge((min(a, b) - r) * size.x / 24.0));
}
/// The distance to a shape of four corners that bulges nowhere inwards.
fn four(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, c: vec2<f32>, d: vec2<f32>) -> f32 {
    let near = min(min(reach(p, a, b), reach(p, b, c)), min(reach(p, c, d), reach(p, d, a)));
    let out = max(max(turned(p, a, b), turned(p, b, c)), max(turned(p, c, d), turned(p, d, a)));
    return select(near, -near, out <= 0.0);
}
fn reach(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let e = b - a;
    return length(p - a - e * clamp(dot(p - a, e) / max(dot(e, e), 0.0001), 0.0, 1.0));
}
fn turned(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let e = b - a;
    return (p.x - a.x) * e.y - (p.y - a.y) * e.x;
}

/// How a page is uncovered. p: how far, 0 to 1; the interface; a seed. ink: what covers it, the
/// loud colour, the ink.
/// A click. p: how far (0..1), which interface, where it was; q.x: a number to vary it.
fn tapped(at: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let slow = 1.0 - pow(1.0 - t, 3.0);
    let gone = 1.0 - t;
    let v = at - s.p.zw;
    let d = length(v);
    let a = atan2(v.y, v.x);
    let seed = s.q.x;
    var c = vec4(0.0);
    switch i32(s.p.y) {
        case 1: {
            // Minimal: one thin ring.
            return over(c, s.ink[2], edge(abs(d - 6.0 - slow * 26.0) - 0.6) * gone);
        }
        case 2: {
            // Material: the ripple.
            return over(c, s.ink[2], edge(d - 8.0 - slow * 190.0) * 0.2 * gone);
        }
        case 3: {
            // Glass: a drop falls into it.
            for (var i = 0; i < 3; i++) {
                let u = clamp((t - f32(i) * 0.14) / 0.72, 0.0, 1.0);
                let far = (1.0 - (1.0 - u) * (1.0 - u)) * (44.0 - f32(i) * 11.0);
                let w = (d - far) / 3.2;
                c = over(c, vec4(1.0), exp(-w * w) * 0.6 * (1.0 - u) * step(0.001, u));
            }
            return c;
        }
        case 4: {
            // Magazine: an asterisk that flies apart.
            let n = 8.0;
            let near = (fract(a / (2.0 * PI) * n) - 0.5) * 2.0 * PI / n;
            let p = vec2(cos(near), sin(near)) * d;
            let head = 8.0 + slow * 34.0;
            let tail = 8.0 + t * t * 34.0;
            let q = vec2(p.x - (head + tail) * 0.5, p.y);
            return over(c, s.ink[0], edge(box(q, vec2((head - tail) * 0.5 + 0.6, 1.3), 0.0)));
        }
        case 5: {
            // Arcade: big pixels, moving in steps.
            let far = floor(slow * 6.0) * 7.0 + 6.0;
            let g = (floor(v / 5.0) + 0.5) * 5.0;
            for (var i = 0; i < 8; i++) {
                let w = f32(i) * PI / 4.0;
                let reach = select(far * 0.72, far, i % 2 == 0);
                let q = abs(g - vec2(cos(w), sin(w)) * reach);
                let half = select(2.6, 5.1, t < 0.55);
                let ink = select(s.ink[1], s.ink[0], i % 2 == 0);
                c = over(c, ink, step(max(q.x, q.y), half) * step(t, 0.92));
            }
            return c;
        }
        case 6: {
            // Comic: a small star with a black edge, and lines that fly from it.
            let spike = abs(fract(a / (2.0 * PI) * 9.0 + seed) - 0.5) * 2.0;
            let big = (1.0 - pow(1.0 - min(t * 2.6, 1.0), 3.0)) * 25.0;
            let hole = max(t - 0.3, 0.0) / 0.7 * 34.0;
            let r = big * (0.62 + 0.5 * spike);
            let hollow = edge(hole - d);
            c = over(c, s.ink[2], edge(d - r - 3.0) * hollow);
            c = over(c, s.ink[1], edge(d - r) * hollow);
            let near = (fract(a / (2.0 * PI) * 9.0 + seed + 0.5) - 0.5) * 2.0 * PI / 9.0;
            let start = 26.0 + slow * 16.0;
            let q = vec2(cos(near) * d - start - 5.0 * gone, sin(near) * d);
            return over(c, s.ink[2], edge(box(q, vec2(6.0 * gone, 1.6), 0.0)) * step(0.12, t));
        }
        case 7: {
            // Ink: a blot with a torn edge, and drops around it.
            let torn = (noise(a * 2.4 + 9.0, seed) - 0.5) * 9.0 + (noise(a * 7.0, seed) - 0.5) * 5.0;
            let wet = exp(-max(0.0, t - 0.25) * 4.2) * (1.0 - smoothstep(0.7, 1.0, t));
            c = over(c, s.ink[2], edge(d - slow * 15.0 - torn * slow) * 0.62 * wet);
            for (var i = 0; i < 7; i++) {
                let h = hash(vec2(f32(i), seed));
                let w = f32(i) * 0.9 + h * 1.4;
                let q = vec2(cos(w), sin(w)) * (14.0 + h * 26.0) * slow;
                let ink = select(s.ink[2], s.ink[0], i % 3 == 0);
                c = over(c, ink, edge(length(v - q) - 1.2 - h * 2.4) * wet);
            }
            return c;
        }
        case 8: {
            // Metro: the sign of a station, its bar runs out to both sides.
            let ring = abs(d - 5.0 - slow * 15.0) - 3.4 * gone;
            c = over(c, s.ink[0], edge(ring));
            let bar = box(v, vec2(4.0 + slow * 34.0, 3.0 * gone), 0.0);
            return over(c, s.ink[2], edge(bar) * step(t, 0.97));
        }
        default: {
            // Lithic: chips fly off the stone and fall.
            for (var i = 0; i < 9; i++) {
                let h = hash(vec2(f32(i), seed));
                let k = hash(vec2(f32(i) + 20.0, seed));
                let w = f32(i) * 0.698 + h;
                let fly = vec2(cos(w), sin(w) - 0.35) * (16.0 + 30.0 * k) * slow;
                let q = turn(v - fly - vec2(0.0, t * t * 26.0), w + t * (4.0 + 5.0 * h));
                let half = vec2(1.6 + 2.0 * k, 1.2 + 1.4 * h) * (1.0 - t * t);
                let ink = select(s.ink[2], s.ink[0], i % 3 != 0);
                c = over(c, ink, edge(max(abs(q.x) - half.x, abs(q.y) - half.y)));
            }
            // The octagon of its corners.
            let q = abs(v);
            let ring = max(max(q.x, q.y), (q.x + q.y) * 0.7071) - 5.0 - slow * 20.0;
            return over(c, s.ink[0], edge(abs(ring) - 0.7) * gone * 0.8);
        }
    }
}

/// Distance to the line of the heart icon, taken from its own curves (the right half, the left one
/// mirrors it). `u`: how large one unit of the icon is.
fn heart(p: vec2<f32>, u: f32) -> f32 {
    var h = array<vec2<f32>, 25>(
        vec2(0.000, -6.000), vec2(0.961, -6.880), vec2(1.852, -7.537), vec2(2.688, -8.000),
        vec2(3.481, -8.296), vec2(4.248, -8.454), vec2(5.000, -8.500), vec2(6.188, -8.363),
        vec2(7.257, -7.972), vec2(8.183, -7.359), vec2(8.944, -6.554), vec2(9.515, -5.590),
        vec2(9.875, -4.497), vec2(10.000, -3.306), vec2(9.682, -1.425), vec2(8.826, 0.458),
        vec2(7.578, 2.289), vec2(6.084, 4.012), vec2(4.491, 5.569), vec2(2.944, 6.907),
        vec2(1.589, 7.968), vec2(1.219, 8.201), vec2(0.826, 8.367), vec2(0.417, 8.467),
        vec2(0.000, 8.500)
    );
    let q = vec2(abs(p.x), p.y) / u;
    var d = 1.0e6;
    var inside = false;
    for (var i = 0; i < 24; i++) {
        let a = h[i];
        let b = h[i + 1];
        let e = b - a;
        let w = q - a - e * clamp(dot(q - a, e) / dot(e, e), 0.0, 1.0);
        d = min(d, dot(w, w));
        if ((a.y > q.y) != (b.y > q.y) && q.x < a.x + e.x * (q.y - a.y) / e.y) { inside = !inside; }
    }
    return select(sqrt(d), -sqrt(d), inside) * u;
}
/// The full heart, as large as the outline around it.
fn body(p: vec2<f32>, u: f32, big: f32) -> f32 {
    return heart(p / big, u) * big - 0.75 * u;
}
/// Both halves of a broken heart: how far apart, how tilted, how far they fell.
fn broken(p: vec2<f32>, u: f32, gap: f32, tilt: f32, fell: f32) -> f32 {
    var d = 1.0e6;
    for (var i = 0; i < 2; i++) {
        let side = f32(i) * 2.0 - 1.0;
        let q = turn(p - vec2(side * gap, fell), side * tilt);
        let zig = (abs(fract(q.y / (u * 6.4) + 0.2) - 0.5) * 2.0 - 0.5) * u * 4.0;
        d = min(d, max(body(q, u, 1.0), -side * (q.x - zig)));
    }
    return d;
}

/// A song is liked, or not any more. p: time, interface, size of the icon, 1 for liked, seed.
/// Inks: liked, the empty outline, then those of a click. It ends exactly on the resting icon.
fn hearted(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let u = s.p.z / 24.0;
    let up = s.p.w > 0.5;
    let seed = s.q.x;
    let v = at - size * 0.5;
    let d = length(v);
    let a = atan2(v.y, v.x);
    let gone = 1.0 - t;
    let slow = 1.0 - pow(gone, 3.0);
    let soft = t * t * (3.0 - 2.0 * t);
    let full = s.ink[0];
    let empty = over(vec4(0.0), s.ink[1], edge(abs(heart(v, u)) - 0.75 * u));
    var c = empty;
    switch i32(s.p.y) {
        case 1: {
            // Minimal: it fills from the bottom, and one thin ring leaves.
            let k = select(1.0 - soft, soft, up);
            c = over(c, full, edge(max(body(v, u, 1.0), u * (10.0 - 20.0 * k) - v.y)));
            if (up) { c = over(c, full, edge(abs(d - u * (12.0 + 20.0 * slow)) - 0.6) * gone); }
            return c;
        }
        case 2: {
            // Material: it springs up from a scalloped cookie that opens behind it.
            if (!up) {
                let dip = 1.0 - 0.2 * sin(min(t * 1.4, 1.0) * PI);
                c = over(vec4(0.0), s.ink[1], edge(abs(heart(v / dip, u)) * dip - 0.75 * u));
                return over(c, full, edge(max(body(v, u, dip), d - u * 14.0 * (1.0 - slow))));
            }
            let lobe = 1.0 + 0.09 * cos(9.0 * (a + slow * 1.2));
            let wide = u * 25.0 * (1.0 - pow(1.0 - min(t * 1.7, 1.0), 3.0));
            c = over(vec4(0.0), full, edge(d / lobe - wide) * 0.3 * (1.0 - smoothstep(0.35, 0.95, t)));
            c = over(c, s.ink[1], edge(abs(heart(v, u)) - 0.75 * u) * (1.0 - min(t * 5.0, 1.0)));
            return over(c, full, edge(body(v, u, max(1.0 - exp(-7.0 * t) * cos(13.0 * t), 0.02))));
        }
        case 3: {
            // Glass: it fills like a glass, the surface swings until it is calm.
            let k = select(1.0 - soft, soft, up);
            let swing = sin(v.x / u * 0.42 + t * 15.0) * 2.4 * u * sin(t * PI);
            let top = u * (11.0 - 22.0 * k) + swing;
            let fill = max(body(v, u, 1.0), top - v.y);
            c = over(c, full, edge(fill));
            c = over(c, vec4(1.0), edge(max(fill, v.y - top - 1.6 * u)) * 0.5 * sin(t * PI));
            if (up) {
                for (var i = 0; i < 2; i++) {
                    let w = clamp((t - 0.25 - f32(i) * 0.16) / 0.59, 0.0, 1.0);
                    let far = (d - u * (11.0 + 23.0 * w)) / (u * 1.8);
                    c = over(c, full, exp(-far * far) * 0.55 * (1.0 - w) * step(0.001, w));
                }
            }
            return c;
        }
        case 4: {
            // Magazine: inked in one slanted pass, with the strokes of an asterisk around it.
            let front = v.x + v.y * 0.45 - u * (34.0 * slow - 17.0);
            c = over(c, full, edge(max(body(v, u, 1.0), select(-front, front, up))));
            if (up) {
                let near = (fract(a / (2.0 * PI) * 12.0) - 0.5) * PI / 6.0;
                let head = 14.0 + slow * 18.0;
                let tail = 14.0 + t * t * 18.0;
                let q = vec2(cos(near) * d - (head + tail) * 0.5 * u, sin(near) * d);
                let long = vec2((head - tail) * 0.5 * u + 0.3, 0.05 * s.p.z * gone + 0.3);
                c = over(c, s.ink[4], edge(box(q, long, 0.0)) * step(0.06, t) * step(t, 0.97));
            }
            return c;
        }
        case 5: {
            // Arcade: large pixels in few steps. Unliked, they drop out of it one by one.
            let g = max(round(s.p.z / 9.0), 2.0);
            let beat = floor(t * 9.0);
            var p = (floor(v / g) + 0.5) * g;
            if (t > 0.88) {
                return select(empty, over(vec4(0.0), full, edge(body(v, u, 1.0))), up);
            }
            if (!up) {
                for (var i = 0; i < 7; i++) {
                    let q = p - vec2(0.0, f32(i) * g);
                    let when = 1.0 + floor(hash(floor(q / g) + seed) * 6.0);
                    let row = max(beat - when, 0.0);
                    if (f32(i) == row && body(q, u, 1.0) < 0.0) { c = over(c, full, 1.0 - row / 7.0); }
                }
                return c;
            }
            let big = select(select(1.0, 1.25, beat < 5.0), 0.7, beat < 1.0);
            let far = u * (15.0 + floor(slow * 6.0) * 3.4);
            for (var i = 0; i < 8; i++) {
                let w = f32(i) * PI / 4.0;
                let q = abs(p - floor(vec2(cos(w), sin(w)) * far / g) * g);
                let half = select(0.6, 1.1, t < 0.5) * g;
                c = over(c, select(s.ink[3], full, i % 2 == 0), step(max(q.x, q.y), half));
            }
            let blink = select(full, vec4(1.0), beat == 1.0 || beat == 3.0);
            return over(c, blink, step(body(p, u, big), 0.0));
        }
        case 6: {
            // Comic: it jumps out of a star. Unliked, it breaks.
            if (!up) {
                let k = max(t - 0.12, 0.0) / 0.88;
                let q = broken(v, u, u * (0.4 + 6.0 * k), k * 0.8, u * k * k * 24.0);
                let still = 1.0 - smoothstep(0.7, 1.0, t);
                c = vec4(empty.rgb, empty.a * smoothstep(0.3, 0.9, t));
                c = over(c, s.ink[4], edge(q - 1.4) * still);
                return over(c, full, edge(q) * still);
            }
            let spike = abs(fract(a / (2.0 * PI) * 11.0 + seed) - 0.5) * 2.0;
            let r = u * 30.0 * (1.0 - pow(1.0 - min(t * 3.0, 1.0), 3.0)) * (0.6 + 0.45 * spike);
            let hollow = edge(max(t - 0.4, 0.0) / 0.5 * u * 34.0 - d);
            c = over(vec4(0.0), s.ink[4], edge(d - r - 2.2) * hollow);
            c = over(c, s.ink[3], edge(d - r) * hollow);
            let big = max(1.0 + 0.55 * exp(-5.0 * t) * cos(15.0 * t) - exp(-22.0 * t), 0.05);
            let q = turn(v, 0.35 * exp(-4.5 * t) * sin(17.0 * t));
            let h = body(q, u, big);
            c = over(c, s.ink[4], edge(h - 2.0) * (1.0 - smoothstep(0.7, 1.0, t)));
            return over(c, full, edge(h));
        }
        case 7: {
            // Ink: a wet brush touches the paper and the heart soaks it up.
            let torn = (noise(a * 2.1 + 9.0, seed) - 0.5) * 9.0 + (noise(a * 6.0, seed) - 0.5) * 4.0;
            if (!up) {
                let wet = edge(max(body(v, u, 1.0), u * (slow * 19.0 - 3.0 + torn * 0.7) - d));
                return over(c, full, wet * (1.0 - 0.6 * t));
            }
            let from_tip = length(v - vec2(-3.0, 4.0) * u);
            let soak = from_tip - u * (slow * 25.0 + torn * gone);
            c = over(c, full, clamp(0.5 - soak / (u * 2.5), 0.0, 1.0) * edge(body(v, u, 1.0)));
            let dry = exp(-max(0.0, t - 0.2) * 4.5) * (1.0 - smoothstep(0.75, 1.0, t));
            for (var i = 0; i < 9; i++) {
                let h = hash(vec2(f32(i), seed));
                let w = f32(i) * 0.7 + h;
                let q = vec2(cos(w), sin(w)) * u * (12.0 + 17.0 * h) * (0.4 + 0.6 * slow);
                c = over(c, full, edge(length(v - q) - u * (0.6 + 1.5 * h)) * dry);
            }
            return c;
        }
        case 8: {
            // Metro: the doors of the heart close, and the sign of a station rings around it.
            let k = select(slow, 1.0 - min(soft * 1.7, 1.0), up);
            c = over(c, full, edge(max(body(v, u, 1.0), k * u * 11.0 - abs(v.x))));
            if (up) {
                let hit = max(t - 0.42, 0.0) / 0.58;
                let out = 1.0 - pow(1.0 - hit, 3.0);
                let on = step(0.001, hit) * step(hit, 0.98);
                c = over(c, s.ink[2], edge(abs(d - u * (13.0 + 9.0 * out)) - u * 1.9 * (1.0 - hit)) * on);
                let bar = box(vec2(abs(v.x) - u * (18.0 + 8.0 * out), v.y), u * vec2(6.0, 1.7) * (1.0 - hit), 0.0);
                c = over(c, full, edge(bar) * on);
            }
            return c;
        }
        default: {
            // Lithic: two halves of stone slide together, and chips fly from the seam.
            if (!up) {
                let k = max(t - 0.1, 0.0) / 0.9;
                let q = broken(v, u, u * (0.35 + 3.2 * k), k * 0.45, u * k * k * 20.0);
                c = vec4(empty.rgb, empty.a * smoothstep(0.25, 0.85, t));
                return over(c, full, edge(q) * (1.0 - smoothstep(0.55, 1.0, t)));
            }
            let come = min(t / 0.34, 1.0);
            let hit = max(t - 0.34, 0.0) / 0.66;
            if (come < 1.0) {
                let q = broken(v, u, u * 13.0 * (1.0 - come * come), 0.0, 0.0);
                return over(c, full, edge(q) * come);
            }
            let fly = 1.0 - pow(1.0 - hit, 3.0);
            for (var i = 0; i < 10; i++) {
                let h = hash(vec2(f32(i), seed));
                let k = hash(vec2(f32(i) + 20.0, seed));
                let side = f32(i % 2) * 2.0 - 1.0;
                let way = vec2(side * (6.0 + 18.0 * h), -16.0 + 20.0 * k) * fly;
                let q = turn(v - (way + vec2(0.0, hit * hit * 20.0)) * u, h * 6.0 + hit * 5.0);
                let half = u * vec2(1.0 + 1.1 * k, 0.8 + 0.8 * h) * (1.0 - hit * hit);
                let ink = select(s.ink[4], full, i % 3 != 0);
                c = over(c, ink, edge(max(abs(q.x) - half.x, abs(q.y) - half.y)) * step(hit, 0.98));
            }
            let big = 1.0 + 0.16 * exp(-7.0 * hit) * cos(hit * 16.0) * (1.0 - hit);
            c = over(c, full, edge(body(v, u, big)));
            let seam = broken(v, u, 0.0, 0.0, 0.0);
            let shine = (1.0 - edge(seam + 0.7)) * edge(body(v, u, 1.0)) * exp(-hit * 6.0);
            return over(c, vec4(1.0), shine * 0.8 * (1.0 - hit));
        }
    }
}

fn open(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let slow = 1.0 - pow(1.0 - t, 3.0);
    let veil = s.ink[0];
    let v = at - size * 0.5;
    switch i32(s.p.y) {
        case 1: {
            // Minimal: one thin line goes across and leaves the page behind it.
            let x = slow * (size.x + 4.0) - 2.0;
            let c = vec4(veil.rgb, veil.a * step(x, at.x));
            return over(c, s.ink[2], edge(abs(at.x - x) - 1.0) * (1.0 - t));
        }
        case 2: {
            // Material: a scalloped hole grows from the middle, a second tone around it.
            let far = length(size) * 0.62;
            let lobe = 1.0 + 0.045 * cos(12.0 * (atan2(v.y, v.x) + t * 0.9));
            let d = length(v) / lobe;
            let r = slow * far;
            let ring = 90.0 * (1.0 - t);
            var c = vec4(s.ink[1].rgb, 0.42 * (1.0 - t) * edge(r - d));
            c = over(c, veil, edge(r + ring - d));
            return c;
        }
        case 3: {
            // Glass: light runs over the sheets.
            let u = (at.x + at.y * 0.45) / (size.x + size.y * 0.45) - (slow * 1.7 - 0.35);
            let k = exp(-u * u * 90.0) * 0.34 + exp(-(u + 0.13) * (u + 0.13) * 900.0) * 0.2;
            return vec4(vec3(1.0), k * (1.0 - t));
        }
        case 4: {
            // Magazine: a leaf is turned, its shadow on the page under it.
            let lean = (at.y / size.y - 0.5) * 120.0 * sin(slow * PI);
            let x = (1.0 - slow) * (size.x + 140.0) - 70.0 + lean;
            let d = at.x - x;
            let fold = clamp(1.0 + d / 90.0, 0.0, 1.0);
            let leaf = mix(veil.rgb, vec3(0.5), 0.34 * fold * fold);
            let shadow = vec4(vec3(0.0), 0.3 * exp(-max(d, 0.0) / 46.0) * (1.0 - t));
            return over(shadow, vec4(leaf, veil.a), edge(d));
        }
        case 5: {
            // Arcade: it falls apart into large pixels.
            let g = floor(at / 32.0);
            let when = hash(g + s.p.z) * 0.6 + 0.4 * g.x * 32.0 / size.x;
            if (when < t * 1.05) { return vec4(0.0); }
            return select(veil, s.ink[1], when < t * 1.05 + 0.07 && t > 0.02);
        }
        case 6: {
            // Comic: printed dots that shrink from left to right.
            let q = turn(at, 0.42);
            let m = fract(q / 30.0) - 0.5;
            let k = clamp(1.75 - t * 2.6 + at.x / size.x * 0.85, 0.0, 1.0);
            let c = mix(s.ink[1], veil, smoothstep(0.55, 0.95, k));
            return vec4(c.rgb, c.a * edge((length(m) - k * 0.74) * 30.0));
        }
        case 7: {
            // Ink: a blade goes through it, and the halves slide apart.
            let a = -0.32 + 0.1 * sin(s.p.z);
            let along = v.x * cos(a) + v.y * sin(a);
            let across = v.y * cos(a) - v.x * sin(a);
            let q = along / size.x + 0.5;
            let apart = clamp((t - 0.24) / 0.76, 0.0, 1.0);
            let far = apart * apart * (3.0 - 2.0 * apart) * length(size) * 0.62;
            let rough = (noise(along * 0.045, 2.0) - 0.5) * 26.0 * min(apart * 6.0, 1.0);
            let d = abs(across) - far - rough;
            var c = vec4(veil.rgb, veil.a * edge(-d));
            // The cut edge is wet.
            c = over(c, s.ink[2], edge(abs(d - 2.0) - 2.5) * step(0.001, apart) * (1.0 - apart));
            // The light on the blade, thin at both ends.
            let head = t / 0.26;
            let on = step(q, head) * smoothstep(head - 1.1, head, q);
            let thin = 3.6 * sin(clamp(q, 0.0, 1.0) * PI) * (1.0 - smoothstep(0.24, 0.5, t));
            c = over(c, s.ink[1], edge(abs(across) - thin * 2.2) * on * 0.8);
            return over(c, s.ink[2], edge(abs(across) - thin * 0.8) * on);
        }
        case 8: {
            // Metro: lines are drawn across, each with a station at its head, and take the page along.
            let n = 5.0;
            let i = floor(at.y / size.y * n);
            let late = abs(i - 2.0) * 0.07 + 0.05 * hash(vec2(i, s.p.z));
            let u = clamp((t - late) / (1.0 - late), 0.0, 1.0);
            let x = (1.0 - pow(1.0 - u, 2.6)) * (size.x + 120.0) - 60.0;
            var c = vec4(veil.rgb, veil.a * edge(x - at.x));
            let y = at.y - (i + 0.5) * size.y / n;
            let ink = select(s.ink[2], s.ink[1], i32(i) % 2 == 0);
            let tail = max(x - size.x * 0.55 * (1.0 - u), -40.0);
            c = over(c, ink, edge(reach(vec2(at.x, y), vec2(min(tail, x), 0.0), vec2(x, 0.0)) - 7.0) * step(u, 0.995));
            let head = length(vec2(at.x - x, y));
            c = over(c, s.ink[2], edge(head - 17.0));
            return over(c, veil, edge(head - 10.0));
        }
        default: {
            // Lithic: two slabs with toothed edges are pushed apart.
            let tooth = select(-7.0, 7.0, fract(at.y / 44.0) < 0.5);
            let side = sign(v.x + 0.001);
            let gap = slow * (size.x * 0.5 + 30.0);
            let d = abs(v.x + tooth * side) - gap;
            var c = vec4(veil.rgb, veil.a * edge(-d));
            // Its edge is in the shade.
            c = over(c, s.ink[2], step(0.0, d) * exp(-max(d, 0.0) / 40.0) * 0.12 * (1.0 - t));
            return over(c, s.ink[1], edge(abs(d) - 1.0) * (1.0 - t));
        }
    }
}
/// The trace of a blade from the left edge to the right. p: how far, how much it falls.
fn blade(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let q = at.x / size.x;
    let slope = s.p.y * size.y / size.x;
    // It is drawn in a slight curve.
    let bend = (q - 0.5) * (q - 0.5) * size.y * 0.16;
    let y = size.y * 0.5 + (at.x - size.x * 0.5) * slope + bend;
    let across = (at.y - y) / sqrt(1.0 + slope * slope);
    let head = t * 2.4;
    let on = step(q, head) * smoothstep(head - 1.25, head - 0.1, q);
    let thin = sin(clamp(q, 0.0, 1.0) * PI) * (1.0 - smoothstep(0.45, 1.0, t));
    let wide = min(size.y * 0.05, 5.0) * thin;
    var c = vec4(s.ink[1].rgb, s.ink[1].a * 0.55 * on * thin * exp(-abs(across) / (wide * 3.0 + 0.5)));
    c = over(c, s.ink[1], edge(abs(across) - wide) * on);
    return over(c, s.ink[0], edge(abs(across) - wide * 0.45) * on);
}

// --- arcade ------------------------------------------------------------------------------------

/// A landscape in large pixels whose hills are the sound. p: ground height, sun's radius, where
/// the sun stands, where the runner is (or -1); q: a pixel, night, rain (-1 in a skin, 2 in a skin
/// with rain), seed.
/// ink 0..5 the sky from the top, 6 and 7 the hills; the sun wears level-free ink 5 made lighter.
fn land(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let px = s.q.x;
    let g = floor(at / px);
    let w = floor(size.x / px);
    let h = floor(size.y / px);
    let floor_y = h - s.p.x;
    let tall = ceil(floor_y / 6.0);
    // The sky, its bands woven into each other.
    let row = min(floor(g.y / tall), 5.0);
    var i = i32(row);
    let into = g.y - row * tall;
    if (into >= tall - 1.0 && (g.x + g.y) % 2.0 < 0.5) { i = min(i + 1, 5); }
    if (into == tall - 3.0 && g.x % 4.0 < 0.5) { i = min(i + 1, 5); }
    var c = s.ink[i].rgb;
    if (s.q.y > 0.5 && g.y < floor_y * 0.45 && hash(g + s.q.w * 17.0) > 0.9955) {
        let blink = step(0.25, fract(hash(g.yx) * 7.0 + s.a.z * 0.4));
        c = mix(c, vec3(1.0), 0.35 + 0.65 * blink);
    }
    // The sun, cut into slices towards its foot.
    let sun = vec2(floor(s.p.z * w), floor(floor_y * 0.6));
    let r = s.p.y;
    let v = g - sun;
    if (dot(v, v) <= r * r && !(s.q.y > 0.5 && v.y > r * 0.15 && ((v.y + 100.0) % 5.0) < 1.5)) {
        c = mix(s.ink[5].rgb, vec3(1.0, 0.97, 0.72), 0.72);
    }
    let k = 1.0 + 0.9 * heard(clamp(g.x / w, 0.0, 1.0));
    let f = 2.6 / min(w, 200.0);
    let x = floor(g.x * 0.5) * 2.0;
    let far = floor(abs(sin(x * f + s.q.w)) * h * 0.2 * k + abs(sin(x * f * 2.7 + 1.0)) * h * 0.08);
    if (g.y >= floor_y - far - 3.0) { c = s.ink[6].rgb; }
    let f2 = 4.0 / min(w, 200.0);
    let near = floor(abs(sin(x * f2 + s.q.w * 2.0)) * h * 0.12 * k + abs(sin(x * f2 * 2.7 + 1.0)) * h * 0.048);
    if (g.y >= floor_y - near - 3.0) { c = s.ink[7].rgb; }
    if (s.q.z > 0.5) {
        let fall = g + vec2(0.0, -floor(s.a.z * 60.0));
        if (hash(vec2(g.x, floor(fall.y / 9.0))) > 0.955 && (fall.y % 9.0 + 9.0) % 9.0 < 3.0 && g.y < floor_y) { c = mix(c, vec3(0.86, 0.9, 1.0), 0.6); }
    }
    if (g.y >= floor_y) {
        // In a skin the ground takes its colours from the hills and the sky.
        let skin = s.q.z < -0.5 || s.q.z > 1.5;
        let soil = select(vec3(0.541, 0.294, 0.227), s.ink[7].rgb * 0.6, skin);
        let stones = select(vec3(0.361, 0.176, 0.173), s.ink[7].rgb * 0.4, skin);
        let shade = select(vec3(0.122, 0.604, 0.388), mix(s.ink[5].rgb, s.ink[7].rgb, 0.5), skin);
        let grass = select(vec3(0.294, 0.878, 0.541), s.ink[5].rgb, skin);
        c = soil;
        if (hash(vec2(floor(g.x / 3.0), g.y) + 5.0) > 0.93 && g.y > floor_y + 5.0) { c = stones; }
        if (g.y < floor_y + 4.0) { c = shade; }
        if (g.y < floor_y + 3.0) { c = select(grass, vec3(0.545, 0.612, 0.698), s.q.z > 0.5 && !skin); }
    }
    if (s.p.w >= 0.0) { c = life(c, g, w, floor_y); }
    return vec4(c, 1.0);
}
fn life(under: vec3<f32>, g: vec2<f32>, w: f32, ground: f32) -> vec3<f32> {
    var c = under;
    let run = s.p.w;
    // Coins, which hop with the notes above them.
    let x0 = run + 16.0;
    if (g.x >= x0 && g.x < w - 20.0) {
        let n = floor((g.x - x0) / 14.0);
        let v = g - vec2(x0 + n * 14.0, ground - 20.0 - floor(sin(n * 1.1) * 4.0 + 5.0) - floor(band(i32(n) % 32) * 9.0));
        if (v.x >= 0.0 && v.x < 6.0 && v.y >= 0.0 && v.y < 6.0) {
            let corner = (v.x < 1.0 || v.x > 4.0) && (v.y < 1.0 || v.y > 4.0);
            if (!corner) { c = vec3(1.0, 0.824, 0.247); }
            if (v.x > 1.0 && v.x < 3.0 && v.y > 0.0 && v.y < 5.0) { c = vec3(1.0); }
        }
    }
    // The flag at the end.
    let q = g - vec2(w - 12.0, ground - 46.0);
    if (q.x == 0.0 && q.y >= 0.0 && q.y < 46.0) { c = vec3(1.0); }
    if (q.x >= -12.0 && q.x < 0.0 && q.y >= 1.0 && q.y < 9.0) { c = vec3(1.0, 0.302, 0.427); }
    // The runner: eight wide, eleven high, see `runner`.
    let hop = floor(bass() * 5.0);
    let u = g - vec2(run, ground - 11.0 - hop);
    if (u.x >= 0.0 && u.x < 8.0 && u.y >= 0.0 && u.y < 11.0) {
        let k = runner(i32(u.x), i32(u.y));
        if (k == 1) { c = vec3(0.102, 0.102, 0.165); }
        if (k == 2) { c = vec3(0.91, 0.271, 0.184); }
        if (k == 3) { c = vec3(1.0, 0.824, 0.247); }
        if (k == 4) { c = vec3(0.961, 0.788, 0.627); }
        if (k == 5) { c = vec3(1.0); }
        if (k == 6) { c = vec3(0.184, 0.357, 0.847); }
    }
    return c;
}
fn runner(x: i32, y: i32) -> i32 {
    // A digit a pixel, from the left.
    var rows = array<i32, 11>(111100, 1222210, 31222213, 31044013, 1444410, 555500, 4555540, 4055040, 666600, 600600, 1100110);
    var v = rows[y];
    for (var place = 7 - x; place > 0; place--) { v = v / 10; }
    return v % 10;
}
/// Grass with a river on either side, and trees where p.x..p.y (a row's pitch and offset) leaves
/// room between the stops of a map.
fn map(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let px = s.q.x;
    let g = floor(at / px);
    let w = floor(size.x / px);
    let y = g.y + s.p.z;
    let bank = (11.0 + 4.0 * sin(y / 9.0) + 2.0 * sin(y / 4.0)) * 0.55;
    if (g.x < bank || g.x > w - bank) {
        let c = select(s.ink[2], s.ink[2] * 1.12, (y + floor(s.a.z * 3.0) + floor(g.x * 0.5)) % 7.0 < 1.0);
        return vec4(c.rgb, 1.0);
    }
    if (g.x < bank + 3.0 || g.x > w - bank - 3.0) { return s.ink[3]; }
    var c = s.ink[0].rgb;
    let n = hash(floor(vec2(g.x * 0.5, y)));
    if (n > 0.95) { c = s.ink[1].rgb; }
    if (n < 0.04) { c = mix(s.ink[0].rgb, vec3(1.0), 0.14); }
    // Trees on a grid, each a little off its place.
    let cell = vec2(15.0, s.p.x / 3.0);
    let id = floor(vec2(g.x, y + s.p.y) / cell);
    let row = id.y - floor(id.y / 3.0) * 3.0;
    if (row > 1.5 && hash(id + 3.0) > 0.35 && g.x > bank + 10.0 && g.x < w - bank - 14.0) {
        let o = floor(vec2(hash(id) * 6.0, hash(id.yx + 9.0) * max(cell.y - 13.0, 1.0)));
        let v = vec2(g.x, y + s.p.y) - id * cell - o;
        if (v.x >= 3.0 && v.x < 5.0 && v.y >= 8.0 && v.y < 12.0) { c = vec3(0.42, 0.247, 0.165); }
        if ((v.x >= 1.0 && v.x < 7.0 && v.y >= 4.0 && v.y < 8.0) || (v.x >= 0.0 && v.x < 8.0 && v.y >= 5.0 && v.y < 7.0)) { c = s.ink[4].rgb; }
        if (v.x >= 2.0 && v.x < 6.0 && v.y >= 0.0 && v.y < 5.0) { c = mix(s.ink[4].rgb, s.ink[0].rgb, 0.4); }
    }
    return vec4(c, 1.0);
}

// --- ink ---------------------------------------------------------------------------------------

/// Mountains behind mountains, washed out towards their feet, a sun, birds, mist. The ridges rise
/// with the sound. ink 0 brush, 1 paper, 2 seal. p: layers, seed, mist, fade; q: the sun, and the
/// width the ranges are measured by.
fn hills(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let h = size.y;
    var c = vec4(s.ink[0].rgb, 0.0);
    if (s.q.z > 0.0) {
        let d = length(at - s.q.xy) - s.q.z * (1.0 + 0.05 * bass());
        c = over(c, s.ink[2], edge(d + (noise(atan2(at.y - s.q.y, at.x - s.q.x) * 9.0, 2.0) - 0.5) * 1.6) * 0.92);
    }
    let layers = i32(s.p.x);
    for (var l = 0; l < layers; l++) {
        let lf = f32(l);
        let b = h * (0.34 + 0.13 * lf);
        let am = h * (0.30 - 0.025 * lf);
        let y = b - am * ridge(at.x, lf) - am * 0.22 * heard(clamp(at.x / size.x, 0.0, 1.0)) * (0.4 + 0.3 * lf);
        let a = 0.14 + 0.15 * lf;
        if (at.y > y) {
            let t = clamp((at.y - (b - am)) / (am + h * 0.2), 0.0, 1.0);
            let k = select(mix(a, a * 0.55, t / 0.45), mix(a * 0.55, 0.0, (t - 0.45) / 0.55), t > 0.45);
            c = over(c, vec4(s.ink[0].rgb, 1.0), k * s.ink[0].a);
        }
        let grain = 0.6 + 0.8 * noise(at.x * 0.4, lf + 7.0);
        c = over(c, vec4(s.ink[0].rgb, 1.0), edge(abs(at.y - y) - 0.7 * grain) * a * 0.7 * s.ink[0].a);
    }
    if (s.q.z > 0.0) {
        for (var i = 0; i < 3; i++) {
            let f = f32(i);
            let z = 16.0 - 3.0 * f;
            let o = s.q.xy + vec2(-s.q.z * (2.75 - 0.5 * f), -6.0 + 22.0 * (f - 1.0) * select(1.0, -1.0, i == 1));
            let v = (at - o) / z;
            if (abs(v.x) < 1.0) {
                let y = -0.42 * pow(abs(v.x), 0.6) * (1.0 + 0.3 * sin(s.a.z * 3.0 + f)) + 0.1 * v.x;
                c = over(c, s.ink[0], edge((abs(v.y - y) * z) - 1.1) * 0.8);
            }
        }
    }
    // Mist where words stand, and the paper coming back at the foot.
    let u = at / size;
    let veil = smoothstep(0.35, 0.5, u.x) * (1.0 - smoothstep(0.75, 1.0, u.x)) * smoothstep(0.30, 0.42, u.y);
    c.a *= 1.0 - veil * s.p.z;
    c.a *= 1.0 - smoothstep(0.70, 1.0, u.y) * s.p.w;
    return c;
}
fn ridge(x: f32, l: f32) -> f32 {
    let u = x / s.q.w * (2.2 + l * 0.5);
    let seed = s.p.y + l * 7.3;
    var y = 0.0;
    var a = 1.0;
    var q = 1.0;
    for (var n = 0; n < 6; n++) {
        y += a * (1.0 - 2.0 * abs(fract(u * q + seed * f32(n + 1) * 0.37) - 0.5));
        a *= 0.47;
        q *= 2.03;
    }
    return y - 0.75;
}
/// The hairs of a brush: how much ink is left `along` 0..1 of the stroke, `across` -0.5..0.5.
fn hairs(along: f32, across: f32, many: f32, seed: f32, dry: f32) -> f32 {
    var a = 0.0;
    for (var k = 0; k < 3; k++) {
        let f = f32(k);
        let n = many * (0.6 + 0.45 * f);
        let x = (across + 0.5) * n + f * 0.37;
        let id = floor(x);
        let r = vec3(hash(vec2(id, seed + f)), hash(vec2(id + 90.0, seed + f)), hash(vec2(id, seed + f + 50.0)));
        let e = 1.0 - abs(across) * 1.6;
        let ends = 1.0 - r.x * r.x * 0.26 * (1.35 - e);
        let starts = r.y * 0.012;
        var ink = smoothstep(0.5, 0.18 + 0.2 * r.z, abs(x - id - 0.5)) * (0.35 + 0.65 * r.y * e);
        ink *= smoothstep(starts - 0.004, starts + 0.004, along) * (1.0 - smoothstep(ends - 0.01, ends, along));
        if (along > 0.55) {
            ink *= smoothstep(dry * (along - 0.55), dry * (along - 0.55) + 0.2, noise(along * 26.0, id + seed * 3.0 + f * 40.0) + 0.12);
        }
        a = a + ink * (1.0 - a);
    }
    return a;
}
/// A circle in one stroke; the hairs spread where it is loud. p: radius, thickness, how far round,
/// seed.
fn enso(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let v = at - size * 0.5;
    var t = atan2(v.y, v.x) + 1.3;
    if (t < 0.0) { t += 2.0 * PI; }
    let along = t / s.p.z;
    if (along > 1.0) { return vec4(0.0); }
    let r = s.p.x * (1.0 + 0.025 * sin(t * 2.0 + 1.0));
    let loud = heard(abs(fract(t / PI) * 2.0 - 1.0));
    let wide = s.p.y * (1.0 + 0.55 * loud);
    let across = (length(v) - r) / wide;
    if (abs(across) > 0.5) { return vec4(0.0); }
    return vec4(s.ink[0].rgb, s.ink[0].a * hairs(along, across, wide * 0.9, s.p.w, 1.5));
}
/// A straight stroke. p: how far it goes, thickness, seed; the sound makes it swell.
fn stroke(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let long = max(s.p.x * size.x, 1.0);
    let along = at.x / long;
    if (along > 1.0) { return vec4(0.0); }
    let wide = s.p.y * (0.62 + 0.42 * sin(along * 3.0)) * (1.0 + 0.9 * heard(at.x / size.x));
    let y = size.y * 0.5 + sin(at.x / 70.0 + s.p.z) * s.p.y * 0.09;
    let across = (at.y - y) / max(wide, 1.0);
    if (abs(across) > 0.5) { return vec4(0.0); }
    return vec4(s.ink[0].rgb, s.ink[0].a * hairs(along, across, max(wide * 0.9, 5.0), s.p.z, 1.2));
}

// --- metro -------------------------------------------------------------------------------------

/// The timeline as a line with stations, and the train on it. p: where the front of the train is,
/// how thick the line is, how tall the train, where the first station is; q: where the last one is,
/// how many minutes lie between them, how far the doors are open, 1 for a line without stations.
/// ink: the line behind the train, the line ahead, outlines, inside a station, the body, the light.
fn track(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let front = s.p.x;
    let half = s.p.y * 0.5;
    let y = size.y - s.p.y * 1.15;
    let v = vec2(at.x, at.y - y);
    let far = select(s.q.x, size.x + 40.0, s.q.w > 0.5);
    var c = over(vec4(0.0), s.ink[1], edge(reach(v, vec2(-40.0, 0.0), vec2(far, 0.0)) - half));
    c = over(c, s.ink[0], edge(reach(v, vec2(-40.0, 0.0), vec2(max(front, -40.0), 0.0)) - half));
    if (s.q.w < 0.5) {
        let long = max(s.q.x - s.p.w, 1.0);
        // A small station for every minute, or for every few when the song is long.
        let step = long / max(s.q.y, 0.001) * ceil(s.q.y * s.p.y * 3.4 / long);
        let i = max(round((at.x - s.p.w) / step), 1.0);
        let x = s.p.w + i * step;
        if (x < s.q.x - step * 0.4) {
            let d = length(v - vec2(x, 0.0));
            c = over(c, s.ink[2], edge(d - half * 1.18) * select(0.55, 1.0, x <= front));
            c = over(c, s.ink[3], edge(d - half * 0.72));
        }
        for (var k = 0; k < 2; k++) {
            let d = length(v - vec2(select(s.q.x, s.p.w, k == 0), 0.0));
            c = over(c, s.ink[2], edge(d - half * 2.1));
            c = over(c, s.ink[3], edge(d - half * 1.35));
        }
    }
    return train(c, vec2(at.x - front, v.y + half), s.p.z, s.q.z);
}
/// Three carriages. `q`: from the foot of its front, to the left and upwards it is negative.
fn train(under: vec4<f32>, q: vec2<f32>, h: f32, doors: f32) -> vec4<f32> {
    let long = h * 2.55;
    let gap = h * 0.11;
    var c = under;
    if (q.y > 1.0 || q.y < -h * 1.12 || q.x > h * 4.2 || q.x < -3.0 * (long + gap) - 2.0) { return c; }
    let body = s.ink[4];
    let glow = s.ink[5];
    let dark = vec4(mix(body.rgb, vec3(0.05, 0.06, 0.09), 0.86), body.a);
    let grey = vec4(mix(body.rgb, vec3(0.05, 0.06, 0.09), 0.5), body.a);
    if (q.x > 0.0) {
        // The headlight ahead of it. At a station it is turned down.
        let wide = h * 0.07 + q.x * 0.17;
        let beam = (1.0 - smoothstep(wide * 0.2, wide, abs(q.y + h * 0.32))) * (1.0 - q.x / (h * 4.2));
        return over(c, glow, beam * beam * (0.62 - 0.5 * doors));
    }
    for (var i = 0; i < 3; i++) {
        let x = q.x + f32(i) * (long + gap);
        if (x > 1.0 || x < -long - gap - 1.0) { continue; }
        let m = x + long * 0.5;
        // What couples it to the next one.
        if (i < 2) {
            let bellow = box(vec2(x + long + gap * 0.5, q.y + h * 0.5), vec2(gap * 0.5 + h * 0.05, h * 0.3), 0.0);
            c = over(c, grey, edge(bellow));
        }
        // Machines on the roof, bogies and wheels below.
        c = over(c, grey, edge(box(vec2(abs(m) - long * 0.22, q.y + h * 0.99), vec2(h * 0.26, h * 0.05), h * 0.02)));
        let b = abs(m) - long * 0.3;
        c = over(c, dark, edge(box(vec2(b, q.y + h * 0.17), vec2(h * 0.34, h * 0.05), h * 0.02)));
        let w = vec2(abs(b) - h * 0.19, q.y + h * 0.125);
        c = over(c, dark, edge(length(w) - h * 0.125));
        let spoke = turn(w, s.p.x / (h * 0.125));
        c = over(c, grey, edge(max(min(abs(spoke.x), abs(spoke.y)) - h * 0.016, length(w) - h * 0.09)));
        // The body. The first one has a slanted nose.
        var d = box(vec2(m, q.y + h * 0.575), vec2(long * 0.5, h * 0.395), h * 0.09);
        if (i == 0) {
            d = max(d, dot(vec2(x + h * 0.62, q.y + h * 0.97), vec2(0.657, -0.754)));
        }
        let line = max(h * 0.03, 0.8);
        c = over(c, s.ink[2], edge(d));
        let skin = d + line;
        c = over(c, body, edge(skin));
        c = over(c, dark, edge(skin) * 0.16 * smoothstep(-0.5, -0.18, q.y / h));
        c = over(c, s.ink[0], edge(max(skin, abs(q.y + h * 0.33) - h * 0.055)));
        c = over(c, s.ink[0], edge(max(skin, abs(q.y + h * 0.925) - h * 0.022)));
        // Windows with people behind them.
        let end = select(0.0, h * 0.5, i == 0);
        let glass = box(vec2(m + end * 0.5, q.y + h * 0.655), vec2(long * 0.5 - h * 0.13 - end * 0.5, h * 0.185), h * 0.06);
        c = over(c, dark, edge(glass));
        let pitch = h * 0.31;
        let n = floor(m / pitch);
        let u = vec2((fract(m / pitch) - 0.5) * pitch, q.y + h * 0.655);
        let pane = max(box(u, vec2(h * 0.125, h * 0.135), h * 0.035), glass + h * 0.03);
        let seat = hash(vec2(n + 31.0, f32(i) + 2.0));
        c = over(c, glow, edge(pane) * (0.82 + 0.18 * seat));
        if (seat > 0.38) {
            let sits = vec2(u.x + (seat - 0.7) * h * 0.16, u.y - h * 0.03);
            let who = min(length(sits) - h * 0.045, box(sits - vec2(0.0, h * 0.1), vec2(h * 0.07, h * 0.06), h * 0.04));
            c = over(c, dark, edge(max(who, pane)) * 0.72);
        }
        // Two doors, which part at a station.
        let o = abs(m + end * 0.3) - long * 0.2;
        let way = vec2(o, q.y + h * 0.53);
        let hole = box(way, vec2(h * 0.2, h * 0.325), h * 0.03);
        c = over(c, dark, edge(hole - h * 0.02));
        c = over(c, glow, edge(hole + h * 0.02));
        let slid = abs(way.x) - doors * h * 0.15;
        let leaf = max(hole + h * 0.015, -slid + h * 0.006);
        c = over(c, vec4(mix(body.rgb, dark.rgb, 0.1), body.a), edge(leaf));
        let small = box(vec2(slid - h * 0.095, way.y + h * 0.1), vec2(h * 0.055, h * 0.14), h * 0.025);
        c = over(c, dark, edge(max(small, leaf)));
        c = over(c, glow, edge(max(small + h * 0.018, leaf)) * 0.8);
        c = over(c, s.ink[0], edge(max(leaf, abs(q.y + h * 0.33) - h * 0.055)));
        if (i == 0) {
            // The windscreen, its shine, and the lamp.
            let shield = max(d + h * 0.075, max(-(x + h * 0.5), q.y + h * 0.47));
            c = over(c, dark, edge(shield));
            c = over(c, vec4(1.0), edge(max(shield + h * 0.02, abs(x + q.y * 0.5 + h * 0.6) - h * 0.03)) * 0.4);
            c = over(c, glow, edge(length(vec2(x + h * 0.1, q.y + h * 0.3)) - h * 0.055));
        }
        if (i == 2) {
            c = over(c, vec4(1.0, 0.2, 0.15, body.a), edge(length(vec2(x + long - h * 0.1, q.y + h * 0.3)) - h * 0.045));
        }
    }
    return c;
}

fn leg(w: vec3<f32>, p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> vec3<f32> {
    let e = b - a;
    let long = length(e);
    let u = clamp(dot(p - a, e) / (long * long), 0.0, 1.0);
    let d = length(p - a - e * u);
    return vec3(min(w.x, d), select(w.y, w.z + u * long, d < w.x), w.z + long);
}
fn route(under: vec4<f32>, w: vec3<f32>, k: f32, ink: vec4<f32>, way: f32) -> vec4<f32> {
    let half = s.p.z * 0.5;
    var c = over(under, ink, edge(w.x * k - half));
    if (s.a.z > 0.0) {
        // Little trains, longer when the bass is strong.
        let gone = fract((w.y - s.a.z * 74.0 * way) / 460.0) * 460.0;
        let lit = max(w.x * k - half * 0.42, max(-gone, gone - 34.0 - 90.0 * bass()) * k);
        c = over(c, s.ink[4], edge(lit) * 0.92);
    }
    return c;
}
/// Three lines of a map, drawn for a page 1600 wide. Their stations beat with the music.
/// p: where they end below, the scale, how thick. ink: the three lines, outlines, inside.
fn net(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let k = s.p.y;
    let g = at / k;
    let end = max(s.p.x / k, 300.0);
    var w = vec3(1.0e6, 0.0, 0.0);
    w = leg(w, g, vec2(1180.0, -40.0), vec2(1180.0, 70.0));
    w = leg(w, g, vec2(1180.0, 70.0), vec2(1330.0, 220.0));
    w = leg(w, g, vec2(1330.0, 220.0), vec2(1480.0, 220.0));
    w = leg(w, g, vec2(1480.0, 220.0), vec2(1640.0, 380.0));
    var c = route(vec4(0.0), w, k, s.ink[0], 1.0);
    w = vec3(1.0e6, 0.0, 0.0);
    w = leg(w, g, vec2(1640.0, 90.0), vec2(1460.0, 90.0));
    w = leg(w, g, vec2(1460.0, 90.0), vec2(1260.0, 290.0));
    w = leg(w, g, vec2(1260.0, 290.0), vec2(1260.0, end));
    c = route(c, w, k, s.ink[1], 1.0);
    w = vec3(1.0e6, 0.0, 0.0);
    w = leg(w, g, vec2(1390.0, -40.0), vec2(1390.0, 130.0));
    w = leg(w, g, vec2(1390.0, 130.0), vec2(1550.0, 290.0));
    w = leg(w, g, vec2(1550.0, 290.0), vec2(1550.0, end));
    c = route(c, w, k, s.ink[2], -1.0);
    let middle = mix(290.0, end, 0.5);
    var all = array<vec3<f32>, 7>(vec3(1330.0, 220.0, 15.0), vec3(1180.0, 60.0, 11.0), vec3(1550.0, 290.0, 15.0),
        vec3(1390.0, 70.0, 11.0), vec3(1480.0, 220.0, 15.0), vec3(1260.0, middle, 11.0), vec3(1550.0, middle, 11.0));
    for (var i = 0; i < 7; i++) {
        let r = all[i].z * (1.0 + 0.95 * heard(0.05 + f32(i) * 0.13)) * k;
        let d = length(g - all[i].xy) * k;
        c = over(c, s.ink[3], edge(d - r - 2.5));
        c = over(c, s.ink[4], edge(d - r + 2.5));
    }
    return c;
}
/// A ticket: a half circle is cut out on both sides, and small holes run down where it is torn.
/// p: how large the cut is.
fn ticket(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let r = s.p.x;
    var d = box(at - size * 0.5, size * 0.5, 4.0);
    let v = vec2(min(at.x, size.x - at.x), at.y - size.y * 0.5);
    d = max(d, r - length(v));
    let hole = vec2(at.x - size.x + r * 2.4, (fract(at.y / 11.0) - 0.5) * 11.0);
    return over(vec4(0.0), s.ink[0], edge(max(d, 2.1 - length(hole))));
}

@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let scale = s.a.y;
    let at = (pos.xy - s.rect.xy) / scale;
    let size = s.rect.zw / scale;
    var c = vec4(0.0);
    switch i32(s.a.x) {
        case 0: { c = rays(at, size); }
        case 1: { c = over(vec4(0.0), s.ink[0], dots(at)); }
        case 2: { c = burst(at, size); }
        case 3: { c = sheet(at, size); }
        case 4: { c = bubble(at, size); }
        case 5: { c = stripes(at, size); }
        case 6: { c = light(at, size); }
        case 7: { return done(pane(at, size)); }
        case 8: { c = bars(at, size); }
        case 9: { c = thread(at, size); }
        case 10: { c = stems(at, size); }
        case 11: { c = cookie(at, size); }
        case 12: { c = wave(at, size); }
        case 13: { c = land(at, size); }
        case 14: { c = map(at, size); }
        case 15: { c = hills(at, size); }
        case 16: { c = enso(at, size); }
        case 17: { c = toggle(at, size); }
        case 18: { c = open(at, size); }
        case 19: { c = blade(at, size); }
        case 20: { c = stroke(at, size); }
        case 21: { c = tapped(at); }
        case 22: { c = hearted(at, size); }
        case 23: { c = track(at, size); }
        case 24: { c = net(at, size); }
        default: { c = ticket(at, size); }
    }
    if (s.a.w > 0.0) {
        c.a *= edge(box(at - size * 0.5, size * 0.5, min(s.a.w, min(size.x, size.y) * 0.5)));
    }
    return done(c);
}
fn done(c: vec4<f32>) -> vec4<f32> {
    // The part behind the point is how visible the whole picture is.
    let a = c.a * fract(s.a.x) * 2.0;
    return vec4(c.rgb * a, a);
}

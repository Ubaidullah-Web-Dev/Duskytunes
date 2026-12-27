// Pictures that are worked out instead of stored: the grounds, light and marks of the interfaces.
// Everything is measured in the window's own pixels, `at` being the place inside the picture.
//
// This is the start of every book of pictures. `first.wgsl` has those of the first eight interfaces,
// each later interface has its own book, so only what is worn gets compiled. A book has `draw`.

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

@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let scale = s.a.y;
    let at = (pos.xy - s.rect.xy) / scale;
    let size = s.rect.zw / scale;
    let kind = i32(s.a.x);
    var c = draw(kind, at, size);
    if (s.a.w > 0.0 && kind != ROUNDS_ITSELF) {
        c.a *= edge(box(at - size * 0.5, size * 0.5, min(s.a.w, min(size.x, size.y) * 0.5)));
    }
    // The part behind the point is how visible the whole picture is.
    let a = c.a * fract(s.a.x) * 2.0;
    return vec4(c.rgb * a, a);
}

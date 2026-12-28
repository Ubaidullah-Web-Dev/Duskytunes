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
    far: array<vec4<f32>, 8>,      // more numbers
    // Where a picture that stands in space is, for the box that is drawn. 1 at the end of the first
    // row says that it does, at the end of the second one is the scale of the screen.
    pose: array<vec4<f32>, 3>,
}
@group(0) @binding(0) var<uniform> s: S;

const PI = 3.14159265;

struct Seen {
    @builtin(position) pos: vec4<f32>,
    /// The place in the picture, if it stands in space.
    @location(0) at: vec2<f32>,
}
@vertex
fn vs(@builtin(vertex_index) i: u32) -> Seen {
    let c = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    if (s.pose[0].w > 0.5) {
        let p = vec3((c - 0.5) * s.rect.zw, 1.0);
        let w = dot(s.pose[2].xyz, p);
        let at = vec2(dot(s.pose[0].xyz, p), dot(s.pose[1].xyz, p));
        return Seen(vec4(at.x * 2.0 - w, w - at.y * 2.0, 0.0, w), c * s.rect.zw);
    }
    return Seen(vec4(c * vec2(2.0, -2.0) + vec2(-1.0, 1.0), 0.0, 1.0), vec2(0.0));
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
/// The same without a crease or a flat place anywhere, for lines that are drawn through the sound.
fn flows(t: f32) -> f32 {
    let x = clamp(t * 32.0 - 0.5, 0.0, 31.0);
    let i = i32(x);
    let f = x - f32(i);
    let g = 1.0 - f;
    return (band(i - 1) * g * g * g + band(i) * (3.0 * f * f * f - 6.0 * f * f + 4.0)
        + band(i + 1) * (3.0 * g * g * g - 6.0 * g * g + 4.0) + band(i + 2) * f * f * f) / 6.0;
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
/// A box with a small square taken out of every corner.
fn stepped(p: vec2<f32>, half: vec2<f32>, cut: f32) -> f32 {
    let q = abs(p) - half;
    return max(max(q.x, q.y), min(q.x, q.y) + cut);
}
fn turn(p: vec2<f32>, a: f32) -> vec2<f32> {
    return vec2(p.x * cos(a) + p.y * sin(a), p.y * cos(a) - p.x * sin(a));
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

/// The four suits of a deck in the order it is dealt: spade, heart, club, diamond. `r`: half the
/// height.
fn suit(p: vec2<f32>, n: i32, r: f32) -> f32 {
    let q = vec2(abs(p.x), p.y) / r;
    if (n == 3) {
        let a = q.x / 0.74;
        let b = abs(q.y);
        return (a + b - 1.0 + 0.62 * a * b) * 0.56 * r;
    }
    if (n == 1) { return lobes(vec2(q.x, 0.96 - q.y) * 0.57) / 0.57 * r; }
    // The foot of the black ones.
    let t = clamp((q.y - 0.2) / 0.78, 0.0, 1.0);
    let foot = max(max((q.x - 0.055 - 0.36 * t * t * t) * 0.8, q.y - 0.97), 0.1 - q.y);
    if (n == 0) { return min(lobes(vec2(q.x, q.y + 0.98) * 0.71) / 0.71, foot) * r; }
    let balls = min(length(q - vec2(0.0, -0.5)) - 0.46, length(q - vec2(0.5, 0.18)) - 0.46);
    return min(min(balls, length(q - vec2(0.0, 0.0)) - 0.2), foot) * r;
}
/// A heart that stands on its point at zero and is a little higher than one.
fn lobes(p: vec2<f32>) -> f32 {
    if (p.x + p.y > 1.0) { return length(p - vec2(0.25, 0.75)) - 0.35355; }
    let a = p - vec2(0.0, 1.0);
    let b = p - 0.5 * max(p.x + p.y, 0.0);
    return sqrt(min(dot(a, a), dot(b, b))) * sign(p.x - p.y);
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
fn fs(seen: Seen) -> @location(0) vec4<f32> {
    let there = s.pose[0].w > 0.5;
    if (there && any(seen.at > s.rect.zw)) { discard; }
    let scale = select(s.a.y, s.pose[1].w, there);
    let at = select(seen.pos.xy - s.rect.xy, seen.at, there) / scale;
    let size = s.rect.zw / scale;
    let kind = i32(s.a.x);
    var c = draw(kind, at, size);
    if (s.a.w > 0.0 && kind != ROUNDS_ITSELF) {
        c.a *= edge(box(at - size * 0.5, size * 0.5, min(s.a.w, min(size.x, size.y) * 0.5)));
    }
    if (s.a.w < 0.0) { c.a *= edge(stepped(at - size * 0.5, size * 0.5, -s.a.w)); }
    // The part behind the point is how visible the whole picture is.
    let a = c.a * fract(s.a.x) * 2.0;
    return vec4(c.rgb * a, a);
}

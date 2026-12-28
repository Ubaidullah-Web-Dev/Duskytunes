// What stands in the room of the moving lyrics, for every interface.

const ROUNDS_ITSELF = -1;

fn draw(kind: i32, at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let v = at - size * 0.5;
    switch kind {
        case 4: { return slab(v, size); }
        case 5: { return rays(v, size); }
        case 6: { return shaft(at / size); }
        default: { return hoop(v, size); }
    }
}

fn fog(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let k = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), k.x),
               mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), k.x), k.y);
}

/// A box. p: how round, how wide its line is. ink: the box, the line.
fn slab(v: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let half = size * 0.5 - 1.0;
    let d = box(v, half, min(s.p.x, min(half.x, half.y)));
    let c = over(vec4(0.0), s.ink[0], edge(d));
    if (s.p.y <= 0.0) { return c; }
    return over(c, s.ink[1], edge(abs(d + s.p.y * 0.5) - s.p.y * 0.5));
}

/// Light that breaks out behind a word. p: how strong, a number of its own, how far it has turned,
/// how many rays. ink: its colour.
fn rays(v: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let q = v / (size * 0.5);
    let r = length(q);
    if (r >= 1.0) { return vec4(0.0); }
    let a = atan2(v.y, v.x) / 6.2831853 + s.p.z;
    let n = s.p.w;
    // Two rings of rays that turn against each other.
    let one = fog(vec2(fract(a) * n, s.p.y));
    let two = fog(vec2(fract(a * 1.0 - s.p.z * 2.3) * n * 1.7, s.p.y + 9.0));
    // The seam at the back is closed by fading both out there.
    let seam = smoothstep(0.0, 0.03, abs(fract(a) - 0.0)) * smoothstep(0.0, 0.03, 1.0 - fract(a));
    let ray = pow(max(one * two * 1.7, 0.0), 1.6) * mix(0.35, 1.0, seam);
    let fall = (1.0 - r) * (1.0 - r);
    let heart = exp(-r * r * 9.0) * 0.5;
    return vec4(s.ink[0].rgb, s.ink[0].a * s.p.x * clamp(ray * fall * 1.9 + heart, 0.0, 1.0));
}

/// Light that falls in from above. p: how strong, how far it leans, where it swings to, how wide.
fn shaft(q: vec2<f32>) -> vec4<f32> {
    var a = 0.0;
    for (var i = 0; i < 2; i++) {
        let k = f32(i) * 2.0 - 1.0;
        let mid = 0.5 + k * (0.16 + s.p.y * q.y) + s.p.z * q.y;
        let wide = s.p.w * (0.12 + 0.88 * q.y);
        let x = (q.x - mid) / wide;
        a += exp(-x * x * 2.2) * (0.72 + 0.28 * fog(vec2(x * 5.0 + s.p.z * 9.0, k + 3.0)));
    }
    let side = smoothstep(0.0, 0.12, q.x) * smoothstep(0.0, 0.12, 1.0 - q.x);
    let fall = smoothstep(0.0, 0.06, q.y) * (1.0 - q.y) * (1.0 - q.y);
    return vec4(s.ink[0].rgb, s.ink[0].a * s.p.x * clamp(a * fall, 0.0, 1.0) * side);
}

/// A ring. p: how thick, how soft.
fn hoop(v: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let half = min(size.x, size.y) * 0.5;
    let d = abs(length(v) - half + s.p.x * 0.5 + s.p.y + 1.0) - s.p.x * 0.5;
    let light = exp(-max(d, 0.0) * 3.0 / max(s.p.y, 0.01)) * 0.35 * step(0.02, s.p.y);
    return vec4(s.ink[0].rgb, s.ink[0].a * max(edge(d), light));
}

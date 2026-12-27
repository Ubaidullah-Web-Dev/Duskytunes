// A picture of a music video, cut like the cover it stands in for.

struct S {
    rect: vec4<f32>,      // x, y, width, height, in screen pixels
    corners: vec4<f32>,
    more: vec4<f32>,      // scale, opacity, the picture's width by its height, 1 to show it whole
}
@group(0) @binding(0) var<uniform> s: S;
@group(1) @binding(0) var film: texture_2d<f32>;
@group(1) @binding(1) var soft: sampler;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let c = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4(c * vec2(2.0, -2.0) + vec2(-1.0, 1.0), 0.0, 1.0);
}

// As in vendor/iced_wgpu/src/shader/image.wgsl: round, cut, stepped or scalloped.
fn shape(p: vec2<f32>, size: vec2<f32>, c: vec4<f32>) -> f32 {
    if (c.x > 1.0e5) {
        let n = round(c.y / c.x * 100.0);
        if (n > 99.0) {
            let step = c.x - round(c.x / 1.0e6) * 1.0e6;
            let q = abs(p) - size;
            return max(max(q.x, q.y), min(q.x, q.y) + max(step, 0.0));
        }
        let a = c.z / c.x;
        let r = min(size.x, size.y) * (1.0 - 2.0 * a + 2.0 * a * cos(n * atan2(p.y, p.x)));
        return (length(p) - r) * 0.93;
    }
    let half = select(c.yz, c.xw, p.x > 0.0);
    let corner = select(half.y, half.x, p.y > 0.0);
    if (corner < 0.0) {
        let q = abs(p) - size;
        return max(max(q.x, q.y), (q.x + q.y - corner) * 0.70710678);
    }
    let q = abs(p) - size + corner;
    return min(max(q.x, q.y), 0.0) + length(max(q, vec2(0.0))) - corner;
}

@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let at = pos.xy - s.rect.xy;
    let size = s.rect.zw;
    let place = size.x / size.y;
    // How much of the picture its place shows: less than all where it is cut to fill it.
    var part = vec2(min(place / s.more.z, 1.0), min(s.more.z / place, 1.0));
    if (s.more.w > 0.5) {
        part = vec2(max(place / s.more.z, 1.0), max(s.more.z / place, 1.0));
    }
    let uv = (at / size - 0.5) * part + 0.5;
    let inside = all(uv >= vec2(0.0)) && all(uv <= vec2(1.0));
    let c = textureSampleLevel(film, soft, uv, 0.0).rgb * f32(inside);
    // Turned round, or uneven corners end up on the wrong side.
    let d = shape(-2.0 * (at - size / 2.0), size, s.corners * s.more.x * 2.0) / 2.0;
    let a = clamp(0.5 - d, 0.0, 1.0) * s.more.y;
    return vec4(c * a, a);
}

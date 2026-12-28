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

// A film in square dots, as in the same file and `dotting.rs`.
fn unpacked(c: f32) -> vec3<f32> {
    return vec3(floor(c / 65536.0), floor(c / 256.0) % 256.0, c % 256.0) / 255.0;
}
fn order(i: vec2<f32>) -> f32 {
    let x = u32(i.x) & 7u;
    let y = u32(i.y) & 7u;
    let a = x ^ y;
    let v = ((a & 1u) << 5u) | ((y & 1u) << 4u) | ((a & 2u) << 2u) | ((y & 2u) << 1u) | ((a & 4u) >> 1u) | ((y & 4u) >> 2u);
    return (f32(v) + 0.5) / 64.0;
}
fn dots(at: vec2<f32>, size: vec2<f32>, part: vec2<f32>) -> vec4<f32> {
    let cell = max(round(floor((s.corners.x - 3.5e7) / 8000.0) / 4.0 * s.more.x), 1.0);
    let i = floor(at / cell);
    let middle = (i + 0.5) * cell;
    let code = s.corners.w;
    let gain = floor(code / 10000.0) / 33.0;
    let tones = round((s.corners.x - 3.5e7) / 4.0);
    let dark = (floor(tones / 20.0) % 100.0) / 100.0;
    let bend = 0.5 + (tones % 20.0) * 0.075;
    let fades = floor(code / 100.0) % 100.0;
    let limit = order(i);
    let way = floor(fades / 10.0) % 4.0;
    let much = (fades % 10.0) / 10.0;
    let mid = middle / size;
    var there = 1.0;
    if (way == 1.0) {
        there = smoothstep(0.0, much, mid.x) * mix(1.0, smoothstep(1.0, 0.72, mid.y), 0.7) * smoothstep(0.0, 0.16, mid.y);
    } else if (way == 2.0) {
        there = smoothstep(1.0, 1.0 - much, mid.y);
    } else if (way == 3.0) {
        there = 1.0 - smoothstep(1.0 - much, 1.0, 2.0 * length(mid - 0.5));
    }
    let seen = there * s.more.y;
    if (seen < 0.999 && way == 0.0 && seen <= limit) { return vec4(0.0); }
    let uv = (at / size - 0.5) * part + 0.5;
    let whole = textureSampleLevel(film, soft, uv, 0.0).rgb;
    let far = length(middle - size * 0.5) / length(size * 0.5);
    let late = 0.62 * far + 0.36 * order(i.yx + vec2(3.0, 5.0));
    if ((code % 100.0) / 99.0 > late + 0.005) {
        if (seen < 0.999 && seen <= limit) { return vec4(0.0); }
        return vec4(whole, 1.0);
    }
    var sum = vec3(0.0);
    for (var n = 0; n < 4; n++) {
        let by = vec2(f32(n & 1) - 0.5, f32(n >> 1u) - 0.5) * cell * 0.5;
        sum += textureSampleLevel(film, soft, ((middle + by) / size - 0.5) * part + 0.5, 0.0).rgb;
    }
    var grey = clamp((dot(sum * 0.25, vec3(0.2126, 0.7152, 0.0722)) - dark) * gain, 0.0, 1.0);
    grey = pow(grey, bend);
    if (fades >= 40.0) { grey = 1.0 - grey; }
    let on = grey * mix(1.0, seen, f32(way > 0.0)) > limit;
    if (!on && way > 0.0) { return vec4(0.0); }
    return vec4(select(unpacked(s.corners.y), unpacked(s.corners.z), on), 1.0);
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
    if (s.corners.x > 3.3e7 && s.corners.x < 5.0e7) { return dots(at, size, part); }
    let uv = (at / size - 0.5) * part + 0.5;
    let inside = all(uv >= vec2(0.0)) && all(uv <= vec2(1.0));
    let c = textureSampleLevel(film, soft, uv, 0.0).rgb * f32(inside);
    // Turned round, or uneven corners end up on the wrong side.
    let d = shape(-2.0 * (at - size / 2.0), size, s.corners * s.more.x * 2.0) / 2.0;
    let a = clamp(0.5 - d, 0.0, 1.0) * s.more.y;
    return vec4(c * a, a);
}

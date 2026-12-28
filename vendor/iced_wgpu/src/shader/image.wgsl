struct Globals {
    transform: mat4x4<f32>,
    scale_factor: f32,
}

@group(0) @binding(0) var<uniform> globals: Globals;
@group(0) @binding(1) var u_sampler: sampler;
@group(1) @binding(0) var u_texture: texture_2d_array<f32>;

struct VertexInput {
    @builtin(vertex_index) vertex_index: u32,
    @location(0) center: vec2<f32>,
    @location(1) clip_bounds: vec4<f32>,
    @location(2) border_radius: vec4<f32>,
    @location(3) tile: vec4<f32>,
    @location(4) rotation: f32,
    @location(5) opacity: f32,
    @location(6) atlas_pos: vec2<f32>,
    @location(7) atlas_scale: vec2<f32>,
    @location(8) layer: i32,
    @location(9) snap: u32,
    // Duskytunes: for a picture that stands in space (`posing.rs`).
    @location(10) row_x: vec4<f32>,
    @location(11) row_y: vec4<f32>,
    @location(12) row_w: vec4<f32>,
    @location(13) turned: vec4<f32>,
    @location(14) tint: vec4<f32>,
    @location(15) shine: vec4<f32>,
}

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) @interpolate(flat) clip_bounds: vec4<f32>,
    @location(1) @interpolate(flat) border_radius: vec4<f32>,
    @location(2) @interpolate(flat) atlas: vec4<f32>,
    @location(3) @interpolate(flat) layer: i32,
    @location(4) @interpolate(flat) opacity: f32,
    @location(5) uv: vec2<f32>,
    // Duskytunes: 1 if the box is turned with its picture, and the place in the box before that.
    @location(6) @interpolate(flat) tilted: f32,
    @location(7) local: vec2<f32>,
    // Duskytunes: two colours for the picture (`toning.rs`), and how much of them.
    @location(8) @interpolate(flat) dark: vec4<f32>,
    @location(9) @interpolate(flat) light: vec4<f32>,
    // Duskytunes: how far one pixel is in the picture.
    @location(10) @interpolate(flat) pixel: vec2<f32>,
    // Duskytunes: how far it moved (and more to the sides), where its gleam is, its colours, a tint,
    // and how strong and wide the gleam is.
    @location(11) @interpolate(flat) way: vec4<f32>,
    @location(12) @interpolate(flat) turned: vec4<f32>,
    @location(13) @interpolate(flat) tint: vec4<f32>,
    @location(14) @interpolate(flat) shine: vec4<f32>,
}

fn unpacked(c: f32) -> vec3<f32> {
    return vec3(floor(c / 65536.0), floor(c / 256.0) % 256.0, c % 256.0) / 255.0;
}
fn to_linear(c: vec3<f32>) -> vec3<f32> {
    return select(pow((c + 0.055) / 1.055, vec3(2.4)), c / 12.92, c <= vec3(0.04045));
}
/// The picture in its two colours. How bright it is counts as the eye sees it.
fn printed(c: vec4<f32>, input: VertexOutput) -> vec4<f32> {
    if (input.dark.a <= 0.0) { return c; }
    let grey = pow(clamp(dot(c.rgb, vec3(0.2126, 0.7152, 0.0722)), 0.0, 1.0), 1.0 / 2.2);
    let both = to_linear(mix(input.dark.rgb, input.light.rgb, smoothstep(0.02, 0.94, grey)));
    return vec4(mix(c.rgb, both, input.dark.a), c.a);
}

@vertex
fn vs_main(input: VertexInput) -> VertexOutput {
    var out: VertexOutput;

    // Generate a vertex position in the range [0, 1] from the vertex index
    let corner = vertex_position(input.vertex_index);

    let tile = input.tile;
    let center = input.center;

    var corners4 = input.border_radius;
    let dotted = corners4.x > 3.3e7 && corners4.x < 5.0e7;
    out.pixel = input.atlas_scale / (tile.zw * globals.scale_factor);
    if (dotted) {
        // How much of it is clear, and how large a dot is (`dotting.rs`).
        out.dark = vec4(unpacked(corners4.y), (corners4.w % 100.0) / 99.0);
        out.light = vec4(unpacked(corners4.z), max(round(floor((corners4.x - 3.5e7) / 8000.0) / 4.0 * globals.scale_factor), 1.0));
        corners4 = vec4(0.0);
    }
    if (corners4.x > 1.9e7) {
        out.dark = vec4(unpacked(corners4.y), (corners4.w % 100.0) / 99.0);
        out.light = vec4(unpacked(corners4.z), 1.0);
        corners4 = vec4(floor(corners4.w / 100.0) / 4.0);
    }

    if (input.rotation >= 20000.0) {
        let k = globals.scale_factor;
        let half = input.clip_bounds.zw / 2.0;
        let place = input.clip_bounds.xy + half + (corner * 2.0 - 1.0) * (half + 1.0);
        let flat_ = vec3(place, 1.0);
        let at = vec3(dot(input.row_x.xyz, flat_), dot(input.row_y.xyz, flat_), dot(input.row_w.xyz, flat_));
        out.position = globals.transform * vec4(k * at.xy, 0.0, at.z);
        out.uv = input.atlas_pos + (place - tile.xy) / tile.zw * input.atlas_scale;
        out.clip_bounds = k * input.clip_bounds;
        out.border_radius = input.border_radius;
        out.atlas = vec4(input.atlas_pos, input.atlas_pos + input.atlas_scale);
        out.layer = input.layer;
        out.opacity = input.opacity;
        out.tilted = 9.0;
        out.local = k * (place - input.clip_bounds.xy - half);
        out.light = vec4(input.atlas_scale / (tile.zw * k), k * half.y, f32(input.snap));
        out.way = vec4(input.row_x.w, input.row_y.w, input.row_w.w, input.shine.z) * k;
        out.turned = input.turned;
        out.tint = input.tint;
        out.shine = vec4(input.shine.x, input.shine.y * k, 0.0, input.shine.w);
        return out;
    }

    // Duskytunes: the box is turned around its own middle, by the same angle as the picture.
    if (input.rotation > 500.0) {
        let a = input.rotation - 1005.3096;
        let turn = mat2x2<f32>(cos(a), sin(a), -sin(a), cos(a));
        let half = input.clip_bounds.zw / 2.0;
        // One pixel more on every side, so its edges can be smooth.
        let local = (corner * 2.0 - 1.0) * (half + 1.0);
        let place = input.clip_bounds.xy + half + turn * local;
        let flat_place = (place - center) * turn + center;
        out.position = globals.transform * vec4(globals.scale_factor * place, 0.0, 1.0);
        out.uv = input.atlas_pos + (flat_place - tile.xy) / tile.zw * input.atlas_scale;
        out.clip_bounds = globals.scale_factor * input.clip_bounds;
        out.border_radius = globals.scale_factor * min(corners4, vec4(min(half.x, half.y)));
        out.atlas = vec4(input.atlas_pos, input.atlas_pos + input.atlas_scale);
        out.layer = input.layer;
        out.opacity = input.opacity;
        // Only the parts of a picture too large for one page are snapped here.
        out.tilted = 1.0 + f32(input.snap);
        out.local = globals.scale_factor * local;
        if (dotted) { out.border_radius = input.border_radius; }
        return out;
    }

    // List the unrotated tile corners
    let corners = array<vec2<f32>, 4>(
        tile.xy,                              // Top left
        tile.xy + vec2<f32>(tile.z, 0.0),     // Top right
        tile.xy + vec2<f32>(0.0, tile.w),     // Bottom left
        tile.xy + tile.zw                     // Bottom right
    );

    // Rotate tile corners around center
    let cos_r = cos(-input.rotation); // Clockwise
    let sin_r = sin(-input.rotation);
    var rotated = array<vec2<f32>, 4>();

    for (var i = 0u; i < 4u; i++) {
        let c = corners[i] - input.center;
        rotated[i] = vec2<f32>(c.x * cos_r - c.y * sin_r, c.x * sin_r + c.y * cos_r) + input.center;
    }

    // Find bounding box of rotated tile
    var min_xy = rotated[0];
    var max_xy = rotated[0];
    for (var i = 1u; i < 4u; i++) {
        min_xy = min(min_xy, rotated[i]);
        max_xy = max(max_xy, rotated[i]);
    }
    let rotated_bounds = vec4<f32>(min_xy, max_xy - min_xy);

    // Intersect with clip bounds
    let clip_min = max(rotated_bounds.xy, input.clip_bounds.xy);
    let clip_max = min(rotated_bounds.xy + rotated_bounds.zw, input.clip_bounds.xy + input.clip_bounds.zw);
    let clipped_tile = vec4<f32>(clip_min, max(vec2<f32>(0.0), clip_max - clip_min));

    // Calculate the vertex position
    let v_pos = clipped_tile.xy + corner * clipped_tile.zw;
    out.position = vec4(vec2(globals.scale_factor), 1.0, 1.0) * vec4<f32>(v_pos, 0.0, 1.0);
    out.clip_bounds = globals.scale_factor * input.clip_bounds;

    // Calculate rotated UV
    let uv = input.atlas_pos + (v_pos - tile.xy) / tile.zw * input.atlas_scale;
    let uv_center = input.atlas_pos + input.atlas_scale / 2.0;

    let d = uv - uv_center;
    out.uv = vec2<f32>(d.x * cos_r - d.y * sin_r, d.x * sin_r + d.y * cos_r) + uv_center;

    // Snap position to the pixel grid
    if bool(input.snap) {
        out.position = round(out.position);
        out.clip_bounds = vec4(
            round(out.clip_bounds.xy),
            round(out.clip_bounds.xy + out.clip_bounds.zw) - out.clip_bounds.xy,
        );
    }

    out.position = globals.transform * out.position;
    out.border_radius = globals.scale_factor * min(corners4, vec4(min(input.clip_bounds.z, input.clip_bounds.w) / 2.0));
    if (corners4.x > 1.0e5) {
        out.border_radius = input.border_radius;
        if (input.border_radius.x == input.border_radius.y) {
            out.border_radius = vec4(1.0e6 + (input.border_radius.x - 1.0e6) * globals.scale_factor);
        }
    }
    if (dotted) { out.border_radius = input.border_radius; }
    out.atlas = vec4(input.atlas_pos, input.atlas_pos + input.atlas_scale);
    out.layer = input.layer;
    out.opacity = input.opacity;

    return out;
}

// Duskytunes: a picture that stands in space (`posing.rs`), of which only a part may show, or which is
// bent (`slicing.rs`).
fn chance(p: vec2<f32>) -> f32 {
    var q = fract(vec3(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}
fn rough(x: f32) -> f32 {
    let i = floor(x);
    let f = x - i;
    return mix(chance(vec2(i, 3.0)), chance(vec2(i + 1.0, 3.0)), f) - 0.5;
}
fn cloud(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    let low = mix(chance(i + 90.0), chance(i + vec2(91.0, 90.0)), u.x);
    let high = mix(chance(i + vec2(90.0, 91.0)), chance(i + 91.0), u.x);
    return mix(low, high, u.y);
}
fn clouds(p: vec2<f32>) -> f32 {
    return cloud(p) * 0.6 + cloud(p * 2.3 + 7.0) * 0.28 + cloud(p * 5.1 + 3.0) * 0.12;
}
/// What is seen at one place of the box, already multiplied with how much of it there is.
fn part_at(input: VertexOutput, p: vec2<f32>) -> vec4<f32> {
    let kind = i32(round((input.border_radius.x - 6.0e7) / 1.0e6));
    let a = input.border_radius.y;
    let b = input.border_radius.z;
    let c = input.border_radius.w;
    let h = input.light.z;
    let half = input.clip_bounds.zw / 2.0;
    let q = p / h;
    let along = vec2(cos(a), sin(a));
    var by = vec2(0.0);
    var see = 1.0;
    var heat = 0.0;
    switch kind {
        case 0: {
            let d = dot(q, along);
            see = clamp((d - b) * h + 0.5, 0.0, 1.0) * clamp((c - d) * h + 0.5, 0.0, 1.0);
        }
        case 1, 6: {
            // How much is there at this place.
            let x = 0.5 + 0.5 * sign(c) * p.x / half.x;
            let there = b * (1.0 + abs(c)) - abs(c) * x;
            if (kind == 1) {
                see = clamp((there - chance(floor(q / a) + 40.0)) * 9.0, 0.0, 1.0);
            } else {
                let g = vec2(q.x + q.y, q.y - q.x) * 0.70710678 / a;
                let r = clamp(there, 0.0, 1.1) * 0.74;
                see = clamp((r - length(fract(g) - 0.5)) * a * h + 0.5, 0.0, 1.0) * step(0.001, r);
            }
        }
        case 2: {
            let f = fract(dot(q, along) / b + 0.5) * b * h;
            see = max(clamp(c * b * h - f + 0.5, 0.0, 1.0) * clamp(f + 0.5, 0.0, 1.0), step(0.999, c)) * step(0.001, c);
        }
        case 3: { see = 1.0 - smoothstep(a - b, a, length(q)); }
        case 4: { see = 1.0 - smoothstep(b - c, b, dot(q, along)); }
        case 5: {
            let x = q.y * along.x - q.x * along.y;
            let edge = b + (rough(x * 5.0) + rough(x * 17.0 + 9.0) * 0.45 + rough(x * 61.0) * 0.14) * abs(c);
            see = clamp(sign(c) * (edge - dot(q, along)) * h + 0.5, 0.0, 1.0);
        }
        case 7: { by = (floor(q / a) + 0.5) * a - q; }
        case 8: {
            by = a * vec2(sin(q.y * 6.2832 / b + c), 0.45 * cos(q.x * 6.2832 / b + c * 1.3));
        }
        case 9: { by.x = b * (chance(vec2(floor(q.y / a) + 60.0, c)) * 2.0 - 1.0); }
        case 10: {
            // The splinter this place belongs to.
            let seed = floor(c);
            let i = floor(q / a);
            var near = 9.0;
            var own = vec2(0.0);
            var mid = vec2(0.0);
            for (var n = 0; n < 9; n++) {
                let g = i + vec2(f32(n % 3) - 1.0, f32(n / 3) - 1.0);
                let m = (g + vec2(chance(g + 50.0 + seed), chance(g + vec2(150.0, 50.0) + seed))) * a;
                let d = length(q - m);
                if (d < near) { near = d; own = g; mid = m; }
            }
            let r = chance(own + 77.0 + seed);
            let out = mid / max(length(mid), 0.2);
            by = -(out * 0.8 + (vec2(r, chance(own + 33.0 + seed)) - 0.5) * 1.3) * b * (0.4 + 0.9 * r);
            see = clamp((fract(c) * 1.3 - r) * 6.0 + 0.3, 0.0, 1.0);
        }
        case 11: {
            let e = a * 1.24 - clouds(q * 3.4 / max(c, 0.01) + b);
            see = smoothstep(0.0, 0.035, e);
            heat = (1.0 - smoothstep(0.03, 0.2, e)) * step(a, 0.999);
        }
        case 12: {
            let v = vec2(clouds(q * 1.3 + c), clouds(q * 1.3 + c + 30.0)) - 0.5;
            by = (v * 1.8 + vec2(0.0, 0.6)) * b;
            see = smoothstep(0.0, 0.42, a * 1.45 - clouds(q * 1.9 + v * 1.5 + c));
        }
        case 13: {
            let d = length(q * vec2(0.55, 1.0)) / max(c, 0.01) + (clouds(q * 3.0 + b) - 0.5) * 0.7;
            see = 1.0 - smoothstep(a * 1.5 - 0.22, a * 1.5, d);
        }
        case 14: {
            let turn = a * exp(-dot(q, q) / (b * b));
            by = vec2(q.x * cos(turn) - q.y * sin(turn), q.x * sin(turn) + q.y * cos(turn)) - q;
        }
        case 15: {
            let g = floor(q / a);
            let x = 0.5 + 0.35 * sign(c) * (g.x + 0.5) * a * h / half.x + 0.15 * (g.y + 0.5) * a * h / half.y;
            let there = clamp(b * (1.0 + abs(c)) - abs(c) * x, 0.0, 1.0);
            let t = there * there * (3.0 - 2.0 * there);
            let f = fract(q / a) - 0.5;
            see = clamp((t * 0.5 - max(abs(f.x), abs(f.y))) * a * h + 0.5, 0.0, 1.0);
            see = max(see, step(0.998, t)) * step(0.01, t);
            by = f * a * (1.0 / max(t, 0.05) - 1.0);
        }
        case 16: {
            let x = fract((atan2(q.y, q.x) - a) / 6.2831853);
            see = clamp((b - x) * 6.2831853 * length(q) * h + 0.5, 0.0, 1.0);
            see = max(see, step(0.999, b)) * step(0.001, b);
        }
        case 17: {
            let v = q - vec2(a, 0.0);
            by = -v * c * exp(-dot(v, v) / (b * b));
        }
        case 18: {
            let row = floor(q.y / a);
            by.x = b * select(-1.0, 1.0, fract(row * 0.5) > 0.25) * (0.6 + 0.8 * chance(vec2(row + 60.0, c)));
        }
        case 19: {
            let x = q.x / b;
            let drip = cloud(vec2(x + c, 4.0)) * 0.75 + cloud(vec2(x * 2.7 + c, 9.0)) * 0.25;
            by.y = -a * drip * drip * 2.0 * smoothstep(-0.9, 0.9, q.y);
        }
        case 20: {
            let w = q.x * 6.2831853 / b + c;
            by = a * vec2(0.35 * cos(w), sin(w));
        }
        case 21: {
            let seed = floor(c);
            let g = floor(q / a);
            let r = chance(g + 20.0 + seed);
            let turn = 6.2831853 * chance(g + 70.0 + seed);
            by = -vec2(cos(turn), sin(turn)) * b * (0.2 + 0.9 * r);
            see = clamp((fract(c) * 1.2 - r) * 7.0 + 0.2, 0.0, 1.0);
        }
        default: {}
    }
    if (see <= 0.0) { return vec4(0.0); }
    let uv = input.uv + (p - input.local + by * h) * input.light.xy;
    // Of a picture in parts the next part shows what is here.
    let next = i32(input.light.w);
    if (((next & 1) == 1 && uv.x >= input.atlas.z) || ((next & 2) == 2 && uv.y >= input.atlas.w)) { return vec4(0.0, 0.0, 0.0, -1.0); }
    // The picture may end before its box does.
    if (any(uv < input.atlas.xy) || any(uv > input.atlas.zw)) { return vec4(0.0); }
    let texel = 0.5 / vec2<f32>(textureDimensions(u_texture));
    let there = clamp(uv, input.atlas.xy + texel, input.atlas.zw - texel);
    let off = max(abs(p.x) - half.x, abs(p.y) - half.y);
    var colour = textureSampleLevel(u_texture, u_sampler, there, input.layer, 0.0);
    colour.a *= see * clamp(0.5 - off, 0.0, 1.0);
    if (heat > 0.0) {
        let hot = input.tint.rgb;
        colour = vec4(mix(colour.rgb, mix(hot, vec3(1.0), 0.6 * heat), min(heat * 1.5, 1.0)), colour.a);
    }
    return vec4(colour.rgb * colour.a, colour.a);
}
fn in_space(input: VertexOutput) -> vec4<f32> {
    let p = input.local;
    let way = input.way.xy + input.turned.xy * p.x + input.turned.zw * p.y;
    let far = length(way);
    let fine = input.shine.w;
    // One look for what rests, more for what moves or is much smaller than it was made. Every one of
    // them costs time, most of all in the parts that are made of clouds or splinters.
    var n = 1;
    let kind = i32(round((input.border_radius.x - 6.0e7) / 1.0e6));
    let most = select(6.0, 3.0, kind >= 10 && kind <= 13);
    if (far > 0.9 * fine) { n = i32(clamp(far / (5.0 * fine), 2.0, most)); }
    if (fine > 1.6) { n = max(n, 4); }
    var sum = vec4(0.0);
    var lost = 0;
    if (n == 1) {
        sum = max(part_at(input, p), vec4(0.0));
    } else {
        // Every pixel begins at another place, so no copies can be told apart.
        let from_ = fract(52.9829189 * fract(dot(floor(input.position.xy), vec2(0.06711056, 0.00583715))));
        let spread = select(0.0, fine, fine > 1.6);
        for (var i = 0; i < n; i++) {
            let k = (f32(i) + from_) / f32(n) - 0.5;
            let side = vec2(k, fract(f32(i) * 0.618 + from_) - 0.5) * spread;
            let one = part_at(input, p + way * k + side);
            if (one.a >= 0.0) { sum += one; } else { lost += 1; }
        }
        // The next part is laid over this one, so where they meet this one has to be whole.
        sum /= f32(max(n - lost, 1));
    }
    let parts = input.way.w;
    // Of a picture in parts everyone does this only on its own ground.
    let side = i32(input.light.w);
    let own = !(((side & 1) == 1 && input.uv.x >= input.atlas.z) || ((side & 2) == 2 && input.uv.y >= input.atlas.w)
        || ((side & 4) == 4 && input.uv.x < input.atlas.x) || ((side & 8) == 8 && input.uv.y < input.atlas.y));
    if (parts > 0.3 && own) {
        // The colours beside it only show where the picture is not.
        let one = max(part_at(input, p + vec2(parts, 0.0)).a, 0.0);
        let two = max(part_at(input, p - vec2(parts, parts * 0.2)).a, 0.0);
        let a = input.tint.rgb;
        let left = 1.0 - sum.a;
        sum += vec4(a * one, one) * left * 0.8;
        sum += vec4(a.brg * two, two) * (1.0 - sum.a) * 0.8;
    }
    if (sum.a <= 0.002) { discard; }
    var c = sum.rgb / sum.a;
    if (input.shine.x > 0.0) {
        let d = (p.x + p.y * 0.35 - input.way.z) / input.shine.y;
        c = mix(c, vec3(1.0), clamp(input.shine.x * exp(-d * d), 0.0, 1.0));
    }
    c = mix(c, input.tint.rgb, input.tint.a);
    return vec4(c, sum.a * input.opacity);
}

// Duskytunes: a picture in square dots (`dotting.rs`). When a dot appears depends on its place among
// the 64 around it, the order Bayer found in 1973.
fn order(i: vec2<f32>) -> f32 {
    let x = u32(i.x) & 7u;
    let y = u32(i.y) & 7u;
    let a = x ^ y;
    let v = ((a & 1u) << 5u) | ((y & 1u) << 4u) | ((a & 2u) << 2u) | ((y & 2u) << 1u) | ((a & 4u) >> 1u) | ((y & 4u) >> 2u);
    return (f32(v) + 0.5) / 64.0;
}
fn dots(input: VertexOutput, q: vec2<f32>) -> vec4<f32> {
    let size = input.clip_bounds.zw;
    if (any(q < vec2(0.0)) || any(q >= size)) { discard; }
    let cell = input.light.a;
    let i = floor(q / cell);
    let middle = (i + 0.5) * cell;
    let limit = order(i);
    let code = input.border_radius.w;
    let gain = floor(code / 10000.0) / 33.0;
    let tones = round((input.border_radius.x - 3.5e7) / 4.0);
    let dark = (floor(tones / 20.0) % 100.0) / 100.0;
    let bend = 0.5 + (tones % 20.0) * 0.075;
    let fades = floor(code / 100.0) % 100.0;
    let negative = fades >= 40.0;
    let way = floor(fades / 10.0) % 4.0;
    let much = (fades % 10.0) / 10.0;
    let at = middle / size;
    var there = 1.0;
    if (way == 1.0) {
        there = smoothstep(0.0, much, at.x) * mix(1.0, smoothstep(1.0, 0.72, at.y), 0.7) * smoothstep(0.0, 0.16, at.y);
    } else if (way == 2.0) {
        there = smoothstep(1.0, 1.0 - much, at.y);
    } else if (way == 3.0) {
        there = 1.0 - smoothstep(1.0 - much, 1.0, 2.0 * length(at - 0.5));
    }
    // It goes dot by dot too.
    let seen = there * input.opacity;
    if (seen < 0.999 && way == 0.0 && seen <= limit) { discard; }

    let texel = 0.5 / vec2<f32>(textureDimensions(u_texture));
    let low = input.atlas.xy + texel;
    let high = input.atlas.zw - texel;
    let own = textureSampleLevel(u_texture, u_sampler, clamp(input.uv, low, high), input.layer, 0.0);
    // The middle clears first, and no two dots beside each other at once.
    let far = length(middle - size * 0.5) / length(size * 0.5);
    let late = 0.62 * far + 0.36 * order(i.yx + vec2(3.0, 5.0));
    if (input.dark.a > late + 0.005) {
        if (seen < 0.999 && seen <= limit) { discard; }
        return vec4(own.rgb, own.a);
    }
    var sum = vec3(0.0);
    for (var n = 0; n < 4; n++) {
        let by = vec2(f32(n & 1) - 0.5, f32(n >> 1u) - 0.5) * cell * 0.5;
        let uv = clamp(input.uv + (middle + by - q) * input.pixel, low, high);
        sum += textureSampleLevel(u_texture, u_sampler, uv, input.layer, 0.0).rgb;
    }
    // Colours are not linear here, so a part of dots looks as bright as it should.
    var grey = clamp((dot(sum * 0.25, vec3(0.2126, 0.7152, 0.0722)) - dark) * gain, 0.0, 1.0);
    grey = pow(grey, bend);
    if (negative) { grey = 1.0 - grey; }
    let on = grey * mix(1.0, seen, f32(way > 0.0)) > limit;
    if (!on && way > 0.0) { discard; }
    return vec4(select(input.dark.rgb, input.light.rgb, on), 1.0);
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
    if (input.tilted > 5.0) {
        return in_space(input);
    }
    if (input.border_radius.x > 3.3e7) {
        if (input.tilted > 0.5) {
            return dots(input, input.local + input.clip_bounds.zw * 0.5);
        }
        return dots(input, input.position.xy - input.clip_bounds.xy);
    }
    if (input.tilted > 0.5) {
        let off = rounded_box_sdf(-2.0 * input.local, input.clip_bounds.zw, input.border_radius * 2.0) / 2.0;
        let texel = 0.5 / vec2<f32>(textureDimensions(u_texture));
        let uv = clamp(input.uv, input.atlas.xy + texel, input.atlas.zw - texel);
        let c = printed(textureSample(u_texture, u_sampler, uv, input.layer), input);
        let own = input.tilted < 1.5 || (all(input.uv >= input.atlas.xy) && all(input.uv < input.atlas.zw));
        return c * vec4<f32>(1.0, 1.0, 1.0, clamp(0.5 - off, 0.0, 1.0) * input.opacity * f32(own));
    }
    let fragment = input.position.xy;
    let position = input.clip_bounds.xy;
    let scale = input.clip_bounds.zw;

    let d = rounded_box_sdf(
        // Duskytunes: turned round like the boxes, or uneven corners end up on the wrong side.
        -2.0 * (fragment - position - scale / 2.0),
        scale,
        input.border_radius * 2.0,
    ) / 2.0;

    let antialias: f32 = clamp(1.0 - d, 0.0, 1.0);
    let inside = all(input.uv >= input.atlas.xy) && all(input.uv <= input.atlas.zw);

    return printed(textureSample(u_texture, u_sampler, input.uv, input.layer), input) * vec4<f32>(1.0, 1.0, 1.0, antialias * input.opacity * f32(inside));
}

// Duskytunes: a negative corner is cut off straight instead of rounded, the way stone is dressed.
fn cut_box_sdf(q: vec2<f32>, cut: f32) -> f32 {
    return max(max(q.x, q.y), (q.x + q.y + cut) * 0.70710678);
}

// Duskytunes: a corner this large asks for a scalloped disc: how many lobes and how deep follow as
// parts of it, so the whole may be scaled (`lobes` in crates/duskytunes-ui/src/face.rs).
fn lobed_sdf(p: vec2<f32>, size: vec2<f32>, corners: vec4<f32>) -> f32 {
    if (corners.x > 5.0e6) {
        let q = abs(p) - size;
        return max(q.x, q.y);
    }
    let n = round(corners.y / corners.x * 100.0);
    if (n > 99.0) {
        // The same in every corner: a square of that size is taken out of it (`steps`).
        let c = corners.x - round(corners.x / 1.0e6) * 1.0e6;
        let q = abs(p) - size;
        return max(max(q.x, q.y), min(q.x, q.y) + max(c, 0.0));
    }
    let a = corners.z / corners.x;
    let half = min(size.x, size.y);
    let r = half * (1.0 - 2.0 * a + 2.0 * a * cos(n * atan2(p.y, p.x)));
    return (length(p) - r) * 0.93;
}

fn rounded_box_sdf(p: vec2<f32>, size: vec2<f32>, corners: vec4<f32>) -> f32 {
    if (corners.x > 1.0e5) {
        return lobed_sdf(p, size, corners);
    }
    var box_half = select(corners.yz, corners.xw, p.x > 0.0);
    var corner = select(box_half.y, box_half.x, p.y > 0.0);
    if (corner < 0.0) {
        return cut_box_sdf(abs(p) - size, -corner);
    }
    var q = abs(p) - size + corner;
    return min(max(q.x, q.y), 0.0) + length(max(q, vec2(0.0))) - corner;
}

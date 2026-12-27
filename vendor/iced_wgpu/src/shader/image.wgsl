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
    if (corners4.x > 1.9e7) {
        out.dark = vec4(unpacked(corners4.y), (corners4.w % 100.0) / 99.0);
        out.light = vec4(unpacked(corners4.z), 1.0);
        corners4 = vec4(floor(corners4.w / 100.0) / 4.0);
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
    out.atlas = vec4(input.atlas_pos, input.atlas_pos + input.atlas_scale);
    out.layer = input.layer;
    out.opacity = input.opacity;

    return out;
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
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

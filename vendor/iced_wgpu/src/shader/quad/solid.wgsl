struct SolidVertexInput {
    @builtin(vertex_index) vertex_index: u32,
    @location(0) color: vec4<f32>,
    @location(1) pos: vec2<f32>,
    @location(2) scale: vec2<f32>,
    @location(3) border_color: vec4<f32>,
    @location(4) border_radius: vec4<f32>,
    @location(5) border_width: f32,
    @location(6) shadow_color: vec4<f32>,
    @location(7) shadow_offset: vec2<f32>,
    @location(8) shadow_blur_radius: f32,
    @location(9) snap: u32,
}

struct SolidVertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) border_color: vec4<f32>,
    @location(2) pos: vec2<f32>,
    @location(3) scale: vec2<f32>,
    @location(4) border_radius: vec4<f32>,
    @location(5) border_width: f32,
    @location(6) shadow_color: vec4<f32>,
    @location(7) shadow_offset: vec2<f32>,
    @location(8) shadow_blur_radius: f32,
}

@vertex
fn solid_vs_main(input: SolidVertexInput) -> SolidVertexOutput {
    var out: SolidVertexOutput;

    var pos: vec2<f32> = (input.pos + min(input.shadow_offset, vec2<f32>(0.0, 0.0)) - input.shadow_blur_radius) * globals.scale;
    var scale: vec2<f32> = (input.scale + vec2<f32>(abs(input.shadow_offset.x), abs(input.shadow_offset.y)) + input.shadow_blur_radius * 2.0) * globals.scale;

    var pos_snap = vec2<f32>(0.0, 0.0);
    var scale_snap = vec2<f32>(0.0, 0.0);

    if bool(input.snap) {
        pos_snap = round(pos + vec2(0.001, 0.001)) - pos;
        scale_snap = round(pos + scale + vec2(0.001, 0.001)) - pos - pos_snap - scale;
    }

    var border_radius = min(input.border_radius, vec4(min(input.scale.x, input.scale.y) / 2.0));
    if (input.border_radius.x > 1.0e5) {
        border_radius = input.border_radius;
    }

    var transform: mat4x4<f32> = mat4x4<f32>(
        vec4<f32>(scale.x + scale_snap.x + 1.0, 0.0, 0.0, 0.0),
        vec4<f32>(0.0, scale.y + scale_snap.y + 1.0, 0.0, 0.0),
        vec4<f32>(0.0, 0.0, 1.0, 0.0),
        vec4<f32>(pos + pos_snap - vec2<f32>(0.5, 0.5), 0.0, 1.0)
    );

    out.position = globals.transform * transform * vec4<f32>(vertex_position(input.vertex_index), 0.0, 1.0);
    out.color = premultiply(input.color);
    out.border_color = premultiply(input.border_color);
    out.pos = input.pos * globals.scale + pos_snap;
    out.scale = input.scale * globals.scale + scale_snap;
    out.border_radius = border_radius * globals.scale;
    if (input.border_radius.x > 1.0e5 && input.border_radius.x == input.border_radius.y) {
        out.border_radius = vec4(1.0e6 + (input.border_radius.x - 1.0e6) * globals.scale);
    }
    if (input.border_radius.x > 2.5e6) {
        out.border_radius = input.border_radius;
    }
    out.border_width = input.border_width * globals.scale;
    out.shadow_color = premultiply(input.shadow_color);
    out.shadow_offset = input.shadow_offset * globals.scale;
    out.shadow_blur_radius = input.shadow_blur_radius * globals.scale;

    return out;
}

@fragment
fn solid_fs_main(
    input: SolidVertexOutput
) -> @location(0) vec4<f32> {
    var mixed_color: vec4<f32> = input.color;

    var dist = rounded_box_sdf(
        -(input.position.xy - input.pos - input.scale * 0.5) * 2.0,
        input.scale,
        input.border_radius * 2.0
    ) / 2.0;

    if (input.border_radius.x > 2.5e6) {
        mixed_color = bevelled(input);
    } else if (input.border_width > 0.0) {
        mixed_color = mix(
            input.color,
            input.border_color,
            clamp(0.5 + dist + input.border_width, 0.0, 1.0)
        );
    }

    var quad_alpha: f32 = clamp(0.5-dist, 0.0, 1.0);

    let quad_color = mixed_color * quad_alpha;

    if input.shadow_color.a > 0.0 {
        var shadow_dist: f32 = rounded_box_sdf(
            -(input.position.xy - input.pos - input.shadow_offset - input.scale/2.0) * 2.0,
            input.scale,
            input.border_radius * 2.0
        ) / 2.0;
        let shadow_alpha = 1.0 - smoothstep(-input.shadow_blur_radius, input.shadow_blur_radius, max(shadow_dist, 0.0));

        return mix(quad_color, input.shadow_color, (1.0 - quad_alpha) * shadow_alpha);
    } else {
        return quad_color;
    }
}

fn laid(under: vec4<f32>, c: f32, a: f32) -> vec4<f32> {
    return under * (1.0 - a) + vec4(vec3(c * a), a);
}

// Duskytunes: the edges of old windows and keys, light above and dark below, or the other way round.
// The corner says which: 1 stands out, 2 is pressed in, 3 is a field, 4 a groove (`RAISED` and the
// others in crates/duskytunes-ui/src/face.rs). They are mixed from the ground, so they fit any skin.
fn bevelled(input: SolidVertexOutput) -> vec4<f32> {
    if (input.border_width <= 0.0) {
        return input.color;
    }
    let kind = i32(round((input.border_radius.x - 3.0e6) / 8.0));
    let at = input.position.xy - input.pos;
    let near = min(at.x, at.y);
    let far = min(input.scale.x - at.x, input.scale.y - at.y);
    let low = far <= near;
    let line = i32(floor(max(min(near, far), 0.0) / max(round(input.border_width), 1.0)));
    if (line > 1 || (line == 1 && kind == 4)) {
        return input.color;
    }
    let grey = vec3(0.3, 0.59, 0.11);
    var light = dot(input.border_color.rgb, grey) / max(input.border_color.a, 0.01);
    light = 1.0 - light;
    if (input.color.a > 0.25) { light = dot(input.color.rgb, grey) / input.color.a; }
    let white = mix(0.17, 0.82, smoothstep(0.12, 0.7, light));
    let c = input.color;
    if (kind == 2) {
        if (line == 0) { return select(laid(c, 0.0, 0.74), laid(c, 1.0, white), low); }
        return select(laid(c, 0.0, 0.3), c, low);
    }
    if (kind == 3) {
        if (line == 0) { return select(laid(c, 0.0, 0.42), laid(c, 1.0, white * 0.7), low); }
        return select(laid(c, 0.0, 0.76), c, low);
    }
    if (kind == 4) { return select(laid(c, 0.0, 0.36), laid(c, 1.0, white), low); }
    if (line == 0) { return select(laid(c, 1.0, white), laid(c, 0.0, 0.74), low); }
    return select(laid(c, 1.0, white * 0.5), laid(c, 0.0, 0.3), low);
}

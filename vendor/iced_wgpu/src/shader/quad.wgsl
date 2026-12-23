struct Globals {
    transform: mat4x4<f32>,
    scale: f32,
}

@group(0) @binding(0) var<uniform> globals: Globals;

// Duskytunes: a negative corner is cut off straight instead of rounded, the way stone is dressed.
fn cut_box_sdf(q: vec2<f32>, cut: f32) -> f32 {
    return max(max(q.x, q.y), (q.x + q.y + cut) * 0.70710678);
}

fn rounded_box_sdf(p: vec2<f32>, size: vec2<f32>, corners: vec4<f32>) -> f32 {
    var box_half = select(corners.yz, corners.xw, p.x > 0.0);
    var corner = select(box_half.y, box_half.x, p.y > 0.0);
    if (corner < 0.0) {
        return cut_box_sdf(abs(p) - size, -corner);
    }
    var q = abs(p) - size + corner;
    return min(max(q.x, q.y), 0.0) + length(max(q, vec2(0.0))) - corner;
}

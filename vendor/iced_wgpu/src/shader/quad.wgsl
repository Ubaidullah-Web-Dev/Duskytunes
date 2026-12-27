struct Globals {
    transform: mat4x4<f32>,
    scale: f32,
}

@group(0) @binding(0) var<uniform> globals: Globals;

// Duskytunes: a negative corner is cut off straight instead of rounded, the way stone is dressed.
fn cut_box_sdf(q: vec2<f32>, cut: f32) -> f32 {
    return max(max(q.x, q.y), (q.x + q.y + cut) * 0.70710678);
}

// Duskytunes: a corner this large asks for a scalloped disc: how many lobes and how deep follow as
// parts of it, so the whole may be scaled (`lobes` in crates/duskytunes-ui/src/face.rs).
fn lobed_sdf(p: vec2<f32>, size: vec2<f32>, corners: vec4<f32>) -> f32 {
    // Bevelled edges stand on a plain box, see `bevelled` in quad/solid.wgsl.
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

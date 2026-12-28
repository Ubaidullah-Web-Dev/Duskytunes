// Mercury: liquid metal. Everything is made of drops, and drops that come close run together. A shape
// is the distance to its edge (below 0 inside), and from that comes how it bulges and what it mirrors.
//
// The first two inks are always the dark and the bright side of the metal.

const ROUNDS_ITSELF = -1;

fn draw(kind: i32, at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    switch kind {
        case 0: { return tapped(at); }
        case 1: { return hearted(at, size); }
        case 2: { return open(at, size); }
        case 4: { return ring(at, size); }
        case 5: { return stream(at, size); }
        case 6: { return rim(at, size); }
        case 7: { return strand(at, size); }
        case 8: { return blob(at, size); }
        case 9: { return bead(at, size); }
        case 10: { return joins(at, size); }
        case 11: { return wet(at, size); }
        case 12: { return spreads(at, size); }
        case 13: { return splash(at, size); }
        case 14: { return column(at, size); }
        default: { return thread(at, size); }
    }
}

/// Two drops that run together when they are nearer than `k`.
fn melt(a: f32, b: f32, k: f32) -> f32 {
    let h = max(k - abs(a - b), 0.0) / k;
    return min(a, b) - h * h * k * 0.25;
}
fn capsule(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, r: f32) -> f32 {
    return reach(p, a, b) - r;
}

/// What a polished surface shows of a bright room with a dark floor. n: where it faces.
fn mirror(n: vec3<f32>, at: vec2<f32>, t: f32) -> vec3<f32> {
    let rx = 2.0 * n.z * n.x;
    let ry = 2.0 * n.z * n.y;
    let waves = 0.07 * sin(at.x * 0.017 + at.y * 0.023 + n.x * 2.5 + t * 0.5)
        + 0.05 * sin(at.x * 0.041 - at.y * 0.029 + n.y * 2.0 - t * 0.37);
    let q = ry + 0.22 * rx + waves;
    var v = 0.0;
    if (q < -0.55) { v = 0.97 - 0.25 * (q + 1.0) * (q + 1.0); }
    else if (q < -0.02) { v = 0.74 + 0.26 * pow((-0.02 - q) / 0.53, 0.6); }
    else if (q < 0.16) { v = mix(0.74, 0.12, smoothstep(-0.02, 0.05, q)) + 0.25 * max(q, 0.0); }
    else if (q < 0.6) { v = 0.17 + 0.8 * pow((q - 0.16) / 0.44, 1.3); }
    else { v = 0.97 - 0.7 * (q - 0.6); }
    v += 0.9 * pow(max(dot(n, vec3(-0.42, -0.62, 0.66)), 0.0), 46.0);
    // The colours of thin oil.
    let oil = 0.05 * sin(q * 7.0 + rx * 3.0);
    let c = clamp(vec3(v + 0.7 * oil, v + 0.1 * oil + 0.006, v - oil + 0.03), vec3(0.0), vec3(1.0));
    return mix(s.ink[0].rgb, s.ink[1].rgb, c);
}
/// `g`: the way out of the shape, `r`: how far from the edge it is still round.
fn metal(d: f32, g: vec2<f32>, r: f32, at: vec2<f32>, t: f32) -> vec4<f32> {
    let cover = edge(d);
    if (cover <= 0.0) { return vec4(0.0); }
    let u = clamp(1.0 + d / r, 0.0, 1.0);
    let way = g / max(length(g), 0.001);
    let n = vec3(way * u, sqrt(max(1.0 - u * u, 0.0)));
    return vec4(mirror(n, at, t), cover * s.ink[0].a);
}
fn shadow(d: f32, r: f32, a: f32) -> f32 {
    let k = 1.0 - clamp(d / r, 0.0, 1.0);
    return k * k * a;
}

// --- The ring around a cover -----------------------------------------------------------------------

/// Swells and thins out on its way around, and the music pushes it outwards.
fn ring_d(v: vec2<f32>, c: f32, t: f32) -> f32 {
    let a = atan2(v.y, v.x) + s.q.x;
    let w = 0.5 + 0.5 * (0.45 * sin(a + 1.1 + t * 0.31) + 0.35 * sin(a * 2.0 - 0.7 - t * 0.23) + 0.2 * sin(a * 3.0 + 2.0 + t * 0.4));
    // Only a few bands, and without a crease at the top and bottom, or it gets corners.
    let beat = flows(0.04 + 0.2 * (1.0 - v.y / max(length(v), 1.0))) * s.p.w;
    let th = c * (0.085 + 0.2 * w * w + beat * (0.04 + 0.09 * w) + 0.02 * s.p.z) * s.p.y;
    var d = abs(length(v) - (c * 1.05 + th * 0.55)) - th;
    // The drops around it come and go.
    for (var i = 0; i < 4; i++) {
        let n = f32(i);
        let turn_ = n * 1.62 + 0.5 + s.q.x + t * (0.035 + 0.012 * n);
        let far = c * mix(1.0, 1.58 + 0.24 * sin(t * (0.21 + 0.04 * n) + n * 2.1) - 0.1 * s.p.z, s.p.y);
        // There is more room beside it than above.
        let o = vec2(cos(turn_), 0.84 * sin(turn_));
        let r = c * (0.06 + 0.055 * hash(vec2(n, 3.0))) * s.p.y * s.q.z;
        if (r <= 0.0) { continue; }
        let m = o * far;
        d = melt(d, length(v - m) - r, c * 0.24);
        let small = m + vec2(o.y, -o.x) * r * 1.5 + o * r * (0.7 + 0.4 * sin(t * 0.5 + n));
        d = melt(d, length(v - small) - r * 0.5, r * 1.3);
    }
    return d;
}
/// p: radius of the cover, how much of it is there, touched, how much the music moves it. q: which way it
/// is turned, its shadow, its drops, time. ink: dark, bright, shadow.
fn ring(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let c = s.p.x;
    let t = s.q.w;
    let v = at - size * 0.5;
    let l = length(v);
    if (l < c * 0.72 || l > c * 2.05) { return vec4(0.0); }
    let d = ring_d(v, c, t);
    let step_ = 1.0;
    let g = vec2(ring_d(v + vec2(step_, 0.0), c, t) - d, ring_d(v + vec2(0.0, step_), c, t) - d);
    var all = vec4(0.0);
    if (s.q.y > 0.0) {
        let under = ring_d(v - vec2(c * 0.04, c * 0.13), c, t);
        all = vec4(s.ink[2].rgb, shadow(under, c * 0.17, s.q.y));
    }
    let m = metal(d, g, c * 0.13, at, t);
    return over(all, m, 1.0);
}

// --- The song --------------------------------------------------------------------------------------

/// How much sound there is this far along.
fn swell_at(x: f32, w: f32) -> f32 {
    return flows(0.03 + 0.9 * clamp(x / w, 0.0, 1.0)) * s.q.y;
}
fn stream_d(p: vec2<f32>, w: f32, t: f32) -> f32 {
    let x0 = s.q.x;
    let head = s.p.x;
    let rd = s.p.w;
    let thin = s.q.w;
    let x = clamp(p.x, x0, max(head, x0));
    let wavy = 0.84 + 0.12 * sin(x * 0.021) + s.q.y * (0.2 * sin(x * 0.023 - t * 1.1) + 0.14 * sin(x * 0.047 + t * 0.8));
    let half = (thin * wavy + (rd - thin) * 0.75 * swell_at(x, w)) * smoothstep(-4.0, 26.0, p.x - x0 + 8.0);
    var d = length(vec2(p.x - x, p.y)) - half;
    let big = rd * (0.86 + 0.14 * s.p.y + 0.1 * bass() * s.q.y);
    d = melt(d, length((p - vec2(head, 0.0)) * vec2(0.9, 1.0)) - big, rd * 1.9);
    if (s.q.z > 0.5) {
        // What is still to come lies in drops, and the head takes them up one by one.
        let pitch = max(rd * 1.75, 13.0);
        let i = round((p.x - x0) / pitch);
        for (var j = -1; j < 2; j++) {
            let m = x0 + (i + f32(j)) * pitch;
            if (m < head + big * 0.2 || m > w - s.q.x + 1.0) { continue; }
            var r = rd * 0.36 * (1.0 - 0.62 * (m - x0) / max(w - 2.0 * x0, 1.0));
            r += rd * 0.24 * swell_at(m, w);
            let near = (m - s.p.z) / (pitch * 1.5);
            r *= 1.0 + 1.1 * s.p.y * exp(-near * near) * step(0.0, s.p.z);
            d = melt(d, length(p - vec2(m, 0.0)) - r, rd * 0.9);
        }
    }
    return d;
}
/// p: where the head is, touched, pointer (below 0 none), how large the head is. q: room at both ends, how
/// loud, 1 with drops before it, half its thickness. ink: dark, bright, shadow.
fn stream(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let t = s.a.z;
    let p = vec2(at.x, at.y - size.y * 0.5);
    let d = stream_d(p, size.x, t);
    // The drops before it are too small to mirror a room: they only have a light and a dark side.
    let small = s.q.z * smoothstep(s.p.x + s.p.w * 1.3, s.p.x + s.p.w * 2.6, p.x);
    let under = stream_d(p - vec2(1.0, 4.5) * (1.0 - 0.6 * small), size.x, t);
    var all = vec4(s.ink[2].rgb, shadow(under, s.p.w * mix(0.85, 0.3, small), s.ink[2].a));
    if (d < 1.0) {
        let g = vec2(stream_d(p + vec2(0.5, 0.0), size.x, t) - d, stream_d(p + vec2(0.0, 0.5), size.x, t) - d);
        var m = metal(d, g, max(s.p.w * 0.7, 3.0), at, t);
        let u = clamp(1.0 + d / (s.p.w * 0.36), 0.0, 1.0);
        let lit = 0.62 - 0.36 * u * dot(g / max(length(g), 0.001), vec2(0.45, 0.89));
        m = vec4(mix(m.rgb, mix(s.ink[0].rgb, s.ink[1].rgb, lit), small), m.a);
        all = over(all, m, 1.0);
    }
    return all;
}

// --- Covers, people and moods ----------------------------------------------------------------------

fn rim_d(v: vec2<f32>, half: vec2<f32>, t: f32) -> f32 {
    let k = s.p.z;
    let a = atan2(v.y / half.y, v.x / half.x);
    // It wells up at the lower edge and runs around to the upper one.
    let up = 0.5 - 0.5 * v.y / half.y;
    let there = clamp(k * 2.2 - up * 1.2, 0.0, 1.0);
    let w = 0.62 + 0.38 * sin(a * 2.0 + t * 0.9) * cos(a - t * 0.5);
    let th = s.p.x * 0.42 * w * there * (1.0 + 0.4 * sin(PI * k));
    return abs(box(v, half, s.p.y) - th * 0.45) - th + 0.6 * (1.0 - there);
}
/// A box with metal around it. p: the room around it, how round it is, touched, time. ink: dark, bright.
fn rim(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    if (s.p.z <= 0.001) { return vec4(0.0); }
    let v = at - size * 0.5;
    let half = size * 0.5 - s.p.x;
    let t = s.p.w;
    let d = rim_d(v, half, t);
    if (d > 1.0) { return vec4(0.0); }
    let g = vec2(rim_d(v + vec2(0.5, 0.0), half, t) - d, rim_d(v + vec2(0.0, 0.5), half, t) - d);
    return metal(d, g, s.p.x * 0.5, at, t);
}

fn strand_d(v: vec2<f32>, t: f32, half: f32) -> f32 {
    let r = s.p.x;
    let a = atan2(v.y, v.x);
    let th = (2.0 + 1.1 * sin(a * 2.0 + t * 0.8 + s.q.z * 2.0) + 4.0 * s.p.y * (0.75 + 0.25 * sin(a * 3.0 - t * 1.3))) * s.p.z;
    let d = abs(length(v) - r - th * 0.4) - th;
    // At the edge it has to look the same as the string of the next one. It runs in from the left.
    let left = select(-r, -9999.0, s.q.x < 0.5);
    let run = select(-half - 4.0 + (2.0 * half + 4.0) * s.p.z, 9999.0, s.p.z >= 1.0);
    let right = min(select(r, 9999.0, s.q.y < 0.5), run);
    let x = clamp(v.x, min(left, right), right);
    let line = length(vec2(v.x - x, v.y)) - 1.9 - 0.5 * s.p.y * exp(-abs(abs(v.x) - r) / 9.0) * smoothstep(half, r, abs(v.x));
    // Not across the picture.
    let out = max(line, r - length(v));
    return melt(d, out, 15.0);
}
/// People on one string of metal. p: how large the picture is, touched, drawn, time. q: 1 for the first, 1
/// for the last, which one. ink: dark, bright.
fn strand(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let v = at - size * 0.5;
    let half = size.x * 0.5;
    let d = strand_d(v, s.p.w, half);
    if (d > 1.0) { return vec4(0.0); }
    let g = vec2(strand_d(v + vec2(0.5, 0.0), s.p.w, half) - d, strand_d(v + vec2(0.0, 0.5), s.p.w, half) - d);
    let near = 1.0 - smoothstep(s.p.x + 3.0, half, abs(v.x));
    return metal(d, g, 3.6 + 2.0 * s.p.y * near, at + vec2(s.q.z * size.x, 0.0), s.p.w * near);
}

fn blob_d(v: vec2<f32>, t: f32) -> f32 {
    var d = 99.0;
    let b = 0.05 * sin(t * 1.7);
    switch i32(s.p.x) {
        // A drop that falls.
        case 0: {
            d = length(v - vec2(0.0, 0.2)) - 0.52;
            d = melt(d, length(v - vec2(0.03, -0.42 - b)) - 0.14, 0.62);
            d = melt(d, length(v - vec2(0.05, -0.8 - b)) - 0.05, 0.4);
        }
        // A ring.
        case 1: {
            let a = atan2(v.y, v.x);
            d = abs(length(v) - 0.52) - 0.2 - 0.07 * sin(a * 2.0 + t);
        }
        // Two that are about to be one.
        case 2: {
            d = length(v - vec2(-0.36 + b, 0.16)) - 0.4;
            d = melt(d, length(v - vec2(0.42 - b, -0.24)) - 0.3, 0.42);
        }
        // Three.
        case 3: {
            for (var i = 0; i < 3; i++) {
                let a = f32(i) * 2.0944 - 0.5236 + 0.2 * sin(t * 0.6);
                d = melt(d, length(v - vec2(cos(a), sin(a)) * (0.42 + b)) - 0.3, 0.4);
            }
        }
        // A splash with five arms.
        case 4: {
            d = length(v) - 0.3;
            for (var i = 0; i < 5; i++) {
                let a = f32(i) * 1.2566 - 1.5708 + 0.25 * sin(t * 0.5);
                let far = 0.62 + 0.1 * sin(t * 1.3 + f32(i) * 2.0);
                d = melt(d, length(v - vec2(cos(a), sin(a)) * far) - 0.14, 0.52);
            }
        }
        // A long puddle.
        case 5: {
            d = capsule(v, vec2(-0.5, 0.24), vec2(0.4, -0.16 + b), 0.26);
            d = melt(d, length(v - vec2(0.52, 0.36)) - 0.16, 0.3);
            d = melt(d, length(v - vec2(-0.3, -0.34 - b)) - 0.12, 0.3);
        }
        // A crescent.
        case 6: {
            d = max(length(v) - 0.74, 0.52 - length(v - vec2(0.3 + b, -0.22)));
            d = melt(d, length(v - vec2(0.36, -0.28)) - 0.13, 0.1);
        }
        // A wave of three drops, each larger than the one before.
        default: {
            d = length(v - vec2(-0.6, 0.2 + b)) - 0.18;
            d = melt(d, length(v - vec2(-0.2, -0.02 - b)) - 0.25, 0.3);
            d = melt(d, length(v - vec2(0.36, 0.1 + b)) - 0.38, 0.34);
        }
    }
    return d;
}
/// Eight shapes of metal. p: which, time, touched, how much of it is there. q: how loud. ink: dark, bright,
/// shadow.
fn blob(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let u = min(size.x, size.y) * 0.5;
    let come = s.p.w;
    if (come <= 0.001) { return vec4(0.0); }
    let big = u * (0.9 + 0.07 * s.p.z + 0.06 * s.q.x) * (1.0 + 0.16 * sin(PI * come) * step(come, 0.999));
    let v = (at - size * 0.5) / (big * max(come, 0.05));
    let k = big * max(come, 0.05);
    let d = blob_d(v, s.p.y) * k;
    var all = vec4(s.ink[2].rgb, shadow(blob_d(v - vec2(0.03, 0.12), s.p.y) * k, u * 0.24, s.ink[2].a));
    if (d < 1.0) {
        let h = 1.0 / k;
        let g = vec2(blob_d(v + vec2(h, 0.0), s.p.y) * k - d, blob_d(v + vec2(0.0, h), s.p.y) * k - d);
        all = over(all, metal(d, g, u * 0.3, at, s.p.y), 1.0);
    }
    return all;
}

// --- What is pushed and pointed at -----------------------------------------------------------------

fn bead_d(p: vec2<f32>) -> f32 {
    let x = s.p.z;
    let from0 = select(s.p.x, s.q.y, s.q.y >= 0.0);
    let half = 2.2 + 0.7 * s.p.w;
    let d = capsule(p, vec2(min(from0, x), 0.0), vec2(max(from0, x), 0.0), half);
    return melt(d, length((p - vec2(x, 0.0)) * vec2(0.94, 1.0)) - (7.4 + 1.8 * s.p.w), 13.0);
}
/// A slider. p: first, last, where it is, touched. q: upright, its rest (below 0 none). ink: dark, bright,
/// groove, shadow.
fn bead(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let up = s.q.x > 0.5;
    let p = vec2(select(at.x, size.y - at.y, up), select(at.y - size.y * 0.5, at.x - size.x * 0.5, up));
    var c = vec4(s.ink[2].rgb, s.ink[2].a * edge(capsule(p, vec2(s.p.x, 0.0), vec2(s.p.y, 0.0), 1.25)));
    if (s.q.y >= 0.0) { c = over(c, s.ink[2], edge(length(p - vec2(s.q.y, 0.0)) - 3.0)); }
    let d = bead_d(p);
    c = over(c, s.ink[3], shadow(d - 0.5, 7.0, 1.0));
    if (d > 1.0) { return c; }
    let g = vec2(bead_d(p + vec2(0.5, 0.0)) - d, bead_d(p + vec2(0.0, 0.5)) - d);
    return over(c, metal(d, select(g, vec2(g.y, -g.x), up), 5.0, at, 0.0), 1.0);
}

fn joins_d(p: vec2<f32>, far: f32, r: f32) -> f32 {
    let k = s.p.x;
    // What leaves one side arrives on the other.
    let left = r * sqrt(clamp(1.0 - k * 1.15, 0.0, 1.0));
    let right = r * sqrt(clamp(k * 1.15 - 0.15, 0.0, 1.0));
    var d = 99.0;
    if (left > 0.2) { d = length(p + vec2(far, 0.0)) - left; }
    if (right > 0.2) { d = melt(d, length(p - vec2(far, 0.0)) - right, 9.0); }
    let there = sin(PI * clamp(k, 0.0, 1.0));
    if (there > 0.02) {
        d = melt(d, capsule(p, vec2(-far, 0.0), vec2(far, 0.0), 3.4 * there), 8.0);
    }
    return d;
}
/// A switch: the drop runs over to the other side. p: how far, touched, held. ink: dark, bright, line, on.
fn joins(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let p = at - size * 0.5;
    let half = size * 0.5 - 1.0;
    let frame = box(p, half, half.y);
    let r = half.y - 4.0 + 1.2 * s.p.y + 0.8 * s.p.z;
    let far = half.x - half.y;
    var c = vec4(s.ink[3].rgb, s.ink[3].a * edge(frame) * s.p.x);
    c = over(c, mix(s.ink[2], s.ink[3], s.p.x), edge(abs(frame + 0.75) - 0.75));
    let d = joins_d(p, far, r);
    if (d > 1.0) { return c; }
    let g = vec2(joins_d(p + vec2(0.5, 0.0), far, r) - d, joins_d(p + vec2(0.0, 0.5), far, r) - d);
    return over(c, metal(d, g, r * 0.62, at, 0.0), 1.0);
}

fn wet_d(v: vec2<f32>, h: f32) -> f32 {
    let k = s.p.y;
    let y = clamp(s.p.x, 9.0, h - 9.0);
    let line = capsule(v, vec2(0.0, mix(y, 0.0, k)), vec2(0.0, mix(y, h, k)), 1.7 * k);
    return melt(line, length((v - vec2(0.0, y)) * vec2(1.0, 0.82)) - 5.5 * k, 12.0);
}
/// Metal along the left edge of a row, with a drop that runs from row to row. p: where it is, how much.
/// ink: dark, bright.
fn wet(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let v = at - vec2(7.0, 0.0);
    let d = wet_d(v, size.y);
    if (d > 1.0 || s.p.y <= 0.01) { return vec4(0.0); }
    let g = vec2(wet_d(v + vec2(0.5, 0.0), size.y) - d, wet_d(v + vec2(0.0, 0.5), size.y) - d);
    return metal(d, g, 4.0, at, 0.0);
}

fn spreads_d(at: vec2<f32>, size: vec2<f32>) -> f32 {
    let k = s.p.x;
    let mid = mix(clamp(s.p.zw * size, vec2(16.0), size - vec2(16.0)), size * 0.5, k);
    let half = mix(vec2(13.0), size * 0.5, k);
    let r = min(mix(13.0, s.p.y, k * k), min(half.x, half.y));
    let v = at - mid;
    let a = atan2(v.y, v.x);
    let wob = (1.0 - k) * k * 34.0;
    return box(v, half, r) + wob * (0.5 + 0.3 * sin(a * 3.0 + k * 7.0) + 0.2 * sin(a * 5.0 - k * 9.0));
}
/// A drop that spreads out until it is a sheet. p: how far, how round it gets, where it falls. ink: dark,
/// bright, the sheet.
fn spreads(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let d = spreads_d(at, size);
    if (d > 1.0) { return vec4(0.0); }
    let g = vec2(spreads_d(at + vec2(1.0, 0.0), size) - d, spreads_d(at + vec2(0.0, 1.0), size) - d);
    let k = s.p.x;
    let m = metal(d, g, 20.0, at, k * 3.0);
    // Still metal at its edge when it is already a sheet inside.
    let flat_ = clamp(smoothstep(0.3, 0.75, k) * smoothstep(0.0, 16.0, -d) + smoothstep(0.8, 1.0, k), 0.0, 1.0);
    return vec4(mix(m.rgb, s.ink[2].rgb, flat_), m.a);
}

/// One that runs out through the window and breaks into drops. p: how far, the place it starts from.
/// ink: dark, bright.
fn splash_d(v: vec2<f32>, r: f32, t: f32) -> f32 {
    let a = atan2(v.y, v.x);
    let wob = 1.0 + 0.045 * sin(a * 5.0 + 1.0) + 0.03 * sin(a * 9.0 - 2.0 * t);
    let some = 0.5 * sin(a * 23.0 + 1.7) + 0.3 * sin(a * 37.0 - 0.6) + 0.2 * sin(a * 11.0 + t);
    let th = mix(15.0, 9.0, t) * min(some + 1.7 - 2.6 * t, 1.25);
    return abs(length(v) - r * wob) - th;
}
fn splash(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let v = at - s.p.yz;
    let far = length(max(s.p.yz, size - s.p.yz)) * 1.05;
    let r = far * (1.0 - (1.0 - t) * (1.0 - t));
    if (abs(length(v) - r) > r * 0.09 + 24.0) { return vec4(0.0); }
    let d = splash_d(v, r, t);
    if (d > 1.0) { return vec4(0.0); }
    let g = vec2(splash_d(v + vec2(0.7, 0.0), r, t) - d, splash_d(v + vec2(0.0, 0.7), r, t) - d);
    return metal(d, g, 11.0, at, t);
}

fn thread_d(p: vec2<f32>) -> f32 {
    let line = capsule(p, vec2(s.p.x, 0.0), vec2(max(s.p.y, s.p.x), 0.0), s.p.w * smoothstep(-6.0, 30.0, p.x - s.p.x));
    return melt(line, length((p - vec2(s.p.y, 0.0)) * vec2(0.92, 1.0)) - s.p.z, s.p.z * 2.0);
}
/// A line of metal that ends in a drop. p: from, to, how large the drop is, half its thickness.
fn thread(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let p = vec2(at.x, at.y - size.y * 0.5);
    let d = thread_d(p);
    if (d > 1.0) { return vec4(0.0); }
    let g = vec2(thread_d(p + vec2(0.5, 0.0)) - d, thread_d(p + vec2(0.0, 0.5)) - d);
    return metal(d, g, max(s.p.z * 0.7, 2.0), at, 0.0);
}
/// A column that is filled to its brim. p: how round, 1 with a drop above it. ink: dark, bright.
fn column(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let r = min(size.x * 0.5, s.p.x);
    let v = vec2(at.x - size.x * 0.5, at.y);
    let q = vec2(abs(v.x) - size.x * 0.5 + r, r - v.y);
    let d = min(max(q.x, q.y), 0.0) + length(max(q, vec2(0.0))) - r;
    var g = vec2(sign(v.x), -0.001);
    if (q.y > 0.0) { g = vec2(max(q.x, 0.001) * sign(v.x), -q.y); }
    return metal(d, g, size.x * 0.5, at, 0.0);
}

// --- What answers ----------------------------------------------------------------------------------

fn tapped_d(v: vec2<f32>, r: f32, th: f32, t: f32) -> f32 {
    let a = atan2(v.y, v.x);
    let some = 0.6 * sin(a * 7.0 + 1.0) + 0.4 * sin(a * 4.0 - 0.7);
    return abs(length(v) - r * (1.0 + 0.06 * sin(a * 5.0))) - th * min(some + 1.6 - 2.5 * t, 1.2);
}
/// A small splash where it was pressed.
fn tapped(at: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let v = at - s.p.zw;
    let r = 5.0 + 24.0 * (1.0 - pow(1.0 - t, 2.4));
    let d = tapped_d(v, r, 3.4, t);
    let g = vec2(tapped_d(v + vec2(0.5, 0.0), r, 3.4, t) - d, tapped_d(v + vec2(0.0, 0.5), r, 3.4, t) - d);
    let cover = edge(d);
    let u = clamp(1.0 + d / 3.0, 0.0, 1.0);
    let light = 0.5 - 0.5 * dot(g / max(length(g), 0.001), vec2(0.55, 0.83)) * u;
    let c = mix(s.ink[1].rgb, s.ink[0].rgb, light);
    return vec4(c, max(s.ink[0].a, s.ink[1].a) * cover * (1.0 - smoothstep(0.7, 1.0, t)));
}

/// It is filled from below, spills over, and two drops run off. ink: full, line.
fn hearted(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let u = s.p.z / 24.0;
    let up = s.p.w > 0.5;
    let v = at - size * 0.5;
    let line = edge(abs(heart(v, u)) - 0.75 * u);
    let k = select(1.0 - smoothstep(0.0, 0.62, t), smoothstep(0.0, 0.42, t), up);
    let wave = (1.0 - abs(2.0 * k - 1.0)) * u * (1.5 * sin(v.x / u * 0.62 + t * 16.0) + 0.6 * sin(v.x / u * 1.3 - t * 11.0));
    let high = mix(10.5, -10.0, k) * u + wave;
    let beat = 1.0 + 0.17 * sin(PI * clamp((t - 0.4) / 0.32, 0.0, 1.0)) * f32(up);
    let shape = body(v, u, beat);
    var c = over(vec4(0.0), s.ink[1], line * select(1.0, 1.0 - smoothstep(0.36, 0.46, t), up));
    var d = max(shape, high - v.y);
    // The drops that run off.
    let go = clamp((t - 0.34) / 0.66, 0.0, 1.0);
    if (up && go > 0.0 && go < 1.0) {
        for (var i = 0; i < 3; i++) {
            let side = f32(i) - 1.0;
            let m = vec2(side * 6.0 * (1.0 + 0.9 * go), 5.0 - 9.0 * go * (1.0 - abs(side) * 0.3) + 24.0 * go * go) * u;
            let r = (2.3 - 0.4 * abs(side)) * (1.0 - go * go) * u;
            d = melt(d, length(v - m) - r, 3.4 * u);
        }
    }
    c = over(c, s.ink[0], edge(d));
    // A spot of light on it, so that it is wet.
    let spot = length((v - vec2(-4.6, -4.2) * u) * vec2(1.0, 1.5)) - 1.7 * u;
    let wet_ = edge(spot) * edge(d + 1.5 * u) * smoothstep(0.55, 0.75, k) * select(1.0, 1.0 - smoothstep(0.75, 1.0, t), up);
    return over(c, vec4(mix(s.ink[0].rgb, vec3(1.0), 0.7), s.ink[0].a), wet_ * 0.8);
}

fn open_d(at: vec2<f32>, h: f32, t: f32) -> f32 {
    let low = h * (1.62 * t - 0.03) + 14.0 * sin(at.x * 0.006 + 2.0) + 6.0 * sin(at.x * 0.017);
    let cell = 150.0;
    let i = floor(at.x / cell);
    var d = low - at.y;
    for (var j = -1; j < 2; j++) {
        let n = i + f32(j);
        let a = hash(vec2(n, 3.0));
        let b = hash(vec2(n, 8.0));
        let r = cell * (0.07 + 0.2 * b * b);
        let long = h * (0.03 + 0.42 * a * a) * smoothstep(0.0, 0.5, t);
        let x = (n + 0.5 + 0.4 * (a - 0.5)) * cell;
        d = melt(d, capsule(at, vec2(x, low + 90.0), vec2(x, low - long), r), 90.0);
    }
    return d;
}
/// The old page runs off downwards. Its edge is metal, and it leaves streaks that follow a little later.
fn open(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let d = open_d(at, size.y, t);
    if (d > 1.0) { return vec4(0.0); }
    let c = s.ink[0];
    if (d < -26.0) { return c; }
    let g = vec2(open_d(at + vec2(1.0, 0.0), size.y, t) - d, open_d(at + vec2(0.0, 1.0), size.y, t) - d);
    let m = metal(d, g, 18.0, at, t * 4.0);
    return vec4(mix(m.rgb, c.rgb, smoothstep(9.0, 26.0, -d)), m.a);
}

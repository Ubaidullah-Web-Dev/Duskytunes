// Cinema: what lies between the picture and the eyes. Grain, the dark towards the edges, film with
// its holes, a clapperboard, and the light of the projector.

const ROUNDS_ITSELF = -1;

fn draw(kind: i32, at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    switch kind {
        case 0: { return tapped(at); }
        case 1: { return hearted(at, size); }
        case 2: { return open(at, size); }
        case 4: { return lens(at, size); }
        case 5: { return holes(at, size); }
        case 6: { return clap(at, size); }
        default: { return beam(at, size); }
    }
}

// ---- what happens ----

/// The aperture of a lens opens around the pointer: six blades, and a ring that runs outwards.
fn tapped(at: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let slow = 1.0 - pow(1.0 - t, 3.0);
    let gone = 1.0 - t;
    let v = turn(at - s.p.zw, slow * 1.1);
    let r = length(v);
    let a = (fract(atan2(v.y, v.x) / (2.0 * PI) * 6.0) - 0.5) * PI / 3.0;
    let side = cos(a) * r - (3.0 + 13.0 * slow);
    var c = over(vec4(0.0), s.ink[0], edge(abs(r - 7.0 - 17.0 * slow) - 1.3 * gone));
    // The edges of the blades run past each other.
    let q = vec2(cos(a), sin(a)) * r;
    let blade = max(abs(side) - 0.8 * gone, r - 6.0 - 17.0 * slow);
    c = over(c, s.ink[1], edge(blade) * step(t, 0.97));
    return over(c, s.ink[1], edge(max(abs(q.y + 0.58 * q.x) - 0.5, max(3.0 + 14.0 * slow - r, r - 6.0 - 17.0 * slow))) * gone);
}

/// The heart comes out of the dark from the left, as a picture does when the shutter opens, and
/// light falls out of it.
fn hearted(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let u = s.p.z / 24.0;
    let up = s.p.w > 0.5;
    let v = at - size * 0.5;
    let slow = 1.0 - pow(1.0 - t, 3.0);
    var c = vec4(0.0);
    if (up) {
        let a = atan2(v.y, v.x);
        let hit = clamp((t - 0.12) / 0.88, 0.0, 1.0);
        let ray = 0.5 + 0.5 * cos(a * 9.0 + 0.8);
        let far = u * (8.0 + 13.0 * (1.0 - pow(1.0 - hit, 2.0)));
        let light = (1.0 - smoothstep(far * 0.45, far, length(v))) * smoothstep(0.25, 0.9, ray);
        c = over(c, s.ink[2], light * sin(hit * PI) * 0.75);
    }
    c = over(c, s.ink[1], edge(abs(heart(v, u)) - 0.75 * u));
    let k = select(1.0 - slow, min(slow * 1.3, 1.0), up);
    return over(c, s.ink[0], edge(max(body(v, u, 1.0), abs(v.y) - k * 11.0 * u)));
}

/// The page is there behind two leaves of dark, which move apart like the masking of a screen.
fn open(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let k = 1.0 - pow(1.0 - clamp(t * 1.15, 0.0, 1.0), 3.2);
    let y = abs(at.y - size.y * 0.5) - size.y * 0.5 * k;
    var c = vec4(s.ink[0].rgb, s.ink[0].a * edge(-y));
    // A little of it stays over all the page at first, as eyes need time.
    c = over(c, s.ink[0], (1.0 - smoothstep(0.0, 0.7, t)) * 0.7);
    return over(c, s.ink[2], edge(abs(y) - 0.7) * (1.0 - t) * 0.55);
}

// ---- in front of the picture ----

/// p: how much grain, how far the page reaches in from above and from below, how dark the corners
/// are, how dark everything is. ink: the page, the shade.
fn lens(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let shade = s.ink[1];
    let v = (at / size - vec2(0.5, 0.46)) * vec2(1.0, 0.9);
    let round = smoothstep(0.24, 0.74, length(v)) * s.p.w;
    var c = vec4(shade.rgb, clamp(round + s.q.x * (1.0 - round), 0.0, 1.0));
    let above = 1.0 - smoothstep(0.0, max(s.p.y, 1.0), at.y);
    let below = smoothstep(size.y - max(s.p.z, 1.0), size.y, at.y);
    // Behind words on a bright picture.
    let off = (at.y - s.q.z) / max(s.q.w, 1.0);
    let aside = (at.x / size.x - 0.5) * 1.5;
    c = over(c, shade, s.q.y * exp(-off * off - aside * aside * aside * aside));
    c = over(c, s.ink[0], above * above);
    c = over(c, s.ink[0], below * below * (3.0 - 2.0 * below));
    // The page has none of it.
    let film = s.p.x * (1.0 - max(above * above, below * below * (3.0 - 2.0 * below)));
    // Twelve pictures in a second are enough for grain, and look more like film.
    let now = floor(s.a.z * 12.0);
    let g = hash(floor(at / 1.5) + vec2(hash(vec2(now, 1.0)), hash(vec2(now, 2.0))) * 400.0) - 0.5;
    c = over(c, select(vec4(0.0, 0.0, 0.0, 1.0), vec4(1.0), g > 0.0), abs(g) * film);
    if (s.a.z <= 0.0) { return c; }
    // Now and then a hair or a scratch, for one or two pictures.
    let odd = hash(vec2(floor(now * 0.5), 7.0));
    if (odd > 0.9) {
        let x = hash(vec2(now, 3.0)) * 0.3 + odd * 7.0 - 6.3;
        let line = abs(at.x - fract(x) * size.x) - 0.35;
        c = over(c, vec4(1.0), edge(line) * film * 2.2 * smoothstep(0.2, 0.8, noise(at.y * 0.02, now)));
    }
    let speck = hash(vec2(now, 9.0));
    if (speck > 0.86) {
        let p = at - vec2(hash(vec2(now, 4.0)), hash(vec2(now, 5.0))) * size;
        let d = length(p * vec2(1.0, 0.6 + speck)) - 1.6 - 1.4 * hash(vec2(now, 6.0));
        c = over(c, vec4(1.0), edge(d) * film * 3.4);
    }
    return c;
}

// ---- film ----

/// The base of a film with holes above and below, open where the pictures are. p: how high the edge
/// with the holes is, how wide one picture is, how far it has been wound, how round the pictures
/// are, whether it frays at the ends. ink: the film, its holes.
fn holes(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let rim = s.p.x;
    let wide = s.p.y;
    let x = at.x + s.p.z;
    let y = min(at.y, size.y - at.y);
    let pic = vec2((fract(x / wide) - 0.5) * wide, at.y - size.y * 0.5);
    let gap = clamp(rim * 0.16, 1.0, 3.0);
    let inside = box(pic, vec2(wide * 0.5 - gap, size.y * 0.5 - rim), s.p.w);
    var a = 1.0 - edge(inside);
    let g = max(rim * 1.25, 6.0);
    let n = max(round(wide / g), 1.0);
    let step_ = wide / n;
    let hole = vec2((fract(x / step_) - 0.5) * step_, y - rim * 0.52);
    let half = vec2(step_ * 0.27, rim * 0.25);
    let d = box(hole, half, min(half.y * 0.5, 1.6));
    var c = vec4(s.ink[0].rgb, s.ink[0].a * a);
    return over(c, s.ink[1], edge(d));
}

// ---- a new song ----

/// A clapperboard. p: how far the upper stick is lifted, how long ago it fell, how much room is
/// left above. ink: the board, its stripes, the line.
fn clap(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let u = size.x / 300.0;
    let v = at / u - vec2(0.0, s.p.z);
    var c = vec4(0.0);
    // The slate starts at (20, 74), the sticks lie on it.
    let slate = box(v - vec2(150.0, 145.0), vec2(130.0, 71.0), 5.0);
    c = over(c, vec4(0.0, 0.0, 0.0, 1.0), 0.34 * (1.0 - smoothstep(-6.0, 16.0, slate - 1.0)));
    c = over(c, s.ink[0], edge(slate * u));
    c = over(c, s.ink[2], edge((abs(slate + 6.0) - 0.7) * u) * 0.5);
    for (var i = 0; i < 2; i++) {
        var p = v - vec2(22.0, 86.0);
        if (i == 1) { p = turn(p, -s.p.x) + vec2(0.0, 17.0); }
        let q = p - vec2(128.0, 0.0);
        let bar = box(q, vec2(130.0, 8.5), 2.0);
        c = over(c, s.ink[0], edge(bar * u));
        let lean = select(1.0, -1.0, i == 0);
        let stripe = (abs(fract((p.x + lean * p.y * 0.9) / 52.0) - 0.5) - 0.25) * 52.0 * 0.74;
        c = over(c, s.ink[1], edge(max(stripe, bar + 1.6) * u));
    }
    let hinge = length(v - vec2(30.0, 78.0));
    c = over(c, s.ink[2], edge((hinge - 3.4) * u));
    // The dust of the blow.
    let hit = s.p.y;
    if (hit > 0.0 && hit < 1.0) {
        for (var i = 0; i < 7; i++) {
            let j = f32(i);
            let a = -0.15 - 0.42 * j;
            let far = 14.0 + 34.0 * (1.0 - pow(1.0 - hit, 2.0)) * (0.7 + 0.3 * hash(vec2(j, 2.0)));
            let d = reach(v, vec2(276.0, 77.0) + vec2(cos(a), sin(a)) * far, vec2(276.0, 77.0) + vec2(cos(a), sin(a)) * (far + 12.0 * (1.0 - hit)));
            c = over(c, s.ink[2], edge((d - 1.4) * u) * (1.0 - hit));
        }
    }
    return c;
}

// ---- light ----

/// Dust that floats in light: soft, of different sizes, each on its own slow way.
fn dust(at: vec2<f32>, g: f32, t: f32) -> f32 {
    let p = at - vec2(t * 5.0, 0.0);
    let i = floor(p / g);
    let a = hash(i + 3.0);
    let b = hash(i + 7.0);
    let way = vec2(sin(t * (0.21 + 0.2 * a) + a * 40.0), cos(t * (0.17 + 0.2 * b) + b * 40.0));
    let v = p - (i + 0.5 + 0.2 * (vec2(b, hash(i + 13.0)) - 0.5) + 0.2 * way) * g;
    let r = 0.9 + 1.9 * a * a;
    let blink = 0.55 + 0.45 * sin(t * (0.5 + b) + a * 30.0);
    return exp(-dot(v, v) / (r * r)) * blink * step(0.3, b) * (1.15 - 0.7 * a);
}

/// The light of a projector. It starts at p.xy, spreads by p.z for every pixel, reaches p.w far.
/// q: how strong, how wide it is at the start. ink: the light, the dust in it.
fn beam(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let v = at - s.p.xy;
    if (v.x < 0.0 || v.x > s.p.w) { return vec4(0.0); }
    let half = s.q.y + v.x * s.p.z;
    let y = v.y / half;
    if (abs(y) > 1.3) { return vec4(0.0); }
    let t = s.a.z;
    let rays = 0.82 + 0.18 * noise(y * 3.0 + 20.0 + t * 0.3, 3.0);
    let far = 1.0 - smoothstep(0.55, 1.0, v.x / s.p.w);
    // Brightest at the lamp, and in the middle.
    let on = (1.0 - smoothstep(0.55, 1.3, abs(y))) * far * (0.7 + 0.3 * exp(-v.x / 120.0));
    var c = vec4(s.ink[0].rgb, s.ink[0].a * on * rays * s.q.x);
    return over(c, s.ink[1], (dust(at, 26.0, t) + dust(at + 71.0, 41.0, t * 0.7)) * on);
}

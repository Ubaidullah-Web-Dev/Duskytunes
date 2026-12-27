// Cosmos: the night sky, the dial with its orbits, constellations and moons.

const ROUNDS_ITSELF = -1;

fn draw(kind: i32, at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    switch kind {
        case 0: { return tapped(at); }
        case 1: { return hearted(at, size); }
        case 2: { return open(at, size); }
        case 4: { return sky(at, size); }
        case 5: { return dial(at, size); }
        case 6: { return figure(at, size); }
        case 7: { return plate(at, size); }
        case 8: { return moon(at, size); }
        case 9: { return ruler(at, size); }
        case 10: { return one_star(at, size); }
        default: { return comet(at, size); }
    }
}

/// Distance to a star with four points that reach `r` far.
fn star(v: vec2<f32>, r: f32) -> f32 {
    let q = abs(v);
    let p = vec2(max(q.x, q.y), min(q.x, q.y));
    let m = r * 0.165;
    let n = normalize(vec2(m, r - m));
    return max(dot(p - vec2(r, 0.0), n), p.x - r);
}
fn glow(d: f32, far: f32) -> f32 {
    let k = clamp(1.0 - d / max(far, 0.001), 0.0, 1.0);
    return k * k;
}
fn ring(d: f32, r: f32, w: f32) -> f32 {
    return edge(abs(d - r) - w * 0.5);
}
/// A line of dots `pitch` apart, `along` being the way travelled on it.
fn dotted(along: f32, off: f32, pitch: f32, r: f32) -> f32 {
    return edge(length(vec2((fract(along / pitch) - 0.5) * pitch, off)) - r);
}
/// From the top, the way a clock runs, 0 to 2 PI.
fn clock(v: vec2<f32>) -> f32 {
    let a = atan2(v.x, -v.y);
    return select(a, a + 2.0 * PI, a < 0.0);
}
fn hands(a: f32) -> vec2<f32> {
    return vec2(sin(a), -cos(a));
}

/// A star flashes, and a small planet runs once around it.
fn tapped(at: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let slow = 1.0 - pow(1.0 - t, 3.0);
    let gone = 1.0 - t;
    let v = at - s.p.zw;
    let r = 6.0 + 17.0 * slow;
    var c = over(vec4(0.0), s.ink[0], ring(length(v), r, 1.3) * gone);
    c = over(c, s.ink[0], edge(star(v, 4.0 + 20.0 * slow * gone * 2.0)) * gone);
    return over(c, s.ink[2], edge(length(v - hands(slow * 6.2) * r) - 2.8 * gone) * step(t, 0.97));
}

/// The heart fills like the moon, and stars fly from it.
fn hearted(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let u = s.p.z / 24.0;
    let up = s.p.w > 0.5;
    let v = at - size * 0.5;
    let soft = t * t * (3.0 - 2.0 * t);
    let full = s.ink[0];
    var c = over(vec4(0.0), s.ink[1], edge(abs(heart(v, u)) - 0.75 * u));
    let far = u * 12.0;
    let k = select(1.0 - soft, min(soft * 1.5, 1.0), up);
    // The shadow leaves to the left, or comes back from the right.
    let half = sqrt(max(far * far - v.y * v.y, 0.0));
    let lit = (1.0 - 2.0 * k) * half - v.x;
    c = over(c, full, edge(max(body(v, u, 1.0), lit)));
    if (up) {
        let hit = clamp((t - 0.36) / 0.64, 0.0, 1.0);
        let out = 1.0 - pow(1.0 - hit, 3.0);
        let on = step(0.001, hit) * (1.0 - hit);
        c = over(c, full, ring(length(v), u * (12.0 + 9.0 * out), u * 0.7) * on);
        for (var i = 0; i < 6; i++) {
            let a = f32(i) * PI / 3.0 + 0.4;
            let far = u * (11.0 + (9.0 + 4.0 * f32(i % 2)) * out);
            c = over(c, s.ink[2], edge(star(v - hands(a) * far, u * (4.6 - 2.6 * hit))) * step(0.001, on));
        }
    }
    return c;
}

/// An orbit with its marks grows out of the middle and runs past the page.
fn open(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let v = at - size * vec2(0.5, 0.46);
    let d = length(v);
    let k = 1.0 - pow(1.0 - t, 2.4);
    let r = length(size) * 0.62 * k;
    let gone = pow(1.0 - t, 0.8);
    let a = clock(v);
    let line = s.ink[1];
    var c = over(vec4(0.0), line, ring(d, r, 1.6) * gone);
    c = over(c, line, ring(d, r + 18.0, 1.0) * gone * 0.6);
    let pitch = PI / 90.0;
    let i = round(a / pitch);
    let side = abs(a - i * pitch) * d - 0.6;
    let long = select(select(5.0, 9.0, i32(i) % 5 == 0), 16.0, i32(i) % 15 == 0);
    c = over(c, line, edge(max(side, abs(d - r - 18.0 + long * 0.5) - long * 0.5)) * gone * 0.8);
    c = over(c, line, dotted(a * d, d - r * 0.7, 9.0, 1.1) * gone * 0.6);
    for (var j = 0; j < 3; j++) {
        let b = f32(j) * 2.1 + s.p.z + k * 1.5;
        let on = r * select(1.0, 0.7, j == 1);
        c = over(c, s.ink[2], edge(star(v - hands(b) * on, 13.0 - 3.0 * f32(j))) * gone);
    }
    return c;
}

fn spot(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let a = mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x);
    let b = mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), u.x);
    return mix(a, b, u.y);
}
fn cloud(p: vec2<f32>) -> f32 {
    // Every layer is turned, or the squares of the noise would show.
    let q = turn(p, 0.62);
    return spot(q) * 0.5 + spot(turn(q, 1.1) * 2.1 + 7.0) * 0.27 + spot(turn(q, 2.3) * 4.3 + 3.0) * 0.15
        + spot(turn(q, 0.5) * 8.9 + 5.0) * 0.08;
}
/// p: how far it is turned (x, y), how many stars (0..1), how strong the band of light is.
/// ink: stars, the band.
fn sky(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let v = at + s.p.xy;
    // The band runs from the upper left to the lower right.
    let along = at.x / size.x + 1.0 - at.y / size.y + s.p.x * 0.00016;
    let wisp = cloud(v * 0.0042);
    let off = (along - 1.0) * 2.1 + (wisp - 0.5) * 0.7;
    var light = exp(-off * off * 1.9) * (0.74 + 0.5 * cloud(v * 0.006 + 31.0));
    // Without a little noise the soft light would show steps.
    light += (hash(at) - 0.5) * 0.03;
    var c = vec4(s.ink[1].rgb, clamp(light * s.p.w, 0.0, 1.0) * s.ink[1].a);
    let lives = s.a.z > 0.0;
    let small = 44.0;
    let i = floor(v / small);
    let h = hash(i + 3.0);
    if (h < s.p.z) {
        let w = vec2(hash(i + 11.0), hash(i + 23.0));
        let bright = hash(i + 41.0);
        let r = 0.45 + pow(bright, 5.0) * 1.7;
        var a = 0.2 + 0.68 * hash(i + 57.0);
        if (lives) { a *= 0.78 + 0.22 * sin(s.a.z * (0.7 + 2.0 * w.x) + w.y * 40.0); }
        c = over(c, s.ink[0], edge(length((fract(v / small) - 0.1 - w * 0.8) * small) - r) * a);
    }
    let large = 214.0;
    let u = v * 1.0 + s.p.xy * 0.45;
    let j = floor(u / large);
    if (hash(j + 71.0) < s.p.z * 0.62) {
        let w = vec2(hash(j + 83.0), hash(j + 97.0));
        var r = 4.0 + 4.2 * w.y;
        if (lives) { r *= 1.0 + 0.55 * heard(w.x) + 0.1 * sin(s.a.z * 1.3 + w.x * 30.0); }
        let q = (fract(u / large) - 0.1 - w * 0.8) * large;
        c = over(c, s.ink[0], glow(length(q), r * 2.4) * 0.16);
        // The large ones are the first to go when it gets darker.
        c = over(c, s.ink[0], edge(star(q, r)) * 0.78 * s.ink[0].a);
    }
    return c;
}

/// The dial around the cover. p: the size of the cover (radius), how far the song is, how near the
/// pointer is, how thick its lines are. q: 0 without the marks. ink: gold, light.
fn dial(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let k = s.p.w;
    let r0 = s.p.x;
    let r = r0 * 2.1;
    let v = at - size * 0.5;
    let d = length(v);
    let a = clock(v);
    let gold = s.ink[0];
    let light = s.ink[1];
    var c = vec4(0.0);
    if (d < r + 3.0) {
        // The light around the cover beats with the bass.
        c = over(c, gold, glow(d - r0, r0 * 0.42) * step(r0, d) * (0.05 + 0.4 * bass()));
        c = over(c, gold, ring(d, r0 + 9.0 * k, 1.4) * 0.8);
        c = over(c, gold, ring(d, r0 * 1.36, 1.0) * 0.48);
        let n = round(2.0 * PI * r0 * 1.72 / 9.0);
        let w = a / (2.0 * PI) * n;
        c = over(c, gold, dotted(w * 9.0, d - r0 * 1.72, 9.0, 1.0) * 0.6);
    }
    c = over(c, gold, ring(d, r, 1.0) * 0.38);
    c = over(c, gold, ring(d, r + 16.0 * k, 1.0) * 0.38);
    // The marks reach out with the music, low in the middle below, high at the top.
    let many = select(180.0, 90.0, r < 125.0);
    let pitch = 2.0 * PI / many;
    let i = i32(round(a / pitch)) % i32(many);
    let to = min(f32(i), many - f32(i)) / many * 2.0;
    let calm = smoothstep(0.0, 0.05, to);
    let long = select(select(6.0, 10.0, i % 5 == 0), 16.0, i % 15 == 0) * k;
    let out = heard(1.0 - to) * 26.0 * k * calm;
    let side = abs(a - round(a / pitch) * pitch) * d - 0.55;
    let mark = max(side, max(r + 16.0 * k - long - d, d - r - 16.0 * k - out));
    c = over(c, gold, edge(mark) * select(0.5, 0.95, i % 15 == 0));
    // The way of the song.
    let end = clamp(s.p.y, 0.0, 1.0) * 2.0 * PI;
    let thick = (2.4 + s.p.z) * k;
    var way = min(length(v - vec2(0.0, -r)), length(v - hands(end) * r));
    if (a <= end) { way = min(way, abs(d - r)); }
    c = over(c, gold, edge(way - thick));
    let q = length(v - hands(end) * r);
    let knob = (9.5 + 3.0 * s.p.z + 3.0 * bass()) * max(k, 0.62);
    c = over(c, gold, glow(q, knob * 3.2) * 0.85);
    c = over(c, light, edge(q - knob));
    return over(c, gold, edge(star(v + vec2(0.0, r + 30.0 * k), 11.0 * k)));
}

fn point(i: i32) -> vec2<f32> {
    let two = s.ink[2 + i / 2];
    return select(two.zw, two.xy, i % 2 == 0);
}
/// Stars joined by a line. p: how many, how far it is drawn (in stars), how large they are, how
/// thick the line. q: 1 to dot what is still to come, 1 to have the newest one large and gold, how
/// far it fades at the upper and lower edge, how visible what is to come is.
/// ink: the line, the stars, then two places each.
fn figure(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let n = i32(s.p.x);
    let gone = s.p.y;
    let gold = s.ink[0];
    var c = vec4(0.0);
    for (var i = 0; i < n - 1; i++) {
        let a = point(i);
        let b = point(i + 1);
        let e = b - a;
        let long = max(length(e), 0.001);
        let k = clamp(gone - f32(i), 0.0, 1.0);
        if (k > 0.0) { c = over(c, gold, edge(reach(at, a, a + e * k) - s.p.w * 0.5) * 0.85); }
        if (k < 1.0 && s.q.x > 0.5) {
            let w = dot(at - a, e) / long;
            if (w > k * long && w < long) {
                c = over(c, gold, dotted(w, dot(at - a, vec2(-e.y, e.x)) / long, 9.0, 1.1) * s.q.w);
            }
        }
    }
    if (s.p.z > 0.0) {
        for (var i = 0; i < n; i++) {
            let v = at - point(i);
            let there = clamp((gone - f32(i)) * 4.0 + 1.0, 0.0, 1.0);
            let next = clamp((gone - f32(i) - 1.0) * 4.0 + 1.0, 0.0, 1.0);
            let own = s.p.z * (0.8 + 0.3 * hash(vec2(f32(i) + 5.0, 9.0)));
            let now = there * (1.0 - next) * s.q.y;
            let ink = mix(s.ink[1], gold, now);
            if (now > 0.0) { c = over(c, gold, glow(length(v), own * 3.6) * 0.4 * now); }
            let big = own * (0.62 + 0.38 * there + 0.85 * now);
            c = over(c, ink, edge(star(v, big)) * mix(s.q.w, 1.0, there));
        }
    }
    if (s.q.z > 0.0) { c.a *= smoothstep(0.0, s.q.z, min(at.y, size.y - at.y)); }
    return c;
}

/// Sixteen constellations, each drawn in one line that may go back over itself.
fn known(i: i32) -> array<vec2<f32>, 12> {
    let o = vec2(0.0, 0.0);
    switch i {
        case 0 { return array<vec2<f32>, 12>(vec2(0.2, 0.2), vec2(0.42, 0.32), vec2(0.6, 0.26), vec2(0.8, 0.42), vec2(0.66, 0.62), vec2(0.4, 0.66), vec2(0.42, 0.32), o, o, o, o, o); }
        case 1 { return array<vec2<f32>, 12>(vec2(0.14, 0.6), vec2(0.32, 0.4), vec2(0.5, 0.52), vec2(0.68, 0.32), vec2(0.88, 0.44), o, o, o, o, o, o, o); }
        case 2 { return array<vec2<f32>, 12>(vec2(0.5, 0.14), vec2(0.5, 0.38), vec2(0.28, 0.56), vec2(0.5, 0.38), vec2(0.74, 0.52), vec2(0.5, 0.38), vec2(0.5, 0.8), o, o, o, o, o); }
        case 3 { return array<vec2<f32>, 12>(vec2(0.2, 0.3), vec2(0.34, 0.5), vec2(0.26, 0.74), vec2(0.52, 0.62), vec2(0.8, 0.76), vec2(0.7, 0.48), vec2(0.84, 0.24), vec2(0.5, 0.36), vec2(0.2, 0.3), o, o, o); }
        case 4 { return array<vec2<f32>, 12>(vec2(0.3, 0.16), vec2(0.62, 0.24), vec2(0.7, 0.5), vec2(0.44, 0.56), vec2(0.36, 0.82), vec2(0.72, 0.8), o, o, o, o, o, o); }
        case 5 { return array<vec2<f32>, 12>(vec2(0.5, 0.16), vec2(0.6, 0.4), vec2(0.84, 0.42), vec2(0.64, 0.56), vec2(0.72, 0.82), vec2(0.5, 0.66), vec2(0.28, 0.82), vec2(0.36, 0.56), vec2(0.16, 0.42), vec2(0.4, 0.4), vec2(0.5, 0.16), o); }
        case 6 { return array<vec2<f32>, 12>(vec2(0.39, 0.53), vec2(0.5, 0.5), vec2(0.61, 0.47), vec2(0.76, 0.2), vec2(0.26, 0.24), vec2(0.39, 0.53), vec2(0.26, 0.8), vec2(0.76, 0.84), vec2(0.61, 0.47), o, o, o); }
        case 7 { return array<vec2<f32>, 12>(vec2(0.38, 0.16), vec2(0.22, 0.23), vec2(0.24, 0.37), vec2(0.37, 0.46), vec2(0.3, 0.64), vec2(0.66, 0.66), vec2(0.86, 0.74), vec2(0.7, 0.5), vec2(0.37, 0.46), o, o, o); }
        case 8 { return array<vec2<f32>, 12>(vec2(0.56, 0.14), vec2(0.33, 0.22), vec2(0.52, 0.34), vec2(0.56, 0.14), vec2(0.52, 0.34), vec2(0.36, 0.44), vec2(0.46, 0.84), vec2(0.66, 0.74), vec2(0.52, 0.34), o, o, o); }
        case 9 { return array<vec2<f32>, 12>(vec2(0.82, 0.18), vec2(0.65, 0.24), vec2(0.55, 0.36), vec2(0.49, 0.5), vec2(0.47, 0.66), vec2(0.36, 0.8), vec2(0.21, 0.78), vec2(0.16, 0.64), vec2(0.27, 0.57), o, o, o); }
        case 10 { return array<vec2<f32>, 12>(vec2(0.52, 0.15), vec2(0.75, 0.29), vec2(0.58, 0.47), vec2(0.34, 0.36), vec2(0.52, 0.15), vec2(0.34, 0.36), vec2(0.27, 0.62), vec2(0.42, 0.85), o, o, o, o); }
        case 11 { return array<vec2<f32>, 12>(vec2(0.4, 0.29), vec2(0.34, 0.14), vec2(0.17, 0.2), vec2(0.23, 0.35), vec2(0.4, 0.29), vec2(0.61, 0.35), vec2(0.73, 0.21), vec2(0.86, 0.38), vec2(0.7, 0.53), vec2(0.45, 0.54), vec2(0.33, 0.7), vec2(0.57, 0.85)); }
        case 12 { return array<vec2<f32>, 12>(vec2(0.18, 0.82), vec2(0.31, 0.54), vec2(0.42, 0.8), vec2(0.31, 0.54), vec2(0.36, 0.2), vec2(0.64, 0.16), vec2(0.67, 0.52), vec2(0.58, 0.78), vec2(0.67, 0.52), vec2(0.83, 0.76), o, o); }
        case 13 { return array<vec2<f32>, 12>(vec2(0.22, 0.24), vec2(0.82, 0.38), vec2(0.42, 0.82), vec2(0.22, 0.24), o, o, o, o, o, o, o, o); }
        case 14 { return array<vec2<f32>, 12>(vec2(0.16, 0.32), vec2(0.19, 0.53), vec2(0.32, 0.69), vec2(0.5, 0.75), vec2(0.68, 0.69), vec2(0.81, 0.53), vec2(0.84, 0.32), o, o, o, o, o); }
        default { return array<vec2<f32>, 12>(vec2(0.15, 0.16), vec2(0.3, 0.36), vec2(0.63, 0.31), vec2(0.67, 0.62), vec2(0.35, 0.67), vec2(0.3, 0.36), vec2(0.63, 0.31), vec2(0.85, 0.15), o, o, o, o); }
    }
}
/// A plate from a star atlas. p: which constellation, 1 to mirror it, a
/// number to vary the sky, how far the line is drawn. ink: gold, stars, the band, the ground.
fn plate(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    var count = array<i32, 16>(7, 5, 7, 9, 6, 11, 9, 9, 9, 9, 8, 12, 10, 4, 7, 8);
    let gold = s.ink[0];
    let v = at - size * 0.5;
    let d = length(v);
    var c = s.ink[3];
    let along = at.x / size.x + at.y / size.y - 1.0;
    c = over(c, s.ink[2], exp(-along * along * 6.0) * (0.5 + 0.7 * cloud(at * 0.02 + s.p.z)));
    let cell = 34.0;
    let i = floor(at / cell);
    let h = hash(i + s.p.z);
    if (h < 0.6) {
        let w = vec2(hash(i + 11.0 + s.p.z), hash(i + 23.0 + s.p.z));
        c = over(c, s.ink[1], edge(length((fract(at / cell) - 0.1 - w * 0.8) * cell) - 0.4 - h * 1.1) * (0.2 + w.x * 0.5));
    }
    let r = min(size.x, size.y);
    c = over(c, gold, ring(d, r * 0.45, 1.0) * 0.24);
    let n = round(2.0 * PI * r * 0.32 / 8.0);
    c = over(c, gold, dotted(clock(v) / (2.0 * PI) * n * 8.0, d - r * 0.32, 8.0, 0.8) * 0.26);
    let kind = i32(s.p.x) % 16;
    var figure = known(kind);
    let all = count[kind];
    let flip = i32(s.p.y);
    let gone = s.p.w * f32(all - 1);
    var last = vec2(0.0);
    for (var j = 0; j < all; j++) {
        var p = figure[j];
        if (flip % 2 == 1) { p.x = 1.0 - p.x; }
        p = (p - 0.5) * vec2(min(size.x, size.y * 1.1), min(size.y, size.x * 1.24)) + size * 0.5;
        if (j > 0) {
            let k = clamp(gone - f32(j - 1), 0.0, 1.0);
            if (k > 0.0) { c = over(c, gold, edge(reach(at, last, last + (p - last) * k) - 0.65) * 0.78); }
        }
        last = p;
    }
    for (var j = 0; j < all; j++) {
        var p = figure[j];
        if (flip % 2 == 1) { p.x = 1.0 - p.x; }
        p = (p - 0.5) * vec2(min(size.x, size.y * 1.1), min(size.y, size.x * 1.24)) + size * 0.5;
        var big = select(9.0, 15.0, j % 3 == 0) * clamp(r / 210.0, 0.35, 1.5);
        if (s.a.z > 0.0) { big *= 1.0 + 0.4 * heard(0.06 + f32(j) * 0.09); }
        let q = at - p;
        c = over(c, s.ink[1], glow(length(q), big * 1.9) * 0.2);
        c = over(c, s.ink[1], edge(star(q, big)));
    }
    return c;
}

/// The shadow on a round picture. p: how much of it is dark. ink: the shadow, the ring.
fn moon(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let r = size.x * 0.5;
    let v = at - size * 0.5;
    let d = length(v);
    let half = sqrt(max(r * r - v.y * v.y, 0.0));
    let dark = smoothstep(-2.5, 2.5, v.x - (1.0 - 2.0 * s.p.x) * half);
    let c = over(vec4(0.0), s.ink[0], dark * edge(d - r));
    return over(c, s.ink[1], ring(d, r - 0.8, 1.4));
}

/// The timeline as the scale of an instrument, with a star on it. p: where the star is, how near the
/// pointer is, how many seconds the song has, how alive it is. q: 1 without the marks.
/// ink: gold, the star, what lies ahead.
fn ruler(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let x = s.p.x;
    let edges = min(size.y * 0.5, 14.0);
    let y = at.y - size.y * 0.5;
    let wide = size.x - 2.0 * edges;
    let along = at.x - edges;
    var steps = array<f32, 9>(1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 300.0, 600.0);
    let px = wide / max(s.p.z, 1.0);
    var pitch = 600.0;
    for (var i = 8; i >= 0; i--) {
        if (steps[i] * px >= 7.0) { pitch = steps[i]; }
    }
    let major = select(600.0, 60.0, pitch < 60.0);
    let n = round(along / px / pitch);
    let on = n * pitch * px;
    let tall = select(4.0, 9.0, fract(n * pitch / major + 0.0001) < 0.001) * clamp(size.y / 30.0, 0.6, 1.2);
    let there = n >= 0.0 && on <= wide + 0.5;
    var c = vec4(0.0);
    if (there) {
        let c1 = select(s.ink[2], s.ink[0], tall > 6.0);
        c = over(c, c1, edge(max(abs(along - on) - 0.5, abs(y) - tall)) * select(0.75, 0.9, tall > 6.0));
    }
    c = over(c, s.ink[2], edge(reach(vec2(along, y), vec2(0.0, 0.0), vec2(wide, 0.0)) - 0.5) * 0.5);
    let front = x - edges;
    // What is played is brighter towards the star.
    let near = 0.55 + 0.45 * smoothstep(front - 190.0, front, along);
    c = over(c, s.ink[0], edge(reach(vec2(along, y), vec2(0.0), vec2(max(front, 0.0), 0.0)) - 1.5 - 0.6 * s.p.y) * near);
    let v = vec2(along - front, y);
    let r = min(size.y * 0.5, (13.0 + 4.0 * s.p.y) * clamp(size.y / 34.0, 0.7, 1.15)) - 0.5;
    c = over(c, s.ink[0], glow(length(v), r * 1.35) * (0.3 + 0.3 * s.p.w));
    return over(c, s.ink[1], edge(star(v, r)));
}

/// p: how far it reaches, how much it is turned, how strong its glow is. ink: the star, the glow.
fn one_star(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let v = turn(at - size * 0.5, s.p.y);
    let c = over(vec4(0.0), s.ink[1], glow(length(v), min(size.x, size.y) * 0.5) * s.p.z);
    return over(c, s.ink[0], edge(star(v, s.p.x)));
}

/// A shooting star. p: how far it is, where it begins (0..1), a number to vary it. ink: gold, light.
fn comet(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let start = size * vec2(s.p.y, -0.06);
    let way = vec2(-size.x * 0.62, size.y * 0.78);
    let long = length(way);
    let e = way / long;
    let k = 1.0 - pow(1.0 - clamp(t / 0.72, 0.0, 1.0), 1.7);
    let head = long * k;
    let v = at - start;
    let x = dot(v, e);
    let y = dot(v, vec2(-e.y, e.x)) + 26.0 * sin(x / long * PI);
    let tail = min(head, 460.0) * (1.0 - smoothstep(0.62, 1.0, t)) + 1.0;
    let behind = (head - x) / tail;
    let a = 1.0 - smoothstep(0.66, 0.92, t);
    var c = vec4(0.0);
    if (behind > 0.0 && behind < 1.0) {
        let w = 2.6 * (1.0 - behind);
        c = over(c, s.ink[0], glow(abs(y), 15.0 * (1.0 - behind)) * 0.32 * (1.0 - behind));
        c = over(c, mix(s.ink[1], s.ink[0], min(behind * 2.4, 1.0)), edge(abs(y) - w) * pow(1.0 - behind, 1.3));
    }
    // Sparks stay behind and go out.
    for (var i = 0; i < 9; i++) {
        let h = hash(vec2(f32(i) + 3.0, s.p.z));
        let on = (0.12 + 0.84 * (f32(i) + h) / 9.0);
        let since = (k - on) * 3.2;
        if (since > 0.0 && since < 1.0) {
            let q = vec2(x - on * long, y - (h - 0.5) * 70.0 * since);
            c = over(c, s.ink[1], edge(star(q, 7.0 * (1.0 - since))) * (1.0 - since));
        }
    }
    let q = vec2(x - head, y);
    c = over(c, s.ink[0], glow(length(q), 54.0) * 0.55);
    c = over(c, s.ink[1], edge(star(turn(q, 0.5), 19.0)));
    c.a *= a;
    return c;
}

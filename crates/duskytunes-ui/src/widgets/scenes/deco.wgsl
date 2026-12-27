// Deco: a theatre of the twenties. Rays of gold, frames with stepped corners, doors and diamonds.

const ROUNDS_ITSELF = -1;

fn draw(kind: i32, at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    switch kind {
        case 0: { return tapped(at); }
        case 1: { return hearted(at, size); }
        case 2: { return open(at, size); }
        case 4: { return fan(at, size); }
        case 5: { return gilt(at, size); }
        case 6: { return door(at, size); }
        case 7: { return rail(at, size); }
        case 8: { return gem(at, size); }
        case 9: { return gauge(at, size); }
        case 10: { return beams(at, size); }
        case 11: { return tower(at, size); }
        default: { return ornament(at, size); }
    }
}

// ---- shapes ----

fn eight(p: vec2<f32>, r: f32) -> f32 {
    let a = abs(p);
    return max(max(a.x, a.y) - r, (a.x + a.y - r * 1.41421) * 0.70711);
}
fn diamond(p: vec2<f32>, r: f32) -> f32 {
    let a = abs(p);
    return (a.x * 1.39 + a.y - r) * 0.584;
}
fn below(p: vec2<f32>, d: f32) -> f32 {
    return max(d, p.y);
}
/// Gold catches the light in bands. `t`: how far along it is. ink: light, plain and dark gold.
fn metal(t: f32, light: vec4<f32>, plain: vec4<f32>, dark: vec4<f32>) -> vec4<f32> {
    let x = clamp(t, 0.0, 1.0);
    var c = mix(dark, light, smoothstep(0.0, 0.34, x));
    c = mix(c, plain, smoothstep(0.34, 0.62, x));
    return mix(c, dark, smoothstep(0.62, 1.0, x));
}
fn slant(at: vec2<f32>, size: vec2<f32>) -> f32 {
    return (at.x / size.x + at.y / size.y) * 0.5;
}

// ---- what happens ----

/// An octagon opens around the pointer, with a short ray at every corner.
fn tapped(at: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let slow = 1.0 - pow(1.0 - t, 3.0);
    let gone = 1.0 - t;
    let v = at - s.p.zw;
    var c = over(vec4(0.0), s.ink[0], edge(abs(eight(v, 5.0 + slow * 15.0)) - 1.6 * gone));
    let a = atan2(v.y, v.x) / (PI / 4.0);
    let w = (fract(a) - 0.5) * PI / 4.0;
    let q = vec2(cos(w), sin(w)) * length(v);
    let ray = abs(q.x - 13.0 - slow * 19.0) * 0.16 + abs(q.y) - 1.9 * gone;
    return over(c, s.ink[1], edge(ray) * step(t, 0.96));
}

/// The heart is gilded from its middle, and rays stand around it for a moment.
fn hearted(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let u = s.p.z / 24.0;
    let up = s.p.w > 0.5;
    let v = at - size * 0.5;
    let slow = 1.0 - pow(1.0 - t, 3.0);
    var c = over(vec4(0.0), s.ink[1], edge(abs(heart(v, u)) - 0.75 * u));
    let k = select(1.0 - slow, min(slow * 1.25, 1.0), up);
    c = over(c, s.ink[0], edge(max(body(v, u, 1.0), diamond(v, k * u * 25.0))));
    if (up) {
        let hit = clamp((t - 0.2) / 0.8, 0.0, 1.0);
        let a = (atan2(v.x, -v.y) / (2.0 * PI) + 1.0) * 16.0;
        let w = abs(fract(a) - 0.5) * PI / 8.0 * length(v);
        let long = select(5.0, 9.0, (i32(floor(a)) & 1) == 0) * u * sin(hit * PI);
        let near = u * (13.0 + 7.0 * (1.0 - pow(1.0 - hit, 3.0)));
        let ray = max(w - 0.9 * u, abs(length(v) - near - long * 0.5) - long * 0.5);
        c = over(c, s.ink[2], edge(ray) * step(0.01, hit) * step(hit, 0.99));
    }
    return c;
}

/// A fan covers the page. It folds from its middle to both sides, one blade after the other.
fn open(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let k = 1.0 - pow(1.0 - t, 2.2);
    let v = at - vec2(size.x * 0.5, size.y * 1.12);
    let far = atan2(size.x * 0.5, size.y * 0.12) + 0.02;
    let blade = far / 9.0;
    let a = abs(atan2(v.x, -v.y));
    let r = length(v);
    let from_mid = a - k * (far + blade);
    let veil = s.ink[0];
    var c = vec4(veil.rgb, veil.a * edge(-from_mid * r));
    let line = s.ink[1];
    // The folds of the blades that still stand, and the two that move, with a double edge.
    let fold = abs(fract((a - k * (far + blade)) / blade + 0.5) - 0.5) * blade * r;
    c = over(c, line, edge(max(fold - 0.7, -from_mid * r)) * 0.4 * (1.0 - t));
    c = over(c, line, edge(abs(from_mid * r) - 2.6) * min((1.0 - t) * 6.0, 1.0));
    c = over(c, line, edge(abs(from_mid * r + 9.0) - 0.8) * min((1.0 - t) * 6.0, 1.0) * 0.8);
    return c;
}

/// Two searchlights that cross over the house, and what they catch. p: time, a number.
fn beams(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let there = smoothstep(0.0, 0.16, t) * (1.0 - smoothstep(0.7, 1.0, t));
    let swing = t * t * (3.0 - 2.0 * t);
    var light = 0.0;
    for (var i = 0; i < 2; i++) {
        let side = f32(i) * 2.0 - 1.0;
        let v = at - vec2(size.x * (0.5 + side * 0.54), size.y * 1.06);
        let a = atan2(v.x, -v.y) + side * mix(1.18, 0.1, swing);
        let r = length(v);
        let wide = 0.06 + 0.012 * sin(s.p.y);
        let beam = 1.0 - smoothstep(wide * 0.55, wide, abs(a));
        light += beam * (1.0 - 0.72 * smoothstep(0.0, length(size), r)) * 0.3;
    }
    // Gold dust floats in the light.
    let g = at + vec2(sin(at.y * 0.02 + t * 2.0) * 8.0, t * 46.0);
    let i = floor(g / 34.0);
    let h = vec2(hash(i + s.p.y), hash(i + 41.0));
    let mote = diamond((fract(g / 34.0) - 0.2 - h * 0.6) * 34.0, 1.6 + 2.6 * h.x);
    var c = over(vec4(0.0), s.ink[0], light * there);
    return over(c, s.ink[1], edge(mote) * min(light * 3.2, 1.0) * there * step(0.45, h.y));
}

// ---- grounds ----

/// Rays that rise from a point, with arches over it. p: that point, how many rays, how far they
/// reach; q: from which part of the height on it fades into the page, the radius of the arches,
/// how far the fan is open, 1 for rays all around.
/// ink: the rays, light, plain and dark gold, the ground, the page below.
fn fan(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let v = at - s.p.xy;
    let r = length(v);
    let all = s.q.w > 0.5;
    let whole = select(PI, 2.0 * PI, all);
    let a = select(atan2(-v.y, v.x), atan2(v.x, -v.y) + PI, all);
    let up = select(edge(v.y), 1.0, all);
    var c = s.ink[4];
    let w = a / whole * s.p.z;
    let i = floor(w);
    // The outer ones follow the high notes, the middle the low ones.
    let part = abs((i + 0.5) / s.p.z * 2.0 - 1.0);
    var loud = 0.5;
    if (s.a.z > 0.0) { loud = 0.22 + 1.1 * heard(0.02 + 0.7 * part); }
    let ray = edge((abs(fract(w) - 0.3) - 0.2) * whole / s.p.z * r);
    let there = step(part, s.q.z);
    let deep = 1.0 - smoothstep(0.0, s.p.w * (0.7 + 0.5 * loud), r);
    c = over(c, s.ink[0], ray * there * up * (0.12 + 0.88 * deep) * (0.42 + 0.62 * loud));
    if (s.q.y > 0.0) {
        let gold = metal(0.5 + v.x / s.q.y * 0.5, s.ink[1], s.ink[2], s.ink[3]);
        let beat = 3.0 * bass() * step(0.001, s.a.z);
        c = over(c, gold, edge(abs(r - s.q.y) - 1.5) * up);
        c = over(c, gold, edge(abs(r - s.q.y - 12.0 - beat) - 0.6) * up);
        c = over(c, gold, edge(abs(r - s.q.y - 24.0 - beat * 2.0) - 0.6) * up);
    }
    if (s.q.x < 1.0) {
        let low = smoothstep(s.q.x, 1.0, at.y / size.y);
        c = mix(c, s.ink[5], low);
    }
    return c;
}

/// A double frame in gold. p: how large the cut corners are, how thick it is, how far in the second
/// line is, 1 for an octagon; q: how far a gleam has run over it, 1 to fill it.
/// ink: light, plain and dark gold, the ground between the lines.
fn gilt(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let v = at - size * 0.5;
    let half = size * 0.5 - s.p.y * 0.5 - 0.5;
    let thick = s.p.y * 0.5;
    var d = stepped(v, half, s.p.x);
    var e = stepped(v, half - s.p.z, s.p.x);
    if (s.p.w > 0.5) {
        d = eight(v, min(half.x, half.y));
        e = eight(v, min(half.x, half.y) - s.p.z);
    }
    let inside = select(e, -e, s.q.y < 0.5);
    var c = over(vec4(s.ink[3].rgb, 0.0), s.ink[3], edge(select(d, max(d, inside), s.q.y < 0.5)));
    let way = slant(at, size);
    var gold = metal(way, s.ink[0], s.ink[1], s.ink[2]);
    let gleam = exp(-pow((way - s.q.x * 1.5 + 0.25) * 9.0, 2.0)) * step(0.001, s.q.x) * step(s.q.x, 0.999);
    gold = vec4(mix(gold.rgb, vec3(1.0), gleam * 0.75), gold.a);
    c = over(c, gold, edge(abs(d) - thick));
    return over(c, gold, edge(abs(e) - 0.55) * 0.9);
}

// ---- programmes ----

fn hoop(d: f32, r: f32) -> f32 { return abs(d - r) - 0.8; }

/// The front of a programme: rays, and one of six patterns over them. p: which one, how many rays.
/// ink: the ground, the rays, the gold.
fn door(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let kind = i32(s.p.x);
    let mid = size.x * 0.5;
    let u = size.x / 204.0;
    var from_y = size.y;
    if (kind == 1 || kind == 4) { from_y = size.y * 0.5; }
    if (kind == 2) { from_y = size.y * 0.82; }
    let v = at - vec2(mid, from_y);
    let r = length(v);
    let w = atan2(-v.y, v.x) / PI * s.p.y;
    var c = s.ink[0];
    let ray = edge((abs(fract(w) - 0.3) - 0.2) * PI / s.p.y * r) * edge(v.y);
    c = over(c, s.ink[1], ray * (0.1 + 0.5 * (1.0 - smoothstep(0.0, 330.0 * u, r))));
    var d = 1.0e5;
    let beat = 1.0 + 0.06 * bass();
    switch kind {
        case 0: {
            // The sun comes up.
            for (var i = 1; i < 6; i++) { d = min(d, hoop(r, f32(i) * 34.0 * u * beat)); }
            d = min(d, r - 13.0 * u);
        }
        case 1: {
            // A cut stone.
            for (var i = 0; i < 4; i++) {
                let f = f32(i);
                let q = abs(v) / vec2(78.0 - f * 19.0, 128.0 - f * 22.0) / u;
                d = min(d, abs(q.x + q.y - beat) * (66.0 - f * 15.0) * u - 0.8);
            }
            d = min(d, diamond(v, 13.0 * u));
        }
        case 2: {
            // Chevrons, one over the other.
            for (var i = 0; i < 7; i++) {
                let y = size.y - 40.0 * u - f32(i) * 30.0 * u * beat;
                d = min(d, abs(at.y - y + 62.0 * u - abs(at.x - mid) * 0.62) * 0.85 - 0.8);
            }
        }
        case 3: {
            // Scales, as on the curtain.
            let g = 34.0 * u;
            let row = ceil((size.y - at.y) / g * 0.999);
            for (var i = 0; i < 3; i++) {
                let j = row - 1.0 + f32(i) - 1.0;
                if (j < 0.0 || j > 4.0) { continue; }
                let base = size.y - j * g;
                let off = select(0.0, g, i32(j) % 2 == 1);
                let q = vec2((fract((at.x - mid - off) / (2.0 * g) + 0.5) - 0.5) * 2.0 * g, at.y - base);
                if (q.y > 0.0) { continue; }
                let z = length(q);
                d = min(d, min(hoop(z, g * 0.98), min(hoop(z, g * 0.68), hoop(z, g * 0.36))));
            }
        }
        case 4: {
            // A record, or a rose window.
            for (var i = 1; i < 6; i++) { d = min(d, hoop(length(v), f32(i) * 17.0 * u * beat)); }
            d = min(d, length(v) - 6.0 * u);
        }
        default: {
            // A tower with steps.
            for (var i = 0; i < 6; i++) {
                let f = f32(i);
                let half = vec2(84.0 - f * 14.5, (f + 1.0) * 23.0) * u;
                d = min(d, abs(box(at - vec2(mid, size.y - half.y), half, 0.0)) - 0.8);
            }
            d = min(d, max(abs(at.x - mid) - 0.8, abs(at.y - size.y + 306.0 * u) - 30.0 * u));
        }
    }
    return over(c, s.ink[2], edge(d));
}

// ---- small things ----

/// The timeline: a bar of gold with a diamond at every eighth, and a large one for the song.
/// p: where the song is, how near the pointer is, whether it plays, how many parts it has; ink: light, plain and dark
/// gold, what is ahead, the large diamond, the ground.
fn rail(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let y = size.y * 0.5;
    let v = vec2(at.x, at.y - y);
    let end = 14.0;
    let far = size.x - end;
    let x = s.p.x;
    let ahead = max(abs(abs(v.y) - 2.5) - 0.5, abs(at.x - size.x * 0.5) - (size.x * 0.5 - end));
    var c = over(vec4(s.ink[3].rgb, 0.0), s.ink[3], edge(ahead) * 0.75);
    // A gleam travels along what has been played.
    let gold = metal(at.x / max(x, 40.0), s.ink[0], s.ink[1], s.ink[2]);
    let run = fract(s.a.z * 0.16) * (x + 260.0) - 130.0;
    let gleam = exp(-pow((at.x - run) / 46.0, 2.0)) * step(0.001, s.a.z);
    let lit = vec4(mix(gold.rgb, s.ink[4].rgb, gleam * 0.8), gold.a);
    let done = max(abs(v.y) - 3.0 - s.p.y * 0.6, max(end - at.x, at.x - x));
    c = over(c, s.ink[5], edge(max(abs(v.y) - 3.0, max(end - at.x, at.x - x))));
    c = over(c, lit, edge(done));
    let gap = (far - end) / s.p.w;
    let i = clamp(round((at.x - end) / gap), 0.0, s.p.w);
    let q = v - vec2(end + i * gap, 0.0);
    let on = end + i * gap <= x;
    // The eighth that has just been reached stands out for a moment.
    let new_one = max(1.0 - (x - end - i * gap) / 14.0, 0.0) * f32(on);
    let small = min(size.y * 0.2, 6.5) + 3.0 * new_one;
    c = over(c, s.ink[5], edge(diamond(q, small + 2.0)));
    c = over(c, select(s.ink[3], s.ink[0], on), edge(diamond(q, small)));
    let big = min(size.y * 0.36, 13.0) + 2.0 * s.p.y + 1.2 * bass() * s.p.z;
    let k = v - vec2(x, 0.0);
    c = over(c, s.ink[5], edge(diamond(k, big + 3.6)));
    c = over(c, s.ink[4], edge(diamond(k, big)));
    return over(c, s.ink[1], edge(max(diamond(k, big), k.x)) * 0.34);
}

/// p: how large, 1 for only its outline, how much its right half is shaded.
fn gem(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let v = at - size * 0.5;
    let d = diamond(v, s.p.x);
    if (s.p.y > 0.5) { return over(vec4(0.0), s.ink[0], edge(abs(d + 0.6) - 0.6)); }
    let c = over(vec4(0.0), s.ink[0], edge(d));
    return over(c, vec4(0.0, 0.0, 0.0, 1.0), edge(max(d, -v.x)) * s.p.z);
}

/// The dial over the doors of a lift, with a hand. It stands on the lower edge. p: the angle of the
/// hand from the left, the outer and the inner radius, how many places.
/// ink: the rays, light, plain and dark gold, the page.
fn gauge(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let foot = 22.0;
    let v = at - vec2(size.x * 0.5, size.y - foot);
    let r = length(v);
    let a = atan2(-v.y, -v.x);
    let far = s.p.y;
    let near = s.p.z;
    let n = s.p.w * 3.0;
    var c = vec4(0.0);
    let w = a / PI * n;
    let on = 1.0 - smoothstep(0.0, 0.5, abs(a - s.p.x) - PI / s.p.w * 0.4);
    let ray = edge((abs(fract(w) - 0.5) - 0.24) * PI / n * r) * edge(v.y);
    c = over(c, s.ink[0], ray * edge(max(r - far, near - r)) * (0.34 + 0.66 * on));
    let gold = metal(0.5 + v.x / far * 0.5, s.ink[1], s.ink[2], s.ink[3]);
    c = over(c, gold, edge(below(v, abs(r - far) - 1.6)));
    c = over(c, gold, edge(below(v, abs(r - far + 9.0) - 0.6)));
    c = over(c, gold, edge(below(v, abs(r - near) - 0.8)));
    c = over(c, gold, edge(max(abs(v.y) - 1.0, abs(v.x) - far - 10.0)));
    // The hand is a long diamond with a round foot.
    let dir = vec2(-cos(s.p.x), -sin(s.p.x));
    let along = dot(v, dir);
    let aside = abs(dot(v, vec2(dir.y, -dir.x)));
    let long = far * 0.62;
    let hand = max(aside - 7.5 * min(along / (long * 0.2) + 0.2, 1.0) * clamp(1.0 - (along - long * 0.2) / (long * 0.8), 0.0, 1.0), max(-along - 8.0, along - long));
    c = over(c, s.ink[1], edge(hand));
    c = over(c, s.ink[3], edge(max(hand, dot(v, vec2(dir.y, -dir.x)))) * 0.5);
    c = over(c, gold, edge(eight(v, 15.0)));
    return over(c, s.ink[4], edge(eight(v, 6.0)));
}

/// A tower of the chart, narrower towards its top. p: 1 when it stands out, a number to vary it.
/// ink: light, plain and dark gold, the page.
fn tower(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let v = vec2(abs(at.x - size.x * 0.5), size.y - at.y);
    let half = size.x * 0.5;
    let spire = min(size.y * 0.16, 16.0);
    let h = size.y - spire;
    var d = max(v.x - half, v.y - h * 0.62);
    d = min(d, max(v.x - half * 0.72, v.y - h * 0.84));
    d = min(d, max(v.x - half * 0.42, v.y - h));
    d = min(d, max(v.x - 0.8, v.y - size.y));
    let gold = metal(at.x / size.x, s.ink[0], s.ink[1], s.ink[2]);
    var c = over(vec4(0.0), gold, edge(d));
    // Lines that run up to the top, as windows do.
    let g = max(half * 0.36, 3.0);
    let line = abs(fract(v.x / g + 0.5) - 0.5) * g - 0.55;
    return over(c, s.ink[3], edge(max(line, d + 2.0)) * select(0.55, 0.8, s.p.x > 0.5) * step(3.5, half));
}

/// A line with three diamonds in its middle. p: how much of it is drawn, how large, 1 for nothing
/// but dots; ink: gold.
fn ornament(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let v = at - size * 0.5;
    if (s.p.z > 0.5) {
        let dot = length(vec2((fract(at.x / 7.0) - 0.5) * 7.0, v.y)) - 1.0;
        return over(vec4(0.0), s.ink[0], edge(dot));
    }
    let u = s.p.y;
    let k = clamp(s.p.x, 0.0, 1.0);
    var d = min(diamond(v, 13.0 * u * min(k * 2.0, 1.0)), diamond(vec2(abs(v.x) - 25.0 * u, v.y), 8.0 * u * min(k * 2.0, 1.0)));
    let half = size.x * 0.5;
    let from_x = 40.0 * u;
    let line = max(abs(v.y) - 0.5, max(from_x - abs(v.x), abs(v.x) - from_x - (half - from_x) * k));
    return over(vec4(0.0), s.ink[0], edge(min(d, line)));
}

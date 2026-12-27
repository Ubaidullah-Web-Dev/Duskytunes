// Desktop: windows on a wall, as computers had them in the nineties. Small drawn things, folders,
// lamps that follow the sound, and dotted lines that march around what is chosen.

const ROUNDS_ITSELF = -1;

fn draw(kind: i32, at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    switch kind {
        case 0: { return tapped(at); }
        case 1: { return hearted(at, size); }
        case 2: { return open(at, size); }
        case 4: { return wall(at, size); }
        case 5: { return thing(at, size); }
        case 6: { return meter(at, size); }
        default: { return ants(at, size); }
    }
}

/// How much later than the others each square of a group of sixteen changes.
fn grain(i: vec2<f32>) -> f32 {
    var m = array<f32, 16>(0.0, 8.0, 2.0, 10.0, 12.0, 4.0, 14.0, 6.0, 3.0, 11.0, 1.0, 9.0, 15.0, 7.0, 13.0, 5.0);
    let q = vec2<i32>(i) & vec2(3);
    return (m[q.x + q.y * 4] + 0.5) / 16.0;
}

// ---- what happens ----

/// Eight dots jump away from the pointer, and a square of them opens around it.
fn tapped(at: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let slow = 1.0 - pow(1.0 - t, 3.0);
    let v = floor(at - s.p.zw) + 0.5;
    let r = floor(5.0 + 15.0 * slow);
    let a = abs(v);
    let on_line = abs(max(a.x, a.y) - r) < 0.8;
    let dot = fract((v.x + v.y + 400.0) / 4.0) < 0.5;
    var c = vec4(0.0);
    if (on_line && dot) { c = over(c, s.ink[0], 1.0 - t); }
    let far = floor(8.0 + 17.0 * slow);
    let q = min(abs(a - vec2(far, 0.0)), vec2(100.0));
    let p = abs(a - vec2(0.0, far));
    if (min(max(q.x, q.y), max(p.x, p.y)) < 1.6 && t < 0.9) { c = over(c, s.ink[1], 1.0 - t * 0.6); }
    return c;
}

/// The heart fills up in small squares from below, and four of them fly out of it.
fn hearted(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let u = s.p.z / 24.0;
    let up = s.p.w > 0.5;
    let v = at - size * 0.5;
    let slow = 1.0 - pow(1.0 - t, 2.0);
    var c = over(vec4(0.0), s.ink[1], edge(abs(heart(v, u)) - 0.75 * u));
    let g = max(round(u * 2.0), 1.0);
    let i = floor(v / g);
    let level = 10.0 * u - (select(1.0 - slow, slow * 1.2, up)) * 22.0 * u;
    let there = step(level + (grain(i + 64.0) - 0.5) * 6.0 * u, (i.y + 0.5) * g);
    c = over(c, s.ink[0], edge(body(v, u, 1.0)) * there);
    if (up && t > 0.15 && t < 0.98) {
        let hit = (t - 0.15) / 0.85;
        let far = floor(u * (10.0 + 10.0 * (1.0 - pow(1.0 - hit, 3.0))));
        let q = abs(abs(v) - far);
        c = over(c, s.ink[2], step(max(q.x, q.y), 1.7 * u * (1.0 - hit * 0.6)));
    }
    return c;
}

/// The page comes out of squares, from its middle, while the outline of a window grows over it.
fn open(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let g = 12.0;
    let i = floor(at / g);
    let v = abs((i + 0.5) * g - size * 0.5) / (size * 0.5);
    let far = max(v.x, v.y);
    let late = far * 0.52 + grain(i) * 0.24;
    let left = 1.0 - smoothstep(late, late + 0.16, t);
    var c = vec4(s.ink[0].rgb, s.ink[0].a * left);
    let q = abs(at - size * 0.5);
    for (var n = 0; n < 4; n++) {
        let k = clamp((t - 0.045 * f32(n)) / 0.62, 0.0, 1.0);
        let grown = 1.0 - pow(1.0 - k, 2.4);
        let half = mix(vec2(60.0, 40.0), size * 0.5 + 4.0, grown);
        let d = abs(max(q.x - half.x, q.y - half.y)) - 1.0;
        c = over(c, s.ink[2], edge(d) * step(k, 0.99) * step(0.001, k) * (1.0 - 0.22 * f32(n)));
    }
    return c;
}

// ---- the wall ----

/// ink: the wall, its squares. p: how strongly they follow the sound.
fn wall(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let row = floor(at.y / 8.0);
    let by = select(0.0, 8.0, (i32(row) & 1) == 0);
    let x = at.x + by;
    var c = vec4(s.ink[0].rgb, s.ink[0].a);
    if (x - floor(x / 16.0) * 16.0 >= 4.0 || at.y - row * 8.0 >= 4.0) { return c; }
    let mid = floor(x / 16.0) * 16.0 - by + 2.0;
    let part = abs(mid / size.x * 2.0 - 1.0);
    let loud = heard(0.02 + 0.8 * part);
    let high = (size.y - at.y) / size.y;
    let lit = clamp((loud * 0.95 - high) * 5.0, 0.0, 1.0) * s.p.x;
    return over(c, s.ink[1], 0.075 + 0.25 * lit * (1.0 - high * 0.6));
}

// ---- small drawn things ----

var<private> u: f32;
fn e(d: f32) -> f32 { return edge(d * u); }
/// Filled, with a black line around it.
fn inked(c: vec4<f32>, d: f32, fill: vec4<f32>) -> vec4<f32> {
    return over(over(c, s.ink[0], e(d - 1.0)), fill, e(d + 1.0));
}
fn at_box(v: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let q = abs(v - (a + b) * 0.5) - (b - a) * 0.5;
    return max(q.x, q.y);
}
fn dark(c: vec4<f32>, k: f32) -> vec4<f32> { return vec4(c.rgb * (1.0 - k), c.a); }
fn pale(c: vec4<f32>, k: f32) -> vec4<f32> { return vec4(mix(c.rgb, vec3(1.0), k), c.a); }

/// p: which one, how near the pointer is, whether it is busy.
/// ink: line, folder, paper, screen, red, plastic, glass, blue.
fn thing(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    u = min(size.x / 54.0, size.y / 46.0);
    let v = (at - (size - vec2(50.0, 42.0) * u) * 0.5) / u;
    let k = s.p.y;
    let t = s.a.z;
    var c = vec4(0.0);
    switch i32(s.p.x) {
        // A computer. Its screen shows what is heard.
        case 0: {
            c = inked(c, at_box(v, vec2(6.0, 3.0), vec2(44.0, 31.0)), s.ink[5]);
            let glass = at_box(v, vec2(11.0, 8.0), vec2(39.0, 26.0));
            c = over(c, s.ink[0], e(glass - 0.6));
            c = over(c, pale(s.ink[3], 0.16 * k), e(glass + 0.6));
            let i = clamp(floor((v.x - 12.5) / 5.0), 0.0, 4.0);
            let loud = max(heard(0.05 + 0.15 * i), 0.13 + 0.35 * k * (0.6 + 0.4 * sin(i * 2.1 + 1.0)));
            let top = 24.0 - 14.0 * floor(loud * 7.0) / 7.0;
            c = over(c, s.ink[2], e(max(at_box(v, vec2(13.0 + i * 5.0, top), vec2(16.6 + i * 5.0, 24.0)), glass + 1.4)));
            c = inked(c, at_box(v, vec2(3.0, 32.0), vec2(47.0, 39.0)), s.ink[5]);
            c = over(c, mix(s.ink[7], s.ink[1], k), e(at_box(v, vec2(32.0, 34.8), vec2(41.0, 36.8))));
        }
        // A magnifying glass that looks around.
        case 1: {
            let w = v - vec2(sin(k * 6.3) * 2.4, (1.0 - cos(k * 6.3)) * 1.5);
            c = over(c, s.ink[0], e(reach(w, vec2(31.0, 27.0), vec2(43.0, 39.0)) - 3.2));
            c = over(c, s.ink[1], e(reach(w, vec2(32.0, 28.0), vec2(42.4, 38.4)) - 1.5));
            let r = length(w - vec2(21.0, 17.0));
            c = over(c, s.ink[0], e(r - 14.5));
            c = over(c, s.ink[6], e(r - 11.5));
            c = over(c, s.ink[2], e(max(abs(length(w - vec2(22.0, 18.0)) - 9.0) - 0.9, max(w.x - 19.0, w.y - 15.0))));
        }
        // A folder. It opens under the pointer.
        case 2: {
            let back = min(at_box(v, vec2(2.0, 11.0), vec2(48.0, 40.0)),
                           four(v, vec2(2.0, 6.0), vec2(18.0, 6.0), vec2(23.0, 11.5), vec2(2.0, 11.5)));
            c = inked(c, back, dark(s.ink[1], 0.14 * k));
            c = inked(c, at_box(v, vec2(8.0, 16.0 - 8.0 * k), vec2(42.0, 34.0)), s.ink[2] * vec4(1.0, 1.0, 1.0, step(0.06, k)));
            let lean = 5.0 * k;
            let flap = four(v, vec2(2.0 + lean, 15.0 + 4.0 * k), vec2(48.0 + lean * 0.6, 15.0 + 4.0 * k), vec2(48.0 - lean * 0.2, 40.0), vec2(2.0, 40.0));
            if (k > 0.02) { c = inked(c, flap, s.ink[1]); } else { c = over(c, s.ink[1], e(max(back, 12.0 - v.y) + 1.0)); }
            let y = 16.5 + 4.0 * k;
            c = over(c, s.ink[2], e(max(abs(v.y - y - 0.6) - 0.8, max(5.0 + lean - v.x, v.x - 45.5 - lean * 0.4))) * 0.8);
            c = over(c, vec4(0.0, 0.0, 0.0, 1.0), e(max(flap + 1.0, 37.0 - v.y)) * 0.26);
        }
        // A radio with its aerial.
        case 3: {
            c = over(c, s.ink[0], e(reach(v, vec2(12.0, 12.0), vec2(36.0 + 3.0 * k, 3.0 - 1.5 * k)) - 1.0));
            c = inked(c, at_box(v, vec2(4.0, 12.0), vec2(46.0, 38.0)), s.ink[4]);
            let r = length(v - vec2(16.0, 25.0));
            c = over(c, s.ink[0], e(r - 8.0 - 0.7 * k * sin(t * 11.0)));
            c = over(c, pale(s.ink[0], 0.5), e(abs(r - 4.4) - 0.5));
            c = inked(c, at_box(v, vec2(27.5, 18.0), vec2(41.5, 25.6)), mix(s.ink[6], s.ink[1], 0.5));
            let x = 30.0 + 9.0 * (0.4 + 0.5 * k);
            c = over(c, s.ink[4], e(at_box(v, vec2(x - 0.7, 19.0), vec2(x + 0.7, 24.6))));
            c = over(c, s.ink[2], e(at_box(v, vec2(29.0, 30.5), vec2(40.0, 33.5))));
        }
        // A disc. It turns.
        case 4: {
            let p = v - vec2(25.0, 22.0);
            let r = length(p);
            c = inked(c, r - 19.0, s.ink[5]);
            let a = fract(atan2(p.y, p.x) / PI + k * 0.55 + t * s.p.z * 0.45);
            let inside = e(r - 18.0);
            c = over(c, s.ink[2], inside * 0.55);
            c = over(c, s.ink[6], inside * smoothstep(0.1, 0.16, a) * (1.0 - smoothstep(0.27, 0.33, a)));
            c = over(c, mix(s.ink[4], s.ink[2], 0.5), inside * smoothstep(0.3, 0.34, a) * (1.0 - smoothstep(0.41, 0.45, a)));
            c = over(c, s.ink[0], e(r - 7.0));
            c = over(c, s.ink[2], e(r - 5.0));
        }
        // A sheet of text that is being written.
        case 5: {
            let sheet = max(at_box(v, vec2(9.0, 2.0), vec2(42.0, 40.0)), (v.x - v.y - 33.0) * 0.707);
            c = inked(c, sheet, s.ink[2]);
            c = over(c, s.ink[0], e(max(reach(v, vec2(34.5, 2.0), vec2(34.5, 9.5)) - 0.6, sheet)));
            c = over(c, s.ink[0], e(max(reach(v, vec2(34.5, 9.5), vec2(42.0, 9.5)) - 0.6, sheet)));
            let i = clamp(floor((v.y - 11.0) / 6.0), 0.0, 3.0);
            var long = select(35.0, 27.0, i == 3.0);
            if (k > 0.0) { long = 15.0 + (long - 15.0) * clamp(k * 5.0 - i, 0.0, 1.0); }
            c = over(c, s.ink[7], e(at_box(v, vec2(15.0, 13.0 + i * 6.0), vec2(long, 15.0 + i * 6.0))));
        }
        // A cog.
        case 6: {
            let p = turn(v - vec2(25.0, 22.0), -k * PI / 8.0);
            let r = length(p);
            let a = (fract(atan2(p.y, p.x) / (2.0 * PI) * 8.0) - 0.5) * 2.0 * PI / 8.0;
            let q = vec2(cos(a), abs(sin(a))) * r;
            let cog = min(r - 14.0, max(q.x - 19.0, q.y - 3.6 + (q.x - 14.0) * 0.18));
            c = inked(c, cog, s.ink[5]);
            c = over(c, s.ink[2], e(abs(r - 11.4) - 0.9) * 0.7);
            c = inked(c, r - 5.6, s.ink[7]);
        }
        // A card with a face on it.
        case 7: {
            c = inked(c, at_box(v, vec2(3.0, 6.0), vec2(47.0, 38.0)), s.ink[2]);
            let pic = at_box(v, vec2(7.5, 10.5), vec2(25.0, 33.5));
            c = over(c, s.ink[7], e(pic));
            let p = v - vec2(16.2, 19.5 - 1.2 * k);
            c = over(c, s.ink[1], e(max(length(p) - 4.6, pic)));
            c = over(c, s.ink[1], e(max(length((p - vec2(0.0, 15.0)) * vec2(0.92, 1.0)) - 9.2, pic)));
            for (var i = 0; i < 3; i++) {
                let y = 14.0 + f32(i) * 7.0;
                c = over(c, s.ink[0], e(at_box(v, vec2(29.5, y), vec2(select(42.0, 37.0, i == 2), y + 2.0))) * 0.75);
            }
        }
        // The back of a folder that holds something, and its front.
        case 8: {
            let back = min(at_box(v, vec2(1.0, 7.0), vec2(49.0, 41.0)),
                           four(v, vec2(1.0, 2.0), vec2(18.0, 2.0), vec2(23.0, 7.5), vec2(1.0, 7.5)));
            c = inked(c, back, dark(s.ink[1], 0.2));
        }
        default: {
            let y = 18.0 + 3.0 * k;
            let lean = 2.4 * k;
            let flap = four(v, vec2(1.0 - lean * 0.4, y), vec2(49.0 + lean * 0.4, y), vec2(49.0, 41.0), vec2(1.0, 41.0));
            c = inked(c, flap, s.ink[1]);
            c = over(c, s.ink[2], e(max(abs(v.y - y - 2.2) - 0.7, max(3.4 - v.x, v.x - 46.6))) * 0.75);
            c = over(c, vec4(0.0, 0.0, 0.0, 1.0), e(max(flap + 1.0, 38.6 - v.y)) * 0.22);
        }
    }
    return c;
}

// ---- lamps ----

/// Columns of lamps that follow the sound. p: how wide a column is, how high a lamp.
/// ink: the low ones, the middle ones, the high ones.
fn meter(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let n = max(floor(size.x / s.p.x), 1.0);
    let g = vec2(size.x / n, s.p.y);
    let i = floor(at.x / g.x);
    let rows = floor(size.y / g.y);
    let row = floor((size.y - at.y) / g.y);
    let q = vec2(at.x - i * g.x, size.y - at.y - row * g.y);
    if (row >= rows || q.x < 1.0 || q.x > g.x - 1.5 || q.y < 1.0 || q.y > g.y - 1.0) { return vec4(0.0); }
    let loud = heard(0.02 + 0.9 * (i + 0.5) / n);
    let on = max(round(loud * rows * 1.02), 1.0);
    let part = row / rows;
    var c = s.ink[0];
    if (part > 0.52) { c = s.ink[1]; }
    if (part > 0.78) { c = s.ink[2]; }
    return vec4(c.rgb, c.a * select(0.09, 1.0, row < on));
}

/// A dotted line around it that marches. ink[0].
fn ants(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let i = floor(at);
    let d = min(min(i.x, i.y), min(size.x - 1.0 - i.x, size.y - 1.0 - i.y));
    if (d > 0.5) { return vec4(0.0); }
    let way = select(-1.0, 1.0, i.y < 1.0 || i.x > size.x - 2.0);
    let on = fract((i.x + i.y - way * floor(s.a.z * 14.0)) / 4.0) < 0.5;
    return vec4(s.ink[0].rgb, s.ink[0].a * f32(on));
}

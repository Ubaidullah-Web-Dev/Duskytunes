// Departures: an airport. The song stands on a split-flap board, a plane taxis down the runway for as
// long as it lasts, and covers travel as suitcases, on boarding passes and behind cabin windows.

const ROUNDS_ITSELF = -1;

fn draw(kind: i32, at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    switch kind {
        case 0: { return tapped(at); }
        case 1: { return hearted(at, size); }
        case 2: { return open(at, size); }
        case 4: { return rack(at); }
        case 5: { return hull(at, size); }
        case 6: { return runway(at, size); }
        case 7: { return thrust(at, size); }
        case 8: { return trunk(at, size); }
        case 9: { return belt(at, size); }
        case 10: { return porthole(at, size); }
        case 11: { return pass_(at, size); }
        case 12: { return gate(at, size); }
        case 13: { return terminal(at, size); }
        case 14: { return tarmac(at, size); }
        case 15: { return turned_row(at, size); }
        case 16: { return flap(at, size); }
        case 17: { return arrow(at, size); }
        case 18: { return heap(at, size); }
        case 19: { return passing(at, size); }
        default: { return luggage(at, size); }
    }
}

fn soft(d: f32, r: f32) -> f32 {
    let k = 1.0 - clamp(d / r, 0.0, 1.0);
    return k * k;
}
fn cloud(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x), mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0)), u.x), u.y);
}
fn eased(t: f32) -> f32 {
    let u = 1.0 - clamp(t, 0.0, 1.0);
    return 1.0 - u * u * u;
}
fn lit(c: vec3<f32>, k: f32) -> vec3<f32> {
    return mix(c, vec3(step(0.0, k)), abs(k));
}
/// A line that is thicker at one end.
fn limb(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, ra: f32, rb: f32) -> f32 {
    let e = b - a;
    let t = clamp(dot(p - a, e) / max(dot(e, e), 0.0001), 0.0, 1.0);
    return length(p - a - e * t) - mix(ra, rb, t);
}

// --- The plane -------------------------------------------------------------------------------------

/// Seen from above, with its nose to the right. It is 100 long and 92 wide.
fn body_d(p: vec2<f32>) -> f32 {
    let q = vec2(p.x, abs(p.y));
    let nose = limb(q, vec2(24.0, 0.0), vec2(46.0, 0.0), 5.4, 2.6);
    let tail = limb(q, vec2(24.0, 0.0), vec2(-46.0, 0.0), 5.4, 1.6);
    return min(nose, tail);
}
fn wings_d(p: vec2<f32>) -> f32 {
    let q = vec2(p.x, abs(p.y));
    let wing = four(q, vec2(-10.0, 2.0), vec2(15.0, 2.0), vec2(-12.5, 45.0), vec2(-19.0, 45.0)) - 0.8;
    let back = four(q, vec2(-43.0, 1.0), vec2(-32.0, 1.0), vec2(-45.0, 17.0), vec2(-49.5, 17.0)) - 0.6;
    return min(wing, back);
}
fn motors_d(p: vec2<f32>) -> f32 {
    let q = vec2(p.x, abs(p.y));
    return limb(q, vec2(9.5, 17.0), vec2(-1.0, 17.0), 2.9, 2.1);
}
fn plane_d(p: vec2<f32>) -> f32 {
    return min(body_d(p), min(wings_d(p), motors_d(p)));
}
/// `p`: from its middle, 100 being its length. `k`: how many pixels one of these is.
fn plane(under: vec4<f32>, p: vec2<f32>, k: f32, ink: vec3<f32>, paint: vec3<f32>, a: f32) -> vec4<f32> {
    if (abs(p.x) > 58.0 || abs(p.y) > 54.0) { return under; }
    var c = under;
    let motor = motors_d(p);
    c = over(c, vec4(lit(ink, -0.34), a), edge(motor * k));
    c = over(c, vec4(lit(ink, -0.62), a), edge(max(motor, 8.4 - p.x) * k));
    let wing = wings_d(p);
    // The far wing is a little darker, and its rear edge has flaps.
    let tone = select(-0.13, -0.03, p.y < 0.0) - 0.05 * smoothstep(10.0, 45.0, abs(p.y));
    c = over(c, vec4(lit(ink, tone), a), edge(wing * k));
    let q = vec2(p.x, abs(p.y));
    let hinge = abs(q.x + 7.0 + (q.y - 2.0) * 0.222) - 0.28;
    c = over(c, vec4(lit(ink, -0.34), a * 0.7), edge(max(hinge, max(wing + 0.8, max(7.0 - q.y, q.y - 40.0))) * k) * smoothstep(0.24, 0.5, k));
    let b = body_d(p);
    // Round: bright along its back.
    let round_ = clamp(1.0 + b / 5.4, 0.0, 1.0);
    c = over(c, vec4(0.0, 0.0, 0.0, 0.2 * a), soft(b, 2.2) * edge(wing * k));
    c = over(c, vec4(lit(ink, 0.12 - 0.3 * round_ * round_ * smoothstep(-3.0, 4.0, p.y)), a), edge(b * k));
    // The windows of the cockpit, and the fin in the colour of the line.
    let pane = max(abs(length(p - vec2(38.0, 0.0)) - 4.6) - 0.9, max(39.6 - p.x, b + 0.7));
    c = over(c, vec4(0.1, 0.12, 0.15, a), edge(pane * k));
    c = over(c, vec4(paint, a), edge(limb(p, vec2(-33.0, 0.0), vec2(-49.0, 0.0), 0.5, 1.25) * k));
    return c;
}

/// The song: a painted line up to the plane, dashes ahead of it. p: where it is, touched, where the
/// pointer is, how much it moves. q: first, last, how long the plane is, its height. ink: paint, dashes,
/// plane, shadow, red lamp, green lamp.
fn runway(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let x = s.p.x;
    let long = s.q.z * (1.0 + 0.07 * s.p.y);
    let y = s.q.w;
    let k = long / 100.0;
    let thick = clamp(long * 0.036, 1.4, 4.4);
    let t = s.a.z;
    var c = vec4(0.0);
    // What lies ahead stays where it is, and the plane rolls over it.
    let pitch = clamp(long * 0.74, 18.0, 74.0);
    let ahead = x + long * 0.6;
    let from_end = s.q.y - at.x;
    let dash = abs(fract(from_end / pitch) - 0.3) * pitch - pitch * 0.3;
    let line = abs(at.y - y) - thick;
    c = over(c, s.ink[1], edge(max(max(line, dash), max(ahead - at.x, at.x - s.q.y))));
    // What it has left behind is painted, and fades into the tyre marks of others.
    let done = max(max(line, s.q.x - at.x), at.x - x + long * 0.42);
    c = over(c, vec4(s.ink[0].rgb * (0.94 + 0.06 * cloud(at * vec2(0.09, 1.4))), s.ink[0].a), edge(done));
    // Where it would go: two marks beside the line.
    if (s.p.z >= 0.0 && s.p.y > 0.0) {
        let q = vec2(at.x - s.p.z, abs(at.y - y) - thick - 5.5);
        c = over(c, s.ink[0], edge(box(q, vec2(1.3, 3.6), 0.6)) * s.p.y);
    }
    let p = (at - vec2(x, y)) / k;
    // The air behind its motors, as loud as the music.
    let loud = s.p.w * (0.25 + 0.9 * bass());
    if (loud > 0.01 && p.x < 0.0) {
        let q = vec2(-p.x - 2.0, abs(p.y) - 17.0);
        let wide = 1.6 + q.x * 0.045;
        let flick = 0.65 + 0.35 * noise(at.x * 0.22 + t * 46.0, floor(p.y * 0.5));
        let far = 34.0 + 60.0 * loud;
        let jet = (1.0 - smoothstep(0.0, wide, abs(q.y))) * (1.0 - smoothstep(0.0, far, q.x)) * step(0.0, q.x);
        c = over(c, s.ink[2], jet * 0.34 * min(loud, 1.0) * flick);
    }
    let high = 5.0 + 5.0 * s.p.y;
    let low = plane_d(p - vec2(0.35, 1.0) * high) * k;
    c = over(c, s.ink[3], soft(low + 1.0, long * 0.07 + 1.0));
    c = plane(c, p, k, s.ink[2].rgb, s.ink[0].rgb, s.ink[2].a);
    if (long > 34.0) {
        // Lamps on the tips of its wings.
        let on = 0.35 + 0.65 * s.p.w * smoothstep(0.86, 1.0, sin(t * 5.2));
        for (var i = 0; i < 2; i++) {
            let m = vec2(-15.0, select(45.0, -45.0, i == 0));
            let l = length(p - m);
            c = over(c, s.ink[4 + i], edge((l - 1.5) * k) * (0.5 + 0.5 * on));
            c = over(c, s.ink[4 + i], exp(-l * l / 26.0) * (on - 0.35) * 0.9);
        }
    }
    return c;
}

// --- The board -------------------------------------------------------------------------------------

/// Two flaps, one above the other, `v` from the hinge between them.
fn pair(v: vec2<f32>, half: vec2<f32>, r: f32, tone: f32) -> vec4<f32> {
    let d = box(v, half, r);
    var c = vec4(s.ink[2].rgb, s.ink[2].a * soft(box(v - vec2(0.0, 1.4), half, r), 2.6 + half.y * 0.05));
    let y = v.y / half.y;
    let up = lit(s.ink[0].rgb, 0.05 * -y - 0.03 + tone);
    let low = lit(s.ink[1].rgb, -0.24 * exp(-max(y, 0.0) * 5.0) + tone);
    c = over(c, vec4(select(low, up, y < 0.0), s.ink[0].a), edge(d));
    c = over(c, vec4(1.0, 1.0, 1.0, 0.13), edge(abs(d + 0.6) - 0.5) * smoothstep(-0.7, -1.0, y));
    let line = clamp(half.y * 0.022, 0.5, 1.4);
    c = over(c, vec4(s.ink[2].rgb, 1.0), edge(abs(v.y) - line) * edge(d));
    // The pins it hangs on.
    let pin = vec2(max(half.x * 0.055, 0.9), max(half.y * 0.085, 1.4));
    let q = vec2(abs(v.x) - half.x + pin.x * 0.4, v.y);
    c = over(c, vec4(lit(s.ink[2].rgb, 0.03), 1.0), edge(box(q, pin, 0.4)));
    return over(c, vec4(1.0, 1.0, 1.0, 0.16), edge(box(q + vec2(0.0, pin.y * 0.5), vec2(pin.x, 0.4), 0.0)) * step(14.0, half.y));
}
/// Empty flaps in rows. p: next to each other, rows, width and height of one. q: room between them, their
/// corners. ink: upper, lower, what is between them.
fn rack(at: vec2<f32>) -> vec4<f32> {
    let cell = s.p.zw;
    let pitch = cell + s.q.xy;
    let i = floor((at + s.q.xy * 0.5) / pitch);
    if (i.x < 0.0 || i.y < 0.0 || i.x >= s.p.x || i.y >= s.p.y) { return vec4(0.0); }
    let v = at - i * pitch - cell * 0.5;
    return pair(v, cell * 0.5, s.q.z, (hash(i + 3.0) - 0.5) * 0.022);
}
/// The box of the board. p: the room around it, how thick its frame is, its corners, how much light falls
/// on it. ink: face, frame, shadow, light.
fn hull(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let room = s.p.x;
    let half = size * 0.5 - room;
    let v = at - size * 0.5;
    let r = s.p.z;
    let d = box(v, half, r);
    var c = vec4(0.0);
    if (room > 0.0) {
        c = vec4(s.ink[2].rgb, s.ink[2].a * soft(box(v - vec2(0.0, room * 0.42), half - room * 0.3, r) + room * 0.12, room * 0.86));
        c = over(c, s.ink[2], soft(box(v - vec2(0.0, 2.0), half, r), 6.0) * 0.8);
    }
    if (d > 1.0) { return c; }
    let y = v.y / half.y;
    // The frame has a bright upper edge and a dark lower one.
    let a = abs(v) - half + r;
    let side = select(select(0.1, 0.24, v.y < 0.0) - 0.12, 0.0, a.x > a.y);
    c = over(c, vec4(lit(s.ink[1].rgb, side * exp(d * 0.3)), 1.0), edge(d));
    let i = d + s.p.y;
    var w = lit(s.ink[0].rgb, 0.045 * -y);
    w = lit(w, -0.32 * soft(-i - v.y * 0.0, 12.0) * step(v.y, 0.0));
    // Light from above.
    w = mix(w, s.ink[3].rgb, s.ink[3].a * s.p.w * exp(-(v.y + half.y) / (half.y * 0.9)) * 0.1);
    w = lit(w, (hash(floor(at)) - 0.5) * 0.012);
    c = over(c, vec4(w, 1.0), edge(i));
    c = over(c, vec4(0.0, 0.0, 0.0, 0.55), edge(abs(i) - 0.6));
    if (min(half.x, half.y) > 90.0 && s.p.y > 5.0) {
        // Four screws.
        let q = abs(v) - half + s.p.y + 9.0;
        c = over(c, vec4(lit(s.ink[1].rgb, 0.16), 1.0), edge(length(q) - 3.0));
        c = over(c, vec4(0.0, 0.0, 0.0, 0.6), edge(max(abs(q.x + q.y) - 0.7, length(q) - 2.2)));
    }
    return c;
}

// --- Walls and ground ------------------------------------------------------------------------------

/// The wall of the hall: large plates with a thin joint, and daylight from above. p: how large a plate is,
/// where the light ends. ink: wall, joint, light.
fn terminal(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let plate = s.p.xy;
    let row = floor(at.y / plate.y);
    let q = vec2(at.x + plate.x * 0.5 * (row - 2.0 * floor(row * 0.5)), at.y);
    let i = floor(q / plate);
    let f = q - i * plate;
    let near = min(min(f.x, plate.x - f.x), min(f.y, plate.y - f.y));
    var w = lit(s.ink[0].rgb, (hash(i + 5.0) - 0.5) * 0.02);
    w = mix(w, s.ink[2].rgb, s.ink[2].a * exp(-at.y / max(s.p.z, 1.0)));
    w = lit(w, (hash(floor(at) + 11.0) - 0.5) * 0.01);
    var c = vec4(w, s.ink[0].a);
    c = over(c, s.ink[1], edge(near - 0.6));
    return over(c, s.ink[2], edge(abs(min(f.x, f.y) - 1.4) - 0.5) * 0.35);
}
/// Asphalt with a white line along its edge. p: where that line is (below 0 none), how thick it is, how
/// much its lamps shine, night. q: where the tyres run. ink: asphalt, line, lamp, joint.
fn tarmac(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let grain = hash(floor(at * 1.4)) - 0.5;
    let patch_ = cloud(at * 0.011) * 0.6 + cloud(at * 0.031 + 7.0) * 0.4 - 0.5;
    var w = lit(s.ink[0].rgb, grain * 0.055 + patch_ * 0.05);
    // Rubber that many wheels have left there.
    if (s.q.x > 0.0) {
        let y = abs(abs(at.y - s.q.x) - 9.0) - 4.0;
        let worn = cloud(vec2(at.x * 0.013, at.y * 0.34));
        w = lit(w, -0.2 * worn * worn * exp(-max(y, 0.0) * 0.3));
    }
    let joint = abs(fract(at.x / 392.0 + 0.4) - 0.5) * 392.0;
    var c = vec4(w, s.ink[0].a);
    c = over(c, s.ink[3], edge(joint - 0.7));
    if (s.p.x >= 0.0) {
        let y = at.y - s.p.x;
        let paint = 0.93 + 0.07 * cloud(at * vec2(0.4, 1.7));
        c = over(c, vec4(s.ink[1].rgb * paint, s.ink[1].a), edge(max(-y, y - s.p.y)));
        // Lamps in the ground along it, each as bright as its part of the sound.
        let n = max(round(size.x / 118.0), 1.0);
        let i = floor(at.x / size.x * n);
        let m = vec2((i + 0.5) / n * size.x, s.p.x + s.p.y + 10.0);
        let q = at - m;
        let on = s.p.z * (0.25 + 1.0 * flows(0.03 + 0.92 * abs((i + 0.5) / n - 0.5) * 2.0));
        let l = length(q);
        c = over(c, vec4(0.0, 0.0, 0.0, 0.5), edge(l - 3.1));
        c = over(c, vec4(mix(s.ink[2].rgb, vec3(1.0), 0.25), 0.4 + 0.6 * min(on, 1.0)), edge(l - 1.9));
        c = over(c, s.ink[2], exp(-l * l / (70.0 + 260.0 * on)) * on * (0.34 + 0.3 * s.p.w));
    }
    return c;
}

// --- What covers travel in -------------------------------------------------------------------------

/// A hard suitcase. The cover lies below this picture, so there is a hole for it. p: the room around, how
/// thick its shell is, touched, how much of it is there. q: its size, its corners, seed. ink: shell,
/// metal, shadow, strap.
fn trunk(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let hot = s.p.z;
    let half = s.q.xy * 0.5;
    let v = at - size * 0.5;
    let r = s.q.z;
    let thick = s.p.y;
    let d = box(v, half, r);
    let hole = d + thick;
    let out = edge(-hole);
    var c = vec4(s.ink[2].rgb, s.ink[2].a * out * soft(box(v - vec2(0.0, 7.0 + 3.0 * hot), half - 3.0, r) + 3.0, 13.0 + 6.0 * hot));
    // The handle is pulled out when somebody comes near.
    let up = 3.0 + 17.0 * hot;
    let wide = min(half.x * 0.3, 30.0);
    let top_ = -half.y - up;
    let post = max(abs(abs(v.x) - wide) - 1.5, max(top_ - v.y, v.y + half.y));
    c = over(c, vec4(lit(s.ink[1].rgb, -0.3), 1.0), edge(post));
    c = over(c, vec4(1.0, 1.0, 1.0, 0.4), edge(max(abs(abs(v.x) - wide + 0.6) - 0.4, max(top_ - v.y, v.y + half.y))));
    let grip = box(v - vec2(0.0, top_), vec2(wide + 3.0, 2.6), 2.4);
    c = over(c, vec4(0.13, 0.14, 0.16, 1.0), edge(grip));
    c = over(c, vec4(1.0, 1.0, 1.0, 0.24), edge(abs(grip + 0.8) - 0.4) * step(v.y, top_));
    // Two wheels.
    let w = vec2(abs(v.x) - half.x * 0.68, v.y - half.y - 1.6);
    c = over(c, vec4(0.09, 0.1, 0.11, 1.0), edge(box(w, vec2(5.0, 3.6), 2.0)));
    c = over(c, vec4(1.0, 1.0, 1.0, 0.16), edge(box(w - vec2(0.0, 0.6), vec2(3.4, 0.7), 0.6)));
    if (d < 1.0) {
        let a = abs(v) - half;
        let side = a.x > a.y;
        let deep = clamp(-d / thick, 0.0, 1.0);
        var l = select(select(-0.2, 0.16, v.y < 0.0), select(-0.08, 0.06, v.x < 0.0), side);
        l = l * (1.0 - deep) + 0.1 * sin(deep * 9.4) * 0.5;
        c = over(c, vec4(lit(s.ink[0].rgb, l), s.ink[0].a), edge(d) * out);
        // Corners of metal with a rivet each.
        let q = -a;
        let corner = length(max(q, vec2(0.0))) - thick * 2.7;
        let shiny = lit(s.ink[1].rgb, 0.12 * sin((v.x - v.y) * 0.14) + select(-0.1, 0.1, v.y < 0.0));
        c = over(c, vec4(shiny, 1.0), edge(corner) * edge(d) * out);
        c = over(c, vec4(0.0, 0.0, 0.0, 0.3), edge(abs(corner) - 0.5) * edge(d) * out);
        c = over(c, vec4(0.0, 0.0, 0.0, 0.45), edge(length(q - thick * 0.95) - max(thick * 0.17, 0.7)) * edge(d) * out);
        // Two locks that spring open.
        let lock = vec2(abs(v.x) - half.x * 0.44, v.y + half.y - thick * 0.5 + 1.6 * hot);
        let plate = box(lock, vec2(6.0, thick * 0.42), 1.2);
        c = over(c, vec4(0.0, 0.0, 0.0, 0.3), edge(plate - 0.7) * out);
        c = over(c, vec4(lit(s.ink[1].rgb, 0.12), 1.0), edge(plate) * out);
        // The shell is higher than the picture.
        c = over(c, vec4(0.0, 0.0, 0.0, 0.34), edge(hole) * soft(-hole - 0.4 - 1.4 * step(0.0, v.y), 5.0));
        c = over(c, vec4(0.0, 0.0, 0.0, 0.5), edge(abs(hole) - 0.6));
    }
    c.a *= eased(s.p.w);
    return c;
}
/// Below the suitcases: a belt of rubber plates that lie over each other. p: how far it has run, how wide
/// one plate is. ink: rubber, joint, rail, shadow.
fn belt(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let half = size.y * 0.5;
    let rail = 5.0;
    let y = (at.y - half) / (half - rail);
    let bend = at.x - s.p.x + 15.0 * y * y;
    let i = floor(bend / s.p.y);
    let f = bend - i * s.p.y;
    var w = lit(s.ink[0].rgb, 0.05 * (0.5 - f / s.p.y) + (hash(vec2(i, 2.0)) - 0.5) * 0.02 + (hash(floor(at)) - 0.5) * 0.02);
    w = lit(w, -0.3 * exp(-f * 0.24));
    var c = vec4(w, s.ink[0].a);
    c = over(c, s.ink[1], edge(abs(f - 1.0) - 0.7));
    c = over(c, vec4(1.0, 1.0, 1.0, 0.08), edge(abs(f - 3.0) - 0.6));
    c = over(c, vec4(0.0, 0.0, 0.0, 0.4), soft(at.y - rail, 12.0));
    // Steel on both sides.
    let e_ = min(at.y, size.y - at.y);
    let steel = lit(s.ink[2].rgb, 0.22 * sin(e_ / rail * PI) - 0.06);
    return over(c, vec4(steel, s.ink[2].a), edge(e_ - rail));
}
/// The window of a cabin, and somebody behind it. p: size of the opening, the room around, touched. q: how
/// far the blind is up, how thick its rim is, seed. ink: rim, blind, shadow, line.
fn porthole(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let hot = s.p.w;
    let half = s.p.xy * 0.5;
    let thick = s.q.y;
    let v = at - size * 0.5;
    let r = half.x * 0.86;
    let d = box(v, half, r);
    let o = d - thick;
    var c = vec4(s.ink[2].rgb, s.ink[2].a * soft(box(v - vec2(0.0, 5.0 + 2.0 * hot), half + thick, r + thick), 12.0 + 5.0 * hot) * edge(-o));
    let n = v / max(length(v), 0.01);
    if (o < 1.0) {
        // The rim curves inwards to the glass.
        let k = clamp(-o / thick, 0.0, 1.0);
        let l = 0.18 * (1.0 - 2.0 * k) * -n.y - 0.2 * smoothstep(0.7, 1.0, k);
        c = over(c, vec4(lit(s.ink[0].rgb, l), s.ink[0].a), edge(o) * edge(-d));
        c = over(c, s.ink[3], edge(abs(o + 0.5) - 0.5) * 0.6);
        c = over(c, s.ink[3], edge(abs(d - thick * 0.42) - 0.4) * 0.5);
    }
    if (d < 1.0) {
        // The blind. A little of it always stays.
        let open_ = eased(s.q.x);
        let low = -half.y + 2.0 * half.y * (1.0 - open_) + half.y * 0.24 * (1.0 - hot) * open_;
        let y = v.y - low;
        let ridge = 0.05 * sin(v.y * 1.05);
        c = over(c, vec4(0.0, 0.0, 0.0, 0.4), edge(d) * soft(y, 8.0) * step(0.0, y));
        c = over(c, vec4(lit(s.ink[1].rgb, ridge - 0.1 * soft(-y, 6.0)), 1.0), edge(d) * edge(y));
        c = over(c, vec4(lit(s.ink[1].rgb, -0.4), 1.0), edge(d) * edge(box(v - vec2(0.0, low - 5.0), vec2(half.x * 0.2, 1.3), 1.2)));
        // The rim stands higher than the glass, and light runs over that.
        c = over(c, vec4(0.0, 0.0, 0.0, 0.42), edge(d) * soft(-d - 0.5 + 2.0 * step(v.y, 0.0), 7.0));
        let run = (v.x + v.y * 0.55) / half.x + 2.4 - 4.2 * hot;
        c = over(c, vec4(1.0, 1.0, 1.0, 0.24), edge(d) * edge(-y) * exp(-run * run * 7.0));
    }
    return c;
}
/// A boarding pass. p: the room around, where it can be torn off, touched, how much of it is there. q: its
/// corners, seed, for how long it is scanned. ink: paper, strip, print, shadow, scanner.
fn pass_(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let hot = s.p.z;
    let room = s.p.x;
    let half = size * 0.5 - room;
    let v = at - size * 0.5;
    let y = v.y + half.y - s.p.y;
    let notch = length(vec2(abs(v.x) - half.x, y)) - 7.0;
    let d = max(box(v, half, s.q.x), -notch);
    let low = max(box(v - vec2(0.0, 5.0 + 4.0 * hot), half - 1.0, s.q.x), -length(vec2(abs(v.x) - half.x, y - 5.0 - 4.0 * hot)) + 7.0);
    var c = vec4(s.ink[3].rgb, s.ink[3].a * soft(low, 10.0 + 7.0 * hot));
    if (d > 1.0) { return vec4(c.rgb, c.a * eased(s.p.w)); }
    let rough = (cloud(at * 0.7) - 0.5) * 0.03 + 0.02 * -v.y / half.y;
    c = over(c, vec4(lit(s.ink[0].rgb, rough), 1.0), edge(d));
    // The strip of the airline, and the line where it is torn.
    c = over(c, s.ink[1], edge(d) * edge(v.y + half.y - 9.0));
    let hole = abs(fract(v.x / 8.0) - 0.5) * 8.0 - 2.1;
    c = over(c, vec4(s.ink[2].rgb, 0.36), edge(max(abs(y) - 0.7, hole)) * step(abs(v.x), half.x - 9.0));
    c = over(c, vec4(0.0, 0.0, 0.0, 0.1), edge(abs(d + 0.5) - 0.5));
    // Its code, upright beside the name.
    let b = vec2(half.x - 11.0 - v.x, half.y - 11.0 - v.y);
    let tall = 2.0 * half.y - s.p.y - 22.0;
    if (b.x > 0.0 && b.x < 20.0 && b.y > 0.0 && b.y < tall) {
        let i = floor(b.y / 1.7);
        let bar_ = step(0.46, hash(vec2(i, s.q.y)));
        c = over(c, vec4(s.ink[2].rgb, 0.82), bar_);
    }
    // A scanner runs over it.
    if (hot > 0.0) {
        let run = fract(s.q.z * 0.8);
        let m = y - 11.0 - tall * (0.5 - 0.5 * cos(run * 2.0 * PI));
        let near = max(-b.x - 4.0, b.x - 24.0);
        c = over(c, s.ink[4], hot * edge(near) * (edge(abs(m) - 0.8) + 0.34 * exp(-m * m / 14.0)));
    }
    c.a *= eased(s.p.w);
    return c;
}
/// A label that hangs on a suitcase, with a cover on it. p: the room around, touched, how much of it is
/// there, turned by. q: its size, how high its head is. ink: paper, strip, string, shadow.
fn luggage(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let hot = s.p.y;
    let half = s.q.xy * 0.5;
    let head = s.q.z;
    let v = turn(at - size * 0.5, s.p.w);
    let cut = (abs(v.x) - half.x + (head * 0.9 - (v.y + half.y))) * 0.7071;
    let eye = v - vec2(0.0, -half.y + head * 0.5);
    let shape = max(box(v, half, 5.0), cut);
    let d = max(shape, 4.6 - length(eye));
    let side = half.x - 7.0;
    let pic = box(v - vec2(0.0, -half.y + head + side), vec2(side), 2.0);
    let out = edge(-pic);
    let w = v - vec2(1.0, 6.0) - vec2(1.0, 4.0) * hot;
    let cut_low = (abs(w.x) - half.x + (head * 0.9 - (w.y + half.y))) * 0.7071;
    var c = vec4(s.ink[3].rgb, s.ink[3].a * out * soft(max(box(w, half, 5.0), cut_low), 10.0 + 8.0 * hot));
    let rough = (cloud(v * 0.9 + 40.0) - 0.5) * 0.04;
    c = over(c, vec4(lit(s.ink[0].rgb, rough), 1.0), edge(d) * out);
    c = over(c, s.ink[1], edge(d) * out * edge(abs(v.y + half.y - head + 4.6) - 1.5));
    c = over(c, vec4(0.0, 0.0, 0.0, 0.12), edge(abs(shape + 0.5) - 0.5) * out);
    c = over(c, vec4(0.0, 0.0, 0.0, 0.3), edge(abs(pic) - 0.5));
    // A ring around the eye, and the string through it.
    let l = length(eye);
    c = over(c, vec4(lit(s.ink[1].rgb, -0.1), 1.0), edge(abs(l - 6.4) - 1.9));
    // One strand lies over the paper, the other one is behind it.
    let g = v - vec2(1.2, -half.y + head * 0.5 - 15.5);
    let strand = abs(length(g * vec2(2.7, 1.0)) - 15.5) * 0.62 - 0.75;
    let behind = max(strand, -g.x) + step(0.0, -max(shape, -g.x)) * 9.0;
    c = over(c, vec4(0.0, 0.0, 0.0, 0.22), edge(max(strand, g.x) - 0.6) * edge(shape) * 0.8);
    c = over(c, s.ink[2], edge(min(max(strand, g.x), behind)));
    return vec4_there(c, eased(s.p.z));
}
fn vec4_there(c: vec4<f32>, k: f32) -> vec4<f32> {
    return vec4(c.rgb, c.a * k);
}

// --- Signs -----------------------------------------------------------------------------------------

/// An arrow that points to the right, about 2 wide.
fn pointer_d(p: vec2<f32>, thick: f32) -> f32 {
    let q = vec2(p.x, abs(p.y));
    return min(reach(q, vec2(-0.86, 0.0), vec2(0.8, 0.0)), reach(q, vec2(0.86, 0.0), vec2(0.2, 0.66))) - thick;
}
/// The sign of a gate, on two rods. p: which way its arrow points (0 to 7), touched, how much of it is
/// there, for how long it is touched. q: the room around it, how long its rods are. ink: sign, what is on
/// it, shadow, rods, light.
fn gate(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let hot = s.p.y;
    let room = s.q.x;
    let rods = s.q.y;
    let come = eased(s.p.z);
    let half = vec2(size.x * 0.5 - room, (size.y - 2.0 * room - rods) * 0.5);
    let shift = -(1.0 - come) * (rods + 14.0);
    let v = at - vec2(size.x * 0.5, room + rods + half.y + shift);
    var c = vec4(0.0);
    let rod = max(abs(abs(v.x) - half.x * 0.62) - 1.3, max(-half.y - rods - shift - v.y, v.y + half.y));
    c = over(c, s.ink[3], edge(rod));
    let d = box(v, half, 7.0);
    c = over(c, s.ink[2], soft(box(v - vec2(0.0, 5.0 + 2.0 * hot), half - 1.0, 7.0), 11.0 + 6.0 * hot) * edge(-d));
    // It is lit from inside: brighter in the middle.
    let mid = 1.0 - length(v / half) * 0.62;
    c = over(c, vec4(lit(s.ink[0].rgb, 0.03 + 0.15 * hot * mid - 0.05 * (1.0 - mid)), 1.0), edge(d));
    c = over(c, vec4(0.0, 0.0, 0.0, 0.2), edge(abs(d + 0.7) - 0.7) * step(0.0, v.y));
    c = over(c, vec4(1.0, 1.0, 1.0, 0.4), edge(abs(d + 0.7) - 0.6) * step(v.y, -half.y + 6.0));
    // The arrow sets off, and the next one follows it.
    let a = s.p.x * PI * 0.25;
    let big = min(half.y * 0.44, 25.0);
    let m = v - vec2(half.x - big - 18.0, 0.0);
    let p = turn(m, a) / big;
    let go = fract(s.p.w * 1.15) * step(0.001, hot) * hot;
    let clip_ = edge(box(m, vec2(big * 1.3), 4.0));
    let one = pointer_d(p - vec2(go * 2.8, 0.0), 0.155);
    let two = pointer_d(p - vec2(go * 2.8 - 2.8, 0.0), 0.155);
    return over(c, s.ink[1], edge(min(one, two) * big) * clip_);
}
/// The key behind a title. Its arrow stands on a field of its own, which grows over the whole sign. p:
/// touched, pressed, the room around. ink: plate, field, shadow, arrow.
fn arrow(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let k = eased(s.p.x);
    let room = s.p.z;
    let half = size * 0.5 - room;
    let v = at - size * 0.5 - vec2(0.0, 1.0 * s.p.y);
    let d = box(v, half, 4.0);
    var c = vec4(s.ink[2].rgb, s.ink[2].a * soft(box(v - vec2(0.0, 2.6 - 1.4 * s.p.y), half, 4.0), 6.0 + 3.0 * k));
    c = over(c, vec4(lit(s.ink[0].rgb, 0.03 * -v.y / half.y), 1.0), edge(d));
    let field = half.x - 2.0 * half.y;
    let from_ = mix(field, -half.x - 1.0, k);
    c = over(c, s.ink[1], edge(d) * edge(from_ - v.x));
    c = over(c, vec4(1.0, 1.0, 1.0, 0.22), edge(abs(d + 0.6) - 0.5) * step(v.y, -half.y + 4.0));
    c = over(c, vec4(0.0, 0.0, 0.0, 0.22), edge(abs(d + 0.6) - 0.6) * step(half.y - 4.0, v.y));
    let big = half.y * 0.5;
    let p = (v - vec2(half.x - half.y, 0.0)) / big;
    let go = 3.6 * k;
    let one = min(pointer_d(p - vec2(go, 0.0), 0.16), pointer_d(p - vec2(go - 3.6, 0.0), 0.16));
    return over(c, s.ink[3], edge(one * big) * edge(field - v.x + 1.0) * edge(d + 2.0));
}

// --- Things that are pushed and pointed at ----------------------------------------------------------

/// The lever that sets the thrust. p: first, last, where it is, touched. q: upright, its rest (below 0
/// none). ink: paint, slot, marks, lever, shadow.
fn thrust(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let up = s.q.x > 0.5;
    let p = vec2(select(at.x, size.y - at.y, up), select(at.y - size.y * 0.5, at.x - size.x * 0.5, up));
    let long = s.p.y - s.p.x;
    let slot = box(p - vec2((s.p.x + s.p.y) * 0.5, 0.0), vec2(long * 0.5 + 2.5, 2.6), 2.2);
    var c = vec4(s.ink[1].rgb, s.ink[1].a * edge(slot));
    let start = select(s.p.x - 2.5, s.q.y, s.q.y >= 0.0);
    let fill = max(slot + 0.9, max(min(start, s.p.z) - p.x, p.x - max(start, s.p.z)));
    c = over(c, s.ink[0], edge(fill));
    // Marks beside it, as far apart as there is room for.
    let n = clamp(round(long / 13.0), 4.0, 14.0);
    let i = clamp(round((p.x - s.p.x) / long * n), 0.0, n);
    let m = s.p.x + i / n * long;
    let main_ = abs(i - 0.5 * n * round(2.0 * i / n)) < 0.1;
    let far = select(7.0, 8.4, main_);
    let mark = max(abs(p.x - m) - 0.55, abs(p.y - (5.6 + far) * 0.5) - (far - 5.6) * 0.5);
    let on = m > min(start, s.p.z) && m < max(start, s.p.z);
    c = over(c, select(s.ink[2], s.ink[0], on), edge(mark));
    if (s.q.y >= 0.0) { c = over(c, s.ink[2], edge(box(p - vec2(s.q.y, 0.0), vec2(0.9, 6.2), 0.8))); }
    let hot = s.p.w;
    let v = p - vec2(s.p.z, 0.0);
    let half = vec2(5.2 + 0.5 * hot, 9.4 + 0.9 * hot);
    let d = box(v, half, 2.6);
    let low = select(vec2(0.8, 2.6), vec2(-2.6, 0.8), up);
    c = over(c, s.ink[4], soft(box(v - low, half, 2.6), 5.5));
    // Rounded over its length, with grooves for the fingers.
    let l = 0.16 - 0.3 * abs(v.x) / half.x;
    c = over(c, vec4(lit(s.ink[3].rgb, l), 1.0), edge(d));
    let groove = abs(abs(v.y) - 5.7) - 0.55;
    c = over(c, vec4(0.0, 0.0, 0.0, 0.4), edge(max(groove, abs(v.x) - half.x + 1.4)));
    c = over(c, s.ink[0], edge(max(abs(v.y) - 1.5 - 0.5 * hot, d + 1.1)));
    return over(c, vec4(1.0, 1.0, 1.0, 0.22), edge(abs(d + 0.6) - 0.45) * step(v.x, 0.0));
}
/// What is on one side of the switch: a tick, or a dash.
fn sign_on(v: vec2<f32>, h: f32, on: bool) -> f32 {
    if (on) { return min(reach(v, vec2(-0.4, 0.02) * h, vec2(-0.12, 0.3) * h), reach(v, vec2(-0.12, 0.3) * h, vec2(0.42, -0.3) * h)) - 0.085 * h; }
    return reach(v, vec2(-0.3, 0.0) * h, vec2(0.3, 0.0) * h) - 0.075 * h;
}
fn side_of(v: vec2<f32>, half: vec2<f32>, on: bool) -> vec4<f32> {
    let plate = select(s.ink[0], s.ink[1], on);
    let c = vec4(lit(plate.rgb, select(-0.05, 0.05, v.y < 0.0)), 1.0);
    return over(c, select(s.ink[2], s.ink[3], on), edge(sign_on(v, half.y * 1.1, on)));
}
/// A switch: one flap that falls over its hinge. p: how far, touched, held. ink: off, on, the dash, the
/// tick, its box, shadow.
fn flap(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let k = s.p.x;
    let v = at - size * 0.5;
    let half = size * 0.5 - 0.5;
    let d = box(v, half, 6.0);
    var c = vec4(s.ink[4].rgb, s.ink[4].a * edge(d));
    c = over(c, vec4(1.0, 1.0, 1.0, 0.18), edge(abs(d + 0.5) - 0.5) * step(half.y - 6.0, v.y));
    let in_ = half - 3.2;
    let i = box(v, in_, 3.0);
    if (i > 1.0) { return c; }
    let cell = edge(i);
    // Above there is already what comes, below still what was.
    c = over(c, side_of(v, in_, v.y < 0.0), cell);
    let a = PI * clamp(k + 0.05 * s.p.y * select(1.0, -1.0, k > 0.5), 0.0, 1.0);
    let tall = abs(cos(a));
    if (tall > 0.02) {
        let q = vec2(v.x, v.y / tall);
        let first = k < 0.5;
        let own = select(step(0.0, v.y), step(v.y, 0.0), first);
        let there = edge((box(q, in_, 3.0)) * tall) * own;
        var f = side_of(q, in_, !first);
        f = vec4(f.rgb * (1.0 - 0.4 * sin(a)), 1.0);
        c = over(c, f, there);
        // And its shadow.
        let end = abs(v.y) - in_.y * tall;
        c = over(c, s.ink[5], soft(end, 5.0) * step(0.0, end) * own * cell * sin(a));
    }
    c = over(c, vec4(0.0, 0.0, 0.0, 0.7), edge(abs(v.y) - 0.6) * cell);
    c = over(c, vec4(0.0, 0.0, 0.0, 0.8), edge(box(vec2(abs(v.x) - in_.x, v.y), vec2(1.2, 2.4), 0.4)));
    return over(c, vec4(0.0, 0.0, 0.0, 0.4), cell * soft(-i, 2.6) * step(v.y, 0.0));
}
/// A row under the pointer: a long flap falls over its hinge. p: how much, where the pointer is. ink: flap,
/// line, light.
fn turned_row(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let k = eased(s.p.x);
    let v = at - size * 0.5;
    let half = vec2(size.x * 0.5, size.y * 0.5 * k);
    let d = box(v, half, min(5.0, half.y));
    var c = vec4(s.ink[0].rgb, s.ink[0].a * edge(d) * (0.4 + 0.6 * k));
    let near = exp(-pow((at.x - s.p.y) / 190.0, 2.0));
    c = over(c, s.ink[2], edge(d) * near * k);
    c = over(c, s.ink[1], edge(abs(d + 0.5) - 0.5));
    // The hinge can only be seen at its ends, or it would run through the words.
    let pin = vec2(half.x - abs(v.x), v.y);
    return over(c, s.ink[1], edge(box(pin - vec2(2.0, 0.0), vec2(2.0, 4.0 * k), 0.5)) * step(0.2, k));
}
/// A bar of flaps on top of each other. p: how high one is. ink: upper, lower, between them.
fn heap(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let tall = s.p.x;
    let i = floor((size.y - at.y) / tall);
    let n = max(round(size.y / tall), 1.0);
    if (i >= n) { return vec4(0.0); }
    let v = vec2(at.x - size.x * 0.5, at.y - (size.y - (i + 0.5) * tall));
    return pair(v, vec2(size.x * 0.5, tall * 0.5 - 0.9), 1.6, 0.0);
}

// --- Things that answer ----------------------------------------------------------------------------

/// A plane takes off over the whole window. p: how far, where it starts, how long it is. ink: plane,
/// paint, shadow, air.
fn passing(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let go = t * t * (1.6 - 0.6 * t);
    let start = vec2(s.p.y, s.p.z);
    let way = vec2(size.x * 1.25 - start.x, -start.y - size.y * 0.1);
    let up = smoothstep(0.08, 1.0, t);
    let to = start + vec2(way.x * go, way.y * go * go);
    let a = atan2(way.y * 2.0 * go, way.x);
    let long = s.p.w * (0.5 + 1.0 * up);
    let k = long / 100.0;
    let there = smoothstep(0.0, 0.06, t) * (1.0 - smoothstep(0.9, 1.0, t));
    // Its shadow stays on the ground, and falls behind.
    let low = to + vec2(-0.1, 0.62) * long * up + vec2(2.0, 6.0);
    let d = plane_d(turn(at - low, a) / (k * 0.92)) * k;
    var c = vec4(s.ink[2].rgb, s.ink[2].a * there * (1.0 - 0.55 * up) * soft(d, 6.0 + long * 0.22 * up));
    let p = turn(at - to, a) / k;
    let q = vec2(-p.x - 2.0, abs(p.y) - 17.0);
    let jet = exp(-q.y * q.y / (1.4 + q.x * 0.1)) * (1.0 - smoothstep(0.0, 130.0, q.x)) * step(0.0, q.x);
    c = over(c, s.ink[3], jet * there * 0.4);
    return plane(c, p, k, s.ink[0].rgb, s.ink[1].rgb, there);
}

/// Where it was pressed, marks run outwards as the lamps of an approach. ink: accent, light.
fn tapped(at: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let v = at - s.p.zw;
    let l = length(v);
    let n = 8.0;
    let ray = floor((atan2(v.y, v.x) / (2.0 * PI) + 0.5) * n);
    let a = ((ray + 0.5) / n - 0.5) * 2.0 * PI;
    let q = turn(v, a);
    var c = vec4(0.0);
    for (var i = 0; i < 3; i++) {
        let u = clamp((t - 0.12 * f32(i)) / 0.6, 0.0, 1.0);
        if (u <= 0.0 || u >= 1.0) { continue; }
        let r = 8.0 + 9.0 * f32(i) + 5.0 * eased(u);
        let d = box(q - vec2(r, 0.0), vec2(2.7, 1.15) * (1.0 - 0.5 * u), 0.8);
        c = over(c, s.ink[0], edge(d) * sin(PI * sqrt(u)));
    }
    return over(c, s.ink[0], edge(abs(l - 3.0 - 2.0 * t) - 1.2 * (1.0 - t)) * (1.0 - t));
}

/// The heart is on two flaps. It turns over until it is full, or until it is empty again. ink: full, line.
fn hearted(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let u = s.p.z / 24.0;
    let full_ = s.p.w > 0.5;
    let v = at - size * 0.5;
    let turns = select(2.0, 1.0, !full_);
    // Quick at first, and the last flap knocks once.
    let run = min(t / 0.62, 1.0) * turns;
    let i = floor(min(run, turns - 0.001));
    var f = select(run - i, 1.0, run >= turns);
    let knock = select(0.0, 0.16 * sin((t - 0.62) * 24.0) * exp(-(t - 0.62) * 11.0), t > 0.62);
    let a = PI * (pow(f, 1.4) - abs(knock));
    let was = full_ == (i > 0.5);
    let will = full_;
    let up = v.y < 0.0;
    var c = vec4(0.0);
    c = heart_side(c, v, u, select(was, will, up));
    let tall = abs(cos(a));
    let first = a < PI * 0.5;
    if (tall > 0.03 && first == up) {
        let q = vec2(v.x, v.y / tall);
        // What falls hides what is below it.
        c = vec4(c.rgb, c.a * step(12.0 * u * tall, abs(v.y)));
        c = heart_side(c, q, u, select(will, was, first));
        c = vec4(c.rgb * (1.0 - 0.3 * sin(a)), c.a);
    }
    c.a *= 1.0 - 0.8 * edge(abs(v.y) - 0.35 * u) * (1.0 - smoothstep(0.75, 1.0, t));
    if (full_) {
        // Two short marks beside it when it is there.
        let k = clamp((t - 0.6) / 0.4, 0.0, 1.0);
        let q = vec2(abs(v.x) / u - 14.0 - 4.0 * eased(k), v.y / u);
        c = over(c, s.ink[0], edge(box(q, vec2(2.2 * (1.0 - k), 0.8), 0.6) * u) * step(0.01, k) * (1.0 - k));
    }
    return c;
}
fn heart_side(under: vec4<f32>, v: vec2<f32>, u: f32, full_: bool) -> vec4<f32> {
    if (full_) { return over(under, s.ink[0], edge(body(v, u, 1.0))); }
    return over(under, s.ink[1], edge(abs(heart(v, u)) - 0.75 * u));
}

/// The old page is on seven long flaps, and one after the other they turn away. ink: the wall.
fn open(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let n = 7.0;
    let tall = size.y / n;
    let i = floor(at.y / tall);
    let u = clamp((t - i / n * 0.46) / 0.54, 0.0, 1.0);
    let a = u * u * PI * 0.5;
    let half = tall * 0.5 * cos(a);
    let v = at.y - (i + 0.5) * tall;
    let d = abs(v) - half;
    let c = vec4(lit(s.ink[0].rgb, select(-0.3, 0.1, v < 0.0) * sin(a) - 0.18 * sin(a)), s.ink[0].a * edge(d));
    let line = edge(abs(v) - 0.7) * smoothstep(0.0, 0.1, u);
    return over(over(c, vec4(0.0, 0.0, 0.0, 0.35), line * edge(d)), vec4(0.0, 0.0, 0.0, 0.3), soft(d, 16.0) * step(0.0, d) * sin(a) * (1.0 - u));
}

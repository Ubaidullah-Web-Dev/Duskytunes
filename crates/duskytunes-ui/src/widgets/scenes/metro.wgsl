// Metro: the train on its line, the map behind the page, and tickets.

const ROUNDS_ITSELF = -1;

fn draw(kind: i32, at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    switch kind {
        case 0: { return tapped(at); }
        case 1: { return hearted(at, size); }
        case 2: { return open(at, size); }
        case 3: { return toggle(at, size); }
        case 4: { return track(at, size); }
        case 5: { return net(at, size); }
        case 6: { return ticket(at, size); }
        default: { return run(at, size); }
    }
}

/// The sign of a station, its bar runs out to both sides.
fn tapped(at: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let slow = 1.0 - pow(1.0 - t, 3.0);
    let gone = 1.0 - t;
    let v = at - s.p.zw;
    let ring = abs(length(v) - 5.0 - slow * 15.0) - 3.4 * gone;
    let c = over(vec4(0.0), s.ink[0], edge(ring));
    let bar = box(v, vec2(4.0 + slow * 34.0, 3.0 * gone), 0.0);
    return over(c, s.ink[2], edge(bar) * step(t, 0.97));
}

/// The doors of the heart close, and the sign of a station rings around it.
fn hearted(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let u = s.p.z / 24.0;
    let up = s.p.w > 0.5;
    let v = at - size * 0.5;
    let d = length(v);
    let slow = 1.0 - pow(1.0 - t, 3.0);
    let soft = t * t * (3.0 - 2.0 * t);
    let full = s.ink[0];
    var c = over(vec4(0.0), s.ink[1], edge(abs(heart(v, u)) - 0.75 * u));
    let k = select(slow, 1.0 - min(soft * 1.7, 1.0), up);
    c = over(c, full, edge(max(body(v, u, 1.0), k * u * 11.0 - abs(v.x))));
    if (up) {
        let hit = max(t - 0.42, 0.0) / 0.58;
        let out = 1.0 - pow(1.0 - hit, 3.0);
        let on = step(0.001, hit) * step(hit, 0.98);
        c = over(c, s.ink[2], edge(abs(d - u * (13.0 + 9.0 * out)) - u * 1.9 * (1.0 - hit)) * on);
        let bar = box(vec2(abs(v.x) - u * (18.0 + 8.0 * out), v.y), u * vec2(6.0, 1.7) * (1.0 - hit), 0.0);
        c = over(c, full, edge(bar) * on);
    }
    return c;
}

/// Lines are drawn across, each with a station at its head, and take the page along.
fn open(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let veil = s.ink[0];
    let n = 5.0;
    let i = floor(at.y / size.y * n);
    let late = abs(i - 2.0) * 0.07 + 0.05 * hash(vec2(i, s.p.z));
    let u = clamp((t - late) / (1.0 - late), 0.0, 1.0);
    let x = (1.0 - pow(1.0 - u, 2.6)) * (size.x + 120.0) - 60.0;
    var c = vec4(veil.rgb, veil.a * edge(x - at.x));
    let y = at.y - (i + 0.5) * size.y / n;
    let ink = select(s.ink[2], s.ink[1], i32(i) % 2 == 0);
    let tail = max(x - size.x * 0.55 * (1.0 - u), -40.0);
    c = over(c, ink, edge(reach(vec2(at.x, y), vec2(min(tail, x), 0.0), vec2(x, 0.0)) - 7.0) * step(u, 0.995));
    let head = length(vec2(at.x - x, y));
    c = over(c, s.ink[2], edge(head - 17.0));
    return over(c, veil, edge(head - 10.0));
}

/// The timeline as a line with stations, and the train on it. p: where the front of the train is,
/// how thick the line is, how tall the train, where the first station is; q: where the last one is,
/// how many minutes lie between them, how far the doors are open, 1 for a line that runs on
/// to the edge, 2 for one without stations. With a
/// tenth added it has a single carriage.
/// ink: the line behind the train, the line ahead, outlines, inside a station, the body, the light.
fn track(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let front = s.p.x;
    let half = s.p.y * 0.5;
    let y = size.y - s.p.y * 1.15;
    let v = vec2(at.x, at.y - y);
    let far = select(s.q.x, size.x + 40.0, s.q.w > 0.5);
    var c = over(vec4(0.0), s.ink[1], edge(reach(v, vec2(-40.0, 0.0), vec2(far, 0.0)) - half));
    c = over(c, s.ink[0], edge(reach(v, vec2(-40.0, 0.0), vec2(max(front, -40.0), 0.0)) - half));
    if (s.q.w < 1.5) {
        let long = max(s.q.x - s.p.w, 1.0);
        // A small station for every minute, or for every few when the song is long.
        let step = long / max(s.q.y, 0.001) * ceil(s.q.y * s.p.y * 3.4 / long);
        let i = max(round((at.x - s.p.w) / step), 1.0);
        let x = s.p.w + i * step;
        if (x < s.q.x - step * 0.4) {
            let d = length(v - vec2(x, 0.0));
            c = over(c, s.ink[2], edge(d - half * 1.18) * select(0.55, 1.0, x <= front));
            c = over(c, s.ink[3], edge(d - half * 0.72));
        }
        for (var k = 0; k < 2; k++) {
            let d = length(v - vec2(select(s.q.x, s.p.w, k == 0), 0.0));
            c = over(c, s.ink[2], edge(d - half * 2.1));
            c = over(c, s.ink[3], edge(d - half * 1.35));
        }
    }
    return train(c, vec2(at.x - front, v.y + half), s.p.z, s.q.z);
}
/// Three carriages. `q`: from the foot of its front, to the left and upwards it is negative.
fn train(under: vec4<f32>, q: vec2<f32>, h: f32, doors: f32) -> vec4<f32> {
    let long = h * 2.55;
    let gap = h * 0.11;
    let cars = select(3, 1, fract(s.q.w) > 0.05);
    var c = under;
    if (q.y > 1.0 || q.y < -h * 1.12 || q.x > h * 4.2 || q.x < -3.0 * (long + gap) - 2.0) { return c; }
    let body = s.ink[4];
    let glow = s.ink[5];
    let dark = vec4(mix(body.rgb, vec3(0.05, 0.06, 0.09), 0.86), body.a);
    let grey = vec4(mix(body.rgb, vec3(0.05, 0.06, 0.09), 0.5), body.a);
    if (q.x > 0.0) {
        // The headlight ahead of it. At a station it is turned down.
        let wide = h * 0.07 + q.x * 0.17;
        let beam = (1.0 - smoothstep(wide * 0.2, wide, abs(q.y + h * 0.32))) * (1.0 - q.x / (h * 4.2));
        return over(c, glow, beam * beam * (0.62 - 0.5 * doors));
    }
    for (var i = 0; i < cars; i++) {
        let x = q.x + f32(i) * (long + gap);
        if (x > 1.0 || x < -long - gap - 1.0) { continue; }
        let m = x + long * 0.5;
        // What couples it to the next one.
        if (i < cars - 1) {
            let bellow = box(vec2(x + long + gap * 0.5, q.y + h * 0.5), vec2(gap * 0.5 + h * 0.05, h * 0.3), 0.0);
            c = over(c, grey, edge(bellow));
        }
        // Machines on the roof, bogies and wheels below.
        c = over(c, grey, edge(box(vec2(abs(m) - long * 0.22, q.y + h * 0.99), vec2(h * 0.26, h * 0.05), h * 0.02)));
        let b = abs(m) - long * 0.3;
        c = over(c, dark, edge(box(vec2(b, q.y + h * 0.17), vec2(h * 0.34, h * 0.05), h * 0.02)));
        let w = vec2(abs(b) - h * 0.19, q.y + h * 0.125);
        c = over(c, dark, edge(length(w) - h * 0.125));
        let spoke = turn(w, s.p.x / (h * 0.125));
        c = over(c, grey, edge(max(min(abs(spoke.x), abs(spoke.y)) - h * 0.016, length(w) - h * 0.09)));
        // The body. The first one has a slanted nose.
        var d = box(vec2(m, q.y + h * 0.575), vec2(long * 0.5, h * 0.395), h * 0.09);
        if (i == 0) {
            d = max(d, dot(vec2(x + h * 0.62, q.y + h * 0.97), vec2(0.657, -0.754)));
        }
        let line = max(h * 0.03, 0.8);
        c = over(c, s.ink[2], edge(d));
        let skin = d + line;
        c = over(c, body, edge(skin));
        c = over(c, dark, edge(skin) * 0.16 * smoothstep(-0.5, -0.18, q.y / h));
        c = over(c, s.ink[0], edge(max(skin, abs(q.y + h * 0.33) - h * 0.055)));
        c = over(c, s.ink[0], edge(max(skin, abs(q.y + h * 0.925) - h * 0.022)));
        // Windows with people behind them.
        let end = select(0.0, h * 0.5, i == 0);
        let glass = box(vec2(m + end * 0.5, q.y + h * 0.655), vec2(long * 0.5 - h * 0.13 - end * 0.5, h * 0.185), h * 0.06);
        c = over(c, dark, edge(glass));
        let pitch = h * 0.31;
        let n = floor(m / pitch);
        let u = vec2((fract(m / pitch) - 0.5) * pitch, q.y + h * 0.655);
        let pane = max(box(u, vec2(h * 0.125, h * 0.135), h * 0.035), glass + h * 0.03);
        let seat = hash(vec2(n + 31.0, f32(i) + 2.0));
        c = over(c, glow, edge(pane) * (0.82 + 0.18 * seat));
        if (seat > 0.38) {
            let sits = vec2(u.x + (seat - 0.7) * h * 0.16, u.y - h * 0.03);
            let who = min(length(sits) - h * 0.045, box(sits - vec2(0.0, h * 0.1), vec2(h * 0.07, h * 0.06), h * 0.04));
            c = over(c, dark, edge(max(who, pane)) * 0.72);
        }
        // Two doors, which part at a station.
        let o = abs(m + end * 0.3) - long * 0.2;
        let way = vec2(o, q.y + h * 0.53);
        let hole = box(way, vec2(h * 0.2, h * 0.325), h * 0.03);
        c = over(c, dark, edge(hole - h * 0.02));
        c = over(c, glow, edge(hole + h * 0.02));
        let slid = abs(way.x) - doors * h * 0.15;
        let leaf = max(hole + h * 0.015, -slid + h * 0.006);
        c = over(c, vec4(mix(body.rgb, dark.rgb, 0.1), body.a), edge(leaf));
        let small = box(vec2(slid - h * 0.095, way.y + h * 0.1), vec2(h * 0.055, h * 0.14), h * 0.025);
        c = over(c, dark, edge(max(small, leaf)));
        c = over(c, glow, edge(max(small + h * 0.018, leaf)) * 0.8);
        c = over(c, s.ink[0], edge(max(leaf, abs(q.y + h * 0.33) - h * 0.055)));
        if (i == 0) {
            // The windscreen, its shine, and the lamp.
            let shield = max(d + h * 0.075, max(-(x + h * 0.5), q.y + h * 0.47));
            c = over(c, dark, edge(shield));
            c = over(c, vec4(1.0), edge(max(shield + h * 0.02, abs(x + q.y * 0.5 + h * 0.6) - h * 0.03)) * 0.4);
            c = over(c, glow, edge(length(vec2(x + h * 0.1, q.y + h * 0.3)) - h * 0.055));
        }
        if (i == cars - 1) {
            c = over(c, vec4(1.0, 0.2, 0.15, body.a), edge(length(vec2(x + long - h * 0.1, q.y + h * 0.3)) - h * 0.045));
        }
    }
    return c;
}

fn leg(w: vec3<f32>, p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> vec3<f32> {
    let e = b - a;
    let long = length(e);
    let u = clamp(dot(p - a, e) / (long * long), 0.0, 1.0);
    let d = length(p - a - e * u);
    return vec3(min(w.x, d), select(w.y, w.z + u * long, d < w.x), w.z + long);
}
fn route(under: vec4<f32>, w: vec3<f32>, k: f32, ink: vec4<f32>, way: f32) -> vec4<f32> {
    let half = s.p.z * 0.5;
    var c = over(under, ink, edge(w.x * k - half));
    if (s.a.z > 0.0) {
        // Little trains, longer when the bass is strong.
        let gone = fract((w.y - s.a.z * 74.0 * way) / 460.0) * 460.0;
        let lit = max(w.x * k - half * 0.42, max(-gone, gone - 34.0 - 90.0 * bass()) * k);
        c = over(c, s.ink[4], edge(lit) * 0.92);
    }
    return c;
}
/// Three lines of a map, drawn for a page 1600 wide. Their stations beat with the music.
/// They end at its lower edge. p: nothing, the scale, how thick. ink: the three lines, outlines, inside.
fn net(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let k = s.p.y;
    let g = at / k;
    let end = max(size.y / k, 300.0);
    var w = vec3(1.0e6, 0.0, 0.0);
    w = leg(w, g, vec2(1180.0, -40.0), vec2(1180.0, 70.0));
    w = leg(w, g, vec2(1180.0, 70.0), vec2(1330.0, 220.0));
    w = leg(w, g, vec2(1330.0, 220.0), vec2(1480.0, 220.0));
    w = leg(w, g, vec2(1480.0, 220.0), vec2(1640.0, 380.0));
    var c = route(vec4(0.0), w, k, s.ink[0], 1.0);
    w = vec3(1.0e6, 0.0, 0.0);
    w = leg(w, g, vec2(1640.0, 90.0), vec2(1460.0, 90.0));
    w = leg(w, g, vec2(1460.0, 90.0), vec2(1260.0, 290.0));
    w = leg(w, g, vec2(1260.0, 290.0), vec2(1260.0, end));
    c = route(c, w, k, s.ink[1], 1.0);
    w = vec3(1.0e6, 0.0, 0.0);
    w = leg(w, g, vec2(1390.0, -40.0), vec2(1390.0, 130.0));
    w = leg(w, g, vec2(1390.0, 130.0), vec2(1550.0, 290.0));
    w = leg(w, g, vec2(1550.0, 290.0), vec2(1550.0, end));
    c = route(c, w, k, s.ink[2], -1.0);
    let middle = mix(290.0, end, 0.5);
    var all = array<vec3<f32>, 7>(vec3(1330.0, 220.0, 15.0), vec3(1180.0, 60.0, 11.0), vec3(1550.0, 290.0, 15.0),
        vec3(1390.0, 70.0, 11.0), vec3(1480.0, 220.0, 15.0), vec3(1260.0, middle, 11.0), vec3(1550.0, middle, 11.0));
    for (var i = 0; i < 7; i++) {
        let r = all[i].z * (1.0 + 0.95 * heard(0.05 + f32(i) * 0.13)) * k;
        let d = length(g - all[i].xy) * k;
        c = over(c, s.ink[3], edge(d - r - 2.5));
        c = over(c, s.ink[4], edge(d - r + 2.5));
    }
    return c;
}
/// One line from edge to edge, with little trains on it. p: how thick, 1 to go down, how far it has
/// been travelled (0..1), a number to vary it. ink: travelled, ahead, the trains.
fn run(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let down = s.p.y > 0.5;
    let v = select(at, at.yx, down);
    let z = select(size, size.yx, down);
    let d = abs(v.y - z.y * 0.5) - s.p.x * 0.5;
    var c = over(vec4(0.0), s.ink[1], edge(d));
    c = over(c, s.ink[0], edge(max(d, v.x - z.x * s.p.z)));
    if (s.a.z > 0.0) {
        let way = 640.0;
        let gone = fract((v.x - s.a.z * 92.0) / way + hash(vec2(s.p.w, 3.0))) * way;
        let long = 40.0 + 120.0 * bass();
        let lit = max(abs(v.y - z.y * 0.5) - s.p.x * 0.19, abs(gone - way * 0.5) - long * 0.5);
        c = over(c, s.ink[2], edge(lit) * 0.9 * step(v.x, z.x * s.p.z));
    }
    return c;
}
/// A ticket: a half circle is cut out on both sides, and small holes run down where it is torn.
/// p: how large the cut is.
fn ticket(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let r = s.p.x;
    var d = box(at - size * 0.5, size * 0.5, 4.0);
    let v = vec2(min(at.x, size.x - at.x), at.y - size.y * 0.5);
    d = max(d, r - length(v));
    let hole = vec2(at.x - size.x + r * 2.4, (fract(at.y / 11.0) - 0.5) * 11.0);
    return over(vec4(0.0), s.ink[0], edge(max(d, 2.1 - length(hole))));
}

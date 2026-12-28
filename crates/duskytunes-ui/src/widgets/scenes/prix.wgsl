// Grand Prix: circuits seen from above, the car on them, and what stands beside a race track. The
// points of a circuit come where other pictures have the sound.

const ROUNDS_ITSELF = -1;

fn draw(kind: i32, at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    switch kind {
        case 0: { return tapped(at); }
        case 1: { return hearted(at, size); }
        case 2: { return open(at, size); }
        case 4: { return circuit(at); }
        case 5: { return racer(at, size); }
        case 6: { return straight(at, size); }
        case 7: { return slant(at, size); }
        case 8: { return revs(at, size); }
        default: { return tyre(at, size); }
    }
}

/// Black and white squares. 1 for the dark ones.
fn squares(p: vec2<f32>, cell: f32) -> f32 {
    let q = p / cell;
    // Soft at the edges, as wide as one pixel of the screen.
    let w = clamp(1.0 / (cell * s.a.y), 0.001, 0.5);
    let a = (abs(fract(q.x * 0.5) - 0.5) - 0.25) * 2.0;
    let b = (abs(fract(q.y * 0.5) - 0.5) - 0.25) * 2.0;
    let x = clamp(a / w, -0.5, 0.5);
    let y = clamp(b / w, -0.5, 0.5);
    return 0.5 - 2.0 * x * y;
}
/// Outside of a plate whose sides lean by `lean` over its whole height.
fn leaning(at: vec2<f32>, size: vec2<f32>, lean: f32) -> f32 {
    let x = at.x + (at.y / size.y - 0.5) * lean;
    let half = (size.x - abs(lean)) * 0.5;
    let side = (abs(x - size.x * 0.5) - half) / length(vec2(1.0, lean / size.y));
    return max(side, abs(at.y - size.y * 0.5) - size.y * 0.5);
}

// ---- what happens ----

/// Bits of rubber fly off to all sides and stay behind.
fn tapped(at: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let slow = 1.0 - pow(1.0 - t, 3.0);
    let v = at - s.p.zw;
    var c = vec4(0.0);
    for (var i = 0; i < 7; i++) {
        let a = (f32(i) + 0.35 * hash(vec2(f32(i), 3.0))) / 7.0 * 2.0 * PI;
        let to = vec2(cos(a), sin(a) * 0.72);
        let far = (13.0 + 9.0 * hash(vec2(f32(i), 7.0))) * slow;
        let long = 7.0 * (1.0 - t) * slow + 0.5;
        // Everything leans the way the race goes.
        let begin = to * far + vec2(5.0 * slow, 0.0);
        let d = reach(v, begin, begin + vec2(to.x + 0.5, to.y) * long) - 1.15 * (1.0 - 0.4 * t);
        c = over(c, s.ink[select(0, 1, i % 2 == 0)], edge(d) * (1.0 - smoothstep(0.55, 1.0, t)));
    }
    return c;
}

/// The heart fills behind a chequered line that drives through it.
fn hearted(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let u = s.p.z / 24.0;
    let up = s.p.w > 0.5;
    let v = at - size * 0.5;
    let go = 1.0 - pow(1.0 - min(t / 0.7, 1.0), 2.2);
    let x = (v.x + v.y * 0.24) / u;
    let front = mix(-14.0, 17.0, go);
    let there = edge(body(v, u, 1.0));
    var c = over(vec4(0.0), s.ink[1], edge(abs(heart(v, u)) - 0.75 * u));
    if (up) {
        c = over(c, s.ink[0], there * edge((x - front) * u));
        // The flag is three squares wide.
        let cell = 2.2;
        let band = max(front - 3.0 * cell - x, x - front) * u;
        let dark = squares(vec2(x - front, v.y / u), cell);
        c = over(c, mix(vec4(1.0), vec4(0.07, 0.07, 0.08, 1.0), dark), there * edge(band) * step(t, 0.7));
        // What is left of the speed.
        for (var i = 0; i < 4; i++) {
            let y = (f32(i) - 1.5) * 4.6 * u;
            let k = clamp((t - 0.30 - 0.05 * f32(i)) / 0.5, 0.0, 1.0);
            let begin = (11.5 - abs(f32(i) - 1.5)) * u + 9.0 * u * k;
            let d = reach(v, vec2(begin, y), vec2(begin + 5.0 * u * sin(PI * k), y)) - 0.8 * u;
            c = over(c, s.ink[2], edge(d) * step(0.001, k) * step(k, 0.999) * (1.0 - k));
        }
    } else {
        c = over(c, s.ink[0], there * edge((front - x) * u));
    }
    return c;
}

/// A flag is drawn over the page, and the new one lies behind it.
fn open(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let k = 1.0 - pow(1.0 - t, 2.6);
    let lean = 0.22;
    let cell = clamp(size.y / 26.0, 14.0, 30.0);
    let wide = cell * 4.0;
    let front = mix(-wide, size.x + size.y * lean + wide * 2.6, k);
    let x = at.x + at.y * lean;
    var c = vec4(s.ink[0].rgb, s.ink[0].a * edge(front - x));
    let a = 1.0 - smoothstep(0.82, 1.0, t);
    // The stripe in front, then the squares, smaller towards the end.
    c = over(c, s.ink[1], edge(max(front - x, x - front - cell * 0.55)) * a);
    let behind = front - x;
    let some = step(hash(vec2(floor(behind / cell), floor(at.y / cell))), 1.15 - behind / wide);
    let dark = squares(vec2(behind, at.y), cell) * some;
    return over(c, s.ink[2], edge(max(-behind, behind - wide)) * dark * a * 0.92);
}

// ---- the circuit ----

struct Road {
    /// The distance, above 0 on the right side of the way.
    off: f32,
    along: f32,
    all: f32,
    /// How tight the corner is there: one through its radius.
    bend: f32,
    /// Which part of the road it is, and how far along that part.
    part: i32,
    t: f32,
}

fn point(i: i32) -> vec2<f32> {
    let n = i32(s.p.x);
    let j = u32((i + n) % n);
    let v = s.level[j / 4u][j % 4u];
    let x = floor(v / 4096.0);
    return vec2(x, v - x * 4096.0) / 4095.0 * 108.0 - 4.0;
}
/// How far the start of a part of the road is from the start of the lap. After the last one comes the
/// length of all.
fn before(i: i32) -> f32 {
    let j = u32(i);
    return s.far[j / 4u][j % 4u];
}
const K = 0.55;
/// The same curve as in `circuit.rs`.
fn curve(a: vec2<f32>, b: vec2<f32>, c: vec2<f32>, d: vec2<f32>) -> array<vec2<f32>, 4> {
    let third = 3.0 * b - a - 3.0 * c + d;
    return array<vec2<f32>, 4>(
        mix(b, (a + 4.0 * b + c) / 6.0, K),
        (c - a) * 0.5,
        mix((2.0 * a - 5.0 * b + 4.0 * c - d) * 0.5, (a - 2.0 * b + c) * 0.5, K),
        mix(third * 0.5, third / 6.0, K)
    );
}
/// The place on the road next to `v`. What is further away than `most` is not looked for, and only
/// the parts of the lap that can be near enough are walked, which saves nearly all of the work.
fn road(v: vec2<f32>, most: f32) -> Road {
    var out: Road;
    let n = i32(s.p.x);
    out.all = before(n);
    out.off = 1.0e4;
    var best = most * most;
    var part = -1;
    var t = 0.0;
    var a = point(n - 1);
    var b = point(0);
    var c = point(1);
    for (var i = 0; i < n; i++) {
        let d = point(i + 2);
        let w = curve(a, b, c, d);
        a = b;
        b = c;
        c = d;
        // The curve never leaves the shape of its four handles.
        let h1 = w[0] + w[1] / 3.0;
        let h2 = h1 + (w[1] + w[2]) / 3.0;
        let h3 = w[0] + w[1] + w[2] + w[3];
        let low = min(min(w[0], h1), min(h2, h3));
        let high = max(max(w[0], h1), max(h2, h3));
        let away = max(max(low - v, v - high), vec2(0.0));
        if (dot(away, away) >= best) { continue; }
        var from_ = w[0];
        var gone = 0.0;
        for (var k = 1; k <= 8; k++) {
            let q = f32(k) / 8.0;
            let to = w[0] + (w[1] + (w[2] + w[3] * q) * q) * q;
            let e = to - from_;
            let long = length(e);
            let f = clamp(dot(v - from_, e) / max(long * long, 1.0e-6), 0.0, 1.0);
            let g = v - from_ - e * f;
            let d2 = dot(g, g);
            if (d2 < best) {
                best = d2;
                part = i;
                t = (f32(k) - 1.0 + f) / 8.0;
                out.along = before(i) + gone + f * long;
            }
            gone += long;
            from_ = to;
        }
    }
    out.part = part;
    if (part < 0) { return out; }
    // The steps are straight. From there to the curve itself it is not far.
    let w = curve(point(part - 1), point(part), point(part + 1), point(part + 2));
    var one = vec2(0.0);
    var two = vec2(0.0);
    var p = vec2(0.0);
    for (var i = 0; i < 3; i++) {
        p = w[0] + (w[1] + (w[2] + w[3] * t) * t) * t;
        one = w[1] + (2.0 * w[2] + 3.0 * w[3] * t) * t;
        two = 2.0 * w[2] + 6.0 * w[3] * t;
        let g = p - v;
        let slope = dot(one, one) + dot(g, two);
        if (i < 2 && slope > 1.0e-4) { t = clamp(t - dot(g, one) / slope, 0.0, 1.0); }
    }
    let g = v - p;
    let long = max(length(one), 1.0e-4);
    let side = one.x * g.y - one.y * g.x;
    out.off = length(g) * select(-1.0, 1.0, side >= 0.0);
    out.bend = (one.x * two.y - one.y * two.x) / (long * long * long);
    out.t = t;
    return out;
}
/// How tight the road is at one end of a part.
fn tight_at(i: i32, end: bool) -> f32 {
    let w = curve(point(i - 1), point(i), point(i + 1), point(i + 2));
    let t = select(0.0, 1.0, end);
    let one = w[1] + (2.0 * w[2] + 3.0 * w[3] * t) * t;
    let two = 2.0 * w[2] + 6.0 * w[3] * t;
    return (one.x * two.y - one.y * two.x) / pow(max(length(one), 1.0e-4), 3.0);
}
/// It changes in a jump where two parts meet, and the kerbs would break off there.
fn smooth_bend(r: Road) -> f32 {
    let a = (tight_at(r.part - 1, true) - tight_at(r.part, false)) * 0.5;
    let b = (tight_at(r.part + 1, false) - tight_at(r.part, true)) * 0.5;
    return r.bend + a * (1.0 - r.t) * (1.0 - r.t) + b * r.t * r.t;
}

/// p: how many points, how much has been driven, how wide the road is, where the pointer is or
/// below 0; q: how large one unit is, where the corner lies, 1 for the plain line.
/// ink: road, driven, lines, kerbs, sectors, dark squares.
fn circuit(at: vec2<f32>) -> vec4<f32> {
    let u = s.q.x;
    let v = (at - s.q.yz) / u;
    let half = s.p.z * 0.5;
    let r = road(v, (half * 1.6 + 2.0) / u);
    let d = abs(r.off) * u;
    let part = r.along / r.all;
    if (s.q.w > 0.5) {
        return over(vec4(0.0), select(s.ink[0], s.ink[1], part <= s.p.y), edge(d - half));
    }
    // What it throws on the page.
    var c = vec4(0.0);
    if (d > half) {
        let fall = abs(road(v - vec2(0.0, s.p.z * 0.24 / u), half * 1.9 / u).off) * u;
        let soft = 1.0 - smoothstep(half * 0.55, half * 1.9, fall);
        c = vec4(0.0, 0.0, 0.0, 0.26 * soft * soft);
        if (d > half * 1.6 + 1.0) { return c; }
    }
    // Kerbs lie on the inside of tight corners.
    let bend = smooth_bend(r);
    let tight = abs(bend) - 0.062;
    let inside = r.off * bend > 0.0;
    let pieces = floor(r.all * u / (s.p.z * 0.42) * 0.5) * 2.0;
    let red = fract(part * pieces * 0.5) < 0.5;
    let kerb = half * (1.13 + select(0.0, 0.31, inside) * smoothstep(0.006, 0.045, tight));
    c = over(c, select(s.ink[2], s.ink[3], red && inside && tight > 0.0), edge(d - kerb));
    c = over(c, s.ink[2], edge(d - half * 1.13));
    let driven = part <= s.p.y;
    let grain = 1.0 + 0.05 * (hash(floor(at * 1.3)) - 0.5);
    let ground = select(vec4(s.ink[0].rgb * grain, s.ink[0].a), s.ink[1], driven);
    c = over(c, ground, edge(d - half));
    // The line the cars take: darker from rubber, and nearer to the inside of a corner.
    let ideal = clamp(bend * 9.0, -1.0, 1.0) * half * 0.42;
    let worn = 1.0 - smoothstep(half * 0.16, half * 0.62, abs(r.off * u - ideal));
    c = over(c, vec4(0.0, 0.0, 0.0, select(0.22, 0.09, driven)), worn * edge(d - half));
    // Two more lines where a new part of the lap begins.
    for (var i = 1; i < 3; i++) {
        // Measured where the pixel is, or the line would be a wedge in a corner.
        let far = abs(part - f32(i) / 3.0) * r.all * u * max(1.0 - r.off * r.bend, 0.2);
        c = over(c, s.ink[4], edge(far - max(half * 0.09, 1.0)) * edge(d - half));
    }
    // Start and finish.
    let cell = s.p.z / 7.0;
    let gone = select(r.along, r.along - r.all, r.along > r.all * 0.5) * u + cell;
    if (gone > -1.0 && gone < cell * 2.0 + 1.0) {
        let dark = squares(vec2(gone, r.off * u + half), cell);
        let line = max(-gone, gone - cell * 2.0);
        c = over(c, mix(s.ink[2], s.ink[5], dark), edge(line) * edge(d - half));
    }
    if (s.p.w >= 0.0) {
        let far = abs(part - s.p.w) * r.all * u * max(1.0 - r.off * r.bend, 0.2);
        c = over(c, s.ink[2], edge(far - max(half * 0.13, 1.5)) * edge(d - half * 1.13));
    }
    return c;
}

/// A racing car from above that drives to the right, 40 units long. `u`: how large one unit is.
/// ink: body, trim, everything dark, helmet.
fn car(under: vec4<f32>, q: vec2<f32>, u: f32) -> vec4<f32> {
    let v = vec2(q.x, abs(q.y));
    var c = under;
    if (abs(v.x) > 23.0 || v.y > 13.0) { return c; }
    let dark = s.ink[2];
    // The arms that hold the wheels.
    var arm = min(reach(v, vec2(9.0, 1.5), vec2(12.0, 7.5)), reach(v, vec2(14.0, 1.2), vec2(11.6, 7.5)));
    arm = min(arm, min(reach(v, vec2(-8.0, 2.0), vec2(-11.5, 7.5)), reach(v, vec2(-14.0, 1.5), vec2(-12.0, 7.5))));
    c = over(c, dark, edge((arm - 0.5) * u));
    // Wheels, with a little light on their treads.
    let back = box(v - vec2(-12.0, 8.7), vec2(4.3, 2.7), 1.1);
    let front = box(v - vec2(11.8, 8.7), vec2(3.7, 2.2), 1.0);
    let wheel = min(back, front);
    c = over(c, vec4(0.055, 0.055, 0.065, 1.0), edge(wheel * u));
    let tread = min(box(v - vec2(-12.0, 8.7), vec2(3.4, 0.8), 0.5), box(v - vec2(11.8, 8.7), vec2(2.9, 0.6), 0.5));
    c = over(c, vec4(1.0, 1.0, 1.0, 0.16), edge(tread * u));
    // The floor, wide at the side boxes and narrow at the back.
    let wide = 6.6 * (1.0 - smoothstep(3.0, 8.0, v.x)) * mix(0.62, 1.0, smoothstep(-15.0, -5.0, v.x));
    c = over(c, dark, edge(max(v.y - wide, max(-v.x - 15.5, v.x - 7.6)) * u));
    // The body from its nose to its tail.
    let nose = mix(3.1, 1.15, smoothstep(2.0, 18.0, v.x));
    let tail = mix(1.0, 3.1, smoothstep(-17.0, -6.0, v.x));
    let trunk = max(v.y - select(tail, nose, v.x > 0.0), max(v.x - 19.2, -v.x - 16.6));
    let pod = max(v.y - 5.7 * (1.0 - smoothstep(1.5, 6.2, v.x)) * mix(0.42, 1.0, smoothstep(-13.0, -4.0, v.x)), max(-v.x - 12.6, v.x - 5.6));
    c = over(c, s.ink[0], edge(min(trunk, pod) * u));
    // Light from above on the upper half.
    c = over(c, vec4(1.0, 1.0, 1.0, 0.20), edge(max(min(trunk, pod) + 0.5, q.y + 0.6) * u) * step(1.0, u * 40.0 / 34.0));
    // A stripe over the nose and along the engine.
    c = over(c, s.ink[1], edge(max(v.y - mix(0.55, 1.2, 1.0 - smoothstep(2.0, 16.0, v.x)), max(3.0 - v.x, v.x - 17.5)) * u));
    c = over(c, s.ink[1], edge(max(v.y - 0.75, max(v.x + 4.2, -v.x - 15.0)) * u));
    // The driver sits in a dark hole behind a bow.
    c = over(c, dark, edge((length(vec2(v.x * 0.62, v.y)) - 2.35) * u));
    c = over(c, s.ink[3], edge((length(q - vec2(-0.6, 0.0)) - 1.7) * u));
    c = over(c, dark, edge(max(abs(length(vec2((v.x + 0.4) * 0.7, v.y)) - 2.6) - 0.34, -v.x - 1.4) * u));
    // Both wings.
    let wing = box(v - vec2(17.6 - v.y * 0.16, 0.0), vec2(1.7, 9.8), 0.5);
    c = over(c, s.ink[1], edge(wing * u));
    c = over(c, dark, edge(box(v - vec2(17.2, 9.6), vec2(2.4, 0.5), 0.2) * u));
    let rear = box(v - vec2(-18.0, 0.0), vec2(1.9, 8.2), 0.4);
    c = over(c, dark, edge(rear * u));
    c = over(c, s.ink[0], edge(box(v - vec2(-18.6, 0.0), vec2(0.7, 7.2), 0.2) * u));
    return c;
}
fn shadow(q: vec2<f32>, u: f32) -> f32 {
    let d = box(q, vec2(17.5, 8.6), 3.0);
    return 0.42 * (1.0 - smoothstep(-3.0, 4.0, d));
}

/// The car, and the road it drove since the large picture was made. p: how many points, how far the
/// song is, how wide the road is, how far the large picture knows; q: how large one unit is, where
/// the corner lies, which way the car goes. ink[4]: driven, ink[6].r: how loud it is.
fn racer(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let u = s.q.x;
    let half = s.p.z * 0.5;
    let r = road((at - s.q.yz) / u, (half + 1.0) / u);
    let part = r.along / r.all;
    var c = vec4(0.0);
    let d = abs(r.off) * u;
    let front = (part - s.p.y) * r.all * u;
    let back = (s.p.w - part) * r.all * u;
    c = over(c, s.ink[4], edge(d - half) * edge(front) * edge(back - 1.0));
    // The air behind it shivers with the bass.
    let loud = s.ink[6].r;
    if (loud > 0.01 && front < 0.0) {
        let far = -front / (s.p.z * (0.9 + 1.5 * loud));
        let lane = abs(fract(r.off * u / half * 2.5) - 0.5) - 0.20 * (1.0 - far);
        c = over(c, s.ink[5], edge(d - half * 0.86) * edge(lane * half * 0.4) * max(1.0 - far, 0.0) * loud * 0.75);
    }
    let long = s.p.z * 1.95 / 40.0;
    let q = turn(at - size * 0.5, s.q.w) / long;
    let low = turn(at - size * 0.5 - vec2(0.0, s.p.z * 0.13), s.q.w) / long;
    c = over(c, vec4(0.0, 0.0, 0.0, 1.0), shadow(low, long));
    return car(c, q, long);
}

/// A straight with the car on it. p: how far the song is, touched 0 to 1, where the pointer is or
/// minus how much of it all is seen, how many minutes it has; q: how wide the road is, where it
/// begins and ends from the edges. ink: body, trim, dark, helmet, driven, road, lines, kerbs.
fn straight(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let h = s.q.x + s.p.y;
    let y = at.y - size.y * 0.5;
    let begin = s.q.y;
    let long = size.x - s.q.y - s.q.z;
    let x = at.x - begin;
    let front = long * s.p.x;
    let half = h * 0.5;
    // It leans like everything here.
    let lean = 0.24;
    let ends = max(-(x + y * lean) - s.q.y * 0.5, x + y * lean - long - s.q.z * 0.5);
    let base = max(abs(y) - half, ends);
    var c = vec4(0.0);
    // Kerbs run along both sides.
    let cell = max(h * 0.5, 5.0);
    let red = fract((x + y * lean) / (cell * 2.0)) < 0.5;
    c = over(c, select(s.ink[6], s.ink[7], red), edge(max(abs(y) - half - h * 0.17, ends)));
    c = over(c, s.ink[5], edge(base));
    c = over(c, s.ink[4], edge(max(base, x - front)));
    // Minutes are lines across the road.
    if (s.p.w > 0.0) {
        let each = long / s.p.w;
        let i = floor(x / each + 0.5);
        if (i > 0.5 && i < s.p.w - 0.2) {
            c = over(c, s.ink[6], edge(max(abs(x + y * lean - i * each) - 0.75, abs(y) - half)) * 0.55);
        }
    }
    // Where it ends the flag is out.
    let flag_ = x + y * lean - long + h * 0.5;
    let squares_ = h / 4.0;
    let dark = squares(vec2(flag_, y + half), squares_);
    c = over(c, mix(vec4(1.0), vec4(0.07, 0.07, 0.08, 1.0), dark), edge(max(base, max(-flag_, flag_ - squares_ * 2.0))));
    if (s.p.z >= 0.0) {
        c = over(c, s.ink[6], edge(max(abs(x + y * lean - s.p.z * long) - 1.2, abs(y) - half)) * s.p.y);
    }
    // Speed behind the car.
    let loud = select(0.0, bass(), s.a.z > 0.0);
    let far = (front - x) / (h * (2.2 + 3.0 * loud));
    let lane = abs(fract(y / half * 2.0) - 0.5) - 0.16;
    if (far > 0.0) {
        c = over(c, s.ink[6], edge(max(lane * half * 0.5, abs(y) - half * 0.8)) * max(1.0 - far, 0.0) * (0.25 + 0.6 * loud) * step(0.5, s.q.w));
    }
    let u = h * (1.62 + 0.16 * s.p.y) / 22.0;
    let q = vec2(x - front, y) / u;
    c = over(c, vec4(0.0, 0.0, 0.0, 1.0), shadow(q - vec2(0.0, 1.6), u));
    c = car(c, q, u);
    return vec4(c.rgb, c.a * select(1.0, min(-s.p.z, 1.0), s.p.z < 0.0));
}

// ---- parts ----

/// A leaning plate. p: how far it leans, how wide the flag at its left end is, how thick its edge
/// is, how far it is uncovered from the left (0 for all of it); q: how large a square is, 1 to have
/// the flag on the right, 1 to fill what is around the plate instead.
/// ink: plate, edge, dark squares, light squares.
fn slant(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let d = leaning(at, size, s.p.x);
    let x = at.x + (at.y / size.y - 0.5) * s.p.x - abs(s.p.x) * 0.5;
    if (s.q.z > 0.5) { return over(vec4(0.0), s.ink[0], edge(-d)); }
    var a = edge(d);
    if (s.p.w > 0.0) { a *= edge(x - s.p.w * (size.x - abs(s.p.x))); }
    var c = over(vec4(0.0), s.ink[0], a);
    if (s.p.y > 0.0) {
        let cell = max(s.q.x, 1.0);
        let gone = select(x, size.x - abs(s.p.x) - x, s.q.y > 0.5);
        let dark = squares(vec2(gone, at.y), cell);
        c = over(c, mix(s.ink[3], s.ink[2], dark), a * edge(gone - s.p.y));
    }
    if (s.p.z > 0.0) { c = over(c, s.ink[1], edge(abs(d + s.p.z * 0.5) - s.p.z * 0.5)); }
    return c;
}

/// The lamps that tell when to change gear, as a slider. p: where the lit part begins and ends,
/// where the needle is, touched 0 to 1; q: 1 if it stands upright, how high the lamps are, where
/// the last ones begin (as a part), where it rests or below 0.
/// ink: lit, not lit, the last ones, ground, needle.
fn revs(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let up = s.q.x > 0.5;
    let long = select(size.x, size.y, up);
    let across = select(size.y, size.x, up);
    var v = select(at, vec2(size.y - at.y, at.x), up) - vec2(0.0, across * 0.5);
    let lean = 0.26;
    let x = v.x + v.y * lean;
    let pitch = 7.0;
    let n = max(floor((long - 8.0) / pitch), 1.0);
    let step_ = (long - 8.0) / n;
    let i = clamp(floor((x - 4.0) / step_), 0.0, n - 1.0);
    let mid = 4.0 + (i + 0.5) * step_;
    let tall = s.q.y * 0.5;
    let lit = mid >= s.p.x - 0.5 && mid <= s.p.y + 0.5;
    var c = vec4(0.0);
    let lamp = max(abs(x - mid) - step_ * 0.31, abs(v.y) - tall * select(0.8, 1.0, lit));
    let last = (i + 0.5) / n > s.q.z;
    c = over(c, select(s.ink[1], select(s.ink[0], s.ink[2], last), lit), edge(lamp));
    if (s.q.w >= 0.0) { c = over(c, s.ink[4], edge(max(abs(x - s.q.w) - 0.9, abs(v.y) - tall - 2.0)) * 0.7); }
    let k = s.p.w;
    let key = max(abs(x - s.p.z) - 3.2 - 0.7 * k, abs(v.y) - tall - 3.0 - 1.4 * k);
    c = over(c, s.ink[3], edge(key - 2.2));
    return over(c, s.ink[4], edge(key));
}

/// A tyre from the side. p: how far it is turned, how wide its coloured ring is (0 to 1), 1 for
/// spokes, 0 to leave the middle open. ink: rubber, ring, dark and bright metal.
fn tyre(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let v = at - size * 0.5;
    let r0 = min(size.x, size.y) * 0.5 - 0.5;
    let r = length(v) / r0;
    let q = turn(v, s.p.x * 2.0 * PI);
    let a = atan2(q.y, q.x);
    var c = vec4(0.0);
    c = over(c, s.ink[0], edge((r - 1.0) * r0));
    // Light on the shoulder of the tyre.
    let lamp = 0.5 + 0.5 * cos(atan2(v.y, v.x) + 2.2);
    c = over(c, vec4(1.0, 1.0, 1.0, 0.20), edge((abs(r - 0.93) - 0.022) * r0) * lamp);
    c = over(c, vec4(1.0, 1.0, 1.0, 0.07), edge((abs(r - 0.70) - 0.010) * r0));
    // The ring says how soft the rubber is. It is open in two places, where the name stands.
    let gap = abs(fract(a / PI) - 0.5) * PI - 0.36;
    let ring = max(abs(r - 0.815) - 0.040 * s.p.y, -gap * r);
    c = over(c, s.ink[1], edge(ring * r0));
    let name = max(abs(r - 0.815) - 0.026, abs(abs(fract(a / PI) - 0.5) * PI - 0.11) - 0.07);
    c = over(c, s.ink[1], edge(name * r0) * 0.8);
    // The wheel in it.
    c = over(c, vec4(0.0, 0.0, 0.0, 0.55), edge((r - 0.62) * r0));
    c = over(c, mix(s.ink[2], s.ink[3], lamp), edge((abs(r - 0.60) - 0.022) * r0));
    if (s.p.z > 0.5) {
        let n = 10.0;
        let w = (abs(fract(a / (2.0 * PI) * n) - 0.5)) / n * 2.0 * PI * r;
        let spoke = max(w - mix(0.045, 0.028, r), r - 0.60);
        c = over(c, mix(s.ink[2], s.ink[3], 0.35 + 0.5 * lamp), edge(spoke * r0));
        c = over(c, s.ink[2], edge((r - 0.17) * r0));
        c = over(c, s.ink[1], edge((r - 0.10) * r0));
    }
    return c;
}

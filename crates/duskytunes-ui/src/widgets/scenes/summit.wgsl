// Summit: a mountain in the snow. The song is the way along its ridge, somebody climbs it, and a flag
// stands on the top. `slope.rs` works out the same mountain in numbers.

const ROUNDS_ITSELF = -1;

fn draw(kind: i32, at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    switch kind {
        case 0: { return tapped(at); }
        case 1: { return hearted(at, size); }
        case 2: { return open(at, size); }
        case 4: { return range(at, size); }
        case 5: { return air(at, size); }
        case 6: { return route(at, size); }
        case 7: { return drift(at, size); }
        case 8: { return fold(at, size); }
        case 9: { return patched(at, size); }
        case 10: { return post(at, size); }
        case 11: { return prints(at, size); }
        case 12: { return link(at, size); }
        case 13: { return cord(at, size); }
        case 14: { return blaze(at, size); }
        case 15: { return tops(at, size); }
        case 16: { return gust(at, size); }
        case 17: { return pennant(at, size); }
        default: { return crest(at, size); }
    }
}

fn soft(d: f32, r: f32) -> f32 {
    let k = 1.0 - clamp(d / r, 0.0, 1.0);
    return k * k;
}
/// Shadows end before the picture does.
fn within(at: vec2<f32>, size: vec2<f32>, room: f32) -> f32 {
    let a = min(at, size - at);
    return smoothstep(0.0, max(room * 0.6, 1.0), min(a.x, a.y));
}
fn eased(t: f32) -> f32 {
    let u = 1.0 - clamp(t, 0.0, 1.0);
    return 1.0 - u * u * u;
}
fn lit(c: vec3<f32>, k: f32) -> vec3<f32> {
    return mix(c, vec3(step(0.0, k)), abs(k));
}
fn cloud(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x), mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0)), u.x), u.y);
}
fn turned_on(p: vec2<f32>) -> vec2<f32> {
    return vec2(p.x * 1.62 - p.y * 1.18 + 3.7, p.x * 1.18 + p.y * 1.62 + 1.3);
}
fn mist(p: vec2<f32>, n: i32) -> f32 {
    var q = p;
    var all = 0.0;
    var a = 0.5;
    var sum = 0.0;
    for (var i = 0; i < n; i++) {
        all += a * cloud(q);
        sum += a;
        q = turned_on(q);
        a *= 0.5;
    }
    return all / sum;
}
/// Sharp tops and round valleys, over a surface and along a line.
fn crag(p: vec2<f32>, n: i32) -> f32 {
    var q = p;
    var all = 0.0;
    var a = 0.5;
    var sum = 0.0;
    for (var i = 0; i < n; i++) {
        let one = 1.0 - abs(2.0 * cloud(q) - 1.0);
        all += a * one * one;
        sum += a;
        q = turned_on(q);
        a *= 0.5;
    }
    return all / sum;
}
fn crags(p: f32, n: i32) -> f32 {
    var x = p;
    var all = 0.0;
    var a = 0.5;
    var sum = 0.0;
    for (var i = 0; i < n; i++) {
        all += a * (1.0 - abs(2.0 * noise(x, f32(i) * 7.0 + 3.0) - 1.0));
        sum += a;
        x = x * 2.07 + 5.1;
        a *= 0.48;
    }
    return all / sum;
}
/// A rounded stroke that gets thinner or thicker on its way.
fn limb(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, ra: f32, rb: f32) -> f32 {
    let e = b - a;
    let t = clamp(dot(p - a, e) / max(dot(e, e), 0.0001), 0.0, 1.0);
    return length(p - a - e * t) - mix(ra, rb, t);
}

// --- The mountain ----------------------------------------------------------------------------------

/// The ridge without its rocks. `u`: along the way, the top is at 0.8575.
fn way(u: f32) -> f32 {
    var w = array<vec2<f32>, 12>(
        vec2(0.0, 1.0), vec2(0.1625, 0.946), vec2(0.325, 0.855), vec2(0.475, 0.781), vec2(0.6, 0.653),
        vec2(0.706, 0.554), vec2(0.794, 0.306), vec2(0.8575, 0.0), vec2(0.9, 0.186), vec2(0.956, 0.33),
        vec2(1.0, 0.388), vec2(1.4, 0.75)
    );
    for (var i = 0; i < 11; i++) {
        if (u <= w[i + 1].x) { return mix(w[i].y, w[i + 1].y, (u - w[i].x) / (w[i + 1].x - w[i].x)); }
    }
    return 0.75;
}
/// How far down the ridge is at `x`. `m`: where the top is as a part of the width, how far down the top
/// and the foot are.
fn slope(x: f32, w: f32, m: vec3<f32>) -> f32 {
    let span = m.z - m.y;
    let f = clamp(484.0 / span, 0.6, 4.0);
    let near = min(abs(x - w * m.x) * f / 70.0, 1.0);
    let rough = (crags(x * f * 0.016, 5) - 0.55) * 0.095 * near;
    let base = way(clamp(x / w * 0.8575 / m.x, 0.0, 1.39));
    return m.y + span * (base - rough - (crags(x * f * 0.09, 3) - 0.5) * 0.0145);
}
fn hi(p: vec2<f32>, k: f32, n: i32) -> f32 {
    return crag(vec2(p.x, p.y * 0.62 + p.x * 0.22) * k, n);
}
fn slant(p: vec2<f32>, k: f32, e: f32, n: i32) -> f32 {
    return (hi(p + vec2(e, 0.0), k, n) - hi(p - vec2(e, 0.0), k, n)) * 0.9
        + (hi(p + vec2(0.0, e), k, n) - hi(p - vec2(0.0, e), k, n)) * 0.55;
}
/// p: where the top is, how far down the top and the foot are, how much of it is lost in the mist. q: how
/// strong the clouds are, how many ranges, from where on it runs out into the page, night. ink: sky, sky
/// at the horizon, snow in the light, snow in the shade, rock, the page.
fn range(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let z = size.y / 960.0;
    let g = at / z;
    let high = min((s.p.z - s.p.y) / z / 484.0, 1.0);
    // How far each range is above this place. What lies behind a nearer one is not worked out.
    var above = vec3(-9.0);
    let least = 3 - i32(s.q.y);
    var first = least;
    var hidden = false;
    for (var i = 2; i >= least; i--) {
        var up = 0.0;
        if (i == 0) {
            up = s.p.z / z - 156.0 - crags(g.x * 0.0042 + 9.0, 6) * 250.0 * high + 60.0 * sin(g.x * 0.003 + 9.0);
        } else if (i == 1) {
            up = s.p.z / z - 76.0 - crags(g.x * 0.0034 + 31.0, 6) * 250.0 * high + 30.0 * sin(g.x * 0.003 + 31.0);
        } else {
            up = slope(at.x, size.x, s.p.xyz) / z;
        }
        above[i] = g.y - up;
        if (above[i] * z * s.a.y >= 0.5) {
            first = i;
            hidden = true;
            break;
        }
    }
    var c = vec3(0.0);
    if (!hidden) {
        let t = clamp(at.y / (0.65 * size.y), 0.0, 1.0);
        c = mix(s.ink[0].rgb, s.ink[1].rgb, pow(t, 1.25));
        let puff = clamp((mist(vec2(g.x * 0.004, g.y * 0.013 + 4.0), 5) - 0.5) * 2.4, 0.0, 1.0);
        c = mix(c, mix(s.ink[1].rgb, vec3(1.0), mix(0.55, 0.12, s.q.w)), puff * (0.25 + 0.6 * t) * s.q.x);
    }
    for (var i = first; i < 3; i++) {
        var k = 0.0105;
        var wash = 0.0;
        if (i == 0) {
            k = 0.008;
            wash = 0.5;
        } else if (i == 1) {
            k = 0.009;
            wash = 0.28;
        }
        let d = above[i];
        if (d < -1.0) { continue; }
        // Large faces first, and gullies in them that are filled with snow further down.
        let v = vec2(g.x, d);
        let deep = smoothstep(20.0, 330.0, d);
        let own = hi(v, k, 4);
        let large = slant(v, k * 0.42, 5.0, 2) * 0.062 / k;
        let fine = slant(v, k, 1.8, 4) * 0.092 / k;
        let l = smoothstep(0.02, 1.0, 0.6 + 0.1 * deep + large + fine * (1.0 - 0.72 * deep));
        var m = mix(s.ink[3].rgb, s.ink[2].rgb, l);
        let rock = (1.0 - smoothstep(0.16, 0.34, l)) * (1.0 - smoothstep(0.36, 0.52, own)) * smoothstep(3.0, 9.0, d);
        m = mix(m, s.ink[4].rgb, 0.66 * rock * (1.0 - 0.8 * deep));
        // Mist lies in the valleys.
        var f = 0.0;
        if (wash > 0.0) {
            f = smoothstep(0.0, 330.0, d);
        } else {
            f = smoothstep(min(s.p.z / z - 60.0, 860.0), 930.0, g.y);
        }
        m = mix(m, s.ink[5].rgb, f * f);
        m = mix(m, mix(s.ink[1].rgb, s.ink[5].rgb, 0.4), wash);
        c = mix(c, m, clamp(d * z * s.a.y + 0.5, 0.0, 1.0));
    }
    c = mix(c, s.ink[5].rgb, max(s.p.w, smoothstep(s.q.z, 1.0, at.y / size.y)));
    // Without this the sky shows steps.
    return vec4(lit(c, (hash(floor(at * 1.7)) - 0.5) * 0.011), s.ink[0].a);
}

/// What moves over the mountain: mist in the valley, snow in the wind, and stars at night. p: where the
/// top is, how far down top and foot are, night. q: how much snow, how much mist, how loud it is.
/// ink: mist, snow, stars.
fn air(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let t = s.a.z;
    let z = size.y / 960.0;
    let g = at / z;
    var c = vec4(0.0);
    if (s.p.w > 0.5 && at.y < s.p.z) {
        let cell = floor(g / 34.0);
        let h = hash(cell + 11.0);
        let o = (cell + 0.5 + 0.7 * (vec2(hash(cell + 3.0), hash(cell + 7.0)) - 0.5)) * 34.0;
        if (h > 0.6 && g.y < 440.0 && length(g - o) < 2.0) {
            // The ranges behind reach up to about here.
            let clear = smoothstep(0.0, 26.0 * z, slope(at.x, size.x, s.p.xyz) - at.y) * (1.0 - smoothstep(300.0, 440.0, g.y));
            let much = (h - 0.6) * 2.5;
            let blink = 0.62 + 0.38 * sin(t * (0.5 + 1.7 * h) + h * 40.0);
            c = over(c, s.ink[2], (1.0 - smoothstep(0.3, 0.9 + 1.0 * much * much, length(g - o))) * clear * blink * (0.35 + 0.65 * much));
        }
    }
    // Two sheets of mist that pass each other.
    let low = (at.y - s.p.z) / (size.y * 0.2);
    let lies = exp(-low * low * 1.6) * s.q.y;
    if (lies > 0.01) {
        let a = mist(vec2(g.x * 0.0032 - t * 0.012, g.y * 0.011 + 0.03 * sin(t * 0.1)), 4);
        let b = mist(vec2(g.x * 0.0051 + 40.0 - t * 0.021, g.y * 0.017), 3);
        c = over(c, s.ink[0], smoothstep(0.36, 0.86, 0.62 * a + 0.38 * b + 0.05) * lies);
    }
    // Snow blows off the top, further when the bass is loud.
    let q = (at - vec2(size.x * s.p.x, s.p.y)) / z;
    let far = 90.0 + 190.0 * bass() * s.q.z;
    if (q.x > -4.0 && q.x < far && abs(q.y) < 60.0) {
        let u = q.x / far;
        let y = q.y + 7.0 * sin(q.x * 0.02 - t * 1.3) * u - 3.0;
        let wide = 2.0 + 24.0 * u;
        let puffs = mist(vec2(q.x * 0.045 - t * 2.1, y * 0.12), 3);
        c = over(c, s.ink[1], exp(-y * y / (wide * wide)) * smoothstep(0.25, 0.75, puffs) * (1.0 - u) * (1.0 - u) * smoothstep(-4.0, 6.0, q.x) * (0.45 + 0.55 * bass()));
    }
    // Flakes, the near ones large and quick.
    for (var i = 0; i < 3; i++) {
        let f = f32(i);
        let grid = 74.0 + 58.0 * f;
        let fall = vec2(t * (9.0 + 7.0 * f) + 9.0 * sin(t * 0.23 + f), -t * (21.0 + 14.0 * f));
        let p = g + fall * vec2(-1.0, 1.0);
        let cell = floor(p / grid);
        let h = hash(cell + 31.0 * f);
        if (h > s.q.x) { continue; }
        let o = (cell + 0.2 + 0.6 * vec2(hash(cell + 5.0), hash(cell + 9.0))) * grid;
        let sway = vec2(5.0 * sin(t * 0.9 + h * 60.0), 0.0);
        let r = 1.0 + 0.75 * f + 0.8 * h;
        c = over(c, s.ink[1], (1.0 - smoothstep(r * 0.35, r * 1.25, length(p - o - sway))) * (0.75 - 0.13 * f));
    }
    return c;
}

// --- The song --------------------------------------------------------------------------------------

/// Somebody who climbs, seen from the side. `v`: from the feet up, one step is about 20 long. `step_`:
/// how far the walk is, `lean`: how steep it is.
fn climber(v: vec2<f32>, step_: f32, lean: f32, moves: f32) -> vec4<f32> {
    var c = vec4(0.0);
    if (abs(v.x) > 34.0 || v.y < -66.0 || v.y > 22.0) { return c; }
    let bob = -abs(sin(step_)) * 1.2 * moves;
    let hip = vec2(-0.5 + lean * 3.0, -21.5 + bob);
    let neck = hip + vec2(4.6 + lean * 4.0, -16.5);
    let dark = s.ink[2];
    let red = s.ink[0];
    let warm = s.ink[3];
    // A leg stands while the body goes on over it, and is lifted on its way forwards.
    for (var i = 0; i < 2; i++) {
        let a = step_ + PI * f32(i);
        let fore = mix(select(-7.5, 7.5, i == 0), cos(a) * 8.5, moves);
        let lift = max(-sin(a), 0.0) * 5.5 * moves;
        let foot = vec2(fore, -fore * lean * 1.1 - lift - 1.4);
        let knee = (hip + foot) * 0.5 + vec2(3.4 + 0.5 * lift, -1.0);
        let d = min(limb(v, hip, knee, 3.0, 2.5), limb(v, knee, foot, 2.4, 1.9));
        let boot = limb(v, foot + vec2(-0.8, 0.0), foot + vec2(3.0, -0.4 - lean * 2.0), 1.9, 1.5);
        c = over(c, vec4(lit(dark.rgb, select(0.0, 0.14, i == 1)), 1.0), edge(min(d, boot)));
    }
    // The pack, the jacket and the arm with its pole.
    let back = limb(v, hip + vec2(-5.6, -4.0), neck + vec2(-7.2, 1.0), 4.4, 3.8);
    c = over(c, warm, edge(back));
    c = over(c, vec4(lit(warm.rgb, -0.3), 1.0), edge(abs(dot(v - neck - vec2(-7.0, 5.6), vec2(0.2, 0.98))) - 0.6) * edge(back + 0.8));
    let coat = limb(v, hip + vec2(0.4, -1.4), neck, 5.4, 4.6);
    c = over(c, vec4(lit(red.rgb, -0.16 * smoothstep(-1.0, 5.0, hip.x + 2.0 - v.x) + 0.1 * smoothstep(-2.0, 5.0, v.x - neck.x)), 1.0), edge(coat));
    let swing = sin(step_ + 0.6) * 2.4 * moves;
    let hand = neck + vec2(11.5 + swing, 6.6 - lean * 3.0);
    let elbow = neck + vec2(4.4 + swing * 0.4, 8.0);
    let tip = vec2(hand.x + 1.5 - swing * 1.4, -(hand.x + 1.5) * lean * 1.1);
    c = over(c, dark, edge(limb(v, hand + vec2(0.6, -4.0), tip, 0.7, 0.5)));
    let arm = min(limb(v, neck + vec2(0.4, 2.6), elbow, 2.5, 2.2), limb(v, elbow, hand, 2.2, 1.7));
    c = over(c, vec4(lit(red.rgb, -0.24), 1.0), edge(arm - 0.6) * edge(coat));
    c = over(c, red, edge(arm));
    c = over(c, dark, edge(length(v - hand) - 1.7));
    // The head under its helmet.
    let head = neck + vec2(3.0, -8.6);
    c = over(c, vec4(lit(dark.rgb, 0.1), 1.0), edge(length(v - head) - 4.8));
    let q = turn(v - head, 0.12);
    c = over(c, warm, edge(max(length(q - vec2(-0.3, -0.6)) - 5.7, q.y + 0.4)));
    c = over(c, vec4(lit(warm.rgb, 0.5), 1.0), edge(length(q - vec2(-1.0, -4.0)) - 1.0));
    return c;
}
/// A flag on its pole. `v`: from the foot of the pole. `out`: how far it is unrolled.
fn flag(v: vec2<f32>, t: f32, loud: f32, out: f32) -> vec4<f32> {
    var c = vec4(0.0);
    if (v.x < -8.0 || v.x > 64.0 || v.y > 6.0 || v.y < -76.0) { return c; }
    c = over(c, s.ink[2], edge(limb(v, vec2(0.0, 3.0), vec2(0.0, -60.0), 1.5, 1.2)));
    c = over(c, s.ink[3], edge(length(v - vec2(0.0, -61.0)) - 2.3));
    let long = 47.0 * out;
    let u = clamp(v.x / max(long, 1.0), 0.0, 1.0);
    let wave = sin(u * 5.4 - t * 5.2) * (2.0 + 5.0 * loud) * u + 2.0 * u * u;
    let up = -59.0 + wave;
    let tall = 27.0 - 3.0 * u;
    // Its end is cut like a swallow's tail.
    let mid = abs(v.y - up - tall * 0.5) / (tall * 0.5);
    let d = max(max(up - v.y, v.y - up - tall), max(0.6 - v.x, v.x - long + 9.0 * (1.0 - mid)));
    let fold_ = cos(u * 5.4 - t * 5.2) * u;
    return over(c, vec4(lit(s.ink[0].rgb, 0.16 * fold_ - 0.05), 1.0), edge(d));
}
fn gently(x: f32, w: f32, m: vec3<f32>) -> f32 {
    return m.y + (m.z - m.y) * way(clamp(x / w * 0.8575 / m.x, 0.0, 1.39));
}
/// The way up. p: how far the song is, touched, where the pointer is, how much it moves. q: where the top
/// is, how far down top and foot are, how large somebody is who walks there. ink: the way that is done,
/// the way ahead, dark clothes, helmet, a line around it, light of a lamp, snow below the ridge.
fn route(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let m = s.q.xyz;
    let k = s.q.w;
    let top_ = size.x * m.x;
    var c = vec4(0.0);
    let rough = gently(at.x, size.x, m);
    let wide = 0.16 * (m.z - m.y) + 9.0;
    let here = s.p.x * top_;
    let snow = s.ink[6].a > 0.0;
    var off = 1e5;
    if (abs(at.y - rough) < wide || snow && at.y > rough - wide) {
        off = at.y - slope(at.x, size.x, m);
    }
    if (snow && off >= 34.0 && off < 9e4) {
        c = s.ink[6];
    } else if (abs(off) < 34.0) {
        // A rope does not go down into every crack.
        let e = 2.5;
        let y0 = slope(at.x - e, size.x, m);
        let y1 = slope(at.x + e, size.x, m);
        let y = (y0 + y1) * 0.3 + (at.y - off) * 0.4;
        let g = (y1 - y0) / (2.0 * e);
        let less = sqrt(1.0 + g * g);
        if (snow) {
            // The snow it lies on, bright along its edge.
            let deep = at.y - y;
            c = vec4(mix(s.ink[7].rgb, s.ink[6].rgb, smoothstep(0.0, 15.0, deep + 3.0 * g * 2.0)), s.ink[6].a * edge(-deep / less));
        }
        let d = abs(at.y - y + 1.5) / less;
        let big = clamp(k, 0.55, 1.0);
        let ends = max(-at.x, at.x - top_);
        // Dots ahead, as far apart on the steep part as on the flat one.
        let pitch = 9.5 + 3.0 * big;
        var x = at.x;
        let cell = floor((x - rough) / pitch) + 0.5;
        for (var i = 0; i < 2; i++) {
            let a = gently(x - 1.0, size.x, m);
            let b = gently(x + 1.0, size.x, m);
            x -= (x - 0.5 * (a + b) - cell * pitch) / (1.0 + 0.5 * max(a - b, 0.0));
        }
        let dots = length(at - vec2(x, slope(x, size.x, m) - 1.5)) - 1.2 - 0.6 * big;
        c = over(c, s.ink[1], edge(max(max(dots, ends), here - at.x)));
        let done = max(ends, at.x - here);
        c = over(c, s.ink[4], edge(max(d - 3.1 * big - 0.7, done)));
        c = over(c, s.ink[0], edge(max(d - 1.6 * big - 0.8 - 0.5 * s.p.y, done)));
        if (s.p.z >= 0.0) {
            let p = vec2(at.x - s.p.z, at.y - y + 1.5);
            c = over(c, s.ink[4], edge(length(p) - 6.4 * s.p.y));
            c = over(c, s.ink[0], edge(length(p) - 4.2 * s.p.y));
        }
    }
    let far = m.y + (m.z - m.y) * 0.02;
    if (abs(at.x - top_) < 90.0 * k + 4.0 && abs(at.y - far) < 110.0 * k + 0.1 * (m.z - m.y)) {
        c = over_it(c, flag((at - vec2(top_, slope(top_, size.x, m))) / k, s.a.z, bass() * s.p.w, 0.82 + 0.18 * smoothstep(0.97, 1.0, s.p.x)));
    }
    if (abs(at.x - here) < 130.0 * k) {
        let y = slope(here, size.x, m);
        let g = clamp((slope(here + 7.0 * k, size.x, m) - slope(here - 7.0 * k, size.x, m)) / (14.0 * k), -1.5, 1.0);
        let v = (at - vec2(here, y - 0.8)) / k;
        if (s.ink[5].a > 0.0) {
            // The lamp on the helmet.
            let q = v - vec2(11.0, -47.0);
            let a = abs(atan2(q.y - q.x * 0.12, q.x));
            let l = length(q);
            c = over(c, s.ink[5], (0.5 * soft(l, 26.0) + 0.42 * (1.0 - smoothstep(0.1, 0.42, a)) * soft(l, 112.0)) * s.ink[5].a);
        }
        let size_ = 1.0 + 0.12 * s.p.y;
        c = over_it(c, climber(v / size_, s.a.z * 2.9, clamp(-g, -0.7, 1.0), s.p.w));
    }
    return c;
}
fn over_it(under: vec4<f32>, c: vec4<f32>) -> vec4<f32> {
    return over(under, vec4(c.rgb, 1.0), c.a);
}

// --- What stands in the snow -----------------------------------------------------------------------

/// Snow at the foot of a cover and on its upper edge. It falls off when the cover is touched. The cover
/// lies below this picture, so the middle stays clear. p: room around, touched, how much is there, which
/// one. q: size of the cover, its corners. ink: snow, snow in the shade, shadow.
fn drift(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let half = s.q.xy * 0.5;
    let v = at - s.p.x - half;
    let hot = s.p.y;
    let there = eased(s.p.z);
    let seed = s.p.w * 7.3;
    let d = box(v, half, s.q.z);
    let out = edge(-d);
    let k = clamp(s.q.x / 200.0, 0.4, 1.7);
    var c = vec4(s.ink[2].rgb, s.ink[2].a * out * within(at, size, s.p.x) * (0.75 * soft(box(v - vec2(4.0, 9.0 + 3.0 * hot) * k, half - 2.0, 3.0), 17.0 * k + 3.0) + 0.4 * soft(d, 3.0)));
    // The heap it stands in. It is higher on one side, and wider than the cover.
    let x = v.x / half.x;
    let bump = noise(v.x / (26.0 * k) + seed, 2.0) - 0.5;
    let rim = 1.0 - smoothstep(0.94, 1.0 + 0.9 * s.p.x / half.x, abs(x));
    let lean = select(-1.0, 1.0, hash(vec2(seed, 1.0)) > 0.5);
    let high = (3.4 + 3.6 * lean * x * abs(x) + 6.5 * bump) * k * there;
    let up = half.y - max(high, 0.8);
    let low = half.y + (5.5 + 2.0 * bump) * k * rim;
    let heap = max(max(up - v.y, v.y - low), (abs(x) - 1.0) * half.x - s.p.x * 0.8 * (1.0 - smoothstep(0.0, 1.0, (half.y - v.y) / (7.0 * k))));
    let round_ = max(heap, (abs(v.x) - half.x) * 0.55 + (half.y - v.y) * 0.9 - 1.0);
    let shine = smoothstep(up - 1.0, up + 9.0 * k, v.y);
    c = over(c, vec4(mix(s.ink[0].rgb, s.ink[1].rgb, shine * 0.62), s.ink[0].a), edge(select(heap, round_, abs(v.x) > half.x)) * there);
    // The cap on top breaks into pieces that fall one after the other.
    let wide = 34.0 * k;
    let i = floor(v.x / wide + seed);
    let own = hash(vec2(i, seed));
    let gone = clamp(hot * 1.5 - 0.5 * own, 0.0, 1.0);
    let cap = (3.6 + 3.4 * noise(v.x / (30.0 * k) + seed * 3.0, 5.0)) * k * there * (1.0 - smoothstep(0.86, 1.0, abs(x)));
    // A piece that falls is a clump: round at its ends, and it tilts.
    let u = 2.0 * (v.x / wide + seed - i) - 1.0;
    let clump = mix(1.0, sqrt(max(1.0 - u * u, 0.0)), smoothstep(0.0, 0.12, gone));
    let y = v.y + half.y - gone * gone * 46.0 * k + u * gone * (own - 0.5) * 9.0 * k;
    let under = (1.8 * noise(v.x / (11.0 * k) + seed, 9.0) + 2.2 * smoothstep(0.0, 0.2, gone)) * k;
    let lies = max(max(-y - cap * clump, y - under * clump), max(abs(v.x) - half.x + 1.0, 0.4 - clump * 3.0));
    c = over(c, vec4(mix(s.ink[0].rgb, s.ink[1].rgb, smoothstep(-cap, 1.5, y) * 0.5), s.ink[0].a), edge(lies) * (1.0 - smoothstep(0.35, 1.0, gone)));
    // What is left of it in the air.
    let puff = sin(PI * clamp(hot, 0.0, 1.0));
    if (puff > 0.02 && v.y < 0.0) {
        let p = v / (15.0 * k) - vec2(0.0, 3.0 * hot);
        let cell = floor(p);
        let h = hash(cell + seed);
        let o = cell + 0.25 + 0.5 * vec2(h, hash(cell + 4.0));
        let near = 1.0 - smoothstep(0.0, 62.0 * k * hot + 1.0, v.y + half.y);
        c = over(c, s.ink[0], edge((length(p - o) - 0.17 * h) * 15.0 * k) * near * puff * step(-half.y, v.y));
    }
    return c;
}

/// How high the land is on a map, for the lines on it.
fn land(p: vec2<f32>, seed: f32) -> f32 {
    return mist(p + vec2(seed * 17.0, seed * 5.0), 3);
}
/// Lines of the same height. `n`: how many there are.
fn lines(p: vec2<f32>, seed: f32, n: f32, px: f32) -> f32 {
    let h = land(p, seed) * n;
    let e = 0.02;
    let g = vec2(land(p + vec2(e, 0.0), seed) * n - h, land(p + vec2(0.0, e), seed) * n - h) / e;
    let d = abs(fract(h) - 0.5) / max(length(g), 0.6) * px;
    let thick = select(0.35, 0.8, i32(floor(h)) % 5 == 0);
    return edge(d - thick);
}
/// A folded map with a cover on it. p: room around, border, touched, how much of it is there. q: size of
/// the cover, seconds, how high the strip below is. ink: paper, lines, shadow, the way, and in red which
/// map it is.
fn fold(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let hot = s.p.z;
    let e = s.p.y;
    let half = vec2(s.q.x * 0.5 + e, (s.q.y + s.q.w) * 0.5 + e);
    let v = at - s.p.x - half;
    let corner = v + half;
    let hole = box(corner - e - s.q.xy * 0.5, s.q.xy * 0.5, 0.0);
    let out = edge(-hole);
    let seed = s.ink[4].x;
    let d = box(v, half, 1.5);
    var c = vec4(s.ink[2].rgb, s.ink[2].a * out * within(at, size, s.p.x) * soft(box(v - vec2(2.0, 6.0 + 4.0 * hot), half - 2.0, 2.0) + 2.0, 12.0 + 8.0 * hot));
    // Two more leaves of it are folded behind, and open to the right.
    for (var i = 2; i > 0; i--) {
        let k = f32(i) * (1.8 + 6.4 * hot);
        let leaf = max(box(v - vec2(k, f32(i) * 0.8), half - vec2(0.0, 0.8 * f32(i)), 1.0), -d);
        let x = (v.x - half.x) / max(k, 1.0);
        let l = lines(at / 62.0, seed + 0.3, 9.0, 62.0) * 0.5 * s.ink[1].a;
        let w = mix(lit(s.ink[0].rgb, -0.1 - 0.16 * (1.0 - clamp(x, 0.0, 1.0)) * f32(3 - i) * 0.5), s.ink[1].rgb, l);
        c = over(c, vec4(w, 1.0), edge(leaf) * out);
    }
    var w = lit(s.ink[0].rgb, (hash(floor(at)) - 0.5) * 0.014);
    // The folds: one side of each lies in the light.
    let part = s.q.x / 3.0 + 0.01;
    let f = (corner.x - e) - round((corner.x - e) / part) * part;
    let strip = corner.y - e * 1.0 - s.q.y;
    w = lit(w, select(-0.09, 0.1, f > 0.0) * soft(abs(f), 9.0) * step(0.0, strip));
    c = over(c, vec4(w, 1.0), edge(d) * out);
    if (strip > 0.0 && s.q.w > 8.0) {
        let p = vec2(corner.x, strip) / 46.0;
        c = over(c, s.ink[1], lines(p, seed, 10.0, 46.0) * edge(d + 1.0));
        // The way on it is walked when it is touched.
        let u = (corner.x - e) / s.q.x;
        let mid = strip - s.q.w * (0.52 - 0.3 * (u - 0.5) + 0.13 * sin(u * 9.0 + seed * 20.0));
        let slow = abs(-0.3 + 1.17 * cos(u * 9.0 + seed * 20.0)) * s.q.w / s.q.x;
        let away = abs(mid) / sqrt(1.0 + slow * slow);
        let dash = abs(fract(corner.x / 8.0) - 0.5) * 8.0 - 2.4;
        let inside = max(0.1 - u, u - 0.86) * s.q.x;
        c = over(c, vec4(s.ink[3].rgb, 0.55), edge(max(max(away - 0.7, dash), inside)));
        let done = max(inside, (u - 0.1 - 0.76 * eased(hot)) * s.q.x);
        c = over(c, s.ink[3], edge(max(away - 1.2, done)) * step(0.01, hot));
        let end = corner - e - vec2(0.86 * s.q.x, s.q.y + s.q.w * (0.52 - 0.108 + 0.13 * sin(7.74 + seed * 20.0)));
        let x1 = max(abs(dot(end, vec2(0.7071))) - 0.9, abs(dot(end, vec2(0.7071, -0.7071))) - 3.8);
        let x2 = max(abs(dot(end, vec2(0.7071, -0.7071))) - 0.9, abs(dot(end, vec2(0.7071))) - 3.8);
        c = over(c, s.ink[3], edge(min(x1, x2)));
    }
    c = over(c, vec4(0.0, 0.0, 0.0, 0.22), edge(abs(hole) - 0.5));
    c.a *= eased(s.p.w * 1.6);
    return c;
}

/// A woven badge around somebody. p: radius, how thick, touched. ink: thread, shadow, second thread.
fn patched(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let v = at - size * 0.5;
    let l = length(v);
    let r = s.p.x;
    let thick = s.p.y;
    let hot = s.p.z;
    let out = edge(r - thick - l);
    var c = vec4(s.ink[1].rgb, s.ink[1].a * out * within(at, size, 0.5 * size.x - r) * soft(length(v - vec2(1.5, 5.0 + 3.0 * hot)) - r + 2.0, 12.0 + 5.0 * hot));
    let a = atan2(v.y, v.x);
    // Every stitch goes over the edge at a slant, and they move on when it is touched.
    let n = round(r * 1.75);
    let x = (l - r + thick * 0.5) / (thick * 0.5);
    let u = a / (2.0 * PI) * n + x * 0.34 + hot * 3.0;
    let f = fract(u) - 0.5;
    let own = hash(vec2(floor(u), 2.0));
    let ragged = thick * 0.5 + 0.35 * (own - 0.5);
    let shine = cos(f * PI);
    var w = lit(s.ink[0].rgb, 0.2 * shine * (1.0 - x * x) - 0.26 * (1.0 - shine) - 0.12 * x * x + 0.08 * (own - 0.5));
    c = over(c, vec4(w, 1.0), edge(abs(l - r + thick * 0.5) - ragged));
    // A second seam inside, in dashes.
    let seam = max(abs(l - r + thick + 1.6) - 0.7, (abs(fract(a / (2.0 * PI) * n * 0.34 - hot) - 0.5) - 0.32) * 8.0);
    return over(c, s.ink[2], edge(seam));
}

/// A board on a post that shows the way. p: room around, touched, how much is there, seed. q: does the post
/// go on above, and below, how far its middle is from the left. ink: board, edge, shadow, wood, tip, snow.
fn post(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let room = s.p.x;
    let hot = s.p.y;
    let half = size * 0.5 - room;
    let x = room + s.q.z;
    var c = vec4(0.0);
    // The post, round and with its grain.
    let there = eased(s.p.z * 2.0);
    let up = select(room - 7.0, 0.0, s.q.x > 0.5);
    let low = select(size.y - room + 9.0, size.y, s.q.y > 0.5);
    let p = (at.x - x) / 5.0;
    let pole = max(abs(at.x - x) - 5.0, max(up - at.y, at.y - mix(up, low, there)));
    let grain = noise(at.x * 1.7, floor(at.y / 23.0)) - 0.5;
    c = over(c, vec4(lit(s.ink[3].rgb, 0.2 * exp(-(p + 0.4) * (p + 0.4) * 5.0) - 0.34 * smoothstep(0.1, 1.0, p) + 0.1 * grain), 1.0), edge(pole));
    if (s.q.x < 0.5) {
        let q = at - vec2(x, up);
        c = over(c, s.ink[5], edge(max(length(q * vec2(0.62, 1.0)) - 4.4, q.y - 0.6)) * there);
    }
    // The board swings on it, and settles.
    let k = eased(s.p.z * 1.5 - 0.3);
    let tilt = (s.p.w - 0.5) * 0.028 + (1.0 - k) * 0.5 * cos(s.p.z * 11.0) + 0.012 * sin(hot * PI * 2.0);
    var v = turn(at - vec2(x, size.y * 0.5), tilt) + vec2(x - size.x * 0.5, 0.0);
    v.x -= 5.0 * hot;
    let tip = 15.0;
    let end = v.x - half.x + 5.0 + tip * abs(v.y) / half.y;
    let slim = half.y / sqrt(half.y * half.y + tip * tip);
    let d = max(max(abs(v.y) - half.y, -half.x - v.x), end * slim);
    let low_ = vec2(v.x - 1.0, v.y - 4.0 - 2.0 * hot);
    let e2 = max(max(abs(low_.y) - half.y, -half.x - low_.x), (low_.x - half.x + 5.0 + tip * abs(low_.y) / half.y) * slim);
    c = over(c, s.ink[2], soft(e2, 9.0) * k * within(at, size, s.p.x));
    let vein = noise(v.y * 0.9 + 2.0 * noise(v.x * 0.02, s.p.w * 31.0), 4.0 + s.p.w * 9.0) - 0.5;
    c = over(c, vec4(lit(s.ink[0].rgb, 0.05 * vein - 0.05 * (v.y / half.y)), 1.0), edge(d) * k);
    // Red, white, red: that is how a way in the mountains is marked. Only its tip.
    let mark = max(d, half.x - 27.0 - 10.0 * hot - v.x - tip * abs(v.y) / half.y * -1.0);
    c = over(c, vec4(s.ink[4].rgb, 1.0), edge(mark) * k);
    c = over(c, s.ink[1], edge(abs(d + 1.1) - 0.55) * k);
    // Two bolts.
    for (var i = 0; i < 2; i++) {
        let b = length(v - vec2(x - size.x * 0.5, (f32(i) * 2.0 - 1.0) * half.y * 0.5));
        c = over(c, vec4(lit(s.ink[0].rgb, -0.45), 1.0), edge(b - 1.7) * k);
        c = over(c, vec4(1.0, 1.0, 1.0, 0.6), edge(b - 0.6) * k);
    }
    // Snow lies on its upper edge.
    let high = (2.2 + 2.8 * noise(v.x / 24.0 + s.p.w * 30.0, 6.0)) * (1.0 - smoothstep(half.x - 34.0, half.x - 18.0, abs(v.x + 6.0))) * (1.0 - hot);
    c = over(c, s.ink[5], edge(max(-half.y - high - v.y, v.y + half.y - 1.0)) * step(0.4, high) * k);
    return c;
}

// --- What is touched -------------------------------------------------------------------------------

/// Steps in the snow below a row, from the side where the pointer came in. p: how much of it is there, that
/// place. ink: steps, ground.
fn prints(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let k = s.p.x;
    let back = s.p.y > size.x * 0.5;
    let x = select(at.x, size.x - at.x, back);
    let far = k * size.x;
    var c = vec4(s.ink[1].rgb, s.ink[1].a * (1.0 - smoothstep(far - 140.0, far + 1.0, x)));
    let pitch = 25.0;
    let i = floor(x / pitch);
    let odd = i - 2.0 * floor(i / 2.0);
    // Each one is pressed down when it is walked.
    let age = clamp((far - (i + 0.5) * pitch) / 90.0, 0.0, 1.0);
    let v = vec2(x - (i + 0.5) * pitch, at.y - size.y + 7.6 - 5.0 * odd + 0.0);
    let q = turn(v, (odd - 0.5) * 0.24);
    let sole = min(limb(q, vec2(0.6, 0.0), vec2(3.8, 0.0), 1.75, 2.1), limb(q, vec2(-4.2, 0.0), vec2(-3.2, 0.0), 1.5, 1.5));
    let ends = step(12.0, at.x) * step(at.x, size.x - 12.0);
    c = over(c, s.ink[0], edge(sole + 1.4 * (1.0 - age)) * age * ends);
    return c;
}
/// A snap hook with a sleeve that is screwed along it. p: on, touched, held. ink: on, off, sleeve, shadow,
/// light, the ground behind it.
fn link(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let on = s.p.x;
    let v = at - size * 0.5;
    let half = size * 0.5 - vec2(2.0, 3.5);
    // One end is wider than the other one, as on a real hook.
    let less = 1.0 + 0.16 * smoothstep(-half.x, half.x, v.x);
    let ring = box(vec2(v.x, v.y * less), half - 1.7, half.y - 2.0);
    let ink = mix(s.ink[1].rgb, s.ink[0].rgb, on);
    var c = vec4(s.ink[5].rgb, s.ink[5].a * edge(ring));
    c = over(c, vec4(s.ink[0].rgb, 0.22 * on), edge(ring));
    c = over(c, s.ink[3], soft(abs(box(vec2(v.x, (v.y - 1.6) * less), half - 1.7, half.y - 2.0)) - 1.7, 3.0) * 0.6);
    let l = abs(ring) - 1.75;
    let up = -(v.y / half.y) * sign(ring + 0.001);
    c = over(c, vec4(lit(ink, 0.2 * up + 0.06), 1.0), edge(l));
    // The sleeve goes from one end to the other, and turns on its thread.
    let w = 8.6 + 1.2 * s.p.z + 0.5 * s.p.y;
    let x = mix(-half.x + 11.5, half.x - 11.5, on);
    let q = vec2(v.x - x, v.y);
    let tall = half.y + 1.2;
    let d = box(q, vec2(w, tall), 3.4);
    c = over(c, s.ink[3], soft(box(q - vec2(0.0, 1.8), vec2(w, tall), 3.4), 4.0));
    let y = q.y / tall;
    var m = lit(s.ink[2].rgb, 0.3 * exp(-(y + 0.45) * (y + 0.45) * 9.0) - 0.3 * smoothstep(0.0, 1.0, y));
    let turns = (q.x + on * 30.0) / 3.1;
    m = lit(m, -0.22 * (1.0 - smoothstep(0.12, 0.3, abs(fract(turns) - 0.5))) * step(abs(q.x), w - 2.6));
    c = over(c, vec4(m, 1.0), edge(d));
    return over(c, s.ink[4], edge(abs(d + 0.7) - 0.4) * (1.0 - smoothstep(-0.9, 0.2, y)) * 0.7);
}
/// A rope with an oval link on it. p: first, last, where it is, touched. q: upright, a place to rest at.
/// ink: rope, rope ahead, marks, metal, shadow, second strand.
fn cord(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let up = s.q.x > 0.5;
    // Always as if it lay on its side.
    let v = select(at, vec2(size.y - at.y, at.x), up);
    let z = select(size, size.yx, up);
    let y = v.y - z.y * 0.5;
    let x = s.p.z;
    let k = s.p.w;
    var c = vec4(0.0);
    let ends = max(s.p.x - v.x, v.x - s.p.y);
    c = over(c, s.ink[1], edge(max(abs(y) - 1.0, max(ends, x - v.x))));
    // Three strands around each other. They turn as the link is pulled.
    let r = 2.3 + 0.4 * k;
    let on = limb(vec2(v.x, y), vec2(s.p.x, 0.0), vec2(max(x, s.p.x), 0.0), r, r);
    let u = fract((v.x - x) * 0.155 + y / r * 0.36);
    let strand = cos((u - 0.5) * PI);
    var w = mix(s.ink[0].rgb, s.ink[5].rgb, edge((abs(u - 0.5) - 0.13) * 6.0) * 0.55);
    w = lit(w, 0.16 * strand - 0.13 - 0.2 * smoothstep(0.0, 1.0, y / r));
    c = over(c, s.ink[4], 0.5 * soft(limb(vec2(v.x, y - 1.6), vec2(s.p.x, 0.0), vec2(max(x, s.p.x), 0.0), r, r), 3.0));
    c = over(c, vec4(w, s.ink[0].a), edge(on));
    if (s.q.y >= 0.0) {
        c = over(c, s.ink[2], edge(max(abs(v.x - s.q.y) - 0.7, abs(abs(y) - 7.0) - 2.4)));
    }
    let p = vec2(v.x - x, y);
    let tall = min(z.y * 0.5 - 1.4, 11.0) * (1.0 + 0.05 * k);
    let half = vec2(5.4 + 0.7 * k, tall);
    let o = box(p, half, half.x);
    let ring = abs(o + 1.6) - 1.6;
    c = over(c, s.ink[4], soft(abs(box(p - vec2(1.0, 1.8), half, half.x) + 1.6) - 1.6, 3.5));
    let shine = (p.x * 0.7 + p.y * 0.4) / half.x;
    let metal_ = lit(s.ink[3].rgb, 0.34 * exp(-(shine + 0.8) * (shine + 0.8) * 5.0) - 0.26 * smoothstep(0.2, 1.4, shine));
    c = over(c, vec4(metal_, 1.0), edge(ring));
    // Its nut.
    let nut = box(p - vec2(half.x - 1.6, 0.0), vec2(2.7, 3.9), 0.8);
    c = over(c, vec4(lit(s.ink[3].rgb, 0.12 - 0.12 * p.y / 3.9), 1.0), edge(nut));
    c = over(c, vec4(0.0, 0.0, 0.0, 0.3), edge(max(nut + 0.4, abs(abs(p.y) - 1.3) - 0.3)));
    return c;
}
/// Red, white, red, painted on with a wide brush, as on the rocks along a way. The paint runs on over the
/// words when it is touched. p: touched, pressed, room around, how wide the mark is. ink: red, white, light.
fn blaze(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let room = s.p.z;
    let half = size * 0.5 - room;
    let v = at - room - vec2(0.0, half.y);
    let long = 2.0 * half.x;
    let k = s.p.x * s.p.x * (3.0 - 2.0 * s.p.x);
    let tall = half.y * (0.74 + 0.2 * k) - s.p.y;
    var c = vec4(0.0);
    for (var i = 0; i < 3; i++) {
        let f = f32(i) - 1.0;
        let third = tall * 2.0 / 3.0;
        // Every stroke ends at another place, and its bristles do as well.
        let bristle = noise(v.y * 1.4, 7.0 + f) * 9.0 * (0.35 + k);
        let far = mix(s.p.w, long + 1.0, clamp(k * 1.25 - 0.12 * abs(f), 0.0, 1.0)) - bristle * (1.0 - 0.6 * k);
        // On its way the white stroke is covered by both of the red ones.
        let wide = third * 0.5 * select(1.0 + 0.55 * k, 1.0 - k, i == 1);
        let y = v.y - f * third * mix(1.0, 0.94, k);
        let rough = 0.7 * (noise(v.x * 0.16, 3.0 + f) - 0.5);
        let d = max(abs(y + rough) - wide - 0.25, max(-v.x + 1.6 * noise(v.y * 0.8, 1.0 + f), v.x - far));
        let dry = 0.12 * (noise(v.y * 2.2, 4.0) - 0.5) * smoothstep(0.3, 1.0, v.x / max(far, 1.0));
        let ink = select(s.ink[0], s.ink[1], i == 1);
        if (wide > 0.3) { c = over(c, vec4(lit(ink.rgb, dry), ink.a), edge(d)); }
    }
    return c;
}
/// A bar of a chart: a mountain with snow on it. p: seed. ink: rock, its side in the shade, snow.
fn tops(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let u = at.x / size.x;
    let peak = 0.44 + 0.14 * (hash(vec2(s.p.x, 3.0)) - 0.5);
    let side = select((1.0 - u) / (1.0 - peak), u / peak, u < peak);
    // A little bent, and rough where there is room.
    let rough = (crags(at.x * 0.11 + s.p.x * 9.0, 3) - 0.5) * min(size.x * 0.13, 7.0) * smoothstep(0.0, 0.3, 1.0 - side);
    let line = size.y * (1.0 - pow(clamp(side, 0.0, 1.0), 1.18)) - rough;
    let g = size.y / (size.x * 0.5);
    let d = (line - at.y) / sqrt(1.0 + g * g);
    let ridge_ = (peak + 0.05 * sin(at.y * 0.14 + s.p.x * 5.0) + 0.1 * at.y / max(size.y, 1.0)) * size.x;
    var w = mix(s.ink[0].rgb, s.ink[1].rgb, edge(ridge_ - at.x));
    let deep = at.y - min(size.y * 0.32, size.x * 0.5) + 3.4 * (abs(fract(at.x / 7.0 + s.p.x) - 0.5) * 4.0 - 1.0);
    let shade = mix(s.ink[2].rgb, s.ink[1].rgb, 0.3 * edge(ridge_ - at.x));
    w = mix(w, shade, edge(deep) * s.ink[2].a);
    return vec4(w, s.ink[0].a * edge(d));
}
/// A flag that is planted over the page that is open. p: room around, how far it is up, seconds. ink: flag,
/// pole, snow at its foot.
fn pennant(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let room = s.p.x;
    let b = size - 2.0 * room;
    let k = s.p.y;
    if (k < 0.01) { return vec4(0.0); }
    let v = at - vec2(room + b.x * 0.22, room + b.y);
    let tall = b.y * clamp(k, 0.0, 1.1);
    var c = vec4(0.0);
    c = over(c, s.ink[1], edge(max(abs(v.x) - 0.95, max(-v.y - tall, v.y - 1.0))));
    let out = b.x * 0.92 * smoothstep(0.35, 1.0, k);
    let u = clamp(v.x / max(out, 1.0), 0.0, 1.0);
    let y = v.y + tall - 1.0 - 1.5 * sin(u * 5.0 - s.p.z * 7.0) * u;
    let high = b.y * 0.52;
    let d = max(max(-y, y - high * (1.0 - 0.0 * u)), max(0.9 - v.x, v.x - out + 4.2 * (1.0 - abs(y / high - 0.5) * 2.0)));
    c = over(c, vec4(lit(s.ink[0].rgb, 0.12 * cos(u * 5.0 - s.p.z * 7.0) * u), s.ink[0].a), edge(d) * step(0.4, k));
    return over(c, s.ink[2], edge(max(length(v * vec2(0.55, 1.0) - vec2(0.0, 1.4)) - 3.0, v.y - 1.6)) * smoothstep(0.0, 0.3, k));
}
/// A ridge under words. p: how much of it is there, which one, how high it is. ink: line, what is below it.
fn crest(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let e = 1.0;
    let seed = s.p.y * 37.0;
    let k = s.p.z;
    let a = size.y - 3.0 - k * crags((at.x - e) * 0.011 + seed, 5) * (0.5 + 0.5 * sin(at.x / size.x * 5.0 + seed));
    let b = size.y - 3.0 - k * crags((at.x + e) * 0.011 + seed, 5) * (0.5 + 0.5 * sin(at.x / size.x * 5.0 + seed));
    let y = (a + b) * 0.5;
    let g = (b - a) / (2.0 * e);
    let there = edge(at.x - size.x * s.p.x);
    var c = vec4(s.ink[1].rgb, s.ink[1].a * edge(y - at.y) * (1.0 - smoothstep(0.0, k + 4.0, at.y - y)));
    c = over(c, s.ink[0], edge(abs(at.y - y) / sqrt(1.0 + g * g) - 0.8));
    c.a *= there;
    return c;
}

// --- What happens ----------------------------------------------------------------------------------

/// A tap: a handful of snow is thrown up. p: seconds, , x, y. ink: colour of the interface, loud, line.
fn tapped(at: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let v = at - s.p.zw;
    let k = clamp(t / 0.75, 0.0, 1.0);
    var c = vec4(0.0);
    // The dent it leaves.
    let r = 4.0 + 15.0 * eased(k * 1.4);
    c = over(c, s.ink[0], edge(abs(length(v * vec2(1.0, 1.5)) - r) - 0.9 * (1.0 - k)) * (1.0 - k) * 0.7);
    for (var i = 0; i < 11; i++) {
        let f = f32(i);
        let a = -PI * (0.08 + 0.84 * (f + 0.5 * hash(vec2(f, 1.0))) / 11.0);
        let go = 46.0 + 58.0 * hash(vec2(f, 2.0));
        let p = vec2(cos(a), sin(a)) * go * t + vec2(0.0, 150.0 * t * t);
        let d = length(v - p) - (1.1 + 1.7 * hash(vec2(f, 3.0))) * (1.0 - k);
        c = over(c, select(s.ink[0], s.ink[2], i % 3 == 0), edge(d) * (1.0 - k * k));
    }
    return c;
}
/// The heart is filled like a mountain in the evening light, from its top down, and snow flies up. p:
/// seconds, , how large, on. ink: full, line.
fn hearted(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let u = s.p.z / 24.0;
    let v = at - size * 0.5;
    let line = edge(abs(heart(v, u)) - 0.75 * u);
    let zig = (abs(fract(v.x / u / 5.0 + 0.3) - 0.5) * 4.0 - 1.0) * 1.5 * u;
    if (s.p.w < 0.5) {
        // It melts off downwards.
        let k = clamp(t / 0.6, 0.0, 1.0);
        let level = (-9.5 + 20.0 * eased(k)) * u + zig * (1.0 - k);
        let c = vec4(s.ink[1].rgb, s.ink[1].a * line);
        return over(c, s.ink[0], edge(max(body(v, u, 1.0), level - v.y)) * (1.0 - 0.4 * k));
    }
    let k = clamp(t / 0.4, 0.0, 1.0);
    let beat = 1.0 + 0.2 * sin(clamp((t - 0.26) / 0.36, 0.0, 1.0) * PI);
    var c = vec4(s.ink[1].rgb, s.ink[1].a * line * (1.0 - k));
    let level = (-9.5 + 20.5 * eased(k)) * u + zig * (1.0 - k);
    c = over(c, s.ink[0], edge(max(body(v, u, beat), v.y - level)));
    for (var i = 0; i < 9; i++) {
        let f = f32(i);
        let g = clamp((t - 0.24 - 0.05 * hash(vec2(f, 4.0))) / 0.7, 0.0, 1.0);
        if (g <= 0.0 || g >= 1.0) { continue; }
        let a = f / 9.0 * 2.0 * PI + 0.5;
        let p = vec2(cos(a), sin(a)) * (8.0 + 7.5 * eased(g)) * u + vec2(0.0, 5.0 * g * g) * u;
        c = over(c, s.ink[0], edge(length(v - p) - (1.5 * hash(vec2(f, 5.0)) + 0.5) * (1.0 - g) * u));
    }
    return c;
}
/// Another page comes out of the mist. p: how far. ink: the page, light, shadow.
fn open(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let g = at / max(size.y, 1.0);
    let a = mist(vec2(g.x * 2.1 + t * 0.55, g.y * 4.2), 4);
    let b = mist(vec2(g.x * 4.6 + t * 1.3 + 9.0, g.y * 8.0 - t * 0.3), 3);
    let h = 0.66 * a + 0.34 * b;
    // It is blown away from the left.
    let u = 1.72 * t - 0.5 * at.x / size.x + 0.04;
    let there = 1.0 - smoothstep(u - 0.24, u + 0.16, 1.0 - h);
    let k = clamp(1.0 - there, 0.0, 1.0) * step(t, 0.999);
    // Thick parts of it are bright, and at night only a little.
    let page = s.ink[0].rgb;
    let day = dot(page, vec3(0.3, 0.6, 0.1));
    let thick = smoothstep(0.3, 0.72, h);
    let w = mix(page * mix(vec3(1.0), vec3(0.9, 0.94, 0.985), 1.0 - thick), vec3(1.0), thick * mix(0.055, 0.75, smoothstep(0.3, 0.7, day)));
    return vec4(w, s.ink[0].a * k * (1.0 - smoothstep(0.82, 1.0, t)));
}
/// Another song: the wind takes snow across the window. p: seconds, how strong. ink: snow, far snow.
fn gust(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let u = clamp(t / 1.5, 0.0, 1.0);
    let z = size.y / 960.0;
    let g = at / z;
    let x = at.x / size.x;
    // The front of it runs through from the left, and it gets calm behind.
    let front = 1.9 * eased(u * 0.8);
    let here = smoothstep(front, front - 0.35, x + 0.0) * (1.0 - smoothstep(0.35, 1.0, u + 0.25 * (1.0 - x)));
    var c = vec4(0.0);
    if (here < 0.004) { return c; }
    let bend = 34.0 * sin(g.x * 0.004 - t * 2.0);
    let veil = mist(vec2(g.x * 0.0052 - t * 2.6, (g.y + bend) * 0.02), 4);
    c = over(c, s.ink[1], smoothstep(0.42, 0.85, veil) * here);
    for (var i = 0; i < 3; i++) {
        let f = f32(i);
        let p = vec2(g.x - t * (900.0 + 420.0 * f), g.y + bend - 26.0 * f) / vec2(118.0 + 30.0 * f, 27.0 + 9.0 * f);
        let cell = floor(p);
        let h = hash(cell + 13.0 * f);
        if (h > 0.55) { continue; }
        let q = (p - cell - vec2(0.5, 0.2 + 0.6 * hash(cell + 3.0))) * vec2(118.0 + 30.0 * f, 27.0 + 9.0 * f);
        let d = length(q * vec2(0.17, 1.0)) - 1.0 - 1.4 * h;
        c = over(c, s.ink[0], (1.0 - smoothstep(-0.8, 1.2, d)) * here);
    }
    c.a *= s.p.y;
    return c;
}

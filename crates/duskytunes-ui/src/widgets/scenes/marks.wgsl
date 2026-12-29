// The small pictures of the later interfaces, for the settings. p.x: which interface.

const ROUNDS_ITSELF = -1;

fn draw(kind: i32, at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    switch i32(s.p.x) {
        case 9: { return cosmos(at, size); }
        case 10: { return scrapbook(at, size); }
        case 11: { return deco(at, size); }
        case 12: { return desktop(at, size); }
        case 13: { return cinema(at, size); }
        case 14: { return chrono(at, size); }
        case 15: { return prix(at, size); }
        case 16: { return cards(at, size); }
        case 17: { return blueprint(at, size); }
        case 18: { return dither(at, size); }
        case 19: { return mercury(at, size); }
        case 20: { return gallery(at, size); }
        case 21: { return pool(at, size); }
        case 22: { return departures(at, size); }
        case 23: { return piano(at, size); }
        case 24: { return summit(at, size); }
        default: { return metro(at, size); }
    }
}

/// A record player on squared paper, with a measure. ink: paper, line, pencil.
fn blueprint(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let u = size.y / 100.0;
    let v = (at - size * 0.5) / u - vec2(0.0, -5.0);
    let g = abs(fract(v / 8.0 + 0.5) - 0.5) * 8.0;
    var c = over(s.ink[0], s.ink[1], edge(min(g.x, g.y) * u - 0.5) * 0.17);
    let m = v - vec2(-8.0, 0.0);
    let r = length(m);
    var d = abs(box(v, vec2(39.0, 27.0), 3.0)) - 0.55;
    d = min(d, min(abs(r - 21.5), min(abs(r - 7.0), abs(r - 1.3))) - 0.55);
    d = min(d, abs(length(v - vec2(27.0, -16.0)) - 4.2) - 0.5);
    d = min(d, min(reach(v, vec2(27.0, -16.0), vec2(27.0, 6.0)), reach(v, vec2(27.0, 6.0), vec2(13.0, 13.0))) - 0.8);
    c = over(c, s.ink[1], edge(d * u));
    c = over(c, s.ink[1], edge((min(abs(r - 17.6), min(abs(r - 14.0), abs(r - 10.6))) - 0.25) * u) * 0.65);
    let axis = max(min(abs(m.x), abs(m.y)) - 0.25, r - 25.0);
    c = over(c, s.ink[1], edge(axis * u) * 0.5);
    // How wide it is.
    let p = vec2(abs(v.x), v.y - 38.0);
    let tip = 39.0 - p.x;
    let head = max(max(-tip, tip - 6.0), abs(p.y) - tip * 0.32);
    let ends = max(abs(p.x - 39.0) - 0.4, abs(p.y) - 4.0);
    d = min(min(max(abs(p.y) - 0.5, p.x - 39.0), head), ends);
    return over(c, s.ink[2], edge(d * u));
}

/// How far down the ridge of the small mountain is.
fn ridge_of(x: f32) -> f32 {
    var p = array<vec2<f32>, 8>(vec2(-90.0, 84.0), vec2(-40.0, 79.0), vec2(-14.0, 68.0), vec2(4.0, 60.0),
        vec2(18.0, 42.0), vec2(28.0, 27.0), vec2(38.0, 47.0), vec2(90.0, 62.0));
    var y = 62.0;
    for (var i = 0; i < 7; i++) {
        if (x <= p[i + 1].x) { y = mix(p[i].y, p[i + 1].y, (x - p[i].x) / (p[i + 1].x - p[i].x)); break; }
    }
    return y - 2.4 * (noise(x * 0.35, 3.0) - 0.5) - 1.4 * (noise(x * 0.9, 5.0) - 0.5);
}
/// A mountain with the song on its ridge. ink: sky, sky at the horizon, snow in the light and in the
/// shade, rope, page, words, helmet.
fn summit(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let u = size.y / 100.0;
    let v = (at - size * vec2(0.5, 0.0)) / u;
    var c = vec4(mix(s.ink[0].rgb, s.ink[1].rgb, smoothstep(0.0, 74.0, v.y)), 1.0);
    // A range behind it, lost in the light.
    let far = 58.0 - 17.0 * noise(v.x * 0.045 + 4.0, 1.0) - 6.0 * noise(v.x * 0.16, 2.0);
    let wash = mix(s.ink[1].rgb, mix(s.ink[2].rgb, s.ink[3].rgb, step(0.5, noise(v.x * 0.3 + v.y * 0.1, 7.0)) * 0.5), 0.55);
    c = over(c, vec4(wash, 1.0), edge((far - v.y) * u));
    let y = ridge_of(v.x);
    let d = v.y - y;
    // Its faces lean away from the ridge to both sides.
    let face_ = noise((v.x - d * 0.35) * 0.16, 9.0) + 0.45 * noise((v.x - d * 0.2) * 0.5, 11.0);
    let lit_ = smoothstep(0.5, 0.86, face_ + 0.16 * step(v.x, 28.0 + d * 0.2));
    let snow = mix(mix(s.ink[3].rgb, s.ink[2].rgb, lit_), s.ink[5].rgb, smoothstep(76.0, 97.0, v.y));
    c = over(c, vec4(snow, 1.0), edge(-d * u));
    // The way, red up to the climber, and dots up to the flag.
    let g = (ridge_of(v.x + 0.6) - ridge_of(v.x - 0.6)) / 1.2;
    let away = abs(d + 0.6) / sqrt(1.0 + g * g);
    c = over(c, s.ink[4], edge(max(away - 1.0, v.x + 6.0) * u));
    let run = fract((v.x - y) / 5.0) - 0.5;
    c = over(c, s.ink[6], edge(max(max(length(vec2(run * 5.0 * sqrt(1.0 + g * g) / (1.0 + abs(g)), away)) - 0.65, v.x - 27.0), -5.0 - v.x) * u));
    c = over(c, s.ink[6], edge(box(v - vec2(28.0, 20.0), vec2(0.55, 8.0), 0.0) * u));
    c = over(c, s.ink[4], edge(four(v, vec2(28.4, 12.0), vec2(37.0, 13.4), vec2(36.0, 19.0), vec2(28.4, 18.6)) * u));
    let m = v - vec2(-6.0, ridge_of(-6.0));
    c = over(c, s.ink[6], edge((min(reach(m, vec2(-1.4, 0.0), vec2(0.0, -4.4)), reach(m, vec2(1.6, -0.4), vec2(0.0, -4.4))) - 0.7) * u));
    c = over(c, s.ink[4], edge((reach(m, vec2(0.0, -5.0), vec2(1.0, -7.6)) - 1.3) * u));
    c = over(c, s.ink[7], edge((length(m - vec2(1.6, -10.4)) - 1.35) * u));
    // The name of the song in the sky.
    c = over(c, s.ink[6], edge(box(v - vec2(-35.0, 21.0), vec2(20.0, 3.4), 0.6) * u));
    c = over(c, s.ink[6], edge(box(v - vec2(-42.0, 31.5), vec2(13.0, 3.4), 0.6) * u));
    return over(c, vec4(s.ink[6].rgb, 0.7), edge(box(v - vec2(-46.0, 40.0), vec2(9.0, 1.1), 0.6) * u));
}

/// The music stand over the keys of a grand. ink: lacquer, light, wood, brass, felt, white key, black key,
/// words.
fn piano(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let u = size.y / 100.0;
    let v = (at - size * vec2(0.5, 0.0)) / u;
    let band_ = v.y - 26.0 - 9.0 * sin(v.x * 0.045 + 0.6);
    let shine = exp(-band_ * band_ / 40.0) + 0.3 * clamp(band_ / 40.0, 0.0, 1.0);
    let dark = 1.0 - step(0.5, dot(s.ink[0].rgb, vec3(0.33)));
    var c = vec4(mix(s.ink[0].rgb, s.ink[1].rgb, shine * mix(0.7, 0.16, dark)), 1.0);
    // Two covers on the ledge.
    let one = box(v - vec2(13.0, 32.0), vec2(16.0, 16.0), 0.8);
    let two = box(v - vec2(39.0, 38.5), vec2(8.0, 9.5), 0.8);
    c = over(c, vec4(mix(s.ink[4].rgb, s.ink[1].rgb, 0.12 + 0.1 * (v.y - 16.0) / 32.0), 1.0), edge(one * u));
    c = over(c, s.ink[3], edge((abs(length(v - vec2(13.0, 32.0)) - 7.5) - 2.2) * u));
    c = over(c, vec4(mix(s.ink[7].rgb, s.ink[0].rgb, 0.45), 1.0), edge(two * u));
    c = over(c, vec4(mix(s.ink[2].rgb, vec3(1.0 - dark * 0.0), 0.12 * dark), 1.0), edge(box(v - vec2(23.0, 49.4), vec2(29.0, 1.4), 0.6) * u));
    // The name of the song.
    c = over(c, s.ink[3], edge(box(v - vec2(-43.0, 25.0), vec2(6.0, 1.1), 1.0) * u));
    c = over(c, s.ink[7], edge(box(v - vec2(-31.5, 33.0), vec2(17.5, 2.8), 1.0) * u));
    c = over(c, s.ink[7], edge(box(v - vec2(-38.0, 42.0), vec2(11.0, 2.8), 1.0) * u));
    // The line over the felt, and the keys below.
    c = over(c, vec4(s.ink[7].rgb, 0.25), edge(max(abs(v.y - 63.5) - 0.5, abs(v.x) - 48.0) * u));
    c = over(c, s.ink[3], edge(max(abs(v.y - 63.5) - 0.8, max(-48.0 - v.x, v.x - 6.0)) * u));
    c = over(c, s.ink[3], edge((length(v - vec2(6.0, 63.5)) - 2.5) * u));
    c = over(c, s.ink[4], edge((67.5 - v.y) * u));
    if (v.y > 70.5) {
        let g = 7.4;
        let i = floor(v.x / g);
        let f = v.x - i * g;
        let down = step(0.72, hash(vec2(i, 4.0)));
        c = vec4(mix(s.ink[5].rgb, s.ink[3].rgb, down * smoothstep(70.0, 100.0, v.y) * 0.95), 1.0);
        c = over(c, s.ink[6], edge((min(f, g - f) - 0.3) * u));
        for (var j = 0; j < 2; j++) {
            let n = i32(i) + j + 700;
            if (n % 7 != 1 && n % 7 != 4) {
                c = over(c, s.ink[6], edge(box(v - vec2((i + f32(j)) * g, 78.0), vec2(2.3, 9.6), 0.8) * u));
            }
        }
        c = over(c, vec4(0.0, 0.0, 0.0, 1.0), 0.35 * (1.0 - smoothstep(70.5, 74.0, v.y)));
    }
    return c;
}

/// A board under its sign, and a plane below it. ink: wall, sign, board, letters, asphalt, line, plane,
/// what is on the sign.
fn departures(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let u = size.y / 100.0;
    let v = (at - size * vec2(0.5, 0.0)) / u;
    var c = s.ink[0];
    c = over(c, s.ink[1], edge((v.y - 15.0) * u));
    c = over(c, s.ink[7], edge(box(v - vec2(-34.0, 7.5), vec2(13.0, 1.7), 0.6) * u));
    let b = box(v - vec2(0.0, 42.0), vec2(50.0, 20.0), 3.0);
    c = over(c, vec4(0.0, 0.0, 0.0, 1.0), clamp(1.0 - (b + 1.0) / 4.0, 0.0, 1.0) * 0.24);
    c = over(c, vec4(mix(s.ink[2].rgb, vec3(0.0), 0.5), 1.0), edge(b * u));
    // Two rows of flaps with something on most of them.
    let cell = vec2(9.0, 14.6);
    let q = v - vec2(-45.0, 27.4);
    let i = floor(q / cell);
    if (i.x >= 0.0 && i.x < 10.0 && i.y >= 0.0 && i.y < 2.0) {
        let p = q - (i + 0.5) * cell;
        let flap = box(p, vec2(4.0, 6.7), 0.7);
        c = over(c, vec4(mix(s.ink[2].rgb, vec3(1.0), select(0.07, 0.15, p.y < 0.0)), 1.0), edge(flap * u));
        let some = hash(i + vec2(3.0, 8.0));
        let ink = select(s.ink[3], s.ink[1], i.y > 0.5 && i.x > 5.5);
        if (some > 0.2) {
            var d = abs(box(p, vec2(2.0, 3.6), 1.2)) - 0.75;
            if (some > 0.5) { d = min(reach(p, vec2(-1.8, 3.8), vec2(-1.8, -3.8)), min(reach(p, vec2(-1.8, -3.8), vec2(1.8, -3.8)), reach(p, vec2(-1.8, 0.0), vec2(1.4, 0.0)))) - 0.75; }
            if (some > 0.75) { d = min(reach(p, vec2(0.0, -3.8), vec2(0.0, 3.8)), reach(p, vec2(-2.0, -3.8), vec2(2.0, -3.8))) - 0.75; }
            c = over(c, ink, edge(d * u));
        }
        c = over(c, vec4(0.03, 0.03, 0.03, 1.0), edge(max(abs(p.y) - 0.3, flap) * u));
    }
    c = over(c, s.ink[4], edge((74.0 - v.y) * u));
    c = over(c, s.ink[5], edge((abs(v.y - 74.8) - 0.8) * u));
    // The line, and the plane at its end.
    c = over(c, s.ink[1], edge(max(abs(v.y - 87.5) - 0.9, v.x + 2.0) * u));
    c = over(c, s.ink[5], edge(max(max(abs(v.y - 87.5) - 0.8, abs(fract(v.x / 14.0) - 0.5) * 14.0 - 4.0), 22.0 - v.x) * u) * 0.7);
    let p = vec2(v.x - 7.0, abs(v.y - 87.5)) / 0.2;
    var d = min(reach(p, vec2(-44.0, 0.0), vec2(42.0, 0.0)) - 5.6, four(p, vec2(-11.0, 2.0), vec2(15.0, 2.0), vec2(-12.0, 45.0), vec2(-20.0, 45.0)));
    d = min(d, four(p, vec2(-44.0, 1.0), vec2(-31.0, 1.0), vec2(-45.0, 18.0), vec2(-50.0, 18.0)));
    return over(c, s.ink[6], edge(d * 0.2 * u));
}

/// The corner of a pool. ink: water, light, edge, stone, red, white, skin, line.
fn pool(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let u = size.y / 100.0;
    let v = (at - size * vec2(0.5, 0.0)) / u;
    let w = v + vec2(sin(v.y * 0.16), sin(v.x * 0.13)) * 1.6;
    let g = 0.5 - abs(fract(w / 17.0) - 0.5);
    var c = over(s.ink[0], s.ink[1], edge((min(g.x, g.y) * 17.0 - 0.5) * u) * 0.24);
    let net = sin(w.x * 0.21 + 1.9 * sin(w.y * 0.11)) + sin(w.y * 0.24 + 1.7 * sin(w.x * 0.13 + 1.0));
    c = over(c, s.ink[1], (1.0 - smoothstep(0.0, 0.24, abs(net))) * 0.5);
    // Somebody swims, seen from above.
    let p = turn(v - vec2(8.0, 30.0), -0.06);
    let low = p - vec2(4.0, 9.0);
    c = over(c, vec4(0.0, 0.0, 0.0, 1.0), edge((reach(low, vec2(-28.0, 0.0), vec2(9.0, 0.0)) - 4.0) * u) * 0.16);
    var d = min(reach(p, vec2(-12.0, -2.4), vec2(-34.0, -3.4)) - 1.9, reach(p, vec2(-12.0, 2.4), vec2(-34.0, 2.6)) - 1.9);
    d = min(d, reach(p, vec2(-12.0, 0.0), vec2(5.0, 0.0)) - 5.2);
    d = min(d, min(reach(p, vec2(5.0, -4.0), vec2(15.0, -10.0)), reach(p, vec2(15.0, -10.0), vec2(26.0, -9.0))) - 1.8);
    d = min(d, min(reach(p, vec2(3.0, 4.0), vec2(-3.0, 11.0)), reach(p, vec2(-3.0, 11.0), vec2(-13.0, 11.0))) - 1.8);
    c = over(c, s.ink[6], edge(d * u));
    c = over(c, s.ink[7], edge(max(d, abs(p.x + 11.0) - 4.6) * u));
    c = over(c, s.ink[4], edge((length((p - vec2(11.0, 0.0)) / vec2(1.15, 1.0)) - 4.6) * u));
    // The rope, and the stone below it.
    let i = floor(v.x / 6.4);
    let m = vec2(v.x - (i + 0.5) * 6.4, v.y - 56.0 - sin(v.x * 0.07) * 1.2);
    let k = i - 4.0 * floor(i * 0.25);
    c = over(c, vec4(0.0, 0.0, 0.0, 1.0), edge((abs(m.y - 6.0) - 1.4) * u) * 0.14);
    c = over(c, select(s.ink[5], s.ink[4], k < 2.0), edge(box(m, vec2(2.9, 2.6), 2.0) * u));
    c = over(c, s.ink[3], edge((72.0 - v.y) * u));
    c = over(c, vec4(0.0, 0.0, 0.0, 1.0), edge((abs(fract(v.x / 34.0) - 0.5) * 34.0 - 0.45) * u) * step(80.0, v.y) * 0.16);
    return over(c, s.ink[2], edge(max(72.0 - v.y, v.y - 79.0) * u));
}

/// A picture on a wall, and somebody who looks at it. ink: wall, coat, scarf, floor, board, frame,
/// paper, light.
fn gallery(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let u = size.y / 100.0;
    let v = (at - size * vec2(0.5, 0.0)) / u;
    let light = exp(-pow((v.x - 6.0) / (17.0 + v.y * 0.36), 2.0)) * (1.0 - v.y / 120.0);
    var c = over(s.ink[0], s.ink[7], light * 0.42);
    c = over(c, s.ink[4], edge((77.0 - v.y) * u));
    c = over(c, vec4(s.ink[3].rgb * (0.8 + 0.2 * smoothstep(82.0, 100.0, v.y)), 1.0), edge((81.0 - v.y) * u));
    let p = v - vec2(6.0, 38.0);
    let d = box(p, vec2(25.0, 23.0), 0.4);
    let under = 1.0 - clamp(box(p - vec2(0.0, 4.0), vec2(24.0, 23.0), 1.0) / 8.0, 0.0, 1.0);
    c = over(c, vec4(0.0, 0.0, 0.0, 1.0), under * under * 0.3);
    c = over(c, s.ink[5], edge(d * u));
    c = over(c, s.ink[6], edge((d + 2.4) * u));
    // An abstract one: a sun over two fields.
    let i = d + 6.4;
    let inside = edge(i * u);
    c = over(c, mix(s.ink[0], s.ink[2], 0.22), inside);
    c = over(c, s.ink[2], inside * edge((length(p - vec2(6.0, -4.0)) - 7.0) * u));
    c = over(c, s.ink[1], inside * edge((5.0 + 2.0 * sin(p.x * 0.16 + 1.0) - p.y) * u));
    // The visitor.
    let m = (v - vec2(-34.0, 91.0)) / 0.44;
    var b = reach(m, vec2(0.0, -47.0), vec2(8.0, -3.0)) - 3.6;
    b = min(b, reach(m, vec2(0.0, -47.0), vec2(-8.0, -3.0)) - 3.6);
    b = min(b, four(m, vec2(-6.4, -80.0), vec2(6.6, -80.0), vec2(11.0, -31.0), vec2(-10.5, -31.0)) - 1.6);
    b = min(b, length((m - vec2(1.8, -94.0)) * vec2(1.1, 0.94)) - 6.4);
    c = over(c, s.ink[1], edge(b * 0.44 * u));
    let w = min(reach(m, vec2(-4.4, -83.4), vec2(5.4, -82.2)) - 3.0, reach(m, vec2(-4.6, -82.6), vec2(-13.0, -72.0)) - 2.4);
    return over(c, s.ink[2], edge(w * 0.44 * u));
}

fn melt(a: f32, b: f32, k: f32) -> f32 {
    let h = max(k - abs(a - b), 0.0) / k;
    return min(a, b) - h * h * k * 0.25;
}
fn mercury_d(v: vec2<f32>) -> f32 {
    let a = atan2(v.y, v.x);
    let w = 0.5 + 0.5 * (0.55 * sin(a + 1.1) + 0.45 * sin(a * 2.0 - 0.7));
    let th = 3.6 + 5.4 * w * w;
    var d = abs(length(v) - 22.0 - th * 0.4) - th;
    d = melt(d, length(v - vec2(38.0, 20.0)) - 5.0, 9.0);
    d = melt(d, length(v - vec2(-42.0, -16.0)) - 4.0, 9.0);
    return min(d, length(v - vec2(47.0, -20.0)) - 3.0);
}
/// A ring of liquid metal. ink: paper, its dark and its bright side.
fn mercury(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let u = size.y / 100.0;
    let v = (at - size * 0.5) / u;
    let d = mercury_d(v);
    let shade = 1.0 - clamp(mercury_d(v - vec2(1.5, 6.0)) / 9.0, 0.0, 1.0);
    let c = over(s.ink[0], vec4(0.0, 0.0, 0.0, 1.0), shade * shade * 0.18);
    let g = vec2(mercury_d(v + vec2(0.3, 0.0)) - d, mercury_d(v + vec2(0.0, 0.3)) - d);
    let n = g / max(length(g), 0.001) * clamp(1.0 + d / 5.0, 0.0, 1.0);
    let nz = sqrt(max(1.0 - dot(n, n), 0.0));
    let q = 2.0 * nz * n.y + 0.44 * nz * n.x + 0.1 * sin(v.x * 0.12 + 1.0);
    var m = 1.0 - smoothstep(-0.06, 0.06, q) * 0.9;
    m += 0.85 * smoothstep(0.16, 0.6, q);
    m += pow(max(dot(vec3(n, nz), vec3(-0.42, -0.62, 0.66)), 0.0), 30.0);
    return over(c, mix(s.ink[1], s.ink[2], clamp(m, 0.0, 1.0)), edge(d * u));
}

/// A lit ball over a floor, in dots. ink: paper, dots, the light.
fn dither(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let u = size.y / 100.0;
    let cell = max(round(2.0 * s.a.y), 1.0) / s.a.y;
    let i = floor(at / cell);
    let v = ((i + 0.5) * cell - size * 0.5) / u;
    let x = u32(i32(i.x) & 7);
    let y = u32(i32(i.y) & 7);
    let a = x ^ y;
    let n = ((a & 1u) << 5u) | ((y & 1u) << 4u) | ((a & 2u) << 2u) | ((y & 2u) << 1u) | ((a & 4u) >> 1u) | ((y & 4u) >> 2u);
    let o = (f32(n) + 0.5) / 64.0;
    let m = v - vec2(0.0, -6.0);
    let r = length(m) / 29.0;
    // Which side of the paper is the bright one.
    let day = f32(dot(s.ink[0].rgb, vec3(0.33)) > 0.4);
    var much = 0.34 * smoothstep(20.0, 50.0, v.y);
    let shadow = length(vec2(v.x + 12.0, (v.y - 26.0) * 3.4)) / 40.0;
    much *= smoothstep(0.55, 1.05, shadow);
    if (r < 1.0) {
        let b = dot(vec3(m / 29.0, sqrt(max(1.0 - r * r, 0.0))), normalize(vec3(0.5, -0.62, 0.6)));
        much = 0.04 + 1.05 * max(b, 0.0);
        much = mix(much, 1.06 - much, day);
    }
    let c = select(s.ink[1], s.ink[2], r < 1.0);
    return over(s.ink[0], c, f32(much > o));
}

/// Four cards in a hand. ink: paper, black, red, the back and its lines.
fn cards(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let u = size.y / 100.0;
    let v = (at - size * 0.5) / u;
    let half = vec2(21.0, 29.4);
    var c = vec4(0.0);
    for (var i = 3; i >= 0; i--) {
        let a = (f32(i) * 13.0 - 22.0) / 180.0 * PI;
        let p = turn(v - vec2(0.0, 58.0), a) + vec2(0.0, 58.0);
        let d = box(p, half, 3.2);
        c = over(c, vec4(0.0, 0.0, 0.0, 0.34), 1.0 - smoothstep(-2.0, 5.0, box(p - vec2(0.0, 2.0), half, 3.2)));
        c = over(c, s.ink[0], edge(d * u));
        if (i == 3) {
            c = over(c, s.ink[3], edge((d + 2.4) * u));
            let z = vec2(p.x + p.y, p.x - p.y) / 7.0;
            let net = min(abs(fract(z.x) - 0.5), abs(fract(z.y) - 0.5)) * 4.95 - 0.3;
            c = over(c, s.ink[4], edge(max(net, d + 4.0) * u) * 0.8);
            continue;
        }
        let n = array<i32, 3>(1, 0, 3)[i];
        let ink = select(s.ink[1], s.ink[2], n != 0);
        c = over(c, ink, edge(suit(p, n, 11.0) * u));
        let m = select(p, -p, p.y > 0.0) + half;
        c = over(c, ink, edge(suit(m - vec2(5.2, 6.0), n, 2.8) * u));
    }
    return c;
}

/// A circuit from above. ink: road, driven, lines, kerbs.
fn prix(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    var way = array<vec2<f32>, 14>(
        vec2(-30.0, 32.0), vec2(26.0, 32.0), vec2(56.0, 29.0), vec2(60.0, 12.0), vec2(40.0, 4.0),
        vec2(36.0, -10.0), vec2(56.0, -22.0), vec2(40.0, -34.0), vec2(4.0, -30.0), vec2(-2.0, -8.0),
        vec2(-20.0, -4.0), vec2(-34.0, -26.0), vec2(-58.0, -16.0), vec2(-58.0, 22.0)
    );
    let u = size.y / 100.0;
    let v = (at - size * 0.5) / u;
    let half = 6.2;
    var best = 1.0e6;
    var part = 0.0;
    var fall = 1.0e6;
    var last = (way[13] + 4.0 * way[0] + way[1]) / 6.0;
    for (var i = 0; i < 14; i++) {
        let a = way[(i + 13) % 14];
        let b = way[i];
        let c = way[(i + 1) % 14];
        let d = way[(i + 2) % 14];
        for (var j = 1; j <= 5; j++) {
            let t = f32(j) / 5.0;
            let s1 = 1.0 - t;
            let to = (a * s1 * s1 * s1 + b * (3.0 * t * t * t - 6.0 * t * t + 4.0)
                + c * (-3.0 * t * t * t + 3.0 * t * t + 3.0 * t + 1.0) + d * t * t * t) / 6.0;
            let r = reach(v, last, to);
            if (r < best) { best = r; part = (f32(i) + t) / 14.0; }
            fall = min(fall, reach(v - vec2(0.0, 2.6), last, to));
            last = to;
        }
    }
    var c = vec4(0.0, 0.0, 0.0, 0.3 * (1.0 - smoothstep(half - 1.0, half + 5.0, fall)));
    c = over(c, s.ink[2], edge((best - half - 1.1) * u));
    c = over(c, select(s.ink[0], s.ink[1], part < 0.46), edge((best - half) * u));
    let q = (v - vec2(-10.0, 32.0)) / 3.1;
    let dark = (i32(floor(q.x)) + i32(floor(q.y + 20.0))) % 2 == 0;
    let line = max(abs(q.x) - 1.0, 0.0) * 3.1;
    if (line <= 0.0 && v.y > 20.0) {
        c = over(c, select(vec4(1.0), vec4(0.07, 0.07, 0.08, 1.0), dark), edge((best - half) * u));
    }
    return c;
}

/// Half of a watch, too large for the picture. ink: dark and bright metal, the dial, the ring, what
/// has been played, the hand.
fn chrono(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let u = size.y / 100.0;
    let v = (at - vec2(size.x * 0.5, size.y * 0.60)) / u;
    let r = length(v);
    let a = fract(atan2(v.x, -v.y) / (2.0 * PI) + 1.0);
    let b = atan2(v.y, v.x);
    let k = clamp(0.5 + 0.30 * cos(4.0 * b + 0.9) + 0.20 * cos(6.0 * b - 1.7), 0.0, 1.0);
    let fall = length(v - vec2(0.0, 3.0)) - 53.0;
    var c = vec4(0.0, 0.0, 0.0, 0.35 * (1.0 - smoothstep(-2.0, 6.0, fall)));
    c = over(c, mix(s.ink[0], s.ink[1], k), edge((r - 53.0) * u));
    c = over(c, s.ink[3], edge((r - 50.0) * u));
    let i = floor(a * 60.0 + 0.5);
    let bold = i % 5.0 == 0.0;
    let side = abs(a * 60.0 - i) / 60.0 * 2.0 * PI * r;
    let mark = max(side - select(0.4, 0.8, bold), abs(r - 45.2) - select(1.7, 2.6, bold));
    c = over(c, select(s.ink[1], s.ink[4], a < 0.38), edge(mark * u));
    c = over(c, mix(s.ink[2], mix(s.ink[2], s.ink[0], 0.28), 1.0 - k), edge((r - 40.0) * u));
    let j = floor(a * 12.0 + 0.5) / 12.0 * 2.0 * PI;
    let p = turn(v, j) + vec2(0.0, 32.0);
    let baton = box(p, vec2(1.2, 4.2), 0.3);
    c = over(c, mix(s.ink[1], s.ink[0], edge(-p.x * u)), edge(baton * u));
    for (var n = 0; n < 2; n++) {
        let to = select(0.38, 0.86, n == 0) * 2.0 * PI;
        let q = turn(v, to);
        let long = select(36.0, 22.0, n == 0);
        let y = -q.y / long;
        let wide = 1.9 * select(mix(0.35, 1.0, clamp((y + 0.16) / 0.78, 0.0, 1.0)), max(1.0 - (y - 0.62) / 0.38, 0.0), y > 0.62);
        c = over(c, s.ink[5], edge(max(abs(q.x) - wide, max(-y - 0.16, y - 1.0) * long) * u));
    }
    return over(c, s.ink[1], edge((r - 2.2) * u));
}

/// A picture as wide as a screen between two black bars, and film below it. ink: the bars, the light
/// of the picture, its far end, a sun, the holes.
fn cinema(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let u = size.y / 100.0;
    let v = at / u;
    let w = size.x / u;
    var c = over(vec4(0.0), s.ink[0], 1.0);
    let q = vec2(v.x - w * 0.5, v.y - 38.0);
    let pic = max(abs(q.x) - w, abs(q.y) - 24.0) * u;
    let sky = mix(s.ink[2], s.ink[1], smoothstep(-24.0, 12.0, q.y));
    c = over(c, sky, edge(pic));
    c = over(c, s.ink[3], edge(max(pic, (length(q - vec2(w * 0.14, 2.0)) - 11.0) * u)));
    // Dunes in front of the evening.
    let a = q.y - 9.0 - 5.0 * sin(q.x * 0.045 + 1.0) - 2.0 * sin(q.x * 0.11);
    let b = q.y - 14.0 - 5.0 * sin(q.x * 0.038 + 4.0);
    c = over(c, mix(s.ink[0], s.ink[2], 0.55), edge(max(pic, -a * u * 0.9)));
    c = over(c, mix(s.ink[0], s.ink[2], 0.2), edge(max(pic, -b * u * 0.9)));
    let g = 9.0;
    let hole = vec2((fract(v.x / g) - 0.5) * g, v.y - 73.0);
    c = over(c, s.ink[4], edge(box(hole, vec2(2.5, 1.7), 0.5) * u));
    let hole2 = vec2(hole.x, v.y - 94.0);
    c = over(c, s.ink[4], edge(box(hole2, vec2(2.5, 1.7), 0.5) * u));
    let n = 22.0;
    let j = floor(v.x / n);
    let f = box(vec2((fract(v.x / n) - 0.5) * n, v.y - 83.5), vec2(n * 0.5 - 1.2, 6.6), 0.8);
    let lit = select(0.0, 1.0, (j + 0.5) * n < w * 0.55);
    return over(c, mix(mix(s.ink[0], s.ink[4], 0.2), mix(s.ink[1], s.ink[2], fract(j * 0.37)), lit), edge(f * u));
}

/// Two windows on a wall. ink: the wall, the grey of a window, its field, the bar on top, dark, light.
fn desktop(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let u = size.y / 100.0;
    var c = over(vec4(0.0), s.ink[0], 1.0);
    let i = floor(at / 4.0);
    if ((i32(i.x) & 3) == ((i32(i.y) & 2)) && (i32(i.y) & 1) == 0) { c = over(c, vec4(1.0), 0.07); }
    var from_ = array<vec2<f32>, 2>(vec2(0.42, 0.13), vec2(0.13, 0.34));
    var big = array<vec2<f32>, 2>(vec2(0.45, 0.5), vec2(0.5, 0.52));
    for (var n = 0; n < 2; n++) {
        let half = floor(big[n] * size * 0.5);
        let p = at - floor(from_[n] * size) - half;
        let a = abs(p) - half;
        let d = max(a.x, a.y);
        if (d > 0.0) { continue; }
        let low = min(half.x - p.x, half.y - p.y) <= min(half.x + p.x, half.y + p.y);
        c = over(c, s.ink[1], 1.0);
        if (d > -2.0) { c = over(c, select(s.ink[5], s.ink[4], low), 1.0); }
        let top = p.y + half.y;
        if (d < -4.0) {
            if (top < 4.0 + 13.0 * u) {
                c = over(c, mix(s.ink[3], vec4(1.0), 0.3 * (p.x / half.x * 0.5 + 0.5)), 1.0);
                if (abs(p.x - half.x + 9.0 * u) < 2.6 * u && abs(top - 4.0 - 6.5 * u) < 2.6 * u) { c = over(c, s.ink[1], 1.0); }
            } else if (top > 7.0 + 13.0 * u) { c = over(c, s.ink[2], 1.0); }
        }
        if (n == 1 && d < -4.0) {
            let b = floor((p.x + half.x - 8.0) / 7.0);
            let tall = (0.25 + 0.75 * hash(vec2(b, 4.0))) * (big[1].y * size.y - 26.0 * u - 8.0);
            let inside = fract((p.x + half.x - 8.0) / 7.0) < 0.72 && half.y - p.y - 8.0 < tall && half.y - p.y > 8.0;
            if (inside && p.x < half.x - 8.0 && b >= 0.0 && fract((half.y - p.y) / 5.0) < 0.7) { c = over(c, s.ink[3], 1.0); }
        }
    }
    return c;
}

/// A polaroid held by tape, and a line of the pen. ink: ink, paper, tape, pen, picture, its light.
fn scrapbook(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let v = at - size * 0.5;
    let u = size.y / 100.0;
    let q = turn(v + vec2(size.x * 0.12, 0.0), -0.09);
    let half = vec2(31.0, 36.0) * u;
    let g = abs(fract(at / 16.0) - 0.5) * 16.0;
    var c = vec4(s.ink[0].rgb, clamp(max(g.x, g.y) - 7.4, 0.0, 1.0) * 0.12);
    let far = clamp(1.0 - box(q - vec2(0.0, 2.5), half - 1.0, 2.0) / 7.0, 0.0, 1.0);
    c = over(c, vec4(0.0, 0.0, 0.0, 1.0), far * far * 0.3);
    c = over(c, s.ink[1], edge(box(q, half, 1.0)));
    let p = q + vec2(0.0, 5.5 * u);
    let pic = box(p, vec2(27.0) * u, 0.0);
    c = over(c, s.ink[4], edge(pic));
    // A hill and a sun are enough for a picture.
    c = over(c, s.ink[5], edge(max(pic, length(p - vec2(9.0, -7.0) * u) - 8.0 * u)));
    c = over(c, vec4(0.0, 0.0, 0.0, 0.3), edge(max(pic, (6.0 - 7.0 * sin(p.x / u * 0.09 + 0.6)) * u - p.y)));
    let t = turn(q + vec2(0.0, 36.0 * u), 0.1);
    c = over(c, s.ink[2], edge(box(t, vec2(14.0, 5.0) * u, 0.0)) * 0.85);
    let w = v - vec2(size.x * 0.27, 0.0);
    let x = clamp(w.x / (13.0 * u), -1.0, 1.0);
    for (var i = 0; i < 3; i++) {
        let y = (f32(i) - 1.0) * 15.0 * u;
        let long = select(1.0, 0.55, i == 2);
        let line = abs(w.y - y - sin(w.x / u * 0.5 + f32(i) * 2.0) * 2.2 * u) * 0.75 - 1.1;
        c = over(c, select(s.ink[0], s.ink[3], i == 1), edge(max(line, max(-w.x - 13.0 * u, w.x + 13.0 * u - 26.0 * u * long))));
    }
    return c;
}

/// Rays behind a frame with stepped corners. ink: the rays, gold, the ground, inside the frame.
fn deco(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let u = size.y / 100.0;
    let v = at - vec2(size.x * 0.5, size.y * 0.86);
    let r = length(v);
    let w = atan2(-v.y, v.x) / PI * 26.0;
    var c = over(vec4(0.0), s.ink[2], 1.0);
    let ray = edge((abs(fract(w) - 0.5) - 0.25) * PI / 26.0 * r) * edge(v.y);
    c = over(c, s.ink[0], ray * (1.0 - 0.75 * smoothstep(0.0, 110.0 * u, r)) * 0.6);
    c = over(c, s.ink[1], edge(max(abs(r - 66.0 * u) - 1.1, v.y)));
    c = over(c, s.ink[1], edge(max(abs(r - 72.0 * u) - 0.5, v.y)));
    let q = abs(at - vec2(size.x * 0.5, size.y * 0.55)) - vec2(25.0, 25.0) * u;
    let d = max(max(q.x, q.y), min(q.x, q.y) + 5.0 * u);
    c = over(c, s.ink[3], edge(d));
    c = over(c, s.ink[1], edge(abs(d) - 1.0));
    c = over(c, s.ink[1], edge(abs(d + 5.0 * u) - 0.45));
    let g = abs(at - vec2(size.x * 0.5, size.y * 0.55));
    return over(c, s.ink[1], edge((g.x * 1.39 + g.y - 11.0 * u) * 0.584));
}

/// ink: gold, stars.
fn cosmos(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let v = at - size * 0.5;
    let d = length(v);
    let r = size.y * 0.42;
    var c = vec4(0.0);
    let i = floor(at / 19.0);
    let h = hash(i + 5.0);
    let w = vec2(hash(i + 11.0), hash(i + 23.0));
    c = over(c, s.ink[1], edge(length((fract(at / 19.0) - 0.1 - w * 0.8) * 19.0) - 0.4 - h * 0.6) * (0.25 + 0.5 * h));
    c = over(c, s.ink[0], edge(abs(d - r) - 0.5) * 0.5);
    c = over(c, s.ink[0], edge(abs(d - r * 0.68) - 0.5) * 0.45);
    let a = atan2(v.x, -v.y);
    if (a > 0.0 && a < 2.4) { c = over(c, s.ink[0], edge(abs(d - r) - 1.4)); }
    c = over(c, s.ink[1], edge(length(v - vec2(sin(2.4), -cos(2.4)) * r) - 3.6));
    c = over(c, s.ink[0], edge(length(v - vec2(-0.86, 0.5) * r * 0.68) - 4.2));
    c = over(c, s.ink[0], edge(d - r * 0.36));
    let q = abs(v);
    let p = vec2(max(q.x, q.y), min(q.x, q.y));
    let m = r * 0.045;
    let n = normalize(vec2(m, r * 0.27 - m));
    return over(c, s.ink[2], edge(dot(p - vec2(r * 0.27, 0.0), n)));
}

/// ink: paper, ink, then the lines.
fn metro(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let g = at - size * 0.5;
    let w = size.x * 0.5 + 10.0;
    var c = vec4(0.0);
    let h = size.y * 0.5 + 10.0;
    var d = min(reach(g, vec2(-w, 22.0), vec2(-34.0, 22.0)), reach(g, vec2(-34.0, 22.0), vec2(6.0, -18.0)));
    d = min(d, reach(g, vec2(6.0, -18.0), vec2(w, -18.0)));
    var e = min(reach(g, vec2(-50.0, -h), vec2(-50.0, -30.0)), reach(g, vec2(-50.0, -30.0), vec2(2.0, 22.0)));
    e = min(e, reach(g, vec2(2.0, 22.0), vec2(w, 22.0)));
    let f = min(reach(g, vec2(48.0, -h), vec2(48.0, h)), 1.0e5);
    c = over(c, s.ink[3], edge(f - 4.5));
    c = over(c, s.ink[4], edge(e - 4.5));
    c = over(c, s.ink[2], edge(d - 4.5));
    var stops = array<vec2<f32>, 4>(vec2(-14.0, 2.0), vec2(48.0, -18.0), vec2(48.0, 22.0), vec2(-62.0, 22.0));
    for (var i = 0; i < 4; i++) {
        let r = length(g - stops[i]);
        c = over(c, s.ink[1], edge(r - 9.5));
        c = over(c, s.ink[0], edge(r - 6.0));
    }
    return c;
}

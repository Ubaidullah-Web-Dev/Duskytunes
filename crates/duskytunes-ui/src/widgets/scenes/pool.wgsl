// Pool: a swimming pool seen from above. Light moves on the tiles below the water, covers float on it
// or lie as towels on the stone beside it, and somebody swims along a lane for as long as the song
// lasts.

const ROUNDS_ITSELF = -1;

fn draw(kind: i32, at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    switch kind {
        case 0: { return tapped(at); }
        case 1: { return hearted(at, size); }
        case 2: { return open(at, size); }
        case 4: { return water(at, size); }
        case 5: { return deck(at, size); }
        case 6: { return raft(at, size); }
        case 7: { return towel(at, size); }
        case 8: { return lane(at, size); }
        case 9: { return buoys(at, size); }
        case 10: { return basin(at, size); }
        case 11: { return lifebuoy(at, size); }
        case 12: { return wash(at, size); }
        case 13: { return paddling(at, size); }
        case 14: { return filled(at, size); }
        case 15: { return plank(at, size); }
        case 16: { return dive(at, size); }
        default: { return around(at, size); }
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
/// Two shapes that grow together where they meet.
fn joined(a: f32, b: f32, k: f32) -> f32 {
    let h = max(k - abs(a - b), 0.0) / k;
    return min(a, b) - h * h * k * 0.25;
}
/// A line that is thicker at one end.
fn limb(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, ra: f32, rb: f32) -> f32 {
    let e = b - a;
    let t = clamp(dot(p - a, e) / max(dot(e, e), 0.0001), 0.0, 1.0);
    return length(p - a - e * t) - mix(ra, rb, t);
}
fn lit(c: vec3<f32>, k: f32) -> vec3<f32> {
    return mix(c, vec3(step(0.0, k)), abs(k));
}

// --- Water -----------------------------------------------------------------------------------------

/// How far the surface moves what lies below it.
fn bent(p: vec2<f32>, t: f32) -> vec2<f32> {
    let x = sin(p.y * 0.021 + t * 0.62 + 1.7 * sin(p.x * 0.0087 - t * 0.27)) * 3.4 + sin(p.y * 0.052 - t * 0.83 + p.x * 0.017) * 1.5;
    let y = sin(p.x * 0.019 - t * 0.55 + 1.9 * sin(p.y * 0.0093 + t * 0.23)) * 3.2 + sin(p.x * 0.047 + t * 0.77 - p.y * 0.015) * 1.5;
    return vec2(x, y);
}
/// The net of light on the ground of a pool.
fn caustic(p: vec2<f32>, time: f32) -> f32 {
    let q = p * 0.0125 - vec2(236.0, 243.0);
    let t = time * 0.42 + 21.0;
    var i = q;
    var c = 1.0;
    for (var n = 1; n < 5; n++) {
        let a = t * (1.0 - 3.5 / f32(n));
        i = q + vec2(cos(a - i.x) + sin(a + i.y), sin(a - i.y) + cos(a + i.x));
        c += 1.0 / length(vec2(q.x * 0.005 / sin(i.x + a), q.y * 0.005 / cos(i.y + a)));
    }
    c = 1.17 - pow(c / 4.0, 1.4);
    let k = c * c;
    return min(k * k * k * k, 1.0);
}
/// p: how large a tile is, and how far the calm part reaches where words are: to the right and down.
/// It is deeper there, and calm.
/// Then how strong the light is. q: where the two dark lines on the ground are (0 none), 1 by night, how
/// deep the shadow of the upper edge is. ink: water, deep water, line, light.
fn water(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let t = s.a.z;
    let tile = s.p.x;
    let night = s.q.z;
    let u = tile / 56.0;
    let o = bent(at / u, t) * u;
    let v = at + o;
    let y = at.y / size.y;
    var c = mix(s.ink[0].rgb, s.ink[1].rgb, 0.16 * (1.0 - y));
    // Lamps in the wall, by night. Their light reaches into the water from below.
    var glow = 1.0;
    if (night > 0.5) {
        let n = max(round(size.x / 460.0), 1.0);
        let w = size.x / n;
        let x = abs(fract(at.x / w) - 0.5) * w;
        let far = length(vec2(x * 0.92, (size.y - at.y) * 0.62)) / max(min(size.y * 0.75, 330.0), 90.0);
        glow = exp(-far * far * 1.1);
        glow = 0.16 + 0.84 * glow;
        c = mix(s.ink[1].rgb, s.ink[0].rgb, glow);
    }
    let g = 0.5 - abs(fract(v / tile) - 0.5);
    let joint = edge(min(g.x, g.y) * tile - 0.75 * max(u, 0.6));
    c = mix(c, s.ink[3].rgb, joint * 0.13 * (0.35 + 0.65 * glow));
    for (var i = 0; i < 2; i++) {
        let l = s.q[i];
        if (l <= 0.0) { continue; }
        c = mix(c, s.ink[2].rgb, clamp((13.0 * u - abs(v.y - l)) * s.a.y * 0.7 + 0.5, 0.0, 1.0) * s.ink[2].a);
    }
    // Under words the light is faint.
    let calm = (1.0 - smoothstep(s.p.y - 60.0, s.p.y + 130.0, at.x)) * (1.0 - smoothstep(s.p.z - 40.0, s.p.z + 70.0, at.y));
    c = mix(c, s.ink[1].rgb, 0.34 * calm);
    let more = s.p.w * (0.86 + 0.5 * bass()) * mix(1.0, 0.3, calm) * glow;
    let net = caustic(at / u + o * 0.3 / u, t);
    c = mix(c, s.ink[3].rgb, clamp(net * more, 0.0, 1.0) * s.ink[3].a);
    if (s.q.w > 0.0) {
        let shade = 1.0 - smoothstep(s.q.w - 3.0, s.q.w + 10.0, at.y + o.y * 1.6);
        c = mix(c, s.ink[1].rgb * 0.72, shade * 0.5);
    }
    return vec4(c, s.ink[0].a);
}

/// Stone slabs with an edge of white ones along the water. p: how far the stone is from the edges of the
/// picture, which may be below 0: left, top, right, bottom. q: how round its corners are, how wide the white edge is, how large a slab is, how wet
/// it is beside the water. ink: stone, joint, edge, shadow.
fn deck(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let last = size - s.p.zw;
    let mid = (s.p.xy + last) * 0.5;
    let half = (last - s.p.xy) * 0.5;
    let v = at - mid;
    let d = box(v, half, s.q.x);
    var c = vec4(s.ink[3].rgb, s.ink[3].a * soft(box(v - vec2(3.0, 7.0), half, s.q.x), 17.0));
    if (d > 1.0) { return c; }
    let thick = s.q.y;
    // The slabs lie like bricks. No two have quite the same colour.
    let wide = s.q.z;
    let tall = wide * 0.62;
    var q = at - s.p.xy - thick;
    let row = floor(q.y / tall);
    q.x += wide * 0.5 * (row - 2.0 * floor(row * 0.5));
    let i = vec2(floor(q.x / wide), row);
    let f = vec2(q.x - i.x * wide, q.y - row * tall);
    let near = min(min(f.x, wide - f.x), min(f.y, tall - f.y));
    let speck = hash(floor(at * s.a.y)) - 0.5;
    let tone = (hash(i + 3.0) - 0.5) * 0.026 + (cloud(at * 0.035) - 0.5) * 0.016 + speck * 0.022;
    var stone = s.ink[0].rgb + tone;
    stone = mix(stone, s.ink[1].rgb, edge(near - 1.0) * s.ink[1].a);
    let day = dot(s.ink[0].rgb, vec3(0.33));
    stone = lit(stone, (0.02 + 0.22 * day) * edge(abs(near - 2.0) - 0.5) * step(f.y, tall * 0.5));
    // Somebody has just climbed out.
    let inner = -d - thick;
    if (s.q.w > 0.0 && inner > 0.0) {
        let wet = cloud(at * 0.021) * 0.72 + cloud(at * 0.07 + 9.0) * 0.28 - inner / 110.0;
        stone = mix(stone, stone * 0.93, smoothstep(0.5, 0.56, wet) * s.q.w);
    }
    if (thick > 0.0 && inner < 1.0) {
        // White stones along the edge, which is round towards the water.
        let a = abs(v) - half;
        let along = select(at.x - s.p.x, at.y - s.p.y, a.x > a.y);
        let gap = 0.5 - abs(fract(along / 96.0) - 0.5);
        var white = s.ink[2].rgb + speck * 0.012;
        white = mix(white, s.ink[1].rgb, edge(gap * 96.0 - 0.7) * 0.6 * step(s.q.x + 2.0, along));
        white = lit(white, -0.12 * soft(-d, max(thick * 0.42, 1.0)));
        stone = mix(stone, white, edge(inner));
        stone = mix(stone, s.ink[1].rgb, edge(abs(inner) - 0.9) * 0.9);
    }
    return over(c, vec4(stone, s.ink[0].a), edge(d));
}

// --- The lane --------------------------------------------------------------------------------------

/// Somebody who swims to the right, 100 long. `go`: how far the arms are, `k`: how much they swim.
/// ink: skin, suit, cap, foam, shadow.
fn swimmer(under: vec4<f32>, p: vec2<f32>, go: f32, k: f32, px: f32, inks: array<vec4<f32>, 5>) -> vec4<f32> {
    var c = under;
    let skin = inks[0];
    let foam = inks[3];
    let roll = sin(go) * k;
    // The water behind them, first two long waves, then what the feet stir up.
    let back = -p.x - 6.0;
    if (back > 0.0) {
        let side = 13.0 + back * 0.2 + 1.8 * sin(back * 0.13 + go * 1.3);
        let fade = exp(-back / 62.0) * smoothstep(0.0, 26.0, back) * k;
        c = over(c, foam, edge((abs(abs(p.y) - side) - 0.8 - 1.1 * fade) * px) * fade * 0.6);
        let far = -p.x - 54.0;
        let stir = cloud(vec2(p.x * 0.17 + go * 2.4, p.y * 0.3)) * (1.0 - abs(p.y) / (12.0 + max(far, 0.0) * 0.12));
        c = over(c, foam, smoothstep(0.34, 0.5, stir) * smoothstep(-7.0, 4.0, far) * exp(-max(far, 0.0) / 34.0) * k * 0.9);
    }
    // Shoulders, elbows and hands. One arm reaches forward while the other one pulls.
    var hands: array<vec2<f32>, 2>;
    var elbows: array<vec2<f32>, 2>;
    var above: array<f32, 2>;
    var root: array<vec2<f32>, 2>;
    for (var i = 0; i < 2; i++) {
        let sd = f32(i) * 2.0 - 1.0;
        let a = go + f32(i) * PI;
        let rest = 1.0 - k;
        root[i] = vec2(9.0 + 3.0 * cos(a) * k, sd * (9.0 - 1.2 * roll * sd));
        // Without a stroke both arms point forward and they glide.
        let reach_ = mix(cos(a), 0.96, rest);
        let off = abs(sin(a)) * k;
        hands[i] = root[i] + vec2(reach_ * 32.0, sd * (off * 7.0 - 5.5 * (1.0 - off) * step(0.0, reach_)));
        elbows[i] = root[i] + vec2(reach_ * 16.0, sd * (1.0 + off * 11.0));
        above[i] = step(0.0, -sin(a)) * k;
    }
    let kick = sin(go * 3.0) * 1.6 * k;
    let left = min(limb(p, vec2(-24.0, -3.9), vec2(-43.0, -4.4 + kick * 0.5), 4.4, 3.1), limb(p, vec2(-43.0, -4.4 + kick * 0.5), vec2(-61.0, -4.0 + kick), 3.0, 1.9));
    let right = min(limb(p, vec2(-24.0, 3.9), vec2(-43.0, 4.4 + kick * 0.5), 4.4, 3.1), limb(p, vec2(-43.0, 4.4 + kick * 0.5), vec2(-61.0, 4.0 + kick), 3.0, 1.9));
    let legs = min(left, right);
    let chest = joined(limb(p, vec2(8.0, -5.0), vec2(8.0, 5.0), 5.0, 5.0), limb(p, vec2(6.0, 0.0), vec2(-24.0, 0.0), 8.6, 6.8), 5.0);
    for (var i = 0; i < 2; i++) {
        if (above[i] > 0.5) { continue; }
        let d = min(limb(p, root[i], elbows[i], 3.5, 2.8), limb(p, elbows[i], hands[i], 2.7, 2.2));
        c = over(c, vec4(mix(skin.rgb, inks[4].rgb, 0.3), skin.a), edge(d * px) * 0.78);
    }
    c = over(c, vec4(mix(skin.rgb, inks[4].rgb, 0.24), skin.a), edge(legs * px) * 0.86);
    let l = 0.12 - 0.22 * clamp((p.y + 9.0) / 18.0, 0.0, 1.0);
    c = over(c, vec4(lit(skin.rgb, l), skin.a), edge(chest * px));
    // The line of the back.
    c = over(c, vec4(0.0, 0.0, 0.0, 0.16), edge((reach(p, vec2(3.0, 0.4), vec2(-19.0, 0.4)) - 0.4) * px));
    let suit = max(min(chest, legs) - 0.4, max(-14.0 - 0.02 * p.y * p.y + p.x, -33.0 - p.x));
    c = over(c, vec4(lit(inks[1].rgb, l * 0.7), inks[1].a), edge(suit * px));
    let turned_ = vec2(20.0, 0.0 + 1.2 * roll);
    c = over(c, vec4(lit(skin.rgb, -0.1), skin.a), edge(limb(p, vec2(9.0, 0.0), turned_, 4.2, 4.6) * px));
    let head = (p - turned_) / vec2(8.4, 6.9);
    c = over(c, vec4(lit(inks[2].rgb, 0.2 - 0.3 * clamp(head.y * 0.5 + 0.5, 0.0, 1.0)), inks[2].a), edge((length(head) - 1.0) * 7.0 * px));
    c = over(c, vec4(1.0, 1.0, 1.0, 0.5), edge((reach(p, turned_ + vec2(-4.4, -2.4), turned_ + vec2(3.2, -2.6)) - 0.6) * px));
    for (var i = 0; i < 2; i++) {
        if (above[i] < 0.5) { continue; }
        let d = min(limb(p, root[i], elbows[i], 3.7, 3.0), limb(p, elbows[i], hands[i], 2.9, 2.4));
        let shade = min(limb(p - vec2(1.0, 3.4), root[i], elbows[i], 3.7, 3.0), limb(p - vec2(1.0, 3.4), elbows[i], hands[i], 2.9, 2.4));
        c = over(c, inks[4], edge(shade * px) * 0.34);
        c = over(c, vec4(lit(skin.rgb, 0.1), skin.a), edge(d * px));
    }
    // Where a hand goes in.
    for (var i = 0; i < 2; i++) {
        let a = go + f32(i) * PI;
        let u = fract(a / (2.0 * PI));
        let v = p - hands[i];
        let ring = abs(length(v) - 3.0 - 26.0 * u) - 0.7;
        c = over(c, foam, edge(ring * px) * (1.0 - smoothstep(0.0, 0.3, u)) * k * 0.8);
    }
    return c;
}

/// One ball of a lane rope. ink: its colour.
fn ball(under: vec4<f32>, p: vec2<f32>, half: vec2<f32>, ink: vec4<f32>) -> vec4<f32> {
    let d = box(p, half, min(half.x, half.y) * 0.8);
    let l = 0.2 - 0.42 * clamp(p.y / half.y * 0.5 + 0.5, 0.0, 1.0);
    var c = over(under, vec4(lit(ink.rgb, l), ink.a), edge(d));
    return over(c, vec4(1.0, 1.0, 1.0, 0.5 * ink.a), edge(box(p - vec2(-half.x * 0.1, -half.y * 0.48), half * vec2(0.62, 0.17), half.y * 0.17)));
}

/// A lane with its rope, and somebody who swims in it. p: how far they are, touched, pointer (below 0
/// none), how much they swim. q: how far the picture reaches over both ends, where the rope is, where
/// they swim (below 0 nobody does), how large they are. ink: both colours of the rope behind them, both before them, skin, suit,
/// foam, shadow.
fn lane(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let t = s.a.z;
    let out = s.q.x;
    let y = s.q.y;
    let one = clamp(size.y * 0.17, 8.0, 15.0);
    let x = at.x;
    let lift = 5.0 * s.p.y * exp(-pow((x - s.p.z) / (one * 2.4), 2.0)) * step(0.0, s.p.z);
    let sway = sin(x * 0.021 + t * 1.15) * one * 0.13 + sin(x * 0.0083 - t * 0.7) * one * 0.12;
    let i = floor((x - out) / one);
    let v = vec2(x - out - (i + 0.5) * one, at.y - y - sway + lift);
    var c = vec4(0.0);
    // Over both ends only the wire goes on.
    let inside = step(out - 0.5, x) * step(x, size.x - out + 0.5);
    let near = 1.0 - smoothstep(size.y - 5.0, size.y, at.y);
    if (s.q.z >= 0.0) {
        let p = (at - vec2(s.p.x, s.q.z + sway * 0.7)) / (s.q.w / 100.0) + vec2(24.0, 0.0);
        // On the ground, bent by the water.
        let q = p - vec2(5.0, 25.0) - vec2(sin(at.y * 0.09 + t), sin(at.x * 0.08 + t * 1.2)) * 2.0;
        let shade = min(limb(q, vec2(8.0, 0.0), vec2(-26.0, 0.0), 10.0, 7.0), min(limb(q, vec2(-26.0, 0.0), vec2(-60.0, 0.0), 7.0, 4.0), length((q - vec2(20.0, 0.0)) / vec2(1.2, 1.0)) - 7.0));
        c = over(c, s.ink[7], soft(shade, 9.0) * 0.9);
    }
    // Its shadow lies on the ground, so the water bends it.
    let low = vec2(v.x, at.y - y - one * 1.25 - sway * 1.8 + sin(x * 0.05 + t * 0.9) * 1.4);
    c = over(c, s.ink[7], soft(abs(low.y) - one * 0.18, one * 0.5) * 0.8 * inside * near);
    c = over(c, vec4(s.ink[3].rgb, 1.0), edge(abs(v.y) - max(one * 0.06, 0.6)) * 0.8);
    let last = floor((size.x - 2.0 * out) / one);
    if (i >= 0.0 && i < last) {
        let g = i - 4.0 * floor(i * 0.25);
        let gone = out + (i + 0.5) * one <= s.p.x;
        var ink = s.ink[select(3, 2, g < 2.0)];
        if (gone) { ink = s.ink[select(1, 0, g < 2.0)]; }
        c = ball(c, v, vec2(one * 0.45, one * 0.4), ink);
    }
    if (s.q.z >= 0.0) {
        // 100 of their own units are this long.
        let k = s.q.w / 100.0;
        let p = (at - vec2(s.p.x, s.q.z + sway * 0.7)) / k + vec2(24.0, 0.0);
        let go = t * 3.5;
        let inks = array<vec4<f32>, 5>(s.ink[4], s.ink[5], s.ink[0], s.ink[6], s.ink[7]);
        c = swimmer(c, p, go, s.p.w, k, inks);
    }
    return c;
}

// --- What lies beside it and floats on it ----------------------------------------------------------

/// The light on something that is blown up, `t` from its outer edge to its inner one.
fn blown(t: f32, facing: f32) -> f32 {
    let h = 1.0 - abs(2.0 * t - 1.0);
    return 0.2 * (1.0 - 2.0 * t) * facing + 0.12 * h - 0.09;
}

/// An air bed with a cover on it. The cover lies below this picture, so there is a hole for it. p: turned
/// by, the room around it, how thick its rim is, touched. q: its size, how loud it is, how much of it is
/// there. ink: rim, its seam, shadow, foam.
fn raft(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let t = s.a.z;
    let half = s.q.xy * 0.5;
    let rim = s.p.z;
    let mid = at - size * 0.5;
    let v = turn(mid, s.p.x);
    let round_ = rim * 0.95;
    let d = box(v, half, round_);
    // It floats, so its shadow is on the ground a long way below.
    let far = vec2(0.055, 0.105) * min(s.q.x, s.q.y) * (1.0 + 0.25 * s.p.w);
    let bend = vec2(sin(at.y * 0.045 + t * 0.9), sin(at.x * 0.04 - t * 0.8)) * 2.6;
    let hole = box(v, half - rim, max(round_ - rim, 3.0));
    // Not on the cover, which is above the water.
    let water = edge(-hole);
    var c = vec4(s.ink[2].rgb, s.ink[2].a * water * soft(box(turn(mid - far + bend, s.p.x), half - 4.0, round_) + 5.0, 24.0));
    if (d > -1.0) {
        // Rings run away from it, further when it is loud.
        let reach_ = s.p.y * (0.34 + 0.5 * s.q.z + 0.2 * s.p.w);
        let go = d * 0.3 - t * 2.6 + 0.35 * sin(at.x * 0.03 + t) + 0.35 * sin(at.y * 0.035 - t * 0.8);
        let fade = exp(-max(d, 0.0) / max(reach_, 1.0)) * (1.0 - smoothstep(s.p.y * 0.55, s.p.y * 0.95, d));
        c = over(c, s.ink[3], smoothstep(0.55, 1.0, sin(go)) * fade * 0.42);
        c = over(c, s.ink[2], smoothstep(0.6, 1.0, -sin(go)) * fade * 0.3);
        c = over(c, s.ink[3], edge(abs(d - 1.0) - 0.9) * 0.6);
    }
    if (d < 1.0) {
        let k = clamp(-d / rim, 0.0, 1.0);
        let a = abs(v) - half;
        let facing = select(-sign(v.y), -sign(v.x), a.x > a.y);
        var air = lit(s.ink[0].rgb, blown(k, facing));
        air = mix(air, s.ink[1].rgb, edge(abs(d + rim * 0.5) - max(rim * 0.055, 0.6)) * s.ink[1].a);
        c = over(c, vec4(air, 1.0), edge(d) * edge(-hole));
        // The rim is higher than the picture.
        c = over(c, vec4(0.0, 0.0, 0.0, 0.3), edge(hole) * soft(-hole - 0.5 - 1.5 * step(0.0, -facing), rim * 0.3));
        // Its valve.
        let o = length(v - vec2(half.x - rim * 0.86, half.y - rim * 0.86));
        c = over(c, vec4(lit(s.ink[0].rgb, -0.26), 1.0), edge(o - rim * 0.17));
        c = over(c, vec4(lit(s.ink[0].rgb, 0.3), 1.0), edge(o - rim * 0.09));
    }
    c.a *= s.q.w;
    return c;
}

/// A towel that is laid out, with the cover printed on it. p: turned by, the room around it, touched, the
/// wind. q: its size, how long its fringes are, seed. ink: fringes, shadow, stone, its back.
fn towel(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let half = s.q.xy * 0.5;
    let hot = s.p.z;
    let mid = at - size * 0.5;
    let v = turn(mid, s.p.x);
    let long = s.q.z;
    let d = box(v, half, 1.5);
    let low = box(turn(mid - vec2(3.0, 5.0) - vec2(3.0, 7.0) * hot, s.p.x), half + vec2(0.0, long * 0.5), 3.0);
    var c = vec4(s.ink[1].rgb, s.ink[1].a * edge(-d) * soft(low, 9.0 + 13.0 * hot));
    // Fringes at both ends. The wind plays with them.
    let end = abs(v.y) - half.y;
    if (end > -1.0 && abs(v.x) < half.x + 3.0) {
        let one = 5.2;
        let blow = sin(s.p.w * 3.1 + v.x * 0.05) * 2.2 * hot * clamp(end / long, 0.0, 1.0);
        let i = floor((v.x + blow + half.x) / one);
        let f = vec2(v.x + blow + half.x - (i + 0.5) * one, end);
        let tall = long * (0.78 + 0.3 * hash(vec2(i, s.q.w + step(0.0, v.y))));
        let strand = max(abs(f.x + 0.5 * sin(end * 0.7 + i)) - 1.45, f.y - tall);
        c = over(c, vec4(lit(s.ink[0].rgb, -0.14 * f.x / 1.45), s.ink[0].a), edge(strand) * step(0.0, i) * step(i, floor(2.0 * half.x / one) - 0.5));
    }
    if (d < 1.0) {
        // Cloth: a little rough, and never quite flat.
        let on = edge(d);
        let rough = hash(floor(v * 1.25)) - 0.5;
        c = over(c, vec4(vec3(step(0.0, rough)), 1.0), abs(rough) * 0.09 * on);
        let fold = sin(v.y * 0.043 + v.x * 0.013 + s.q.w * 2.3 + s.p.w * 2.4) + 0.5 * sin(v.x * 0.05 - v.y * 0.017 + s.q.w - s.p.w * 1.6);
        c = over(c, vec4(vec3(step(0.0, fold)), 1.0), abs(fold) * (0.045 + 0.05 * hot) * on);
        c = over(c, s.ink[0], edge(abs(abs(v.y) - half.y + 4.5) - 0.8) * 0.4 * on);
        // One corner turns up.
        let big = hot * min(half.x, half.y) * 0.44;
        let q = half - v;
        if (big > 0.5 && q.x < big + 8.0 && q.y < big + 8.0) {
            let line = (q.x + q.y - big) * 0.7071;
            c = over(c, s.ink[2], edge(line) * edge(-q.x - 0.5) * edge(-q.y - 0.5));
            c = over(c, s.ink[1], edge(line) * soft(-line, big * 0.55) * 0.8);
            let flap = max(-line, max(q.x - big, q.y - big));
            c = over(c, s.ink[1], soft(flap, 7.0) * step(0.0, line) * 0.6 * on);
            let round_ = clamp(line / (big * 0.7071), 0.0, 1.0);
            c = over(c, vec4(lit(s.ink[3].rgb, 0.12 - 0.3 * (1.0 - round_) * (1.0 - round_)), 1.0), edge(flap));
        }
    }
    return c;
}

/// A swim ring around a round portrait. p: radius of the picture, how thick the ring is, touched, how much
/// of it is there. q: how far it has turned, room below for its shadow. ink: ring, bands, rope, shadow.
fn lifebuoy(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let r = s.p.x;
    let there = eased(s.p.w);
    let thick = s.p.y * (0.35 + 0.65 * there);
    let hot = s.p.z;
    let mid = vec2(size.x * 0.5, (size.y - s.q.y) * 0.5);
    let v = at - mid;
    let l = length(v);
    let big = r + thick;
    let d = abs(l - r - thick * 0.5) - thick * 0.5;
    let q = v - vec2(2.0, 5.0) - vec2(2.0, 5.0) * hot;
    var c = vec4(s.ink[3].rgb, s.ink[3].a * soft(abs(length(q) - r - thick * 0.5) - thick * 0.5, 9.0 + 9.0 * hot) * there * edge(r - l));
    let a = atan2(v.y, v.x) + s.q.x;
    // A rope around it that hangs loose between the bands.
    let sag = abs(sin(a * 2.0));
    let line = l - big - 1.2 - thick * 0.42 * pow(sag, 0.8);
    c = over(c, vec4(0.0, 0.0, 0.0, 0.2), edge(abs(line + 0.9) - 0.9) * there * 0.5);
    c = over(c, s.ink[2], edge(abs(line) - max(thick * 0.05, 0.8)) * there);
    if (d < 1.0) {
        let k = clamp((big - l) / thick, 0.0, 1.0);
        let facing = dot(v / max(l, 0.01), vec2(-0.5, -0.86));
        // Four bands, each a sixth of the way around.
        let part = abs(fract(a / (PI * 0.5) + 0.5) - 0.5) * PI * 0.5 * l;
        let half = 0.31 * (r + thick * 0.5);
        let band_ = edge(part - half);
        var ink = mix(s.ink[0].rgb, s.ink[1].rgb, band_);
        ink = mix(ink, ink * 0.8, edge(abs(part - half) - 0.6));
        ink = lit(ink, blown(k, facing) * 1.1);
        c = over(c, vec4(ink, 1.0), edge(d) * smoothstep(0.0, 0.25, s.p.w));
    }
    // Its inner edge is higher than the picture.
    c = over(c, vec4(0.0, 0.0, 0.0, 0.28), edge(l - r) * soft(r - l + dot(v / r, vec2(0.4, 0.8)) * 1.5, thick * 0.32));
    return c;
}

// --- Eight pools for the moods ---------------------------------------------------------------------

/// The distance to the edge of a pool that is about 2 wide and 1.4 high.
fn outline(which: i32, p: vec2<f32>) -> f32 {
    switch which {
        case 0: {
            let two = joined(length(p - vec2(-0.45, 0.05)) - 0.5, length(p - vec2(0.47, -0.08)) - 0.44, 0.75);
            return max(two, -(joined(length(p - vec2(0.08, 0.82)) - 0.4, 9.0, 0.1)));
        }
        case 1: { return box(p, vec2(0.95, 0.56), 0.05); }
        case 2: { return length(p) - 0.66; }
        case 3: { return min(box(p - vec2(-0.52, 0.0), vec2(0.42, 0.64), 0.06), box(p - vec2(0.2, 0.32), vec2(0.74, 0.32), 0.06)); }
        case 4: {
            let a = joined(length(p - vec2(-0.5, 0.18)) - 0.42, length(p - vec2(0.06, -0.24)) - 0.42, 0.4);
            return joined(a, length(p - vec2(0.55, 0.14)) - 0.42, 0.4);
        }
        case 5: {
            let q = p * vec2(0.68, 1.0);
            return (length(q) - 0.62) / 0.92;
        }
        case 6: {
            let a = abs(p) - vec2(0.9, 0.6);
            return max(max(a.x, a.y), (a.x + a.y + 0.34) * 0.7071);
        }
        default: {
            // As the Romans built them, with half a circle at each end.
            return min(box(p, vec2(0.66, 0.54), 0.0), length(vec2(abs(p.x) - 0.62, p.y)) - 0.36);
        }
    }
}
/// A steel ladder that goes down into the water. It begins at zero and leads to the right.
fn ladder(under: vec4<f32>, p: vec2<f32>, px: f32) -> vec4<f32> {
    let rails = min(reach(p, vec2(-0.1, -0.07), vec2(0.1, -0.07)), reach(p, vec2(-0.1, 0.07), vec2(0.1, 0.07))) - 0.014;
    let steps_ = min(reach(p, vec2(0.02, -0.07), vec2(0.02, 0.07)), reach(p, vec2(0.08, -0.07), vec2(0.08, 0.07))) - 0.01;
    var c = over(under, vec4(0.0, 0.0, 0.0, 0.25), edge((min(reach(p - vec2(0.02, 0.03), vec2(-0.1, -0.07), vec2(0.02, -0.07)), reach(p - vec2(0.02, 0.03), vec2(-0.1, 0.07), vec2(0.02, 0.07))) - 0.016) * px));
    c = over(c, vec4(0.8, 0.84, 0.87, 1.0), edge(steps_ * px) * 0.7);
    return over(c, vec4(0.93, 0.95, 0.96, 1.0), edge(rails * px));
}
/// A parasol from above. ink: its two colours.
fn parasol(under: vec4<f32>, p: vec2<f32>, r: f32, px: f32, a: vec4<f32>, b: vec4<f32>) -> vec4<f32> {
    var c = over(under, vec4(0.0, 0.0, 0.0, 0.26), soft((length(p - vec2(0.05, 0.08)) - r) * px, 5.0));
    let l = length(p);
    let w = atan2(p.y, p.x) / (2.0 * PI) * 8.0;
    let i = floor(w);
    let side = (fract(w) - 0.5) * PI * 0.25;
    // Straight between its eight ribs.
    let d = l * cos(side) - r * cos(PI * 0.125);
    let k = i - 2.0 * floor(i * 0.5);
    let light = 0.12 * cos(atan2(p.y, p.x) + 2.2);
    return over(c, vec4(lit(mix(a.rgb, b.rgb, k), light), 1.0), edge(d * px));
}
/// p: which, turned, touched, how much water is in it. ink: water, deep, edge, shadow, light, red, stone.
fn basin(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let which = i32(s.p.x);
    let hot = s.p.z;
    let t = s.p.y;
    let px = min(size.x * 0.5 / 1.12, size.y * 0.5 / 0.86);
    let p = (at - size * 0.5) / px;
    let d = outline(which, p);
    let rim = 0.085;
    var c = vec4(0.0);
    c = over(c, s.ink[2], edge((d - rim) * px));
    c = over(c, vec4(0.0, 0.0, 0.0, 0.2), edge((abs(d - rim) - 0.006) * px));
    let along = abs(fract((p.x + p.y * 0.62) * 5.0) - 0.5);
    c = over(c, vec4(0.0, 0.0, 0.0, 0.1), edge((abs(d - rim * 0.5) - rim * 0.5) * px) * edge((along - 0.012) * 0.2 * px));
    if (d * px < 1.0) {
        let inside = edge(d * px);
        let q = p + vec2(sin(p.y * 9.0 + t * 1.3), sin(p.x * 8.0 - t * 1.1)) * 0.012;
        let g = 0.5 - abs(fract(q * 7.5) - 0.5);
        let joint = edge(min(g.x, g.y) / 7.5 * px - 0.55);
        // It is filled from the middle, before that it is dry.
        let far = 0.6 + d;
        let level = eased(s.p.w) * 0.72;
        let wet = clamp((level - far) * px * 0.5, 0.0, 1.0);
        let dry = mix(s.ink[2].rgb, s.ink[0].rgb, 0.24);
        var w = mix(dry, mix(s.ink[0].rgb, s.ink[1].rgb, 0.42 * clamp(-d * 2.2, 0.0, 1.0)), wet);
        w = mix(w, s.ink[4].rgb, joint * 0.2);
        let net = caustic(p * 172.0 + f32(which) * 61.0, t * 1.5 + f32(which) * 7.0);
        w = mix(w, s.ink[4].rgb, clamp(net * (0.62 + 0.3 * hot), 0.0, 1.0) * wet);
        // Rings, as if somebody had put a foot in.
        let l = length(p - vec2(0.05, 0.02));
        w = mix(w, s.ink[4].rgb, smoothstep(0.75, 1.0, sin(l * 34.0 - t * 5.0)) * exp(-l * 2.4) * hot * 0.5 * wet);
        // The edge throws its shadow from above.
        let shade = clamp(outline(which, p - vec2(0.02, 0.055)) * px + 0.5, 0.0, 1.0);
        w = mix(w, s.ink[1].rgb * 0.75, shade * 0.4);
        w = mix(w, s.ink[4].rgb, edge((abs(level - far) - 0.012) * px) * step(s.p.w, 0.98) * 0.8);
        c = over(c, vec4(w, 1.0), inside);
    }
    switch which {
        case 0: {
            c = ladder(c, turn(p - vec2(-0.9, 0.12), 0.1), px);
            c = parasol(c, p - vec2(0.1, 0.62), 0.2, px, s.ink[5], s.ink[2]);
        }
        case 1: {
            // Two ropes, and the blocks to start from.
            for (var i = 0; i < 2; i++) {
                let y = (f32(i) - 0.5) * 0.38;
                if (abs(p.x) < 0.94) {
                    let k = fract(p.x * 9.0);
                    c = over(c, mix(s.ink[2], s.ink[5], step(0.5, k)), edge((abs(p.y - y) - 0.02) * px));
                }
            }
            for (var i = 0; i < 3; i++) {
                let v = p - vec2(-0.99, (f32(i) - 1.0) * 0.38);
                c = over(c, vec4(0.0, 0.0, 0.0, 0.25), edge(box(v - vec2(0.02, 0.03), vec2(0.07, 0.09), 0.02) * px));
                c = over(c, mix(s.ink[2], vec4(1.0), 0.5), edge(box(v, vec2(0.07, 0.09), 0.02) * px));
            }
        }
        case 2: {
            let v = p - vec2(0.2 + 0.05 * sin(t * 0.8), -0.12 + 0.05 * cos(t * 0.7));
            let l = abs(length(v) - 0.17) - 0.065;
            c = over(c, vec4(0.0, 0.0, 0.0, 0.2), edge((abs(length(v - vec2(0.05, 0.09)) - 0.17) - 0.06) * px));
            let k = step(0.5, fract(atan2(v.y, v.x) / (2.0 * PI) * 5.0 + t * 0.06));
            c = over(c, vec4(lit(mix(s.ink[5].rgb, s.ink[2].rgb, k), -0.5 * v.y), 1.0), edge(l * px));
            c = ladder(c, turn(p - vec2(-0.66, 0.0), 0.0), px);
        }
        case 3: {
            // The board, over the deep end.
            let v = p - vec2(-0.52, -0.52);
            c = over(c, vec4(0.0, 0.0, 0.0, 0.24), edge(box(v - vec2(0.06, 0.1), vec2(0.07, 0.24), 0.03) * px));
            c = over(c, mix(s.ink[2], vec4(1.0), 0.5), edge(box(v - vec2(0.0, -0.02), vec2(0.07, 0.24 + 0.02 * hot * sin(t * 6.0)), 0.03) * px));
            c = over(c, s.ink[5], edge(box(v - vec2(0.0, 0.17), vec2(0.07, 0.02), 0.0) * px));
            c = ladder(c, turn(p - vec2(0.94, 0.32), PI), px);
        }
        case 4: {
            c = parasol(c, p - vec2(-0.72, -0.42), 0.21, px, s.ink[2], s.ink[5]);
            let v = turn(p - vec2(0.5, 0.12), 0.4 + 0.1 * sin(t * 0.7));
            c = over(c, vec4(0.0, 0.0, 0.0, 0.2), edge(box(v - vec2(0.05, 0.07), vec2(0.2, 0.1), 0.05) * px));
            c = over(c, vec4(lit(s.ink[5].rgb, 0.1 - 0.14 * step(0.5, fract(v.y * 16.0))), 1.0), edge(box(v, vec2(0.2, 0.1), 0.05) * px));
            c = over(c, s.ink[2], edge(box(v - vec2(-0.14, 0.0), vec2(0.04, 0.075), 0.03) * px));
        }
        case 5: {
            // An island with a parasol.
            let l = length(p * vec2(0.9, 1.0)) - 0.24;
            c = over(c, vec4(s.ink[1].rgb * 0.6, 0.5), edge((length((p - vec2(0.03, 0.06)) * vec2(0.9, 1.0)) - 0.25) * px) * (1.0 - edge(l * px)));
            c = over(c, s.ink[2], edge(l * px));
            c = over(c, s.ink[6], edge((l + 0.05) * px));
            c = parasol(c, p, 0.15, px, s.ink[5], s.ink[2]);
        }
        case 6: {
            // Steps in one corner, and two beds beside it.
            for (var i = 0; i < 3; i++) {
                let k = (abs(p.x + 0.0) + abs(p.y) * 1.0);
                let line = abs(k - 1.06 + 0.09 * f32(i)) * 0.7071 - 0.008;
                c = over(c, s.ink[2], edge(line * px) * step(p.x, 0.0) * step(0.0, p.y) * step(d, 0.0) * 0.75);
            }
            c = ladder(c, turn(p - vec2(0.9, 0.0), PI), px);
            let v = p - vec2(0.18 + 0.04 * sin(t * 0.6), -0.14 + 0.04 * cos(t * 0.8));
            c = over(c, vec4(0.0, 0.0, 0.0, 0.2), soft((length(v - vec2(0.05, 0.08)) - 0.12) * px, 3.0));
            let k = step(0.5, fract(atan2(v.y, v.x) / (2.0 * PI) * 3.0 + t * 0.05));
            c = over(c, vec4(lit(mix(s.ink[5].rgb, s.ink[2].rgb, k), -1.1 * v.y - 0.8 * v.x), 1.0), edge((length(v) - 0.125) * px));
        }
        default: {
            for (var i = 0; i < 3; i++) {
                let r = 0.3 - 0.075 * f32(i);
                let line = abs(length(p - vec2(-0.66, 0.0)) - r) - 0.007;
                c = over(c, s.ink[2], edge(line * px) * step(p.x, -0.66) * 0.8);
            }
            c = ladder(c, turn(p - vec2(0.3, -0.54), PI * 0.5), px);
        }
    }
    return c;
}

// --- What is pushed --------------------------------------------------------------------------------

/// A slider: a rope with balls, and a large one that is pushed. p: first, last, where it is, touched.
/// q: upright, its rest (below 0 none). ink: both colours of what is passed, of the rest, handle, its
/// band, shadow.
fn buoys(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let up = s.q.x > 0.5;
    let p = vec2(select(at.x, size.y - at.y, up), select(at.y - size.y * 0.5, at.x - size.x * 0.5, up));
    let one = 8.6;
    let n = max(round((s.p.y - s.p.x) / one), 1.0);
    let w = (s.p.y - s.p.x) / n;
    let i = floor((p.x - s.p.x) / w);
    var c = vec4(s.ink[6].rgb, s.ink[6].a * soft(max(abs(p.y - select(3.2, 0.0, up) - select(0.0, 2.4, up)) - 1.6, max(s.p.x - p.x, p.x - s.p.y)), 3.5));
    c = over(c, s.ink[3], edge(max(abs(p.y) - 0.6, max(s.p.x - p.x, p.x - s.p.y))));
    let start = select(s.p.x, s.q.y, s.q.y >= 0.0);
    if (i >= 0.0 && i < n) {
        let mid = s.p.x + (i + 0.5) * w;
        let on = mid > min(start, s.p.z) && mid < max(start, s.p.z);
        let g = i - 4.0 * floor(i * 0.25);
        var ink = s.ink[select(3, 2, g < 2.0)];
        if (on) { ink = s.ink[select(1, 0, g < 2.0)]; }
        let q = vec2(p.x - mid, p.y);
        c = ball(c, select(q, vec2(q.y, -q.x), up), select(vec2(w * 0.44, 3.4), vec2(3.4, w * 0.44), up), ink);
    }
    if (s.q.y >= 0.0) { c = over(c, s.ink[5], edge(box(p - vec2(s.q.y, 0.0), vec2(1.0, 6.5), 1.0))); }
    let hot = s.p.w;
    let v = vec2(p.x - s.p.z, p.y);
    let q = select(v, vec2(v.y, -v.x), up);
    let r = 8.0 + 1.1 * hot;
    c = over(c, s.ink[6], soft(length(q - vec2(0.8, 3.0)) - r + 1.0, 6.0));
    // Touched, a ring runs away from it.
    c = over(c, s.ink[0], edge(abs(length(q) - r - 3.0 * hot) - 0.7) * hot * 0.4);
    let l = 0.22 - 0.42 * clamp(dot(q, vec2(0.5, 0.86)) / r * 0.5 + 0.5, 0.0, 1.0);
    let band_ = edge(abs(v.x + 0.0) - 2.2);
    c = over(c, vec4(lit(mix(s.ink[4].rgb, s.ink[5].rgb, band_), l), 1.0), edge(length(q) - r));
    return over(c, vec4(1.0, 1.0, 1.0, 0.55), edge(length((q + vec2(2.6, 3.6)) * vec2(0.8, 1.2)) - 1.5));
}

/// A switch: a small pool that fills up, with a ball on it. p: how far, touched, held. ink: water, light,
/// edge, dry ground, red, white, shadow.
fn paddling(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let k = s.p.x;
    let half = size * 0.5 - 0.5;
    let v = at - size * 0.5;
    let d = box(v, half, half.y);
    var c = vec4(s.ink[2].rgb, s.ink[2].a * edge(d));
    c = over(c, vec4(0.0, 0.0, 0.0, 0.2), edge(abs(d + 0.4) - 0.4));
    let i = d + 3.0;
    var w = s.ink[3].rgb;
    let g = 0.5 - abs(fract(v / 7.0) - 0.5);
    let front = mix(-half.x - 4.0, half.x + 4.0, k) + 1.8 * sin(at.y * 0.55 + k * 9.0);
    let wet = edge(v.x - front);
    w = mix(w, s.ink[0].rgb, wet);
    w = mix(w, s.ink[1].rgb, edge(min(g.x, g.y) * 7.0 - 0.45) * 0.24);
    w = mix(w, s.ink[1].rgb, caustic(v * 5.0 + 40.0, k * 5.0) * 0.55 * wet);
    w = mix(w, s.ink[1].rgb, edge(abs(v.x - front) - 0.9) * 0.8 * step(0.02, k) * step(k, 0.98));
    c = over(c, vec4(w, 1.0), edge(i));
    c = over(c, s.ink[6], edge(i) * soft(-i - 0.6 + v.y * 0.05, 3.4));
    let r = half.y - 4.4 + 0.7 * s.p.y + 0.6 * s.p.z;
    let far = half.x - half.y;
    let x = mix(-far, far, k);
    let q = v - vec2(x, 0.0);
    c = over(c, s.ink[6], soft(length(q - vec2(1.0, 2.6)) - r + 1.0, 4.5) * edge(i));
    // It rolls on its way.
    let a = k * PI;
    let there = select(-r, r, cos(a) >= 0.0) * sin(a);
    let part = edge(abs(q.x - there) - max(r * 0.3 * abs(cos(a)), 0.4));
    let l = 0.2 - 0.42 * clamp(dot(q, vec2(0.5, 0.86)) / r * 0.5 + 0.5, 0.0, 1.0);
    c = over(c, vec4(lit(mix(s.ink[4].rgb, s.ink[5].rgb, part), l), 1.0), edge(length(q) - r));
    return over(c, vec4(1.0, 1.0, 1.0, 0.5), edge(length((q + vec2(0.34, 0.5) * r) * vec2(0.8, 1.2)) - r * 0.17));
}

/// A bar that is a glass of water. p: how much it is lit, seed. ink: water, light, line.
fn filled(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let up = min(size.x * 0.12, 5.0);
    let y = up * (1.0 + 0.8 * sin(at.x / size.x * 6.2 + s.p.y * 2.1));
    let d = y - at.y;
    let r = min(size.x * 0.14, 5.0);
    let shape = max(d, box(at - size * 0.5, size * 0.5, r));
    let q = at + vec2(sin(at.y * 0.16 + s.p.y), sin(at.x * 0.2)) * 0.8;
    let g = 0.5 - abs(fract(q / 11.0) - 0.5);
    var c = mix(s.ink[0].rgb, s.ink[2].rgb, 0.3 * at.y / max(size.y, 1.0));
    c = mix(c, s.ink[1].rgb, edge(min(g.x, g.y) * 11.0 - 0.45) * 0.16);
    c = mix(c, s.ink[1].rgb, clamp(caustic(at * 3.2 + s.p.y * 90.0, s.p.y * 5.0) * (0.35 + 0.4 * s.p.x), 0.0, 1.0));
    c = mix(c, s.ink[1].rgb, edge(abs(d + 1.4) - 1.0) * 0.75);
    return vec4(c, s.ink[0].a * edge(shape));
}

/// A diving board. It gives way under the pointer. p: how much, pressed, the room around it, and how
/// long the part is that stands on the ground. ink: board, its grip, shadow, foot.
fn plank(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let room = s.p.z;
    let half = size * 0.5 - room;
    var v = at - size * 0.5;
    let along = clamp((v.x + half.x) / (2.0 * half.x), 0.0, 1.0);
    // Its free end hangs over the water.
    let down = along * along * (3.4 * s.p.x + 2.6 * s.p.y);
    v.y -= down;
    let d = box(v, half, 4.0);
    let far = 2.0 + 8.0 * along * along * (1.0 - 0.45 * s.p.y);
    var c = vec4(s.ink[2].rgb, s.ink[2].a * soft(box(v - vec2(far * 0.35, far - down), half, 4.0), 4.0 + 7.0 * along));
    c = over(c, s.ink[0], edge(d));
    // Rough where people stand.
    let g = abs(fract(v.x / 5.0) - 0.5) * 5.0;
    c = over(c, s.ink[1], edge(g - 0.55) * edge(d + 4.0) * (0.12 + 0.1 * s.p.x));
    c = over(c, s.ink[1], edge(box(v - vec2(half.x - 3.4, 0.0), vec2(3.4, half.y), 0.0)) * edge(d) * (0.55 + 0.45 * s.p.x));
    c = over(c, vec4(1.0, 1.0, 1.0, 0.6), edge(abs(d + 1.0) - 0.5) * step(v.y, 0.0) * 0.6);
    c = over(c, vec4(0.0, 0.0, 0.0, 0.16), edge(abs(d + 0.7) - 0.7) * step(0.0, v.y));
    // Two bolts hold it.
    for (var i = 0; i < 2; i++) {
        let q = v - vec2(-half.x + 6.5, (f32(i) - 0.5) * half.y);
        c = over(c, s.ink[3], edge(length(q) - 1.7));
    }
    return c;
}

// --- Things that answer ----------------------------------------------------------------------------

/// Water that runs over a row from where the pointer is. p: where, how much. ink: water, its edge.
fn wash(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let k = s.p.y;
    let t = s.a.z;
    let far = max(s.p.x, size.x - s.p.x) + 24.0;
    let side = abs(at.x - s.p.x);
    let front = k * far + 5.0 * sin(at.y * 0.13 + t * 1.6) + 3.0 * sin(at.y * 0.29 - t * 1.1 + 2.0);
    let edge_ = 1.6 + 1.1 * sin(at.x * 0.045 + t * 1.3) + 0.8 * sin(at.x * 0.021 - t * 0.9);
    let v = at - size * 0.5;
    let d = max(side - front, box(v, size * 0.5 - vec2(1.0, edge_), 9.0));
    var c = vec4(s.ink[0].rgb, s.ink[0].a * edge(d));
    c = over(c, s.ink[1], caustic(at * 0.8, t) * 0.34 * edge(d) * k);
    return over(c, s.ink[1], edge(abs(d + 1.2) - 0.8) * k);
}

/// A new song: somebody has jumped in. Rings run out from there, and drops fly. p: how far, where.
/// ink: foam, shade.
fn dive(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let v = at - s.p.yz;
    let l = length(v);
    let most = length(size) * 0.62;
    var c = vec4(0.0);
    for (var i = 0; i < 4; i++) {
        let u = clamp((t - 0.08 * f32(i)) / (0.92 - 0.08 * f32(i)), 0.0, 1.0);
        if (u <= 0.0) { continue; }
        let a = atan2(v.y, v.x);
        let r = most * eased(u) * (1.0 - 0.1 * f32(i)) + 5.0 * sin(a * 7.0 + f32(i) * 2.0) * (1.0 - u);
        let wide = (15.0 - 2.0 * f32(i)) * (1.0 - 0.45 * u);
        let q = (l - r) / wide;
        let see = pow(1.0 - u, 1.5) * (1.0 - 0.18 * f32(i));
        c = over(c, s.ink[1], exp(-(q + 1.1) * (q + 1.1) * 1.6) * see * 0.5);
        c = over(c, s.ink[0], exp(-q * q * 2.2) * see * 0.55);
    }
    // The foam where they went in.
    let gone = 1.0 - smoothstep(0.12, 0.5, t);
    let froth = cloud(v * 0.06 + t * 9.0) + 0.5 * cloud(v * 0.15 - t * 7.0) - l / (60.0 + 330.0 * eased(t * 2.0));
    c = over(c, s.ink[0], smoothstep(0.42, 0.62, froth) * gone * 0.85);
    // Drops, thrown out and gone.
    let ray = floor((atan2(v.y, v.x) / (2.0 * PI) + 0.5) * 30.0);
    let h = vec2(hash(vec2(ray, 3.0)), hash(vec2(ray, 8.0)));
    let a = ((ray + 0.25 + 0.5 * h.x) / 30.0 - 0.5) * 2.0 * PI;
    let u = clamp(t / (0.3 + 0.3 * h.y), 0.0, 1.0);
    let o = v - vec2(cos(a), sin(a)) * (50.0 + (170.0 + 330.0 * h.y) * eased(u));
    let r = (3.0 + 5.0 * h.x) * (1.0 - u) * smoothstep(0.0, 0.08, t);
    return over(c, s.ink[0], edge(length(o) - r) * step(0.3, r) * 0.95);
}

/// Rings around something that floats. p: the room around it, how far it moved, how loud, seed.
/// ink: foam, shade.
fn around(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let room = s.p.x;
    let half = size * 0.5 - room;
    let d = box(at - size * 0.5, half, min(half.x, half.y) * 0.7);
    if (d < 0.0) { return vec4(0.0); }
    let t = s.p.y;
    let k = d / room;
    let go = d / room * 15.0 - t * 3.1 + 0.6 * sin(at.x * 7.0 / size.x + t) + 0.5 * sin(at.y * 5.0 / size.y - t * 0.7);
    let fade = (1.0 - k) * (1.0 - k) * step(k, 1.0) * smoothstep(0.0, 0.34, k);
    var c = vec4(s.ink[1].rgb, s.ink[1].a * smoothstep(0.35, 1.0, -sin(go)) * fade * 0.8);
    return over(c, s.ink[0], smoothstep(0.62, 0.95, sin(go)) * fade * (0.7 + 0.3 * s.p.z));
}

/// A drop falls where it was pressed. ink: accent, light.
fn tapped(at: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let v = at - s.p.zw;
    let l = length(v);
    var c = vec4(0.0);
    for (var i = 0; i < 3; i++) {
        let u = clamp((t - 0.13 * f32(i)) / 0.68, 0.0, 1.0);
        if (u <= 0.0) { continue; }
        let r = (32.0 - 7.0 * f32(i)) * eased(u);
        let d = abs(l - r) - 1.5 * (1.0 - u) - 0.25;
        c = over(c, vec4(0.0, 0.0, 0.0, 0.2), edge(abs(l - r + 1.6) - 0.9) * (1.0 - u));
        c = over(c, s.ink[0], edge(d) * (1.0 - u) * (1.0 - 0.2 * f32(i)));
    }
    // What it throws up.
    let ray = floor((atan2(v.y, v.x) / (2.0 * PI) + 0.5) * 8.0);
    let h = hash(vec2(ray, s.q.x));
    let a = ((ray + 0.5) / 8.0 - 0.5) * 2.0 * PI + (h - 0.5) * 0.4;
    let u = clamp(t / 0.55, 0.0, 1.0);
    let o = v - vec2(cos(a), sin(a) * 0.9) * (5.0 + (14.0 + 10.0 * h) * eased(u)) - vec2(0.0, 9.0 * u * u - 8.0 * u);
    c = over(c, s.ink[0], edge(length(o) - (1.2 + 1.3 * h) * (1.0 - u)) * step(u, 0.99));
    return over(c, s.ink[0], edge(l - 4.6 * (1.0 - clamp(t / 0.2, 0.0, 1.0))) * step(t, 0.2));
}

/// A heart drops into the water, comes up again, and rings of its own shape run away from it. Taken
/// back, it sinks. ink: full, line.
fn hearted(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let u = s.p.z / 24.0;
    let up = s.p.w > 0.5;
    let v = at - size * 0.5;
    let line = edge(abs(heart(v, u)) - 0.75 * u);
    if (!up) {
        let k = clamp(t / 0.8, 0.0, 1.0);
        var c = vec4(s.ink[1].rgb, s.ink[1].a * line);
        let big = 1.0 - 0.55 * k;
        let q = v + vec2(sin(k * 7.0 + v.y * 0.2) * 1.4 * k, 0.0) * u;
        c = over(c, s.ink[0], edge(body(q, u, big)) * (1.0 - k) * (1.0 - 0.5 * k));
        // Air that comes up.
        for (var i = 0; i < 3; i++) {
            let b = clamp((t - 0.2 - 0.13 * f32(i)) / 0.5, 0.0, 1.0);
            let o = v - vec2((f32(i) - 1.0) * 4.0 + sin(b * 6.0) * 1.2, 5.0 - 15.0 * b) * u;
            c = over(c, s.ink[0], edge(abs(length(o) - (1.0 + 0.5 * f32(i)) * u) - 0.3 * u) * step(0.01, b) * (1.0 - b));
        }
        return c;
    }
    var c = vec4(s.ink[1].rgb, s.ink[1].a * line * (1.0 - smoothstep(0.1, 0.25, t)));
    for (var i = 0; i < 3; i++) {
        let k = clamp((t - 0.16 - 0.14 * f32(i)) / 0.56, 0.0, 1.0);
        if (k <= 0.0 || k >= 1.0) { continue; }
        let big = 1.0 + 0.85 * eased(k);
        c = over(c, s.ink[0], edge(abs(body(v, u, big)) - (0.75 * (1.0 - k) + 0.12) * u) * (1.0 - k) * 0.9);
    }
    // It goes under for a moment, and bobs until it lies still.
    let k = clamp(t / 0.16, 0.0, 1.0);
    let after = max(t - 0.16, 0.0);
    let big = mix(1.7, 1.0, k * k) * (1.0 - 0.3 * exp(-after * 6.5) * cos(after * 21.0) * step(0.16, t));
    let ray = floor((atan2(v.y, v.x) / (2.0 * PI) + 0.5) * 9.0);
    let h = hash(vec2(ray, 5.0));
    let a = ((ray + 0.5) / 9.0 - 0.5) * 2.0 * PI;
    let b = clamp((t - 0.14) / 0.42, 0.0, 1.0);
    let o = v - vec2(cos(a), sin(a)) * (9.0 + 9.0 * eased(b)) * u;
    c = over(c, s.ink[0], edge(length(o) - (0.9 + 0.9 * h) * (1.0 - b) * u) * step(0.01, b) * step(b, 0.99));
    return over(c, s.ink[0], edge(body(v, u, big)) * smoothstep(0.0, 0.1, t));
}

/// The old page is washed away: a wave runs up the stone, and takes it along when it goes back.
/// ink: the stone.
fn open(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let k = t * t * (3.0 - 2.0 * t);
    let x = at.x / size.x * 6.2;
    let wave = 0.030 * sin(x * 1.3 + 1.0) + 0.018 * sin(x * 3.1 + 5.0 * t) + 0.008 * sin(x * 7.9 - 7.0 * t);
    let front = size.y * (1.12 - 1.26 * k + wave);
    let d = front - at.y;
    if (d > 0.0) { return vec4(s.ink[0].rgb, s.ink[0].a); }
    // Shallow water with foam at its edge.
    let deep = -d / (size.y * (0.12 + 0.34 * (1.0 - t)));
    let foam = smoothstep(0.35, 0.65, cloud(vec2(at.x * 0.045, at.y * 0.09 + 6.0 * t)) + 0.9 * soft(-d, 26.0) - 0.3);
    var c = vec4(mix(s.ink[0].rgb, vec3(1.0), 0.86), edge(-d - 5.0 - 3.0 * sin(x * 9.0)) * 0.9);
    c = over(c, vec4(mix(s.ink[0].rgb, vec3(1.0), 0.8), 1.0), foam * soft(-d, 90.0));
    c.a *= (1.0 - smoothstep(0.75, 1.0, t)) * clamp(1.0 - deep, 0.0, 1.0);
    return over(c, vec4(0.0, 0.0, 0.0, 0.16), soft(deep, 1.0) * (1.0 - t) * 0.6);
}

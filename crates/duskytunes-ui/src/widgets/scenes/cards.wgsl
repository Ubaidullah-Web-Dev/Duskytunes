// Cards: a deck on a table. The ranks are drawn from their outlines, because a card is turned and
// turned over, which letters cannot be.

const ROUNDS_ITSELF = -1;

fn draw(kind: i32, at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    switch kind {
        case 0: { return tapped(at); }
        case 1: { return hearted(at, size); }
        case 2: { return open(at, size); }
        case 4: { return leaf(at, size); }
        case 5: { return spread(at, size); }
        case 6: { return one_suit(at, size); }
        case 7: { return chips(at, size); }
        case 8: { return stack(at, size); }
        case 9: { return chip(at, size); }
        default: { return lattice(at, size); }
    }
}

/// One of the thirteen ranks around its middle. `high`: how high a capital is.
fn rank(p: vec2<f32>, r: i32, high: f32) -> f32 {
    let q = p / high;
    let far = max(abs(q.x) - 0.68, abs(q.y) - 0.72);
    if (far > 0.0) { return (far + 0.08) * high; }
    var d = 1.0e6;
    var inside = false;
    for (var i = BEGINS[r - 1]; i < BEGINS[r]; i++) {
        let c = EDGES[i];
        let e = c.zw - c.xy;
        let w = q - c.xy;
        let v = w - e * clamp(dot(w, e) / dot(e, e), 0.0, 1.0);
        d = min(d, dot(v, v));
        if ((c.y > q.y) != (c.w > q.y) && w.x < e.x * w.y / e.y) { inside = !inside; }
    }
    return select(sqrt(d), -sqrt(d), inside) * high;
}
/// A crown for the three court cards, with as many points as they have rank.
fn crown(p: vec2<f32>, points: f32, r: f32) -> f32 {
    let q = p / r;
    let x = clamp((q.x + 1.0) * 0.5, 0.0, 0.9999) * (points - 1.0);
    let zig = abs(fract(x) - 0.5) * 2.0;
    let top = 0.35 - 1.0 * zig;
    let d = max(max(abs(q.x) - 1.0, q.y - 0.72), (top - q.y) * 0.62);
    let near = round(x) / (points - 1.0) * 2.0 - 1.0;
    return min(d, length(q - vec2(near, -0.78)) - 0.17) * r;
}
/// How dark the lines on the back of a card are. `cell`: how far they are apart.
fn weave(p: vec2<f32>, cell: f32, thick: f32) -> f32 {
    let a = (p.x + p.y) / cell;
    let b = (p.x - p.y) / cell;
    let line = min(abs(fract(a) - 0.5), abs(fract(b) - 0.5)) * cell * 0.7071;
    let dot = (abs(fract(a) - 0.0 - step(0.5, fract(a))) + abs(fract(b) - step(0.5, fract(b)))) * cell * 0.7071;
    return max(edge(line - thick), edge(dot - cell * 0.13));
}

struct Side {
    /// Where on the card, from its middle.
    v: vec2<f32>,
    half: vec2<f32>,
    rank: i32,
    suit: i32,
    /// 0: corners and a frame, 1: with the pips of its rank, 2: only the corners.
    look: i32,
};

/// The face of a card. ink: 0 paper, 1 black, 2 red.
fn front(f: Side) -> vec4<f32> {
    // The card of a film is wider, but its corners are as large as on any other.
    let w = min(f.half.x * 2.0, f.half.y * 1.43);
    let ink = select(s.ink[1], s.ink[2], f.suit % 2 == 1);
    var c = vec4(mix(s.ink[0].rgb, s.ink[1].rgb, 0.035 * (f.v.y / f.half.y * 0.5 + 0.5)), 1.0);
    if (f.rank < 1) { return c; }
    // Both ends of a card are the same.
    let m = select(f.v, -f.v, f.v.y > 0.0) + f.half;
    if (m.x < w * 0.17) {
        if (m.y < w * 0.171) { return over(c, ink, edge(rank(m - vec2(0.088, 0.112) * w, f.rank, w * 0.098))); }
        c = over(c, ink, edge(suit(m - vec2(0.088, 0.228) * w, f.suit, w * 0.046)));
        // The frame begins below it.
        if (m.y < w * 0.30) { return c; }
    }
    if (f.look == 2) { return c; }
    let lines = box(f.v, f.half - vec2(0.139, 0.092) * w, w * 0.008);
    c = over(c, ink, edge(abs(lines) - max(w * 0.0022, 0.45)) * 0.85);
    if (f.look == 0) { return c; }
    // The pips of its rank, half of them at each end. The court has crowns.
    let y = m.y - w * 0.219;
    let x = m.x - f.half.x;
    if (f.rank > 10) {
        return over(c, ink, edge(crown(vec2(x, y), f32(f.rank - 8), w * 0.068)));
    }
    let first = f.v.y < 0.0;
    var n = select(f.rank / 2, (f.rank + 1) / 2, first);
    var big = 0.046;
    if (f.rank == 1) { n = 1; big = 0.074; }
    let step = w * 0.118;
    let i = clamp(round(x / step + f32(n - 1) * 0.5), 0.0, f32(n - 1));
    return over(c, ink, edge(suit(vec2(x - (i - f32(n - 1) * 0.5) * step, y), f.suit, w * big)));
}
/// The back. ink: 0 paper, 3 its colour, 4 the lines on it.
fn back(v: vec2<f32>, half: vec2<f32>) -> vec4<f32> {
    let w = half.x * 2.0;
    let d = box(v, half - w * 0.055, w * 0.03);
    var c = over(vec4(s.ink[0].rgb, 1.0), s.ink[3], edge(d));
    let inner = d + w * 0.045;
    c = over(c, s.ink[4], edge(abs(d + w * 0.022) - max(w * 0.004, 0.4)) * 0.9);
    return over(c, s.ink[4], weave(v, w * 0.115, max(w * 0.003, 0.35)) * edge(inner) * 0.72);
}

/// A card that may be turned and turned over. p: angle, width and height, how far it is turned over
/// (0 to 1), q: rank, suit, how it looks, how far it is lifted. ink: paper, black, red, back and
/// its lines, shadow.
fn leaf(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let half = s.p.yz * 0.5;
    let flat = at - size * 0.5;
    let over_ = cos(PI * s.p.w);
    let thin = max(abs(over_), 0.012);
    var v = turn(flat, s.p.x);
    let round = min(half.x * 0.115, 22.0);
    let lift = s.q.w;
    // The light comes from above, whichever way the card is turned.
    let u = turn(flat - vec2(0.0, 5.0 + 15.0 * lift), s.p.x);
    let soft = 11.0 + 17.0 * lift;
    let dark = box(vec2(u.x, u.y), vec2(half.x * thin, half.y) - soft * 0.35, round);
    var c = vec4(s.ink[5].rgb, s.ink[5].a * (1.0 - smoothstep(-soft * 0.6, soft, dark)));
    v.x = v.x / thin;
    let d = box(v, half, round);
    // Across it is squeezed, so the edge has to be softer there.
    let e = clamp(0.5 - d * s.a.y * mix(1.0, thin, step(abs(v.y) / half.y, abs(v.x) / half.x)), 0.0, 1.0);
    if (e <= 0.0) { return c; }
    var leaf = vec4(0.0);
    if (over_ >= 0.0) {
        leaf = front(Side(v, half, i32(s.q.x), i32(s.q.y), i32(s.q.z)));
    } else {
        leaf = back(vec2(-v.x, v.y), half);
    }
    // It gets darker while it stands on its edge, and has a thin rim.
    leaf = vec4(leaf.rgb * (0.72 + 0.28 * thin), 1.0);
    leaf = over(leaf, vec4(0.0, 0.0, 0.0, 0.16), edge(abs(d + 0.4) - 0.5));
    return over(c, leaf, e * s.ink[0].a);
}

/// A whole deck in one row. Behind the song it lies open, ahead of it closed, and where the song is
/// a card is being turned. p: how far the song is, how strong the pointer is there and where it is,
/// which part of its time a card takes to be turned over. q: where the row begins, how far one is
/// from the next, how many there are, how wide one is. ink: as before.
fn spread(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let n = s.q.z;
    let w = s.q.w;
    let raise = size.y * 0.2;
    let h = size.y - raise - 3.0;
    let half = vec2(w, h) * 0.5;
    let step = s.q.y;
    let now = s.p.x * n;
    let top = clamp(floor((at.x - s.q.x) / step), 0.0, n - 1.0);
    let far = i32(ceil(w / step));
    var c = vec4(0.0);
    var left = 1.0e4;
    var high = 0.0;
    for (var k = 0; k <= min(far, 7); k++) {
        let j = top - f32(k) + 1.0;
        if (j < 0.0 || j > n - 1.0) { continue; }
        let x = s.q.x + step * j;
        // The card that is being turned stands up, and those around the pointer look out.
        let gone = now - j;
        let over_ = clamp(gone / s.p.w, 0.0, 1.0);
        let by = (x + step * 0.5 - s.p.z) / (w * 0.9);
        var up = exp(-by * by) * s.p.y;
        // The one that was turned last stays up until the next.
        up = max(up, smoothstep(0.0, s.p.w, gone) * (1.0 - smoothstep(1.0, 1.0 + s.p.w, gone)) * 0.8);
        let mid = vec2(x + half.x, raise + half.y + 1.0 - raise * up);
        var v = at - mid;
        let squeeze = max(abs(cos(PI * over_)), 0.04);
        v.x = v.x / squeeze;
        let round = clamp(w * 0.1, 2.0, 7.0);
        let d = box(v, half, round);
        let e = edge(max(d, 0.0) * squeeze + min(d, 0.0));
        if (e > 0.0) {
            var leaf = vec4(s.ink[0].rgb, 1.0);
            if (over_ > 0.5) {
                let r = i32(j) % 13 + 1;
                let ink = select(s.ink[1], s.ink[2], i32(j) % 2 == 1);
                let high = min(step * 0.62, h * 0.24);
                let m = v + half - vec2(max(step * 0.5, high * 0.5 + 2.0), high * 0.5 + h * 0.09);
                leaf = over(leaf, ink, edge(rank(m, r, high * select(1.0, 0.8, r == 10))));
                leaf = over(leaf, ink, edge(suit(m - vec2(0.0, high * 1.3), i32(j) % 4, high * 0.46)));
                // The last one lies open completely.
                if (step * 2.4 < w) {
                    let q = -v + half - vec2(max(step * 0.5, high * 0.5 + 2.0), high * 0.5 + h * 0.09);
                    leaf = over(leaf, ink, edge(suit(q - vec2(0.0, high * 0.3), i32(j) % 4, high * 0.46)));
                }
            } else {
                let b = box(v, half - max(w * 0.07, 1.8), round * 0.5);
                leaf = over(leaf, s.ink[3], edge(b));
                leaf = over(leaf, s.ink[4], weave(v, max(w * 0.26, 7.0), 0.4) * edge(b + 1.5) * 0.5);
            }
            // The next card throws its shadow to this one, but only as far as it lies beside it.
            let beside = max(high - h * 0.5 - at.y, at.y - high - h * 0.5);
            let near = clamp(max(left - at.x, beside) / 7.0, 0.0, 1.0);
            leaf = vec4(leaf.rgb * (0.62 + 0.38 * near) * (0.8 + 0.2 * squeeze), 1.0);
            leaf = over(leaf, vec4(0.0, 0.0, 0.0, 0.3), edge(abs(d + 0.3) - 0.4));
            c = over(leaf, c, 1.0) * vec4(1.0, 1.0, 1.0, 0.0)
                + vec4(0.0, 0.0, 0.0, c.a + e * (1.0 - c.a));
            if (c.a > 0.995) { break; }
        }
        left = mid.x - half.x * squeeze;
        high = mid.y;
    }
    return c;
}

/// A single suit. p: which one, angle, how far it is squeezed. ink: fill, edge.
fn one_suit(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    var v = turn(at - size * 0.5, s.p.y);
    let k = max(1.0 - s.p.z, 0.05);
    v.x = v.x / k;
    let d = suit(v, i32(s.p.x), size.y * 0.42) * mix(k, 1.0, 0.5);
    let c = over(vec4(0.0), s.ink[1], edge(d - 1.5));
    return over(c, s.ink[0], edge(d));
}

/// A pile of chips, seen from the side. p: how high one is, how much of it is there. ink: chips,
/// marks on them, the one on top.
fn chips(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let n = max(round(size.y / s.p.x), 1.0);
    let h = size.y / n;
    let i = floor((size.y - at.y) / h);
    let y = size.y - (i + 0.5) * h;
    // Nobody piles them up quite straight.
    let by = (hash(vec2(i, 3.0 + s.p.y)) - 0.5) * min(size.x * 0.07, 3.0) * step(0.5, i);
    let v = at - vec2(size.x * 0.5 + by, y);
    let half = vec2(size.x * 0.5 - 2.0, h * 0.5 - 0.5);
    let d = box(v, half, min(h * 0.32, 3.0));
    let ink = select(s.ink[0], s.ink[2], i >= n - 1.0);
    var c = over(vec4(0.0), ink, edge(d));
    // The marks go around the edge, so they are narrower at the sides.
    let turned_ = asin(clamp(v.x / half.x, -1.0, 1.0)) / PI + 0.5 + hash(vec2(i, 8.0)) * 0.3;
    let mark = smoothstep(0.30, 0.34, abs(fract(turned_ * 2.5) - 0.5));
    c = over(c, s.ink[1], mark * edge(max(d, abs(v.y) - h * 0.26)));
    return vec4(c.rgb * (1.0 - 0.28 * smoothstep(0.0, 1.0, abs(v.x) / half.x)), c.a);
}

/// Two thin lines with a small card on them. p: from, to, where the card is, touched; q: upright,
/// where it rests or below 0, how full it is. ink: done, line, paper, red, black, shadow.
fn stack(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let up = s.q.x > 0.5;
    let v = select(at, vec2(size.y - at.y, at.x), up);
    let mid = select(size.y, size.x, up) * 0.5;
    let lo = s.p.x;
    let hi = s.p.y;
    let y = v.y - mid;
    let x = s.p.z;
    let k = s.p.w;
    // Two lines like the frame of a card, open at the card itself.
    let along = max(lo - v.x, v.x - hi);
    var c = over(vec4(0.0), s.ink[1], edge(max(abs(abs(y) - 2.4) - 0.6, along)));
    c = over(c, s.ink[1], edge(max(abs(y) - 3.0, min(abs(v.x - lo), abs(v.x - hi)) - 0.6)));
    let rest = select(lo, s.q.y, s.q.y >= 0.0);
    let done = max(min(rest, x) - v.x, v.x - max(rest, x));
    c = over(c, s.ink[0], edge(max(abs(y) - 3.0, done)));
    let q = vec2(v.x - x, y);
    // Upright sliders turn the whole picture, the card itself stays as it is.
    let p = turn(select(q, vec2(q.y, -q.x), up), 0.14 * k * select(1.0, 0.0, up));
    let half = select(vec2(6.6, 9.6), vec2(9.6, 6.6), up) * (1.0 + 0.1 * k);
    c = over(c, s.ink[5], (1.0 - smoothstep(-2.0, 4.0, box(p - vec2(0.0, 1.8), half, 2.6))) * 0.55);
    let d = box(p, half, 2.4);
    c = over(c, s.ink[2], edge(d));
    c = over(c, vec4(0.0, 0.0, 0.0, 0.2), edge(abs(d) - 0.4));
    let n = i32(clamp(s.q.z * 4.0, 0.0, 3.0));
    return over(c, select(s.ink[4], s.ink[3], n % 2 == 1), edge(suit(p, n, 4.6)));
}

/// A chip from above. p: how far it is turned, touched. ink: its colour, marks, middle, line.
fn chip(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let r = size.y * 0.5 - 3.0;
    let half = vec2(size.x * 0.5 - 3.0, r);
    let p = at - size * 0.5;
    // It may be longer than it is high, so that a word has room on it.
    let q = vec2(max(abs(p.x) - (half.x - r), 0.0), p.y);
    let d = length(q) - r;
    let shade = box(p - vec2(0.0, 2.5), half, r);
    var c = vec4(0.0, 0.0, 0.0, 0.34 * (1.0 - smoothstep(-3.0, 3.0, shade)));
    c = over(c, s.ink[0], edge(d));
    // Marks around the rim, in even steps all the way around.
    let straight = 2.0 * (half.x - r);
    let all = 2.0 * straight + 2.0 * PI * r;
    var far = 0.0;
    if (abs(p.x) <= half.x - r) {
        far = select(straight * 0.5 + PI * r + straight * 0.5 - p.x, p.x, p.y < 0.0);
    } else {
        let a = atan2(p.x - sign(p.x) * (half.x - r), -p.y);
        far = select(1.5 * straight + PI * r + (PI + a) * r, straight * 0.5 + a * r, p.x > 0.0);
    }
    let n = round(all / (r * 1.05));
    let part = abs(fract(far / all * n + s.p.x) - 0.5) * all / n;
    c = over(c, s.ink[1], edge(max(max(d, -d - r * 0.24), r * 0.17 - (all / n * 0.5 - part))) );
    c = over(c, s.ink[3], edge(abs(d + r * 0.33) - 0.7) * 0.9);
    return over(c, s.ink[2], edge(d + r * 0.4));
}

/// The pattern of the backs, to fill something with. p: how far the lines are apart, a frame that
/// far inside. ink: ground, lines.
fn lattice(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let v = at - size * 0.5;
    var c = over(vec4(0.0), s.ink[0], 1.0);
    let d = box(v, size * 0.5 - s.p.y, 2.0);
    c = over(c, s.ink[1], edge(abs(d) - 0.6) * step(0.1, s.p.y));
    return over(c, s.ink[1], weave(v, s.p.x, 0.5) * edge(d + s.p.x * 0.12 * step(0.1, s.p.y)) * 0.6);
}

// ---- what happens ----

/// The four suits jump out from under the pointer and fall back.
fn tapped(at: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let v = at - s.p.zw;
    var c = vec4(0.0);
    for (var i = 0; i < 4; i++) {
        let a = -2.55 + 0.67 * f32(i) + 0.2 * (hash(vec2(f32(i), 5.0)) - 0.5);
        let far = 30.0 * (1.0 - pow(1.0 - t, 2.4));
        let to = vec2(cos(a), sin(a)) * far + vec2(0.0, 26.0 * t * t);
        let r = 5.2 * sin(PI * clamp(t * 0.86 + 0.1, 0.0, 1.0));
        let q = turn(v - to, (f32(i) - 1.5) * t * 1.6);
        c = over(c, s.ink[select(0, 1, i % 2 == 1)], edge(suit(q, i, r)) * (1.0 - smoothstep(0.62, 1.0, t)));
    }
    return c;
}

/// The heart is turned over like a card: outside it has only its line, inside it is full.
fn hearted(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let u = s.p.z / 24.0;
    let up = s.p.w > 0.5;
    var v = at - size * 0.5;
    let go = 1.0 - pow(1.0 - min(t / 0.62, 1.0), 2.4);
    let k = select(1.0 - go, go, up);
    // It jumps up while it turns.
    v.y += 5.0 * u * sin(PI * min(t / 0.62, 1.0));
    let thin = max(abs(cos(PI * k)), 0.05);
    let q = vec2(v.x / thin, v.y);
    let line = edge((abs(heart(q, u)) - 0.75 * u) * mix(thin, 1.0, 0.4));
    var c = over(vec4(0.0), s.ink[1], line * step(k, 0.5));
    c = over(c, s.ink[0], edge(body(q, u, 1.0) * mix(thin, 1.0, 0.4)) * step(0.5, k));
    if (!up) { return c; }
    // Small ones are dealt to all sides.
    for (var i = 0; i < 6; i++) {
        let a = (f32(i) + 0.5) / 6.0 * 2.0 * PI;
        let e = clamp((t - 0.3) / 0.6, 0.0, 1.0);
        let to = vec2(sin(a), -cos(a)) * u * (9.0 + 9.0 * (1.0 - pow(1.0 - e, 2.5)));
        let r = 2.6 * u * sin(PI * e);
        c = over(c, s.ink[2], edge(suit(turn(at - size * 0.5 - to, a), 1, max(r, 0.01))) * step(0.01, e) * step(e, 0.99));
    }
    return c;
}

/// Cards are dealt across the page in a wave, and each takes a piece of the old page with it.
fn open(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let n = max(round(size.x / 230.0), 3.0);
    let cell = vec2(size.x / n, size.x / n * 1.4);
    let i = floor(at / cell);
    let late = (i.x / n + i.y * cell.y / size.y) * 0.5;
    let k = clamp((t - late * 0.56) / 0.44, 0.0, 1.0);
    let e = k * k * (3.0 - 2.0 * k);
    var v = at - (i + 0.5) * cell;
    let thin = max(abs(cos(PI * 0.5 * e)), 0.001);
    v.x = v.x / thin;
    let half = cell * 0.5;
    let d = max(abs(v.x) - half.x, abs(v.y) - half.y);
    if (d > 0.0 || e >= 1.0) { return vec4(0.0); }
    var c = s.ink[0];
    let inner = box(v, half - 9.0, 5.0);
    c = over(c, s.ink[1], edge(abs(inner) - 0.7) * min(e * 3.0, 1.0));
    return over(c, s.ink[1], weave(v, 26.0, 0.5) * edge(inner + 5.0) * 0.6 * min(e * 3.0, 1.0));
}
// Made by a script from the outlines of Gloock: the edges of A, 2 to 10, J, Q and K. A capital is one
// high, and zero is its middle.
const BEGINS = array<i32, 14>(0, 25, 53, 101, 120, 165, 216, 233, 298, 351, 413, 430, 485, 520);
const EDGES = array<vec4<f32>, 520>(
    vec4(-0.490, 0.500, -0.490, 0.487), vec4(-0.490, 0.487, -0.422, 0.446),
    vec4(-0.422, 0.446, -0.365, 0.363), vec4(-0.365, 0.363, -0.003, -0.520),
    vec4(-0.003, -0.520, 0.009, -0.520), vec4(0.009, -0.520, 0.396, 0.422),
    vec4(0.396, 0.422, 0.439, 0.471), vec4(0.439, 0.471, 0.490, 0.487),
    vec4(0.490, 0.487, 0.490, 0.500), vec4(0.490, 0.500, 0.063, 0.500),
    vec4(0.063, 0.500, 0.063, 0.487), vec4(0.063, 0.487, 0.131, 0.470),
    vec4(0.131, 0.470, 0.149, 0.450), vec4(0.149, 0.450, 0.156, 0.388),
    vec4(0.156, 0.388, 0.063, 0.149), vec4(0.063, 0.149, -0.258, 0.149),
    vec4(-0.258, 0.149, -0.343, 0.372), vec4(-0.343, 0.372, -0.341, 0.406),
    vec4(-0.341, 0.406, -0.303, 0.464), vec4(-0.303, 0.464, -0.230, 0.487),
    vec4(-0.230, 0.487, -0.230, 0.500), vec4(-0.230, 0.500, -0.490, 0.500),
    vec4(-0.251, 0.132, 0.057, 0.132), vec4(0.057, 0.132, -0.095, -0.252),
    vec4(-0.095, -0.252, -0.251, 0.132), vec4(-0.319, 0.500, -0.065, 0.097),
    vec4(-0.065, 0.097, 0.068, -0.167), vec4(0.068, -0.167, 0.098, -0.278),
    vec4(0.098, -0.278, 0.098, -0.376), vec4(0.098, -0.376, 0.069, -0.453),
    vec4(0.069, -0.453, 0.017, -0.496), vec4(0.017, -0.496, -0.050, -0.497),
    vec4(-0.050, -0.497, -0.116, -0.463), vec4(-0.116, -0.463, -0.176, -0.400),
    vec4(-0.176, -0.400, -0.224, -0.316), vec4(-0.224, -0.316, -0.251, -0.221),
    vec4(-0.251, -0.221, -0.264, -0.221), vec4(-0.264, -0.221, -0.221, -0.499),
    vec4(-0.221, -0.499, 0.072, -0.515), vec4(0.072, -0.515, 0.172, -0.488),
    vec4(0.172, -0.488, 0.246, -0.438), vec4(0.246, -0.438, 0.292, -0.371),
    vec4(0.292, -0.371, 0.308, -0.292), vec4(0.308, -0.292, 0.290, -0.196),
    vec4(0.290, -0.196, 0.238, -0.101), vec4(0.238, -0.101, 0.160, -0.003),
    vec4(0.160, -0.003, -0.184, 0.324), vec4(-0.184, 0.324, 0.240, 0.316),
    vec4(0.240, 0.316, 0.274, 0.297), vec4(0.274, 0.297, 0.305, 0.201),
    vec4(0.305, 0.201, 0.319, 0.201), vec4(0.319, 0.201, 0.269, 0.500),
    vec4(0.269, 0.500, -0.319, 0.500), vec4(-0.107, 0.517, -0.271, 0.500),
    vec4(-0.271, 0.500, -0.313, 0.201), vec4(-0.313, 0.201, -0.300, 0.201),
    vec4(-0.300, 0.201, -0.276, 0.308), vec4(-0.276, 0.308, -0.234, 0.397),
    vec4(-0.234, 0.397, -0.178, 0.461), vec4(-0.178, 0.461, -0.112, 0.494),
    vec4(-0.112, 0.494, -0.040, 0.494), vec4(-0.040, 0.494, 0.025, 0.458),
    vec4(0.025, 0.458, 0.076, 0.390), vec4(0.076, 0.390, 0.110, 0.297),
    vec4(0.110, 0.297, 0.121, 0.185), vec4(0.121, 0.185, 0.101, 0.047),
    vec4(0.101, 0.047, 0.042, -0.040), vec4(0.042, -0.040, 0.002, -0.062),
    vec4(0.002, -0.062, -0.081, -0.066), vec4(-0.081, -0.066, -0.156, -0.039),
    vec4(-0.156, -0.039, -0.156, -0.052), vec4(-0.156, -0.052, -0.047, -0.154),
    vec4(-0.047, -0.154, 0.016, -0.259), vec4(0.016, -0.259, 0.036, -0.379),
    vec4(0.036, -0.379, 0.027, -0.448), vec4(0.027, -0.448, 0.001, -0.487),
    vec4(0.001, -0.487, -0.043, -0.500), vec4(-0.043, -0.500, -0.097, -0.492),
    vec4(-0.097, -0.492, -0.147, -0.467), vec4(-0.147, -0.467, -0.230, -0.369),
    vec4(-0.230, -0.369, -0.275, -0.221), vec4(-0.275, -0.221, -0.288, -0.221),
    vec4(-0.288, -0.221, -0.245, -0.500), vec4(-0.245, -0.500, 0.027, -0.516),
    vec4(0.027, -0.516, 0.111, -0.499), vec4(0.111, -0.499, 0.176, -0.464),
    vec4(0.176, -0.464, 0.220, -0.415), vec4(0.220, -0.415, 0.231, -0.326),
    vec4(0.231, -0.326, 0.206, -0.271), vec4(0.206, -0.271, 0.159, -0.219),
    vec4(0.159, -0.219, 0.020, -0.137), vec4(0.020, -0.137, 0.125, -0.128),
    vec4(0.125, -0.128, 0.171, -0.108), vec4(0.171, -0.108, 0.247, -0.042),
    vec4(0.247, -0.042, 0.296, 0.055), vec4(0.296, 0.055, 0.313, 0.176),
    vec4(0.313, 0.176, 0.292, 0.302), vec4(0.292, 0.302, 0.265, 0.356),
    vec4(0.265, 0.356, 0.186, 0.444), vec4(0.186, 0.444, 0.077, 0.500),
    vec4(0.077, 0.500, -0.107, 0.517), vec4(-0.093, 0.499, -0.090, 0.485),
    vec4(-0.090, 0.485, -0.035, 0.473), vec4(-0.035, 0.473, 0.013, 0.412),
    vec4(0.013, 0.412, 0.017, 0.277), vec4(0.017, 0.277, -0.371, 0.277),
    vec4(-0.371, 0.277, 0.205, -0.527), vec4(0.205, -0.527, 0.218, -0.527),
    vec4(0.218, -0.527, 0.218, 0.111), vec4(0.218, 0.111, 0.371, 0.111),
    vec4(0.371, 0.111, 0.371, 0.277), vec4(0.371, 0.277, 0.218, 0.277),
    vec4(0.218, 0.277, 0.231, 0.434), vec4(0.231, 0.434, 0.269, 0.472),
    vec4(0.269, 0.472, 0.325, 0.485), vec4(0.325, 0.485, 0.329, 0.499),
    vec4(0.329, 0.499, -0.093, 0.499), vec4(-0.245, 0.111, 0.017, 0.111),
    vec4(0.017, 0.111, 0.017, -0.249), vec4(0.017, -0.249, -0.245, 0.111),
    vec4(-0.053, 0.519, -0.273, 0.500), vec4(-0.273, 0.500, -0.316, 0.201),
    vec4(-0.316, 0.201, -0.302, 0.201), vec4(-0.302, 0.201, -0.278, 0.312),
    vec4(-0.278, 0.312, -0.236, 0.400), vec4(-0.236, 0.400, -0.179, 0.462),
    vec4(-0.179, 0.462, -0.113, 0.495), vec4(-0.113, 0.495, -0.038, 0.494),
    vec4(-0.038, 0.494, 0.029, 0.457), vec4(0.029, 0.457, 0.080, 0.389),
    vec4(0.080, 0.389, 0.113, 0.295), vec4(0.113, 0.295, 0.124, 0.184),
    vec4(0.124, 0.184, 0.100, 0.025), vec4(0.100, 0.025, 0.030, -0.083),
    vec4(0.030, -0.083, -0.017, -0.111), vec4(-0.017, -0.111, -0.073, -0.120),
    vec4(-0.073, -0.120, -0.148, -0.105), vec4(-0.148, -0.105, -0.220, -0.062),
    vec4(-0.220, -0.062, -0.286, 0.003), vec4(-0.286, 0.003, -0.221, -0.529),
    vec4(-0.221, -0.529, -0.134, -0.475), vec4(-0.134, -0.475, -0.044, -0.443),
    vec4(-0.044, -0.443, 0.047, -0.432), vec4(0.047, -0.432, 0.132, -0.443),
    vec4(0.132, -0.443, 0.211, -0.475), vec4(0.211, -0.475, 0.282, -0.528),
    vec4(0.282, -0.528, 0.282, -0.513), vec4(0.282, -0.513, 0.169, -0.383),
    vec4(0.169, -0.383, 0.037, -0.301), vec4(0.037, -0.301, -0.031, -0.280),
    vec4(-0.031, -0.280, -0.145, -0.276), vec4(-0.145, -0.276, -0.232, -0.300),
    vec4(-0.232, -0.300, -0.256, -0.107), vec4(-0.256, -0.107, -0.020, -0.141),
    vec4(-0.020, -0.141, 0.107, -0.123), vec4(0.107, -0.123, 0.160, -0.101),
    vec4(0.160, -0.101, 0.247, -0.033), vec4(0.247, -0.033, 0.302, 0.063),
    vec4(0.302, 0.063, 0.316, 0.119), vec4(0.316, 0.119, 0.315, 0.244),
    vec4(0.315, 0.244, 0.300, 0.303), vec4(0.300, 0.303, 0.240, 0.404),
    vec4(0.240, 0.404, 0.145, 0.476), vec4(0.145, 0.476, 0.086, 0.500),
    vec4(0.086, 0.500, -0.053, 0.519), vec4(0.030, 0.519, -0.083, 0.503),
    vec4(-0.083, 0.503, -0.134, 0.483), vec4(-0.134, 0.483, -0.222, 0.421),
    vec4(-0.222, 0.421, -0.290, 0.333), vec4(-0.290, 0.333, -0.338, 0.220),
    vec4(-0.338, 0.220, -0.363, 0.085), vec4(-0.363, 0.085, -0.353, -0.138),
    vec4(-0.353, -0.138, -0.287, -0.324), vec4(-0.287, -0.324, -0.175, -0.453),
    vec4(-0.175, -0.453, -0.076, -0.502), vec4(-0.076, -0.502, -0.021, -0.515),
    vec4(-0.021, -0.515, 0.286, -0.500), vec4(0.286, -0.500, 0.320, -0.221),
    vec4(0.320, -0.221, 0.307, -0.221), vec4(0.307, -0.221, 0.285, -0.321),
    vec4(0.285, -0.321, 0.216, -0.437), vec4(0.216, -0.437, 0.152, -0.484),
    vec4(0.152, -0.484, 0.080, -0.500), vec4(0.080, -0.500, 0.020, -0.485),
    vec4(0.020, -0.485, -0.034, -0.443), vec4(-0.034, -0.443, -0.080, -0.375),
    vec4(-0.080, -0.375, -0.115, -0.283), vec4(-0.115, -0.283, -0.149, -0.043),
    vec4(-0.149, -0.043, -0.089, -0.095), vec4(-0.089, -0.095, -0.006, -0.129),
    vec4(-0.006, -0.129, 0.086, -0.141), vec4(0.086, -0.141, 0.190, -0.124),
    vec4(0.190, -0.124, 0.234, -0.101), vec4(0.234, -0.101, 0.304, -0.034),
    vec4(0.304, -0.034, 0.348, 0.059), vec4(0.348, 0.059, 0.363, 0.172),
    vec4(0.363, 0.172, 0.344, 0.301), vec4(0.344, 0.301, 0.320, 0.357),
    vec4(0.320, 0.357, 0.249, 0.445), vec4(0.249, 0.445, 0.151, 0.500),
    vec4(0.151, 0.500, 0.030, 0.519), vec4(0.043, 0.495, 0.094, 0.459),
    vec4(0.094, 0.459, 0.135, 0.392), vec4(0.135, 0.392, 0.162, 0.304),
    vec4(0.162, 0.304, 0.171, 0.205), vec4(0.171, 0.205, 0.161, 0.103),
    vec4(0.161, 0.103, 0.131, 0.018), vec4(0.131, 0.018, 0.085, -0.045),
    vec4(0.085, -0.045, 0.025, -0.078), vec4(0.025, -0.078, -0.059, -0.075),
    vec4(-0.059, -0.075, -0.149, -0.016), vec4(-0.149, -0.016, -0.139, 0.237),
    vec4(-0.139, 0.237, -0.091, 0.413), vec4(-0.091, 0.413, -0.054, 0.467),
    vec4(-0.054, 0.467, -0.010, 0.496), vec4(-0.010, 0.496, 0.043, 0.495),
    vec4(-0.176, 0.500, -0.150, 0.275), vec4(-0.150, 0.275, -0.105, 0.125),
    vec4(-0.105, 0.125, -0.041, -0.020), vec4(-0.041, -0.020, 0.041, -0.155),
    vec4(0.041, -0.155, 0.191, -0.325), vec4(0.191, -0.325, -0.264, -0.315),
    vec4(-0.264, -0.315, -0.290, -0.298), vec4(-0.290, -0.298, -0.316, -0.221),
    vec4(-0.316, -0.221, -0.329, -0.221), vec4(-0.329, -0.221, -0.292, -0.500),
    vec4(-0.292, -0.500, 0.329, -0.500), vec4(0.329, -0.500, 0.203, -0.301),
    vec4(0.203, -0.301, 0.135, -0.147), vec4(0.135, -0.147, 0.082, 0.025),
    vec4(0.082, 0.025, 0.045, 0.211), vec4(0.045, 0.211, 0.023, 0.500),
    vec4(0.023, 0.500, -0.176, 0.500), vec4(-0.070, 0.514, -0.134, 0.500),
    vec4(-0.134, 0.500, -0.243, 0.445), vec4(-0.243, 0.445, -0.321, 0.359),
    vec4(-0.321, 0.359, -0.346, 0.307), vec4(-0.346, 0.307, -0.367, 0.185),
    vec4(-0.367, 0.185, -0.358, 0.101), vec4(-0.358, 0.101, -0.331, 0.026),
    vec4(-0.331, 0.026, -0.285, -0.039), vec4(-0.285, -0.039, -0.224, -0.090),
    vec4(-0.224, -0.090, -0.150, -0.125), vec4(-0.150, -0.125, -0.063, -0.144),
    vec4(-0.063, -0.144, -0.196, -0.176), vec4(-0.196, -0.176, -0.284, -0.242),
    vec4(-0.284, -0.242, -0.315, -0.332), vec4(-0.315, -0.332, -0.297, -0.403),
    vec4(-0.297, -0.403, -0.244, -0.457), vec4(-0.244, -0.457, -0.163, -0.496),
    vec4(-0.163, -0.496, -0.059, -0.516), vec4(-0.059, -0.516, 0.060, -0.516),
    vec4(0.060, -0.516, 0.165, -0.495), vec4(0.165, -0.495, 0.246, -0.456),
    vec4(0.246, -0.456, 0.297, -0.400), vec4(0.297, -0.400, 0.315, -0.331),
    vec4(0.315, -0.331, 0.284, -0.241), vec4(0.284, -0.241, 0.196, -0.176),
    vec4(0.196, -0.176, 0.063, -0.144), vec4(0.063, -0.144, 0.176, -0.115),
    vec4(0.176, -0.115, 0.224, -0.089), vec4(0.224, -0.089, 0.301, -0.019),
    vec4(0.301, -0.019, 0.350, 0.075), vec4(0.350, 0.075, 0.367, 0.187),
    vec4(0.367, 0.187, 0.346, 0.308), vec4(0.346, 0.308, 0.286, 0.407),
    vec4(0.286, 0.407, 0.192, 0.477), vec4(0.192, 0.477, 0.070, 0.514),
    vec4(0.070, 0.514, -0.070, 0.514), vec4(0.028, -0.159, 0.073, -0.203),
    vec4(0.073, -0.203, 0.097, -0.282), vec4(0.097, -0.282, 0.097, -0.381),
    vec4(0.097, -0.381, 0.073, -0.458), vec4(0.073, -0.458, 0.028, -0.500),
    vec4(0.028, -0.500, -0.028, -0.500), vec4(-0.028, -0.500, -0.073, -0.458),
    vec4(-0.073, -0.458, -0.097, -0.382), vec4(-0.097, -0.382, -0.097, -0.283),
    vec4(-0.097, -0.283, -0.073, -0.203), vec4(-0.073, -0.203, -0.028, -0.159),
    vec4(-0.028, -0.159, 0.028, -0.159), vec4(0.030, 0.493, 0.081, 0.457),
    vec4(0.081, 0.457, 0.121, 0.388), vec4(0.121, 0.388, 0.147, 0.291),
    vec4(0.147, 0.291, 0.156, 0.172), vec4(0.156, 0.172, 0.137, 0.009),
    vec4(0.137, 0.009, 0.081, -0.099), vec4(0.081, -0.099, 0.043, -0.127),
    vec4(0.043, -0.127, 0.000, -0.136), vec4(0.000, -0.136, -0.043, -0.127),
    vec4(-0.043, -0.127, -0.081, -0.099), vec4(-0.081, -0.099, -0.137, 0.009),
    vec4(-0.137, 0.009, -0.156, 0.172), vec4(-0.156, 0.172, -0.147, 0.291),
    vec4(-0.147, 0.291, -0.121, 0.388), vec4(-0.121, 0.388, -0.081, 0.457),
    vec4(-0.081, 0.457, -0.029, 0.493), vec4(-0.029, 0.493, 0.030, 0.493),
    vec4(-0.037, 0.519, -0.286, 0.500), vec4(-0.286, 0.500, -0.321, 0.221),
    vec4(-0.321, 0.221, -0.303, 0.221), vec4(-0.303, 0.221, -0.281, 0.319),
    vec4(-0.281, 0.319, -0.240, 0.403), vec4(-0.240, 0.403, -0.184, 0.463),
    vec4(-0.184, 0.463, -0.117, 0.496), vec4(-0.117, 0.496, -0.020, 0.485),
    vec4(-0.020, 0.485, 0.034, 0.443), vec4(0.034, 0.443, 0.079, 0.375),
    vec4(0.079, 0.375, 0.115, 0.283), vec4(0.115, 0.283, 0.149, 0.043),
    vec4(0.149, 0.043, 0.089, 0.095), vec4(0.089, 0.095, 0.006, 0.129),
    vec4(0.006, 0.129, -0.086, 0.141), vec4(-0.086, 0.141, -0.188, 0.124),
    vec4(-0.188, 0.124, -0.271, 0.074), vec4(-0.271, 0.074, -0.304, 0.038),
    vec4(-0.304, 0.038, -0.350, -0.055), vec4(-0.350, -0.055, -0.366, -0.171),
    vec4(-0.366, -0.171, -0.346, -0.301), vec4(-0.346, -0.301, -0.322, -0.357),
    vec4(-0.322, -0.357, -0.248, -0.445), vec4(-0.248, -0.445, -0.144, -0.500),
    vec4(-0.144, -0.500, -0.019, -0.519), vec4(-0.019, -0.519, 0.093, -0.504),
    vec4(0.093, -0.504, 0.187, -0.460), vec4(0.187, -0.460, 0.264, -0.387),
    vec4(0.264, -0.387, 0.321, -0.288), vec4(0.321, -0.288, 0.355, -0.165),
    vec4(0.355, -0.165, 0.366, -0.019), vec4(0.366, -0.019, 0.353, 0.133),
    vec4(0.353, 0.133, 0.316, 0.265), vec4(0.316, 0.265, 0.257, 0.372),
    vec4(0.257, 0.372, 0.176, 0.452), vec4(0.176, 0.452, 0.078, 0.502),
    vec4(0.078, 0.502, -0.037, 0.519), vec4(0.007, 0.083, 0.059, 0.075),
    vec4(0.059, 0.075, 0.149, 0.016), vec4(0.149, 0.016, 0.148, -0.141),
    vec4(0.148, -0.141, 0.129, -0.291), vec4(0.129, -0.291, 0.094, -0.404),
    vec4(0.094, -0.404, 0.044, -0.476), vec4(0.044, -0.476, 0.013, -0.494),
    vec4(0.013, -0.494, -0.049, -0.496), vec4(-0.049, -0.496, -0.099, -0.463),
    vec4(-0.099, -0.463, -0.138, -0.402), vec4(-0.138, -0.402, -0.164, -0.317),
    vec4(-0.164, -0.317, -0.173, -0.212), vec4(-0.173, -0.212, -0.151, -0.059),
    vec4(-0.151, -0.059, -0.087, 0.047), vec4(-0.087, 0.047, -0.043, 0.074),
    vec4(-0.043, 0.074, 0.007, 0.083), vec4(-0.610, 0.500, -0.610, 0.487),
    vec4(-0.610, 0.487, -0.553, 0.474), vec4(-0.553, 0.474, -0.505, 0.410),
    vec4(-0.505, 0.410, -0.503, -0.167), vec4(-0.503, -0.167, -0.523, -0.272),
    vec4(-0.523, -0.272, -0.560, -0.293), vec4(-0.560, -0.293, -0.630, -0.303),
    vec4(-0.630, -0.303, -0.630, -0.319), vec4(-0.630, -0.319, -0.554, -0.327),
    vec4(-0.554, -0.327, -0.473, -0.355), vec4(-0.473, -0.355, -0.403, -0.399),
    vec4(-0.403, -0.399, -0.346, -0.458), vec4(-0.346, -0.458, -0.310, -0.527),
    vec4(-0.310, -0.527, -0.297, -0.527), vec4(-0.297, -0.527, -0.293, 0.410),
    vec4(-0.293, 0.410, -0.246, 0.474), vec4(-0.246, 0.474, -0.190, 0.487),
    vec4(-0.190, 0.487, -0.189, 0.500), vec4(-0.189, 0.500, -0.610, 0.500),
    vec4(0.126, 0.502, 0.030, 0.453), vec4(0.030, 0.453, -0.047, 0.376),
    vec4(-0.047, 0.376, -0.106, 0.272), vec4(-0.106, 0.272, -0.141, 0.147),
    vec4(-0.141, 0.147, -0.153, 0.000), vec4(-0.153, 0.000, -0.141, -0.147),
    vec4(-0.141, -0.147, -0.106, -0.272), vec4(-0.106, -0.272, -0.047, -0.376),
    vec4(-0.047, -0.376, 0.030, -0.453), vec4(0.030, -0.453, 0.126, -0.502),
    vec4(0.126, -0.502, 0.298, -0.515), vec4(0.298, -0.515, 0.352, -0.502),
    vec4(0.352, -0.502, 0.448, -0.453), vec4(0.448, -0.453, 0.525, -0.376),
    vec4(0.525, -0.376, 0.583, -0.272), vec4(0.583, -0.272, 0.618, -0.147),
    vec4(0.618, -0.147, 0.630, 0.000), vec4(0.630, 0.000, 0.618, 0.147),
    vec4(0.618, 0.147, 0.583, 0.272), vec4(0.583, 0.272, 0.525, 0.376),
    vec4(0.525, 0.376, 0.448, 0.453), vec4(0.448, 0.453, 0.352, 0.502),
    vec4(0.352, 0.502, 0.298, 0.515), vec4(0.298, 0.515, 0.126, 0.502),
    vec4(0.264, 0.495, 0.310, 0.463), vec4(0.310, 0.463, 0.349, 0.402),
    vec4(0.349, 0.402, 0.400, 0.203), vec4(0.400, 0.203, 0.411, -0.074),
    vec4(0.411, -0.074, 0.379, -0.317), vec4(0.379, -0.317, 0.349, -0.404),
    vec4(0.349, -0.404, 0.310, -0.465), vec4(0.310, -0.465, 0.264, -0.497),
    vec4(0.264, -0.497, 0.205, -0.494), vec4(0.205, -0.494, 0.174, -0.473),
    vec4(0.174, -0.473, 0.122, -0.390), vec4(0.122, -0.390, 0.086, -0.263),
    vec4(0.086, -0.263, 0.067, -0.097), vec4(0.067, -0.097, 0.067, 0.093),
    vec4(0.067, 0.093, 0.086, 0.259), vec4(0.086, 0.259, 0.122, 0.388),
    vec4(0.122, 0.388, 0.174, 0.471), vec4(0.174, 0.471, 0.205, 0.492),
    vec4(0.205, 0.492, 0.264, 0.495), vec4(-0.215, 0.749, -0.216, 0.737),
    vec4(-0.216, 0.737, -0.181, 0.725), vec4(-0.181, 0.725, -0.127, 0.645),
    vec4(-0.127, 0.645, -0.097, 0.505), vec4(-0.097, 0.505, -0.097, -0.410),
    vec4(-0.097, -0.410, -0.144, -0.474), vec4(-0.144, -0.474, -0.203, -0.487),
    vec4(-0.203, -0.487, -0.203, -0.500), vec4(-0.203, -0.500, 0.216, -0.500),
    vec4(0.216, -0.500, 0.216, -0.487), vec4(0.216, -0.487, 0.159, -0.474),
    vec4(0.159, -0.474, 0.111, -0.410), vec4(0.111, -0.410, 0.103, 0.476),
    vec4(0.103, 0.476, 0.067, 0.580), vec4(0.067, 0.580, -0.001, 0.664),
    vec4(-0.001, 0.664, -0.097, 0.721), vec4(-0.097, 0.721, -0.215, 0.749),
    vec4(0.319, 0.712, 0.132, 0.687), vec4(0.132, 0.687, -0.059, 0.612),
    vec4(-0.059, 0.612, -0.233, 0.492), vec4(-0.233, 0.492, -0.339, 0.452),
    vec4(-0.339, 0.452, -0.430, 0.393), vec4(-0.430, 0.393, -0.505, 0.316),
    vec4(-0.505, 0.316, -0.560, 0.223), vec4(-0.560, 0.223, -0.594, 0.116),
    vec4(-0.594, 0.116, -0.605, -0.004), vec4(-0.605, -0.004, -0.575, -0.194),
    vec4(-0.575, -0.194, -0.538, -0.275), vec4(-0.538, -0.275, -0.425, -0.406),
    vec4(-0.425, -0.406, -0.267, -0.490), vec4(-0.267, -0.490, -0.174, -0.512),
    vec4(-0.174, -0.512, 0.029, -0.512), vec4(0.029, -0.512, 0.123, -0.490),
    vec4(0.123, -0.490, 0.280, -0.406), vec4(0.280, -0.406, 0.393, -0.275),
    vec4(0.393, -0.275, 0.430, -0.194), vec4(0.430, -0.194, 0.459, -0.004),
    vec4(0.459, -0.004, 0.437, 0.161), vec4(0.437, 0.161, 0.410, 0.233),
    vec4(0.410, 0.233, 0.327, 0.356), vec4(0.327, 0.356, 0.209, 0.445),
    vec4(0.209, 0.445, 0.062, 0.497), vec4(0.062, 0.497, 0.184, 0.575),
    vec4(0.184, 0.575, 0.312, 0.623), vec4(0.312, 0.623, 0.435, 0.639),
    vec4(0.435, 0.639, 0.553, 0.621), vec4(0.553, 0.621, 0.605, 0.599),
    vec4(0.605, 0.599, 0.603, 0.613), vec4(0.603, 0.613, 0.526, 0.669),
    vec4(0.526, 0.669, 0.429, 0.701), vec4(0.429, 0.701, 0.319, 0.712),
    vec4(-0.073, 0.489, 0.014, 0.474), vec4(0.014, 0.474, 0.122, 0.394),
    vec4(0.122, 0.394, 0.176, 0.308), vec4(0.176, 0.308, 0.213, 0.198),
    vec4(0.213, 0.198, 0.233, 0.068), vec4(0.233, 0.068, 0.233, -0.076),
    vec4(0.233, -0.076, 0.213, -0.208), vec4(0.213, -0.208, 0.151, -0.365),
    vec4(0.151, -0.365, 0.089, -0.438), vec4(0.089, -0.438, 0.014, -0.485),
    vec4(0.014, -0.485, -0.117, -0.497), vec4(-0.117, -0.497, -0.235, -0.438),
    vec4(-0.235, -0.438, -0.295, -0.365), vec4(-0.295, -0.365, -0.341, -0.266),
    vec4(-0.341, -0.266, -0.370, -0.144), vec4(-0.370, -0.144, -0.379, -0.004),
    vec4(-0.379, -0.004, -0.362, 0.177), vec4(-0.362, 0.177, -0.313, 0.324),
    vec4(-0.313, 0.324, -0.234, 0.428), vec4(-0.234, 0.428, -0.131, 0.483),
    vec4(-0.131, 0.483, -0.073, 0.489), vec4(-0.507, 0.500, -0.507, 0.487),
    vec4(-0.507, 0.487, -0.446, 0.474), vec4(-0.446, 0.474, -0.398, 0.410),
    vec4(-0.398, 0.410, -0.398, -0.410), vec4(-0.398, -0.410, -0.446, -0.474),
    vec4(-0.446, -0.474, -0.507, -0.487), vec4(-0.507, -0.487, -0.507, -0.500),
    vec4(-0.507, -0.500, -0.097, -0.500), vec4(-0.097, -0.500, -0.097, -0.487),
    vec4(-0.097, -0.487, -0.158, -0.474), vec4(-0.158, -0.474, -0.206, -0.410),
    vec4(-0.206, -0.410, -0.209, -0.049), vec4(-0.209, -0.049, 0.162, -0.390),
    vec4(0.162, -0.390, 0.187, -0.447), vec4(0.187, -0.447, 0.180, -0.469),
    vec4(0.180, -0.469, 0.125, -0.487), vec4(0.125, -0.487, 0.124, -0.500),
    vec4(0.124, -0.500, 0.407, -0.500), vec4(0.407, -0.500, 0.407, -0.487),
    vec4(0.407, -0.487, 0.271, -0.447), vec4(0.271, -0.447, 0.227, -0.422),
    vec4(0.227, -0.422, -0.073, -0.148), vec4(-0.073, -0.148, 0.452, 0.468),
    vec4(0.452, 0.468, 0.507, 0.487), vec4(0.507, 0.487, 0.507, 0.500),
    vec4(0.507, 0.500, 0.112, 0.500), vec4(0.112, 0.500, 0.112, 0.487),
    vec4(0.112, 0.487, 0.182, 0.465), vec4(0.182, 0.465, 0.181, 0.430),
    vec4(0.181, 0.430, -0.209, -0.043), vec4(-0.209, -0.043, -0.206, 0.410),
    vec4(-0.206, 0.410, -0.158, 0.474), vec4(-0.158, 0.474, -0.097, 0.487),
    vec4(-0.097, 0.487, -0.097, 0.500), vec4(-0.097, 0.500, -0.507, 0.500)
);

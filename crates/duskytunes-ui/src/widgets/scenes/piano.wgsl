// Piano: a grand piano. The song is a line of brass above keys that go down with the music, covers stand
// on the music stand, and everything lies in lacquer that takes on the light.

const ROUNDS_ITSELF = -1;

fn draw(kind: i32, at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    switch kind {
        case 0: { return tapped(at); }
        case 1: { return hearted(at, size); }
        case 2: { return open(at, size); }
        case 4: { return lacquer(at, size); }
        case 5: { return keys(at, size); }
        case 6: { return stand(at, size); }
        case 7: { return score(at, size); }
        case 8: { return medal(at, size); }
        case 9: { return ivory(at, size); }
        case 10: { return strings(at, size); }
        case 11: { return pedal(at, size); }
        case 12: { return hammer(at, size); }
        case 13: { return lid(at, size); }
        case 14: { return chord(at, size); }
        case 15: { return gleam(at, size); }
        case 16: { return stave(at, size); }
        case 17: { return swing(at, size); }
        default: { return hanging(at, size); }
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
/// Metal that is bright where the light hits it. `x`: across it, -1 to 1.
fn brass(c: vec3<f32>, x: f32) -> vec3<f32> {
    return lit(c, 0.42 * exp(-(x + 0.35) * (x + 0.35) * 9.0) - 0.3 * smoothstep(0.1, 1.0, x));
}
/// How far a string stands out that was struck `t` seconds ago, at `x` of 0 to 1.
fn swings(x: f32, t: f32, n: f32) -> f32 {
    return sin(x * PI) * sin(x * PI * n) * sin(t * 46.0) * exp(-t * 3.2);
}

// --- The room --------------------------------------------------------------------------------------

/// Polished lacquer with a band of light in it. p: how much light, how far it has wandered, night, where
/// the band begins. ink: lacquer, light, colour that is mirrored in it.
fn lacquer(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let x = at.x / size.x;
    let wide = clamp(size.x / 1600.0, 0.5, 1.6);
    let e = size.y * (0.42 + s.p.w) + wide * (150.0 * sin(x * 3.7 - 0.7 + s.p.y) + 52.0 * sin(x * 9.4 + s.p.y * 1.7));
    let d = at.y - e;
    let night = s.p.z;
    // The band is sharp above and runs out below, as on something that is bent.
    let band_ = exp(-pow((d + 30.0) / (34.0 * wide + 14.0), 2.0)) * (0.35 + 0.65 * x);
    let sheen = clamp(d / 280.0, 0.0, 1.0);
    let second = exp(-pow((d - 210.0 * wide) / (90.0 * wide), 2.0)) * (1.0 - x) * 0.4;
    var w = s.ink[0].rgb;
    w = lit(w, 0.022 * (1.0 - at.y / size.y) * night - 0.05 * (1.0 - night) * at.y / size.y);
    w = mix(w, s.ink[1].rgb, (band_ * 0.15 + second * 0.07 + sheen * 0.026) * s.p.x);
    w = mix(w, s.ink[2].rgb, s.ink[2].a * (band_ + second) * 0.24);
    // Without this the soft light shows steps.
    w = lit(w, (hash(floor(at * 1.7)) - 0.5) * 0.011);
    return vec4(w, s.ink[0].a);
}

/// The line of notes. p: how far apart its lines are, how much of it is there. ink: line.
fn stave(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let y = at.y - size.y * 0.5;
    let i = clamp(round(y / s.p.x), -2.0, 2.0);
    let there = edge(at.x - size.x * eased(s.p.y));
    return vec4(s.ink[0].rgb, s.ink[0].a * edge(abs(y - i * s.p.x) - 0.5) * there);
}

// --- The keyboard ----------------------------------------------------------------------------------

/// Is there a black key to the right of this white one? The first one is an A.
fn sharp(i: f32) -> bool {
    let o = i32(i + 700.0) % 7;
    return o != 1 && o != 4;
}
/// How far a key is down by itself: a few in every part of the sound, new ones all the time.
fn played(i: f32, n: f32, black: f32) -> f32 {
    if (s.p.w <= 0.0) { return 0.0; }
    let part = floor(i / 3.0);
    let own = hash(vec2(part, 3.0 + black));
    let t = s.a.z * (1.5 + 0.9 * own) + own * 7.0;
    let beat = floor(t);
    let u = fract(t);
    let one = floor(hash(vec2(part + black * 71.0, beat)) * 3.0);
    if (one != i - part * 3.0) { return 0.0; }
    let loud = flows(clamp((part * 3.0 + 1.5) / n, 0.0, 1.0) * 0.86 + 0.02);
    // Quiet parts of a song have hands on the keys as well, as long as there is any sound.
    var all = 0.0;
    for (var j = 0; j < 8; j++) { all += dot(s.level[j], vec4(0.03125)); }
    let near = loud / (0.55 * all + 0.45 * loud + 0.012);
    let least = 0.42 + 0.7 * hash(vec2(beat, part)) + 0.3 * black;
    let much = smoothstep(least, least + 0.42, near) * smoothstep(0.012, 0.06, all);
    return much * smoothstep(0.0, 0.1, u) * (1.0 - smoothstep(0.5, 0.95, u)) * s.p.w;
}
/// The song above its keys. p: how far it is, touched, where the pointer is, how much it moves. q: where
/// the line begins and ends, where the felt is, how wide a white key is. ink: white key, black key, felt,
/// brass, what is ahead of the line, the wood above, pressed.
fn keys(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let felt = s.q.z;
    let wide = s.q.w;
    var c = vec4(0.0);
    if (felt < size.y - 6.0) {
        // The wood that the line lies in.
        let up = clamp(at.y / max(felt, 1.0), 0.0, 1.0);
        c = vec4(lit(s.ink[5].rgb, 0.06 * (1.0 - up)), s.ink[5].a);
        c = over(c, vec4(1.0, 1.0, 1.0, 0.16 * s.ink[5].a), edge(abs(at.y - 0.6) - 0.6));
    }
    let y0 = felt + clamp(wide * 0.3, 3.0, 9.0);
    if (at.y > y0 && s.ink[0].a > 0.0) {
        let n = max(size.x / wide, 1.0);
        let i = floor(at.x / wide);
        let tall = size.y - y0;
        let near = floor(s.p.z / wide);
        var down = played(i, n, 0.0);
        if (s.p.z >= 0.0 && i == near) { down = max(down, s.p.y); }
        let drop = down * min(tall * 0.05, 6.0);
        let v = (at.y - y0 - drop) / tall;
        let x = at.x - i * wide;
        // The gap behind a key that is down.
        var w = vec3(0.03);
        if (v > 0.0) {
            w = lit(s.ink[0].rgb, -0.14 * exp(-v * 7.0) - 0.05 * down);
            w = mix(w, s.ink[6].rgb, s.ink[6].a * down * smoothstep(0.0, 0.9, v));
            // Bright on its left edge, dark on the right one.
            w = lit(w, 0.5 * edge(abs(x - 1.5) - 0.6));
            w = lit(w, -0.2 * edge(abs(x - wide + 2.0) - 0.8));
            let left = f32(played(i - 1.0, n, 0.0) < down - 0.05);
            w = lit(w, -0.26 * down * left * soft(x, wide * 0.3));
        }
        w = mix(w, vec3(0.02), edge(min(x, wide - x) - 0.7));
        c = vec4(w, s.ink[0].a);
        // The black ones, half on this key and half on the next.
        let long = tall * 0.6;
        for (var j = 0; j < 2; j++) {
            let b = i - 1.0 + f32(j);
            if (!sharp(b) || b < 0.0) { continue; }
            var low = played(b, n, 1.0);
            let q = vec2(at.x - (b + 1.0) * wide, at.y - y0);
            let half = wide * 0.31;
            let end = long + low * min(tall * 0.03, 4.0);
            let shape = box(q - vec2(0.0, end * 0.5 - 4.0), vec2(half, end * 0.5 + 4.0), min(half * 0.35, 4.0));
            let fall = (1.0 - 0.6 * low) * min(half * 0.8, 9.0);
            let shadow = box(q - vec2(fall * 0.7, end * 0.5 - 4.0 + fall * 0.6), vec2(half, end * 0.5 + 4.0), 3.0);
            c = over(c, vec4(0.12, 0.08, 0.04, 0.42), edge(shadow) + 0.4 * soft(shadow, 5.0));
            let across = q.x / half;
            var k = lit(s.ink[1].rgb, 0.1 * exp(-(across + 0.8) * (across + 0.8) * 14.0) - 0.4 * smoothstep(0.55, 1.0, across));
            let top_ = max(abs(across) - 0.68, (q.y - end + half * 1.1) / half);
            k = lit(k, (0.05 + 0.2 * smoothstep(0.2, 1.0, q.y / end)) * (1.0 - smoothstep(-0.08, 0.04, top_)));
            k = mix(k, s.ink[6].rgb, s.ink[6].a * low * 0.5);
            c = over(c, vec4(k, 1.0), edge(shape));
        }
        c = over(c, vec4(0.0, 0.0, 0.0, 0.5), soft(at.y - y0, min(tall * 0.16, 26.0)));
    }
    if (at.y > felt && at.y <= y0 + 1.0 && s.ink[2].a > 0.0) {
        // Felt has a nap.
        let nap = (hash(floor(at * 2.0)) - 0.5) * 0.13;
        let u = (at.y - felt) / (y0 - felt);
        c = over(c, vec4(lit(s.ink[2].rgb, nap - 0.2 * u), s.ink[2].a), edge(at.y - y0));
    }
    // The line, and a round head of brass on it.
    let y = felt - clamp(felt * 0.22, 3.0, 9.0);
    let thick = 1.5 + 0.8 * s.p.y;
    let line = abs(at.y - y) - thick;
    c = over(c, s.ink[4], edge(max(line + 0.7, max(s.p.x - at.x, at.x - s.q.y))));
    let gone = max(line, max(s.q.x - at.x, at.x - s.p.x));
    c = over(c, vec4(s.ink[3].rgb, 0.3), soft(gone, 9.0) * (0.4 + 0.6 * s.p.w * bass()));
    c = over(c, vec4(brass(s.ink[3].rgb, (at.y - y) / thick), s.ink[3].a), edge(gone));
    if (s.p.z >= 0.0) {
        c = over(c, s.ink[3], edge(box(vec2(at.x - s.p.z, at.y - y), vec2(0.8, thick + 4.0), 0.6)) * s.p.y * 0.8);
    }
    let m = at - vec2(s.p.x, y);
    let r = 5.0 + 2.4 * s.p.y;
    c = over(c, vec4(0.0, 0.0, 0.0, 0.4), soft(length(m - vec2(0.0, 1.6)) - r, 4.0));
    c = over(c, vec4(brass(s.ink[3].rgb, (m.y + m.x * 0.4) / r), 1.0), edge(length(m) - r));
    return over(c, vec4(1.0, 1.0, 1.0, 0.75), edge(length(m + vec2(r * 0.3, r * 0.36)) - r * 0.2));
}

/// One white key of a keyboard on which every key is a mood. p: down, touched, there, room around. q: is
/// there a black key on its left and right edge, how far that is from the edge. ink: key, black key,
/// shadow, light from below.
fn ivory(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let room = s.p.w;
    let half = size * 0.5 - room;
    let down = clamp(0.5 * s.p.x + s.p.y, 0.0, 1.0);
    let drop = 6.0 * down;
    let v = at - size * 0.5 - vec2(0.0, drop * 0.5);
    let d = max(box(v + vec2(0.0, 6.0), half + vec2(0.0, 6.0 + drop * 0.5), 5.0), -(at.y - room));
    let low = box(v - vec2(1.5, 6.0 - drop * 0.7), half, 6.0);
    var c = vec4(s.ink[2].rgb, s.ink[2].a * soft(low, room));
    let u = v / half;
    var w = lit(s.ink[0].rgb, -0.1 * exp(-(u.y + 1.0) * 4.0) - 0.03 * down);
    // The front edge is bent down.
    w = lit(w, -0.1 * smoothstep(0.0, 11.0, v.y - half.y + 12.0));
    w = mix(w, s.ink[3].rgb, s.ink[3].a * down * smoothstep(-0.7, 1.0, u.y));
    c = over(c, vec4(w, 1.0), edge(d));
    c = over(c, vec4(1.0), edge(max(abs(v.x + half.x - 2.0) - 0.7, abs(v.y) - half.y + 7.0)) * 0.8);
    c = over(c, vec4(0.0, 0.0, 0.0, 1.0), edge(max(abs(v.x - half.x + 1.4) - 0.7, abs(v.y) - half.y + 6.0)) * 0.12);
    // Halves of the black keys. The other half is on the next key.
    let long = half.y * 1.16;
    let wide = min(half.x * 0.5, 22.0);
    for (var i = 0; i < 2; i++) {
        if (select(s.q.x, s.q.y, i == 1) < 0.5) { continue; }
        let side = f32(i) * 2.0 - 1.0;
        let q = vec2(at.x - size.x * 0.5 - side * (half.x + s.q.z), at.y - room);
        // Each key only draws what is on it.
        let own = edge(side * q.x);
        let fall = box(q - vec2(5.0, long * 0.5 + 2.0), vec2(wide, long * 0.5 + 4.0), 5.0);
        c = over(c, vec4(0.1, 0.07, 0.04, 0.45), soft(fall, 7.0) * own * edge(d));
        let e = max(box(q - vec2(0.0, long * 0.5 - 6.0), vec2(wide, long * 0.5 + 6.0), 5.0), -q.y);
        let x = q.x / wide;
        var k = lit(s.ink[1].rgb, 0.12 * exp(-(x + 0.8) * (x + 0.8) * 16.0) - 0.4 * smoothstep(0.6, 1.0, x));
        let top_ = max(abs(x) - 0.72, (q.y - long + wide * 0.95) / wide);
        k = lit(k, (0.05 + 0.16 * smoothstep(0.1, 1.0, q.y / long)) * (1.0 - smoothstep(-0.05, 0.05, top_)));
        c = over(c, vec4(k, 1.0), edge(e) * own);
    }
    c = over(c, vec4(0.0, 0.0, 0.0, 0.4), soft(at.y - room, 12.0) * edge(d));
    c.a *= eased(s.p.z * 1.4);
    return c;
}

// --- What covers stand on --------------------------------------------------------------------------

/// The ledge of the music stand. The cover stands on it and is mirrored below. p: room beside it, how
/// thick it is, touched. ink: wood, light on its edge, shadow, brass.
fn stand(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let thick = s.p.y;
    let v = at - vec2(size.x * 0.5, s.p.x + thick * 0.5);
    let half = vec2(size.x * 0.5 - s.p.x, thick * 0.5);
    let d = box(v, half, min(thick * 0.3, 3.0));
    var c = vec4(s.ink[2].rgb, s.ink[2].a * soft(box(v - vec2(0.0, 7.0), half - vec2(6.0, 0.0), 3.0), 16.0));
    let u = v.y / half.y;
    c = over(c, vec4(lit(s.ink[0].rgb, 0.12 - 0.2 * u), s.ink[0].a), edge(d));
    c = over(c, s.ink[1], edge(abs(v.y + half.y - 0.8) - 0.6) * edge(d) * (0.5 + 0.5 * exp(-v.x * v.x / (half.x * half.x * 0.3))));
    // Two small stops of brass that hold the pages.
    let q = vec2(abs(v.x) - half.x * 0.72, v.y + half.y + 3.0 + 3.0 * s.p.z);
    c = over(c, vec4(brass(s.ink[3].rgb, q.x / 4.0), s.ink[3].a), edge(box(q, vec2(4.0, 5.0 + 2.0 * s.p.z), 2.0)));
    return c;
}
/// A booklet of notes around a cover, which lies below this picture: the hole is where it is seen.
/// p: room around, border, touched, how much of it is there. q: size of the cover, corners, how high the
/// strip with the staves is. ink: paper, print, shadow, ribbon, and in red which notes these are.
fn score(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let hot = s.p.z;
    let e = s.p.y;
    let half = vec2(s.q.x * 0.5 + e, (s.q.y + s.q.w) * 0.5 + e);
    let v = at - size * 0.5;
    let corner = v + half;
    let hole = box(corner - e - s.q.xy * 0.5, s.q.xy * 0.5, 0.0);
    let out = edge(-hole);
    let d = box(v, half, 2.0);
    var c = vec4(s.ink[2].rgb, s.ink[2].a * out * soft(box(v - vec2(0.0, 6.0 + 4.0 * hot), half - 2.0, 2.0) + 2.0, 12.0 + 8.0 * hot));
    // The pages behind it are seen as it opens.
    for (var i = 2; i > 0; i--) {
        let k = f32(i) * (1.2 + 2.2 * hot);
        let page = box(v - vec2(k, k * 0.35), half, 2.0);
        c = over(c, vec4(lit(s.ink[0].rgb, -0.07 * f32(i)), 1.0), edge(page) * out);
        c = over(c, vec4(0.0, 0.0, 0.0, 0.2), edge(abs(page) - 0.4) * out);
    }
    var w = lit(s.ink[0].rgb, (cloud(at * 0.35) - 0.5) * 0.02 + (hash(floor(at)) - 0.5) * 0.014);
    // The fold on the left.
    w = lit(w, -0.16 * soft(corner.x, 7.0));
    c = over(c, vec4(w, 1.0), edge(d) * out);
    // A stave runs below the cover, with a few notes that go up when it is touched.
    let y = corner.y - e - s.q.y - s.q.w * 0.5 - e * 0.25;
    let gap = s.q.w / 7.0;
    if (abs(y) < s.q.w * 0.5 && s.q.w > 8.0) {
        let i = clamp(round(y / gap), -2.0, 2.0);
        let inside = max(e - corner.x, corner.x - e - s.q.x);
        c = over(c, vec4(s.ink[1].rgb, 0.4), edge(max(abs(y - i * gap) - 0.4, inside)));
        let n = floor((corner.x - e) / (gap * 4.2));
        let last = floor(s.q.x / (gap * 4.2));
        if (n >= 1.0 && n < last - 0.5) {
            let h = hash(vec2(n, s.ink[4].x));
            let row = floor(h * 5.0) - 2.0;
            let up = select(1.0, -1.0, row >= 0.0);
            // While it is touched the notes are played, one after the other.
            let ago = fract((s.q.z * 3.4 - n) / last) * last;
            let hit = hot * exp(-ago * 1.1) * smoothstep(0.0, 0.12, ago) * step(0.001, s.q.z);
            let bob = -hit * gap * 0.9;
            let q = vec2(corner.x - e - (n + 0.5) * gap * 4.2, y - row * gap * 0.5 - bob);
            let head = length(turn(q, -0.4) * vec2(1.0, 1.4)) - gap * 0.66;
            let stem = box(q - vec2(gap * 0.52 * -up, gap * 1.6 * up), vec2(0.5, gap * 1.6), 0.0);
            let d_ = min(head, stem);
            c = over(c, vec4(s.ink[3].rgb, 0.4 * hit), soft(max(d_, 0.0), gap * 2.0));
            c = over(c, mix(s.ink[1], s.ink[3], hit), edge(d_ - 0.25 * hit));
        }
    }
    // A ribbon marks the page.
    let q = vec2(corner.x - half.x * 1.72, corner.y);
    let tail = half.y * 2.0 + 10.0 + 5.0 * hot;
    let band_ = max(abs(q.x) - 3.4, max(-q.y, q.y - tail + 3.0 - abs(q.x)));
    let hangs = edge(max(band_, half.y * 2.0 - q.y)) * out * step(8.0, s.q.w);
    c = over(c, vec4(lit(s.ink[3].rgb, 0.12 - 0.3 * soft(q.y - half.y * 2.0, 5.0)), 1.0), hangs);
    c = over(c, vec4(0.0, 0.0, 0.0, 0.3), edge(abs(hole) - 0.5));
    c.a *= eased(s.p.w * 1.6);
    return c;
}
/// A medallion of brass around somebody. p: radius, how thick, touched. ink: brass, shadow, felt.
fn medal(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let v = at - size * 0.5;
    let l = length(v);
    let r = s.p.x;
    let thick = s.p.y;
    let hot = s.p.z;
    let out = edge(r - thick - l);
    var c = vec4(s.ink[1].rgb, s.ink[1].a * out * soft(length(v - vec2(0.0, 5.0 + 3.0 * hot)) - r + 2.0, 12.0 + 5.0 * hot));
    let a = atan2(v.y, v.x);
    let x = (l - r + thick * 0.5) / (thick * 0.5);
    // Light runs around it when it is touched.
    let shine = 0.5 + 0.5 * cos(2.0 * (a + 0.9 + hot * 1.9));
    var w = lit(s.ink[0].rgb, 0.34 * shine * shine - 0.2);
    w = lit(w, 0.24 * exp(-(x + 0.5) * (x + 0.5) * 12.0) - 0.26 * smoothstep(0.35, 1.0, x));
    c = over(c, vec4(w, 1.0), edge(abs(l - r + thick * 0.5) - thick * 0.5));
    // A thin ring of felt between the metal and the picture.
    c = over(c, s.ink[2], edge(abs(l - r + thick + 0.8) - 0.8));
    return c;
}

// --- What is touched -------------------------------------------------------------------------------

/// A black key that hangs in from above. p: room around it, how far it is out. ink: the key, its light side.
fn hanging(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let room = s.p.x;
    let v = at - room;
    let b = size - 2.0 * room;
    let long = b.y * s.p.y;
    if (long < 0.3) { return vec4(0.0); }
    let q = vec2(v.x - b.x * 0.5, v.y - long);
    let d = box(vec2(q.x, q.y + 20.0), vec2(b.x * 0.5, 20.0), 4.0);
    var c = vec4(0.0, 0.0, 0.0, 0.34 * soft(max(box(vec2(q.x - 1.5, q.y + 17.0), vec2(b.x * 0.5, 20.0), 4.0), 0.0), room));
    c = over(c, s.ink[0], edge(d));
    // Its upper side is narrower, and ends before the front does.
    let upper = box(vec2(q.x, q.y + 24.0), vec2(b.x * 0.5 - 2.2, 20.0), 2.0);
    let shine = 0.55 + 0.45 * smoothstep(-b.y, 0.0, q.y);
    c = over(c, vec4(mix(s.ink[0].rgb, s.ink[1].rgb, shine), 1.0), edge(upper));
    c = over(c, vec4(s.ink[1].rgb, 0.8), edge(abs(q.x + b.x * 0.5 - 2.0) - 0.4) * edge(upper - 1.0));
    return c * step(0.0, at.y);
}
/// Three strings behind a row, struck where the pointer came in. p: how much of it is there, that place,
/// seconds since. ink: brass, ground, light.
fn strings(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let k = s.p.x;
    let mid = s.p.y;
    let l = abs(at.x - mid);
    let reach_ = eased(k) * max(mid, size.x - mid) * 1.02;
    let there = 1.0 - smoothstep(reach_ - 60.0, reach_ + 1.0, l);
    var c = vec4(s.ink[1].rgb, s.ink[1].a * there);
    c = over(c, s.ink[2], exp(-l * l / (size.x * size.x * 0.03)) * k);
    for (var i = 0; i < 3; i++) {
        // They lie at the lower edge, where no words are.
        let y0 = size.y - 3.0 - 3.6 * f32(i);
        let swing = swings(at.x / size.x, (1.0 - k) * 0.9 + 0.012 * f32(i), 3.0 + f32(i)) * (3.4 - 0.7 * f32(i));
        let d = abs(at.y - y0 - swing) - 0.5;
        c = over(c, vec4(s.ink[0].rgb, s.ink[0].a * (1.0 - 0.28 * f32(i))), (edge(d) + 0.25 * soft(d, 2.6 * (1.0 - k) + 0.6)) * there);
    }
    return c;
}
/// A string below words, that swings where it was struck. p: how much of it is brass, seconds since, how
/// much it swings by itself, pins at its ends. ink: brass, the rest of it.
fn swing(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let e = 3.0;
    let mid = size.y * 0.5;
    let u = clamp((at.x - e) / (size.x - 2.0 * e), 0.0, 1.0);
    let high = min(size.y * 0.36, 7.0);
    let much = exp(-s.p.y * 3.4) * sin(s.p.y * 46.0) + s.p.z * sin(s.a.z * 31.0);
    let y = at.y - mid - high * much * sin(PI * u) * (0.75 + 0.25 * cos(2.0 * PI * u));
    let there = max(e - at.x, at.x - size.x + e);
    let to = e + (size.x - 2.0 * e) * s.p.x;
    var c = over(vec4(0.0), s.ink[1], edge(max(abs(at.y - mid) - 0.6, max(there, to - at.x))));
    c = over(c, s.ink[0], (edge(abs(y) - 0.9) + 0.22 * soft(abs(y), 6.0) * exp(-s.p.y * 2.0)) * edge(max(there, at.x - to)));
    if (s.p.w > 0.5) {
        for (var i = 0; i < 2; i++) {
            let m = vec2(select(e, size.x - e, i == 1), mid);
            c = over(c, select(s.ink[0], s.ink[1], i == 1 && s.p.x < 0.99), edge(length(at - m) - 2.6));
        }
    }
    return c;
}
/// A pedal seen from above: it goes down as it is switched on. p: on, touched, held. ink: brass, slot,
/// off, shadow, light.
fn pedal(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let on = s.p.x;
    let mid = size * 0.5;
    let slot = box(at - mid, vec2(size.x * 0.5 - 2.0, 4.0), 4.0);
    var c = vec4(s.ink[1].rgb, s.ink[1].a * edge(slot));
    c = over(c, vec4(s.ink[0].rgb, 0.85), edge(max(slot + 1.4, at.x - mid.x)) * on);
    // The foot of it is wide, and its neck goes back into the wood.
    let x = mix(13.0, size.x - 13.0, on);
    let press = clamp(on * 0.6 + s.p.z * 0.5, 0.0, 1.0);
    let v = at - vec2(x, mid.y + press);
    let long = 10.0 - 0.8 * press;
    let q = vec2(v.x, v.y);
    let foot = length(q * vec2(1.0, 0.92) - vec2(0.0, 1.2)) - long + 1.0;
    let neck = box(q + vec2(0.0, 7.0), vec2(4.2, 6.0), 2.0);
    let d = min(foot, neck);
    let high = 3.5 * (1.0 - press) + 1.0;
    let e = min(length((q - vec2(0.0, high)) * vec2(1.0, 0.92) - vec2(0.0, 1.2)) - long + 1.0, box(q + vec2(0.0, 7.0 - high), vec2(4.2, 6.0), 2.0));
    c = over(c, s.ink[3], soft(e, 4.0));
    let ink = mix(s.ink[2].rgb, s.ink[0].rgb, on);
    var w = lit(ink, 0.34 * exp(-dot(q + vec2(3.0, 2.6), q + vec2(3.0, 2.6)) / 22.0) - 0.2 * smoothstep(-2.0, 9.0, q.y + q.x * 0.5));
    w = lit(w, 0.08 * s.p.y);
    c = over(c, vec4(w, 1.0), edge(d));
    return over(c, s.ink[4], edge(abs(d + 1.0) - 0.45) * (1.0 - smoothstep(-6.0, 3.0, q.y)));
}
/// A string with a hammer of felt on it. p: first, last, where it is, touched. q: upright, a place to
/// rest at. ink: brass, string, marks, felt, shadow, wood.
fn hammer(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let up = s.q.x > 0.5;
    // Always as if it lay on its side.
    let v = select(at, vec2(size.y - at.y, at.x), up);
    let z = select(size, size.yx, up);
    let mid = z.y * 0.5;
    let x = s.p.z;
    var c = vec4(0.0);
    let ends = max(s.p.x - v.x, v.x - s.p.y);
    // It swings on the side that sounds.
    let u = clamp((v.x - s.p.x) / max(x - s.p.x, 1.0), 0.0, 1.0);
    let wave = sin(u * PI) * sin(v.x * 0.16 + s.p.w * 9.0) * 1.7 * s.p.w;
    c = over(c, s.ink[1], edge(max(abs(v.y - mid) - 0.8, max(ends, x - v.x))));
    let on = max(abs(v.y - mid - wave) - 1.4, max(s.p.x - v.x, v.x - x));
    c = over(c, vec4(brass(s.ink[0].rgb, (v.y - mid - wave) / 1.4), s.ink[0].a), edge(on));
    // The pins that hold it.
    for (var i = 0; i < 2; i++) {
        let m = vec2(select(s.p.x, s.p.y, i == 1), mid);
        let l = length(v - m);
        c = over(c, vec4(brass(s.ink[0].rgb, (v.y - mid) / 3.0), select(1.0, 0.7, i == 1)), edge(l - 2.8));
        c = over(c, vec4(0.0, 0.0, 0.0, 0.5), edge(l - 0.9));
    }
    if (s.q.y >= 0.0) {
        c = over(c, s.ink[2], edge(max(abs(v.x - s.q.y) - 0.7, abs(abs(v.y - mid) - 7.0) - 2.4)));
    }
    // The hammer: a stem of wood and a head of felt around it.
    let k = s.p.w;
    let p = v - vec2(x, mid);
    let tall = min(z.y * 0.5 - 1.5, 10.5) * (1.0 + 0.06 * k);
    let head = limb(p, vec2(0.0, -tall + 4.6), vec2(0.0, tall - 3.0), 4.6 + 0.5 * k, 3.0);
    c = over(c, s.ink[4], soft(limb(p - vec2(1.4, 2.0), vec2(0.0, -tall + 4.6), vec2(0.0, tall - 3.0), 4.6, 3.0), 4.0));
    let across = p.x / 4.8;
    var f = lit(s.ink[3].rgb, 0.12 * exp(-(across + 0.4) * (across + 0.4) * 8.0) - 0.2 * smoothstep(0.2, 1.0, across) + (hash(floor(at * 2.0)) - 0.5) * 0.05);
    c = over(c, vec4(f, 1.0), edge(head));
    let core = limb(p, vec2(0.0, -tall + 9.0), vec2(0.0, tall - 2.6), 1.7, 1.5);
    c = over(c, s.ink[5], edge(core));
    return over(c, vec4(s.ink[0].rgb, 1.0), edge(length(p - vec2(0.0, tall - 4.2)) - 1.2));
}
fn limb(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, ra: f32, rb: f32) -> f32 {
    let e = b - a;
    let t = clamp(dot(p - a, e) / max(dot(e, e), 0.0001), 0.0, 1.0);
    return length(p - a - e * t) - mix(ra, rb, t);
}
/// A button like the lid over the keys: it lifts, and the keys are seen. p: open, pressed, room around.
/// ink: lacquer, white key, shadow, brass, felt.
fn lid(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let room = s.p.z;
    let half = size * 0.5 - room;
    let v = at - size * 0.5 - vec2(0.0, s.p.y * 1.2);
    let d = box(v, half, 4.0);
    var c = vec4(s.ink[2].rgb, s.ink[2].a * soft(box(v - vec2(0.0, 3.0), half, 4.0), room - 2.0));
    // Below: felt, and keys.
    let tall = half.y * 0.62 * eased(s.p.x);
    let line = half.y - tall;
    let wide = 9.0;
    let x = v.x + half.x;
    let i = floor(x / wide);
    let f = x - i * wide;
    let y = v.y - line;
    var w = lit(s.ink[1].rgb, -0.35 * exp(-max(y, 0.0) * 0.35));
    w = mix(w, vec3(0.03), edge(min(f, wide - f) - 0.4));
    for (var j = 0; j < 2; j++) {
        let b = i - 1.0 + f32(j);
        if (sharp(b)) { w = mix(w, vec3(0.05), edge(max(abs(x - (b + 1.0) * wide) - 2.7, y - half.y * 0.32))); }
    }
    c = over(c, vec4(w, 1.0), edge(d));
    c = over(c, s.ink[4], edge(max(d, max(line - v.y, v.y - line - 2.0))));
    let front = max(d, v.y - line);
    let u = v.y / half.y;
    var l = lit(s.ink[0].rgb, 0.1 * exp(-(u + 0.75) * (u + 0.75) * 10.0) + 0.05 * s.p.x);
    // The light in its lacquer moves as it is lifted.
    let band_ = v.x * 0.5 + v.y - half.x * (0.7 - 1.3 * s.p.x);
    l = lit(l, 0.12 * exp(-band_ * band_ / 170.0));
    c = over(c, vec4(l, s.ink[0].a), edge(front));
    c = over(c, s.ink[3], edge(max(abs(front + 1.0) - 0.6, line - 3.0 - v.y)));
    return over(c, vec4(1.0, 1.0, 1.0, 0.14), edge(max(abs(d + 0.6) - 0.5, v.y + half.y * 0.5)));
}
/// A bar of a chart: one key, seen from above. p: loud, black. ink: key, light, line.
fn chord(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let half = size * 0.5;
    let v = at - half;
    let d = max(box(v, half, min(3.0, half.x)), -v.y - half.y);
    let u = at.x / size.x;
    var w = lit(s.ink[0].rgb, 0.16 * exp(-pow((u - 0.16) * 7.0, 2.0)) - 0.2 * smoothstep(0.7, 1.0, u));
    w = lit(w, 0.14 * exp(-(at.y - 2.0) * (at.y - 2.0) / 30.0) * s.ink[1].a);
    return vec4(w, s.ink[0].a * edge(d));
}

// --- What happens ----------------------------------------------------------------------------------

/// A tap: a string that was struck, both ways from the place. p: seconds, , x, y. ink: brass.
fn tapped(at: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let v = at - s.p.zw;
    let k = clamp(t / 0.75, 0.0, 1.0);
    let half = 34.0 * eased(t / 0.24);
    let x = v.x / max(half, 1.0);
    var c = vec4(0.0);
    if (abs(x) < 1.0) {
        let swing = cos(x * PI * 0.5) * sin(t * 52.0) * 8.0 * (1.0 - k) * (1.0 - k);
        let d = abs(v.y - swing) - 0.75;
        c = over(c, s.ink[0], (edge(d) + 0.3 * soft(d, 5.0)) * (1.0 - k) * (1.0 - x * x));
    }
    let r = 5.0 + 21.0 * eased(k);
    c = over(c, s.ink[0], edge(abs(length(v) - r) - 0.7 * (1.0 - k)) * (1.0 - k) * 0.6);
    return over(c, s.ink[0], edge(length(v) - 4.2 * (1.0 - clamp(t / 0.2, 0.0, 1.0))) * step(t, 0.2));
}
/// The heart is filled from below, and two notes fly off. p: seconds, , how large, on. ink: full, line.
fn hearted(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let u = s.p.z / 24.0;
    let v = at - size * 0.5;
    let line = edge(abs(heart(v, u)) - 0.75 * u);
    var c = vec4(0.0);
    if (s.p.w < 0.5) {
        // The sound dies away.
        let k = clamp(t / 0.7, 0.0, 1.0);
        c = vec4(s.ink[1].rgb, s.ink[1].a * line);
        let level = (-9.0 + 19.0 * eased(k)) * u + sin(v.x / u * 0.7 + t * 14.0) * u * (1.0 - k);
        return over(c, s.ink[0], edge(max(body(v, u, 1.0), level - v.y)) * (1.0 - 0.4 * k));
    }
    let k = clamp(t / 0.42, 0.0, 1.0);
    let beat = 1.0 + 0.2 * sin(clamp((t - 0.3) / 0.36, 0.0, 1.0) * PI);
    c = vec4(s.ink[1].rgb, s.ink[1].a * line * (1.0 - k));
    let level = (9.5 - 19.5 * eased(k)) * u + sin(v.x / u * 0.7 + t * 18.0) * u * 1.3 * (1.0 - k);
    c = over(c, s.ink[0], edge(max(body(v, u, beat), level - v.y)));
    for (var i = 0; i < 2; i++) {
        let g = clamp((t - 0.34 - 0.14 * f32(i)) / 0.75, 0.0, 1.0);
        if (g <= 0.0 || g >= 1.0) { continue; }
        let side = f32(i) * 2.0 - 1.0;
        let q = v - vec2(side * (8.0 + 5.0 * g) + sin(g * 6.0) * 1.2, -4.0 - 14.0 * eased(g)) * u;
        let head = length(turn(q, -0.4) * vec2(1.0, 1.35)) - 2.0 * u;
        let stem = box(q - vec2(1.65, -3.6) * u, vec2(0.45, 3.6) * u, 0.0);
        let flag = max(reach(q, vec2(1.7, -7.0) * u, vec2(4.2, -4.6) * u) - 0.6 * u, 0.0 - q.x);
        c = over(c, s.ink[0], edge(min(min(head, stem), flag)) * (1.0 - g) * smoothstep(0.0, 0.12, g));
    }
    return c;
}
/// Another page: a hand runs over the keys, which stand as high as the window and let go of the page one
/// after the other. p: how far. ink: the page, key, shadow.
fn open(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let n = clamp(round(size.x / 104.0), 5.0, 22.0);
    let wide = size.x / n;
    let i = floor(at.x / wide);
    let x = at.x - i * wide;
    let u = clamp((t - 0.52 * (i + 0.5) / n) / 0.48, 0.0, 1.0);
    // Down first, and then away below.
    let k = u * u * (3.0 - 2.0 * u);
    let top_ = size.y * (1.02 * k);
    let d = top_ - at.y;
    if (d > 0.0) { return vec4(0.0, 0.0, 0.0, 0.2 * soft(d, 26.0) * (1.0 - k)); }
    // Lacquered keys, with one band of light over all of them.
    let far = at.y - top_ - size.y * (0.3 + 0.1 * sin(at.x / size.x * 4.0 + 0.7));
    let band_ = exp(-far * far / (size.y * size.y * 0.02));
    var w = mix(s.ink[0].rgb, s.ink[1].rgb, 0.03 + 0.09 * band_ + 0.05 * smoothstep(0.0, 0.2, u));
    let off = 0.45 + 0.55 * smoothstep(0.0, 0.08, u);
    w = lit(w, 0.12 * off * edge(abs(x - 1.6) - 0.8));
    let next = clamp((t - 0.52 * (i - 0.5) / n) / 0.48, 0.0, 1.0);
    w = lit(w, -0.3 * off * edge(min(x, wide - x) - 0.7));
    w = lit(w, -0.12 * (next - u) * soft(x, wide * 0.4));
    w = mix(w, s.ink[1].rgb, 0.7 * edge(abs(-d - 1.4) - 1.0) * off);
    return vec4(w, s.ink[0].a);
}
/// Another song: light runs over the lacquer once. p: seconds, how strong. ink: light, brass.
fn gleam(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let u = clamp(s.p.x / 1.5, 0.0, 1.0);
    let far = size.x + size.y * 0.7;
    let x = at.x + at.y * 0.5 + 40.0 * sin(at.y / size.y * 4.0) - far * (1.25 * eased(u * 0.92) - 0.14);
    let wide = size.x * 0.05;
    let a = exp(-x * x / (wide * wide)) * (1.0 - u) * s.p.y;
    let thin = exp(-pow((x + wide * 1.9) / (wide * 0.16), 2.0)) * (1.0 - u) * s.p.y;
    var c = vec4(s.ink[0].rgb, s.ink[0].a * a);
    return over(c, vec4(s.ink[1].rgb, s.ink[1].a), thin * 0.6);
}

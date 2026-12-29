// Gallery: a room in a museum. Light falls from lamps under the ceiling, pictures hang in frames, and
// a visitor walks along the wall for as long as the song lasts.

const ROUNDS_ITSELF = -1;

fn draw(kind: i32, at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    switch kind {
        case 0: { return tapped(at); }
        case 1: { return hearted(at, size); }
        case 2: { return open(at, size); }
        case 4: { return room(at, size); }
        case 5: { return hung(at, size); }
        case 6: { return visit(at, size); }
        case 7: { return nail(at, size); }
        case 8: { return work(at, size); }
        case 9: { return beam(at, size); }
        case 10: { return track(at, size); }
        case 11: { return lamps(at, size); }
        case 13: { return medal(at, size); }
        case 14: { return pool(at, size); }
        case 15: { return bound(at, size); }
        default: { return plinth(at, size); }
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

// --- The room --------------------------------------------------------------------------------------

/// How much light falls on this place of the wall from the lamp at `x`. `high`: of the wall.
fn shine(at: vec2<f32>, x: f32, high: f32) -> f32 {
    let u = high / 742.0;
    let d = (at.x - x) / ((150.0 + at.y / u * 0.28) * u);
    let t = max(0.0, 1.0 - abs(at.y / u - 330.0) / 620.0);
    return exp(-d * d * 1.4) * t;
}
/// p: how high the wall is, and where its lamps are. q: how light it is without them, how strong they
/// are, how high the skirting board is, and 1 if the wall goes on below as plain paper.
/// ink: wall, wood, board, light.
fn room(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let high = s.p.x;
    let grain = hash(floor(at * s.a.y)) - 0.5;
    let all = vec3(shine(at, s.p.y, high) * 0.6, shine(at, s.p.z, high), shine(at, s.p.w, high) * 0.65);
    let lit = all.x + all.y + all.z;
    if (at.y < high) {
        let plaster = (cloud(at * 0.006) - 0.5) * 0.008 + (cloud(at * 0.4) - 0.5) * 0.007 + grain * 0.012;
        // Without a floor the light has gone out before the wall becomes the page.
        let there = 1.0 - s.q.w * smoothstep(0.5, 0.98, at.y / high);
        let low = 1.0 - 0.13 * smoothstep(high * 0.8, high, at.y) * (1.0 - s.q.w);
        let l = mix(1.0, (s.q.x + plaster) * low, there);
        let c = s.ink[0].rgb * l + s.ink[3].rgb * lit * s.q.y * low * there;
        return vec4(clamp(c, vec3(0.0), vec3(1.0)), 1.0);
    }
    // No floor: the page goes on.
    if (s.q.z <= 0.0) { return vec4(s.ink[0].rgb, 1.0); }
    let board = s.q.z;
    if (at.y < high + board) {
        let y = at.y - high;
        var l = 0.95;
        if (y < 2.0) { l = 1.06; }
        if (y > board - 2.0) { l = 0.6; }
        let far = abs(at.x / size.x - 0.5);
        let c = s.ink[2].rgb * l * (s.q.x * 0.55 + 0.45 - 0.12 * far) + s.ink[3].rgb * lit * s.q.y * 0.14;
        return vec4(clamp(c, vec3(0.0), vec3(1.0)), 1.0);
    }
    // Boards that run towards us and get larger on their way.
    let v = clamp((at.y - high - board) / max(size.y - high - board, 1.0), 0.0, 1.0);
    let z = 1.0 / (v * 0.9 + 0.28);
    let u = (at.x - size.x * 0.5) * z / (size.x * 0.105);
    let row_ = floor(z * 7.0);
    let a = u * 1.25 + hash(vec2(row_, 3.0)) * 7.0;
    let i = floor(a);
    let f = a - i;
    // One pixel of the window in these measures, so that far joints do not flicker.
    let wx = 1.25 * z / (size.x * 0.105);
    let wy = 7.0 * z * z * 0.9 / max(size.y - high - board, 1.0);
    let joint = 1.0 - smoothstep(0.0, 1.4 * wx, min(f, 1.0 - f));
    let g = fract(z * 7.0);
    let gap = 1.0 - smoothstep(0.0, 1.4 * wy, min(g, 1.0 - g));
    let tone = 0.80 + 0.2 * hash(vec2(i, row_)) + 0.08 * (cloud(vec2(u * 5.0, z * 60.0)) - 0.5) + 0.05 * (cloud(vec2(u * 22.0, z * 160.0)) - 0.5);
    var l = tone * (1.0 - 0.3 * max(joint * 0.8, gap * 0.7) * min(1.0, 0.35 + v)) * (0.86 + 0.2 * v);
    // Right below the board it is darker, and the lamps are mirrored in the polish.
    l *= 1.0 - 0.34 * exp(-v * 24.0);
    let mirror = vec3(shine(vec2(at.x, high * (0.75 - 0.5 * v)), s.p.y, high) * 0.6, shine(vec2(at.x, high * (0.75 - 0.5 * v)), s.p.z, high), shine(vec2(at.x, high * (0.75 - 0.5 * v)), s.p.w, high) * 0.65);
    let gloss = (mirror.x + mirror.y + mirror.z) * exp(-v * 1.5);
    let c = s.ink[1].rgb * l * (s.q.x * 0.9 + 0.12) + (s.ink[1].rgb * 0.5 + s.ink[3].rgb * 0.5) * gloss * s.q.y * 0.55 + grain * 0.012;
    return vec4(clamp(c, vec3(0.0), vec3(1.0)), 1.0);
}

// --- Pictures on the wall --------------------------------------------------------------------------

/// p: the room around the frame, how thick it is, how wide the paper around the picture is, how much its
/// lamp is on. q: how much of its light and shadow is there. The picture itself lies below this, so the
/// paper has a window. ink: wood, paper, shadow, brass, light.
fn hung(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let half = size * 0.5 - s.p.x;
    let come = eased(s.q.x);
    let v = at - size * 0.5;
    let d = box(v, half, 1.0);
    let on = s.p.w;
    let far = s.p.x;
    var c = vec4(0.0);
    // Light on the wall around it.
    if (on > 0.003) {
        let out = clamp(box(v, half, 2.0) / far, 0.0, 1.0);
        let glow = (1.0 - out) * (1.0 - out) * (0.16 + 0.84 * smoothstep(half.y * 0.7, -half.y, v.y)) * 0.8;
        c = vec4(s.ink[4].rgb, s.ink[4].a * on * glow);
    }
    // It hangs a little away from the wall, and the light comes from above.
    let drop = far * (0.34 + 0.06 * on);
    let blur = far * 0.6;
    let under = box(v - vec2(0.0, drop), half - vec2(blur * 0.45, blur * 0.2), blur * 0.3) + blur * 0.35;
    c = over(c, vec4(s.ink[2].rgb, 1.0), (1.0 - smoothstep(-blur * 0.55, blur, under)) * s.ink[2].a * come);
    c = over(c, vec4(s.ink[2].rgb, 1.0), soft(box(v - vec2(0.0, 2.0), half, 1.0), 5.0) * s.ink[2].a * 0.8 * come);
    let thick = s.p.y;
    if (d < 1.0) {
        // Four strips of wood that meet in the corners, each with its own light.
        let a = abs(v) - half;
        let side = a.x > a.y;
        let deep = clamp(-d / thick, 0.0, 1.0);
        var l = select(select(0.78, 1.3, v.y < 0.0), select(0.95, 1.08, v.x < 0.0), side);
        l *= 1.0 + 0.55 * exp(-deep * 9.0) - 0.4 * smoothstep(0.8, 1.0, deep);
        let along = select(at.xy, at.yx, side);
        l *= 0.94 + 0.12 * cloud(along * vec2(0.03, 0.9));
        let joint = 1.0 - smoothstep(0.0, 1.0, abs(a.x - a.y));
        let wood = clamp(s.ink[0].rgb * l * (1.0 - 0.35 * joint) + 0.045 * exp(-deep * 9.0), vec3(0.0), vec3(1.0));
        c = over(c, vec4(wood, 1.0), edge(d));
        // The paper lies deeper than the frame.
        let paper = d + thick;
        let shade = 0.24 * soft(-paper, 6.0 + thick * 0.4) * select(select(0.45, 1.4, v.y < 0.0), 0.8, side);
        var p = s.ink[1].rgb * (1.0 - shade) + 0.05 * on;
        // It is cut at a slant around the picture, and there it is white.
        let cut = paper + s.p.z;
        p = mix(p, s.ink[1].rgb * select(1.05, 0.72, v.y < 0.0 && !side || v.x < 0.0 && side), edge(abs(cut + 0.4) - 1.0) * step(3.0, s.p.z));
        c = over(c, vec4(clamp(p, vec3(0.0), vec3(1.0)), 1.0), edge(paper));
        // In the window there is only the shadow of its upper and left edge.
        let hole = edge(cut + 0.4);
        let depth = 2.0 + thick * 0.5;
        let w = half - thick - s.p.z;
        let dark = max(soft(v.y + w.y, depth), soft(v.x + w.x, depth) * 0.7) * 0.34;
        c = mix(c, vec4(0.0, 0.0, 0.0, dark), hole);
    }
    // The lamp over it: a bar of brass on two arms.
    if (on > 0.003 && s.ink[3].a > 0.0) {
        let y = -half.y - far * 0.46 * on;
        let long = clamp(half.x * 0.34, 12.0, 90.0);
        let thin = clamp(far * 0.07, 1.4, 3.6);
        let arm = min(reach(v, vec2(-long * 0.4, y), vec2(-long * 0.4, -half.y)), reach(v, vec2(long * 0.4, y), vec2(long * 0.4, -half.y))) - 0.6;
        c = over(c, vec4(s.ink[3].rgb * 0.7, on), edge(arm));
        let bar = reach(v, vec2(-long, y), vec2(long, y)) - thin;
        let l = 1.0 - 0.5 * smoothstep(-thin, thin, v.y - y);
        c = over(c, vec4(clamp(s.ink[3].rgb * l, vec3(0.0), vec3(1.0)), on), edge(bar));
    }
    return c;
}

/// A round portrait on two wires that come from a rail under the ceiling. p: radius of the picture, how
/// thick its frame is, how much its lamp is on, how much of it is there. q: 1 if it is the first, 1 if
/// it is the last. ink: dark and bright side of the frame, shadow, light, wire.
fn medal(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let come = eased(s.p.w);
    let thick = s.p.y;
    let r = s.p.x + thick;
    let mid = vec2(size.x * 0.5, size.y - r - thick * 1.6);
    let v = at - mid;
    let on = s.p.z;
    let rail = 3.0;
    var c = vec4(s.ink[3].rgb, s.ink[3].a * on * soft(length(v + vec2(0.0, r * 0.3)) - r * 0.8, r * 0.75)
        * smoothstep(0.0, r * 0.3, min(min(at.x, size.x - at.x), size.y - at.y)));
    // The rail runs on to the next one.
    let x0 = select(-1.0, size.x * 0.5 - r * 0.62, s.q.x > 0.5);
    let x1 = select(size.x + 1.0, size.x * 0.5 + r * 0.62, s.q.y > 0.5);
    let line = box(at - vec2((x0 + x1) * 0.5, rail), vec2((x1 - x0) * 0.5, 1.6), 0.6);
    c = over(c, vec4(0.0, 0.0, 0.0, 1.0), soft(line - 1.0, 5.0) * s.ink[2].a * 0.6);
    c = over(c, vec4(mix(s.ink[1].rgb, s.ink[0].rgb, smoothstep(rail - 1.2, rail + 1.2, at.y)), 1.0), edge(line));
    let hook = vec2(size.x * 0.5, rail + 1.0);
    let a = vec2(r * 0.56, -r * 0.83);
    // While it comes, the wires get longer.
    let down = mid.y + a.y * 1.0;
    let foot = vec2(a.x * 1.0, mix(hook.y, down, come));
    let wire = min(reach(at, hook, vec2(hook.x - foot.x * come, foot.y)), reach(at, hook, vec2(hook.x + foot.x * come, foot.y)));
    c = over(c, s.ink[4], edge(wire - 0.35));
    c = over(c, s.ink[1], edge(length(at - hook) - 2.4));
    let d = length(v) - r;
    c = over(c, vec4(s.ink[2].rgb, 1.0), soft(length(v - vec2(0.0, thick * 0.7)) - r, thick * 1.7) * s.ink[2].a * come
        * smoothstep(0.0, thick * 1.5, size.y - at.y));
    // The face is clear. Only the upper rim throws a thin shade on it.
    let hole = edge(d + thick);
    let rim = soft(-(length(v - vec2(0.0, thick * 0.35)) - r + thick), thick * 0.8);
    c = mix(c, vec4(0.0, 0.0, 0.0, 0.3 * rim * come), hole);
    // A round moulding: two swells with a groove between them, and the light from above.
    let n = v / max(length(v), 0.01);
    let k = clamp(-d / thick, 0.0, 1.0);
    let bend = select(cos(k / 0.62 * PI), cos((k - 0.62) / 0.38 * PI), k > 0.62);
    var l = 0.5 - 0.5 * bend * n.y - 0.18 * bend * n.x;
    l *= 1.0 - 0.55 * exp(-pow((k - 0.62) / 0.05, 2.0));
    // Little notches in the outer swell.
    let notch = 0.5 + 0.5 * cos(atan2(v.y, v.x) * floor(r * 0.9));
    l *= 1.0 - 0.16 * notch * step(k, 0.62) * smoothstep(20.0, 60.0, r * s.a.y);
    let wood = mix(s.ink[0].rgb, s.ink[1].rgb, clamp(l * (1.0 + 0.16 * on), 0.0, 1.0));
    return over(c, vec4(wood, 1.0), edge(d) * edge(-d - thick - 1.0) * come);
}

/// Lamp light on a wall. p: how strong, how far it is stretched down. ink: light.
fn pool(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let v = (at - size * 0.5) / (size * 0.5);
    // A little pointed at the top, where the lamp is.
    let wide = mix(1.0, 0.62 + 0.38 * smoothstep(-1.0, 0.3, v.y), s.p.y);
    let r = length(vec2(v.x / wide, v.y));
    let k = 1.0 - smoothstep(0.0, 1.0, r);
    return vec4(s.ink[0].rgb, s.ink[0].a * s.p.x * k * (0.6 + 0.4 * k));
}

/// Four strips of wood that run around something, one after the other, and are a frame in the end.
/// p: room around, how thick, how far. ink: wood, shadow.
fn bound(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let half = size * 0.5 - s.p.x;
    let thick = s.p.y;
    let v = at - size * 0.5;
    let go = clamp(s.p.z, 0.0, 1.0) * 4.0;
    let a = abs(v) - half;
    let side = a.x > a.y;
    let d = box(v, half, 0.6);
    // Which of the four, and how far along it is: over the top, down, back and up.
    var i = 0.0;
    var k = (v.x + half.x) / (2.0 * half.x);
    if (side) {
        i = select(3.0, 1.0, v.x > 0.0);
        k = (v.y + half.y) / (2.0 * half.y);
        if (v.x <= 0.0) { k = 1.0 - k; }
    } else if (v.y > 0.0) {
        i = 2.0;
        k = 1.0 - k;
    }
    let there = step(clamp(k, 0.001, 0.999), eased(go - i)) * step(0.0001, go - i);
    var c = vec4(s.ink[1].rgb, s.ink[1].a * soft(abs(box(v - vec2(0.0, thick * 0.7), half - thick * 0.5, 0.6)) - thick * 0.5, thick * 2.0) * smoothstep(3.0, 4.0, go));
    let deep = clamp(-d / thick, 0.0, 1.0);
    var l = select(select(0.78, 1.28, v.y < 0.0), select(0.95, 1.08, v.x < 0.0), side);
    l *= 1.0 + 0.4 * exp(-deep * 7.0) - 0.3 * smoothstep(0.75, 1.0, deep);
    return over(c, vec4(clamp(s.ink[0].rgb * l, vec3(0.0), vec3(1.0)), s.ink[0].a), edge(d) * edge(-d - thick) * there);
}

// --- The visitor -----------------------------------------------------------------------------------

/// Two shapes that grow together where they meet.
fn joined(a: f32, b: f32, k: f32) -> f32 {
    let h = max(k - abs(a - b), 0.0) / k;
    return min(a, b) - h * h * k * 0.25;
}
/// Knee and foot of one leg, seen from the hip.
fn leg(w: f32, rest: f32, walks: f32) -> vec4<f32> {
    let a = mix(rest, 0.44 * sin(w), walks);
    let b = (0.1 + 0.75 * max(cos(w), 0.0)) * walks;
    let knee = 23.0 * vec2(sin(a), cos(a));
    return vec4(knee, knee + 22.0 * vec2(sin(a - b), cos(a - b)));
}
/// Somebody in a coat, 100 high, who stands at zero and looks to the right. Returns the distance to the
/// coat and all, to the scarf, and to the arm that is nearer to us.
fn somebody(p: vec2<f32>, step_: f32, walks: f32, wind: f32) -> vec3<f32> {
    // Whichever foot is lower stands on the floor, so the body rises and sinks with the steps.
    let legs = array<vec4<f32>, 2>(leg(step_, 0.06, walks), leg(step_ + PI, -0.05, walks));
    let v = p - vec2(0.0, 44.4 - max(legs[0].w, legs[1].w));
    let hip = vec2(0.0, -47.0);
    var d = 999.0;
    for (var i = 0; i < 2; i++) {
        let w = step_ + PI * f32(i);
        let b = (0.1 + 0.75 * max(cos(w), 0.0)) * walks;
        let knee = hip + legs[i].xy;
        let foot = hip + legs[i].zw;
        d = min(d, joined(reach(v, hip, knee) - 3.8, reach(v, knee, foot) - 2.9, 1.2));
        let toe = foot + 7.0 * vec2(cos(-0.5 * b), sin(0.9 * b));
        d = min(d, reach(v, foot + vec2(-1.0, 0.6), toe + vec2(0.0, 0.8)) - 2.0);
    }
    // The coat swings with the legs.
    let sway = 2.6 * sin(step_ * 2.0 + 0.6) * walks;
    let coat = four(v, vec2(-6.4, -80.0), vec2(6.6, -80.0), vec2(10.5 + sway * 0.4, -31.0), vec2(-10.5 + sway, -31.0)) - 1.6;
    d = min(d, coat);
    d = min(d, reach(v, vec2(0.6, -84.0), vec2(1.0, -88.0)) - 3.2);
    let face = v - vec2(1.8, -95.0 + 0.6 * walks);
    d = min(d, (length(face * vec2(1.12, 0.94)) - 6.1) * 0.95);
    // A nose, and hair at the back.
    d = min(d, reach(v, vec2(6.4, -94.2), vec2(8.0, -92.8)) - 1.0);
    d = min(d, reach(v, vec2(-1.6, -98.0), vec2(-3.6, -91.0)) - 3.4);
    let sw = mix(-0.55, 0.5 * sin(step_ + PI), walks);
    let elbow = vec2(0.0, -76.0) + 17.0 * vec2(sin(sw), cos(sw));
    let hand = elbow + 16.0 * vec2(sin(sw + 0.3 + 0.25 * walks), cos(sw + 0.3));
    let arm = joined(reach(v, vec2(0.0, -76.0), elbow) - 3.6, reach(v, elbow, hand) - 2.9, 1.2);
    let flap = 1.6 * sin(wind) * (0.3 + walks);
    var scarf = reach(v, vec2(-4.4, -83.4), vec2(5.4, -82.2)) - 2.9;
    // Its loose end is one bend that gets thinner.
    let a = vec2(-3.6, -83.0);
    let b = vec2(-10.0 - 4.0 * walks, -82.0 + 3.0 * (1.0 - walks) + flap * 0.4);
    let e = vec2(-9.0 - 14.0 * walks, -66.0 - 8.0 * walks + flap * 1.8);
    var last = a;
    for (var i = 1; i < 8; i++) {
        let k = f32(i) / 7.0;
        let next = mix(mix(a, b, k), mix(b, e, k), k);
        scarf = joined(scarf, reach(v, last, next) - mix(2.6, 1.7, k), 0.8);
        last = next;
    }
    return vec3(d, scarf, arm);
}

/// The way along the wall. p: where the visitor is, touched, pointer (below 0 none), how tall. q: room at
/// both ends, how much they walk, how far their feet are below the line, 1 with pictures on the wall.
/// ink: walked, still to walk, visitor, scarf, shadow.
fn visit(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let t = s.a.z;
    let x0 = s.q.x;
    let x1 = size.x - x0;
    let tall = s.p.w;
    let foot = size.y - max(tall * 0.1, 3.0);
    let y = foot - s.q.z;
    let thick = 1.6 + 0.9 * s.p.y;
    var c = vec4(0.0);
    // Pictures that wait, and the ones that were looked at.
    if (s.q.w > 0.5) {
        let pitch = clamp(tall * 1.5, 40.0, 120.0);
        let n = floor((x1 - x0) / pitch);
        let step_ = (x1 - x0) / max(n, 1.0);
        let i = clamp(floor((at.x - x0) / step_), 0.0, n - 1.0);
        let m = x0 + (i + 0.5) * step_;
        let near = exp(-pow((m - s.p.x) / (step_ * 0.8), 2.0));
        let hot = s.p.y * exp(-pow((m - s.p.z) / (step_ * 0.6), 2.0)) * step(0.0, s.p.z);
        let half = tall * vec2(0.15 + 0.09 * hash(vec2(i, 5.0)), 0.13 + 0.07 * hash(vec2(i, 9.0))) * (1.0 + 0.1 * max(near, hot));
        let v = at - vec2(m, foot - s.q.z - tall * (0.5 + 0.05 * hash(vec2(i, 2.0))));
        let d = box(v, half, 0.8);
        let done = smoothstep(m - step_ * 0.3, m + step_ * 0.3, s.p.x);
        c = over(c, s.ink[4], soft(box(v - vec2(0.0, 3.0), half, 1.0), 6.0));
        c = over(c, mix(s.ink[1], s.ink[2], max(done, max(near, hot))), edge(d));
        let inside = d + clamp(tall * 0.025, 1.2, 2.6);
        c = over(c, mix(s.ink[5], s.ink[0], done * 0.92), edge(inside));
        // Every one of them is another picture: a line, a sun or a hill.
        let kind = i32(hash(vec2(i, 7.0)) * 3.0);
        var q = length(v - half * vec2(0.25, -0.2)) - half.y * 0.3;
        if (kind == 1) { q = v.y - half.y * (0.1 + 0.35 * sin(v.x / half.x * 2.4 + i)); q = -q; }
        if (kind == 2) { q = abs(v.x * 0.6 + v.y * 0.8) - half.y * 0.16; }
        c = over(c, mix(s.ink[1], s.ink[5], done), edge(q) * edge(inside + 1.0) * 0.75);
    }
    let rest = reach(at, vec2(x0, y), vec2(x1, y)) - thick * 0.42;
    c = over(c, s.ink[1], edge(rest));
    let head = clamp(s.p.x, x0, x1);
    let gone = reach(at, vec2(x0, y), vec2(head, y)) - thick;
    c = over(c, s.ink[0], edge(gone));
    if (s.p.z >= 0.0 && s.p.y > 0.01) {
        c = over(c, s.ink[0], edge(length(at - vec2(s.p.z, y)) - 3.4 * s.p.y));
    }
    let k = 100.0 / tall;
    let v = (at - vec2(head, foot)) * k;
    if (abs(v.x) > 40.0 || v.y < -112.0) { return c; }
    c = over(c, s.ink[4], soft(length((v - vec2(0.0, 0.6)) * vec2(1.0, 6.0)) - 9.0, 20.0));
    let walks = s.q.y;
    // Pushed along, they walk as fast as they are pushed.
    let step_ = t * 2.5 * walks + head * 7.0 / tall;
    let d = somebody(v, step_, walks, t * 5.0) / k;
    c = over(c, s.ink[2], edge(d.x));
    // The nearer arm is a shade lighter, so that it can be told from the coat.
    let lit_ = mix(s.ink[2], s.ink[5], 0.055 * smoothstep(30.0, 70.0, tall));
    c = over(c, vec4(lit_.rgb, s.ink[2].a), edge(d.z));
    return over(c, s.ink[3], edge(d.y));
}

// --- What is pushed --------------------------------------------------------------------------------

/// A slider: a small picture that hangs on a line. p: first, last, where it is, touched. q: upright, its
/// rest (below 0 none). ink: accent, frame, line, paper, shadow.
fn nail(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let up = s.q.x > 0.5;
    let p = vec2(select(at.x, size.y - at.y, up), select(at.y - size.y * 0.5, at.x - size.x * 0.5, up));
    var c = vec4(s.ink[2].rgb, s.ink[2].a * edge(reach(p, vec2(s.p.x, 0.0), vec2(s.p.y, 0.0)) - 0.75));
    let start = select(s.p.x, s.q.y, s.q.y >= 0.0);
    if (s.q.y >= 0.0) { c = over(c, s.ink[2], edge(box(p - vec2(s.q.y, 0.0), vec2(0.8, 5.0), 0.0))); }
    c = over(c, s.ink[0], edge(reach(p, vec2(start, 0.0), vec2(s.p.z, 0.0)) - 1.5));
    let mid = select(vec2(s.p.z, size.y * 0.5), vec2(size.x * 0.5, size.y - s.p.z), up);
    // Touched, it swings a little.
    let v = turn(at - mid, 0.13 * s.p.w);
    let half = vec2(6.6, 7.4) + 1.3 * s.p.w;
    c = over(c, s.ink[4], soft(box(v - vec2(0.0, 2.6), half, 1.0), 6.5));
    c = over(c, s.ink[1], edge(box(v, half, 1.2)));
    c = over(c, s.ink[3], edge(box(v, half - 1.9, 0.4)));
    return over(c, s.ink[0], edge(box(v, half - 3.9, 0.2)));
}

/// A switch: a lamp that runs along its track, and is on at the other end. p: how far, touched, held.
/// ink: lamp, line, light, on.
fn track(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let k = s.p.x;
    let half = size * 0.5 - 1.0;
    let v = at - size * 0.5;
    let frame = box(v, half, 3.0);
    var c = vec4(s.ink[3].rgb, s.ink[3].a * edge(frame) * (0.12 + 0.88 * k));
    c = over(c, mix(s.ink[1], s.ink[3], k), edge(abs(frame + 0.75) - 0.75));
    let y = -half.y + 6.0;
    c = over(c, mix(s.ink[1], s.ink[2], k), edge(reach(v, vec2(-half.x + 8.0, y), vec2(half.x - 8.0, y)) - 0.6));
    let x = mix(-half.x + 14.0, half.x - 14.0, k);
    // It points down, and its light falls to the floor.
    let q = v - vec2(x, y);
    let cone = max(abs(q.x) - 3.0 - q.y * 0.62, 6.0 - q.y);
    c = over(c, s.ink[2], edge(cone) * edge(frame + 2.5) * k * (0.95 - 0.5 * clamp(q.y / size.y, 0.0, 1.0)));
    let big = 1.0 + 0.1 * s.p.y + 0.1 * s.p.z;
    let lamp = min(four(q / big, vec2(-2.6, 1.6), vec2(2.6, 1.6), vec2(4.4, 9.0), vec2(-4.4, 9.0)) - 0.8, box(q / big, vec2(3.4, 1.4), 0.6));
    return over(c, mix(s.ink[0], s.ink[4], k), edge(lamp * big));
}

// --- Works on their plinths ------------------------------------------------------------------------

fn ball(p: vec3<f32>, r: f32) -> f32 { return length(p) - r; }
fn block(p: vec3<f32>, half: vec3<f32>, r: f32) -> f32 {
    let q = abs(p) - half + r;
    return length(max(q, vec3(0.0))) + min(max(q.x, max(q.y, q.z)), 0.0) - r;
}
fn hoop(p: vec3<f32>, big: f32, r: f32) -> f32 {
    return length(vec2(length(p.xy) - big, p.z)) - r;
}
fn post(p: vec3<f32>, r: f32, high: f32) -> f32 {
    let q = vec2(length(p.xz) - r, abs(p.y) - high);
    return min(max(q.x, q.y), 0.0) + length(max(q, vec2(0.0))) - 0.015;
}
fn around(p: vec3<f32>, a: f32) -> vec3<f32> {
    return vec3(p.x * cos(a) + p.z * sin(a), p.y, p.z * cos(a) - p.x * sin(a));
}
/// The distance to the work, and 1 for its coloured part. It stands on zero and is about 1.2 high.
fn piece(which: i32, p0: vec3<f32>) -> vec2<f32> {
    let p = p0;
    var a = 9.0;
    var b = 9.0;
    switch which {
        // A large and a small ball.
        case 0: {
            a = ball(p - vec3(-0.08, 0.44, 0.0), 0.44);
            b = ball(p - vec3(0.27, 0.94, 0.05), 0.17);
        }
        // A ring that stands.
        case 1: {
            a = hoop(p - vec3(0.0, 0.56, 0.0), 0.4, 0.15);
            b = ball(p - vec3(0.0, 0.56, 0.0), 0.13);
        }
        // A tower that turns on its way up.
        case 2: {
            let q = around(p - vec3(0.0, 0.62, 0.0), p.y * 1.5);
            a = block(q, vec3(0.25, 0.62, 0.25), 0.03) * 0.72;
        }
        // Flat stones on top of each other.
        case 3: {
            a = min(length((p - vec3(0.0, 0.17, 0.0)) * vec3(1.0, 2.5, 1.0)) - 0.43, length((p - vec3(0.06, 0.74, 0.0)) * vec3(1.0, 2.1, 1.0)) - 0.27) * 0.42;
            b = min(length((p - vec3(-0.05, 0.47, 0.0)) * vec3(1.0, 2.4, 1.0)) - 0.34, 9.0) * 0.42;
        }
        // An arch, and a ball that has rolled through.
        case 4: {
            let q = p - vec3(0.0, 0.5, 0.0);
            let bow = max(abs(length(q.xy) - 0.37) - 0.12, abs(q.z) - 0.15);
            let legs = block(vec3(abs(q.x) - 0.37, q.y + 0.25, q.z), vec3(0.12, 0.25, 0.15), 0.01);
            a = min(max(bow, -q.y), legs);
            b = ball(p - vec3(0.04, 0.16, 0.16), 0.16);
        }
        // Three posts.
        case 5: {
            a = min(post(p - vec3(-0.3, 0.3, 0.05), 0.12, 0.3), post(p - vec3(0.3, 0.42, 0.03), 0.12, 0.42));
            b = post(p - vec3(0.0, 0.62, -0.05), 0.12, 0.62);
        }
        // Two rings that hold each other.
        case 6: {
            let q = p - vec3(-0.12, 0.42, 0.0);
            a = hoop(q, 0.32, 0.09);
            let r = p - vec3(0.2, 0.66, 0.0);
            b = hoop(vec3(r.x * 0.86 + r.y * 0.5, r.z, r.y * 0.86 - r.x * 0.5), 0.32, 0.09);
        }
        // A cube on its corner that should fall over.
        default: {
            var q = p - vec3(0.0, 0.62, 0.0);
            q = vec3(q.x * 0.7071 + q.y * 0.7071, q.y * 0.7071 - q.x * 0.7071, q.z);
            q = vec3(q.x, q.y * 0.8165 + q.z * 0.5774, q.z * 0.8165 - q.y * 0.5774);
            a = block(q, vec3(0.32), 0.02);
            b = post(p - vec3(0.0, 0.05, 0.0), 0.16, 0.05);
        }
    }
    return vec2(min(a, b), step(b, a));
}
fn stands(which: i32, p: vec3<f32>, a: f32) -> vec3<f32> {
    let one = piece(which, around(p, a));
    let foot = block(p - vec3(0.0, -0.72, 0.0), vec3(0.56, 0.7, 0.56), 0.01);
    if (foot < one.x) { return vec3(foot, 0.0, 1.0); }
    return vec3(one, 0.0);
}
/// p: which, how far it is turned, touched, how much of it is there. ink: stone, colour, plinth, shadow,
/// light, wall.
fn work(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    // Four rays for every pixel, so that its edges are smooth.
    let o = 0.25 / s.a.y;
    let all = array<vec4<f32>, 4>(looked(at + vec2(-o, -0.5 * o), size), looked(at + vec2(0.5 * o, -o), size),
        looked(at + vec2(o, 0.5 * o), size), looked(at + vec2(-0.5 * o, o), size));
    let a = all[0].a + all[1].a + all[2].a + all[3].a;
    if (a <= 0.0) { return vec4(0.0); }
    let c = all[0].rgb * all[0].a + all[1].rgb * all[1].a + all[2].rgb * all[2].a + all[3].rgb * all[3].a;
    return vec4(c / a, a * 0.25);
}
fn looked(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let come = eased(s.p.w);
    if (come <= 0.003) { return vec4(0.0); }
    let which = i32(s.p.x);
    let u = size.y / 2.16;
    let v = (at - vec2(size.x * 0.5, size.y * 0.66)) / u;
    // We look at it a little from above.
    let tilt = 0.2;
    let eye = vec3(v.x, -v.y * cos(tilt) + 3.0 * sin(tilt), -v.y * -sin(tilt) - 3.0 * cos(tilt));
    let way = vec3(0.0, -sin(tilt), cos(tilt));
    let a = 0.5 + s.p.y * 0.7;
    var c = vec4(0.0);
    // Light of its own lamp.
    let glow = exp(-dot(v - vec2(0.0, -0.35), v - vec2(0.0, -0.35)) * 2.6) * smoothstep(0.0, 0.1, min(at.x, size.x - at.x) / u) * smoothstep(0.0, 0.1, at.y / u);
    c = vec4(s.ink[4].rgb, s.ink[4].a * glow * (0.35 + 0.65 * s.p.z));
    if (abs(v.x) > 0.86) { return vec4(c.rgb, c.a * come); }
    var t = 1.4;
    var hit = vec3(9.0, 0.0, 0.0);
    for (var i = 0; i < 44; i++) {
        hit = stands(which, eye + way * t, a);
        if (hit.x < 0.0025 || t > 5.0) { break; }
        t += hit.x * 0.9;
    }
    let p = eye + way * t;
    if (hit.x < 0.012 && p.y > -0.76 - 0.3 * (1.0 - come)) {
        let e_ = vec2(0.004, 0.0);
        let n = normalize(vec3(stands(which, p + e_.xyy, a).x - stands(which, p - e_.xyy, a).x,
            stands(which, p + e_.yxy, a).x - stands(which, p - e_.yxy, a).x,
            stands(which, p + e_.yyx, a).x - stands(which, p - e_.yyx, a).x));
        let light = normalize(vec3(-0.42, 0.85, -0.5));
        // Whether something is in the way of the light.
        var dark = 1.0;
        var far = 0.04;
        for (var i = 0; i < 12; i++) {
            let h = stands(which, p + n * 0.01 + light * far, a).x;
            dark = min(dark, 7.0 * h / far);
            if (h < 0.004) { break; }
            far += clamp(h, 0.03, 0.16);
        }
        let sun = max(dot(n, light), 0.0) * clamp(dark, 0.0, 1.0);
        let sky = 0.5 + 0.5 * n.y;
        let ink = select(mix(s.ink[0], s.ink[1], hit.y), s.ink[2], hit.z > 0.5);
        let l = select(0.52, 0.72, hit.z > 0.5) + select(0.2, 0.1, hit.z > 0.5) * sky + (0.4 + 0.1 * s.p.z) * sun;
        let gloss = pow(max(dot(reflect(way, n), light), 0.0), 24.0) * 0.16 * clamp(dark, 0.0, 1.0) * (1.0 - hit.z);
        // The plinth fades away downwards, into the words below it.
        let fade = smoothstep(-0.76, -0.3, p.y);
        // What the lamp does not reach has the colour of the wall.
        let shade = mix(s.ink[5].rgb / max(max(s.ink[5].r, s.ink[5].g), max(s.ink[5].b, 0.05)), vec3(1.0), clamp(sun * 1.3, 0.0, 1.0));
        c = over(c, vec4(clamp(ink.rgb * l * shade + gloss, vec3(0.0), vec3(1.0)), 1.0), select(1.0, fade, hit.z > 0.5));
    }
    return vec4(c.rgb, c.a * come);
}

/// A bar that is a plinth: front, side and top. p: how much it is lit. ink: front, side, top.
fn plinth(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let deep = clamp(size.x * 0.22, 2.0, 9.0);
    let w = size.x - deep;
    let lean = clamp((at.x - w) / deep, 0.0, 1.0);
    if (at.x > w) {
        let top = deep * (1.0 - lean);
        return vec4(s.ink[1].rgb, s.ink[1].a * edge(top - at.y));
    }
    if (at.y < deep) {
        let x = deep - at.y;
        let c = s.ink[2];
        return vec4(c.rgb, c.a * edge(max(x - at.x, at.x - w - x)));
    }
    return s.ink[0];
}

// --- Light -----------------------------------------------------------------------------------------

/// The light of a lamp that follows the pointer along a row. p: where it is, how much, 1 by night.
/// ink: light, line.
fn beam(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let k = s.p.y;
    let y = at.y / size.y;
    let wide = size.y * (1.6 + 2.6 * y);
    let d = (at.x - s.p.x) / wide;
    let cone = exp(-d * d * 1.5);
    let c = vec4(s.ink[0].rgb, s.ink[0].a * k * (0.42 + 0.58 * cone));
    // It is brightest where it meets the lower edge.
    let line = edge(size.y - at.y - 1.6) * exp(-d * d * 0.8);
    return over(c, s.ink[1], line * k);
}

/// The lamps go out, and come back on one after the other. p: how far, where the three of them are.
/// ink: the dark, light.
fn lamps(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    var all = array<f32, 3>(s.p.y, s.p.z, s.p.w);
    let out = smoothstep(0.0, 0.12, t);
    var lit = 0.0;
    var flash = 0.0;
    for (var i = 0; i < 3; i++) {
        // They come on from the left to the right, and flicker once.
        let u = clamp((t - 0.22 - 0.17 * f32(i)) / 0.12, 0.0, 1.0);
        let on = u * (1.0 - 0.6 * step(0.35, u) * step(u, 0.6));
        let wide = size.x * 0.12 + at.y * 0.24;
        let d = (at.x - all[i]) / wide;
        let cone = exp(-d * d * 1.2);
        lit = max(lit, on * cone);
        flash += on * cone * (1.0 - smoothstep(0.0, 0.3, t - 0.3 - 0.17 * f32(i)));
    }
    let back = smoothstep(0.7, 1.0, t);
    let dark = out * (1.0 - max(lit, back));
    let c = vec4(s.ink[0].rgb, s.ink[0].a * dark);
    return over(c, s.ink[1], clamp(flash, 0.0, 1.0) * (1.0 - back));
}

// --- What answers ----------------------------------------------------------------------------------

/// The red dot that says somebody has bought it: put on where it was pressed.
fn tapped(at: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let v = at - s.p.zw;
    let k = clamp(t / 0.26, 0.0, 1.0);
    let back = 1.0 + 2.6 * pow(k - 1.0, 3.0) + 1.6 * pow(k - 1.0, 2.0);
    let r = mix(17.0, 7.5, clamp(back, 0.0, 1.2));
    let gone = 1.0 - smoothstep(0.62, 1.0, t);
    let ring = edge(abs(length(v) - mix(8.0, 26.0, eased((t - 0.16) / 0.5))) - 0.8) * step(0.16, t) * (1.0 - smoothstep(0.2, 0.7, t));
    var c = vec4(s.ink[0].rgb, s.ink[0].a * ring * 0.7);
    c = over(c, vec4(0.0, 0.0, 0.0, 1.0), soft(length(v - vec2(0.0, 1.5)) - r, 4.0 + 8.0 * (1.0 - k)) * 0.22 * gone);
    let l = 1.0 - 0.14 * dot(v, vec2(0.45, 0.9)) / r;
    return over(c, vec4(clamp(s.ink[0].rgb * l, vec3(0.0), vec3(1.0)), s.ink[0].a), edge(length(v) - r) * gone * smoothstep(0.0, 0.3, k));
}

/// It is put on like a sticker, and a frame is hung around it. ink: full, line.
fn hearted(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let u = s.p.z / 24.0;
    let up = s.p.w > 0.5;
    let v = at - size * 0.5;
    let line = edge(abs(heart(v, u)) - 0.75 * u);
    if (!up) {
        // It comes off again and falls.
        let k = clamp(t / 0.75, 0.0, 1.0);
        let q = turn(v - vec2(3.0 * k, 26.0 * k * k) * u, 0.9 * k);
        var c = vec4(s.ink[1].rgb, s.ink[1].a * line);
        return over(c, s.ink[0], edge(body(q, u, 1.0)) * (1.0 - smoothstep(0.45, 1.0, k)));
    }
    let k = clamp(t / 0.3, 0.0, 1.0);
    let land = 1.0 - pow(1.0 - k, 3.0);
    let press = 1.0 - 0.1 * sin(PI * clamp((t - 0.26) / 0.2, 0.0, 1.0));
    let big = mix(1.75, 1.0, land) * press;
    var c = vec4(s.ink[1].rgb, s.ink[1].a * line * (1.0 - smoothstep(0.2, 0.3, t)));
    c = over(c, vec4(0.0, 0.0, 0.0, 1.0), soft(body(v - vec2(0.0, 5.0 * (1.0 - land) + 1.0) * u, u, big), (2.0 + 9.0 * (1.0 - land)) * u) * 0.24 * (1.0 - smoothstep(0.5, 0.9, t)));
    c = over(c, s.ink[0], edge(body(turn(v, -0.35 * (1.0 - land)), u, big)) * smoothstep(0.0, 0.25, k));
    // Four strips that run around it, one after the other.
    let r = 15.0 * u;
    let go = clamp((t - 0.3) / 0.34, 0.0, 1.0) * 4.0;
    let away = smoothstep(0.76, 1.0, t);
    var d = 99.0;
    var a = array<vec2<f32>, 5>(vec2(-r, -r), vec2(r, -r), vec2(r, r), vec2(-r, r), vec2(-r, -r));
    for (var i = 0; i < 4; i++) {
        let part = clamp(go - f32(i), 0.0, 1.0);
        if (part > 0.0) { d = min(d, reach(v / (1.0 + 0.16 * away), a[i], mix(a[i], a[i + 1], part))); }
    }
    return over(c, s.ink[0], edge(d - 0.8 * u) * (1.0 - away));
}

/// The old page is on a wall that is pushed aside. ink: the wall.
fn open(at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let t = s.p.x;
    let k = t * t * (3.0 - 2.0 * t);
    let thick = clamp(size.x * 0.02, 12.0, 34.0) * sin(PI * clamp(t * 1.1, 0.0, 1.0));
    let x = size.x * (1.0 - k) - thick * k;
    if (at.x <= x) { return s.ink[0]; }
    if (at.x <= x + thick) {
        // Its side, with the light on its edge.
        let l = select(0.72, 1.12, at.x < x + 1.5);
        return vec4(clamp(s.ink[0].rgb * l, vec3(0.0), vec3(1.0)), s.ink[0].a);
    }
    let far = (at.x - x - thick) / (30.0 + 120.0 * (1.0 - t));
    return vec4(0.0, 0.0, 0.0, 0.3 * soft(far, 1.0) * (1.0 - t) * s.ink[0].a);
}

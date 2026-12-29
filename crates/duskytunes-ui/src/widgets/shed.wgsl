// The window as it looked a moment ago, going away around the place that was pressed: in a circle,
// a scalloped disc, a star, large pixels, a brush's edge, whatever the new look is like.

struct S {
    rect: vec4<f32>,      // x, y, width, height, in screen pixels
    a: vec4<f32>,         // the place pressed, how far along, the manner
    rim: vec4<f32>,       // the colour of the edge
    b: vec4<f32>,         // scale
}
@group(0) @binding(0) var<uniform> s: S;
@group(1) @binding(0) var old: texture_2d<f32>;
@group(1) @binding(1) var soft: sampler;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let c = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4(c * vec2(2.0, -2.0) + vec2(-1.0, 1.0), 0.0, 1.0);
}

fn hash(p: vec2<f32>) -> f32 {
    var q = fract(vec3(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}
fn noise(x: f32, row: f32) -> f32 {
    let i = floor(x);
    let f = x - i;
    return mix(hash(vec2(i, row)), hash(vec2(i + 1.0, row)), f * f * (3.0 - 2.0 * f));
}

// From 0 to 1, when the dot at this place goes.
fn order(i: vec2<f32>) -> f32 {
    let x = u32(i32(i.x) & 7);
    let y = u32(i32(i.y) & 7);
    let a = x ^ y;
    let v = ((a & 1u) << 5u) | ((y & 1u) << 4u) | ((a & 2u) << 2u) | ((y & 2u) << 1u) | ((a & 4u) >> 1u) | ((y & 4u) >> 2u);
    return (f32(v) + 0.5) / 64.0;
}

// How far outside the window lies that grows from the place pressed to all of the screen.
fn apart(at: vec2<f32>, size: vec2<f32>, t: f32) -> f32 {
    let low = round(mix(s.a.xy, vec2(0.0), t)) - at;
    let high = at - round(mix(s.a.xy, size, t));
    let q = max(low, high);
    return max(q.x, q.y);
}
// Where the front of the snow is that comes down.
fn front_of(x: f32, size: vec2<f32>, t: f32) -> f32 {
    let u = x / size.y;
    let lead = 0.22 * noise(u * 2.2, 3.0) + 0.08 * noise(u * 7.0, 5.0);
    return size.y * (1.95 * t * t * (1.6 - 0.6 * t) - 0.45 + lead);
}
fn powder(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let w = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), w.x), mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), w.x), w.y);
}
// Clouds of snow that roll over each other, lit from above. The old window lies below them, and behind
// them the new one comes out of the powder.
fn avalanche(at: vec2<f32>, size: vec2<f32>, t: f32, k: f32) -> vec4<f32> {
    let front = front_of(at.x, size, t);
    let was = textureSampleLevel(old, soft, clamp(at / size, vec2(0.0), vec2(1.0)), 0.0).rgb;
    let there = clamp((at.y - front) * k + 0.5, 0.0, 1.0);
    var c = vec4(was * there, there);
    if (at.y > front + 260.0) { return c; }
    let big = clamp(size.y / 900.0, 0.6, 1.4);
    let white = vec3(0.985, 0.992, 1.0);
    let shade = mix(vec3(0.6, 0.7, 0.84), s.rim.rgb, 0.12);
    // What still hangs in the air behind it.
    let grain = powder(at / (90.0 * big) - vec2(0.0, t * 3.0)) * 0.6 + powder(at / (31.0 * big) + vec2(t * 2.0, 0.0)) * 0.4;
    let veil = (1.0 - smoothstep(0.0, 330.0 * big, front - at.y)) * (1.0 - smoothstep(front - 10.0, front + 14.0, at.y)) * smoothstep(0.1, 0.75, grain + 0.35);
    c = mix(c, vec4(white, 1.0), veil);
    for (var j = 0; j < 6; j++) {
        let n = f32(5 - j);
        let wide = (92.0 + 25.0 * n) * big;
        let cell = floor(at.x / wide + n * 0.37);
        for (var i = -1; i <= 1; i++) {
            let one = cell + f32(i);
            let own = hash(vec2(one, n + 11.0));
            let x = (one + 0.5 - n * 0.37 + 0.5 * (own - 0.5)) * wide;
            let roll = 7.0 * t + own * 6.0;
            let mid = vec2(x + 10.0 * sin(roll), front_of(x, size, t) + (44.0 - 46.0 * n + 14.0 * sin(roll * 1.3 + n) + 74.0 * (hash(vec2(one, n + 5.0)) - 0.5)) * big);
            let r = wide * (0.5 + 0.44 * fract(own * 7.0));
            let q = (at - mid) / r;
            // Its outline and its surface are uneven, and turn with it.
            let rough = powder(q * 2.6 + vec2(own * 40.0, -roll)) * 0.6 + powder(q * 6.5 + vec2(-roll, own * 90.0)) * 0.4;
            let l = length(q) + 0.42 * (rough - 0.5);
            if (l >= 1.0) { continue; }
            let up = clamp(0.62 - 0.62 * q.y - 0.24 * q.x + 0.7 * (rough - 0.5), 0.0, 1.0);
            let a = (1.0 - smoothstep(0.72, 1.0, l)) * (1.0 - 0.14 * n);
            c = mix(c, vec4(mix(shade, white, up), 1.0), a);
        }
    }
    // Lumps that fly ahead.
    let p = vec2(at.x, at.y - front * 1.12) / (24.0 * big);
    let i = floor(p);
    let own = hash(i + 3.0);
    let ahead = 1.0 - smoothstep(20.0, 210.0 * big, at.y - front);
    let ball = length(p - i - 0.3 - 0.4 * vec2(own, hash(i + 8.0))) - 0.2 * own * own * ahead;
    return mix(c, vec4(white, 1.0), clamp(0.5 - ball * 24.0 * big * k, 0.0, 1.0) * step(0.35, own) * step(front, at.y) * ahead);
}
@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let k = s.b.x;
    let size = s.rect.zw / k;
    let at = (pos.xy - s.rect.xy) / k;
    let t = s.a.z;
    let v = at - s.a.xy;
    let far = length(max(s.a.xy, size - s.a.xy));
    let turn = atan2(v.y, v.x);
    let kind = i32(s.a.w);
    // How far outside the opening this place lies, and how wide and strong the edge is there.
    var d = 0.0;
    var wide = 0.0;
    var push = 0.0;
    var fade = 1.2;
    var rim = s.rim.rgb;
    switch kind {
        // Minimal: two edges part from where it was pressed.
        case 1: {
            let reach = max(s.a.x, size.x - s.a.x);
            d = abs(v.x) - reach * t * 1.02;
            wide = 2.0;
        }
        // Material: a scalloped disc that turns as it grows.
        case 2: {
            let r = far * 1.12 * t;
            d = length(v) - r * (1.0 + 0.045 * cos(12.0 * (turn + t * 1.4)));
            wide = 14.0 * (1.0 - t);
        }
        // Glass: a drop, bending what is seen at its edge.
        case 3: {
            d = length(v) - far * 1.05 * t;
            let near = clamp(1.0 - d / 90.0, 0.0, 1.0);
            push = near * near * 46.0 * step(0.0, d);
            fade = 10.0;
        }
        // Magazine: a leaf drawn across, its edge a little aslant.
        case 4: {
            let all = size.x + size.y * 0.18;
            d = (size.x - at.x) + (size.y - at.y) * 0.18 - all * t;
            wide = 3.0;
        }
        // Arcade: large pixels, the nearer the sooner.
        case 5: {
            let cell = 26.0;
            let c = (floor(at / cell) + 0.5) * cell;
            d = length(c - s.a.xy) + (hash(floor(at / cell)) - 0.5) * 260.0 - (far + 150.0) * t;
            wide = 0.0;
            fade = 0.6;
        }
        // Comic: a star with a black line.
        case 6: {
            let r = far * 1.75 * t;
            let ray = abs(fract(turn / 6.2831853 * 14.0 + 0.5) - 0.5) * 2.0;
            d = length(v) - r * mix(0.62, 1.0, ray);
            d *= 0.55;
            wide = 11.0;
        }
        // Ink: a wet edge that runs in fibres.
        case 7: {
            let run = noise(turn * 9.0 + 40.0, 1.0) * 0.6 + noise(turn * 34.0 + 90.0, 2.0) * 0.4;
            d = length(v) - far * 1.3 * t * (0.78 + 0.22 * run)
                - (noise(at.x * 0.22, floor(at.y * 0.5)) - 0.5) * 9.0;
            wide = 30.0 * (0.3 + run) * (1.0 - t * 0.7);
            fade = 2.0;
        }
        // Metro: the round sign of a station, with its bar.
        case 8: {
            d = length(v) - far * 1.08 * t;
            wide = select(20.0, 20.0 + 130.0 * (1.0 - t), abs(v.y) < 17.0);
        }
        // Cosmos: an orbit with the marks of an instrument.
        case 9: {
            d = length(v) - far * 1.08 * t;
            let mark = abs(fract(turn / 6.2831853 * 120.0) - 0.5) * 2.0;
            let long = select(15.0, 30.0, abs(fract(turn / 6.2831853 * 12.0) - 0.5) > 0.45);
            wide = select(2.5, long, mark > 0.86);
        }
        // Scrapbook: a hole torn into the page, white along the edge.
        case 10: {
            let jag = (noise(turn * 22.0 + 140.0, 1.0) - 0.5) * 26.0
                + (noise(turn * 90.0 + 600.0, 2.0) - 0.5) * 9.0;
            d = length(v) - far * 1.1 * t + jag * min(t * 6.0, 1.0);
            wide = 7.0 + 11.0 * noise(turn * 40.0 + 260.0, 3.0);
        }
        // Deco: a fan that unfolds from below, with a golden rim.
        case 11: {
            let w = at - vec2(size.x * 0.5, size.y * 1.12);
            let r = length(w);
            d = (abs(atan2(w.x, -w.y)) - 1.6 * t) * r;
            wide = select(4.0, 0.0, d > 7.0 && d < 12.0) + select(0.0, 12.0, d >= 12.0 && d < 13.5);
        }
        // Desktop: a window that opens in steps, its outlines hurrying ahead.
        case 12: {
            let now = floor(t * 16.0 + 0.5) / 16.0;
            d = apart(at, size, now);
            wide = 3.0;
            for (var i = 1; i < 5; i++) {
                let ahead = apart(at, size, now + f32(i) * 0.085 * (1.0 - now * 0.5));
                if (abs(ahead) < 1.5) {
                    wide = d + 2.0;
                }
            }
            fade = 0.6;
        }
        // Cinema: the new picture opens between two black bars, and they leave last.
        case 13: {
            let open = 1.0 - pow(1.0 - clamp(t / 0.8, 0.0, 1.0), 2.6);
            let y = abs(at.y - size.y * 0.5);
            let bar = size.y * 0.5 * open;
            d = y - bar;
            let left = size.y * 0.17 * (1.0 - smoothstep(0.55, 1.0, t));
            wide = max(left, 1.0 - t * 2.0);
            // Perforated, like the film it is on.
            let hole = abs(fract(at.x / 34.0) - 0.5) * 34.0;
            if (d > 16.0 && d < 30.0 && hole < 8.0 && left > 40.0) { wide = 0.0; }
            fade = 0.8;
        }
        // Summit: snow comes down over the window and takes the old one with it.
        case 24: { return avalanche(at, size, t, k); }
        // Piano: the window is a keyboard, and a hand runs over it to both sides from where it was pressed.
        case 23: {
            let n = max(round(size.x / 92.0), 5.0);
            let one = size.x / n;
            let i = floor(at.x / one);
            let reach = max(s.a.x, size.x - s.a.x);
            let late = abs((i + 0.5) * one - s.a.x) / reach * 0.52;
            let u = clamp((t - late) / 0.46, 0.0, 1.0);
            // First it only goes down a little, as a key does.
            let e = 0.05 * smoothstep(0.0, 0.22, u) + 1.0 * pow(smoothstep(0.16, 1.0, u), 1.6);
            d = select(at.y - size.y * e, 9999.0, u <= 0.0);
            if (u >= 1.0) { d = -9999.0; }
            wide = select(0.0, 3.0, u > 0.0);
            let side = min(at.x - i * one, (i + 1.0) * one - at.x);
            // The gaps between the keys that move.
            if (d > 0.0 && u > 0.0 && side < 1.0) { d = 0.4; }
        }
        // Departures: long flaps turn over from the top to the bottom, first where it was pressed.
        case 22: {
            let n = max(round(size.y / 84.0), 4.0);
            let tall = size.y / n;
            let i = floor(at.y / tall);
            let column = floor(at.x / size.x * 6.0);
            let late = abs((column + 0.5) / 6.0 - s.a.x / size.x) * 0.24 + i / n * 0.42;
            let u = clamp((t - late) / (1.0 - 0.66), 0.0, 1.0);
            let y = at.y - (i + 0.5) * tall;
            // The old picture goes thin over its hinge.
            let half = tall * 0.5 * cos(u * u * 1.5708);
            d = select(abs(y) - half, -9999.0, u <= 0.0);
            d = select(-d, 9999.0, u <= 0.0);
            if (u >= 1.0) { d = -9999.0; }
            wide = select(0.0, 3.0 + 26.0 * u, u > 0.0);
            rim = vec3(0.075, 0.08, 0.09);
        }
        // Pool: water runs in over everything, with foam at its front.
        case 21: {
            let x = (at.x - s.a.x) / size.x;
            let ahead = 0.16 * exp(-x * x * 9.0) * sin(3.1416 * t);
            let e = t * t * (3.0 - 2.0 * t);
            let wave = 0.026 * sin(x * 9.0 + t * 7.0) + 0.014 * sin(x * 21.0 - t * 11.0) + 0.006 * sin(x * 47.0 + t * 17.0);
            d = size.y * (1.2 - 1.42 * e - ahead + wave) - at.y;
            // What lies below the shallow part of it is bent.
            push = 34.0 * exp(-max(d, 0.0) / 40.0) * (1.0 - t);
            let foam = noise(at.x * 0.06 + t * 5.0, 1.0) + 0.6 * noise(at.x * 0.17 - t * 7.0, 2.0);
            wide = (10.0 + 30.0 * foam) * smoothstep(0.0, 0.1, t) * (1.0 - t * t);
            fade = 0.86;
            rim = vec3(0.95, 0.985, 1.0);
        }
        // Gallery: the lamps go on one after the other, first where it was pressed, and in their light
        // hangs what is new.
        case 20: {
            d = 9999.0;
            for (var i = 0; i < 4; i++) {
                let m = (f32(i) + 0.5) / 4.0 * size.x;
                let late = abs(m - s.a.x) / size.x * 0.42;
                let g = clamp((t - late) / (1.0 - late), 0.0, 1.0);
                if (g <= 0.0) { continue; }
                let y = at.y / size.y;
                let wide = size.x * (0.02 + 0.32 * g * g) * (0.24 + 0.76 * y) + size.x * 0.24 * smoothstep(0.45, 1.0, g);
                let low = size.y * 1.25 * smoothstep(0.0, 0.42, g);
                d = min(d, max(abs(at.x - m) - wide, at.y - low));
            }
            wide = 30.0 * (1.0 - t);
            fade = 0.7;
            rim = vec3(1.0, 0.95, 0.84);
        }
        // Mercury: a puddle runs out from the place, and drops ahead of it run into it.
        case 19: {
            let r = far * 1.16 * t * t * (2.2 - 1.2 * t);
            d = length(v) - r * (1.0 + 0.05 * sin(turn * 3.0 + t * 4.0) + 0.035 * sin(turn * 7.0 - t * 6.0));
            for (var i = 0; i < 9; i++) {
                let n = f32(i);
                let a = n * 0.698 + 0.4 * hash(vec2(n, 1.0));
                let m = vec2(cos(a), sin(a)) * (r * 1.14 + 60.0 * hash(vec2(n, 2.0)) * smoothstep(0.0, 0.2, t));
                let e = length(v - m) - (r * 0.05 + 16.0 * hash(vec2(n, 4.0))) * smoothstep(0.02, 0.2, t);
                let h = max(90.0 - abs(d - e), 0.0) / 90.0;
                d = min(d, e) - h * h * 22.5;
            }
            // Its edge is round and mirrors the room.
            wide = 20.0 * (1.0 - t * t);
            push = 26.0 * exp(-max(d, 0.0) / 24.0) * (1.0 - t);
            let q = clamp(d / max(wide, 0.1) * 2.0 - 1.0, -1.0, 1.0);
            let up = q * v.y / max(length(v), 1.0) + 0.2 * q * v.x / max(length(v), 1.0) + 0.1 * sin(turn * 3.0);
            rim = mix(vec3(0.05, 0.055, 0.085), vec3(1.0), clamp(1.0 - smoothstep(-0.12, 0.02, up) + 0.9 * smoothstep(0.14, 0.7, up), 0.0, 1.0));
        }
        // Dither: it falls apart in square dots, first where it was pressed.
        case 18: {
            let cell = 6.0;
            let i = floor(at / cell);
            let away = length((i + 0.5) * cell - s.a.xy) / far;
            let gone = clamp(t * 1.7 - 0.7 * away, 0.0, 1.0);
            d = select(9.0, -9.0, gone * 1.01 > order(i));
            fade = 1.0;
        }
        // Blueprint: the sheet is taken away square by square, each along one of its sides.
        case 17: {
            let cell = 100.0;
            let i = floor(at / cell);
            let q = at - i * cell;
            let late = 0.72 * length((i + 0.5) * cell - s.a.xy) / far + 0.28 * hash(i);
            let e = clamp((t - late * 0.62) / 0.38, 0.0, 1.0);
            let gone = e * e * (3.0 - 2.0 * e) * cell;
            d = select(q.x, q.y, hash(i + 7.0) > 0.5) - gone;
            if (e <= 0.0) { d = 9.0; }
            if (e >= 1.0) { d = -9.0; }
            wide = select(0.0, 2.0, e > 0.0 && e < 1.0);
            fade = 1.0;
        }
        // Cards: the page lies in cards on the table, and they are turned over in a wave.
        case 16: {
            let n = max(round(size.x / 150.0), 3.0);
            let cell = vec2(size.x / n, size.x / n * 1.4);
            let i = floor(at / cell);
            let mid = (i + 0.5) * cell;
            let late = length(mid - s.a.xy) / far;
            let e = clamp((t - late * 0.62) / 0.38, 0.0, 1.0);
            let p = abs(at - mid);
            let half = cell * 0.5;
            // What is left of the old one gets narrower.
            d = max(p.x - half.x * cos(1.5707963 * e * e * (3.0 - 2.0 * e)), p.y - half.y);
            d = -d;
            wide = select(0.0, 2.2, e > 0.0);
            fade = 1.0;
        }
        // Grand Prix: a flag is drawn across.
        case 15: {
            let cell = clamp(size.y / 22.0, 16.0, 38.0);
            let x = at.x + at.y * 0.22;
            d = x - (size.x + size.y * 0.22 + cell * 6.0) * t;
            let i = floor(d / cell);
            let j = floor(at.y / cell);
            // The squares get rarer ahead of it.
            let some = hash(vec2(i, j)) < 1.25 - i / 5.0;
            let odd = (i32(i + j + 400.0) & 1) == 0;
            wide = select(0.0, d + 2.0, i >= 0.0 && i < 5.0 && odd && some);
            fade = 0.8;
        }
        // Chrono: a hand goes once around the place that was pressed.
        case 14: {
            let gone = t * t * (3.0 - 2.0 * t) * 1.02;
            let there = fract(turn / 6.2831853 + 1.25);
            d = (there - gone) * 6.2831853 * length(v);
            wide = 3.0;
        }
        // Lithic: a cut stone.
        default: {
            let q = abs(v);
            let cut = max(max(q.x, q.y), (q.x + q.y) * 0.72);
            d = cut - (max(size.x, size.y) + 40.0) * t;
            wide = 3.0;
        }
    }
    let away = normalize(v + vec2(0.001, 0.0));
    let uv = clamp((at - away * push) / size, vec2(0.0), vec2(1.0));
    let was = textureSampleLevel(old, soft, uv, 0.0).rgb;
    let stays = clamp(d * k / fade + 0.5, 0.0, 1.0);
    // The edge lies on the old picture's side of the opening.
    var line = 0.0;
    if (wide > 0.0) {
        line = clamp((wide - d) * k + 0.5, 0.0, 1.0) * s.rim.a;
    }
    let c = mix(was, rim, line);
    return vec4(c * stays, stays);
}

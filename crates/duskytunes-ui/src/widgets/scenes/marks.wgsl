// The small pictures of the later interfaces, for the settings. p.x: which interface.

const ROUNDS_ITSELF = -1;

fn draw(kind: i32, at: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    return metro(at, size);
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

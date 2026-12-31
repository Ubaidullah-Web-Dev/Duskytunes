//! Opens menus and dialogs out of the point they belong to, and closes them back into it. Every
//! interface has its own way of doing that.

use super::fade::along;
use crate::face::{self, Face};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Operation, Tree, Widget};
use iced::advanced::{mouse, overlay, renderer, Clipboard, Renderer as _, Shell};
use iced::border::Radius;
use iced::{
    window, Border, Color, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme,
    Transformation, Vector,
};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

pub const OPEN: Duration = Duration::from_millis(210);
pub const CLOSE: Duration = Duration::from_millis(130);

#[derive(Debug, Clone, Copy, PartialEq)]
enum Manner {
    /// Grows. How small it starts, how far it flies past its size, and how far it rises.
    Grow { small: f32, past: f32, rise: f32 },
    /// Uncovered from the edge it hangs on, sideways or downwards, in `steps` jumps (0 is smooth),
    /// with a bar of this thickness on the moving edge.
    Unroll { sideways: bool, steps: f32, bar: f32 },
    /// Opens from the middle to both sides like the doors of a train.
    Doors { bar: f32 },
    /// Four stars fly from the point it belongs to into its corners, with lines between them.
    Chart,
    /// Rises in five parts like a tower, the middle first, each with a bar on its edge.
    Tower,
    /// A line across, which then opens up like an old television.
    Tube,
    /// Pulled out of the corner it hangs on.
    Corner,
    /// The outlines of a window grow one after the other, then it is there.
    Frames,
    /// The masks above and below a screen move apart.
    Masks { bar: f32 },
    /// Uncovered in this many ticks. Each is quick, then it stands for a moment.
    Ticks { n: f32, bar: f32 },
    /// Two pens draw the frame from the corner it hangs on, then it is filled from there.
    Pens,
    /// Dots gather until they are a sheet, and the rest comes out of it.
    Gathers,
    /// A drop falls and spreads out until it is a sheet.
    Spreads,
    /// Comes up out of the water and sways until it lies still.
    Floats,
    /// Long flaps turn over, one below the other, until all of it is there.
    Turns,
    /// Folded in three like a map, and opened leaf by leaf.
    Leaves,
    /// A lid of lacquer lies on it, and is opened.
    Lid,
    /// Let down on two wires from above.
    Hangs,
    /// A bar races across, and the rest follows behind it.
    Races { bar: f32 },
}

fn manner(f: Face) -> (Manner, u64) {
    match f {
        Face::Lithic => (Manner::Grow { small: 0.82, past: 0.0, rise: 0.0 }, 210),
        Face::Minimal => (Manner::Unroll { sideways: false, steps: 0.0, bar: 1.0 }, 240),
        Face::Material => (Manner::Grow { small: 0.6, past: 1.2, rise: 0.0 }, 330),
        Face::Glass => (Manner::Grow { small: 0.95, past: 0.5, rise: 26.0 }, 300),
        Face::Magazine => (Manner::Unroll { sideways: true, steps: 0.0, bar: 5.0 }, 280),
        Face::Arcade => (Manner::Tube, 280),
        Face::Comic => (Manner::Grow { small: 0.35, past: 2.6, rise: 0.0 }, 340),
        Face::Ink => (Manner::Unroll { sideways: false, steps: 0.0, bar: 11.0 }, 380),
        Face::Metro => (Manner::Doors { bar: 7.0 }, 300),
        Face::Cosmos => (Manner::Chart, 340),
        Face::Deco => (Manner::Tower, 340),
        Face::Desktop => (Manner::Corner, 190),
        Face::Cinema => (Manner::Masks { bar: 5.0 }, 320),
        Face::Summit => (Manner::Leaves, 460),
        Face::Piano => (Manner::Lid, 440),
        Face::Departures => (Manner::Turns, 380),
        Face::Pool => (Manner::Floats, 460),
        Face::Gallery => (Manner::Hangs, 380),
        Face::Mercury => (Manner::Spreads, 420),
        Face::Dither => (Manner::Gathers, 360),
        Face::Blueprint => (Manner::Pens, 340),
        Face::Cards => (Manner::Grow { small: 0.72, past: 1.0, rise: -34.0 }, 320),
        Face::Prix => (Manner::Races { bar: 7.0 }, 300),
        Face::Chrono => (Manner::Ticks { n: 5.0, bar: 2.0 }, 340),
        // Laid down like a note.
        Face::Scrapbook => (Manner::Grow { small: 1.09, past: 1.4, rise: -22.0 }, 260),
    }
}

/// From 0 to 1 and a little past it before it settles.
fn back(k: f32, past: f32) -> f32 {
    let t = k - 1.0;
    1.0 + (past + 1.0) * t.powi(3) + past * t.powi(2)
}

pub struct Pop<'a, M> {
    content: Element<'a, M>,
    from: (f32, f32),
    veil: Option<(Color, Radius)>,
    closing: bool,
    over: Duration,
    manner: Manner,
    edge: Color,
}

pub fn pop<'a, M>(content: impl Into<Element<'a, M>>) -> Pop<'a, M> {
    Pop {
        content: content.into(),
        from: (0.5, 0.5),
        veil: None,
        closing: false,
        over: OPEN,
        manner: Manner::Grow { small: 0.93, past: 0.0, rise: 0.0 },
        edge: Color::TRANSPARENT,
    }
}

impl<M> Pop<'_, M> {
    pub fn from(mut self, x: f32, y: f32) -> Self {
        self.from = (x, y);
        self
    }
    pub fn small(mut self, k: f32) -> Self {
        self.manner = Manner::Grow { small: k, past: 0.0, rise: 0.0 };
        self
    }
    /// Opens the way the interface does. `edge`: the colour of the bar on the moving edge.
    /// Large things start closer to their full size.
    pub fn as_worn(mut self, edge: Color, large: bool) -> Self {
        let (manner, ms) = manner(face::now());
        self.manner = match manner {
            Manner::Grow { small, past, rise } if large => {
                Manner::Grow { small: 1.0 - (1.0 - small) * 0.45, past, rise: rise * 1.6 }
            }
            Manner::Corner if large => Manner::Frames,
            m => m,
        };
        self.over = Duration::from_millis(if self.manner == Manner::Frames { 260 } else { ms });
        self.edge = edge;
        self
    }
    pub fn veil(mut self, c: Color, radius: impl Into<Radius>) -> Self {
        self.veil = Some((c, radius.into()));
        self
    }
    pub fn closing(mut self, on: bool) -> Self {
        self.closing = on;
        self.over = if on { CLOSE } else { self.over };
        self
    }
    pub fn over(mut self, d: Duration) -> Self {
        self.over = d;
        self
    }
}

struct State {
    closing: bool,
    since: Option<Instant>,
    at: f32,
    /// Tells its rows from those of the page behind it.
    place: u32,
}

/// The part of `b` that shows at `k`, and the bars on its moving edges.
fn uncovered(
    b: Rectangle,
    from: (f32, f32),
    k: f32,
    how: Manner,
) -> (Rectangle, [Option<Rectangle>; 2]) {
    // A frame may have a hard shadow beside it.
    const SHADOW: f32 = 12.0;
    let (mut c, mut bars) = (b, [None, None]);
    match how {
        Manner::Unroll { sideways, steps, bar } => {
            let k = if steps > 0.0 { (k * steps).ceil() / steps } else { k };
            if sideways {
                c.width = b.width * k;
                bars[0] = Some(Rectangle { x: c.x + c.width - bar, width: bar, ..b });
            } else {
                c.height = b.height * k;
                c.y = b.y + (b.height - c.height) * from.1;
                let out = if bar > 8.0 { 7.0 } else { 0.0 };
                let roll = |y: f32| Rectangle {
                    x: b.x - out,
                    y: y - bar / 2.0,
                    width: b.width + 2.0 * out,
                    height: bar,
                };
                bars[0] = (from.1 < 0.95).then(|| roll(c.y + c.height));
                bars[1] = (from.1 > 0.05).then(|| roll(c.y));
            }
        }
        Manner::Doors { bar } => {
            c.width = b.width * k;
            c.x = b.x + (b.width - c.width) / 2.0;
            bars[0] = Some(Rectangle { width: bar.min(c.width), ..c });
            bars[1] = Some(Rectangle { x: c.x + (c.width - bar).max(0.0), width: bar, ..c });
        }
        Manner::Masks { bar } => {
            c.height = b.height * k;
            c.y = b.y + (b.height - c.height) / 2.0;
            bars[0] = Some(Rectangle { height: bar.min(c.height), ..c });
            bars[1] = Some(Rectangle { y: c.y + (c.height - bar).max(0.0), height: bar, ..c });
        }
        Manner::Races { bar } => {
            let ahead = (k * 1.5).min(1.0);
            c.width = b.width * k * k * (3.0 - 2.0 * k);
            let end = b.x + b.width;
            let x = (b.x + b.width * ahead - bar).min(end - bar);
            // It is gone as soon as it is through.
            let left = (end - x).min(bar) * ((1.0 - k) * 4.0).min(1.0);
            bars[0] = Some(Rectangle { x, width: left, ..b });
            bars[1] = Some(Rectangle { x: c.x + c.width, width: (x - c.x - c.width) * 0.6, ..b })
                .filter(|q| q.width > 0.0)
                .map(|q| Rectangle {
                    x: x - q.width,
                    y: b.y + b.height * 0.5 - 1.0,
                    height: 2.0,
                    ..q
                });
        }
        Manner::Ticks { n, bar } => {
            let part = (k * n).fract() / 0.62;
            let k = ((k * n).floor() + 1.0 - (1.0 - part.min(1.0)).powi(3)) / n;
            c.height = b.height * k.min(1.0);
            c.y = b.y + (b.height - c.height) * from.1;
            bars[0] =
                (from.1 < 0.95).then(|| Rectangle { y: c.y + c.height - bar, height: bar, ..b });
            bars[1] = (from.1 > 0.05).then(|| Rectangle { height: bar, y: c.y, ..b });
        }
        Manner::Chart => {
            (c.width, c.height) = (b.width * k, b.height * k);
            c.x = b.x + (b.width - c.width) * from.0;
            c.y = b.y + (b.height - c.height) * from.1;
        }
        Manner::Tube => {
            const LINE: f32 = 4.0;
            let wide = (k / 0.4).min(1.0);
            let tall = (((k - 0.4) / 0.6).clamp(0.0, 1.0) * 7.0).ceil() / 7.0;
            c.width = b.width * wide;
            c.x = b.x + (b.width - c.width) / 2.0;
            c.height = LINE + (b.height - LINE) * tall;
            c.y = b.y + (b.height - c.height) * from.1;
            if tall <= 0.0 {
                bars[0] = Some(c);
            }
        }
        Manner::Corner => {
            (c.width, c.height) = (b.width * k, b.height * k);
            c.x = b.x + (b.width - c.width) * from.0.round();
            c.y = b.y + (b.height - c.height) * from.1.round();
        }
        Manner::Pens => {
            let t = ((k - 0.42) / 0.58).clamp(0.0, 1.0);
            c.height = b.height * t;
            c.y = b.y + (b.height - c.height) * from.1.round();
        }
        Manner::Frames => {
            // It is only the outlines until the first of them has arrived.
            if k < 0.72 {
                (c.width, c.height) = (0.0, 0.0);
            }
        }
        Manner::Grow { .. }
        | Manner::Tower
        | Manner::Gathers
        | Manner::Spreads
        | Manner::Hangs
        | Manner::Turns
        | Manner::Lid
        | Manner::Leaves
        | Manner::Floats => {}
    }
    if c.width >= b.width {
        c.width += SHADOW;
    }
    (c, bars)
}

/// The five parts of a tower at `k`, each with the bar on its moving edge.
fn floors(b: Rectangle, down: bool, k: f32) -> [(Rectangle, Rectangle); 5] {
    const BAR: f32 = 2.0;
    // Frames throw a shadow.
    let out = 14.0;
    let wide = b.width / 5.0;
    std::array::from_fn(|i| {
        let late = (i as f32 - 2.0).abs() * 0.17;
        let t = ((k - late) / (1.0 - 0.34)).clamp(0.0, 1.0);
        let h = b.height * t;
        let y = if down { b.y } else { b.y + b.height - h };
        let x = b.x + i as f32 * wide;
        let edge = if down { y + h - BAR } else { y };
        let bar =
            Rectangle { x, y: edge, width: wide, height: if t < 1.0 { BAR.min(h) } else { 0.0 } };
        let mut part = Rectangle { x, y, width: wide, height: h };
        if i == 0 {
            (part.x, part.width) = (x - out, wide + out);
        }
        if i == 4 {
            part.width += out;
        }
        (part, bar)
    })
}

impl<M> Pop<'_, M> {
    fn outlines(&self, r: &mut Renderer, b: Rectangle, k: f32) {
        let start = Size::new(120.0f32.min(b.width), 70.0f32.min(b.height));
        for i in 0..4 {
            let t = (k * 1.45 - 0.12 * i as f32).clamp(0.0, 1.0);
            let t = 1.0 - (1.0 - t) * (1.0 - t);
            let (w, h) = (
                start.width + (b.width - start.width) * t,
                start.height + (b.height - start.height) * t,
            );
            let bounds = Rectangle {
                x: (b.x + (b.width - w) * self.from.0).round(),
                y: (b.y + (b.height - h) * self.from.1).round(),
                width: w.round(),
                height: h.round(),
            };
            let color = Color { a: self.edge.a * (1.0 - 0.2 * i as f32), ..self.edge };
            let border = Border { color, width: 2.0, ..Border::default() };
            let q = renderer::Quad { bounds, border, ..renderer::Quad::default() };
            r.fill_quad(q, Color::TRANSPARENT);
        }
    }
    /// Every line runs on a little after its corner, and the ends go back in once all is there.
    fn pens(&self, r: &mut Renderer, b: Rectangle, k: f32) {
        const THICK: f32 = 1.6;
        let t = 1.0 - (1.0 - (k / 0.62).min(1.0)).powi(2);
        let out = 9.0 * (1.0 - ((k - 0.72) / 0.28).clamp(0.0, 1.0));
        let (right, low) = (self.from.0 > 0.5, self.from.1 > 0.5);
        let mut line = |x: f32, y: f32, width: f32, height: f32| {
            let bounds = Rectangle { x, y, width, height };
            let q = renderer::Quad { bounds, snap: false, ..renderer::Quad::default() };
            r.fill_quad(q, self.edge);
        };
        let (w, h) = ((b.width + 2.0 * out) * t, (b.height + 2.0 * out) * t);
        let x = if right { b.x + b.width + out - w } else { b.x - out };
        let y = if low { b.y + b.height + out - h } else { b.y - out };
        line(x, b.y, w, THICK);
        line(x, b.y + b.height - THICK, w, THICK);
        line(b.x, y, THICK, h);
        line(b.x + b.width - THICK, y, THICK, h);
    }
    fn corners(&self, r: &mut Renderer, c: Rectangle, k: f32) {
        use super::scene::{scene, Kind};
        let border = Border { color: self.edge, width: 1.2, ..Border::default() };
        let q = renderer::Quad { bounds: c, border, ..renderer::Quad::default() };
        r.fill_quad(q, Color::TRANSPARENT);
        let far = 13.0 * (1.0 - k).powf(0.4);
        let (x, y) = ([c.x, c.x + c.width], [c.y, c.y + c.height]);
        for i in 0..4 {
            let at = Rectangle::new(Point::new(x[i % 2], y[i / 2]), Size::ZERO).expand(20.0);
            let p = [far, k * 1.6, 0.5 * (1.0 - k)];
            scene(Kind::Star, &p, &[self.edge, self.edge]).paint(r, at);
        }
    }
}

fn next() -> u32 {
    static LAST: AtomicU32 = AtomicU32::new(0);
    LAST.fetch_add(1, Ordering::Relaxed) + 1
}

impl<M> Widget<M, Theme, Renderer> for Pop<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        let at = if self.closing { 1.0 } else { 0.0 };
        tree::State::new(State { closing: self.closing, since: None, at, place: next() })
    }
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }
    fn diff(&self, tree: &mut Tree) {
        let s = tree.state.downcast_mut::<State>();
        if s.closing != self.closing {
            *s = State { closing: self.closing, since: None, at: s.at, place: s.place };
        }
        tree.diff_children(std::slice::from_ref(&self.content));
    }
    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }
    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }
    fn layout(&mut self, tree: &mut Tree, r: &Renderer, limits: &layout::Limits) -> layout::Node {
        self.content.as_widget_mut().layout(&mut tree.children[0], r, limits)
    }
    fn operate(&mut self, tree: &mut Tree, l: Layout<'_>, r: &Renderer, op: &mut dyn Operation) {
        self.content.as_widget_mut().operate(&mut tree.children[0], l, r, op);
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        r: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            let s = tree.state.downcast_mut::<State>();
            let end = if s.closing { 0.0 } else { 1.0 };
            if s.at != end {
                let k = along(*s.since.get_or_insert(*now), *now, self.over);
                s.at = if s.closing { 1.0 - k } else { k };
                if s.at != end {
                    shell.request_redraw();
                }
            }
        }
        if self.closing {
            return;
        }
        let _here = super::hover::place(tree.state.downcast_ref::<State>().place);
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            r,
            clipboard,
            shell,
            viewport,
        );
    }
    fn draw(
        &self,
        tree: &Tree,
        r: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let State { at: k, place, .. } = *tree.state.downcast_ref::<State>();
        let _here = super::hover::place(place);
        let (c, t) = (self.content.as_widget(), &tree.children[0]);
        if k >= 1.0 {
            return c.draw(t, r, theme, style, layout, cursor, viewport);
        }
        if k <= 0.0 {
            return;
        }
        let b = layout.bounds();
        let (small, past, rise) = match self.manner {
            Manner::Grow { small, past, rise } => (small, past, rise),
            Manner::Tower => {
                let floors = floors(b, self.from.1 < 0.6, k);
                for clip in floors.iter().filter_map(|f| f.0.intersection(viewport)) {
                    r.with_layer(clip, |r| {
                        c.draw(t, r, theme, style, layout, mouse::Cursor::Unavailable, &clip);
                    });
                }
                r.with_layer(*viewport, |r| {
                    for (_, bounds) in floors.into_iter().filter(|f| f.1.height > 0.0) {
                        let q = renderer::Quad { bounds, ..renderer::Quad::default() };
                        r.fill_quad(q, self.edge);
                    }
                });
                return;
            }
            Manner::Gathers => {
                let way = match self.from.1 {
                    y if y < 0.35 => 3.0,
                    y if y > 0.65 => 1.0,
                    _ => 4.0,
                };
                let ground = self.veil.map_or(self.edge, |v| Color { a: 1.0, ..v.0 });
                let come = (k / 0.7).min(1.0) * 2.1;
                r.with_layer(*viewport, |r| {
                    use super::scene::{scene, Kind};
                    let p = [5.0, come, come - 1.1, way, 1.0];
                    scene(Kind::Shade, &p, &[ground]).paint(r, b);
                });
                iced_wgpu::fading::faded((k - 0.42) / 0.58, || {
                    r.with_layer(*viewport, |r| {
                        c.draw(t, r, theme, style, layout, mouse::Cursor::Unavailable, viewport);
                    });
                });
                return;
            }
            Manner::Spreads => {
                let (ground, round) = self.veil.map_or((self.edge, 26.0), |v| (v.0, v.1.top_left));
                let ground = Color { a: 1.0, ..ground };
                let [dark, bright] = face::metal(self.edge);
                let e = back(k, 0.9).clamp(0.0, 1.0);
                r.with_layer(*viewport, |r| {
                    use super::scene::{scene, Kind};
                    let p = [e, round, self.from.0, self.from.1];
                    scene(Kind::Spreads, &p, &[dark, bright, ground]).paint(r, b);
                });
                iced_wgpu::fading::faded((k - 0.5) / 0.5, || {
                    r.with_layer(*viewport, |r| {
                        c.draw(t, r, theme, style, layout, mouse::Cursor::Unavailable, viewport);
                    });
                });
                return;
            }
            Manner::Leaves => {
                const N: usize = 3;
                const SHADOW: f32 = 48.0;
                use crate::theme::mix;
                let see = (k / 0.16).min(1.0);
                let up = self.from.1 < 0.5;
                let one = b.height / N as f32;
                // How far the leaf `i` has been turned over: a half of it is seen from behind.
                let far = |i: usize| {
                    let from = 0.08 + 0.42 * (i as f32 - 1.0);
                    let u = ((k - from) / 0.5).clamp(0.0, 1.0);
                    if i == 0 {
                        1.0
                    } else {
                        u * u * (3.0 - 2.0 * u)
                    }
                };
                let place = |y: f32, h: f32| Rectangle {
                    // `y` is measured from the edge it hangs on.
                    y: if up { b.y + y } else { b.y + b.height - y - h },
                    height: h,
                    ..b
                };
                iced_wgpu::fading::faded(see, || {
                    let mut open = one;
                    for i in 1..N {
                        open += one * (-(far(i) * std::f32::consts::PI).cos()).max(0.0);
                    }
                    let room = if k >= 1.0 { SHADOW } else { 0.0 };
                    let clear = place(0.0, open);
                    let around = Rectangle {
                        x: clear.x - SHADOW,
                        width: clear.width + 2.0 * SHADOW,
                        y: if up { clear.y - SHADOW } else { clear.y - room },
                        height: clear.height + SHADOW + room,
                    };
                    if let Some(open) = around.intersection(viewport) {
                        r.with_layer(open, |r| {
                            c.draw(t, r, theme, style, layout, mouse::Cursor::Unavailable, &open);
                        });
                    }
                    let (ground, round) =
                        self.veil.map_or((self.edge, 4.0), |v| (v.0, v.1.top_left));
                    let ground = Color { a: 1.0, ..ground };
                    r.with_layer(*viewport, |r| {
                        for i in 1..N {
                            let u = far(i);
                            if u <= 0.0 && i > 1 && far(i - 1) < 1.0 || u >= 1.0 {
                                continue;
                            }
                            let turn = (u * std::f32::consts::PI).cos();
                            let line = one * i as f32;
                            let h = one * turn.abs();
                            // Before it stands upright its back lies over the leaf before it.
                            let (at, dark) = if turn > 0.0 {
                                (place(line - h, h), 0.05 + 0.2 * (1.0 - turn))
                            } else {
                                (place(line, h), 0.34 * (1.0 + turn))
                            };
                            let shade = |a: f32| Color { a, ..Color::BLACK };
                            let fill = if turn > 0.0 {
                                mix(ground, Color::BLACK, dark)
                            } else {
                                shade(dark)
                            };
                            let border = Border { radius: round.into(), ..Border::default() };
                            let q =
                                renderer::Quad { bounds: at, border, ..renderer::Quad::default() };
                            if h > 0.5 {
                                r.fill_quad(q, fill);
                            }
                            if turn > 0.0 && h > 2.0 {
                                let y = if up { at.y } else { at.y + at.height - 1.0 };
                                let bounds = Rectangle { y, height: 1.0, ..at };
                                let q = renderer::Quad { bounds, ..renderer::Quad::default() };
                                r.fill_quad(q, Color { a: 0.8, ..self.edge });
                            }
                        }
                    });
                });
                return;
            }
            Manner::Lid => {
                // It is there first, and turns over the hinge that is further away.
                let see = (k / 0.22).min(1.0);
                let u = ((k - 0.16) / 0.84).clamp(0.0, 1.0);
                let u = u * u * (3.0 - 2.0 * u);
                let rest = (u * std::f32::consts::FRAC_PI_2).cos();
                let high = b.height * rest;
                let up = self.from.1 < 0.5;
                let lid = Rectangle {
                    y: if up { b.y } else { b.y + b.height - high },
                    height: high,
                    ..b
                };
                iced_wgpu::fading::faded(see, || {
                    // Nothing is seen through the lid, only what it has uncovered.
                    let around = b.expand(48.0);
                    let open = match high {
                        h if h < 1.0 => around,
                        h if up => {
                            let y = b.y + h - 1.0;
                            Rectangle { y, height: around.y + around.height - y, ..around }
                        }
                        h => Rectangle { height: b.height - h + 49.0, ..around },
                    };
                    if let Some(open) = open.intersection(viewport).filter(|_| u > 0.0) {
                        r.with_layer(open, |r| {
                            c.draw(t, r, theme, style, layout, mouse::Cursor::Unavailable, &open);
                        });
                    }
                    if high < 1.0 {
                        return;
                    }
                    let (ground, round) =
                        self.veil.map_or((self.edge, 6.0), |v| (v.0, v.1.top_left));
                    let dark = crate::theme::luma(ground) < 0.4;
                    // It catches the light as it turns.
                    let light = (u * std::f32::consts::PI).sin();
                    let to = |k: f32| Color {
                        a: 1.0,
                        ..crate::theme::mix(
                            ground,
                            if k < 0.0 { Color::BLACK } else { Color::WHITE },
                            k.abs(),
                        )
                    };
                    let (near, far) = if dark { (0.05, 0.02) } else { (0.3, -0.05) };
                    let lit = iced::gradient::Linear::new(iced::Degrees(168.0))
                        .add_stop(0.0, to(far))
                        .add_stop(
                            (0.18 + 0.5 * u).min(0.9),
                            to(near + if dark { 0.22 } else { 0.3 } * light),
                        )
                        .add_stop(1.0, to(far));
                    let border = Border { radius: round.into(), ..Border::default() };
                    let shadow = iced::Shadow {
                        color: Color { a: 0.5 * light, ..Color::BLACK },
                        offset: iced::Vector::new(0.0, if up { 9.0 } else { -9.0 }),
                        blur_radius: 22.0,
                    };
                    r.with_layer(*viewport, |r| {
                        let q = renderer::Quad {
                            bounds: lid,
                            border,
                            shadow,
                            ..renderer::Quad::default()
                        };
                        r.fill_quad(q, iced::Background::Gradient(lit.into()));
                        // The strip of brass along its edge.
                        let y = if up { lid.y + lid.height - 1.6 } else { lid.y };
                        let bounds = Rectangle {
                            x: lid.x + round,
                            y,
                            width: lid.width - 2.0 * round,
                            height: 1.6,
                        };
                        r.fill_quad(
                            renderer::Quad { bounds, ..renderer::Quad::default() },
                            self.edge,
                        );
                    });
                });
                return;
            }
            Manner::Turns => {
                let n = (b.height / 64.0).round().clamp(3.0, 9.0);
                let tall = b.height / n;
                let down = self.from.1 < 0.5;
                for i in 0..n as usize {
                    let nr = if down { i as f32 } else { n - 1.0 - i as f32 };
                    let late = nr / n * 0.5;
                    let u = ((k - late) / 0.5).clamp(0.0, 1.0);
                    if u <= 0.0 {
                        continue;
                    }
                    let open = 1.0 - (1.0 - u) * (1.0 - u);
                    let (first, last) = (i == 0, i as f32 + 1.0 >= n);
                    let y = b.y + i as f32 * tall;
                    // Shadows and corners belong to the outer ones.
                    let out = if u >= 1.0 { 48.0 } else { 0.0 };
                    let mut part = Rectangle {
                        x: b.x - out,
                        y: y + tall * 0.5 * (1.0 - open),
                        width: b.width + 2.0 * out,
                        height: tall * open,
                    };
                    if first {
                        part.y -= out;
                        part.height += out;
                    }
                    if last {
                        part.height += out;
                    }
                    let Some(part) = part.intersection(viewport) else { continue };
                    r.with_layer(part, |r| {
                        c.draw(t, r, theme, style, layout, cursor, &part);
                        if u < 1.0 {
                            let shade = Color { a: 0.5 * (1.0 - open), ..Color::BLACK };
                            let line = Rectangle { x: b.x, y, width: b.width, height: tall };
                            r.with_layer(part, |r| {
                                let q =
                                    renderer::Quad { bounds: line, ..renderer::Quad::default() };
                                r.fill_quad(q, shade);
                            });
                        }
                    });
                }
                return;
            }
            Manner::Floats => {
                let left = 1.0 - k;
                let e = if self.closing { k } else { back(k, 1.9) };
                let far = (b.height * 0.2).clamp(26.0, 64.0);
                let side = if self.closing { 0.0 } else { (k * 8.0).sin() * 9.0 * left };
                let large = 0.965 + 0.035 * e;
                let (cx, cy) = (b.center_x(), b.center_y());
                let to = Transformation::translate(side, far * (1.0 - e))
                    * Transformation::translate(cx * (1.0 - large), cy * (1.0 - large))
                    * Transformation::scale(large);
                iced_wgpu::fading::faded((k * 2.4).min(1.0), || {
                    r.with_layer(*viewport, |r| {
                        r.with_transformation(to, |r| {
                            let cursor = mouse::Cursor::Unavailable;
                            c.draw(t, r, theme, style, layout, cursor, &(*viewport * to.inverse()));
                        });
                    });
                });
                return;
            }
            Manner::Hangs => {
                let far = (b.height * 0.24).clamp(34.0, 90.0);
                let e = if self.closing { k } else { back(k, 1.5) };
                let down = Transformation::translate(0.0, -far * (1.0 - e));
                let see = (k * 2.6).min(1.0);
                // The wires are gone as soon as it hangs still.
                let wire = Color { a: 0.7 * see * (1.0 - k.powi(4)), ..self.edge };
                let long = far * 1.6 + 60.0;
                r.with_layer(*viewport, |r| {
                    for x in [0.14, 0.86] {
                        let bounds = Rectangle {
                            x: b.x + b.width * x - 0.6,
                            y: b.y - far * (1.0 - e) - long,
                            width: 1.2,
                            height: long + 2.0,
                        };
                        let q = renderer::Quad { bounds, snap: false, ..renderer::Quad::default() };
                        let clear = Color { a: 0.0, ..wire };
                        let fades = iced::gradient::Linear::new(0.0)
                            .add_stop(0.0, wire)
                            .add_stop(1.0, clear);
                        r.fill_quad(q, iced::Background::Gradient(fades.into()));
                    }
                });
                iced_wgpu::fading::faded(see, || {
                    r.with_layer(*viewport, |r| {
                        r.with_transformation(down, |r| {
                            let cursor = mouse::Cursor::Unavailable;
                            let seen = *viewport * down.inverse();
                            c.draw(t, r, theme, style, layout, cursor, &seen);
                        });
                    });
                });
                return;
            }
            m => {
                let (clip, bars) = uncovered(b, self.from, k, m);
                if let Some(clip) = clip.intersection(viewport) {
                    r.with_layer(clip, |r| {
                        c.draw(t, r, theme, style, layout, mouse::Cursor::Unavailable, &clip);
                    });
                }
                r.with_layer(*viewport, |r| {
                    for bounds in bars.into_iter().flatten() {
                        let radius = if bounds.height > 8.0 { 4.0 } else { 0.0 };
                        let border = Border { radius: radius.into(), ..Border::default() };
                        let q = renderer::Quad { bounds, border, ..renderer::Quad::default() };
                        r.fill_quad(q, self.edge);
                    }
                    if m == Manner::Frames {
                        self.outlines(r, b, k);
                    }
                    if m == Manner::Pens {
                        self.pens(r, b, k);
                    }
                    if m == Manner::Chart {
                        self.corners(r, uncovered(b, self.from, k.min(0.999), m).0, k);
                    }
                });
                return;
            }
        };
        let at = Point::new(b.x + b.width * self.from.0, b.y + b.height * self.from.1);
        let size = small + (1.0 - small) * if self.closing { k } else { back(k, past) };
        let place = Transformation::translate(at.x, at.y + rise * (1.0 - k))
            * Transformation::scale(size)
            * Transformation::translate(-at.x, -at.y);
        r.with_layer(*viewport, |r| {
            r.with_transformation(place, |r| {
                c.draw(t, r, theme, style, layout, mouse::Cursor::Unavailable, viewport);
            });
        });
        if let Some((v, radius)) = self.veil {
            r.with_layer(*viewport, |r| {
                r.with_transformation(place, |r| {
                    let border = Border { radius, ..Border::default() };
                    let q = renderer::Quad { bounds: b, border, ..renderer::Quad::default() };
                    r.fill_quad(q, Color { a: v.a * (1.0 - k), ..v });
                });
            });
        }
    }
    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        r: &Renderer,
    ) -> mouse::Interaction {
        if self.closing {
            return mouse::Interaction::default();
        }
        self.content.as_widget().mouse_interaction(&tree.children[0], layout, cursor, viewport, r)
    }
    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        r: &Renderer,
        viewport: &Rectangle,
        t: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(&mut tree.children[0], layout, r, viewport, t)
    }
}

impl<'a, M: 'a> From<Pop<'a, M>> for Element<'a, M> {
    fn from(p: Pop<'a, M>) -> Self {
        Element::new(p)
    }
}

pub struct Shade {
    color: Color,
    closing: bool,
}
pub fn shade(color: Color, closing: bool) -> Shade {
    Shade { color, closing }
}

impl<M> Widget<M, Theme, Renderer> for Shade {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        let at = if self.closing { 1.0 } else { 0.0 };
        tree::State::new(State { closing: self.closing, since: None, at, place: next() })
    }
    fn diff(&self, tree: &mut Tree) {
        let s = tree.state.downcast_mut::<State>();
        if s.closing != self.closing {
            *s = State { closing: self.closing, since: None, at: s.at, place: s.place };
        }
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }
    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::atomic(limits, Length::Fill, Length::Fill)
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        _: Layout<'_>,
        _: mouse::Cursor,
        _: &Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        _: &Rectangle,
    ) {
        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            let s = tree.state.downcast_mut::<State>();
            let end = if s.closing { 0.0 } else { 1.0 };
            if s.at != end {
                let over = if s.closing { CLOSE } else { OPEN };
                let k = along(*s.since.get_or_insert(*now), *now, over);
                s.at = if s.closing { 1.0 - k } else { k };
                if s.at != end {
                    shell.request_redraw();
                }
            }
        }
    }
    fn draw(
        &self,
        tree: &Tree,
        r: &mut Renderer,
        _: &Theme,
        _: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
    ) {
        let k = tree.state.downcast_ref::<State>().at;
        let c = Color { a: self.color.a * k, ..self.color };
        if c.a > 0.0 {
            let q = renderer::Quad { bounds: layout.bounds(), ..renderer::Quad::default() };
            r.fill_quad(q, c);
        }
    }
}

impl<'a, M: 'a> From<Shade> for Element<'a, M> {
    fn from(s: Shade) -> Self {
        Element::new(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_interface_ends_up_showing_all_of_it() {
        let b = Rectangle { x: 10.0, y: 20.0, width: 200.0, height: 300.0 };
        for f in Face::ALL {
            for from in [(0.0, 0.0), (0.5, 0.5), (0.0, 1.0)] {
                let mut last = -1.0;
                for i in 0..=20 {
                    let k = i as f32 / 20.0;
                    let (c, _) = uncovered(b, from, k, manner(f).0);
                    let area = c.width * c.height;
                    assert!(area >= last, "{f:?} never shrinks while it opens");
                    last = area;
                }
                let (c, _) = uncovered(b, from, 1.0, manner(f).0);
                assert!(c.y <= b.y && c.height >= b.height && c.width >= b.width, "{f:?}");
            }
        }
        assert!(back(1.0, 2.6) == 1.0 && back(0.7, 2.6) > 1.0 && back(0.0, 2.6).abs() < 1e-5);
    }
}

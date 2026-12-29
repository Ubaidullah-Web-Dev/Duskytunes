//! What is drawn with a pen while you look at it: frames with their measures, technical figures, and
//! the wheel of moods. A `Drawn` holds one picture of the shader, a few words, and maybe a cover.

use super::fade::{still, Fade};
use super::scene::{scene, waits, Kind, Scene};
use crate::app::Message;
use iced::advanced::layout::{self, Layout};
use iced::advanced::text::{self, paragraph::Plain, Renderer as _};
use iced::advanced::widget::{tree, Operation, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Renderer as _, Shell};
use iced::{
    window, Color, Element, Event, Font, Length, Padding, Point, Rectangle, Renderer, Size, Theme,
};
use std::time::{Duration, Instant};

type Para = Plain<<Renderer as text::Renderer>::Paragraph>;

/// How things are right now.
#[derive(Debug, Clone, Copy)]
pub struct Moment {
    /// How far it is drawn.
    pub drawn: f32,
    /// How much it is touched.
    pub hot: f32,
    /// For how long its parts have moved, in seconds.
    pub turned: f32,
    /// How loud it is, 0 while nothing moves.
    pub loud: f32,
    /// How much it moves: it gathers speed, and takes a moment to stand still.
    pub pace: f32,
}

pub struct Word {
    pub text: String,
    pub size: f32,
    pub font: Font,
    pub ink: Color,
    /// Its middle: a part of the size, and pixels on top of that.
    pub at: ((f32, f32), (f32, f32)),
}

type Paint<'a> = Box<dyn Fn(Moment, &[Size]) -> Scene + 'a>;

pub struct Drawn<'a> {
    paint: Paint<'a>,
    kind: Kind,
    size: Size<Length>,
    words: Vec<Word>,
    inside: Option<(Element<'a, Message>, Point)>,
    /// It is drawn again when this changes.
    key: u64,
    late: f32,
    lasts: f32,
    /// What else counts as touching it.
    near: Padding,
    /// How far its lines reach over its edge.
    room: f32,
    turns: bool,
    runs: bool,
    /// Large enough for every frame to be seen.
    flows: bool,
    /// As wide as these words are.
    fits: Option<(String, f32, Font)>,
    less: f32,
    /// How far it is turned.
    tilt: Option<Box<dyn Fn(Moment) -> f32 + 'a>>,
    /// It is rolled out from above. The colour of what is still rolled up.
    rolled: Option<Color>,
}

/// `paint` gets the moment, and how large the words are.
pub fn drawn<'a>(kind: Kind, paint: impl Fn(Moment, &[Size]) -> Scene + 'a) -> Drawn<'a> {
    Drawn {
        paint: Box::new(paint),
        kind,
        size: Size::new(Length::Fill, Length::Fill),
        words: Vec::new(),
        inside: None,
        key: 0,
        late: 0.0,
        lasts: 0.7,
        near: Padding::ZERO,
        room: 0.0,
        turns: false,
        runs: false,
        flows: false,
        fits: None,
        less: 0.0,
        tilt: None,
        rolled: None,
    }
}

impl<'a> Drawn<'a> {
    pub fn size(mut self, w: impl Into<Length>, h: impl Into<Length>) -> Self {
        self.size = Size::new(w.into(), h.into());
        self
    }
    pub fn word(mut self, w: Word) -> Self {
        self.words.push(w);
        self
    }
    pub fn holds(mut self, e: impl Into<Element<'a, Message>>, at: Point) -> Self {
        self.inside = Some((e.into(), at));
        self
    }
    pub fn key(mut self, k: u64) -> Self {
        self.key = k;
        self
    }
    /// When it begins and how long it takes, in seconds.
    pub fn when(mut self, late: f32, lasts: f32) -> Self {
        (self.late, self.lasts) = (late, lasts);
        self
    }
    pub fn near(mut self, p: Padding) -> Self {
        self.near = p;
        self
    }
    pub fn room(mut self, r: f32) -> Self {
        self.room = r;
        self
    }
    /// Its parts move under the pointer, and all the time if `on`.
    pub fn turns(mut self, on: bool) -> Self {
        (self.turns, self.runs) = (true, on);
        self
    }
    /// The same for what is large: it follows the music in every frame.
    pub fn flows(mut self, on: bool) -> Self {
        (self.turns, self.runs, self.flows) = (true, on, true);
        self
    }
    /// The picture in it is turned by this around the middle. The scene has to do it itself.
    pub fn tilts(mut self, angle: impl Fn(Moment) -> f32 + 'a) -> Self {
        self.tilt = Some(Box::new(angle));
        self
    }
    pub fn unrolls(mut self, back: Color) -> Self {
        self.rolled = Some(back);
        self
    }
    /// `less`: the empty room beside the letters.
    pub fn wide_like(mut self, s: String, size: f32, font: Font, less: f32) -> Self {
        self.fits = Some((s, size, font));
        self.less = less;
        self
    }
}

#[derive(Default)]
struct State {
    key: u64,
    since: Option<Instant>,
    drawn: f32,
    hot: Fade,
    over: bool,
    rate: f32,
    turned: f32,
    last: Option<Instant>,
    set: Vec<(String, u32, Para)>,
    fits: (String, [u32; 2], f32),
}

fn spec(s: &str, size: f32, font: Font, wide: f32) -> text::Text<String, Font> {
    text::Text {
        content: s.to_string(),
        bounds: Size::new(wide, f32::INFINITY),
        size: size.into(),
        line_height: text::LineHeight::Relative(1.2),
        font,
        align_x: text::Alignment::Default,
        align_y: iced::alignment::Vertical::Top,
        shaping: text::Shaping::Advanced,
        wrapping: if wide.is_finite() { text::Wrapping::Word } else { text::Wrapping::None },
    }
}
fn grown(b: Rectangle, p: Padding) -> Rectangle {
    Rectangle {
        x: b.x - p.left,
        y: b.y - p.top,
        width: b.width + p.left + p.right,
        height: b.height + p.top + p.bottom,
    }
}
fn soft(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl State {
    fn sizes(&self) -> Vec<Size> {
        self.set.iter().map(|w| w.2.min_bounds()).collect()
    }
    /// How far the pen is. It asks for frames until it is done.
    fn draws(&mut self, now: Instant, late: f32, lasts: f32) -> bool {
        if still() {
            self.drawn = 1.0;
        }
        if self.drawn >= 1.0 {
            return false;
        }
        let gone = now.saturating_duration_since(*self.since.get_or_insert(now)).as_secs_f32();
        self.drawn = ((gone - late) / lasts).clamp(0.0, 1.0);
        self.drawn < 1.0
    }
}

impl Widget<Message, Theme, Renderer> for Drawn<'_> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        let drawn = if still() { 1.0 } else { 0.0 };
        tree::State::new(State { key: self.key, drawn, ..State::default() })
    }
    fn children(&self) -> Vec<Tree> {
        self.inside.iter().map(|i| Tree::new(&i.0)).collect()
    }
    fn diff(&self, tree: &mut Tree) {
        let s = tree.state.downcast_mut::<State>();
        if s.key != self.key {
            (s.key, s.since) = (self.key, None);
            s.drawn = if still() { 1.0 } else { 0.0 };
        }
        let all: Vec<_> = self.inside.iter().map(|i| &i.0).collect();
        tree.diff_children(&all);
    }
    fn size(&self) -> Size<Length> {
        self.size
    }
    fn layout(&mut self, tree: &mut Tree, r: &Renderer, limits: &layout::Limits) -> layout::Node {
        let s = tree.state.downcast_mut::<State>();
        s.set.truncate(self.words.len());
        for (i, w) in self.words.iter().enumerate() {
            let same = |k: &(String, u32, Para)| k.0 == w.text && k.1 == w.size.to_bits();
            if !s.set.get(i).is_some_and(same) {
                let para = Para::new(spec(&w.text, w.size, w.font, f32::INFINITY));
                let one = (w.text.clone(), w.size.to_bits(), para);
                if i < s.set.len() {
                    s.set[i] = one;
                } else {
                    s.set.push(one);
                }
            }
        }
        let mut size = limits.resolve(self.size.width, self.size.height, Size::ZERO);
        if let Some((words, em, font)) = &self.fits {
            let key = [em.to_bits(), size.width.to_bits()];
            if s.fits.0 != *words || s.fits.1 != key {
                let para = Para::new(spec(words, *em, *font, size.width));
                s.fits = (words.clone(), key, para.min_bounds().width);
            }
            let least = s.set.first().map_or(0.0, |w| w.2.min_bounds().width) + 90.0;
            size.width = (s.fits.2 - self.less).max(least).min(size.width);
        }
        let node = self.inside.as_mut().map(|(e, at)| {
            let limits = layout::Limits::new(Size::ZERO, size);
            e.as_widget_mut().layout(&mut tree.children[0], r, &limits).move_to(*at)
        });
        layout::Node::with_children(size, node.into_iter().collect())
    }
    fn operate(&mut self, tree: &mut Tree, l: Layout<'_>, r: &Renderer, op: &mut dyn Operation) {
        if let (Some(i), Some(l)) = (&mut self.inside, l.children().next()) {
            i.0.as_widget_mut().operate(&mut tree.children[0], l, r, op);
        }
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        r: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let s = tree.state.downcast_mut::<State>();
        let b = layout.bounds();
        let over = cursor.position_over(grown(b, self.near)).is_some_and(|p| viewport.contains(p));
        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            s.over = over;
            let mut more = s.hot.step(over, *now, Duration::from_millis(260));
            if b.intersects(viewport) {
                more |= s.draws(*now, self.late, self.lasts) || waits(self.kind);
                let goes = self.turns && (over || self.runs) && !still();
                if goes || s.rate > 0.0 {
                    let dt = s.last.map_or(0.0, |l| now.saturating_duration_since(l).as_secs_f32());
                    let dt = dt.min(0.1);
                    // It gathers speed, and needs a moment to stand still.
                    let to = if goes { 1.0 } else { 0.0 };
                    s.rate += (to - s.rate) * (1.0 - (-dt * 4.0).exp());
                    if !goes && s.rate < 0.01 {
                        s.rate = 0.0;
                    }
                    s.turned = (s.turned + dt * s.rate) % 3600.0;
                    s.last = (s.rate > 0.0 || goes).then_some(*now);
                    match crate::ui::viz::beat(true, event).filter(|_| self.flows) {
                        Some(a) => shell.request_redraw_at(a.into_inner().1),
                        None if !more => {
                            shell.request_redraw_at(*now + crate::ui::viz::PACE);
                        }
                        None => {}
                    }
                }
                if more {
                    shell.request_redraw();
                }
            }
        } else if over != s.over {
            shell.request_redraw();
        }
        if let (Some(i), Some(l)) = (&mut self.inside, layout.children().next()) {
            let c = i.0.as_widget_mut();
            c.update(&mut tree.children[0], event, l, cursor, r, clipboard, shell, viewport);
        }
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
        let s = tree.state.downcast_ref::<State>();
        let b = layout.bounds();
        if !b.expand(self.room).intersects(viewport) {
            return;
        }
        let loud = if s.rate > 0.0 {
            let levels = crate::ui::viz::levels();
            let low = levels.len() / 5;
            let bass = levels.iter().take(low).sum::<f32>() / low.max(1) as f32;
            let own = 0.45 + 0.25 * (s.turned * 6.3).sin();
            s.rate * if self.runs { bass.min(1.0) } else { own }
        } else {
            0.0
        };
        let now = Moment { drawn: s.drawn, hot: s.hot.at, turned: s.turned, loud, pace: s.rate };
        let area = b.expand(self.room);
        let rolling = self.rolled.filter(|_| s.drawn < 1.0);
        let seen = match rolling {
            None => *viewport,
            Some(_) => {
                let long = area.height * (1.0 - (1.0 - s.drawn).powi(3));
                let open = Rectangle { height: long, ..area };
                let Some(open) = open.intersection(viewport) else { return };
                open
            }
        };
        let viewport = &seen;
        let all = |r: &mut Renderer| {
            if let (Some(i), Some(l)) = (&self.inside, layout.children().next()) {
                let draw = |r: &mut Renderer| {
                    i.0.as_widget().draw(&tree.children[0], r, theme, style, l, cursor, viewport);
                };
                match &self.tilt {
                    Some(t) => iced_wgpu::tilting::tilted(t(now), b.center(), || draw(r)),
                    None => draw(r),
                }
            }
            let paint = |r: &mut Renderer| (self.paint)(now, &s.sizes()).paint(r, area);
            match self.inside.is_some().then(|| area.intersection(viewport)).flatten() {
                // Its lines lie over the picture.
                Some(clip) => r.with_layer(clip, paint),
                None => paint(r),
            }
        };
        match rolling {
            None => all(r),
            Some(back) => {
                r.with_layer(seen, all);
                let thick = 5.0 + 15.0 * (1.0 - s.drawn);
                let bounds =
                    Rectangle { y: (seen.y + seen.height - thick).max(b.y), height: thick, ..b };
                let roll = |bounds, c: Color, round: f32| {
                    let border = iced::Border { radius: round.into(), ..iced::Border::default() };
                    (renderer::Quad { bounds, border, ..renderer::Quad::default() }, c)
                };
                r.with_layer(area.expand(20.0), |r| {
                    let dark = Color { a: 0.24, ..Color::BLACK };
                    for (q, c) in [
                        roll(Rectangle { y: bounds.y + 4.0, ..bounds }, dark, thick / 2.0),
                        roll(bounds, back, thick / 2.0),
                        roll(
                            Rectangle {
                                y: bounds.y + thick * 0.2,
                                height: thick * 0.22,
                                x: bounds.x + 3.0,
                                width: (bounds.width - 6.0).max(1.0),
                            },
                            Color { a: 0.45, ..Color::WHITE },
                            thick * 0.11,
                        ),
                    ] {
                        r.fill_quad(q, c);
                    }
                });
            }
        }
        let k = soft((s.drawn - 0.6) / 0.4);
        for (w, (.., para)) in self.words.iter().zip(&s.set) {
            let ((fx, fy), (x, y)) = w.at;
            let size = para.min_bounds();
            let at = Point::new(
                b.x + b.width * fx + x - size.width / 2.0,
                b.y + b.height * fy + y - size.height / 2.0,
            );
            r.fill_paragraph(para.raw(), at, Color { a: w.ink.a * k, ..w.ink }, *viewport);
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
        let Some((i, l)) = self.inside.as_ref().zip(layout.children().next()) else {
            return mouse::Interaction::default();
        };
        i.0.as_widget().mouse_interaction(&tree.children[0], l, cursor, viewport, r)
    }
}

impl<'a> From<Drawn<'a>> for Element<'a, Message> {
    fn from(d: Drawn<'a>) -> Self {
        Element::new(d)
    }
}

/// Somebody in the middle, and lines that lead to every mood around them.
pub struct Hub {
    pub all: Vec<(String, Message)>,
    pub middle: String,
    pub size: f32,
    pub font: Font,
    /// How far the lines reach.
    pub far: f32,
    /// The line, the thin ones, what is touched, and the ground.
    pub inks: [Color; 4],
}
/// From the end of a line to its word.
const REACH: f32 = 38.0;

#[derive(Default)]
struct Wheel {
    pen: State,
    on: Option<usize>,
    over: Option<usize>,
}

impl Hub {
    fn first(&self) -> f32 {
        let n = self.all.len().max(1) as f32;
        std::f32::consts::PI * (1.0 / n - 0.5)
    }
    fn tall(&self) -> f32 {
        self.far * 2.32
    }
    /// Where the words around it are, from the middle.
    fn places<'a>(&'a self, s: &'a State) -> impl Iterator<Item = Rectangle> + 'a {
        let one = std::f32::consts::TAU / self.all.len().max(1) as f32;
        s.sizes().into_iter().skip(1).enumerate().map(move |(i, size)| {
            let (y, x) = (self.first() + one * i as f32).sin_cos();
            let (at, y) = (x * self.far, y * self.far - size.height / 2.0);
            let x = if x > -0.1 { at + REACH } else { at - REACH - size.width };
            Rectangle::new(Point::new(x, y), size)
        })
    }
}

impl Widget<Message, Theme, Renderer> for Hub {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Wheel>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(Wheel::default())
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fixed(self.tall()))
    }
    fn layout(&mut self, tree: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        let s = &mut tree.state.downcast_mut::<Wheel>().pen;
        let words = std::iter::once(&self.middle).chain(self.all.iter().map(|a| &a.0));
        let key = |w: &String| (w.clone(), self.size.to_bits());
        let same = words.clone().map(key).eq(s.set.iter().map(|k| (k.0.clone(), k.1)));
        if !same {
            let set = |w: &String| Para::new(spec(w, self.size, self.font, f32::INFINITY));
            s.set = words.map(|w| (w.clone(), self.size.to_bits(), set(w))).collect();
        }
        layout::atomic(limits, Length::Fill, self.tall())
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _: &Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let s = tree.state.downcast_mut::<Wheel>();
        let b = layout.bounds();
        let over = cursor.position().filter(|p| viewport.contains(*p)).and_then(|p| {
            let p = Point::ORIGIN + (p - b.center());
            self.places(&s.pen).position(|r| r.expand([5.0, 10.0]).contains(p))
        });
        match event {
            Event::Window(window::Event::RedrawRequested(now)) => {
                s.over = over;
                if let Some(i) = over.filter(|i| s.on != Some(*i)) {
                    s.pen.hot = Fade::default();
                    s.on = Some(i);
                }
                let moves = s.pen.hot.step(over.is_some(), *now, Duration::from_millis(200));
                if b.intersects(viewport)
                    && (s.pen.draws(*now, 0.1, 1.3) || moves || waits(Kind::Hub))
                {
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(i) = over {
                    shell.publish(self.all[i].1.clone());
                    shell.capture_event();
                }
            }
            _ if over != s.over => shell.request_redraw(),
            _ => {}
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
        viewport: &Rectangle,
    ) {
        let s = tree.state.downcast_ref::<Wheel>();
        let b = layout.bounds();
        if !b.intersects(viewport) {
            return;
        }
        let (n, k) = (self.all.len() as f32, s.pen.drawn);
        let on = s.on.map_or(-1.0, |i| i as f32);
        let p = [b.width / 2.0, b.height / 2.0, self.far, n, on, s.pen.hot.at, k, self.first()];
        scene(Kind::Hub, &p, &self.inks).paint(r, b);
        let mid = b.center();
        let see = |k: f32, c: Color| Color { a: c.a * soft(k), ..c };
        if let Some((.., you)) = s.pen.set.first() {
            let size = you.min_bounds();
            let at = Point::new(mid.x - size.width / 2.0, mid.y - size.height / 2.0);
            r.fill_paragraph(you.raw(), at, see(k * 2.0, self.inks[0]), *viewport);
        }
        for (i, place) in self.places(&s.pen).enumerate() {
            let hot = if s.on == Some(i) { s.pen.hot.at } else { 0.0 };
            let c = crate::theme::mix(self.inks[0], self.inks[2], hot);
            let c = see((k * 1.8 - 1.3 - 0.3 * i as f32 / n) * 5.0, c);
            let at = mid + (place.position() - Point::ORIGIN);
            r.fill_paragraph(s.pen.set[i + 1].2.raw(), at, c, *viewport);
        }
    }
    fn mouse_interaction(
        &self,
        tree: &Tree,
        _: Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
        _: &Renderer,
    ) -> mouse::Interaction {
        match tree.state.downcast_ref::<Wheel>().over {
            Some(_) => mouse::Interaction::Pointer,
            None => mouse::Interaction::default(),
        }
    }
}

impl<'a> From<Hub> for Element<'a, Message> {
    fn from(h: Hub) -> Self {
        Element::new(h)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_words_around_the_wheel_do_not_touch() {
        let words = ["Workout", "Energize", "Feel good", "Relax", "Commute", "Party", "Romance"];
        let all = ["Sad", "Focus", "Sleep"].iter().chain(&words);
        let hub = Hub {
            all: all.map(|w| (w.to_string(), Message::Back)).collect(),
            middle: "You".into(),
            size: 17.0,
            font: Font::DEFAULT,
            far: 130.0,
            inks: [Color::BLACK; 4],
        };
        let set =
            |w: &str| (w.to_string(), 0, Para::new(spec(w, 17.0, Font::DEFAULT, f32::INFINITY)));
        let words = std::iter::once("You").chain(hub.all.iter().map(|a| a.0.as_str()));
        let s = State { set: words.map(set).collect(), ..State::default() };
        let at: Vec<_> = hub.places(&s).collect();
        assert_eq!(at.len(), 10);
        for (i, a) in at.iter().enumerate() {
            assert!(at[i + 1..].iter().all(|b| !a.intersects(b)), "{i}");
        }
    }
}

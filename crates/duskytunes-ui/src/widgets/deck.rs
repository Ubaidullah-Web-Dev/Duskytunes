//! Playing cards on a table. `Hand` is the queue as a fan: the song in front, the next ones beside
//! it, and what comes after them still face down. `Lying` is a single card, or a box of them, for
//! playlists and albums.

use super::cover;
use super::fade::{still, Fade};
use super::scene::{scene, waits, Kind};
use crate::app::Message;
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Operation, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Renderer as _, Shell};
use iced::widget::image::{FilterMethod, Handle};
use iced::{
    window, Color, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, Transformation,
    Vector,
};
use iced_wgpu::tilting;
use std::time::{Duration, Instant};

/// Paper, black, red, the back, the lines on it, and the shadow.
pub type Inks = [Color; 6];

/// How much of a card its square picture is wide.
pub const PICTURE: f32 = 0.72;
/// How high a card is for its width.
pub const TALL: f32 = 1.4;
/// Room for the shadow.
const ROOM: f32 = 34.0;

/// Which card the nth song of a queue is: a whole suit after the other.
pub fn dealt(n: usize) -> (u8, u8) {
    ((n % 13) as u8 + 1, (n / 13 % 4) as u8)
}
/// The best cards first, in changing suits, for things that are only laid out.
pub fn shown(n: usize) -> (u8, u8) {
    let high = [1, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2];
    (high[n % 13], ((n + n / 4) % 4) as u8)
}

/// How a card looks: with a frame around its picture, with pips as well, or only its corners.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Look {
    Framed = 0,
    Pips = 1,
    Plain = 2,
}

#[derive(Debug, Clone, Copy)]
struct Leaf {
    mid: Point,
    size: Size,
    angle: f32,
    /// 0: its face, 1: its back.
    over: f32,
    lift: f32,
    see: f32,
}
impl Leaf {
    fn area(&self) -> Rectangle {
        let (sin, cos) = self.angle.sin_cos();
        let (w, h) = (self.size.width, self.size.height);
        let half = Size::new(w * cos.abs() + h * sin.abs(), w * sin.abs() + h * cos.abs());
        let half = Vector::new(half.width / 2.0 + ROOM, half.height / 2.0 + ROOM);
        Rectangle::new(self.mid - half, Size::new(half.x * 2.0, half.y * 2.0))
    }
    fn holds(&self, p: Point) -> bool {
        let (v, (sin, cos)) = (p - self.mid, self.angle.sin_cos());
        let (x, y) = (v.x * cos + v.y * sin, v.y * cos - v.x * sin);
        x.abs() <= self.size.width / 2.0 && y.abs() <= self.size.height / 2.0
    }
    fn draw(&self, r: &mut Renderer, (rank, suit): (u8, u8), look: Look, inks: &Inks) {
        let p = [
            self.angle,
            self.size.width,
            self.size.height,
            self.over,
            rank as f32,
            suit as f32,
            look as u8 as f32,
            self.lift,
        ];
        let mut inks = *inks;
        inks[0].a *= self.see;
        inks[5].a *= self.see;
        scene(Kind::Leaf, &p, &inks).paint(r, self.area());
    }
    /// Its picture, squeezed as far as the card is turned.
    fn picture(&self, r: &mut Renderer, h: &Handle, px: f32) {
        let k = (self.over * std::f32::consts::PI).cos();
        if k <= 0.02 {
            return;
        }
        let area = Rectangle::new(self.mid, Size::ZERO).expand([px / 2.0, px * k / 2.0]);
        tilting::tilted(self.angle, self.mid, || {
            if k > 0.999 {
                return cover::draw(r, h, FilterMethod::Linear, area, 0.0.into(), self.see);
            }
            use iced::advanced::image::{Image, Renderer as _};
            r.draw_image(Image::new(h.clone()).opacity(self.see), area, area);
        });
    }
    /// What stands there while there is no picture.
    fn empty(&self, r: &mut Renderer, suit: u8, px: f32, inks: &Inks) {
        let k = (self.over * std::f32::consts::PI).cos();
        if k <= 0.02 {
            return;
        }
        let ink = if suit % 2 == 1 { inks[2] } else { inks[1] };
        let ink = Color { a: 0.16 * self.see, ..ink };
        let area = Rectangle::new(self.mid, Size::ZERO).expand(px * 0.34);
        scene(Kind::Suit, &[suit as f32, self.angle, 1.0 - k], &[ink]).paint(r, area);
    }
}

/// Where something has to be drawn that was placed at `from`, so that it lies on a card.
fn carried(from: Rectangle, mid: Point, size: Size) -> Transformation {
    let k = (size.width / from.width.max(1.0)).min(size.height / from.height.max(1.0));
    let c = from.center();
    Transformation::translate(mid.x - c.x * k, mid.y - c.y * k) * Transformation::scale(k)
}

/// A single card with its picture, wherever it is.
pub fn one(
    r: &mut Renderer,
    (mid, size, angle): (Point, Size, f32),
    over: f32,
    card: (u8, u8),
    art: Option<&Handle>,
    inks: &Inks,
) {
    let l = Leaf { mid, size, angle, over, lift: 0.4, see: 1.0 };
    l.draw(r, card, Look::Pips, inks);
    let px = size.width * PICTURE;
    match art {
        Some(h) => l.picture(r, h, px),
        None => l.empty(r, card.1, px, inks),
    }
}

pub struct Card {
    /// Its place in the queue.
    pub at: i64,
    pub art: Option<Handle>,
    /// The picture that is still missing.
    pub want: Option<String>,
    pub press: Option<Message>,
}

pub struct Hand<'a> {
    pub cards: Vec<Card>,
    pub now: i64,
    /// Changes with the song.
    pub key: u64,
    /// The cover or the film of the song.
    pub front: Element<'a, Message>,
    /// How large the film is, if there is one.
    pub film: Option<Size>,
    pub size: Size,
    pub inks: Inks,
}

/// How wide a card of a hand is that has this much room.
pub fn width_in(room: Size) -> f32 {
    (room.width / 2.92).min(room.height / 1.82).floor()
}
/// How large a film may be in the same room.
pub fn film_in(room: Size) -> f32 {
    (room.width * 0.72).min(room.height * 1.26).floor()
}

/// The card below a film.
fn film_card(f: Size) -> Size {
    Size::new(f.width + f.height * 0.36, f.height * 1.16)
}

const REST: f32 = -3.0;
/// How far a card is turned that is `o` places away from the one in front, in degrees.
fn angle_at(o: f32) -> f32 {
    const AT: [f32; 7] = [-19.0, -13.0, REST, 7.5, 16.5, 24.5, 26.0];
    let x = (o + 2.0).clamp(0.0, 5.999);
    let i = x as usize;
    AT[i] + (AT[i + 1] - AT[i]) * (x - i as f32)
}
fn soft(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

struct State {
    key: u64,
    goal: i64,
    at: f32,
    speed: f32,
    /// How far the fan is open, in time.
    open: f32,
    /// The whole hand was dealt again, so the front is turned over too.
    fresh: bool,
    lifts: Vec<(i64, Fade)>,
    over: Option<i64>,
    last: Option<Instant>,
    asked: Vec<String>,
}

const OPENS: f32 = 0.85;

impl State {
    fn resting(key: u64, now: i64) -> State {
        State {
            key,
            goal: now,
            at: now as f32,
            speed: 0.0,
            open: 1.0,
            fresh: false,
            lifts: Vec::new(),
            over: None,
            last: None,
            asked: Vec::new(),
        }
    }
    fn step(&mut self, dt: f32) {
        if still() {
            (self.at, self.speed, self.open, self.fresh) = (self.goal as f32, 0.0, 1.0, false);
            return;
        }
        let goal = self.goal as f32;
        // Songs far away are not dealt one by one.
        self.at = self.at.clamp(goal - 2.0, goal + 2.0);
        let n = (dt / 0.004).ceil().max(1.0);
        for _ in 0..n as usize {
            self.speed += ((goal - self.at) * 74.0 - self.speed * 16.4) * dt / n;
            self.at += self.speed * dt / n;
        }
        if (goal - self.at).abs() < 0.0012 && self.speed.abs() < 0.01 {
            (self.at, self.speed) = (goal, 0.0);
        }
        self.open = (self.open + dt / OPENS).min(1.0);
        self.fresh &= self.open < 1.0;
    }
    fn rests(&self) -> bool {
        self.at == self.goal as f32 && self.open >= 1.0
    }
    fn lift(&self, i: i64) -> f32 {
        self.lifts.iter().find(|l| l.0 == i).map_or(0.0, |l| l.1.at)
    }
}

impl Hand<'_> {
    fn leaf(&self, b: Rectangle, s: &State, i: i64, lifted: bool) -> Leaf {
        let w = width_in(self.size);
        let o = i as f32 - s.at;
        // It goes a little further than it has to and comes back.
        let t = s.open - 1.0;
        let open = (1.0 + 2.3 * t.powi(3) + 1.3 * t.powi(2)).max(0.0);
        let film = self.film.is_some();
        let near = (1.0 - o.abs()).max(0.0);
        let mut angle = REST + (angle_at(o) - REST) * open;
        // A hinge far below holds them.
        let far = w * 2.45;
        let rest = REST.to_radians();
        let hinge = Point::new(
            b.x + w * 1.2 + (b.width - w * 2.92).max(0.0) * 0.5 - far * rest.sin(),
            b.y + w * 0.78 + (b.height - w * 1.82).max(0.0) * 0.5 + far * rest.cos(),
        );
        let lift = if lifted { s.lift(i) } else { 0.0 };
        if lifted {
            // The others make room for the one that is touched.
            for (j, k) in &s.lifts {
                angle += (i - j).signum() as f32 * 2.6 * k.at;
            }
        }
        let a = angle.to_radians();
        let far = far + w * 0.085 * lift;
        let mut mid = hinge + Vector::new(far * a.sin(), -far * a.cos());
        // Two cards that change their places pass each other at a distance.
        let pass = (std::f32::consts::PI * o.abs().min(1.0)).sin();
        mid.x += pass * w * if o < 0.0 { -0.36 } else { 0.15 };
        let grow = 0.93 + 0.07 * (-(1.7 * o).powi(2)).exp() + 0.02 * lift;
        let see = if o < -1.0 { 2.0 + o } else { 1.0 }.min(4.0 - o).clamp(0.0, 1.0);
        let known = self.cards.iter().any(|c| c.at == i);
        let mut over = if known || i <= self.now { soft(o - 2.0) } else { 1.0 };
        if s.fresh {
            over = over.max(1.0 - soft((s.open - 0.12 - 0.08 * o.max(0.0)) / 0.5));
        }
        let mut size = Size::new(w * grow, w * TALL * grow);
        let mut angle = a;
        if let (true, Some(f)) = (film, self.film) {
            // A film is not turned, and its card is wider than it is high.
            let wide = film_card(f);
            angle *= 1.0 - near;
            let mix = |a: f32, b: f32| a + (b - a) * near;
            size = Size::new(mix(size.width, wide.width), mix(size.height, wide.height));
            let c = b.center();
            mid = Point::new(mix(mid.x, c.x), mix(mid.y, c.y));
        }
        Leaf { mid, size, angle, over, lift: lift.max(pass * 0.7), see }
    }
    /// The nearest to the front lies on top. These are from below to above.
    fn order(s: &State) -> Vec<i64> {
        let first = s.at.floor() as i64;
        let mut all: Vec<i64> = (first - 1..=first + 4).collect();
        let far = |i: &i64| (*i as f32 - s.at).abs();
        all.sort_by(|a, b| far(b).total_cmp(&far(a)));
        all
    }
    fn there(&self, i: i64) -> bool {
        i >= self.now || self.cards.iter().any(|c| c.at == i)
    }
    fn hit(&self, b: Rectangle, s: &State, cursor: mouse::Cursor) -> Option<i64> {
        let p = cursor.position()?;
        Self::order(s)
            .into_iter()
            .rev()
            .filter(|i| self.there(*i))
            .find(|i| {
                let l = self.leaf(b, s, *i, false);
                l.see > 0.5 && l.holds(p)
            })
            .filter(|i| self.card(*i).is_some_and(|c| c.press.is_some()))
    }
    fn card(&self, i: i64) -> Option<&Card> {
        self.cards.iter().find(|c| c.at == i)
    }
    fn picture(&self) -> Size {
        let px = (width_in(self.size) * PICTURE).round();
        self.film.unwrap_or(Size::new(px, px))
    }
}

impl Widget<Message, Theme, Renderer> for Hand<'_> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State {
            open: if still() { 1.0 } else { 0.0 },
            ..State::resting(self.key, self.now)
        })
    }
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.front)]
    }
    fn diff(&self, tree: &mut Tree) {
        let s = tree.state.downcast_mut::<State>();
        if s.key != self.key && s.goal == self.now && !still() {
            // Another queue: everything is dealt once more.
            (s.open, s.fresh) = (0.0, true);
        }
        if s.goal != self.now {
            s.lifts.clear();
        }
        (s.key, s.goal) = (self.key, self.now);
        tree.diff_children(std::slice::from_ref(&self.front));
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(self.size.width), Length::Fixed(self.size.height))
    }
    fn layout(&mut self, tree: &mut Tree, r: &Renderer, _: &layout::Limits) -> layout::Node {
        let pic = self.picture();
        let limits = layout::Limits::new(Size::ZERO, pic);
        let n = self.front.as_widget_mut().layout(&mut tree.children[0], r, &limits);
        let s = State::resting(0, self.now);
        let mid = self.leaf(Rectangle::with_size(self.size), &s, self.now, false).mid;
        let half = Vector::new(n.size().width / 2.0, n.size().height / 2.0);
        layout::Node::with_children(self.size, vec![n.move_to(mid - half)])
    }
    fn operate(&mut self, tree: &mut Tree, l: Layout<'_>, r: &Renderer, op: &mut dyn Operation) {
        if let Some(l) = l.children().next() {
            self.front.as_widget_mut().operate(&mut tree.children[0], l, r, op);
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
        let seen = b.expand(ROOM).intersects(viewport);
        let inside = cursor.position().is_some_and(|p| viewport.contains(p));
        let over = if seen && inside { self.hit(b, s, cursor) } else { None };
        match event {
            Event::Window(window::Event::RedrawRequested(now)) => {
                s.over = over;
                if let Some(i) = over.filter(|i| s.lifts.iter().all(|l| l.0 != *i)) {
                    s.lifts.push((i, Fade::default()));
                }
                let mut more = false;
                for (i, f) in &mut s.lifts {
                    more |= f.step(over == Some(*i), *now, Duration::from_millis(230));
                }
                s.lifts.retain(|(i, f)| f.at > 0.0 || over == Some(*i));
                if !s.rests() {
                    let dt = s.last.map_or(0.0, |l| now.saturating_duration_since(l).as_secs_f32());
                    s.step(dt.min(0.05));
                    s.last = (!s.rests()).then_some(*now);
                    more = true;
                }
                if seen {
                    for want in self.cards.iter().filter_map(|c| c.want.as_ref()) {
                        if !s.asked.contains(want) {
                            s.asked.truncate(24);
                            s.asked.insert(0, want.clone());
                            shell.publish(Message::WantArt(want.clone()));
                        }
                    }
                    if more || waits(Kind::Leaf) {
                        shell.request_redraw();
                    }
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(m) = over.and_then(|i| self.card(i)).and_then(|c| c.press.clone()) {
                    shell.publish(m);
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) => {
                if over == Some(self.now) {
                    shell.publish(Message::NowMenu);
                    shell.capture_event();
                }
            }
            _ if over != s.over => shell.request_redraw(),
            _ => {}
        }
        if let Some(l) = layout.children().next() {
            let c = self.front.as_widget_mut();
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
        if !b.expand(ROOM).intersects(viewport) {
            return;
        }
        for i in Self::order(s).into_iter().filter(|i| self.there(*i)) {
            let l = self.leaf(b, s, i, true);
            let Some(clip) = l.area().intersection(viewport) else { continue };
            if l.see <= 0.0 {
                continue;
            }
            let front = i == self.now;
            let film = front && self.film.is_some();
            let card = self.card(i);
            let which = dealt(i.max(0) as usize);
            let px = (l.size.width * PICTURE).min(l.size.height * 0.86);
            // Nothing is on the card yet that will be dealt later.
            let look = if film { Look::Plain } else { Look::Pips };
            r.with_layer(clip, |r| {
                l.draw(r, which, look, &self.inks);
                let rests = front && s.rests() && card.is_some_and(|c| c.art.is_some());
                let child = film && l.over < 0.001 || rests;
                if let (true, Some(at)) = (child, layout.children().next()) {
                    let c = self.front.as_widget();
                    // Its card may be pushed aside, lifted, or still on its way.
                    let (from, card) = (at.bounds(), l.size);
                    let room = match self.film.filter(|_| film) {
                        Some(f) => {
                            let wide = film_card(f);
                            let k = (card.width / wide.width).min(card.height / wide.height);
                            f * k
                        }
                        None => Size::new(px, px),
                    };
                    let to = carried(from, l.mid, room);
                    let see = clip * to.inverse();
                    r.with_transformation(to, |r| {
                        tilting::tilted(l.angle, from.center(), || {
                            c.draw(&tree.children[0], r, theme, style, at, cursor, &see);
                        });
                    });
                } else if let Some(h) = card.and_then(|c| c.art.as_ref()) {
                    l.picture(r, h, px);
                } else {
                    l.empty(r, which.1, px, &self.inks);
                }
            });
        }
    }
    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        _: &Renderer,
    ) -> mouse::Interaction {
        let s = tree.state.downcast_ref::<State>();
        let inside = cursor.position().is_some_and(|p| viewport.contains(p));
        match self.hit(layout.bounds(), s, cursor).filter(|_| inside) {
            Some(_) => mouse::Interaction::Pointer,
            None => mouse::Interaction::default(),
        }
    }
}

impl<'a> From<Hand<'a>> for Element<'a, Message> {
    fn from(h: Hand<'a>) -> Self {
        Element::new(h)
    }
}

/// A card or a box of them that lies on the page. Under the pointer the card is picked up and the
/// one below it looks out, and out of the box comes its first card.
pub struct Lying<'a> {
    /// The picture on it, which is a square.
    pub pic: Element<'a, Message>,
    pub px: f32,
    pub wide: f32,
    pub card: (u8, u8),
    pub boxed: bool,
    /// The words below belong to it.
    pub words: f32,
    pub inks: Inks,
}
/// What stands out of a box.
const OUT: f32 = 0.15;

impl Lying<'_> {
    /// How wide the picture is on a card of this width, or on a box.
    pub fn picture(wide: f32, boxed: bool) -> f32 {
        if boxed {
            wide - 6.0
        } else {
            (wide * PICTURE).round()
        }
    }
    fn whole(&self) -> Size {
        let h = if self.boxed { 1.0 + OUT } else { TALL };
        Size::new(self.wide, (self.wide * h).round())
    }
}

#[derive(Default)]
struct Touch {
    hot: Fade,
    over: bool,
}

impl Widget<Message, Theme, Renderer> for Lying<'_> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Touch>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(Touch::default())
    }
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.pic)]
    }
    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.pic));
    }
    fn size(&self) -> Size<Length> {
        let s = self.whole();
        Size::new(Length::Fixed(s.width), Length::Fixed(s.height))
    }
    fn layout(&mut self, tree: &mut Tree, r: &Renderer, _: &layout::Limits) -> layout::Node {
        let limits = layout::Limits::new(Size::ZERO, Size::new(self.px, self.px));
        let n = self.pic.as_widget_mut().layout(&mut tree.children[0], r, &limits);
        let s = self.whole();
        let x = (s.width - self.px) / 2.0;
        let y = if self.boxed { s.height - self.px - x } else { (s.height - self.px) / 2.0 };
        layout::Node::with_children(s, vec![n.move_to(Point::new(x, y))])
    }
    fn operate(&mut self, tree: &mut Tree, l: Layout<'_>, r: &Renderer, op: &mut dyn Operation) {
        if let Some(l) = l.children().next() {
            self.pic.as_widget_mut().operate(&mut tree.children[0], l, r, op);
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
        let s = tree.state.downcast_mut::<Touch>();
        let b = layout.bounds();
        let near = Rectangle { height: b.height + self.words, ..b };
        let over = cursor.position_over(near).is_some_and(|p| viewport.contains(p));
        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            s.over = over;
            let moves = s.hot.step(over, *now, Duration::from_millis(300));
            if b.expand(ROOM).intersects(viewport) && (moves || waits(Kind::Leaf)) {
                shell.request_redraw();
            }
        } else if over != s.over {
            shell.request_redraw();
        }
        if let Some(l) = layout.children().next() {
            let c = self.pic.as_widget_mut();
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
        let (b, k) = (layout.bounds(), tree.state.downcast_ref::<Touch>().hot.at);
        let Some(clip) = b.expand(ROOM).intersection(viewport) else { return };
        let Some(at) = layout.children().next() else { return };
        // They do not all lean to the same side.
        let side = if self.card.1.is_multiple_of(2) { -1.0 } else { 1.0 };
        let pic = |r: &mut Renderer| {
            let c = self.pic.as_widget();
            c.draw(&tree.children[0], r, theme, style, at, cursor, viewport);
        };
        let w = b.width;
        if self.boxed {
            let size = Size::new(w * 0.8, w * 0.8 * TALL);
            let up = w * 0.13 * k;
            let mid = Point::new(b.center_x(), b.y + size.height / 2.0 - up);
            let angle = side * 0.045 * k;
            let l = Leaf { mid, size, angle, over: 0.0, lift: 0.0, see: 1.0 };
            r.with_layer(clip, |r| l.draw(r, self.card, Look::Plain, &self.inks));
            r.with_layer(clip, |r| {
                let bounds = Rectangle { y: b.y + b.height - w, height: w, ..b };
                let shadow = iced::Shadow {
                    color: self.inks[5],
                    offset: Vector::new(0.0, 5.0),
                    blur_radius: 16.0,
                };
                let border = iced::Border { radius: 3.0.into(), ..iced::Border::default() };
                let q = renderer::Quad { bounds, border, shadow, ..renderer::Quad::default() };
                r.fill_quad(q, self.inks[0]);
                pic(r);
            });
            return;
        }
        let leaf = |angle: f32, by: Vector, over: f32, lift: f32| Leaf {
            mid: b.center() + by,
            size: b.size(),
            angle: side * angle,
            over,
            lift,
            see: 1.0,
        };
        r.with_layer(clip, |r| {
            let below = leaf(0.02 + 0.11 * k, Vector::new(side * w * 0.05 * k, 0.0), 1.0, 0.0);
            below.draw(r, self.card, Look::Framed, &self.inks);
        });
        r.with_layer(clip, |r| {
            let top = leaf(-0.035 * k, Vector::new(0.0, -w * 0.03 * k), 0.0, 0.7 * k);
            top.draw(r, self.card, Look::Pips, &self.inks);
            // The picture is where it was placed, so it is moved with the card.
            let up = top.mid - b.center();
            r.with_translation(up, |r| tilting::tilted(top.angle, b.center(), || pic(r)));
        });
    }
    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        r: &Renderer,
    ) -> mouse::Interaction {
        let Some(l) = layout.children().next() else { return mouse::Interaction::default() };
        self.pic.as_widget().mouse_interaction(&tree.children[0], l, cursor, viewport, r)
    }
}

impl<'a> From<Lying<'a>> for Element<'a, Message> {
    fn from(l: Lying<'a>) -> Self {
        Element::new(l)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_queue_goes_through_the_whole_deck() {
        assert_eq!(dealt(0), (1, 0));
        assert_eq!(dealt(12), (13, 0));
        assert_eq!(dealt(13), (1, 1));
        assert_eq!(dealt(51), (13, 3));
        assert_eq!(dealt(52), (1, 0));
        let mut all: Vec<_> = (0..52).map(dealt).collect();
        all.sort();
        all.dedup();
        assert_eq!(all.len(), 52);
    }
    #[test]
    fn the_next_card_comes_to_the_front_and_rests_there() {
        let mut s = State { at: 4.0, ..State::resting(0, 5) };
        let mut was = s.at;
        for _ in 0..90 {
            s.step(1.0 / 60.0);
            assert!(s.at >= was - 0.001 && s.at < 5.02, "it never goes back: {}", s.at);
            was = s.at;
        }
        assert!(s.rests());
    }
    #[test]
    fn a_picture_stays_on_its_card() {
        let from = Rectangle::new(Point::new(130.0, 90.0), Size::new(240.0, 240.0));
        // Pushed aside by the card next to it, and picked up.
        let to = from * carried(from, Point::new(275.0, 206.0), Size::new(252.0, 252.0));
        assert!(to.center().distance(Point::new(275.0, 206.0)) < 0.01);
        assert!((to.width - 252.0).abs() < 0.01 && (to.height - 252.0).abs() < 0.01);
    }
    #[test]
    fn a_fan_stays_in_its_room() {
        let room = Size::new(700.0, 440.0);
        let w = width_in(room);
        assert!(w * 2.92 <= room.width && w * 1.82 <= room.height);
        for o in [-1.0, 0.0, 1.0, 2.0, 3.0] {
            assert!(angle_at(o) < angle_at(o + 1.0));
        }
    }
}

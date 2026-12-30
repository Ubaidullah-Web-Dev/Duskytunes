//! The cover of the playing song. It fades into the next cover, and when another page shows it
//! elsewhere it travels there. Pages only mark its place (`Cover`), one layer on top draws the
//! flight (`flights`).

use super::fade::{along, still};
use super::film;
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Operation, Tree, Widget};
use iced::advanced::{image as pic, mouse, overlay, renderer, Clipboard, Renderer as _, Shell};
use iced::border::Radius;
use iced::widget::image::{FilterMethod, Handle};
use iced::{
    window, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, Transformation, Vector,
};
use iced_wgpu::{dotting, tilting};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::time::{Duration, Instant};

const TRAVEL: Duration = Duration::from_millis(440);
const MELT: Duration = Duration::from_millis(520);

#[derive(Clone)]
struct Spot {
    place: Rectangle,
    radius: Radius,
    handle: Option<Handle>,
    frame: u64,
    lean: Leans,
}
/// How far a cover is turned, and how far that moves its middle.
#[derive(Debug, Clone, Copy, Default)]
struct Leans {
    angle: f32,
    by: Vector,
}
impl Leans {
    fn now(b: Rectangle) -> Leans {
        let Some((angle, pivot)) = tilting::now() else { return Leans::default() };
        let (v, (sin, cos)) = (b.center() - pivot, angle.sin_cos());
        let by = Vector::new(v.x * (cos - 1.0) - v.y * sin, v.x * sin + v.y * (cos - 1.0));
        Leans { angle, by }
    }
}
struct Flight {
    to: &'static str,
    handle: Handle,
    filter: FilterMethod,
    from: Spot,
    end: Spot,
    since: Option<Instant>,
    at: f32,
}
#[derive(Default)]
struct Sky {
    spots: HashMap<&'static str, Spot>,
    /// Known when a cover is drawn, not when it is placed.
    leans: HashMap<&'static str, Leans>,
    flight: Option<Flight>,
    frame: u64,
    now: Option<Instant>,
}
thread_local! {
    static SKY: RefCell<Sky> = RefCell::default();
    static POINTED: Cell<u32> = const { Cell::new(0) };
}
/// The pointer is over a cover of the playing song that is large enough for a video.
pub fn pointed() -> bool {
    POINTED.get() > 0
}

impl Sky {
    /// iced gives every widget in a frame the same time, so a new time means a new frame.
    fn tick(&mut self, now: Instant) {
        if self.now != Some(now) {
            (self.now, self.frame) = (Some(now), self.frame + 1);
        }
    }
    fn before(&self, name: &'static str) -> Option<Spot> {
        let at = |n: &str| self.spots.get(n).filter(|s| s.frame + 1 >= self.frame).cloned();
        at(name).or_else(|| match name {
            FRONT => at(FLOAT).or_else(|| at(BAR)),
            FLOAT => at(FRONT).or_else(|| at(BAR)),
            _ => None,
        })
    }
}
pub fn tick(now: Instant) {
    SKY.with_borrow_mut(|s| s.tick(now));
}

pub const FRONT: &str = "front";
pub const BAR: &str = "bar";
pub const FLOAT: &str = "float";
pub const MINI: &str = "mini";
/// Beside the name of the song in the mini player.
pub const SMALL: &str = "small";

/// The flight is drawn in the main window, so covers of the mini player must not wait for one.
pub fn travels(name: &str) -> bool {
    !matches!(name, MINI | SMALL)
}
/// Too small for a video.
pub fn little(name: &str) -> bool {
    matches!(name, BAR | SMALL)
}

pub struct Cover<'a, M> {
    pub name: &'static str,
    pub base: Element<'a, M>,
    pub handle: Option<Handle>,
    /// It is the right cover in another size, until the right one has loaded.
    pub rough: bool,
    /// Which cover it is, whatever its size.
    pub which: u64,
    pub radius: Radius,
    pub filter: FilterMethod,
    /// Do not animate while the page scrolls, because the place moves then too.
    pub flies: bool,
    pub film: bool,
}

#[derive(Default)]
struct State {
    shown: Option<Handle>,
    last: Option<Handle>,
    since: Option<Instant>,
    at: f32,
    which: u64,
    /// Only a sharper copy of the same cover arrives, so it does not move.
    same: bool,
    there: bool,
    film: bool,
    lit_since: Option<Instant>,
    lit: f32,
    /// Pointed at. Dotted videos are shown as they are then.
    hot: super::fade::Fade,
    over: Over,
}
/// Counts itself among the covers that are pointed at, also when its cover goes away meanwhile.
#[derive(Default)]
struct Over(bool);
impl Over {
    fn set(&mut self, over: bool) {
        if over != self.0 {
            self.0 = over;
            POINTED.set(if over { POINTED.get() + 1 } else { POINTED.get().saturating_sub(1) });
        }
    }
}
impl Drop for Over {
    fn drop(&mut self) {
        self.set(false);
    }
}

pub(super) fn draw(
    r: &mut Renderer,
    h: &Handle,
    f: FilterMethod,
    b: Rectangle,
    radius: Radius,
    a: f32,
) {
    use pic::Renderer as _;
    let Some(size) = r.measure_image(h) else { return };
    let (w, h_) = (size.width as f32, size.height as f32);
    if w <= 0.0 || h_ <= 0.0 {
        return;
    }
    let k = (b.width / w).max(b.height / h_);
    let all = Size::new(w * k, h_ * k);
    let place = Rectangle::new(
        Point::new(b.center_x() - all.width / 2.0, b.center_y() - all.height / 2.0),
        all,
    );
    let img = pic::Image {
        border_radius: radius,
        ..pic::Image::new(h.clone()).filter_method(f).opacity(a)
    };
    r.draw_image(img, place, b);
}

impl<M> Widget<M, Theme, Renderer> for Cover<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State {
            shown: self.handle.clone(),
            which: self.which,
            at: 1.0,
            film: self.film,
            ..State::default()
        })
    }
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.base)]
    }
    fn diff(&self, tree: &mut Tree) {
        let s = tree.state.downcast_mut::<State>();
        if self.handle.is_some() && self.handle != s.shown {
            s.last = s.shown.take();
            s.shown = self.handle.clone();
            s.same = s.which == self.which;
            s.which = self.which;
            (s.since, s.at) = (None, if s.last.is_some() && !still() { 0.0 } else { 1.0 });
        }
        if s.film != self.film {
            (s.film, s.there, s.lit, s.lit_since) = (self.film, false, 0.0, None);
        }
        tree.diff_children(std::slice::from_ref(&self.base));
    }
    fn size(&self) -> Size<Length> {
        self.base.as_widget().size()
    }
    fn layout(&mut self, tree: &mut Tree, r: &Renderer, limits: &layout::Limits) -> layout::Node {
        self.base.as_widget_mut().layout(&mut tree.children[0], r, limits)
    }
    fn operate(&mut self, tree: &mut Tree, l: Layout<'_>, r: &Renderer, op: &mut dyn Operation) {
        self.base.as_widget_mut().operate(&mut tree.children[0], l, r, op);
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
            if s.at < 1.0 {
                s.at = along(*s.since.get_or_insert(*now), *now, MELT);
                if s.at < 1.0 {
                    shell.request_redraw();
                } else {
                    s.last = None;
                }
            }
            if self.film && dotting::is_dotted(&self.radius) {
                let s = &mut *s;
                if s.hot.step(s.over.0, *now, MELT) {
                    shell.request_redraw();
                }
            }
            let place = layout.bounds();
            if self.film && place.intersects(viewport) {
                if !film::here() {
                    (s.lit, s.lit_since) = (0.0, None);
                } else if s.lit < 1.0 {
                    s.lit = along(*s.lit_since.get_or_insert(*now), *now, MELT);
                    shell.request_redraw();
                }
                shell.request_redraw_at(film::beat(*now));
            }
            SKY.with_borrow_mut(|sky| {
                sky.tick(*now);
                let handle = s.shown.clone();
                let lean = sky.leans.get(self.name).copied().unwrap_or_default();
                let end = Spot { place, radius: self.radius, handle, frame: sky.frame, lean };
                if !s.there {
                    s.there = true;
                    let from = sky.before(self.name).filter(|f| {
                        self.flies && !still() && {
                            let (a, b) = (f.place, place);
                            (a.x - b.x).abs() + (a.y - b.y).abs() + (a.width - b.width).abs() > 6.0
                        }
                    });
                    // If this size is not loaded yet, use the old one until it is.
                    // It also stays if it comes from a larger place, the small one would be coarse
                    // there.
                    let old = from.as_ref().filter(|f| f.place.width > place.width * 1.2);
                    let old = old.and_then(|f| f.handle.clone());
                    let any = || from.as_ref().and_then(|f| f.handle.clone());
                    let handle = old.or_else(|| s.shown.clone()).or_else(any);
                    if let (Some(from), Some(handle)) = (from, handle) {
                        s.shown.get_or_insert(handle.clone());
                        let (end, filter) = (end.clone(), self.filter);
                        let to = self.name;
                        sky.flight =
                            Some(Flight { to, handle, filter, from, end, since: None, at: 0.0 });
                        shell.request_redraw();
                    }
                } else if let Some(f) = sky.flight.as_mut().filter(|f| f.to == self.name) {
                    f.end = end.clone();
                }
                if self.flies {
                    sky.spots.insert(self.name, end);
                }
            });
        }
        if let Event::Mouse(_) = event {
            let s = tree.state.downcast_mut::<State>();
            let over = !little(self.name) && cursor.is_over(layout.bounds());
            if over != s.over.0 {
                s.over.set(over);
                shell.request_redraw();
            }
        }
        self.base.as_widget_mut().update(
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
        let s = tree.state.downcast_ref::<State>();
        let b = layout.bounds();
        let away = SKY.with_borrow_mut(|k| {
            k.leans.insert(self.name, Leans::now(b));
            k.flight.as_ref().is_some_and(|f| f.to == self.name)
        });
        if away || !b.intersects(viewport) {
            return;
        }
        if self.film {
            if s.lit < 1.0 {
                match self.handle.as_ref().or(s.shown.as_ref()) {
                    Some(h) => draw(r, h, self.filter, b, self.radius, 1.0),
                    None => self.base.as_widget().draw(
                        &tree.children[0],
                        r,
                        theme,
                        style,
                        layout,
                        cursor,
                        viewport,
                    ),
                }
            }
            if s.lit > 0.0 {
                let radius = match dotting::is_dotted(&self.radius) {
                    true => dotting::cleared(self.radius, s.hot.at),
                    false => self.radius,
                };
                r.with_layer(b, |r| film::paint(r, b, radius, s.lit, false));
            }
            return;
        }
        // Keep the old cover until the next one has loaded.
        let old = if self.handle.is_none() { &s.shown } else { &s.last };
        let k = if self.handle.is_none() { 0.0 } else { s.at };
        if k < 1.0 {
            if let Some(h) = old {
                draw(r, h, self.filter, b, self.radius, 1.0);
                if let Some(h) = self.handle.as_ref().filter(|_| k > 0.0) {
                    // A turned cover reaches out of its place.
                    let out = b.width * tilting::now().map_or(0.0, |t| t.0.sin().abs());
                    // A layer knows nothing of the one around it.
                    let Some(clip) = b.expand(out).intersection(viewport) else { return };
                    r.with_layer(clip, |r| {
                        // Dots stay on their grid.
                        let dotted = dotting::is_dotted(&self.radius);
                        let size = if dotted || s.same { 1.0 } else { 1.0 + 0.07 * (1.0 - k) };
                        let c = b.center();
                        let to = Transformation::translate(c.x, c.y)
                            * Transformation::scale(size)
                            * Transformation::translate(-c.x, -c.y);
                        r.with_transformation(to, |r| {
                            draw(r, h, self.filter, b, self.radius, k);
                        });
                    });
                }
                return;
            }
        }
        if let Some(h) = self.handle.as_ref().filter(|_| self.rough) {
            draw(r, h, self.filter, b, self.radius, 1.0);
            return;
        }
        self.base.as_widget().draw(&tree.children[0], r, theme, style, layout, cursor, viewport);
    }
    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        r: &Renderer,
    ) -> mouse::Interaction {
        self.base.as_widget().mouse_interaction(&tree.children[0], layout, cursor, viewport, r)
    }
    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        r: &Renderer,
        viewport: &Rectangle,
        t: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        self.base.as_widget_mut().overlay(&mut tree.children[0], layout, r, viewport, t)
    }
}

impl<'a, M: 'a> From<Cover<'a, M>> for Element<'a, M> {
    fn from(c: Cover<'a, M>) -> Self {
        Element::new(c)
    }
}

fn swing(t: f32) -> f32 {
    let c = 1.12;
    let u = t - 1.0;
    1.0 + (c + 1.0) * u * u * u + c * u * u
}
fn part(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}
/// Cut and scalloped corners cannot be blended, so they switch where the movement is fastest.
fn corners(a: Radius, b: Radius, k: f32) -> Radius {
    let plain = |r: &Radius| {
        [r.top_left, r.top_right, r.bottom_right, r.bottom_left]
            .iter()
            .all(|c| (0.0..1.0e4).contains(c))
    };
    if !plain(&a) || !plain(&b) {
        return if k < 0.35 { a } else { b };
    }
    Radius {
        top_left: part(a.top_left, b.top_left, k),
        top_right: part(a.top_right, b.top_right, k),
        bottom_right: part(a.bottom_right, b.bottom_right, k),
        bottom_left: part(a.bottom_left, b.bottom_left, k),
    }
}

pub struct Flights;
pub fn flights() -> Flights {
    Flights
}

impl<M> Widget<M, Theme, Renderer> for Flights {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }
    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::atomic(limits, Length::Fill, Length::Fill)
    }
    fn update(
        &mut self,
        _: &mut Tree,
        event: &Event,
        _: Layout<'_>,
        _: mouse::Cursor,
        _: &Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        _: &Rectangle,
    ) {
        let Event::Window(window::Event::RedrawRequested(now)) = event else { return };
        SKY.with_borrow_mut(|s| {
            s.tick(*now);
            let (frame, spots) = (s.frame, &s.spots);
            if let Some(f) = &mut s.flight {
                let t = now.saturating_duration_since(*f.since.get_or_insert(*now));
                f.at = (t.as_secs_f32() / TRAVEL.as_secs_f32()).min(1.0);
                let gone = spots.get(f.to).is_none_or(|p| p.frame + 1 < frame);
                if f.at >= 1.0 || gone {
                    s.flight = None;
                }
                shell.request_redraw();
            }
        });
    }
    fn draw(
        &self,
        _: &Tree,
        r: &mut Renderer,
        _: &Theme,
        _: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
    ) {
        SKY.with_borrow(|s| {
            let Some(f) = &s.flight else { return };
            let k = swing(f.at);
            let (a, b) = (f.from.place, f.end.place);
            let at = Rectangle {
                x: part(a.x, b.x, k),
                y: part(a.y, b.y, k),
                width: part(a.width, b.width, k),
                height: part(a.height, b.height, k),
            };
            let radius = corners(f.from.radius, f.end.radius, k.clamp(0.0, 1.0));
            let to = s.leans.get(f.to).copied().unwrap_or_default();
            let (from, k) = (f.from.lean, k.clamp(0.0, 1.0));
            let at = at + from.by * (1.0 - k) + to.by * k;
            let angle = part(from.angle, to.angle, k);
            r.with_layer(layout.bounds(), |r| {
                tilting::tilted(angle, at.center(), || {
                    draw(r, &f.handle, f.filter, at, radius, 1.0);
                });
            });
        });
    }
}

impl<'a, M: 'a> From<Flights> for Element<'a, M> {
    fn from(f: Flights) -> Self {
        Element::new(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_cover_leaves_from_where_it_was_a_frame_ago() {
        let t = Instant::now();
        let ms = |n| t + Duration::from_millis(n);
        let mut s = Sky::default();
        let spot = |x: f32, frame| Spot {
            place: Rectangle::new(Point::new(x, 0.0), Size::new(50.0, 50.0)),
            radius: 0.0.into(),
            handle: None,
            frame,
            lean: Leans::default(),
        };
        s.tick(ms(0));
        s.tick(ms(0));
        assert_eq!(s.frame, 1, "one frame, however many ask");
        s.spots.insert(BAR, spot(5.0, 1));
        s.tick(ms(9000));
        assert_eq!(s.before(FRONT).unwrap().place.x, 5.0, "out of the bar, after any rest");
        s.spots.insert(FRONT, spot(80.0, 2));
        s.tick(ms(9016));
        assert_eq!(s.before(FRONT).unwrap().place.x, 80.0);
        s.tick(ms(9032));
        s.tick(ms(9048));
        assert!(s.before(FRONT).is_none(), "a page without it was there in between");
    }
    #[test]
    fn covers_of_the_mini_player_stay_where_they_are() {
        assert!([MINI, SMALL].iter().all(|n| !travels(n)));
        assert!([FRONT, BAR, FLOAT].iter().all(|n| travels(n)));
    }
    #[test]
    fn it_arrives() {
        assert!(swing(0.0).abs() < 1e-4 && (swing(1.0) - 1.0).abs() < 1e-4);
        let r = corners(0.0.into(), 40.0.into(), 0.5);
        assert_eq!(r.top_left, 20.0);
        assert_eq!(corners(0.0.into(), 2.0e5.into(), 0.9).top_left, 2.0e5);
    }
}

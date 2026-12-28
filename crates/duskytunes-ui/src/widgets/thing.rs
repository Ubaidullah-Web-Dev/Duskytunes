//! What stands on the desktop and lies in its windows: a small picture with its name below, which is
//! selected under the pointer. A folder opens a little and shows what is in it.

use super::fade::{still, Fade};
use super::scene::{scene, waits, Kind};
use crate::app::Message;
use iced::advanced::layout::{self, Layout};
use iced::advanced::text::{self, Paragraph as _};
use iced::advanced::widget::{tree, Operation, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Renderer as _, Shell, Text};
use iced::{
    window, Color, Element, Event, Font, Length, Pixels, Point, Rectangle, Renderer, Size, Theme,
    Vector,
};
use iced_wgpu::tilting;
use std::time::{Duration, Instant};

const COMES: Duration = Duration::from_millis(190);

pub enum Pic<'a> {
    /// Its number in `thing` of the book.
    Drawn(u8, Size),
    /// A cover, `d` wide.
    Cover(Element<'a, Message>, f32),
    /// A folder this large with a cover in it, `d` wide.
    Folder(Element<'a, Message>, f32, Size),
}

pub struct Thing<'a> {
    pic: Pic<'a>,
    /// The cover, the name as it is, the name when it is selected, and the line below.
    parts: Vec<Element<'a, Message>>,
    inks: [Color; 8],
    select: Color,
    chosen: bool,
    busy: bool,
    gap: f32,
}

/// `names`: how the name looks, and how when it is selected.
pub fn thing<'a>(
    pic: Pic<'a>,
    names: [Element<'a, Message>; 2],
    inks: [Color; 8],
    select: Color,
) -> Thing<'a> {
    let mut parts = Vec::with_capacity(4);
    let pic = match pic {
        Pic::Cover(e, d) => {
            parts.push(e);
            Pic::Cover(crate::ui::kit::nothing(), d)
        }
        Pic::Folder(e, d, s) => {
            parts.push(e);
            Pic::Folder(crate::ui::kit::nothing(), d, s)
        }
        Pic::Drawn(n, s) => {
            parts.push(crate::ui::kit::nothing());
            Pic::Drawn(n, s)
        }
    };
    parts.extend(names);
    Thing { pic, parts, inks, select, chosen: false, busy: false, gap: 7.0 }
}

impl<'a> Thing<'a> {
    pub fn below(mut self, e: impl Into<Element<'a, Message>>) -> Self {
        self.parts.push(e.into());
        self
    }
    pub fn chosen(mut self, on: bool) -> Self {
        self.chosen = on;
        self
    }
    /// It moves by itself while music plays.
    pub fn busy(mut self, on: bool) -> Self {
        self.busy = on;
        self
    }
    pub fn gap(mut self, g: f32) -> Self {
        self.gap = g;
        self
    }
    fn size(&self) -> Size {
        match &self.pic {
            Pic::Drawn(_, s) => *s,
            Pic::Cover(_, d) => Size::new(*d, *d),
            Pic::Folder(_, d, s) => Size::new(s.width, s.height + d * PEEKS),
        }
    }
}
/// How much of a cover looks out of its folder.
const PEEKS: f32 = 0.42;
const LEAN: f32 = -0.07;

#[derive(Default)]
struct State {
    hot: Fade,
    over: bool,
}

impl Widget<Message, Theme, Renderer> for Thing<'_> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }
    fn children(&self) -> Vec<Tree> {
        self.parts.iter().map(Tree::new).collect()
    }
    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.parts);
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }
    fn layout(&mut self, tree: &mut Tree, r: &Renderer, limits: &layout::Limits) -> layout::Node {
        let w = limits.max().width;
        let pic = Thing::size(self);
        let mut nodes = Vec::with_capacity(self.parts.len());
        let mut y = pic.height + self.gap;
        for (i, (p, t)) in self.parts.iter_mut().zip(&mut tree.children).enumerate() {
            let room = Size::new((w - 12.0).max(0.0), f32::INFINITY);
            let node = p.as_widget_mut().layout(t, r, &layout::Limits::new(Size::ZERO, room));
            let s = node.size();
            let x = ((w - s.width) / 2.0).round();
            let top = match (i, &self.pic) {
                (0, _) => 0.0,
                _ => y,
            };
            if i == 2 {
                y += s.height + 3.0;
            }
            nodes.push(node.move_to(Point::new(x, top)));
            if i == 3 {
                y += s.height;
            }
        }
        layout::Node::with_children(Size::new(w, y), nodes)
    }
    fn operate(&mut self, tree: &mut Tree, l: Layout<'_>, r: &Renderer, op: &mut dyn Operation) {
        op.container(None, l.bounds());
        op.traverse(&mut |op| {
            for ((p, t), l) in self.parts.iter_mut().zip(&mut tree.children).zip(l.children()) {
                p.as_widget_mut().operate(t, l, r, op);
            }
        });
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
        let b = layout.bounds();
        let s = tree.state.downcast_mut::<State>();
        let over = cursor.position_over(b).is_some_and(|p| viewport.contains(p));
        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            s.over = over;
            let more = s.hot.step(over, *now, COMES);
            if b.intersects(viewport) {
                if more || waits(Kind::Thing) {
                    shell.request_redraw();
                }
                if self.busy && !still() {
                    if let Some(a) = crate::ui::viz::beat(true, event) {
                        shell.request_redraw_at(a.into_inner().1);
                    }
                }
            }
        } else if over != s.over {
            shell.request_redraw();
        }
        for ((p, t), l) in self.parts.iter_mut().zip(&mut tree.children).zip(layout.children()) {
            p.as_widget_mut().update(t, event, l, cursor, r, clipboard, shell, viewport);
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
        let b = layout.bounds();
        if !b.expand(30.0).intersects(viewport) {
            return;
        }
        let k = tree.state.downcast_ref::<State>().hot.at;
        let kids: Vec<Layout<'_>> = layout.children().collect();
        let size = Thing::size(self);
        let x = b.x + ((b.width - size.width) / 2.0).round();
        let area = Rectangle::new(Point::new(x, b.y), size);
        let live = self.busy && !still();
        let draw = |r: &mut Renderer, n: u8, area: Rectangle| {
            let p = [n as f32, k, if live { 1.0 } else { 0.0 }];
            scene(Kind::Thing, &p, &self.inks).live(live).paint(r, area);
        };
        let part = |r: &mut Renderer, i: usize| {
            let c = self.parts[i].as_widget();
            c.draw(&tree.children[i], r, theme, style, kids[i], cursor, viewport);
        };
        match &self.pic {
            Pic::Drawn(n, _) => draw(r, *n, area),
            Pic::Cover(..) => part(r, 0),
            Pic::Folder(_, d, s) => {
                let folder = Rectangle::new(Point::new(x, b.y + d * PEEKS), *s);
                draw(r, 8, folder);
                // It rises a little and stands straight.
                let up = Vector::new(0.0, 4.0 - 9.0 * k);
                let mid = kids[0].bounds().center();
                r.with_layer(*viewport, |r| {
                    r.with_translation(up, |r| {
                        tilting::tilted(LEAN * (1.0 - k), mid + up, || part(r, 0));
                    });
                });
                r.with_layer(*viewport, |r| draw(r, 9, folder));
            }
        }
        let on = if self.chosen { 1.0 } else { k };
        if on > 0.0 {
            let bounds = kids[2].bounds();
            let mark = Rectangle {
                x: bounds.x - 6.0,
                y: bounds.y - 1.0,
                width: bounds.width + 12.0,
                height: bounds.height + 2.0,
            };
            let c = Color { a: on.min(1.0), ..self.select };
            r.fill_quad(renderer::Quad { bounds: mark, ..renderer::Quad::default() }, c);
        }
        part(r, if on > 0.5 { 2 } else { 1 });
        if self.parts.len() > 3 {
            part(r, 3);
        }
    }
    fn mouse_interaction(
        &self,
        _: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _: &Rectangle,
        _: &Renderer,
    ) -> mouse::Interaction {
        if cursor.is_over(layout.bounds()) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }
}

impl<'a> From<Thing<'a>> for Element<'a, Message> {
    fn from(t: Thing<'a>) -> Self {
        Element::new(t)
    }
}

/// Words on a small display. What is too long for it runs through, letter by letter.
pub struct Ticker {
    pub words: String,
    pub size: f32,
    pub font: Font,
    pub ink: Color,
}

type Para = <Renderer as text::Renderer>::Paragraph;
#[derive(Default)]
struct Run {
    words: String,
    size: f32,
    para: Option<Para>,
    since: Option<Instant>,
    at: f32,
}
const PAUSE: f32 = 2.6;

impl Ticker {
    fn gap(&self) -> f32 {
        self.size * 4.0
    }
}

impl Widget<Message, Theme, Renderer> for Ticker {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Run>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(Run::default())
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }
    fn layout(&mut self, tree: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        let s = tree.state.downcast_mut::<Run>();
        if s.para.is_none() || s.words != self.words || s.size != self.size {
            let spec = Text {
                content: self.words.as_str(),
                bounds: Size::new(f32::INFINITY, f32::INFINITY),
                size: Pixels(self.size),
                line_height: text::LineHeight::Relative(1.3),
                font: self.font,
                align_x: text::Alignment::Default,
                align_y: iced::alignment::Vertical::Top,
                shaping: text::Shaping::Advanced,
                wrapping: text::Wrapping::None,
            };
            *s = Run {
                words: self.words.clone(),
                size: self.size,
                para: Some(Para::with_text(spec)),
                ..Run::default()
            };
        }
        layout::Node::new(Size::new(limits.max().width, (self.size * 1.3).ceil()))
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        _: mouse::Cursor,
        _: &Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let Event::Window(window::Event::RedrawRequested(now)) = event else { return };
        let s = tree.state.downcast_mut::<Run>();
        let wide = s.para.as_ref().map_or(0.0, |p| p.min_bounds().width);
        if wide <= layout.bounds().width || still() || !layout.bounds().intersects(viewport) {
            s.at = 0.0;
            return;
        }
        let gone = now.saturating_duration_since(*s.since.get_or_insert(*now)).as_secs_f32();
        let far = wide + self.gap();
        let speed = self.size * 3.0;
        let x = gone % (PAUSE + far / speed);
        s.at = ((x - PAUSE).max(0.0) * speed / 2.0).floor() * 2.0;
        let wait = if x < PAUSE { PAUSE - x } else { 2.0 / speed };
        shell.request_redraw_at(*now + Duration::from_secs_f32(wait.max(0.016)));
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
        use iced::advanced::text::Renderer as _;
        let s = tree.state.downcast_ref::<Run>();
        let b = layout.bounds();
        let (Some(clip), Some(p)) = (b.intersection(viewport), &s.para) else { return };
        let wide = p.min_bounds().width;
        r.fill_paragraph(p, Point::new(b.x - s.at, b.y), self.ink, clip);
        if s.at > 0.0 {
            r.fill_paragraph(p, Point::new(b.x - s.at + wide + self.gap(), b.y), self.ink, clip);
        }
    }
}

impl<'a> From<Ticker> for Element<'a, Message> {
    fn from(t: Ticker) -> Self {
        Element::new(t)
    }
}

/// The time of day. It draws itself anew with every minute and rests in between.
pub struct Clock {
    pub size: f32,
    pub font: Font,
    pub ink: Color,
}

impl Clock {
    fn set(&self, s: &mut Run, words: String) {
        let spec = Text {
            content: words.as_str(),
            bounds: Size::new(f32::INFINITY, f32::INFINITY),
            size: Pixels(self.size),
            line_height: text::LineHeight::Relative(1.3),
            font: self.font,
            align_x: text::Alignment::Default,
            align_y: iced::alignment::Vertical::Top,
            shaping: text::Shaping::Basic,
            wrapping: text::Wrapping::None,
        };
        s.para = Some(Para::with_text(spec));
        s.words = words;
    }
}

impl Widget<Message, Theme, Renderer> for Clock {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Run>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(Run::default())
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }
    fn layout(&mut self, tree: &mut Tree, _: &Renderer, _: &layout::Limits) -> layout::Node {
        let s = tree.state.downcast_mut::<Run>();
        let now = crate::clock::of_day();
        if s.para.is_none() || s.words != now {
            self.set(s, now);
        }
        let wide = s.para.as_ref().map_or(0.0, |p| p.min_bounds().width);
        layout::Node::new(Size::new(wide.ceil(), (self.size * 1.3).ceil()))
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        _: Layout<'_>,
        _: mouse::Cursor,
        _: &Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _: &Rectangle,
    ) {
        let Event::Window(window::Event::RedrawRequested(now)) = event else { return };
        if tree.state.downcast_ref::<Run>().words != crate::clock::of_day() {
            shell.invalidate_layout();
        }
        let left = 60_000 - crate::clock::now_ms() as u64 % 60_000;
        shell.request_redraw_at(*now + Duration::from_millis(left + 20));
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
        use iced::advanced::text::Renderer as _;
        if let Some(p) = &tree.state.downcast_ref::<Run>().para {
            r.fill_paragraph(p, layout.bounds().position(), self.ink, *viewport);
        }
    }
}

impl<'a> From<Clock> for Element<'a, Message> {
    fn from(c: Clock) -> Self {
        Element::new(c)
    }
}

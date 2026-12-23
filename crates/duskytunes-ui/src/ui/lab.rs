//! The Audio Lab strip: AudioLabWorkbench.qml and its spectrum.

use super::kit::*;
use crate::app::{App, Lab, Message};
use crate::theme::{self, alpha, fs};
use crate::widgets::label;
use iced::widget::canvas::{self, gradient::Linear, Frame, Geometry, Path, Stroke};
use iced::widget::{column, container, mouse_area, row, space};
use iced::{mouse, Center, Color, Fill, Point, Rectangle, Renderer, Size};

pub fn view(app: &App, height: f32) -> El<'_> {
    let l = &app.look;
    let tab = |name: &str, m: Lab| chip(l, name, app.lab == m, Message::LabMode(m));
    let tabs = row![
        tab("Spectrum", Lab::Spectrum),
        tab("Oscilloscope", Lab::Oscilloscope),
        tab("Vectorscope", Lab::Vectorscope),
    ]
    .spacing(8);
    let body: El = if app.lab == Lab::Spectrum { spectrum(app) } else { scope(app) };
    column![tabs, body].spacing(16).height(height).into()
}

fn frame<'a>(l: &Look, content: impl Into<El<'a>>) -> El<'a> {
    container(content)
        .padding(12)
        .width(Fill)
        .height(Fill)
        .style(plate(l.p.paper_lift, l.line(), l.radius()))
        .into()
}

fn note<'a>(l: &Look, s: &str) -> El<'a> {
    container(label(s).font(theme::MONO).size(fs::SM).color(l.ink_muted())).center(Fill).into()
}

/// AudioStereoScope.qml.
fn scope(app: &App) -> El<'_> {
    let l = &app.look;
    let live = app.playing();
    let data = app.scope.as_ref().ok().filter(|_| live).cloned().unwrap_or_default();
    let quiet = data.rms < 0.0001;
    let plot = canvas::Canvas::new(Plot { data, dots: app.lab == Lab::Vectorscope, accent: l.accent, grid: l.ink_faint() }).width(Fill).height(Fill);
    let base = container(plot).padding(12).width(Fill).height(Fill).style(plate(l.p.paper_lift, l.line(), l.t.shape.radius_card));
    let msg = match &app.scope {
        _ if !live && app.pb.now.is_some() => "PAUSED  \u{b7}  PLAY TO ANALYSE",
        _ if !live => "PLAY A TRACK TO ANALYSE",
        Err(e) => e,
        Ok(_) if quiet => "WAITING FOR STEREO AUDIO",
        Ok(_) => return base.into(),
    };
    over(base, note(l, msg))
}

struct Plot {
    data: crate::live::Scope,
    dots: bool,
    accent: Color,
    grid: Color,
}

impl canvas::Program<Message> for Plot {
    type State = ();
    fn draw(&self, _: &(), renderer: &Renderer, _: &iced::Theme, b: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let mut f = Frame::new(renderer, b.size());
        const IN: f32 = 8.0;
        let (w, h) = (b.width - 2.0 * IN, b.height - 2.0 * IN);
        if w <= 0.0 || h <= 0.0 {
            return vec![f.into_geometry()];
        }
        let line = |f: &mut Frame, x: f32, y: f32, x2: f32, y2: f32, a: f32| {
            let s = Stroke::default().with_color(alpha(self.grid, a)).with_width(1.0);
            f.stroke(&Path::line(Point::new(x, y), Point::new(x2, y2)), s);
        };
        for i in 1..8 {
            let x = IN + w * i as f32 / 8.0;
            line(&mut f, x, IN, x, IN + h, 0.15);
        }
        for i in 1..6 {
            let y = IN + h * i as f32 / 6.0;
            line(&mut f, IN, y, IN + w, y, 0.15);
        }
        let (cx, cy) = (IN + w / 2.0, IN + h / 2.0);
        line(&mut f, IN, cy, IN + w, cy, 0.35);
        if self.dots {
            let side = w.min(h) * 0.42;
            if self.data.xy.is_empty() {
                return vec![f.into_geometry()];
            }
            line(&mut f, cx, cy - side, cx, cy + side, 0.26);
            line(&mut f, cx - side, cy, cx + side, cy, 0.26);
            let k = side * std::f32::consts::FRAC_1_SQRT_2;
            for (l, r) in &self.data.xy {
                let at = Point::new(cx + (l - r) * k - 1.0, cy - (l + r) * k - 1.0);
                f.fill_rectangle(at, Size::new(2.0, 2.0), alpha(self.accent, 0.48));
            }
        } else if self.data.wave.len() > 1 {
            let n = self.data.wave.len();
            let at = |i: usize| Point::new(IN + i as f32 * w / (n - 1) as f32, cy - self.data.wave[i] * h * 0.45);
            let trace = Path::new(|p| {
                p.move_to(at(0));
                (1..n).for_each(|i| p.line_to(at(i)));
            });
            f.stroke(&trace, Stroke::default().with_color(alpha(self.accent, 0.95)).with_width(1.6));
        }
        vec![f.into_geometry()]
    }
}

fn spectrum(app: &App) -> El<'_> {
    let l = &app.look;
    let pick = |s: &str, on: bool, curve: bool| {
        mouse_area(
            label(s)
                .font(if on { theme::MONO_BOLD } else { theme::MONO })
                .size(fs::XS)
                .color(if on { l.p.ink } else { l.ink_faint() }),
        )
        .on_press(Message::LabCurve(curve))
        .interaction(mouse::Interaction::Pointer)
    };
    let small = |s: &str| label(s).font(theme::MONO).size(fs::MICRO).color(l.ink_faint());
    let live = app.playing();
    let chart = canvas::Canvas::new(Chart {
        levels: if live { app.levels.clone() } else { Vec::new() },
        curve: app.lab_curve,
        accent: l.accent,
        grid: alpha(l.ink_faint(), 0.13),
    })
    .width(Fill)
    .height(Fill);
    let inner = column![
        row![
            space::horizontal(),
            pick("BARS", !app.lab_curve, false),
            vline(l.line(), 12),
            pick("CURVE", app.lab_curve, true)
        ]
        .spacing(12)
        .align_y(Center),
        chart,
        row![small("LOW"), space::horizontal(), small("MID"), space::horizontal(), small("HIGH")],
    ]
    .spacing(8);
    let base = frame(l, inner);
    if live {
        return base;
    }
    let msg = if app.pb.now.is_some() { "PAUSED  \u{b7}  PLAY TO ANALYSE" } else { "PLAY A TRACK TO SEE THE SPECTRUM" };
    over(base, note(l, msg))
}

struct Chart {
    levels: Vec<f32>,
    curve: bool,
    accent: Color,
    grid: Color,
}

impl canvas::Program<Message> for Chart {
    type State = ();
    fn draw(&self, _: &(), renderer: &Renderer, _: &iced::Theme, b: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let mut f = Frame::new(renderer, b.size());
        let (left, right, top, bottom) = (4.0, b.width - 4.0, 8.0, b.height - 12.0);
        let (cw, ch) = (right - left, bottom - top);
        if cw <= 0.0 || ch <= 0.0 {
            return vec![f.into_geometry()];
        }
        let grid = Stroke::default().with_color(self.grid).with_width(1.0);
        for i in 1..4 {
            let y = top + ch * i as f32 / 4.0;
            f.stroke(&Path::line(Point::new(left, y), Point::new(right, y)), grid);
        }
        for i in 1..8 {
            let x = left + cw * i as f32 / 8.0;
            f.stroke(&Path::line(Point::new(x, top), Point::new(x, bottom)), grid);
        }
        let n = self.levels.len();
        if n == 0 {
            return vec![f.into_geometry()];
        }
        let bright = alpha(self.accent, 0.92);
        let fill = Linear::new(Point::new(0.0, bottom), Point::new(0.0, top))
            .add_stop(0.0, alpha(self.accent, 0.28))
            .add_stop(1.0, bright);
        let slot = cw / n as f32;
        let height = |v: f32| v.clamp(0.0, 1.0).powf(0.78) * ch;
        if self.curve {
            let at = |i: usize| Point::new(left + (i as f32 + 0.5) * slot, bottom - height(self.levels[i]));
            let area = Path::new(|p| {
                p.move_to(Point::new(left, bottom));
                (0..n).for_each(|i| p.line_to(at(i)));
                p.line_to(Point::new(right, bottom));
                p.close();
            });
            f.fill(&area, fill);
            let line = Path::new(|p| {
                p.move_to(at(0));
                (1..n).for_each(|i| p.line_to(at(i)));
            });
            f.stroke(&line, Stroke::default().with_color(bright).with_width(1.5));
        } else {
            let w = (slot * 0.77).max(1.0);
            for (i, v) in self.levels.iter().enumerate().filter(|(_, v)| **v > 0.0) {
                let h = height(*v).max(1.0);
                f.fill_rectangle(
                    Point::new(left + i as f32 * slot + (slot - w) / 2.0, bottom - h),
                    Size::new(w, h),
                    fill,
                );
            }
        }
        vec![f.into_geometry()]
    }
}

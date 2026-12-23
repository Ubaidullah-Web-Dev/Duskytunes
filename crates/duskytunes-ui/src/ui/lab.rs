//! The Audio Lab strip: AudioLabWorkbench.qml and its spectrum.

use super::kit::*;
use super::viz::{Phase, Shape, Tint, Trace};
use crate::app::{App, Lab, Message};
use crate::theme::{self, alpha, fs};
use crate::widgets::label;
use iced::widget::canvas::{self, Frame, Geometry, Path, Stroke};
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
    container(label(s).font(theme::mono()).size(fs::SM).color(l.ink_muted())).center(Fill).into()
}

/// AudioStereoScope.qml.
fn scope(app: &App) -> El<'_> {
    let l = &app.look;
    let live = app.playing();
    let data = app.scope.as_ref().ok().filter(|_| live).cloned().unwrap_or_default();
    let quiet = data.rms < 0.0001;
    let plot = canvas::Canvas::new(Plot {
        data,
        dots: app.lab == Lab::Vectorscope,
        trace: app.viz.trace,
        phase: app.viz.phase,
        accent: l.accent,
        second: super::viz::partner(l.accent, l.p.sun),
        grid: l.ink_faint(),
    })
    .width(Fill)
    .height(Fill);
    let styles = if app.lab == Lab::Vectorscope {
        picks(l, Phase::ALL, app.viz.phase, Phase::key, Message::LabPhase)
    } else {
        picks(l, Trace::ALL, app.viz.trace, Trace::key, Message::LabTrace)
    };
    let plot = over(plot, container(styles).width(Fill).align_x(iced::Right));
    let base = container(plot).padding(12).width(Fill).height(Fill).style(plate(
        l.p.paper_lift,
        l.line(),
        l.slab(),
    ));
    let msg = match &app.scope {
        _ if !live && app.pb.now.is_some() => "Paused  \u{b7}  play to analyse",
        _ if !live => "Play a track to analyse",
        Err(e) => e,
        Ok(_) if quiet => "Waiting for stereo audio",
        Ok(_) => return base.into(),
    };
    over(base, note(l, msg))
}

struct Plot {
    data: crate::live::Scope,
    dots: bool,
    trace: Trace,
    phase: Phase,
    accent: Color,
    second: Color,
    grid: Color,
}

impl canvas::Program<Message> for Plot {
    type State = ();
    fn draw(
        &self,
        _: &(),
        renderer: &Renderer,
        _: &iced::Theme,
        b: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<Geometry> {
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
            let at = |(l, r): &(f32, f32)| Point::new(cx + (l - r) * k, cy - (l + r) * k);
            if self.phase != Phase::Dots {
                let line = Path::new(|p| {
                    p.move_to(at(&self.data.xy[0]));
                    self.data.xy[1..].iter().for_each(|v| p.line_to(at(v)));
                });
                let glow: &[(f32, f32)] = if self.phase == Phase::Glow {
                    &[(9.0, 0.07), (4.0, 0.16), (1.2, 0.7)]
                } else {
                    &[(1.0, 0.5)]
                };
                for (w, a) in glow {
                    f.stroke(
                        &line,
                        Stroke::default().with_color(alpha(self.accent, *a)).with_width(*w),
                    );
                }
                return vec![f.into_geometry()];
            }
            for v in &self.data.xy {
                let p = at(v);
                f.fill_rectangle(
                    Point::new(p.x - 1.0, p.y - 1.0),
                    Size::new(2.0, 2.0),
                    alpha(self.accent, 0.48),
                );
            }
        } else if self.data.wave.len() > 1 {
            let line = |f: &mut Frame, v: &[f32], mid: f32, tall: f32, c: Color| {
                let at = |i: usize| {
                    Point::new(IN + i as f32 * w / (v.len() - 1) as f32, mid - v[i] * tall)
                };
                let run =
                    |p: &mut canvas::path::Builder| (1..v.len()).for_each(|i| p.line_to(at(i)));
                if self.trace == Trace::Fill {
                    let body = Path::new(|p| {
                        p.move_to(Point::new(IN, mid));
                        p.line_to(at(0));
                        run(p);
                        p.line_to(Point::new(IN + w, mid));
                        p.close();
                    });
                    f.fill(&body, alpha(c, 0.28));
                }
                let trace = Path::new(|p| {
                    p.move_to(at(0));
                    run(p);
                });
                f.stroke(&trace, Stroke::default().with_color(alpha(c, 0.95)).with_width(1.6));
            };
            if self.trace == Trace::Stereo && self.data.xy.len() > 1 {
                let side =
                    |k: fn(&(f32, f32)) -> f32| self.data.xy.iter().map(k).collect::<Vec<_>>();
                line(&mut f, &side(|v| v.0), IN + h * 0.27, h * 0.22, self.accent);
                line(&mut f, &side(|v| v.1), IN + h * 0.73, h * 0.22, self.second);
            } else {
                line(&mut f, &self.data.wave, cy, h * 0.45, self.accent);
            }
        }
        vec![f.into_geometry()]
    }
}

/// Choices as plain words, a hairline between them.
fn picks<'a, T: Copy + PartialEq + 'a>(
    l: &Look,
    all: &[T],
    now: T,
    name: impl Fn(T) -> &'static str,
    msg: impl Fn(T) -> Message,
) -> El<'a> {
    let mut r = row![].spacing(12).align_y(Center);
    for (i, v) in all.iter().enumerate() {
        if i > 0 {
            r = r.push(vline(l.line(), 12));
        }
        let on = *v == now;
        let word = label(sentence(name(*v)))
            .font(if on { theme::bold() } else { theme::mono() })
            .size(fs::XS)
            .color(if on { l.p.ink } else { l.ink_faint() });
        r = r.push(mouse_area(word).on_press(msg(*v)).interaction(mouse::Interaction::Pointer));
    }
    r.into()
}

fn spectrum(app: &App) -> El<'_> {
    let l = &app.look;
    let v = &app.viz;
    let small = |s: &str| label(s).font(theme::mono()).size(fs::MICRO).color(l.ink_faint());
    let live = app.playing();
    let chart = v.picture(live, l.accent, l.p.sun, Some(alpha(l.ink_faint(), 0.13))).view(Fill);
    let tints = picks(l, Tint::ALL, v.tint, Tint::key, Message::LabTint);
    let shapes = picks(l, Shape::ALL, v.shape, Shape::key, Message::LabShape);
    // Side by side where there is room for all their names.
    let choices: El = if super::home::full_width(app) < 1000.0 {
        column![tints, super::frame::hscroll(l, shapes)].spacing(8).into()
    } else {
        row![tints, space::horizontal(), shapes].align_y(Center).into()
    };
    let mut inner = column![choices, chart].spacing(8);
    if !v.shape.free() {
        inner = inner.push(row![
            small("Low"),
            space::horizontal(),
            small("Mid"),
            space::horizontal(),
            small("High")
        ]);
    }
    let base = frame(l, inner);
    if live {
        return base;
    }
    let msg = if app.pb.now.is_some() {
        "Paused  \u{b7}  play to analyse"
    } else {
        "Play a track to see the spectrum"
    };
    over(base, note(l, msg))
}

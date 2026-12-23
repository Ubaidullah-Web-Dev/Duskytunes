//! The client's icon set (Hugeicons, MIT), baked from the QML glyph table into
//! `assets/icons/*.svg`. Icons are white strokes recoloured at draw time, like QML's Icon.qml.
//! An icon without a colour of its own takes the surrounding text colour, so it follows a
//! button's hover and pressed states.

use iced::advanced::layout::{self, Layout};
use iced::advanced::svg::{self, Handle, Svg};
use iced::advanced::widget::{Tree, Widget};
use iced::advanced::{mouse, renderer};
use iced::{Color, Element, Length, Radians, Rectangle, Size};
use std::collections::HashMap;
use std::sync::OnceLock;

include!(concat!(env!("OUT_DIR"), "/icons.rs"));

fn handles() -> &'static HashMap<&'static str, Handle> {
    static H: OnceLock<HashMap<&'static str, Handle>> = OnceLock::new();
    H.get_or_init(|| ICONS.iter().map(|(n, b)| (*n, Handle::from_memory(*b))).collect())
}

pub struct Icon {
    handle: Option<Handle>,
    size: f32,
    color: Option<Color>,
}

/// An icon `size` px square; an unknown name draws nothing (QML's behaviour).
pub fn icon(name: &str, size: f32) -> Icon {
    Icon { handle: handles().get(name).cloned(), size, color: None }
}

impl Icon {
    pub fn color(mut self, c: Color) -> Self {
        self.color = Some(c);
        self
    }
}

impl<Message, Theme, R: svg::Renderer> Widget<Message, Theme, R> for Icon {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(self.size), Length::Fixed(self.size))
    }
    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &R,
        _limits: &layout::Limits,
    ) -> layout::Node {
        layout::Node::new(Size::new(self.size, self.size))
    }
    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut R,
        _theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        if let Some(h) = &self.handle {
            let svg = Svg {
                handle: h.clone(),
                color: Some(self.color.unwrap_or(style.text_color)),
                rotation: Radians(0.0),
                opacity: 1.0,
            };
            // On half a pixel a thin straight stroke can fall between two rows and vanish.
            let b = layout.bounds();
            renderer.draw_svg(svg, Rectangle { x: b.x.round(), y: b.y.round(), ..b }, *viewport);
        }
    }
}

impl<'a, Message: 'a, Theme: 'a, R: svg::Renderer + 'a> From<Icon>
    for Element<'a, Message, Theme, R>
{
    fn from(i: Icon) -> Self {
        Element::new(i)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_icon_the_ui_names_exists() {
        for n in [
            "play",
            "pause",
            "next",
            "previous",
            "shuffle",
            "repeat",
            "repeat-one",
            "queue",
            "mic",
            "volume",
            "volume-mute",
            "heart",
            "download",
            "search",
            "home",
            "radio",
            "library",
            "settings",
            "spotify",
            "soundcloud",
            "tidal",
            "youtube-music",
            "sidebar",
            "panel",
            "sound",
            "expand",
            "account",
            "group",
            "discord",
            "dashboard",
            "minimize",
            "infinity",
            "close",
            "add",
        ] {
            assert!(super::handles().contains_key(n), "missing icon {n}");
        }
    }
}

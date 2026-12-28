//! Duskytunes: pictures whose pixels are held once, on the graphics side.
//!
//! A `Handle::Rgba` keeps its pixels in ordinary memory for as long as it lives, next to the copy
//! in the texture. A `Handle::Path` whose path is a name the application knows holds nothing: its
//! pixels are asked for when they are uploaded, and again should the texture have let go of them.
use crate::core::image::{Error, Handle, Id};
use crate::image::raster::Image;

use std::path::Path;
use std::sync::{Mutex, OnceLock};

/// Width, height and RGBA pixels.
pub type Pixels = (u32, u32, Vec<u8>);

/// Where the pixels come from.
#[derive(Debug)]
pub struct Source {
    /// Pixels at hand, given away: for a picture that was just decoded. Must not block.
    pub fresh: fn(&Path) -> Option<Pixels>,
    /// Decode them again. Called on a thread of its own.
    pub load: fn(&Path) -> Option<Pixels>,
}

static SOURCE: OnceLock<Source> = OnceLock::new();

/// Name the source, once, before the first picture is drawn.
pub fn source(source: Source) {
    let _ = SOURCE.set(source);
}

static GONE: Mutex<Vec<Id>> = Mutex::new(Vec::new());

/// Nobody will show this picture again, so its place in the texture is free at once.
pub fn forget(handle: &Handle) {
    if let Ok(mut gone) = GONE.lock() {
        gone.push(handle.id());
    }
}

pub(crate) fn gone() -> Vec<Id> {
    GONE.lock().map(|mut g| std::mem::take(&mut *g)).unwrap_or_default()
}

fn ask(
    handle: &Handle,
    how: impl Fn(&Source) -> fn(&Path) -> Option<Pixels>,
) -> Option<Image> {
    let Handle::Path(_, path) = handle else {
        return None;
    };
    let (width, height, pixels) = how(SOURCE.get()?)(path)?;
    Image::from_raw(width, height, pixels.into())
}

pub(crate) fn fresh(handle: &Handle) -> Option<Image> {
    ask(handle, |s| s.fresh)
}

pub(crate) fn load(handle: &Handle) -> Result<Image, Error> {
    match ask(handle, |s| s.load) {
        Some(image) => Ok(image),
        None => crate::graphics::image::load(handle),
    }
}

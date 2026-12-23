// Copyright 2017 Avraham Weinstock
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
// http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! `clipboard_wayland` 0.2.2, changed for Duskytunes: one clipboard serves every window.
//!
//! iced closes the clipboard with the window it was opened for and opens another, which releases
//! the seat's data devices. An offer the compositor has just sent to a released device never gets
//! its object id here, so the ids of the two sides part, and the next offer ends the connection
//! ("not a valid new object id, message data_offer") and the program with it. So the devices are
//! made once and never released.

use std::error::Error;
use std::ffi::c_void;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

type Shared = Arc<Mutex<smithay_clipboard::Clipboard>>;

/// The clipboard of each display, by address. A program has one display.
static OPEN: Mutex<Vec<(usize, Shared)>> = Mutex::new(Vec::new());

fn held<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

pub struct Clipboard {
    context: Shared,
}

impl Clipboard {
    /// # Safety
    ///
    /// `display` must be a valid `*mut wl_display` that lives as long as the program uses windows.
    pub unsafe fn connect(display: *mut c_void) -> Clipboard {
        let mut open = held(&OPEN);
        let at = display as usize;
        if let Some((_, context)) = open.iter().find(|(d, _)| *d == at) {
            return Clipboard { context: context.clone() };
        }
        let context = Arc::new(Mutex::new(unsafe { smithay_clipboard::Clipboard::new(display) }));
        open.push((at, context.clone()));
        Clipboard { context }
    }

    pub fn read(&self) -> Result<String, Box<dyn Error>> {
        Ok(held(&self.context).load()?)
    }

    pub fn read_primary(&self) -> Result<String, Box<dyn Error>> {
        Ok(held(&self.context).load_primary()?)
    }

    pub fn write(&mut self, data: String) -> Result<(), Box<dyn Error>> {
        held(&self.context).store(data);

        Ok(())
    }

    pub fn write_primary(&mut self, data: String) -> Result<(), Box<dyn Error>> {
        held(&self.context).store_primary(data);

        Ok(())
    }
}

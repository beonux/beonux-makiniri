// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The window manager of Beonux on Linux.
//!
//! It speaks Wayland to programs and drives the screen, the keyboard and
//! the pointer. Where windows go is not decided here: [`makiniri_desk`]
//! says it, on macOS and on Linux alike, and [`makiniri_rules`] says when a
//! locked desktop may be seen again.

mod bars;
mod card;
mod draw;
mod input;
mod lock;
mod night;
mod plain;
mod rings;
mod shell;
mod windows;
mod wm;

use smithay::reexports::calloop::EventLoop;
use std::error::Error;

fn main() -> Result<(), Box<dyn Error>> {
    let mut events = EventLoop::try_new()?;
    let mut wm = wm::Wm::new(&events.handle())?;
    while wm.running {
        events.dispatch(wm.look_again(), &mut wm)?;
        wm.settle();
    }
    Ok(())
}

// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The window manager of Beonux on Linux.
//!
//! It speaks Wayland to programs and drives the screen, the keyboard and
//! the pointer. Where windows go is not decided here: [`makiniri_desk`]
//! says it, on macOS and on Linux alike, and [`makiniri_rules`] says when a
//! locked desktop may be seen again, and when an agent may see it.

#![deny(unsafe_code)]
#![warn(missing_docs)]

mod accents;
mod acts;
mod agent;
mod ask;
mod asks;
mod bars;
mod card;
mod copy;
mod dock;
mod drag;
mod draw;
mod early;
mod frost;
mod gestures;
mod hand;
mod handle;
mod hold;
mod idle;
mod input;
mod kept;
mod lights;
mod lock;
mod named;
mod night;
mod noted;
mod parts;
mod pill;
mod places;
mod plain;
mod png;
mod pointers;
mod rest;
mod rings;
mod round;
mod scale;
mod screens;
mod session;
mod share;
mod shell;
mod sight;
mod small;
mod terminals;
mod touch;
mod typing;
mod watch;
mod windows;
mod wm;

use session::Call;
use smithay::reexports::calloop::EventLoop;
use std::error::Error;

fn main() -> Result<(), Box<dyn Error>> {
    let (config, session) = match Call::read(std::env::args().skip(1)) {
        Call::Run { config, session } => (config, session),
        Call::Ask(request) => {
            let answer = session::ask(&request)?;
            if !answer.is_empty() {
                println!("{answer}");
            }
            return Ok(());
        }
        Call::Validate(config) => {
            let (read, _) = session::read(&session::config_file(config.as_deref()));
            // System Settings shows what follows the cross.
            let setup = read.map_err(|why| format!("× {why}"))?;
            // The file is good without these lines, but a key may do nothing.
            setup.left.iter().for_each(|line| println!("{line}"));
            return Ok(());
        }
        Call::Help => {
            println!("{}", session::HELP);
            return Ok(());
        }
    };
    let mut events = EventLoop::try_new()?;
    let mut wm = wm::Wm::new(&events.handle(), config)?;
    if session {
        wm.programs.announce()?;
    }
    wm.start_programs();
    while wm.running {
        events.dispatch(wm.look_again(), &mut wm)?;
        wm.settle();
    }
    Ok(())
}

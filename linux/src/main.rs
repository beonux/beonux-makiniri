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
mod bare;
mod bars;
mod card;
mod copy;
mod dock;
mod drag;
mod draw;
mod draw_pieces;
mod early;
mod focus;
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
mod presses;
mod rest;
mod rings;
mod round;
mod rules;
mod scale;
mod screens;
mod session;
mod share;
mod shell;
mod sight;
mod small;
mod terminals;
mod times;
mod tools;
mod touch;
mod typing;
mod watch;
mod windows;
mod wm;

use session::Call;
use smithay::reexports::calloop::EventLoop;
use std::{
    error::Error,
    path::{Path, PathBuf},
};

fn main() -> Result<(), Box<dyn Error>> {
    match Call::read(&std::env::args().skip(1).collect::<Vec<_>>()) {
        Call::Run { config, session } => return run(config, session),
        Call::Ask(request) => {
            let answer = session::ask(&request)?;
            if !answer.is_empty() {
                println!("{answer}");
            }
        }
        Call::Validate(config) => validate(config.as_deref())?,
        Call::Help => println!("{}", session::HELP),
        Call::Version => println!("makiniri {}", env!("CARGO_PKG_VERSION")),
        Call::Wrong => {
            eprintln!("{}", session::HELP);
            std::process::exit(2);
        }
    }
    Ok(())
}

/// Say whether a config file can be read, and which of its lines do nothing.
fn validate(config: Option<&Path>) -> Result<(), String> {
    let (read, _) = session::read(&session::config_file(config));
    // System Settings shows what follows the cross.
    let setup = read.map_err(|why| format!("× {why}"))?;
    // The file is good without these lines, but a key may do nothing.
    setup.left.iter().for_each(|line| println!("{line}"));
    Ok(())
}

/// Be the window manager, until the person leaves.
fn run(config: Option<PathBuf>, session: bool) -> Result<(), Box<dyn Error>> {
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

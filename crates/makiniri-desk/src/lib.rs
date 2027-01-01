// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The desk: the screens, the windows on them, and what is asked of both.
//!
//! The part of a window manager that needs no system. A host (the Linux
//! compositor; the Mac app where macOS allows) says what happens: a screen
//! came, a window opened, a program asked for something. The desk decides,
//! and the host reads where each window goes and what to tell the shell.
//!
//! **Data.** A [`Desk`] holds one [`Layout`], the [`Screen`]s left to
//! right, and for each window what it says of itself ([`Told`]). Places
//! are computed from the layout on demand and stored nowhere, so nothing
//! can disagree with them. A window has one number for good, the same one
//! the shell sees.
//!
//! [`Layout`]: makiniri_layout::Layout

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod across;
mod cluster;
mod corners;
pub mod cursor;
mod desk;
mod dock;
pub mod edid;
mod float;
mod full;
mod glass;
mod glide;
pub mod hand;
mod keyboard;
mod motion;
mod one_app;
mod overview;
mod part;
mod pill;
mod place;
mod pop;
mod rim;
mod ring;
mod row;
mod rules;
pub mod setup;
mod shelf;
mod shell;
mod squeeze;
mod status;
mod swipe;
pub mod terminals;
mod veil;

pub use corners::Corners;
pub use desk::{Desk, Screen, Told};
pub use dock::{Before, Listed};
pub use float::Drag;
pub use glass::Glass;
pub use part::{ARMS, EDGES, Part};
pub use pill::HANDLES;
pub use rim::Edges;
pub use ring::{Form, Ink, Line, Look, SHADOWS, ring, shadow, step_ms};
pub use rules::Rules;
pub use shelf::Way;
pub use shell::Effect;
pub use status::{By, Offer, Role, Signal, Status, offers};
pub use swipe::Swipe;
pub use veil::{Names, Veil};

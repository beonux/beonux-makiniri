// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The messages between the Beonux window manager and its shell.
//!
//! The Beonux shell, System Settings and our tests speak the messages of
//! niri's socket: one JSON value a line. This crate answers the same ones,
//! written from what the shell reads and from the answers of `niri msg`,
//! so none of them has to change (plan D35).
//!
//! **Data.** A [`State`] is what there is to tell: the outputs, the
//! workspaces and the windows, in plain values. A [`Request`] is what was
//! asked. Nothing here opens a socket or knows a window manager: bytes go
//! in through an [`Inbox`], and lines come out into an [`Outbox`]. Both
//! have a limit, because any program of the person can connect.

#![no_std]
#![forbid(unsafe_code)]
#![warn(missing_docs)]

extern crate alloc;

mod act;
mod agent;
pub mod client;
pub mod json;
mod pipes;
mod request;
mod state;
mod tool;

pub use act::{Act, Button, Spot};
pub use agent::{Agent, Asks, agent_changed, agent_picture, agent_state, agent_windows};
pub use pipes::{Full, Inbox, MAX_LINE, MAX_WAITING, Outbox};
pub use request::{Action, Key, Request, Shape, TURNS, Which};
pub use state::{
    Mark, Output, Pill, State, Window, Workspace, awake, chosen, failed, handled, keys, loaded, shaped, shot,
    text_wanted, touched, used,
};
pub use tool::{Call, Said, Tool, tool_answered, tool_changed};

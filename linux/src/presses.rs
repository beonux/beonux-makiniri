// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a person presses on a question of the desktop, and whether they can
//! have read it. A yes needs a press that began when the question had been
//! seen for a while: on a screen that is on, with its picture, and with
//! nothing before it. So no program can answer for them, and neither can a
//! press that was meant for what was there before.

use crate::wm::Wm;
use smithay::{
    backend::{
        input::{KeyState, Keycode},
        renderer::utils::with_renderer_surface_state,
    },
    desktop::layer_map_for_output,
    reexports::wayland_server::{Resource, protocol::wl_surface::WlSurface},
    utils::{Logical, Point},
};
use std::time::{Duration, Instant};

/// The shell's own name for the surface with the question of an agent.
pub const AGENT: &str = "beonux:agent";
/// And for the one with the question about a tool.
pub const TOOL: &str = "beonux:tool";
/// Nobody reads a question faster.
const READ: Duration = Duration::from_secs(1);
/// How long a press counts: the shell answers it at once.
const PRESS: Duration = Duration::from_secs(1);
/// Return, space and Enter on the number pad, as xkb counts keys.
const CHOOSES: [u32; 3] = [36, 65, 104];

/// A press on a part of the shell.
pub struct Press {
    /// When it began, or ended if it has.
    when: Instant,
    /// The program that drew the part.
    owner: i32,
    /// The name of the part.
    on: String,
    /// It began when the question there could have been read.
    read: bool,
}

impl Wm {
    /// Since when a person can read the question with this name, if they can
    /// now. `before` is what this said last.
    pub fn read_since(&self, name: &str, before: Option<Instant>) -> Option<Instant> {
        let is_dark = self.card.as_ref().is_none_or(|card| card.asleep);
        let shows = !is_dark && self.shows_part(name);
        shows.then(|| before.unwrap_or_else(Instant::now))
    }

    /// Whether a part of the shell with this name has its picture on a screen.
    fn shows_part(&self, name: &str) -> bool {
        self.outputs().iter().any(|output| {
            let map = layer_map_for_output(output);
            let mut named = map.layers().filter(|l| l.namespace() == name);
            named.any(|l| with_renderer_surface_state(l.wl_surface(), |s| s.buffer().is_some()).unwrap_or(false))
        })
    }

    /// A button or a finger goes down or up here.
    pub fn note_agent(&mut self, at: Point<f64, Logical>, down: bool) {
        let under = self.under(at).map(|(surface, _)| surface);
        self.press_on(under.as_ref(), down);
    }

    /// Return and space press the button that has the keyboard.
    pub fn note_agent_key(&mut self, code: Keycode, state: KeyState) {
        if state == KeyState::Pressed && CHOOSES.contains(&code.raw()) {
            let focus = self.keyboard.current_focus();
            self.press_on(focus.as_ref(), true);
        }
    }

    /// One that ends counts as it began, and only on the same part: a hand
    /// that came down elsewhere meant something else.
    fn press_on(&mut self, surface: Option<&WlSurface>, down: bool) {
        let press = surface.and_then(|s| self.press_at(s));
        self.agents.press = if down {
            press
        } else {
            let began = self.agents.press.take();
            press.zip(began).and_then(|(now, began)| {
                let same = now.owner == began.owner && now.on == began.on;
                same.then_some(Press {
                    read: began.read,
                    ..now
                })
            })
        };
    }

    fn press_at(&self, surface: &WlSurface) -> Option<Press> {
        let owner = surface.client()?.get_credentials(&self.display).ok()?.pid;
        let on = self.layer_of(surface)?.namespace().to_owned();
        let since = match on.as_str() {
            AGENT => self.agents.read,
            TOOL => self.agents.tools.read(),
            _ => None,
        };
        Some(Press {
            when: Instant::now(),
            owner,
            on,
            read: since.is_some_and(|since| since.elapsed() >= READ),
        })
    }

    /// Whether a person has just pressed something that this program drew,
    /// and if it is a `question`, once they could have read it. One press is
    /// good for one answer.
    pub fn agent_pressed(&mut self, asker: Option<i32>, question: Option<&str>) -> bool {
        let press = self
            .agents
            .press
            .take_if(|p| asker == Some(p.owner) && question.is_none_or(|name| p.on == name && p.read));
        press.is_some_and(|p| p.when.elapsed() < PRESS)
    }
}

// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! A screen on which nothing is yet, while the shell is still coming.

use crate::{
    draw::{Eyes, Seen},
    wm::Wm,
};
use smithay::{desktop::layer_map_for_output, output::Output};

impl Wm {
    /// What the person sees on this screen. An arrow on an empty ground would
    /// look like a desktop that is broken, so it comes with the first panel or
    /// window.
    pub fn seen_by_person(&self, output: &Output) -> Seen {
        let hidden = self.locked.state.hides();
        let is_bare = self.windows.is_empty() && layer_map_for_output(output).layers().next().is_none();
        Seen {
            hidden,
            pointer: hidden || !is_bare,
            eyes: Eyes::Person,
        }
    }

    /// The colour under everything. Behind a lock there is only black.
    pub fn ground(&self, hidden: bool) -> [f32; 4] {
        let [r, g, b] = self.setup.look.ground.filter(|_| !hidden).unwrap_or_default();
        [r, g, b, u8::MAX].map(|part| f32::from(part) / f32::from(u8::MAX))
    }
}

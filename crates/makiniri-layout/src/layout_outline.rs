// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The layout written flat, for `undo`, and read back.

use super::{Display, Layout, Options};
use crate::WindowId;
use crate::strip::flat::Flat;

/// A layout written flat for `undo`: the focus, each display's shown
/// workspace, workspace count and key, then every strip in order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outline {
    focus: usize,
    displays: Vec<(usize, usize, u64)>,
    strips: Flat,
}

impl Layout {
    /// Write this layout flat into `out`, reusing its buffers.
    pub fn outline_into(&self, out: &mut Outline) {
        out.focus = self.focus;
        out.displays.clear();
        out.displays
            .extend(self.displays.iter().map(|d| (d.active, d.workspaces.len(), d.key)));
        out.strips.clear();
        self.strips().for_each(|strip| out.strips.push(strip));
    }

    /// The layout `outline` wrote.
    #[must_use]
    pub fn from_outline(outline: &Outline) -> Self {
        let mut strips = outline.strips.strips().into_iter();
        let displays = outline
            .displays
            .iter()
            .map(|&(active, count, key)| Display {
                workspaces: strips.by_ref().take(count).collect(),
                active,
                previous: None,
                key,
                named: 0,
            })
            .collect();
        Self {
            displays,
            focus: outline.focus,
            aside: Vec::new(),
            away: Vec::new(),
            options: Options::default(),
            names: Vec::new(),
            before: None,
            // Only the Mac app has undo, and there every display has a row.
            row: false,
        }
    }

    /// Take the shape of `earlier` back, keeping the windows there are
    /// now: one closed since is left out, one opened since goes to the
    /// focused display as it would on opening.
    pub fn restore(&mut self, earlier: Self) {
        let now: Vec<WindowId> = self.ids().collect();
        let then: Vec<WindowId> = earlier.ids().collect();
        let kept = (
            std::mem::take(&mut self.aside),
            std::mem::take(&mut self.away),
            self.options,
            std::mem::take(&mut self.names),
            self.before,
        );
        *self = earlier;
        (self.options, self.names, self.before) = (kept.2, kept.3, kept.4);
        self.reconcile_windows(&now, &then);
        // Last, because closing a window forgets it here too.
        (self.aside, self.away) = (kept.0, kept.1);
        self.tidy();
    }

    fn reconcile_windows(&mut self, now: &[WindowId], then: &[WindowId]) {
        let mut now_sorted = now.to_vec();
        let mut then_sorted = then.to_vec();
        now_sorted.sort_unstable_by_key(|w| w.0);
        then_sorted.sort_unstable_by_key(|w| w.0);
        for &id in then {
            if now_sorted.binary_search_by_key(&id.0, |w| w.0).is_err() {
                self.close(id);
            }
        }
        for &id in now {
            if then_sorted.binary_search_by_key(&id.0, |w| w.0).is_err() {
                let display = self.focus;
                self.displays[display].shown_mut().open(id);
            }
        }
    }
}

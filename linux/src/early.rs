// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Letters that come before the launcher does. A person opens it with a key
//! and types at once; without this the first letters go to the window in use.
//! They wait until a bar has the keyboard and is on the screen, and not longer
//! than a second. Then one moment more: Qt asks something back when the
//! keyboard comes, and drops every key until it has the answer.

use crate::wm::Wm;
use smithay::{
    backend::{
        input::{InputTime, KeyState},
        renderer::utils::with_renderer_surface_state,
    },
    input::keyboard::Keycode,
    reexports::calloop::{
        RegistrationToken,
        timer::{TimeoutAction, Timer},
    },
};
use std::time::Duration;

/// A launcher that has not come by then may not come at all.
const LONGEST: Duration = Duration::from_secs(1);

/// What a launcher needs from its first picture until it hears keys.
const MOMENT: Duration = Duration::from_millis(50);

/// The keys that wait, in their order, and the clock that ends it.
pub struct Early {
    ends: Option<RegistrationToken>,
    keys: Vec<(Keycode, KeyState, InputTime)>,
    /// The launcher is there.
    came: bool,
}

impl Wm {
    /// A key opened something to type into. One that is open already closes.
    pub fn wait_for_launcher(&mut self) {
        if self.bar_with_keys().is_none() && self.ours.early.is_none() {
            let ends = self.end_waiting(LONGEST);
            let (keys, came) = (Vec::new(), false);
            self.ours.early = Some(Early { ends, keys, came });
        }
    }

    /// After this time every key goes to who has the keyboard.
    fn end_waiting(&self, after: Duration) -> Option<RegistrationToken> {
        let clock = Timer::from_duration(after);
        let ends = self.events.insert_source(clock, |_, (), wm| {
            let early = wm.ours.early.take();
            for (key, state, time) in early.into_iter().flat_map(|e| e.keys) {
                wm.key(key, state, time);
            }
            TimeoutAction::Drop
        });
        ends.ok()
    }

    /// Whether this key waits. What was down before goes up at once.
    pub fn is_early(&mut self, key: Keycode, state: KeyState, time: InputTime) -> bool {
        let Some(early) = &mut self.ours.early else {
            return false;
        };
        let waits = state == KeyState::Pressed || early.keys.iter().any(|(k, ..)| *k == key);
        if waits {
            early.keys.push((key, state, time));
        }
        waits
    }

    /// The launcher may be there now, with the keyboard.
    pub fn launcher_came(&mut self) {
        let Some(early) = self.ours.early.take_if(|e| !e.came) else {
            return;
        };
        let drawn = self
            .bar_with_keys()
            .is_some_and(|bar| with_renderer_surface_state(&bar, |s| s.buffer().is_some()).unwrap_or(false));
        let ends = if drawn {
            early.ends.into_iter().for_each(|e| self.events.remove(e));
            self.end_waiting(MOMENT)
        } else {
            early.ends
        };
        self.ours.early = Some(Early {
            ends,
            came: drawn,
            ..early
        });
    }
}

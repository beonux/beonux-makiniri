// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The lights of the keyboards. All keyboards share one set of locks, so
//! each of them shows the same.

use crate::wm::Wm;
use smithay::{
    input::keyboard::LedState,
    reexports::{
        calloop::timer::{TimeoutAction, Timer},
        input::{Device, DeviceCapability},
    },
};
use std::time::Duration;

/// The kernel names a new keyboard before it has set the lights itself, to
/// those of the text console. Set ours once more when that is over.
const SETTLED: Duration = Duration::from_millis(500);

impl Wm {
    /// A keyboard that joins shows the locks that are on already.
    pub fn board_joined(&mut self, mut device: Device) {
        if device.has_capability(DeviceCapability::Keyboard) {
            if let Some(keyboard) = self.seat.get_keyboard() {
                device.led_update(keyboard.led_state().into());
            }
            self.boards.push(device);
            self.light_again();
        }
    }

    /// Set all lights after the kernel is done with a new keyboard. A light
    /// that is right already stays as it is.
    fn light_again(&mut self) {
        let added = self.events.insert_source(Timer::from_duration(SETTLED), |_, (), wm| {
            if let Some(keyboard) = wm.seat.get_keyboard() {
                wm.light_boards(keyboard.led_state());
            }
            TimeoutAction::Drop
        });
        if let Err(why) = added {
            eprintln!("makiniri: the lights of a new keyboard may be wrong: {why}");
        }
    }

    /// A lock went on or off.
    pub fn light_boards(&mut self, locks: LedState) {
        for board in &mut self.boards {
            board.led_update(locks.into());
        }
    }
}

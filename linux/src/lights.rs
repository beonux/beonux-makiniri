// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The lights of the keyboards. All keyboards share one set of locks, so
//! each of them shows the same.

use crate::wm::Wm;
use smithay::{
    input::keyboard::LedState,
    reexports::input::{Device, DeviceCapability},
};

impl Wm {
    /// A keyboard that joins shows the locks that are on already.
    pub fn board_joined(&mut self, mut device: Device) {
        if device.has_capability(DeviceCapability::Keyboard) {
            if let Some(keyboard) = self.seat.get_keyboard() {
                device.led_update(keyboard.led_state().into());
            }
            self.boards.push(device);
        }
    }

    /// A lock went on or off.
    pub fn light_boards(&mut self, locks: LedState) {
        for board in &mut self.boards {
            board.led_update(locks.into());
        }
    }
}

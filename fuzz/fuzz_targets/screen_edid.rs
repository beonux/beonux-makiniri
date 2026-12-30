// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Any bytes, as what a screen says of itself: read without a panic, and
//! every text in it can be shown. The gate replays the committed seeds
//! through the same function (crates/makiniri-desk/src/edid_tests.rs).

#![no_main]
#![forbid(unsafe_code)]
#![warn(missing_docs)]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Err(broken) = makiniri_desk::edid::check(data) {
        panic!("this text cannot be shown: {broken:?}");
    }
});

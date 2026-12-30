// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Any bytes, as a config file: read without a panic, and read the same
//! way twice. The gate replays the committed seeds through the same
//! function (crates/makiniri-layout/tests/fuzz_seeds.rs).

#![no_main]
#![forbid(unsafe_code)]
#![warn(missing_docs)]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Err(broken) = makiniri_layout::config::check(data) {
        panic!("{broken}");
    }
    if let Err(broken) = makiniri_desk::setup::check(data) {
        panic!("{broken}");
    }
});

// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Any bytes, as IPC wire lines: read through `Inbox`, `Request::parse`,
//! `json::parse` and `quote` without panicking, and round-trip valid JSON
//! with zero control characters leaked. Replayed by the gate
//! (`crates/makiniri-ipc/tests/fuzz_seeds.rs`).

#![no_main]
#![forbid(unsafe_code)]
#![warn(missing_docs)]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Err(broken) = makiniri_ipc::json::check(data) {
        panic!("{broken}");
    }
});

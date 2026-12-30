// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! A workspace's number, for the programs that talk about it. Its place
//! changes when workspaces or displays come, go or move; its number does
//! not, and no other workspace of this process ever has the same one.

use super::Strip;
use std::sync::atomic::{AtomicU64, Ordering};

pub(super) fn fresh() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

impl Strip {
    /// This workspace's number.
    #[must_use]
    pub fn number(&self) -> u64 {
        self.number
    }
}

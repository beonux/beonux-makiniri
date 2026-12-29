// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Errors that do not stop us: the journal tells of them, and we go on.

use std::fmt::Display;

/// What came of it. When it went wrong, the journal says what, and why.
pub fn kept<T>(result: Result<T, impl Display>, wrong: impl Display) -> Option<T> {
    result.map_err(|why| eprintln!("makiniri: {wrong}: {why}")).ok()
}

#[test]
fn an_error_is_told_and_gone() {
    assert_eq!(kept(Ok::<_, &str>(3), "never said"), Some(3));
    assert_eq!(kept(Err::<u8, _>("no such file"), "the test"), None);
}

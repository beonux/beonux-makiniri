// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The two ends of a connection, each with a limit.

use alloc::{collections::VecDeque, string::String, vec::Vec};

/// The longest line a program may send, in bytes.
pub const MAX_LINE: usize = 64 * 1024;

/// How many bytes may wait for a program that does not read.
pub const MAX_WAITING: usize = 4 * 1024 * 1024;

/// A limit was passed: close the connection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Full;

/// Bytes that arrived, given out line by line.
#[derive(Debug, Default)]
pub struct Inbox {
    bytes: Vec<u8>,
}

impl Inbox {
    /// Take `bytes` in and give every line that is now whole, without its
    /// end. A byte that is not UTF-8 becomes a replacement character,
    /// which is no request.
    ///
    /// # Errors
    ///
    /// [`Full`] when a line is longer than [`MAX_LINE`].
    pub fn push(&mut self, bytes: &[u8]) -> Result<Vec<String>, Full> {
        let mut lines = Vec::new();
        for part in bytes.split_inclusive(|b| *b == b'\n') {
            let (part, whole) = part.strip_suffix(b"\n").map_or((part, false), |p| (p, true));
            if self.bytes.len() + part.len() > MAX_LINE {
                return Err(Full);
            }
            self.bytes.extend_from_slice(part);
            if whole {
                lines.push(String::from_utf8_lossy(&self.bytes).into_owned());
                self.bytes.clear();
            }
        }
        Ok(lines)
    }
}

/// Lines that wait to be written.
#[derive(Debug, Default)]
pub struct Outbox {
    bytes: VecDeque<u8>,
}

impl Outbox {
    /// Let `line` wait after the others.
    ///
    /// # Errors
    ///
    /// [`Full`] when more than [`MAX_WAITING`] bytes would wait.
    pub fn push(&mut self, line: &str) -> Result<(), Full> {
        if self.bytes.len() + line.len() >= MAX_WAITING {
            return Err(Full);
        }
        self.bytes.extend(line.as_bytes());
        self.bytes.push_back(b'\n');
        Ok(())
    }

    /// The next bytes to write; none when nothing waits.
    #[must_use]
    pub fn next(&self) -> &[u8] {
        self.bytes.as_slices().0
    }

    /// The first `count` bytes were written.
    pub fn wrote(&mut self, count: usize) {
        self.bytes.drain(..count.min(self.bytes.len()));
    }
}

#[cfg(test)]
mod tests {
    use super::{Full, Inbox, MAX_LINE, MAX_WAITING, Outbox};
    use alloc::{
        string::{String, ToString},
        vec,
        vec::Vec,
    };

    #[test]
    fn lines_come_out_whole_however_they_arrive() {
        let mut inbox = Inbox::default();
        assert_eq!(inbox.push(b"\"Out"), Ok(vec![]));
        assert_eq!(
            inbox.push(b"puts\"\n\n1\n2"),
            Ok(vec!["\"Outputs\"".into(), String::new(), "1".into()])
        );
        assert_eq!(inbox.push(b"\xff\n"), Ok(vec!["2\u{fffd}".into()]));
        let truncated = inbox.push(b"a\xc2\n").unwrap();
        assert_eq!(truncated, vec!["a\u{fffd}"]);
        assert_eq!(
            crate::json::parse(&crate::json::Value::from(truncated[0].as_str()).to_string()),
            Ok(crate::json::Value::from("a\u{fffd}"))
        );
    }

    #[test]
    fn a_line_without_end_is_stopped() {
        let mut inbox = Inbox::default();
        assert_eq!(inbox.push(&vec![b'a'; MAX_LINE]), Ok(vec![]));
        assert_eq!(inbox.push(b"a"), Err(Full));
        let two = [vec![b'a'; MAX_LINE], b"\n".to_vec(), vec![b'b'; MAX_LINE]].concat();
        assert_eq!(
            Inbox::default().push(&two).map(|l| l.len()),
            Ok(1),
            "each line has the limit"
        );
    }

    #[test]
    fn a_program_that_reads_slowly_gets_everything_in_order() {
        let (mut outbox, mut read) = (Outbox::default(), Vec::new());
        for line in ["one", "two", "three"] {
            outbox.push(line).unwrap();
            let some = outbox.next().iter().copied().take(3).collect::<Vec<_>>();
            outbox.wrote(some.len());
            read.extend(some);
        }
        while !outbox.next().is_empty() {
            read.extend_from_slice(outbox.next());
            outbox.wrote(outbox.next().len());
        }
        assert_eq!(read, b"one\ntwo\nthree\n");
        outbox.wrote(9);
    }

    #[test]
    fn a_program_that_never_reads_is_let_go() {
        let mut outbox = Outbox::default();
        let line = "x".repeat(MAX_WAITING / 2);
        assert_eq!(outbox.push(&line), Ok(()));
        assert_eq!(outbox.push(&line), Err(Full));
    }
}

// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the corners of a screen do when the pointer rests in one.
//!
//! ```kdl
//! gestures { hot-corners { bottom-left "windows"; top-right "desktop"; }; }
//! ```
//!
//! Without a word a corner shows all windows, as niri's do. Nothing happens
//! in a corner that is not named.

use crate::setup::Does;
use makiniri_layout::kdl::{Node, Value};

/// How near the pointer has to be to both edges.
const NEAR: i32 = 2;

/// The four corners: top left, top right, bottom left, bottom right.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Corners([Option<Does>; 4]);

/// The place of a corner in [`Corners`].
fn place(name: &str) -> Option<usize> {
    ["top-left", "top-right", "bottom-left", "bottom-right"]
        .iter()
        .position(|n| *n == name)
}

fn does(node: &Node) -> Option<Does> {
    match node.args.first() {
        None => Some(Does::Overview),
        Some(Value::Str(word)) => match word.as_str() {
            "windows" => Some(Does::Overview),
            "app" => Some(Does::App),
            "desktop" => Some(Does::Aside),
            _ => None,
        },
        Some(_) => None,
    }
}

impl Corners {
    /// Read `gestures`. A file that is read later has the last word on all
    /// four.
    pub(crate) fn read(&mut self, node: &Node) {
        for corners in node.children.iter().filter(|c| c.name == "hot-corners") {
            *self = Self::default();
            for corner in &corners.children {
                if let Some(at) = place(&corner.name) {
                    self.0[at] = does(corner);
                }
            }
        }
    }

    /// The corner of a screen that the pointer is in, and what it does.
    #[must_use]
    pub fn at(&self, [left, top, wide, high]: [i32; 4], (x, y): (i32, i32)) -> Option<(usize, &Does)> {
        let (right, below) = (left + wide - 1, top + high - 1);
        let side = |v: i32, low: i32, up: i32| match (v - low <= NEAR, up - v <= NEAR) {
            (true, _) => Some(0),
            (_, true) => Some(1),
            _ => None,
        };
        let at = side(x, left, right)? + 2 * side(y, top, below)?;
        Some((at, self.0[at].as_ref()?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::setup::Setup;

    fn corners(text: &str) -> Corners {
        Setup::read(text, &|_| None).unwrap().corners
    }

    #[test]
    fn each_corner_does_what_the_file_says() {
        let all = corners(
            r#"gestures { hot-corners { bottom-left "windows"; bottom-right "app"; top-right "desktop"; }; other; }"#,
        );
        let screen = [100, 50, 800, 600];
        let at = |x, y| all.at(screen, (x, y)).map(|(n, does)| (n, does.clone()));
        assert_eq!(at(100, 649), Some((2, Does::Overview)));
        assert_eq!(at(897, 647), Some((3, Does::App)));
        assert_eq!(at(899, 50), Some((1, Does::Aside)));
        for (x, y) in [(100, 50), (500, 50), (100, 300), (896, 50), (500, 300)] {
            assert_eq!(at(x, y), None, "{x} {y}");
        }
    }

    #[test]
    fn niris_corners_are_read_and_unknown_words_do_nothing() {
        let first = |text| corners(text).at([0, 0, 9, 9], (0, 0)).map(|(_, does)| does.clone());
        assert_eq!(first("gestures { hot-corners { top-left; }; }"), Some(Does::Overview));
        for text in [
            "",
            "gestures { hot-corners { off; }; }",
            r#"gestures { hot-corners { top-left "dance"; middle; }; }"#,
            "gestures { hot-corners { top-left 3; }; }",
            "gestures { hot-corners { top-left; }; }
gestures { hot-corners { off; }; }",
        ] {
            assert_eq!(first(text), None, "{text}");
        }
    }
}

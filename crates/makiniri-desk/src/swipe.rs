// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Three or four fingers that move over a touchpad together.
//!
//! Three fingers go along the strip, or to the workspace above or below;
//! four go up to all windows, and down to the desktop. The desktop follows the fingers, as
//! a sheet of paper does: to the left brings what is on the right.
//!
//! A swipe keeps the direction it began with, and does one step for each
//! stretch of the way, so a longer one goes further.

use makiniri_ipc::Action;

/// So far the fingers go before it counts, in the pointer's units.
const FIRST: f64 = 55.0;
/// And so far for each step after that.
const NEXT: f64 = 233.0;

/// One swipe, from the touch on.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Swipe {
    all_windows: bool,
    way: (f64, f64),
    /// Along the strip, once it is known.
    along: Option<bool>,
    /// Steps done: to the right or down, less those back.
    done: i32,
}

impl Swipe {
    /// Fingers were put down; none for a number that is not ours.
    #[must_use]
    pub fn begin(fingers: u32) -> Option<Self> {
        matches!(fingers, 3 | 4).then(|| Self {
            all_windows: fingers == 4,
            ..Self::default()
        })
    }

    /// Whether it did nothing yet and has no direction.
    pub(crate) fn is_fresh(self) -> bool {
        self.along.is_none()
    }

    /// The fingers went on by this much. What it does now, if anything.
    pub fn moved(&mut self, (x, y): (f64, f64)) -> Option<Action> {
        self.way = (self.way.0 + x, self.way.1 + y);
        let along = self.choose_axis()?;
        let back = self.step_towards(along)?;
        swipe_action(self.all_windows, along, back)
    }

    fn choose_axis(&mut self) -> Option<bool> {
        let (dx, dy) = (self.way.0.abs(), self.way.1.abs());
        if self.along.is_none() && dx.max(dy) >= FIRST {
            self.along = Some(dx > dy);
        }
        self.along
    }

    fn step_towards(&mut self, along: bool) -> Option<bool> {
        let way = if along { self.way.0 } else { self.way.1 };
        #[allow(clippy::cast_possible_truncation)] // a finger's way in steps
        let steps = ((way.abs() + NEXT - FIRST) / NEXT) as i32;
        let wish = if way < 0.0 { steps } else { -steps };
        let delta = wish - self.done;
        if delta == 0 {
            return None;
        }
        let back = delta < 0;
        self.done += if back { -1 } else { 1 };
        Some(back)
    }
}

fn swipe_action(all_windows: bool, along: bool, back: bool) -> Option<Action> {
    match (all_windows, along) {
        (true, true) => None,
        (true, false) => Some(Action::StepView { up: !back }),
        (false, true) => Some(Action::FocusColumn { left: back }),
        (false, false) => Some(Action::StepWorkspace { up: back }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a swipe does that goes this way in small steps.
    fn does(fingers: u32, way: &[(f64, f64)]) -> Vec<Action> {
        let mut swipe = Swipe::begin(fingers).unwrap();
        let small = |w: &(f64, f64)| std::iter::repeat_n((w.0 / 50.0, w.1 / 50.0), 50);
        way.iter()
            .flat_map(small)
            .filter_map(|step| swipe.moved(step))
            .collect()
    }

    #[test]
    fn three_fingers_go_along_the_strip() {
        let (left, right) = (Action::FocusColumn { left: true }, Action::FocusColumn { left: false });
        assert_eq!(does(3, &[(-50.0, 0.0)]), []);
        assert_eq!(does(3, &[(290.0, 0.0)]), [left.clone(), left.clone()]);
        // Back again without letting go, and it keeps its direction.
        assert_eq!(does(3, &[(-60.0, 0.0), (120.0, 900.0)]), [right, left.clone(), left]);
        assert_eq!(does(3, &[(-60.0, 20.0)]).len(), 1);
    }

    #[test]
    fn three_fingers_go_to_another_workspace() {
        assert_eq!(does(3, &[(9.0, -80.0)]), [Action::StepWorkspace { up: false }]);
        assert_eq!(does(3, &[(9.0, 80.0)]), [Action::StepWorkspace { up: true }]);
    }

    #[test]
    fn four_fingers_show_all_windows_or_the_desktop() {
        assert_eq!(does(4, &[(0.0, -80.0)]), [Action::StepView { up: true }]);
        assert_eq!(does(4, &[(0.0, 80.0)]), [Action::StepView { up: false }]);
        assert_eq!(does(4, &[(80.0, 0.0)]), []);
    }

    #[test]
    fn other_numbers_of_fingers_are_for_programs() {
        for fingers in [0, 1, 2, 5] {
            assert_eq!(Swipe::begin(fingers), None);
        }
    }
}

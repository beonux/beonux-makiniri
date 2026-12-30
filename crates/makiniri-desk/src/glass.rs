// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fingers on the screen, counted. One and two are for the program under
//! them. With a third the hand is the desk's, and does what it does on a
//! touchpad, until every finger has left.

use crate::Swipe;
use makiniri_ipc::Action;

/// The fingers on the screen and where each was last.
#[derive(Clone, Debug, Default)]
pub struct Glass {
    fingers: Vec<(i32, (f64, f64))>,
    ours: bool,
    swipe: Option<Swipe>,
    /// The window in use before the first finger, which used the one under it.
    before: Option<u32>,
}

impl Glass {
    /// A finger was put down while this window was in use. Whether the hand
    /// became ours with it, so that the program hears that its fingers no
    /// longer count.
    pub fn down(&mut self, slot: i32, at: (f64, f64), used: Option<u32>) -> bool {
        if self.fingers.is_empty() {
            self.before = used;
        }
        self.fingers.retain(|(finger, _)| *finger != slot);
        self.fingers.push((slot, at));
        let count = self.fingers.len();
        let begins = count == 3 && !self.ours;
        self.ours |= begins;
        // A fourth one often comes a moment later. After a step was done it changes nothing.
        if self.ours && self.swipe.is_none_or(Swipe::is_fresh) {
            self.swipe = u32::try_from(count).ok().and_then(Swipe::begin);
        }
        begins
    }

    /// A finger is somewhere else now. What the hand does with that.
    pub fn moved(&mut self, slot: i32, (x, y): (f64, f64)) -> Option<Action> {
        let count = f64::from(u32::try_from(self.fingers.len()).unwrap_or(1).max(1));
        let (_, at) = self.fingers.iter_mut().find(|(finger, _)| *finger == slot)?;
        let by = ((x - at.0) / count, (y - at.1) / count);
        *at = (x, y);
        self.swipe.as_mut()?.moved(by)
    }

    /// A finger left. Whether it was one of ours.
    pub fn up(&mut self, slot: i32) -> bool {
        let ours = self.ours;
        self.fingers.retain(|(finger, _)| *finger != slot);
        self.swipe = None;
        self.ours &= !self.fingers.is_empty();
        ours
    }

    /// The window that was in use when the first finger came.
    #[must_use]
    pub fn before(&self) -> Option<u32> {
        self.before
    }

    /// Each finger and where it is.
    #[must_use]
    pub fn fingers(&self) -> &[(i32, (f64, f64))] {
        &self.fingers
    }

    /// Whether one finger is on the screen, and no other.
    #[must_use]
    pub fn is_one(&self) -> bool {
        self.fingers.len() == 1
    }

    /// Whether the fingers are the desk's.
    #[must_use]
    pub fn is_ours(&self) -> bool {
        self.ours
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_finger_is_alone_until_another_comes() {
        let mut glass = Glass::default();
        let mut seen = vec![glass.is_one()];
        for finger in [4, 5] {
            glass.down(finger, (0.0, 0.0), None);
            seen.push(glass.is_one());
        }
        assert_eq!(glass.fingers(), [(4, (0.0, 0.0)), (5, (0.0, 0.0))]);
        glass.up(4);
        assert_eq!([seen, vec![glass.is_one()]].concat(), [false, true, false, true]);
    }

    /// Put these fingers down side by side, and move all by this much in small steps.
    fn hand(glass: &mut Glass, fingers: i32, way: (f64, f64)) -> Vec<Action> {
        let place = |finger: i32| (100.0 + f64::from(finger) * 80.0, 500.0);
        for finger in 0_i32..fingers {
            assert_eq!(
                glass.down(finger, place(finger), Some(7 + finger.unsigned_abs())),
                finger == 2
            );
        }
        let mut done = Vec::new();
        for step in 1..=50 {
            let part = f64::from(step) / 50.0;
            for finger in 0_i32..fingers {
                let (x, y) = place(finger);
                done.extend(glass.moved(finger, (x + way.0 * part, y + way.1 * part)));
            }
        }
        done
    }

    #[test]
    fn three_fingers_do_what_they_do_on_a_touchpad() {
        let mut glass = Glass::default();
        assert_eq!(
            hand(&mut glass, 3, (-100.0, 0.0)),
            [Action::FocusColumn { left: false }]
        );
        assert!(glass.is_ours());
        assert_eq!(glass.before(), Some(7));
        assert!(glass.up(0));
        // The two that are left do nothing, and are not the program's either.
        assert_eq!(glass.moved(1, (900.0, 500.0)), None);
        assert!(glass.is_ours() && glass.up(1) && glass.up(2));
        assert!(!glass.is_ours());
        assert_eq!(
            hand(&mut glass, 3, (0.0, -100.0)),
            [Action::StepWorkspace { up: false }]
        );
    }

    #[test]
    fn four_fingers_open_the_overview() {
        let mut glass = Glass::default();
        assert_eq!(hand(&mut glass, 4, (0.0, -100.0)), [Action::StepView { up: true }]);
    }

    #[test]
    fn a_fourth_finger_after_a_step_changes_nothing() {
        let mut glass = Glass::default();
        hand(&mut glass, 3, (-100.0, 0.0));
        assert!(!glass.down(3, (0.0, 0.0), None));
        assert_eq!(
            glass.moved(3, (-1200.0, 0.0)),
            Some(Action::FocusColumn { left: false })
        );
    }

    #[test]
    fn one_or_two_fingers_are_the_programs() {
        let mut glass = Glass::default();
        assert_eq!(hand(&mut glass, 2, (-900.0, 0.0)), []);
        assert!(!glass.is_ours());
        assert!(!glass.up(1));
        // The same finger again is not a second one.
        assert!(!glass.down(0, (0.0, 0.0), None));
        assert!(!glass.down(1, (0.0, 0.0), None));
        // One that was never put down is nobody's.
        assert_eq!(glass.moved(9, (0.0, 0.0)), None);
    }
}

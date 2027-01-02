// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The one movement of Beonux: it speeds up softly, keeps its speed, and
//! slows down softly.
//!
//! The parts of its time are powers of the golden ratio: 0.236 to speed up,
//! 0.382 with the same speed, 0.382 to slow down. Its times are too: one
//! window takes 236 milliseconds, a whole view 382, and a window that comes
//! 618.
//!
//! Who changes their mind on the way adds a step, and the steps before it go
//! on to their end. Each begins and ends at rest, so neither the place nor
//! the speed ever jumps, and a key that is held gives one even movement. The
//! place is always between the goals there were: the older step is never
//! behind the newer one.

// The whole way.
pub(crate) use makiniri_rules::part::FULL;

/// How long one window takes to its new place, in milliseconds.
pub(crate) const WINDOW: u64 = 236;
/// How long a whole view takes: 1.618 times one window.
pub(crate) const VIEW: u64 = 382;
/// How long a window takes to arrive and settle: 1.618 times a whole view.
pub(crate) const POP: u64 = 618;

/// The golden ratio, turned over: twice, and three times.
const DOWN: f64 = 0.381_966;
pub(crate) const UP: f64 = 0.236_068;
/// The whole way at the highest speed: what lies under the curve.
const WHOLE: f64 = 1.0 - f64::midpoint(UP, DOWN);

/// The way made while the speed grows softly from nothing to its highest,
/// `a` of that time: what lies under 3a² - 2a³.
fn soft(a: f64) -> f64 {
    a * a * a * (1.0 - a / 2.0)
}

/// How much of the way is left after `gone` of `time` milliseconds: from 1
/// to 0.
#[allow(clippy::cast_precision_loss)] // less than a second
pub(crate) fn left(gone: u64, time: u64) -> f64 {
    if gone >= time {
        return 0.0;
    }
    let at = gone as f64 / time as f64;
    if at < UP {
        1.0 - UP * soft(at / UP) / WHOLE
    } else if at < 1.0 - DOWN {
        1.0 - (at - UP / 2.0) / WHOLE
    } else {
        DOWN * soft((1.0 - at) / DOWN) / WHOLE
    }
}

/// How far something still is from its goal: the steps on their way, each
/// with how far it began, and when. The common case of zero or one active
/// step stays inline with no heap allocation.
#[derive(Clone, Debug, Default)]
pub(crate) enum Steps {
    #[default]
    Empty,
    One([i32; 2], u64),
    Many(Vec<([i32; 2], u64)>),
}

impl Steps {
    /// The goal went away by `far`. Steps that have ended are forgotten.
    pub(crate) fn add(&mut self, far: [i32; 2], now: u64, time: u64) {
        match self {
            Self::One(old_far, since) if now.saturating_sub(*since) < time => {
                *self = Self::Many(vec![(*old_far, *since), (far, now)]);
            }
            Self::Empty | Self::One(..) => *self = Self::One(far, now),
            Self::Many(list) => {
                list.retain(|(_, since)| now.saturating_sub(*since) < time);
                list.push((far, now));
            }
        }
    }

    /// How far from the goal it is.
    #[allow(clippy::cast_possible_truncation)] // between goals that fit
    pub(crate) fn off(&self, now: u64, time: u64) -> [i32; 2] {
        let mut off = [0.0; 2];
        let mut accumulate = |far: [i32; 2], since: u64| {
            let rem = left(now.saturating_sub(since), time);
            off = [0, 1].map(|i| off[i] + f64::from(far[i]) * rem);
        };
        match self {
            Self::Empty => {}
            Self::One(far, since) => accumulate(*far, *since),
            Self::Many(list) => {
                for &(far, since) in list {
                    accumulate(far, since);
                }
            }
        }
        off.map(|far| far.round() as i32)
    }

    /// Whether it is on its way.
    pub(crate) fn moves(&self, now: u64, time: u64) -> bool {
        match self {
            Self::Empty => false,
            Self::One(_, since) => now.saturating_sub(*since) < time,
            Self::Many(list) => list.iter().any(|(_, since)| now.saturating_sub(*since) < time),
        }
    }
}

/// Something that opens and closes.
#[derive(Clone, Debug, Default)]
pub(crate) struct Door {
    pub(crate) open: bool,
    steps: Steps,
    since: u64,
}

impl Door {
    /// How far open it is: 0 to [`FULL`].
    pub(crate) fn at(&self, now: u64) -> i32 {
        let to = if self.open { FULL } else { 0 };
        to + self.steps.off(now, VIEW)[0]
    }

    /// Open or close it from here on; `at_once` without a movement.
    pub(crate) fn turn(&mut self, open: bool, now: u64, at_once: bool) {
        if at_once {
            *self = Self {
                open,
                ..Self::default()
            };
        } else if open != self.open {
            self.steps.add([if open { -FULL } else { FULL }, 0], now, VIEW);
            (self.open, self.since) = (open, now);
        }
    }

    /// Whether it is on its way.
    pub(crate) fn moves(&self, now: u64) -> bool {
        self.steps.moves(now, VIEW)
    }

    /// Milliseconds since it last turned.
    pub(crate) fn gone(&self, now: u64) -> u64 {
        now.saturating_sub(self.since)
    }
}

/// The place between two rectangles, `at` of [`FULL`].
pub(crate) fn between(from: [i32; 4], to: [i32; 4], at: i32) -> [i32; 4] {
    #[allow(clippy::cast_possible_truncation)] // between two that fit
    let mix = |a: i32, b: i32| (i64::from(a) + (i64::from(b) - i64::from(a)) * i64::from(at) / i64::from(FULL)) as i32;
    std::array::from_fn(|i| mix(from[i], to[i]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_times_and_their_parts_are_golden() {
        let golden = f64::midpoint(1.0, 5.0_f64.sqrt());
        assert!((UP - golden.powi(-3)).abs() < 1e-6 && (DOWN - golden.powi(-2)).abs() < 1e-6);
        #[allow(clippy::cast_precision_loss)] // small numbers
        let (view_ratio, pop_ratio) = (VIEW as f64 / WINDOW as f64, POP as f64 / VIEW as f64);
        assert!((view_ratio - golden).abs() < 0.001, "{view_ratio}");
        assert!((pop_ratio - golden).abs() < 0.001, "{pop_ratio}");
    }

    #[test]
    fn it_only_gets_nearer_and_ends() {
        assert!((left(0, WINDOW) - 1.0).abs() < 1e-12);
        assert!(left(WINDOW, WINDOW) + left(u64::MAX, WINDOW) < 1e-12);
        assert!((0..2 * WINDOW).all(|t| left(t + 1, WINDOW) <= left(t, WINDOW)));
    }

    /// The speeds between one millisecond and the next.
    fn speeds(of: impl Fn(u64) -> f64, until: u64) -> Vec<f64> {
        (0..until).map(|t| of(t + 1) - of(t)).collect()
    }

    /// The largest change of speed in a millisecond.
    fn jerk(speeds: &[f64]) -> f64 {
        speeds.windows(2).map(|two| (two[1] - two[0]).abs()).fold(0.0, f64::max)
    }

    #[test]
    fn the_speed_of_a_movement_never_jumps() {
        const TIME: u64 = 1000;
        let speeds = speeds(|t| 1.0 - left(t, TIME), TIME);
        let highest = speeds.iter().copied().fold(0.0, f64::max);
        assert!(speeds[0] < highest / 100.0 && speeds[999] < highest / 100.0);
        assert!(jerk(&speeds) < highest / 100.0);
        assert!(
            speeds[240..610].iter().all(|v| (v - highest).abs() < 1e-9),
            "even between"
        );
    }

    /// Where something is, that got these goals, each at its time.
    fn place(goals: &[(i32, u64)], now: u64) -> i32 {
        let (mut steps, mut goal) = (Steps::default(), 0);
        for (next, since) in goals.iter().filter(|(_, since)| *since <= now) {
            steps.add([goal - next, 0], *since, WINDOW);
            goal = *next;
        }
        goal + steps.off(now, WINDOW)[0]
    }

    #[test]
    fn who_turns_on_the_way_is_never_past_a_goal_and_never_jumps() {
        let goals = [(100_000, 0), (-50_000, 90), (100_000, 130), (0, 131)];
        let places: Vec<_> = (0..=131 + WINDOW).map(|now| place(&goals, now)).collect();
        assert!(places.iter().all(|at| (-50_000..=100_000).contains(at)));
        assert_eq!((places[0], places.last()), (0, Some(&0)));
        let speeds = speeds(|t| f64::from(place(&goals, t)), 131 + WINDOW);
        let highest = 150_000.0 / 0.690_983 / 236.0;
        assert!(jerk(&speeds) < highest / 15.0, "{}", jerk(&speeds));
    }

    #[test]
    fn a_key_that_is_held_gives_one_even_movement() {
        let goals: Vec<_> = (0..20)
            .map(|n| ((n + 1) * 10_000, 40 * u64::try_from(n).unwrap()))
            .collect();
        let speeds = speeds(|t| f64::from(place(&goals, t)), 760);
        let mean = 10_000.0 / 40.0;
        for speed in &speeds[240..] {
            assert!((speed / mean - 1.0).abs() < 0.1, "{speed} beside {mean}");
        }
    }

    #[test]
    fn a_door_turns_where_it_is() {
        let mut door = Door::default();
        door.turn(true, 0, false);
        let half = door.at(150);
        door.turn(true, 150, false);
        assert_eq!(door.at(150), half, "asked twice, it goes on");
        door.turn(false, 150, false);
        assert_eq!((door.at(150), door.at(150 + VIEW)), (half, 0));
        assert_eq!(door.gone(170), 20);
        assert!(door.moves(149 + VIEW) && !door.moves(150 + VIEW));
        door.turn(true, 600, true);
        assert_eq!((door.at(600), door.moves(600)), (FULL, false));
    }

    #[test]
    fn a_window_on_its_way_is_between_two_places() {
        let (from, to) = ([0, 0, 100, 50], [i32::MIN, 10, 50, i32::MAX]);
        assert_eq!((between(from, to, 0), between(from, to, FULL)), (from, to));
        assert_eq!(between([0; 4], [10, 20, -10, 4], FULL / 2), [5, 10, -5, 2]);
    }

    fn exact_at(goals: &[(i32, u64)], now: u64, time: u64) -> f64 {
        let mut goal = 0_i32;
        let mut off = 0.0_f64;
        for &(next, since) in goals.iter().filter(|&&(_, since)| since <= now) {
            off += f64::from(goal - next) * left(now - since, time);
            goal = next;
        }
        f64::from(goal) + off
    }

    #[test]
    fn sampled_presentation_matches_curve_within_half_point_at_60_and_120_hz() {
        let goals = [(960_i32, 0_u64), (-480, 67), (720, 142), (120, 200)];
        for (hz, time) in [(60_u64, WINDOW), (120, WINDOW), (60, VIEW), (120, VIEW)] {
            let (mut steps, mut goal, mut applied) = (Steps::default(), 0_i32, 0_usize);
            let total_ms = 200 + time + 32;
            for frame in 0..=(total_ms * hz) / 1000 + 2 {
                let now = (frame * 1000) / hz;
                while applied < goals.len() && goals[applied].1 <= now {
                    let (next, since) = goals[applied];
                    steps.add([goal - next, 0], since, time);
                    (goal, applied) = (next, applied + 1);
                }
                let sampled = f64::from(goal + steps.off(now, time)[0]);
                let exact = exact_at(&goals, now, time);
                assert!((sampled - exact).abs() <= 0.5, "{hz}Hz now={now}: {sampled} vs {exact}");
            }
            assert!(!steps.moves(total_ms, time) && steps.off(total_ms, time) == [0, 0]);
        }
    }
}

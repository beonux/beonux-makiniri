// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! How even a movement was, for whoever measures it.
//!
//! With `MAKINIRI_TIMES` set, one line in the journal follows each movement.
//! Without it nothing is counted.

use crate::wm::Wm;
use smithay::reexports::drm::control::crtc;
use std::{
    collections::BTreeMap,
    fmt,
    time::{Duration, Instant},
};

/// One movement of the windows, on all screens.
#[derive(Default)]
struct Movement {
    /// When each screen had its last picture.
    last: BTreeMap<u32, Instant>,
    pictures: u32,
    late: u32,
    /// The longest time between two pictures, and what the screen allows.
    wait: Duration,
    period: Duration,
    /// The longest time that the processor needed for one round.
    work: Duration,
}

impl Movement {
    /// A screen had a picture at `at`, and can have one each `period`. One
    /// that comes half a period too late has missed its turn.
    fn shown(&mut self, screen: u32, at: Instant, period: Duration) {
        self.pictures += 1;
        let Some(last) = self.last.insert(screen, at) else {
            return;
        };
        let wait = at.saturating_duration_since(last);
        self.late += u32::from(wait > period.mul_f64(1.5));
        if wait > self.wait {
            (self.wait, self.period) = (wait, period);
        }
    }
}

impl fmt::Display for Movement {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let ms = |time: Duration| time.as_secs_f64() * 1000.0;
        write!(
            f,
            "movement: {} pictures, {} late, longest wait {:.1} ms where the screen has {:.1}, longest work {:.1} ms",
            self.pictures,
            self.late,
            ms(self.wait),
            ms(self.period),
            ms(self.work)
        )
    }
}

/// The movement that goes on, if anybody wants to know.
pub struct Times {
    wanted: bool,
    now: Option<Movement>,
}

impl Default for Times {
    /// Counts only when the person asked for it.
    fn default() -> Self {
        Self {
            wanted: std::env::var_os("MAKINIRI_TIMES").is_some(),
            now: None,
        }
    }
}

impl Times {
    /// One round of drawing took so long, and windows still move or not. The
    /// movement that has just ended is given back.
    fn round(&mut self, work: Duration, moves: bool) -> Option<Movement> {
        if !moves || !self.wanted {
            return self.now.take();
        }
        let now = self.now.get_or_insert_default();
        now.work = now.work.max(work);
        None
    }
}

impl Wm {
    /// Draw, and count what it took.
    pub fn draw_and_count(&mut self) {
        let begin = Instant::now();
        self.draw();
        if let Some(movement) = self.moves.times.round(begin.elapsed(), self.moves.any) {
            eprintln!("makiniri: {movement}");
        }
    }

    /// A screen could have its next picture, `late` ago.
    pub fn count(&mut self, crtc: crtc::Handle, late: Duration) {
        let Some(movement) = &mut self.moves.times.now else {
            return;
        };
        let heads = self.card.iter().flat_map(|card| &card.heads);
        let mode = heads
            .filter(|h| h.drm.crtc() == crtc)
            .find_map(|h| h.output.current_mode());
        if let (Some(mode), Some(at)) = (mode, Instant::now().checked_sub(late)) {
            let period = Duration::from_secs_f64(1000.0 / f64::from(mode.refresh.max(1_000)));
            movement.shown(crtc.into(), at, period);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Movement, Times};
    use std::time::{Duration, Instant};

    const PERIOD: Duration = Duration::from_micros(16_667);

    #[test]
    fn a_picture_that_missed_its_turn_is_counted_on_its_own_screen() {
        let (mut movement, begin) = (Movement::default(), Instant::now());
        for (screen, periods) in [(1, 0), (2, 0), (1, 1), (2, 2), (1, 2), (2, 3)] {
            movement.shown(screen, begin + PERIOD * periods, PERIOD);
        }
        assert_eq!((movement.pictures, movement.late), (6, 1));
        assert_eq!(movement.wait, PERIOD * 2);
    }

    #[test]
    fn the_line_of_a_movement_says_all_four_numbers() {
        let movement = Movement {
            pictures: 23,
            late: 1,
            wait: PERIOD * 2,
            period: PERIOD,
            work: Duration::from_micros(3_140),
            ..Movement::default()
        };
        let line = "movement: 23 pictures, 1 late, longest wait 33.3 ms where the screen has 16.7, longest work 3.1 ms";
        assert_eq!(movement.to_string(), line);
    }

    #[test]
    fn a_movement_is_told_once_and_only_to_whoever_asked() {
        let mut times = Times {
            wanted: true,
            now: None,
        };
        assert!(times.round(PERIOD, true).is_none());
        assert!(times.round(PERIOD * 3, true).is_none());
        assert_eq!(times.round(PERIOD, false).map(|m| m.work), Some(PERIOD * 3));
        assert!(times.round(PERIOD, false).is_none());
        times.wanted = false;
        assert!(times.round(PERIOD, true).is_none() && times.now.is_none());
    }
}

// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The windows that were put away, as the overview shows them: one below
//! the other, right of the workspaces, on the screen in use.
//!
//! Such a window has no place, so the desk keeps the size it had when it
//! left. A click on it brings it back, as a click in the dock does.

use crate::{Desk, desk::whole, overview::SIZE};
use makiniri_ipc::Action;
use makiniri_layout::{Rect, WindowId};

/// How large they are: the golden ratio once smaller than the workspaces.
const SMALL: f64 = SIZE * 0.618_034;
/// The space between two, as a share of the screen's height: the golden
/// ratio, six times.
const SPACE: f64 = 0.055_728;

/// The space between `count` windows, and how large they are, when their
/// heights make `sum` on a screen `high`. All of them fit.
fn fit(count: usize, sum: f64, high: f64) -> (f64, f64) {
    #[allow(clippy::cast_precision_loss)] // there are not that many
    let gaps = count as f64 + 1.0;
    let space = high * SPACE.min(SIZE / gaps);
    (space, SMALL.min((high - space * gaps) / sum))
}

/// The height of `count` windows, `sum` in all, and the spaces between them.
#[allow(clippy::cast_precision_loss)] // there are not that many
fn used_height(count: usize, sum: f64, space: f64) -> f64 {
    sum + space * (count as f64 - 1.0)
}

/// What a key does in the overview.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// To the window, or to what is beside it, on the left.
    Left,
    /// And on the right.
    Right,
    /// To the workspace above, or the window put away above.
    Up,
    /// And below.
    Down,
    /// To the desk, with the window the keys are on.
    Go,
    /// To the desk, and nothing else.
    Leave,
}

impl Desk {
    /// A key in the overview. Right of the last window are those that were
    /// put away; the keys go through them, and Go brings one back.
    pub fn steer(&mut self, way: Way) {
        if self.is_aside() {
            return self.set_aside(false);
        }
        if self.only.is_some() {
            return self.steer_app(way);
        }
        let waiting: Vec<u32> = self.away().into_iter().filter(|id| self.last_size(*id).1 > 0).collect();
        let at = self
            .marked
            .take()
            .and_then(|id| waiting.iter().position(|each| *each == id));
        if way == Way::Leave {
            return self.set_overview(false);
        }
        match at {
            Some(at) => self.steer_shelf(&waiting, at, way),
            None => self.steer_row(&waiting, way),
        }
    }

    fn steer_row(&mut self, waiting: &[u32], way: Way) {
        match way {
            Way::Go => self.set_overview(false),
            Way::Left => self.step(true),
            Way::Right => {
                let before = self.layout.focused();
                self.step(false);
                self.marked = waiting.first().copied().filter(|_| self.layout.focused() == before);
            }
            // There may be no workspace on that side.
            _ => drop(self.act(&Action::StepWorkspace { up: way == Way::Up })),
        }
    }

    /// The same, when the keys are on a window put away.
    fn steer_shelf(&mut self, waiting: &[u32], at: usize, way: Way) {
        let next = match way {
            Way::Up => at.saturating_sub(1),
            Way::Down => (at + 1).min(waiting.len() - 1),
            _ => at,
        };
        if way == Way::Go {
            self.focus(waiting[at]);
            self.set_overview(false);
        } else if way != Way::Left {
            self.marked = Some(waiting[next]);
        }
    }

    /// Note how large every window is, before one of them leaves.
    pub(crate) fn note_sizes(&mut self) {
        let kept = &mut self.kept;
        self.layout.each_everywhere(|_, _, WindowId(id), rect| {
            let [_, _, w, h] = whole(rect);
            kept.entry(id).and_modify(|k| k.size = (w, h));
        });
    }

    /// The size this window had when it was put away.
    pub(crate) fn last_size(&self, id: u32) -> (i32, i32) {
        let kept = self.kept.get(&id).filter(|_| self.is_away(id));
        kept.map_or((0, 0), |k| k.size)
    }

    /// Whether this window was put away, by itself or with its window.
    pub(crate) fn is_away(&self, id: u32) -> bool {
        self.layout.away_ids().any(|w| w.0 == id)
    }

    /// Where the overview shows the windows put away on screen `at`: none
    /// but on the screen in use, where a click brings them back to.
    pub(crate) fn shelf_on(&self, at: usize) -> Vec<(u32, [i32; 4])> {
        let Some(screen) = self.screens.get(at).filter(|_| self.screen_in_use() == at) else {
            return Vec::new();
        };
        let sizes: Vec<_> = self
            .away()
            .into_iter()
            .map(|id| (id, self.last_size(id)))
            .filter(|(_, (w, h))| *w > 0 && *h > 0)
            .collect();
        place_shelf(screen.area.map(f64::from), &sizes)
    }
}

fn place_shelf([left, top, wide, high]: [f64; 4], sizes: &[(u32, (i32, i32))]) -> Vec<(u32, [i32; 4])> {
    let sum: f64 = sizes.iter().map(|(_, (_, h))| f64::from(*h)).sum();
    let (space, small) = fit(sizes.len(), sum, high);
    // The middle of what the workspaces leave free on the right.
    let middle = left + wide * (3.0 + SIZE) / 4.0;
    let mut y = top + (high - used_height(sizes.len(), sum * small, space)) / 2.0;
    sizes
        .iter()
        .map(|&(id, (w, h))| {
            let (w, h) = (f64::from(w) * small, f64::from(h) * small);
            let area = whole(Rect {
                x: middle - w / 2.0,
                y,
                w,
                h,
            });
            y += h + space;
            (id, area)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use crate::desk::tests::{desk, told};

    #[test]
    fn the_overview_shows_windows_put_away_beside_the_workspaces() {
        let mut desk = desk(2);
        let size = desk.place_of(1).map(|(_, [_, _, w, h])| (w, h)).unwrap();
        desk.put_away(1);
        assert_eq!(desk.drawn_on(0), [], "away means away");
        let told = &desk.state().windows[0];
        assert_eq!((told.size, told.mark.away, told.workspace), (size, true, None));
        assert!(!desk.state().windows[1].mark.away);
        desk.focus(2);
        desk.set_overview(true);
        // Screen 1 is in use, so that is where it would come back.
        assert_eq!(desk.drawn_on(0), []);
        let (_, area) = desk.drawn_on(1).into_iter().find(|(id, _)| *id == 1).unwrap();
        // It came in from the right edge.
        assert!(desk.glide(1000, false));
        let at_first = desk.seen_on(1).into_iter().find(|(id, _)| *id == 1).unwrap().1;
        assert_eq!(at_first, [3840, area[1], area[2], area[3]]);
        assert!(!desk.glide(1382, false));
        assert!(desk.seen_on(1).contains(&(1, area)));
        let card = desk.cards_on(1)[0].1;
        let [left, _, wide, high] = desk.screens()[1].area;
        assert!(area[0] > card[0] + card[2], "right of the workspaces");
        assert!(area[0] + area[2] < left + wide);
        assert!((area[1] * 2 + area[3] - high).abs() <= 2, "in the middle: {area:?}");
        desk.pick(area[0] + 5, area[1] + 5);
        assert_eq!((desk.focused(), desk.in_overview()), (Some(1), false));
        assert_eq!(desk.away(), []);
        assert!(!desk.state().windows[0].mark.away);
    }

    #[test]
    fn the_keys_reach_a_window_put_away_and_bring_it_back() {
        use super::Way::{Down, Go, Leave, Left, Right, Up};
        let mut desk = desk(1);
        for name in ["b", "c", "d"] {
            desk.open(told(name), 0).unwrap();
        }
        desk.put_away(1);
        desk.put_away(3);
        desk.focus(2);
        for (ways, focus, open) in [
            (&[Right, Right][..], 4, true),
            (&[Right, Right, Leave], 4, false),
            (&[Right, Right, Left, Go], 4, false),
            (&[Left, Go], 2, false),
            (&[Down, Up, Right, Go], 4, false),
        ] {
            desk.focus(2);
            desk.set_overview(true);
            for way in ways {
                desk.steer(*way);
            }
            assert_eq!((desk.focused(), desk.in_overview()), (Some(focus), open), "{ways:?}");
            assert_eq!(desk.away(), [1, 3], "{ways:?}");
        }
        // The ring says where the keys are, and only there.
        desk.focus(4);
        desk.set_overview(true);
        for (way, on) in [(Right, 1), (Down, 3), (Down, 3), (Right, 3), (Up, 1), (Up, 1)] {
            desk.steer(way);
            let ringed = |id| desk.rings(0).0.into_iter().find(|(each, _)| *each == id).unwrap().1;
            let place = |id| desk.drawn_on(0).into_iter().find(|(each, _)| *each == id).unwrap().1;
            let used = |id| ringed(id) == crate::ring(place(id), 0, crate::Status::Idle, true, None, crate::Ink::NIGHT);
            assert_eq!([1, 3, 4].map(used), [1, 3, 4].map(|id| id == on), "{way:?}");
        }
        desk.steer(Down);
        desk.steer(Go);
        assert_eq!((desk.focused(), desk.in_overview()), (Some(3), false));
        assert_eq!(desk.away(), [1]);
    }

    #[test]
    fn any_number_of_them_fits_and_none_covers_another() {
        let mut desk = desk(1);
        for count in 1..40 {
            let id = desk.open(told("many"), 0).unwrap();
            desk.put_away(id);
            desk.set_overview(true);
            let shelf = desk.shelf_on(0);
            assert_eq!(shelf.len(), count);
            let [_, top, _, high] = desk.screens()[0].area;
            assert!(shelf[0].1[1] > top);
            let [_, y, _, h] = shelf[count - 1].1;
            assert!(y + h < top + high, "{count}");
            assert!(shelf.windows(2).all(|two| two[0].1[1] + two[0].1[3] < two[1].1[1]));
        }
        assert_eq!(desk.shelf_on(7), []);
    }
}

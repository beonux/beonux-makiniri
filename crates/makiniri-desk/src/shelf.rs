// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The windows that were put away, as the overview shows them: one below
//! the other, right of the workspaces, on the screen in use.
//!
//! Such a window has no place, so the desk keeps the size it had when it
//! left. A click on it brings it back, as a click in the dock does.

use crate::{Desk, desk::whole, overview::SIZE};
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

impl Desk {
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
        let used = self.layout.spaces().find(|s| s.focused).map(|s| s.key);
        let Some(screen) = self.screens.get(at).filter(|_| self.layout.keys().nth(at) == used) else {
            return Vec::new();
        };
        let sizes = self.away().into_iter().map(|id| (id, self.last_size(id)));
        let sizes: Vec<_> = sizes.filter(|(_, (w, h))| *w > 0 && *h > 0).collect();
        let sum: f64 = sizes.iter().map(|(_, (_, h))| f64::from(*h)).sum();
        let [left, top, wide, high] = screen.area.map(f64::from);
        let (space, small) = fit(sizes.len(), sum, high);
        // The middle of what the workspaces leave free on the right.
        let middle = left + wide * (3.0 + SIZE) / 4.0;
        let mut y = top + (high - used_height(sizes.len(), sum * small, space)) / 2.0;
        let place = |(id, (w, h)): (u32, (i32, i32))| {
            let (w, h) = (f64::from(w) * small, f64::from(h) * small);
            let x = middle - w / 2.0;
            let area = whole(Rect { x, y, w, h });
            y += h + space;
            (id, area)
        };
        sizes.into_iter().map(place).collect()
    }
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
        assert!(desk.drawn_on(0).iter().all(|(id, _)| *id != 1));
        let (_, area) = desk.drawn_on(1).into_iter().find(|(id, _)| *id == 1).unwrap();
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

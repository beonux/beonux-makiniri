// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The windows of one app, side by side, from every workspace. It is the
//! overview with fewer windows: the same keys and clicks leave it.

use crate::{Desk, Line, Way, desk::whole, motion::FULL};
use makiniri_layout::Rect;

/// How large a window is at most, and how much of its cell it fills: the
/// golden ratio, and what it leaves twice.
const LARGEST: f64 = 0.618_034;
const FILLS: f64 = 0.854_102;
/// How dark the desktop gets behind them, of 255.
const DARK: i32 = 115;

/// How many cells lie beside each other for so many windows: more than below
/// each other, as a screen is wide.
fn across(count: usize) -> usize {
    (1..=count).find(|n| n * n * 5 >= count * 8).unwrap_or(count).max(1)
}

/// The place of window `n` of `count` that is `w` by `h`.
#[allow(clippy::cast_precision_loss)] // there are not that many
fn tile([left, top, wide, high]: [f64; 4], (n, count): (usize, usize), (w, h): (f64, f64)) -> [i32; 4] {
    let columns = across(count);
    let rows = count.div_ceil(columns);
    let row = n / columns;
    // The last row may have fewer; they stand in its middle.
    let here = if row + 1 == rows {
        count - row * columns
    } else {
        columns
    };
    let (cell_w, cell_h) = (wide / columns as f64, high / rows as f64);
    let size = LARGEST
        .min(cell_w * FILLS / w.max(1.0))
        .min(cell_h * FILLS / h.max(1.0));
    let start = (wide - cell_w * here as f64) / 2.0;
    let middle = (
        left + start + cell_w * ((n % columns) as f64 + 0.5),
        top + cell_h * (row as f64 + 0.5),
    );
    whole(Rect {
        x: middle.0 - w * size / 2.0,
        y: middle.1 - h * size / 2.0,
        w: w * size,
        h: h * size,
    })
}

impl Desk {
    /// Show the windows of the app in use and no others, or the desk again.
    pub fn show_app(&mut self) {
        let app = self
            .focused()
            .and_then(|id| self.windows.get(&id))
            .map(|w| w.app.clone());
        let open = self.overview && self.only.is_some();
        self.set_overview(!open && app.is_some());
        if self.overview {
            self.only = app;
        }
    }

    /// Where the windows of the one app are on screen `at`.
    pub(crate) fn tiles_on(&self, at: usize) -> Vec<(u32, [i32; 4])> {
        let Some(screen) = self.screens.get(at) else {
            return Vec::new();
        };
        let ours = |id: &u32| self.windows.get(id).map(|w| &w.app) == self.only.as_ref();
        let mut all = Vec::new();
        self.layout.each_everywhere(|display, _, window, rect| {
            if display == at && ours(&window.0) {
                all.push((window.0, (rect.w, rect.h)));
            }
        });
        all.sort_by_key(|(id, _)| *id);
        let (free, count) = (screen.free.map(f64::from), all.len());
        let place = |(n, (id, size))| (id, tile(free, (n, count), size));
        all.into_iter().enumerate().map(place).collect()
    }

    /// A key while only one app is seen: to the next of its windows on any
    /// screen, or back to the desk.
    pub(crate) fn steer_app(&mut self, way: Way) {
        let back = matches!(way, Way::Left | Way::Up);
        if matches!(way, Way::Go | Way::Leave) {
            return self.set_overview(false);
        }
        let all: Vec<u32> = (0..self.screens.len())
            .flat_map(|at| self.tiles_on(at))
            .map(|t| t.0)
            .collect();
        let now = all.iter().position(|id| Some(*id) == self.focused());
        let next = now.map(|n| {
            if back {
                n.saturating_sub(1)
            } else {
                (n + 1).min(all.len() - 1)
            }
        });
        if let Some(id) = next.and_then(|n| all.get(n)) {
            self.layout.focus(makiniri_layout::WindowId(*id));
        }
    }

    /// The desktop behind them, darker, `far` of the whole way.
    pub(crate) fn dimmed(&self, far: i32) -> Vec<Line> {
        let cover = u8::try_from(DARK * far / FULL).unwrap_or(0);
        let dark = |area| Line {
            area,
            colour: [0, 0, 0, cover],
            form: None,
        };
        self.screens.iter().map(|s| dark(s.area)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desk::tests::{desk, told};

    #[test]
    fn cells_are_enough_and_none_too_many() {
        assert_eq!([0, 1, 2, 3, 4, 6, 9, 12].map(across), [1, 1, 2, 3, 3, 4, 4, 5]);
        for count in 1..200 {
            let (columns, screen) = (across(count), [0.0, 0.0, 1920.0, 1080.0]);
            assert!(columns * count.div_ceil(columns) >= count);
            let all: Vec<_> = (0..count).map(|n| tile(screen, (n, count), (900.0, 1000.0))).collect();
            for (n, [x, y, w, h]) in all.iter().enumerate() {
                assert!(*x >= 0 && *y >= 0 && x + w <= 1920 && y + h <= 1080, "{count}");
                let apart = |o: &[i32; 4]| o[0] >= x + w || o[1] >= y + h;
                assert!(all[n + 1..].iter().all(apart), "{count}: {n}");
            }
        }
        // One without a size does not make the others vanish.
        assert_eq!(tile([0.0, 0.0, 100.0, 100.0], (0, 1), (0.0, 0.0)), [50, 50, 0, 0]);
    }

    /// Two windows of one app on two workspaces, and another app.
    fn three() -> Desk {
        let mut desk = desk(1);
        desk.open(told("other"), 0).unwrap();
        desk.act(&makiniri_ipc::Action::StepWorkspace { up: false }).unwrap();
        desk.open(told("app"), 0).unwrap();
        desk
    }

    #[test]
    fn only_the_windows_of_the_app_in_use_are_seen() {
        let mut desk = three();
        desk.show_app();
        let seen: Vec<_> = desk.drawn_on(0).iter().map(|(id, _)| *id).collect();
        assert_eq!((desk.in_overview(), seen), (true, vec![1, 3]));
        assert_eq!((desk.cards_on(0), desk.tiles_on(5)), (vec![], vec![]));
        desk.steer(Way::Left);
        assert_eq!(desk.focused(), Some(1));
        desk.steer(Way::Up);
        assert_eq!(desk.focused(), Some(1), "there is none before it");
        desk.steer(Way::Right);
        desk.steer(Way::Down);
        assert_eq!(desk.focused(), Some(3));
        desk.steer(Way::Go);
        assert!(!desk.in_overview());
        for _ in 0..2 {
            desk.show_app();
        }
        assert!(!desk.in_overview(), "asked twice, the desk is back");
        desk.show_app();
        desk.set_overview(true);
        assert_eq!(desk.drawn_on(0).len(), 3, "then all of them");
    }

    #[test]
    fn a_click_brings_one_to_the_front_and_nothing_happens_without_windows() {
        let mut desk = three();
        desk.show_app();
        let [x, y, w, h] = desk.drawn_on(0)[0].1;
        desk.pick(x + w / 2, y + h / 2);
        assert_eq!((desk.focused(), desk.in_overview()), (Some(1), false));
        let mut empty = desk.clone();
        for id in 1..=3 {
            empty.close(id);
        }
        empty.show_app();
        assert!(!empty.in_overview());
        // The last one of the app went away while they were shown.
        desk.focus(2);
        desk.show_app();
        desk.close(2);
        let left = desk.focused();
        desk.steer(Way::Right);
        assert_eq!((desk.tiles_on(0), desk.focused()), (vec![], left));
    }

    #[test]
    fn a_program_can_name_a_window_of_the_app() {
        let mut desk = three();
        let show = |id| makiniri_ipc::Action::ShowApp(id);
        assert_eq!(desk.act(&show(Some(2))), Ok(None));
        let seen = |desk: &Desk| desk.drawn_on(0).iter().map(|(id, _)| *id).collect::<Vec<_>>();
        assert_eq!((desk.in_overview(), seen(&desk)), (true, vec![2]));
        assert!(desk.act(&show(Some(9))).is_err());
        assert_eq!(desk.act(&show(Some(1))), Ok(None));
        assert_eq!((desk.in_overview(), seen(&desk)), (true, vec![1, 3]));
        assert_eq!(desk.act(&show(None)), Ok(None));
        assert!(!desk.in_overview(), "asked twice, the desk is back");
    }

    #[test]
    fn they_move_to_their_places() {
        let mut desk = three();
        desk.glide(0, false);
        let from = desk.shown_on(0)[0].1;
        desk.show_app();
        assert!(desk.glide(1000, false));
        assert_eq!(desk.seen_on(0)[1], (3, from), "it begins where it was");
        assert!(desk.is_small());
        assert!(desk.glide(1100, false));
        let (_, lines) = desk.rings(1100).0.pop().unwrap();
        assert!((1..115).contains(&lines[0].colour[3]), "{lines:?}");
        assert!(!desk.glide(1382, false));
        assert_eq!(desk.seen_on(0), desk.drawn_on(0));
        desk.steer(Way::Leave);
        assert!(desk.glide(2000, false) && desk.is_small());
        assert!(!desk.glide(2382, false) && !desk.is_small());
        assert_eq!(desk.seen_on(0), desk.shown_on(0));
    }
}

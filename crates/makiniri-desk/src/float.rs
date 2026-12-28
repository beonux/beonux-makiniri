// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! A window that floats over the strip, and windows that a person drags.
//!
//! A drag is what was true when it began: the window, its place and where
//! the pointer was. Each step is worked out from that, so that nothing
//! adds up on the way. A floating window moves and takes any size; a
//! window in a column only takes another width.

use crate::Desk;
use makiniri_layout::{Width, WindowId};

/// The golden share of the screen that a window popped out takes.
const SHARE: f64 = 0.618_034;
/// How far up or down a person takes a window out of its column to put it
/// away.
const FLICK: i32 = 144;
/// The least a person can drag a window to.
const LEAST: (f64, f64) = (144.0, 89.0);

/// A window that is dragged.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drag {
    window: u32,
    from: (f64, f64),
    area: [i32; 4],
    /// The edges that follow the pointer: -1 left or top, 1 right or
    /// bottom, 0 neither. With none, the whole window moves.
    edges: (i32, i32),
}

/// One edge of a length: where it starts now, and how long it is.
fn pull(start: i32, length: i32, edge: i32, by: f64, least: f64) -> (f64, f64) {
    let (start, length) = (f64::from(start), f64::from(length));
    let now = (length + f64::from(edge) * by).max(least.min(length));
    (if edge < 0 { start + length - now } else { start }, now)
}

impl Desk {
    /// Whether this window floats, and is on a workspace.
    pub(crate) fn floats(&self, id: u32) -> bool {
        self.homes().contains_key(&id) && !self.places().contains_key(&id)
    }

    /// Take a window out of its column and let it float in the middle of
    /// its screen, or put it back.
    pub(crate) fn pop_out(&mut self, id: u32) {
        self.set_full(id, false);
        let free = self.place_of(id).map(|(screen, _)| screen.free.map(f64::from));
        let Some(strip) = self.layout.strip_of(WindowId(id)) else {
            return;
        };
        strip.toggle_floating(WindowId(id));
        if let Some([x, y, w, h]) = free.filter(|_| strip.floats(WindowId(id))) {
            let (wide, high) = ((w * SHARE).round(), (h * SHARE).round());
            strip.resize_to(WindowId(id), wide, high);
            strip.move_to(
                WindowId(id),
                x + ((w - wide) / 2.0).round(),
                y + ((h - high) / 2.0).round(),
            );
        }
    }

    /// Put a floating window here.
    pub(crate) fn put(&mut self, id: u32, [x, y, w, h]: [i32; 4]) {
        self.layout.strip_of(WindowId(id)).into_iter().for_each(|strip| {
            strip.resize_to(WindowId(id), w.into(), h.into());
            strip.move_to(WindowId(id), x.into(), y.into());
        });
    }

    pub(crate) fn is_pinned(&self, id: u32) -> bool {
        self.layout.is_pinned(WindowId(id))
    }

    /// Keep a window at one side while the others scroll, or let it scroll
    /// with them again.
    pub(crate) fn pin(&mut self, id: u32) {
        self.set_full(id, false);
        let pinned = self.is_pinned(id);
        if let Some(strip) = self.layout.strip_of(WindowId(id)) {
            if pinned {
                strip.unpin();
            } else {
                strip.pin(WindowId(id));
            }
        }
    }

    /// A person takes hold of a window at this point, by `edges` or, with
    /// none, by the whole of it. Of a window in a column only the sides can
    /// be held, or the whole to flick it off the strip.
    pub fn hold(&mut self, window: u32, from: (f64, f64), edges: (i32, i32)) -> Option<Drag> {
        let held = !self.overview && !self.is_pinned(window);
        let (_, area) = self.place_of(window).filter(|_| held)?;
        let edges = match edges {
            (0, 0) => edges,
            _ if self.floats(window) => edges,
            (0, _) => return None,
            (side, _) => (side, 0),
        };
        self.focus(window);
        Some(Drag {
            window,
            from,
            area,
            edges,
        })
    }

    /// The pointer is here now.
    pub fn drag(&mut self, drag: &Drag, to: (f64, f64)) {
        let id = WindowId(drag.window);
        let floats = self.floats(drag.window);
        let Some(strip) = self.layout.strip_of(id) else { return };
        // Whole units, so that a window that moves keeps its size.
        let (by_x, by_y) = ((to.0 - drag.from.0).round(), (to.1 - drag.from.1).round());
        #[allow(clippy::cast_possible_truncation)] // a screen's units fit an i32
        if !floats && drag.edges == (0, 0) {
            self.lifted = Some((drag.window, by_y as i32));
            return;
        }
        let [x, y, w, h] = drag.area;
        if drag.edges == (0, 0) {
            return strip.move_to(id, f64::from(x) + by_x, f64::from(y) + by_y);
        }
        let (x, w) = pull(x, w, drag.edges.0, by_x, LEAST.0);
        if !floats {
            return strip.set_width(id, Width::Fixed(w));
        }
        let (y, h) = pull(y, h, drag.edges.1, by_y, LEAST.1);
        strip.resize_to(id, w, h);
        strip.move_to(id, x, y);
    }

    /// The person let go. A window far enough off the strip is put away, any
    /// other is back in its column.
    pub fn let_go(&mut self) {
        if let Some((id, _)) = self.lifted.take().filter(|(_, by)| by.abs() >= FLICK) {
            self.put_away(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::desk::tests::{desk, told};
    use makiniri_ipc::Action;

    #[test]
    fn a_window_pops_out_to_the_golden_middle_and_back() {
        let mut desk = desk(1);
        let id = desk.focused().unwrap();
        let before = desk.place_of(id).unwrap().1;
        let act = |desk: &mut crate::Desk| {
            desk.act(&Action::WindowAction {
                id: id.into(),
                name: "pop_out".into(),
            })
        };
        assert_eq!(desk.mark(id).offers[1][1], "Pop Out");
        act(&mut desk).unwrap();
        assert!(desk.floats(id));
        assert_eq!(desk.mark(id).offers[1][1], "Put Back");
        let (screen, [x, y, w, h]) = desk.place_of(id).unwrap();
        let [left, top, wide, high] = screen.free;
        assert!((f64::from(w) - f64::from(wide) * 0.618).abs() < 1.0);
        assert!((f64::from(h) - f64::from(high) * 0.618).abs() < 1.0);
        assert!(((x - left) * 2 + w - wide).abs() <= 2 && ((y - top) * 2 + h - high).abs() <= 2);
        act(&mut desk).unwrap();
        assert!(!desk.floats(id));
        assert_eq!(desk.place_of(id).unwrap().1[1], before[1]);
        assert_eq!(desk.place_of(id).unwrap().1[3], before[3]);
        // The key without a window named, and a window that is away.
        desk.act(&Action::Float(None)).unwrap();
        assert!(desk.floats(id));
        desk.put_away(id);
        assert!(!desk.floats(id));
        desk.pop_out(id);
        assert_eq!(desk.away(), [id]);
        assert!(desk.act(&Action::Float(Some(99))).is_err());
    }

    #[test]
    fn a_window_is_pinned_and_let_go() {
        let mut desk = desk(1);
        let first = desk.focused().unwrap();
        let names = |desk: &crate::Desk| desk.mark(first).offers.iter().map(|o| o[1]).collect::<Vec<_>>();
        assert_eq!(
            names(&desk),
            ["Pin to Strip", "Pop Out", "Yield to Background", "Dismiss"]
        );
        for n in 0..4 {
            desk.open(told(&n.to_string()), 0).unwrap();
        }
        let pin = Action::WindowAction {
            id: first.into(),
            name: "pin".into(),
        };
        desk.act(&pin).unwrap();
        assert_eq!(names(&desk), ["Unpin", "Yield to Background", "Dismiss"]);
        let place = desk.place_of(first).unwrap().1;
        for id in 2..6 {
            desk.focus(id);
            assert_eq!(desk.place_of(first).unwrap().1, place, "it stays");
        }
        assert_eq!(desk.hold(first, (0.0, 0.0), (0, 0)), None);
        desk.act(&pin).unwrap();
        assert!(desk.places().contains_key(&first));
        desk.pin(99);
    }

    #[test]
    fn a_floating_window_follows_the_pointer() {
        let mut desk = desk(1);
        let id = desk.focused().unwrap();
        desk.pop_out(id);
        let [x, y, w, h] = desk.place_of(id).unwrap().1;
        let drag = desk.hold(id, (500.0, 500.0), (0, 0)).unwrap();
        for (to, place) in [((510.4, 479.6), [x + 10, y - 20, w, h]), ((500.0, 500.0), [x, y, w, h])] {
            desk.drag(&drag, to);
            assert_eq!(desk.place_of(id).unwrap().1, place);
        }
        let drag = desk.hold(id, (0.0, 0.0), (-1, 1)).unwrap();
        desk.drag(&drag, (30.0, 40.0));
        assert_eq!(desk.place_of(id).unwrap().1, [x + 30, y, w - 30, h + 40]);
        desk.drag(&drag, (9000.0, -9000.0));
        assert_eq!(desk.place_of(id).unwrap().1, [x + w - 144, y, 144, 89]);
        desk.close(id);
        desk.drag(&drag, (0.0, 0.0));
        assert_eq!(desk.place_of(id), None);
    }

    #[test]
    fn a_window_is_flicked_off_the_strip() {
        let mut desk = desk(1);
        let id = desk.focused().unwrap();
        let [x, y, w, h] = desk.place_of(id).unwrap().1;
        for (by, away) in [(143, false), (-144, true)] {
            let drag = desk.hold(id, (9.0, 200.0), (0, 0)).unwrap();
            desk.drag(&drag, (50.0, 200.0 + f64::from(by)));
            assert_eq!(desk.place_of(id).unwrap().1, [x, y + by, w, h]);
            desk.let_go();
            assert_eq!(desk.away().contains(&id), away, "{by}");
        }
        desk.focus(id);
        assert_eq!(desk.place_of(id).unwrap().1, [x, y, w, h]);
        desk.let_go();
        assert_eq!(desk.away(), Vec::<u32>::new());
    }

    #[test]
    fn a_window_in_a_column_only_takes_another_width() {
        let mut desk = desk(1);
        let id = desk.focused().unwrap();
        let [x, y, w, h] = desk.place_of(id).unwrap().1;
        assert_eq!(desk.hold(id, (0.0, 0.0), (0, 1)), None);
        let other = desk.open(told("other"), 0).unwrap();
        desk.focus(id);
        let drag = desk.hold(id, (0.0, 0.0), (1, 1)).unwrap();
        desk.drag(&drag, (-50.0, 70.0));
        let now = desk.place_of(id).unwrap().1;
        assert_eq!((now[1], now[2], now[3]), (y, w - 50, h), "{x}");
        desk.set_overview(true);
        assert_eq!(desk.hold(other, (0.0, 0.0), (1, 0)), None);
    }
}

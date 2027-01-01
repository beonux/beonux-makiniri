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
use std::collections::BTreeMap;

/// The golden share of the screen that a window popped out takes.
const SHARE: f64 = 0.618_034;
/// How far a person takes a window out of its column for it to leave.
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
    /// Held by the title bar that the program draws, without a key.
    by_bar: bool,
}

/// A window that a person holds out of its column, and how far.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Lift {
    drag: Drag,
    by: (i32, i32),
}

impl Lift {
    /// How far this window is from its place.
    pub(crate) fn of(self, window: u32) -> Option<(i32, i32)> {
        (self.drag.window == window).then_some(self.by)
    }
}

/// One edge of a length: where it starts now, and how long it is.
fn pull(start: i32, length: i32, edge: i32, by: f64, least: f64) -> (f64, f64) {
    let (start, length) = (f64::from(start), f64::from(length));
    let now = (length + f64::from(edge) * by).max(least.min(length));
    (if edge < 0 { start + length - now } else { start }, now)
}

/// The size of a window popped out in this room: the golden share of its
/// width, and itself golden. In a low room it is smaller, so that a border
/// of the room stays free above and below.
fn golden(wide: f64, high: f64) -> (f64, f64) {
    let most = high * (1.0 - SHARE.powi(3)) / SHARE;
    let wide = (wide * SHARE).min(most).round();
    (wide, (wide * SHARE).round())
}

impl Desk {
    /// Whether this window floats, and is on a workspace.
    #[must_use]
    pub fn floats(&self, id: u32) -> bool {
        self.homes().contains_key(&id) && !self.places().contains_key(&id)
    }

    /// Take a window out of its column and let it float in the middle of
    /// its screen, or put it back.
    pub(crate) fn pop_out(&mut self, id: u32) {
        self.forget_squeeze(id);
        self.set_full(id, false);
        let free = self.place_of(id).map(|(screen, _)| screen.free.map(f64::from));
        let Some(strip) = self.layout.strip_of(WindowId(id)) else {
            return;
        };
        strip.toggle_floating(WindowId(id));
        if let Some([x, y, w, h]) = free.filter(|_| strip.floats(WindowId(id))) {
            let (wide, high) = golden(w, h);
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
        self.let_scroll(id);
        if pinned {
            return;
        }
        // Only now: beside a window in view the others have less room.
        let widths = self.column_widths();
        let Some(strip) = self.layout.strip_of(WindowId(id)) else {
            return;
        };
        strip.pin(WindowId(id));
        // Of a dialog it is the window that it belongs to.
        let now: Vec<_> = strip.pinned().into_iter().map(|(WindowId(id), _)| id).collect();
        for id in &now {
            let kept = self.kept.entry(*id);
            kept.and_modify(|kept| kept.wide = widths.get(id).copied());
        }
    }

    /// How wide each window in a column is.
    fn column_widths(&self) -> BTreeMap<u32, i32> {
        let in_columns = self.windows.keys().filter(|id| !self.floats(**id));
        let places = in_columns.filter_map(|id| self.place_of(*id).map(|(_, place)| (*id, place[2])));
        places.collect()
    }

    /// The window in view on the strip of this one scrolls with the others
    /// again, as wide as it was before.
    fn let_scroll(&mut self, id: u32) {
        let Some(strip) = self.layout.strip_of(WindowId(id)) else {
            return;
        };
        let Some((old, _)) = strip.pinned() else { return };
        strip.unpin();
        if let Some(wide) = self.kept.get_mut(&old.0).and_then(|kept| kept.wide.take()) {
            strip.set_width(old, Width::Fixed(wide.into()));
        }
    }

    /// A person takes hold of a window at this point, by `edges` or, with
    /// none, by the whole of it. Of a window in a column only the sides can
    /// be held, or the whole to flick it off the strip.
    pub fn hold(&mut self, window: u32, from: (f64, f64), edges: (i32, i32)) -> Option<Drag> {
        let held = !self.overview && !self.is_pinned(window);
        let (_, area) = self.place_of(window).filter(|_| held)?;
        let edges = drag_edges(edges, self.floats(window))?;
        self.focus(window);
        Some(Drag {
            window,
            from,
            area,
            edges,
            by_bar: false,
        })
    }

    /// The same, by the title bar or an edge that the program draws.
    pub fn hold_by_bar(&mut self, window: u32, from: (f64, f64), edges: (i32, i32)) -> Option<Drag> {
        let drag = self.hold(window, from, edges)?;
        Some(Drag { by_bar: true, ..drag })
    }

    /// The pointer is here now.
    pub fn drag(&mut self, drag: &Drag, to: (f64, f64)) {
        self.forget_squeeze(drag.window);
        let id = WindowId(drag.window);
        let floats = self.floats(drag.window);
        let Some(strip) = self.layout.strip_of(id) else { return };
        // Whole units, so that a window that moves keeps its size.
        let delta = ((to.0 - drag.from.0).round(), (to.1 - drag.from.1).round());
        if !floats && drag.edges == (0, 0) {
            self.lifted = Some(make_lift(drag, delta));
            return;
        }
        apply_drag(strip, id, drag, delta, floats);
    }

    /// The person let go. A window far enough off the strip is put away or,
    /// held by its own title bar, floats where it was let go. Any other is
    /// back in its column.
    pub fn let_go(&mut self) {
        let far = |lift: &Lift| lift.by.0.abs().max(lift.by.1.abs()) >= FLICK;
        match self.lifted.take().filter(far) {
            Some(Lift { drag, by }) if drag.by_bar => self.drop_here(&drag, by),
            Some(Lift { drag, .. }) => self.put_away(drag.window),
            None => {}
        }
    }

    /// Let a window float with the pointer on the same part of its title bar,
    /// and all of it on the screen.
    fn drop_here(&mut self, drag: &Drag, by: (i32, i32)) {
        self.pop_out(drag.window);
        let Some((screen, [_, _, w, h])) = self.place_of(drag.window) else {
            return;
        };
        let [left, top, wide, high] = screen.free;
        let [x, y, was, _] = drag.area;
        let share = (drag.from.0 - f64::from(x)) / f64::from(was.max(1));
        #[allow(clippy::cast_possible_truncation)] // a screen's units fit an i32
        let x = (drag.from.0 - share * f64::from(w)).round() as i32 + by.0;
        let inside = |at: i32, start: i32, room: i32| at.min(start + room).max(start);
        let place = [inside(x, left, wide - w), inside(y + by.1, top, high - h), w, h];
        self.put(drag.window, place);
    }
}

#[allow(clippy::cast_possible_truncation)] // a screen's units fit an i32
fn make_lift(drag: &Drag, (by_x, by_y): (f64, f64)) -> Lift {
    let across = if drag.by_bar { by_x as i32 } else { 0 };
    Lift {
        drag: *drag,
        by: (across, by_y as i32),
    }
}

fn drag_edges(edges: (i32, i32), floats: bool) -> Option<(i32, i32)> {
    match edges {
        (0, 0) => Some(edges),
        _ if floats => Some(edges),
        (0, _) => None,
        (side, _) => Some((side, 0)),
    }
}

fn apply_drag(strip: &mut makiniri_layout::Strip, id: WindowId, drag: &Drag, (by_x, by_y): (f64, f64), floats: bool) {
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

#[cfg(test)]
mod tests {
    use crate::desk::tests::{desk, told};
    use makiniri_ipc::Action;

    #[test]
    fn a_window_that_pops_out_is_golden_in_every_room() {
        assert_eq!(super::golden(1920.0, 985.0), (1187.0, 734.0));
        assert_eq!(super::golden(1080.0, 1800.0), (667.0, 412.0));
        // A very wide screen would leave no room above and below.
        assert_eq!(super::golden(3440.0, 1385.0), (1712.0, 1058.0));
    }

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
        assert_eq!(desk.mark(id).offers[0][1], "Width");
        act(&mut desk).unwrap();
        assert!(desk.floats(id));
        assert_eq!(desk.mark(id).offers[0][1], "Put back");
        let (screen, [x, y, w, h]) = desk.place_of(id).unwrap();
        let [left, top, wide, high] = screen.free;
        assert!((f64::from(w) * 0.618 - f64::from(h)).abs() < 1.0);
        assert!(w <= wide && h < high);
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
        assert_eq!(names(&desk), ["Width", "Keep in view", "Hide", "Close"]);
        for n in 0..4 {
            desk.open(told(&n.to_string()), 0).unwrap();
        }
        let pin = Action::WindowAction {
            id: first.into(),
            name: "pin".into(),
        };
        desk.act(&pin).unwrap();
        assert_eq!(names(&desk), ["Let it scroll", "Hide", "Close"]);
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
    fn a_window_that_was_kept_in_view_is_as_wide_as_before() {
        let mut desk = desk(1);
        let first = desk.focused().unwrap();
        let second = desk.open(told("b"), 0).unwrap();
        let before = desk.column_widths();
        for _ in 0..2 {
            desk.pin(first);
            assert!(desk.place_of(first).unwrap().1[2] < before[&first]);
            desk.pin(first);
            assert_eq!(desk.column_widths(), before);
        }
        // Another one takes its place.
        desk.pin(first);
        desk.pin(second);
        assert!(desk.is_pinned(second));
        desk.pin(second);
        assert_eq!(desk.column_widths(), before);
    }

    #[test]
    fn a_window_that_floated_goes_to_a_column_after_it_was_kept_in_view() {
        let mut desk = desk(1);
        let id = desk.focused().unwrap();
        desk.pop_out(id);
        desk.pin(id);
        desk.pin(id);
        assert!(!desk.is_pinned(id) && !desk.floats(id));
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

    fn check_title_bar_drop(desk: &mut crate::Desk, id: u32, screen: [i32; 4], by: (i32, i32), whole: bool) {
        let [x, y, w, _] = desk.place_of(id).unwrap().1;
        let from = (f64::from(x) + f64::from(w) / 2.0, f64::from(y + 10));
        let drag = desk.hold_by_bar(id, from, (0, 0)).unwrap();
        let to = (from.0 + f64::from(by.0), from.1 + f64::from(by.1));
        desk.drag(&drag, to);
        desk.let_go();
        assert!(desk.floats(id), "{by:?}");
        assert_eq!(desk.away(), Vec::<u32>::new());
        let [nx, ny, nw, nh] = desk.place_of(id).unwrap().1;
        assert!(nx >= screen[0] && nx + nw <= screen[0] + screen[2]);
        assert!(ny >= screen[1] && ny + nh <= screen[1] + screen[3]);
        if !whole {
            let middle = to.0 - f64::from(nw) / 2.0;
            let most = f64::from(screen[0] + screen[2] - nw);
            let there = middle.max(f64::from(screen[0])).min(most);
            assert!((f64::from(nx) - there).abs() <= 1.0, "{nx} {there}");
            assert_eq!(ny, y + by.1);
        }
        desk.pop_out(id);
    }

    #[test]
    fn a_window_dragged_by_its_title_bar_floats_where_it_is_let_go() {
        let mut desk = desk(1);
        let id = desk.focused().unwrap();
        let [x, y, w, h] = desk.place_of(id).unwrap().1;
        let screen = desk.place_of(id).unwrap().0.free;
        let from = (f64::from(x + w / 2), f64::from(y + 10));
        // Not far enough: it follows the pointer, and goes back.
        let drag = desk.hold_by_bar(id, from, (0, 0)).unwrap();
        desk.drag(&drag, (from.0 - 100.0, from.1 + 143.0));
        assert_eq!(desk.place_of(id).unwrap().1, [x - 100, y + 143, w, h]);
        desk.let_go();
        assert_eq!(desk.place_of(id).unwrap().1, [x, y, w, h]);
        assert!(!desk.floats(id));
        // Far enough down, across, or off the screen: never away.
        for (by, whole) in [
            ((0, 150), false),
            ((150, 0), false),
            ((400, 60), false),
            ((9000, -9000), true),
        ] {
            check_title_bar_drop(&mut desk, id, screen, by, whole);
        }
        // Its edges size it, and a window that closes meanwhile is gone.
        assert_eq!(desk.hold_by_bar(id, from, (0, 1)), None);
        let drag = desk.hold_by_bar(id, from, (0, 0)).unwrap();
        desk.drag(&drag, (from.0, from.1 + 200.0));
        desk.close(id);
        desk.let_go();
        assert_eq!(desk.place_of(id), None);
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

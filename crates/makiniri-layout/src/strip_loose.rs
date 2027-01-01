// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Windows that float over a workspace's columns: dialogs, and any
//! window the person takes out of the columns. Written from what they
//! have to do, for the Beonux window manager (plan D35).
//!
//! **Data.** A strip keeps its floating windows from bottom to top, each
//! with its place in whole units of 1/256 point (`makiniri_rules`) and
//! the window it belongs to, if any. When the focus is on the floating
//! windows, it is on the top one.
//!
//! **Invariants.** A floating window that fits lies whole within the
//! strip's area, and one that does not starts at the area's edge, so its
//! title bar can always be reached. A dialog is on the strip of the window
//! it belongs to, and above it: they move and are put away together. Floating windows never move a column.

use makiniri_rules::{LIMIT, UNITS, centred, within};

use super::{Column, Rect, Strip, Width, WindowId};

/// A place in whole units.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Spot {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

/// Points as units, the nearest one; anything beyond the limit is at it.
pub(super) fn units(points: f64) -> i32 {
    let limit = f64::from(LIMIT);
    #[expect(clippy::cast_possible_truncation, reason = "within LIMIT, an i32")]
    let whole = (points * f64::from(UNITS)).round().clamp(-limit, limit) as i32;
    whole
}

pub(super) fn points(units: i32) -> f64 {
    f64::from(units) / f64::from(UNITS)
}

/// The same share of `is` free units as `off` is of `was`; `off` itself
/// when nothing was free.
/// Where something goes that is this long at `at`, when the room from `from`
/// on that `was` so long goes on from `to` and `is` as long.
fn carried((at, size): (i32, i32), (from, was): (i32, i32), (to, is): (i32, i32), other: bool) -> i32 {
    if at == centred(size, from, was) {
        return centred(size, to, is);
    }
    let off = at - from;
    to + if other { share(off, was - size, is - size) } else { off }
}

fn share(off: i32, was: i32, is: i32) -> i32 {
    if was <= 0 {
        return off;
    }
    let whole = i64::from(off) * i64::from(is.max(0)) / i64::from(was);
    i32::try_from(whole).unwrap_or(0)
}

impl Spot {
    fn of(r: Rect) -> Self {
        Self {
            x: units(r.x),
            y: units(r.y),
            w: units(r.w).max(UNITS),
            h: units(r.h).max(UNITS),
        }
    }

    fn rect(self) -> Rect {
        Rect {
            x: points(self.x),
            y: points(self.y),
            w: points(self.w),
            h: points(self.h),
        }
    }

    /// The same size, moved the least so that it lies within `area`.
    fn inside(self, area: Self) -> Self {
        Self {
            x: within(self.x, self.w, area.x, area.w),
            y: within(self.y, self.h, area.y, area.h),
            ..self
        }
    }

    /// The same size, in the middle of `over`.
    fn amid(self, over: Self) -> Self {
        Self {
            x: centred(self.w, over.x, over.w),
            y: centred(self.h, over.y, over.h),
            ..self
        }
    }
}

/// A floating window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Loose {
    window: WindowId,
    /// The window it belongs to: a dialog's program window.
    parent: Option<WindowId>,
    spot: Spot,
    /// Whether it is behind the columns: it covered the window in use there,
    /// and has not been used since.
    pub(super) behind: bool,
}

impl Loose {
    pub(super) fn window(&self) -> WindowId {
        self.window
    }

    /// Where it is.
    pub(super) fn frame(&self) -> Rect {
        self.spot.rect()
    }

    /// A window of `size` over the middle of `over`, within `area`.
    pub(crate) fn new(window: WindowId, parent: Option<WindowId>, (w, h): (f64, f64), over: Rect, area: Rect) -> Self {
        let size = Spot::of(Rect { x: 0.0, y: 0.0, w, h });
        let spot = size.amid(Spot::of(over)).inside(Spot::of(area));
        Self {
            window,
            parent,
            spot,
            behind: false,
        }
    }
}

/// Windows that leave a strip together: a column, or none, and floating
/// windows, bottom to top.
#[derive(Clone, Debug, Default)]
pub(crate) struct Group {
    pub(crate) column: Option<Column>,
    pub(crate) loose: Vec<Loose>,
}

impl Group {
    /// Every window of the group.
    pub(crate) fn ids(&self) -> impl Iterator<Item = WindowId> + '_ {
        let tiled = self.column.iter().flat_map(|c| c.windows().iter().copied());
        tiled.chain(self.loose.iter().map(|l| l.window))
    }

    /// Forget `window`; its dialogs then belong to what it belonged to.
    pub(crate) fn forget(&mut self, window: WindowId) {
        forget(&mut self.loose, window);
        self.column.take_if(|c| c.windows() == [window]);
    }
}

/// Take `window` out of `loose` and give its dialogs to its own parent.
fn forget(loose: &mut Vec<Loose>, window: WindowId) {
    let found = loose.iter().position(|l| l.window == window);
    let parent = found.and_then(|at| loose.remove(at).parent);
    loose
        .iter_mut()
        .filter(|l| l.parent == Some(window))
        .for_each(|l| l.parent = parent);
}

impl Strip {
    /// Float a new window of `size` over the middle of `parent`, or of
    /// the area when it has none here. It takes the strip's focus.
    pub(crate) fn float_new(&mut self, window: WindowId, parent: Option<WindowId>, size: (f64, f64)) {
        let over = parent.and_then(|p| self.frames().into_iter().find(|(w, _)| *w == p));
        let over = over.map_or_else(|| self.room(), |(_, frame)| frame);
        let mut new = Loose::new(window, parent, size, over, self.viewport);
        new.spot = self.held(new.spot);
        self.loose.push(new);
        self.on_loose = true;
    }

    /// Whether the focus is on the floating windows; always when there is
    /// nothing else.
    #[must_use]
    pub fn on_loose(&self) -> bool {
        !self.loose.is_empty() && (self.on_loose || self.columns.is_empty())
    }

    /// The column a command for columns acts on; none while a floating
    /// window has the focus, so no command moves what lies behind it.
    pub(super) fn column_in_use(&mut self) -> Option<&mut super::Column> {
        let tiled = !self.on_loose();
        self.columns.get_mut(self.focus).filter(|_| tiled)
    }

    /// Whether `window` floats here.
    #[must_use]
    pub fn floats(&self, window: WindowId) -> bool {
        self.loose.iter().any(|l| l.window == window)
    }

    /// The floating windows, bottom to top.
    pub(super) fn loose_ids(&self) -> impl Iterator<Item = WindowId> + '_ {
        self.loose.iter().map(|l| l.window)
    }

    /// The top floating window, when the focus is on them.
    pub(super) fn focused_loose(&self) -> Option<WindowId> {
        self.loose.last().filter(|_| self.on_loose()).map(|l| l.window)
    }

    /// Call `each` with every floating window's frame, bottom to top.
    pub(super) fn each_loose(&self, mut each: impl FnMut(WindowId, Rect)) {
        self.loose.iter().for_each(|l| each(l.window, l.spot.rect()));
    }

    /// Move the focus from the columns to the floating windows, or back;
    /// it stays when there is nothing on the other side.
    pub fn switch_layer(&mut self) {
        let top = self.loose.last().map(Loose::window);
        match top.filter(|_| !self.on_loose()) {
            Some(top) => self.raise(top),
            None => self.on_loose = false,
        }
        self.uncover();
    }

    /// Bring a floating window and its dialogs above the others and focus
    /// the top one of them: a program waits for its dialog.
    pub(super) fn raise(&mut self, window: WindowId) {
        if self.floats(window) {
            let mut family = self.take_loose(window);
            for l in &mut family {
                l.behind = false;
            }
            self.loose.append(&mut family);
            self.on_loose = true;
        }
    }

    /// Take out `window`, if it floats, and every dialog that belongs to
    /// it, and to those, in their order. A dialog is always above its
    /// parent, so one pass finds them all.
    fn take_loose(&mut self, window: WindowId) -> Vec<Loose> {
        let mut family = vec![window];
        let (out, kept) = std::mem::take(&mut self.loose).into_iter().partition(|l: &Loose| {
            let belongs = l.window == window || l.parent.is_some_and(|p| family.contains(&p));
            if belongs {
                family.push(l.window);
            }
            belongs
        });
        self.loose = kept;
        out
    }

    /// `window` closed: it floats no more, and its dialogs belong to what
    /// it belonged to.
    pub(super) fn forget_loose(&mut self, window: WindowId) {
        forget(&mut self.loose, window);
    }

    /// Put a floating window at `x`, `y`, within the area.
    pub fn move_to(&mut self, window: WindowId, x: f64, y: f64) {
        self.place(window, |r| Rect { x, y, ..r });
    }

    /// Give a floating window this size, within the area.
    pub fn resize_to(&mut self, window: WindowId, w: f64, h: f64) {
        self.place(window, |r| Rect { w, h, ..r });
    }

    /// Put a floating window at this place, wherever that is.
    pub(super) fn put_loose(&mut self, window: WindowId, frame: Rect) {
        let mut all = self.loose.iter_mut();
        all.find(|l| l.window == window)
            .into_iter()
            .for_each(|l| l.spot = Spot::of(frame));
    }

    /// The same size, moved the least so that it lies on the screens.
    fn held(&self, spot: Spot) -> Spot {
        let area = self.viewport;
        let on = spot.inside(Spot::of(area));
        if self.crosses() {
            let (y, h) = self.band(points(on.x), points(on.w));
            return Spot { y: spot.y, ..on }.inside(Spot::of(Rect { y, h, ..area }));
        }
        on
    }

    fn place(&mut self, window: WindowId, to: impl FnOnce(Rect) -> Rect) {
        if self.is_pinned(window) {
            return;
        }
        if let Some(at) = self.loose.iter().position(|l| l.window == window) {
            self.loose[at].spot = self.held(Spot::of(to(self.loose[at].spot.rect())));
        }
        self.uncover();
    }

    /// The area changed from `old`: each floating window keeps its place
    /// from the area's corner, within the new area. When both sides
    /// changed, the screen has another scale or resolution, and a window
    /// keeps the shares of free space around it, so at an edge stays at the
    /// edge. In the middle always stays in the middle: a window that opens
    /// before a bar has its space is where it would be after it.
    /// Where the strip runs through several screens, each stays where it is.
    pub(super) fn reframe_loose(&mut self, old: Rect) {
        if self.crosses() {
            for at in 0..self.loose.len() {
                self.loose[at].spot = self.held(self.loose[at].spot);
            }
        } else {
            self.carry_loose(old);
        }
    }

    fn carry_loose(&mut self, old: Rect) {
        let (from, to) = (Spot::of(old), Spot::of(self.viewport));
        for l in &mut self.loose {
            let other = from.w != to.w && from.h != to.h;
            let side = |at, size, was, is| carried((at, size), was, is, other);
            let moved = Spot {
                x: side(l.spot.x, l.spot.w, (from.x, from.w), (to.x, to.w)),
                y: side(l.spot.y, l.spot.h, (from.y, from.h), (to.y, to.h)),
                ..l.spot
            };
            l.spot = moved.inside(to);
        }
    }

    /// Take a tiled window out of the columns, or put a floating one into
    /// them, as wide as it is, right of the focus. It has the focus after.
    pub fn toggle_floating(&mut self, window: WindowId) {
        let frame = self.frames().into_iter().find(|(w, _)| *w == window);
        let Some((_, frame)) = frame else { return };
        if self.floats(window) {
            self.loose.retain(|l| l.window != window);
            self.settle_pin();
            self.on_loose = false;
            self.put(Column::single(window, Width::Fixed(frame.w)));
            return;
        }
        self.close_tile(window);
        let spot = self.held(Spot::of(frame));
        // Below its own dialogs, which stay above it.
        let at = self.loose.iter().position(|l| l.parent == Some(window));
        let (parent, at) = (None, at.unwrap_or(self.loose.len()));
        let behind = false;
        self.loose.insert(
            at,
            Loose {
                window,
                parent,
                spot,
                behind,
            },
        );
        self.raise(window);
    }

    /// Take `window` out with the window it belongs to and every dialog of
    /// that one, so they are never apart. A tiled one leaves in a column
    /// of its own, as wide as it was.
    pub(crate) fn take_group(&mut self, window: WindowId) -> Group {
        let window = self.owner(window);
        let loose = self.take_loose(window);
        self.settle_pin();
        let column = self.set_aside(window).map(|(_, column, _)| column);
        self.uncover();
        Group { column, loose }
    }

    /// Take out what has the focus: a floating window with the window it
    /// belongs to and all its dialogs, or the whole focused column with
    /// the dialogs that belong to it.
    pub(crate) fn take_focus(&mut self) -> Group {
        if let Some(window) = self.focused_loose() {
            return self.take_group(window);
        }
        let column = self.take_focused();
        let windows: Vec<WindowId> = column.iter().flat_map(|c| c.windows().iter().copied()).collect();
        let loose = windows.into_iter().flat_map(|w| self.take_loose(w)).collect();
        self.uncover();
        Group { column, loose }
    }

    /// The window at the start of the line `window` belongs to: itself,
    /// unless it is a dialog.
    pub(crate) fn owner(&self, mut window: WindowId) -> WindowId {
        while let Some(parent) = self.loose.iter().find(|l| l.window == window).and_then(|l| l.parent) {
            window = parent;
        }
        window
    }

    /// Put a group in: its column right of the focus, its floating
    /// windows on top, within the area. It has the focus after.
    pub(crate) fn put_group(&mut self, Group { column, loose }: Group, from: Rect) {
        self.on_loose = !loose.is_empty() || (self.on_loose && column.is_none());
        let kept = std::mem::replace(&mut self.loose, loose);
        self.reframe_loose(from);
        for l in &mut self.loose {
            l.behind = false;
        }
        self.loose.splice(0..0, kept);
        if let Some(column) = column {
            self.put(column);
        }
        self.uncover();
    }

    /// The floating windows' invariants.
    pub(super) fn check_loose(&self) -> Result<(), String> {
        for (at, l) in self.loose.iter().enumerate() {
            if !self.is_pinned(l.window) && l.spot != self.held(l.spot) {
                return Err(format!("floating window {} is out of its area", l.window.0));
            }
            let below = |p| self.locate(p).is_some() || self.loose[..at].iter().any(|b| b.window == p);
            if l.parent.is_some_and(|p| !below(p)) {
                return Err(format!("dialog {} is not above its window", l.window.0));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "strip_loose_tests.rs"]
mod tests;

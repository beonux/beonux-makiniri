// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Which surface lies under a point, and who gets the keyboard focus.

use crate::{bars::in_front, input::Under, wm::Wm};
use smithay::{
    desktop::{WindowSurfaceType, layer_map_for_output},
    output::Output,
    reexports::wayland_server::protocol::wl_surface::WlSurface,
    utils::{Logical, Point, SERIAL_COUNTER},
    wayland::shell::wlr_layer::Layer,
};
use std::time::Instant;

impl Wm {
    /// A click gives the focus, unless the screen is locked.
    pub fn clicked(&mut self, at: Point<f64, Logical>) {
        if self.locked.state.hides() {
            return;
        }
        let under = self.under(at);
        #[allow(clippy::cast_possible_truncation)] // a screen's units fit an i32
        let (x, y) = (at.x as i32, at.y as i32);
        if self.desk.is_piece(x, y) {
            self.desk.set_aside(false);
            self.dirty = true;
            return self.give_focus();
        }
        if under.is_none() && self.desk.in_overview() {
            self.desk.pick(x, y);
            self.dirty = true;
            return self.give_focus();
        }
        if let Some((surface, _)) = under {
            self.clicked_surface(&surface, (x, y));
            self.dirty = true;
            self.give_focus();
        }
    }

    fn clicked_surface(&mut self, surface: &WlSurface, (x, y): (i32, i32)) {
        let root = crate::windows::root(surface);
        if let Some(id) = self.window_of(&root) {
            self.bar = None;
            self.desk.focus(id);
            return;
        }
        self.shell_used = Some(Instant::now());
        // A menu that takes no keys leaves them where they are: a
        // program that loses them during a click drops the click.
        if self.takes_keys(&root) {
            self.bar = Some(root);
        } else if self.gives_keys_back(&root) {
            self.bar = None;
            self.desk.use_screen_at(x, y);
        }
    }

    /// The surface at a point, front to back. While the screen is locked,
    /// only the lock's.
    pub fn under(&self, at: Point<f64, Logical>) -> Option<Under> {
        let output = self.output_at(at.into())?;
        let corner = output.current_location();
        if self.locked.state.hides() {
            return self.lock_under(&output, corner, at);
        }
        self.desktop_under(&output, corner, at)
    }

    fn desktop_under(&self, output: &Output, corner: Point<i32, Logical>, at: Point<f64, Logical>) -> Option<Under> {
        let front = self.front_bar_under(output, corner, at);
        if self.desk.in_overview() {
            return front;
        }
        front
            .or_else(|| {
                (!self.desk.is_aside())
                    .then(|| self.any_window_under(output, at))
                    .flatten()
            })
            .or_else(|| back_bar_under(output, corner, at))
    }

    fn front_bar_under(&self, output: &Output, corner: Point<i32, Logical>, at: Point<f64, Logical>) -> Option<Under> {
        bar_under(output, corner, at, Layer::Overlay)
            .or_else(|| bar_under(output, corner, at, Layer::Top).filter(|_| !self.is_full(output)))
    }

    fn any_window_under(&self, output: &Output, at: Point<f64, Logical>) -> Option<Under> {
        self.window_under(output, at, WindowSurfaceType::POPUP | WindowSurfaceType::SUBSURFACE)
            .or_else(|| self.window_under(output, at, WindowSurfaceType::ALL))
    }

    fn lock_under(&self, output: &Output, corner: Point<i32, Logical>, at: Point<f64, Logical>) -> Option<Under> {
        let surface = self.lock_surface(output)?.wl_surface();
        let from = at - corner.to_f64();
        let found = smithay::desktop::utils::under_from_surface_tree(surface, from, (0, 0), WindowSurfaceType::ALL);
        found.map(|(s, p)| (s, (p + corner).to_f64()))
    }

    fn window_under(&self, output: &Output, at: Point<f64, Logical>, kind: WindowSurfaceType) -> Option<Under> {
        self.windows_on(output)
            .into_iter()
            .rev()
            .find_map(|(id, [x, y, _, _])| {
                let window = self.windows.get(&id)?;
                let place = Point::from((x, y)) - window.geometry().loc;
                let (surface, p) = window.surface_under(at - place.to_f64(), kind)?;
                Some((surface, (p + place).to_f64()))
            })
    }

    /// A shortcut or a new window takes the keys out of a panel. A window that
    /// closes behind one does not: the next letter is meant for the panel.
    fn leave_panel(&mut self) {
        let has = self.desk.focused();
        let had = std::mem::replace(&mut self.had_focus, has);
        if has.is_some() && has != had && had.is_none_or(|id| self.windows.contains_key(&id)) {
            self.bar = None;
        }
    }

    /// The keyboard goes to the lock, else to a bar that takes it, else to
    /// the window with the focus.
    pub fn give_focus(&mut self) {
        self.leave_panel();
        let keyboard = self.keyboard.clone();
        let to = self.focus_target();
        // An open menu keeps the keys whatever is said here. One that was closed
        // must hear it: it would give the next key to the window below it, and
        // that may be the first letter of a password.
        if keyboard.current_focus() != to || keyboard.is_grabbed() {
            keyboard.set_focus(self, to, SERIAL_COUNTER.next_serial());
        }
    }

    fn focus_target(&self) -> Option<WlSurface> {
        if self.locked.state.hides() {
            return self
                .outputs()
                .iter()
                .find_map(|o| self.lock_surface(o))
                .map(|s| s.wl_surface().clone());
        }
        self.bar_with_keys().or_else(|| self.focused_window_surface())
    }

    fn focused_window_surface(&self) -> Option<WlSurface> {
        if self.desk.in_overview() || self.desk.is_aside() {
            return None;
        }
        let window = self.windows.get(&self.desk.focused()?)?;
        Some(window.toplevel()?.wl_surface().clone())
    }
}

fn bar_under(output: &Output, corner: Point<i32, Logical>, at: Point<f64, Logical>, layer: Layer) -> Option<Under> {
    let map = layer_map_for_output(output);
    in_front(&map, layer).into_iter().find_map(|l| {
        let place = map.layer_geometry(&l)?.loc + corner;
        let (surface, p) = l.surface_under(at - place.to_f64(), WindowSurfaceType::ALL)?;
        Some((surface, (p + place).to_f64()))
    })
}

fn back_bar_under(output: &Output, corner: Point<i32, Logical>, at: Point<f64, Logical>) -> Option<Under> {
    bar_under(output, corner, at, Layer::Bottom).or_else(|| bar_under(output, corner, at, Layer::Background))
}

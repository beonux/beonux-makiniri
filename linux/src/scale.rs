// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tell each program how large the screen it is on draws things, so that it
//! draws sharp. A program hears of its scale before its new size: one that
//! hears of them the other way round may draw a picture of the wrong size.
//! Tell it too which screen each of its surfaces is on: some ask how large
//! that screen is before they choose the size of a window.

use crate::wm::Wm;
use smithay::{
    desktop::{PopupManager, Window, layer_map_for_output, utils::with_surfaces_surface_tree},
    output::Output,
    reexports::wayland_server::protocol::wl_surface::WlSurface,
    wayland::{
        compositor::{SurfaceData, send_surface_state, with_states},
        fractional_scale::{FractionalScaleHandler, with_fractional_scale},
    },
};

/// Tell one surface, unless it knows.
fn tell(surface: &WlSurface, data: &SurfaceData, output: &Output) {
    output.enter(surface);
    tell_scale(surface, data, output);
}

fn tell_scale(surface: &WlSurface, data: &SurfaceData, output: &Output) {
    let scale = output.current_scale();
    with_fractional_scale(data, |f| f.set_preferred_scale(scale.fractional_scale()));
    send_surface_state(surface, data, scale.integer_scale(), output.current_transform());
}

/// Tell the bars of a screen.
pub fn tell_bars(output: &Output) {
    for layer in layer_map_for_output(output).layers() {
        layer.with_surfaces(|surface, data| tell(surface, data, output));
    }
}

/// Do this with each surface of a window and of its menus.
fn each_of(window: &Window, mut act: impl FnMut(&WlSurface, &SurfaceData)) {
    window.with_surfaces(&mut act);
    let Some(top) = window.toplevel() else { return };
    for (menu, _) in PopupManager::popups_for_surface(top.wl_surface()) {
        with_surfaces_surface_tree(menu.wl_surface(), &mut act);
    }
}

impl Wm {
    /// Tell every surface that a screen shows or will show.
    pub fn tell_scales(&self) {
        for output in self.outputs() {
            tell_bars(&output);
            if let Some(lock) = self.lock_surface(&output) {
                with_surfaces_surface_tree(lock.wl_surface(), |s, data| tell(s, data, &output));
            }
            for (id, window) in &self.windows {
                self.tell_window(&output, *id, window);
            }
        }
    }

    fn tell_window(&self, output: &Output, id: u32, window: &Window) {
        let on = self.desk.place_of(id).map(|(screen, _)| &screen.name);
        if on == Some(&output.name()) {
            each_of(window, |surface, data| tell(surface, data, output));
        } else if self.windows_on(output).iter().any(|(each, _)| *each == id) {
            // The edge between two screens cuts it. It is drawn for the one
            // with more of it, and hears that it is on both.
            each_of(window, |surface, _| output.enter(surface));
        } else {
            each_of(window, |surface, _| output.leave(surface));
        }
    }
}

impl FractionalScaleHandler for Wm {
    /// Before a new surface has a place, it hears of the screen with the
    /// pointer, where it will most likely open.
    fn new_fractional_scale(&mut self, surface: WlSurface) {
        let output = self.output_at(self.pointer());
        output.inspect(|output| with_states(&surface, |data| tell_scale(&surface, data, output)));
    }
}

// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tell each program how large the screen it is on draws things, so that it
//! draws sharp. A program hears of its scale before its new size: one that
//! hears of them the other way round may draw a picture of the wrong size.

use crate::wm::Wm;
use smithay::{
    desktop::{layer_map_for_output, utils::with_surfaces_surface_tree},
    output::Output,
    reexports::wayland_server::protocol::wl_surface::WlSurface,
    utils::Transform,
    wayland::{
        compositor::{SurfaceData, send_surface_state, with_states},
        fractional_scale::{FractionalScaleHandler, with_fractional_scale},
    },
};

/// Tell one surface, unless it knows.
fn tell(surface: &WlSurface, data: &SurfaceData, output: &Output) {
    let scale = output.current_scale();
    with_fractional_scale(data, |f| f.set_preferred_scale(scale.fractional_scale()));
    send_surface_state(surface, data, scale.integer_scale(), Transform::Normal);
}

/// Tell the bars of a screen.
pub fn tell_bars(output: &Output) {
    for layer in layer_map_for_output(output).layers() {
        layer.with_surfaces(|surface, data| tell(surface, data, output));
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
                let on = self.desk.place_of(*id).map(|(screen, _)| &screen.name);
                if on == Some(&output.name()) {
                    window.with_surfaces(|surface, data| tell(surface, data, &output));
                }
            }
        }
    }
}

impl FractionalScaleHandler for Wm {
    /// Before a new surface has a place, it hears of the screen with the
    /// pointer, where it will most likely open.
    fn new_fractional_scale(&mut self, surface: WlSurface) {
        let (x, y) = self.pointer();
        #[allow(clippy::cast_possible_truncation)] // a screen's units fit an i32
        let here = self.desk.screen_at(x as i32, y as i32);
        if let Some(output) = self.outputs().get(here) {
            with_states(&surface, |data| tell(&surface, data, output));
        }
    }
}

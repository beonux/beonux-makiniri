// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The bar, the dock, the wallpaper and everything else that is not a
//! window: surfaces that hold on to an edge of the screen.

use std::cell::Cell;

use crate::{draw::Eyes, kept::kept};
use crate::{
    named,
    presses::{AGENT, TOOL},
    typing,
    wm::Wm,
};
use smithay::{
    backend::renderer::utils::with_renderer_surface_state,
    desktop::{LayerMap, LayerSurface, PopupKind, WindowSurfaceType, layer_map_for_output},
    output::Output,
    reexports::wayland_server::{
        Resource,
        protocol::{wl_output::WlOutput, wl_surface::WlSurface},
    },
    wayland::{
        compositor::with_states,
        shell::{
            wlr_layer::{
                KeyboardInteractivity, Layer, LayerSurface as WlrLayerSurface, LayerSurfaceData, WlrLayerShellHandler,
                WlrLayerShellState,
            },
            xdg::PopupSurface,
        },
    },
};

impl Wm {
    /// Every output, left to right.
    pub fn outputs(&self) -> Vec<Output> {
        self.card
            .iter()
            .flat_map(|c| c.heads.iter().map(|h| h.output.clone()))
            .collect()
    }

    /// The output of a screen of the desk. The desk has its screens from the
    /// left to the right, and the card in the order they were connected.
    pub fn output_of(&self, screen: usize) -> Option<Output> {
        let screen = self.desk.screens().get(screen)?;
        self.outputs().into_iter().find(|o| o.name() == screen.name)
    }

    /// The output at this place of the desktop.
    #[allow(clippy::cast_possible_truncation)] // a screen's units fit an i32
    pub fn output_at(&self, (x, y): (f64, f64)) -> Option<Output> {
        self.output_of(self.desk.screen_at(x as i32, y as i32))
    }

    /// The windows of this screen, and where each is.
    pub fn windows_on(&self, output: &Output) -> Vec<(u32, [i32; 4])> {
        let name = output.name();
        let at = self.desk.screens().iter().position(|s| s.name == name);
        at.map(|at| self.desk.shown_on(at)).unwrap_or_default()
    }

    /// The windows of this screen as they are drawn: small in the
    /// overview, or on their way to a new place.
    pub fn drawn_on(&self, output: &Output) -> Vec<(u32, [i32; 4])> {
        let name = output.name();
        let at = self.desk.screens().iter().position(|s| s.name == name);
        at.map(|at| self.desk.seen_on(at)).unwrap_or_default()
    }

    /// The windows whose shadow falls on this screen, for these eyes.
    pub fn shades_on(&self, output: &Output, eyes: Eyes) -> Vec<u32> {
        let name = output.name();
        let at = self.desk.screens().iter().position(|s| s.name == name);
        let mut shades = at.map(|at| self.desk.shades_on(at)).unwrap_or_default();
        // The shadow of a window that is left out would show where it stands.
        shades.retain(|id| self.is_shown_to(eyes, *id));
        shades
    }

    /// Whether one window fills this screen, over the bars.
    pub fn is_full(&self, output: &Output) -> bool {
        if self.desk.in_overview() || self.desk.is_aside() {
            return false;
        }
        let name = output.name();
        let at = self.desk.screens().iter().position(|s| s.name == name);
        at.is_some_and(|at| self.desk.full_on(at).is_some())
    }

    /// Where the bar `surface` is: left, top, width and height.
    pub fn bar_area(&self, surface: &WlSurface) -> Option<[i32; 4]> {
        self.outputs().iter().find_map(|output| {
            let map = layer_map_for_output(output);
            let area = map.layer_geometry(map.layer_for_surface(surface, WindowSurfaceType::TOPLEVEL)?)?;
            let at = output.current_location() + area.loc;
            Some([at.x, at.y, area.size.w, area.size.h])
        })
    }

    /// A bar has drawn or changed: give it its place, and the windows what
    /// is left.
    pub fn bar_committed(&mut self, surface: &WlSurface) {
        for output in self.outputs() {
            let mut map = layer_map_for_output(&output);
            let Some(layer) = map.layer_for_surface(surface, WindowSurfaceType::TOPLEVEL).cloned() else {
                continue;
            };
            map.arrange();
            let sent = with_states(surface, |states| {
                let data = states.data_map.get::<LayerSurfaceData>().and_then(|d| d.lock().ok());
                data.is_some_and(|d| d.initial_configure_sent)
            });
            if !sent {
                layer.layer_surface().send_configure();
            }
            drop(map);
            self.panel_opened(&layer);
            self.screens_changed();
        }
    }

    /// Give the keys to a panel that takes them, such as the notepad, at the
    /// moment it opens: nobody clicks a panel that they have just asked for.
    /// It keeps them until a click elsewhere, or until it closes.
    fn panel_opened(&mut self, layer: &LayerSurface) {
        struct Open(Cell<bool>);
        let surface = layer.wl_surface();
        let is_open = with_renderer_surface_state(surface, |state| state.buffer().is_some()).unwrap_or(false);
        let was_open = with_states(surface, |states| {
            let open = states.data_map.get_or_insert(|| Open(Cell::new(false)));
            open.0.replace(is_open)
        });
        let state = layer.cached_state();
        let asks = state.keyboard_interactivity == KeyboardInteractivity::OnDemand;
        if is_open && !was_open && asks && matches!(state.layer, Layer::Top | Layer::Overlay) {
            self.bar = Some(surface.clone());
        } else if !is_open && self.bar.as_ref() == Some(surface) {
            self.bar = None;
        }
    }

    /// The bar or launcher that takes the keyboard now: one that insists,
    /// else the one that was clicked.
    pub fn bar_with_keys(&self) -> Option<WlSurface> {
        let wants = |layer: &LayerSurface, how| layer.cached_state().keyboard_interactivity == how;
        for output in self.outputs() {
            let map = layer_map_for_output(&output);
            for on in [Layer::Overlay, Layer::Top] {
                if let Some(layer) = map
                    .layers_on(on)
                    .rev()
                    .find(|l| wants(l, KeyboardInteractivity::Exclusive))
                {
                    return Some(layer.wl_surface().clone());
                }
            }
        }
        self.bar.clone().filter(|bar| self.takes_keys(bar))
    }

    /// Whether this is a bar on a screen that takes the keyboard.
    pub fn takes_keys(&self, bar: &WlSurface) -> bool {
        self.layer_of(bar)
            .is_some_and(|layer| layer.can_receive_keyboard_focus())
    }

    /// Whether this is a bar without keys under the menus, as a wallpaper is.
    pub fn gives_keys_back(&self, bar: &WlSurface) -> bool {
        self.layer_of(bar)
            .is_some_and(|layer| !layer.can_receive_keyboard_focus() && layer.layer() != Layer::Overlay)
    }

    /// The bar with this surface, on any screen.
    pub fn layer_of(&self, bar: &WlSurface) -> Option<LayerSurface> {
        self.outputs().iter().find_map(|output| {
            let map = layer_map_for_output(output);
            map.layer_for_surface(bar, WindowSurfaceType::TOPLEVEL).cloned()
        })
    }
}

/// The bars of one layer, the front first. The keyboard on the screen and its
/// button come before all others: a person who has only a finger could not
/// type into a launcher that covers them. Next come the questions of the
/// desktop: nobody may lay a picture of their own over one that lets a press
/// go through to it.
pub fn in_front(map: &LayerMap, layer: Layer) -> Vec<LayerSurface> {
    let place = |bar: &LayerSurface| match bar.namespace() {
        name if name.starts_with(typing::NAME) => 0,
        AGENT | TOOL => 1,
        _ => 2,
    };
    let mut bars: Vec<_> = map.layers_on(layer).rev().cloned().collect();
    bars.sort_by_key(place);
    bars
}

impl WlrLayerShellHandler for Wm {
    fn shell_state(&mut self) -> &mut WlrLayerShellState {
        &mut self.protocols.layers
    }

    fn new_layer_surface(&mut self, surface: WlrLayerSurface, output: Option<WlOutput>, _: Layer, namespace: String) {
        let client = surface.wl_surface().client();
        if !client.is_some_and(|client| named::may_draw(&client, &namespace)) {
            return surface.send_close();
        }
        let output = output
            .as_ref()
            .and_then(Output::from_resource)
            .or_else(|| self.output_at(self.pointer()));
        let Some(output) = output else {
            return surface.send_close();
        };
        let layer = LayerSurface::new(surface, namespace);
        kept(layer_map_for_output(&output).map_layer(&layer), "a bar has no place");
    }

    fn new_popup(&mut self, _: WlrLayerSurface, popup: PopupSurface) {
        let _ = self.popups.track_popup(PopupKind::Xdg(popup));
    }

    fn layer_destroyed(&mut self, surface: WlrLayerSurface) {
        for output in self.outputs() {
            let mut map = layer_map_for_output(&output);
            let gone = map.layers().find(|l| l.layer_surface() == &surface).cloned();
            if let Some(layer) = gone {
                map.unmap_layer(&layer);
            }
        }
        self.screens_changed();
        self.dirty = true;
    }
}

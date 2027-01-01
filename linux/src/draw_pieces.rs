// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Building render pieces for panels, menus and windows directly into one list.

use crate::{
    bars::in_front,
    card::Head,
    draw::Piece,
    frost::{Corners, Frost},
    round::{Rounded, Shaders},
};
use makiniri_desk::Names;
use smithay::{
    backend::{
        drm::compositor::{FrameFlags, PrimaryPlaneElement},
        renderer::{
            element::{
                Kind,
                surface::{WaylandSurfaceRenderElement, render_elements_from_surface_tree},
            },
            gles::GlesRenderer,
        },
    },
    desktop::{PopupManager, Window, layer_map_for_output},
    output::Output,
    reexports::wayland_server::protocol::wl_surface::WlSurface,
    utils::{Logical, Physical, Point, Rectangle, Scale, Size},
    wayland::shell::wlr_layer::Layer,
};

/// A surface and everything on it.
pub(crate) fn tree(
    renderer: &mut GlesRenderer,
    surface: &WlSurface,
    at: Point<i32, Physical>,
    scale: Scale<f64>,
    kind: Kind,
) -> Vec<Piece> {
    render_elements_from_surface_tree(renderer, surface, at, scale, 1.0, kind)
}

/// Render one frame into `head` and wait for any swapchain fence.
pub(crate) fn render_head(
    renderer: &mut GlesRenderer,
    head: &mut Head,
    pieces: &[Piece],
    ground: [f32; 4],
) -> Result<bool, String> {
    head.drm
        .render_frame(renderer, pieces, ground, FrameFlags::DEFAULT)
        .map_err(|why| why.to_string())
        .map(|frame| {
            // Not every card waits by itself until a picture is drawn;
            // a half-drawn one would be seen.
            head.stale |= frame.needs_sync()
                && matches!(&frame.primary_element, PrimaryPlaneElement::Swapchain(p) if p.sync.wait().is_err());
            frame.is_empty
        })
}

/// A panel or a menu, and what is soft behind it.
pub(crate) fn push_panel(
    renderer: &mut GlesRenderer,
    shaders: &Shaders,
    surface: &WlSurface,
    at: Point<i32, Logical>,
    scale: Scale<f64>,
    out: &mut Vec<Piece>,
) {
    let at = at.to_physical_precise_round(scale);
    out.extend(tree(renderer, surface, at, scale, Kind::Unspecified));
    if let Some(frost) = Frost::behind(shaders, surface, (at, scale), None) {
        out.push(Piece::from(frost));
    }
}

/// The open menus of the window or bar at `at`, the front first. They keep
/// their corners.
pub(crate) fn push_menu_pieces(
    renderer: &mut GlesRenderer,
    shaders: &Shaders,
    of: &WlSurface,
    at: Point<i32, Logical>,
    scale: Scale<f64>,
    out: &mut Vec<Piece>,
) {
    for (menu, place) in PopupManager::popups_for_surface(of) {
        let at = at + place - menu.geometry().loc;
        push_panel(renderer, shaders, menu.wl_surface(), at, scale, out);
    }
}

/// A window and its menus, the front first.
pub fn window_pieces(
    renderer: &mut GlesRenderer,
    shaders: &Shaders,
    window: &Window,
    look: (Rectangle<i32, Logical>, i32),
    scale: Scale<f64>,
) -> Vec<Piece> {
    let Some(top) = window.toplevel() else { return vec![] };
    let mut pieces = Vec::with_capacity(8);
    push_menu_pieces(renderer, shaders, top.wl_surface(), look.0.loc, scale, &mut pieces);
    push_body_pieces(renderer, shaders, window, look, scale, &mut pieces);
    pieces
}

/// A window without its menus, the front first.
pub(crate) fn push_body_pieces(
    renderer: &mut GlesRenderer,
    shaders: &Shaders,
    window: &Window,
    (area, radius): (Rectangle<i32, Logical>, i32),
    scale: Scale<f64>,
    out: &mut Vec<Piece>,
) {
    let at = area.loc - window.geometry().loc;
    let Some(top) = window.toplevel() else { return };
    if radius == 0 {
        push_panel(renderer, shaders, top.wl_surface(), at, scale, out);
        return;
    }
    let whole = area.to_physical_precise_round(scale);
    let radius = Size::<i32, Logical>::from((radius, 0))
        .to_physical_precise_round::<_, i32>(scale)
        .w;
    let corners: Corners = (whole, radius);
    let at = at.to_physical_precise_round(scale);
    let drawn: Vec<WaylandSurfaceRenderElement<GlesRenderer>> =
        render_elements_from_surface_tree(renderer, top.wl_surface(), at, scale, 1.0, Kind::Unspecified);
    out.extend(
        drawn
            .into_iter()
            .map(|d| Piece::from(Rounded::new(d, shaders, whole, radius))),
    );
    if let Some(frost) = Frost::behind(shaders, top.wl_surface(), (at, scale), Some(corners)) {
        out.push(Piece::from(frost));
    }
}

/// A window in the overview, or one that comes: as large as it is for its
/// program, drawn into `area`, and so `solid`. It has no glass meanwhile.
#[allow(clippy::cast_possible_truncation)] // from 0 to 1
pub(crate) fn push_sized_pieces(
    renderer: &mut GlesRenderer,
    shaders: &Shaders,
    window: &Window,
    (area, radius): (Rectangle<i32, Logical>, i32),
    (scale, solid): (Scale<f64>, f64),
    out: &mut Vec<Piece>,
) {
    let own = window.geometry();
    let Some(top) = window.toplevel().filter(|_| own.size.w > 0) else {
        return;
    };
    let whole: Rectangle<i32, Physical> = area.to_physical_precise_round(scale);
    let radius = Size::<i32, Logical>::from((radius, 0))
        .to_physical_precise_round::<_, i32>(scale)
        .w;
    let at = whole.loc - own.loc.to_physical_precise_round(scale);
    let size = f64::from(area.size.w) / f64::from(own.size.w);
    let drawn: Vec<WaylandSurfaceRenderElement<GlesRenderer>> =
        render_elements_from_surface_tree(renderer, top.wl_surface(), at, scale, solid as f32, Kind::Unspecified);
    out.extend(
        drawn
            .into_iter()
            .map(|d| Piece::from(Rounded::new(d, shaders, whole, radius).drawn_at(size))),
    );
}

/// The bars of one layer, the front first, without those that are veiled.
pub(crate) fn push_bars(
    renderer: &mut GlesRenderer,
    shaders: &Shaders,
    (output, layer): (&Output, Layer),
    veil: Option<&Names>,
    scale: Scale<f64>,
    out: &mut Vec<Piece>,
) {
    let map = layer_map_for_output(output);
    let mut bars = in_front(&map, layer);
    bars.retain(|bar| !veil.is_some_and(|veil| veil.has_panel(bar.namespace())));
    for bar in bars {
        if let Some(area) = map.layer_geometry(&bar) {
            push_menu_pieces(renderer, shaders, bar.wl_surface(), area.loc, scale, out);
            push_panel(renderer, shaders, bar.wl_surface(), area.loc, scale, out);
        }
    }
}

/// Hand the new picture to the screen.
pub(crate) fn queue(head: &mut Head, hidden: bool) -> Result<bool, String> {
    let sent = head.drm.queue_frame(hidden).map(|()| true);
    sent.map_err(|why| why.to_string())
}

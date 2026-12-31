// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What each screen shows, front to back.

use crate::kept::kept;
use crate::{
    bars::in_front,
    card::{Head, Now},
    frost::{Corners, Frost},
    parts::{Cut, cut},
    round::{Drawn, Rounded, Shaders},
    wm::Wm,
};
use makiniri_desk::{ARMS, EDGES, HANDLES, Names, SHADOWS};
use smithay::{
    backend::{
        drm::compositor::{FrameFlags, PrimaryPlaneElement},
        renderer::{
            element::{
                Kind,
                memory::MemoryRenderBufferRenderElement,
                solid::SolidColorRenderElement,
                surface::{WaylandSurfaceRenderElement, render_elements_from_surface_tree},
            },
            gles::GlesRenderer,
        },
    },
    desktop::{PopupManager, Window, layer_map_for_output, utils::send_frames_surface_tree},
    input::pointer::{CursorIcon, CursorImageStatus, CursorImageSurfaceData},
    output::Output,
    reexports::{
        calloop::timer::{TimeoutAction, Timer},
        wayland_server::protocol::wl_surface::WlSurface,
    },
    utils::{IsAlive, Logical, Physical, Point, Rectangle, Scale, Size},
    wayland::{compositor::with_states, shell::wlr_layer::Layer},
};
use std::time::Duration;

smithay::backend::renderer::element::render_elements! {
    /// One thing on the screen.
    pub Piece<=GlesRenderer>;
    /// What a program drew.
    Surface=WaylandSurfaceRenderElement<GlesRenderer>,
    /// What we drew: the pointer.
    Picture=MemoryRenderBufferRenderElement<GlesRenderer>,
    /// A straight line of a ring.
    Line=SolidColorRenderElement,
    /// A round one, or a shadow.
    Form=Drawn,
    /// A window without its corners.
    Rounded=Rounded,
    /// A part of any of them.
    Cut=Cut,
    /// What is soft behind a panel.
    Frost=Frost,
}

/// Who sees a picture of a screen. What a person keeps to themselves
/// ([`makiniri_desk::Veil`]) is left out for all others.
#[derive(Clone, Copy)]
pub enum Eyes {
    /// The person, on the screen itself.
    Person,
    /// Whoever gets the picture that the person takes.
    Picture,
    /// Those the screen is shared with.
    Others,
    /// A program that works for the person: it sees windows and the
    /// wallpaper, and no part of the shell.
    Agent,
}

/// What a picture of a screen shows.
#[derive(Clone, Copy)]
pub struct Seen {
    /// The desktop is locked: it is the lock's surface and nothing else.
    pub hidden: bool,
    /// With the pointer.
    pub pointer: bool,
    pub eyes: Eyes,
}

impl Wm {
    /// Draw every screen that changed and is ready for a new picture.
    pub fn draw(&mut self) {
        let changed = self.dirty || self.moves.any;
        if changed {
            self.moves.any = self.desk.glide(self.picture_time(), self.drag.is_some());
            self.look_below();
            self.turn_rings();
            self.read_pointer();
        }
        let Some(mut card) = self.card.take() else { return };
        if card.active {
            self.share(&mut card, changed);
        }
        for head in &mut card.heads {
            if card.active {
                self.take_shots(&mut card.renderer, &card.shaders, head, changed);
            }
            head.stale |= changed;
            if head.stale && head.now == Now::Ready && card.active {
                head.stale = false;
                self.draw_head(&mut card.renderer, &card.shaders, head);
            }
        }
        self.dirty = false;
        self.card = Some(card);
    }

    fn draw_head(&self, renderer: &mut GlesRenderer, shaders: &Shaders, head: &mut Head) {
        let hidden = self.locked.state.hides();
        let seen = Seen {
            hidden,
            pointer: true,
            eyes: Eyes::Person,
        };
        let pieces = self.pieces(renderer, shaders, head, seen);
        let drawn = head
            .drm
            .render_frame(renderer, &pieces, [0.0, 0.0, 0.0, 1.0], FrameFlags::DEFAULT)
            .map_err(|why| why.to_string())
            .map(|frame| {
                // Not every card waits by itself until a picture is drawn;
                // a half-drawn one would be seen.
                head.stale |= frame.needs_sync()
                    && matches!(&frame.primary_element, PrimaryPlaneElement::Swapchain(p) if p.sync.wait().is_err());
                frame.is_empty
            });
        if drawn.is_ok() {
            self.drawn(&head.output, hidden);
        }
        // The picture on the screen may be this one already.
        let sent = drawn.and_then(|same| if same { Ok(false) } else { queue(head, hidden) });
        match kept(sent, format_args!("{} was not drawn", head.output.name())) {
            Some(true) => head.now = Now::Waits,
            Some(false) => {
                head.covered = hidden;
                self.rest(head);
            }
            None => {
                head.stale = true;
                self.rest(head);
            }
        }
    }

    /// Wait as long as one picture lasts, so that a program that asks for
    /// the next one without drawing does not keep us busy.
    fn rest(&self, head: &mut Head) {
        let (crtc, rate) = (
            head.drm.crtc(),
            head.output.current_mode().map_or(60_000, |m| m.refresh.max(1_000)),
        );
        let time = Duration::from_secs_f64(1000.0 / f64::from(rate));
        let added = self.events.insert_source(Timer::from_duration(time), move |_, (), wm| {
            wm.ready(crtc, Duration::ZERO);
            TimeoutAction::Drop
        });
        head.now = if added.is_ok() { Now::Waits } else { Now::Ready };
    }

    /// Everything on this screen, the front first.
    pub fn pieces(&self, renderer: &mut GlesRenderer, shaders: &Shaders, head: &Head, seen: Seen) -> Vec<Piece> {
        let output = &head.output;
        let scale = Scale::from(output.current_scale().fractional_scale());
        let mut pieces = if seen.pointer {
            self.pointer_pieces(renderer, output.current_location(), scale)
        } else {
            Vec::new()
        };
        if seen.hidden {
            if let Some(lock) = self.lock_surface(output) {
                pieces.extend(tree(
                    renderer,
                    lock.wl_surface(),
                    (0, 0).into(),
                    scale,
                    Kind::Unspecified,
                ));
            }
            return pieces;
        }
        let veil = self.veil_for(seen.eyes);
        let agent = matches!(seen.eyes, Eyes::Agent);
        if !agent {
            pieces.extend(bars(renderer, shaders, (output, Layer::Overlay), veil, scale));
        }
        if !agent && !self.is_full(output) {
            pieces.extend(bars(renderer, shaders, (output, Layer::Top), veil, scale));
        }
        let corner = output.current_location();
        pieces.extend(self.rings.pieces(shaders, EDGES, corner, scale));
        match self.parts_on(output) {
            None => pieces.extend(self.window_pieces(renderer, shaders, (output, seen.eyes), corner)),
            Some(parts) => {
                for (n, part) in parts.into_iter().enumerate() {
                    let whole =
                        self.window_pieces(renderer, shaders, (output, seen.eyes), corner - Point::from(part.by));
                    pieces.extend(cut(whole, (n, part), corner, scale));
                }
            }
        }
        pieces.extend(self.rings.pieces(shaders, ARMS, corner, scale));
        let below = [Layer::Bottom, Layer::Background];
        for layer in below.into_iter().skip(usize::from(agent)) {
            pieces.extend(bars(renderer, shaders, (output, layer), veil, scale));
        }
        pieces
    }

    /// The windows of this screen with their menus, rings and shadows, the
    /// front first, as seen from `corner`.
    fn window_pieces(
        &self,
        renderer: &mut GlesRenderer,
        shaders: &Shaders,
        seen @ (output, eyes): (&Output, Eyes),
        corner: Point<i32, Logical>,
    ) -> Vec<Piece> {
        let scale = Scale::from(output.current_scale().fractional_scale());
        let mut pieces = Vec::new();
        let small = self.desk.is_small();
        let radius = if self.is_full(output) { 0 } else { self.desk.radius() };
        let mut windows = self.drawn_on(output);
        windows.retain(|(id, _)| self.is_shown_to(eyes, *id));
        // An open menu lies over every window, also over the one beside.
        for &(id, [x, y, ..]) in windows.iter().rev() {
            if let Some(top) = self.windows.get(&id).filter(|_| !small).and_then(Window::toplevel) {
                let at = Point::from((x, y)) - corner;
                pieces.extend(menu_pieces(renderer, shaders, top.wl_surface(), at, scale));
            }
        }
        for (id, [x, y, w, h]) in windows.into_iter().rev() {
            let Some(window) = self.windows.get(&id) else { continue };
            let area = Rectangle::new(Point::from((x, y)) - corner, (w, h).into());
            pieces.extend(self.rings.pieces(shaders, HANDLES | id, corner, scale));
            pieces.extend(self.window_piece(renderer, shaders, (id, window), (area, radius), scale));
            pieces.extend(self.rings.pieces(shaders, id, corner, scale));
        }
        pieces.extend(self.behind_windows(shaders, seen, corner, scale));
        pieces
    }

    /// A window as it is, or in the size it has in the overview and while it
    /// comes.
    fn window_piece(
        &self,
        renderer: &mut GlesRenderer,
        shaders: &Shaders,
        (id, window): (u32, &Window),
        area: (Rectangle<i32, Logical>, i32),
        scale: Scale<f64>,
    ) -> Vec<Piece> {
        let small = self.desk.is_small().then_some(1.0);
        match self.desk.comes(id).or(small) {
            Some(solid) => sized_pieces(renderer, shaders, window, area, (scale, solid)),
            None => body_pieces(renderer, shaders, window, area, scale),
        }
    }

    /// The shadows on this screen, or the cards of the overview.
    fn behind_windows(
        &self,
        shaders: &Shaders,
        (output, eyes): (&Output, Eyes),
        corner: Point<i32, Logical>,
        scale: Scale<f64>,
    ) -> Vec<Piece> {
        let shadows = self.shades_on(output, eyes).into_iter().map(|id| SHADOWS | id);
        let numbers = shadows.chain([0]);
        numbers
            .flat_map(|number| self.rings.pieces(shaders, number, corner, scale))
            .collect()
    }

    /// What is left out for these eyes.
    fn veil_for(&self, eyes: Eyes) -> Option<&Names> {
        match eyes {
            Eyes::Person => None,
            Eyes::Picture => Some(&self.setup.veil.pictures),
            Eyes::Others | Eyes::Agent => Some(&self.setup.veil.shared),
        }
    }

    /// Whether these eyes see this window. An agent sees no terminal without
    /// a yes to it.
    pub fn is_shown_to(&self, eyes: Eyes, id: u32) -> bool {
        match eyes {
            Eyes::Agent => self.agent_may_read(id),
            _ => !self.veil_for(eyes).is_some_and(|veil| self.is_veiled(veil, id)),
        }
    }

    /// Whether this window is one of those that are left out.
    pub fn is_veiled(&self, veil: &Names, id: u32) -> bool {
        let top = self.windows.get(&id).and_then(Window::toplevel);
        top.is_some_and(|top| {
            let told = self.told(top);
            veil.has_window(&told.app, &told.title)
        })
    }

    /// The pointer, as seen from `corner`.
    pub fn pointer_pieces(
        &self,
        renderer: &mut GlesRenderer,
        corner: Point<i32, Logical>,
        scale: Scale<f64>,
    ) -> Vec<Piece> {
        let at = Point::<f64, Logical>::from(self.pointer()) - corner.to_f64();
        match &self.cursor {
            CursorImageStatus::Hidden => vec![],
            CursorImageStatus::Surface(surface) if surface.alive() => {
                let spot = with_states(surface, |states| {
                    let data = states
                        .data_map
                        .get::<CursorImageSurfaceData>()
                        .and_then(|d| d.lock().ok());
                    data.map(|d| d.hotspot).unwrap_or_default()
                });
                let at = (at - spot.to_f64()).to_physical_precise_round(scale);
                tree(renderer, surface, at, scale, Kind::Cursor)
            }
            shape => {
                // A program's own picture that is gone leaves the arrow.
                let icon = match shape {
                    CursorImageStatus::Named(icon) => *icon,
                    _ => CursorIcon::Default,
                };
                let drawn = self.pointers.piece(renderer, icon, (at, scale), self.pointer_time());
                drawn.map(Piece::from).into_iter().collect()
            }
        }
    }

    /// Tell the programs that were drawn to go on. Hidden ones wait, which
    /// saves power.
    fn drawn(&self, output: &Output, hidden: bool) {
        let time = self.start.elapsed();
        let on = |_: &WlSurface, _: &smithay::wayland::compositor::SurfaceData| Some(output.clone());
        if let CursorImageStatus::Surface(surface) = &self.cursor {
            send_frames_surface_tree(surface, output, time, None, on);
        }
        if hidden {
            if let Some(lock) = self.lock_surface(output) {
                send_frames_surface_tree(lock.wl_surface(), output, time, None, on);
            }
            return;
        }
        for layer in layer_map_for_output(output).layers() {
            layer.send_frame(output, time, None, on);
        }
        for (id, _) in self.drawn_on(output) {
            if let Some(window) = self.windows.get(&id) {
                window.send_frame(output, time, None, on);
            }
        }
    }
}

/// A surface and everything on it.
fn tree(
    renderer: &mut GlesRenderer,
    surface: &WlSurface,
    at: Point<i32, Physical>,
    scale: Scale<f64>,
    kind: Kind,
) -> Vec<Piece> {
    render_elements_from_surface_tree(renderer, surface, at, scale, 1.0, kind)
}

/// A panel or a menu, and what is soft behind it.
fn panel(
    renderer: &mut GlesRenderer,
    shaders: &Shaders,
    surface: &WlSurface,
    at: Point<i32, Logical>,
    scale: Scale<f64>,
) -> Vec<Piece> {
    let at = at.to_physical_precise_round(scale);
    let mut pieces = tree(renderer, surface, at, scale, Kind::Unspecified);
    pieces.extend(Frost::behind(shaders, surface, (at, scale), None).map(Piece::from));
    pieces
}

/// The open menus of the window or bar at `at`, the front first. They keep
/// their corners.
fn menu_pieces(
    renderer: &mut GlesRenderer,
    shaders: &Shaders,
    of: &WlSurface,
    at: Point<i32, Logical>,
    scale: Scale<f64>,
) -> Vec<Piece> {
    PopupManager::popups_for_surface(of)
        .flat_map(|(menu, place)| {
            let at = at + place - menu.geometry().loc;
            panel(renderer, shaders, menu.wl_surface(), at, scale)
        })
        .collect()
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
    let mut pieces = menu_pieces(renderer, shaders, top.wl_surface(), look.0.loc, scale);
    pieces.extend(body_pieces(renderer, shaders, window, look, scale));
    pieces
}

/// A window without its menus, the front first.
fn body_pieces(
    renderer: &mut GlesRenderer,
    shaders: &Shaders,
    window: &Window,
    (area, radius): (Rectangle<i32, Logical>, i32),
    scale: Scale<f64>,
) -> Vec<Piece> {
    let at = area.loc - window.geometry().loc;
    let Some(top) = window.toplevel() else { return vec![] };
    if radius == 0 {
        return panel(renderer, shaders, top.wl_surface(), at, scale);
    }
    let whole = area.to_physical_precise_round(scale);
    let radius = Size::<i32, Logical>::from((radius, 0))
        .to_physical_precise_round::<_, i32>(scale)
        .w;
    let corners: Corners = (whole, radius);
    let at = at.to_physical_precise_round(scale);
    let drawn: Vec<WaylandSurfaceRenderElement<GlesRenderer>> =
        render_elements_from_surface_tree(renderer, top.wl_surface(), at, scale, 1.0, Kind::Unspecified);
    drawn
        .into_iter()
        .map(|d| Piece::from(Rounded::new(d, shaders, whole, radius)))
        .chain(Frost::behind(shaders, top.wl_surface(), (at, scale), Some(corners)).map(Piece::from))
        .collect()
}

/// A window in the overview, or one that comes: as large as it is for its
/// program, drawn into `area`, and so `solid`. It has no glass meanwhile.
#[allow(clippy::cast_possible_truncation)] // from 0 to 1
fn sized_pieces(
    renderer: &mut GlesRenderer,
    shaders: &Shaders,
    window: &Window,
    (area, radius): (Rectangle<i32, Logical>, i32),
    (scale, solid): (Scale<f64>, f64),
) -> Vec<Piece> {
    let own = window.geometry();
    let top = window.toplevel().filter(|_| own.size.w > 0);
    let Some(top) = top else { return vec![] };
    let whole: Rectangle<i32, Physical> = area.to_physical_precise_round(scale);
    let radius = Size::<i32, Logical>::from((radius, 0))
        .to_physical_precise_round::<_, i32>(scale)
        .w;
    let at = whole.loc - own.loc.to_physical_precise_round(scale);
    let size = f64::from(area.size.w) / f64::from(own.size.w);
    let drawn: Vec<WaylandSurfaceRenderElement<GlesRenderer>> =
        render_elements_from_surface_tree(renderer, top.wl_surface(), at, scale, solid as f32, Kind::Unspecified);
    drawn
        .into_iter()
        .map(|d| Piece::from(Rounded::new(d, shaders, whole, radius).drawn_at(size)))
        .collect()
}

/// The bars of one layer, the front first, without those that are veiled.
fn bars(
    renderer: &mut GlesRenderer,
    shaders: &Shaders,
    (output, layer): (&Output, Layer),
    veil: Option<&Names>,
    scale: Scale<f64>,
) -> Vec<Piece> {
    let map = layer_map_for_output(output);
    let mut pieces = Vec::new();
    let mut bars = in_front(&map, layer);
    bars.retain(|bar| !veil.is_some_and(|veil| veil.has_panel(bar.namespace())));
    for bar in bars {
        if let Some(area) = map.layer_geometry(&bar) {
            pieces.extend(menu_pieces(renderer, shaders, bar.wl_surface(), area.loc, scale));
            pieces.extend(panel(renderer, shaders, bar.wl_surface(), area.loc, scale));
        }
    }
    pieces
}

/// Hand the new picture to the screen.
fn queue(head: &mut Head, hidden: bool) -> Result<bool, String> {
    let sent = head.drm.queue_frame(hidden).map(|()| true);
    sent.map_err(|why| why.to_string())
}

// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What each screen shows, front to back.

pub use crate::draw_pieces::window_pieces;
use crate::kept::kept;
use crate::{
    card::{Head, Now},
    draw_pieces::{push_bars, push_body_pieces, push_menu_pieces, push_sized_pieces, queue, render_head, tree},
    frost::Frost,
    parts::{Cut, cut},
    pointers::hotspot,
    round::{Drawn, Rounded, Shaders},
    wm::Wm,
};
use makiniri_desk::{ARMS, EDGES, HANDLES, Names, SHADOWS};
use smithay::{
    backend::renderer::{
        element::{
            Kind, memory::MemoryRenderBufferRenderElement, solid::SolidColorRenderElement,
            surface::WaylandSurfaceRenderElement,
        },
        gles::GlesRenderer,
    },
    desktop::{Window, layer_map_for_output, utils::send_frames_surface_tree},
    input::pointer::{CursorIcon, CursorImageStatus},
    output::Output,
    reexports::{
        calloop::timer::{TimeoutAction, Timer},
        wayland_server::protocol::wl_surface::WlSurface,
    },
    utils::{IsAlive, Logical, Point, Rectangle, Scale},
    wayland::shell::wlr_layer::Layer,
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
            self.advance_scene();
        }
        let Some(mut card) = self.card.take() else { return };
        if card.active {
            self.share(&mut card, changed);
        }
        for head in &mut card.heads {
            self.draw_if_due(&mut card.renderer, &card.shaders, head, card.active, changed);
        }
        self.dirty = false;
        self.card = Some(card);
    }

    fn advance_scene(&mut self) {
        self.moves.any = self.desk.glide(self.picture_time(), self.drag.is_some());
        self.look_below();
        self.turn_rings();
        self.read_pointer();
    }

    fn draw_if_due(
        &mut self,
        renderer: &mut GlesRenderer,
        shaders: &Shaders,
        head: &mut Head,
        active: bool,
        changed: bool,
    ) {
        if active {
            self.take_shots(renderer, shaders, head, changed);
        }
        head.stale |= changed;
        if head.stale && head.now == Now::Ready && active {
            head.stale = false;
            self.draw_head(renderer, shaders, head);
        }
    }

    fn draw_head(&self, renderer: &mut GlesRenderer, shaders: &Shaders, head: &mut Head) {
        let hidden = self.locked.state.hides();
        let pieces = self.pieces(renderer, shaders, head, self.seen_by_person(&head.output));
        let drawn = render_head(renderer, head, &pieces, self.ground(hidden));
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
        let mut pieces = Vec::with_capacity(32);
        if seen.pointer {
            self.push_pointer(renderer, output.current_location(), scale, &mut pieces);
        }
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
        self.push_desktop(renderer, shaders, output, seen.eyes, scale, &mut pieces);
        pieces
    }

    fn push_desktop(
        &self,
        renderer: &mut GlesRenderer,
        shaders: &Shaders,
        output: &Output,
        eyes: Eyes,
        scale: Scale<f64>,
        out: &mut Vec<Piece>,
    ) {
        let veil = self.veil_for(eyes);
        let agent = matches!(eyes, Eyes::Agent);
        if !agent {
            push_bars(renderer, shaders, (output, Layer::Overlay), veil, scale, out);
            if !self.is_full(output) {
                push_bars(renderer, shaders, (output, Layer::Top), veil, scale, out);
            }
        }
        let corner = output.current_location();
        out.extend(self.rings.pieces(shaders, EDGES, corner, scale));
        self.push_windows_or_parts(renderer, shaders, (output, eyes), corner, scale, out);
        out.extend(self.rings.pieces(shaders, ARMS, corner, scale));
        for layer in [Layer::Bottom, Layer::Background].into_iter().skip(usize::from(agent)) {
            push_bars(renderer, shaders, (output, layer), veil, scale, out);
        }
    }

    fn push_windows_or_parts(
        &self,
        renderer: &mut GlesRenderer,
        shaders: &Shaders,
        seen @ (output, _): (&Output, Eyes),
        corner: Point<i32, Logical>,
        scale: Scale<f64>,
        out: &mut Vec<Piece>,
    ) {
        let Some(parts) = self.parts_on(output) else {
            self.push_window_pieces(renderer, shaders, seen, corner, out);
            return;
        };
        for (n, part) in parts.into_iter().enumerate() {
            let mut whole = Vec::with_capacity(16);
            self.push_window_pieces(renderer, shaders, seen, corner - Point::from(part.by), &mut whole);
            out.extend(cut(whole, (n, part), corner, scale));
        }
    }

    /// The windows of this screen with their menus, rings and shadows, the
    /// front first, as seen from `corner`.
    fn push_window_pieces(
        &self,
        renderer: &mut GlesRenderer,
        shaders: &Shaders,
        seen @ (output, eyes): (&Output, Eyes),
        corner: Point<i32, Logical>,
        out: &mut Vec<Piece>,
    ) {
        let scale = Scale::from(output.current_scale().fractional_scale());
        let radius = if self.is_full(output) { 0 } else { self.desk.radius() };
        let mut windows = self.drawn_on(output);
        windows.retain(|(id, _)| self.is_shown_to(eyes, *id));
        if !self.desk.is_small() {
            self.push_window_menus(renderer, shaders, &windows, corner, scale, out);
        }
        for (id, rect) in windows.into_iter().rev() {
            self.push_one_window(renderer, shaders, (id, rect, radius), corner, scale, out);
        }
        self.push_behind_windows(shaders, seen, corner, scale, out);
    }

    fn push_one_window(
        &self,
        renderer: &mut GlesRenderer,
        shaders: &Shaders,
        (id, [x, y, w, h], radius): (u32, [i32; 4], i32),
        corner: Point<i32, Logical>,
        scale: Scale<f64>,
        out: &mut Vec<Piece>,
    ) {
        let Some(window) = self.windows.get(&id) else { return };
        let area = Rectangle::new(Point::from((x, y)) - corner, (w, h).into());
        out.extend(self.rings.pieces(shaders, HANDLES | id, corner, scale));
        self.push_window_piece(renderer, shaders, (id, window), (area, radius), scale, out);
        out.extend(self.rings.pieces(shaders, id, corner, scale));
    }

    /// Open menus of every window, lying over every window.
    fn push_window_menus(
        &self,
        renderer: &mut GlesRenderer,
        shaders: &Shaders,
        windows: &[(u32, [i32; 4])],
        corner: Point<i32, Logical>,
        scale: Scale<f64>,
        out: &mut Vec<Piece>,
    ) {
        for &(id, [x, y, ..]) in windows.iter().rev() {
            if let Some(top) = self.windows.get(&id).and_then(Window::toplevel) {
                let at = Point::from((x, y)) - corner;
                push_menu_pieces(renderer, shaders, top.wl_surface(), at, scale, out);
            }
        }
    }

    /// A window as it is, or in the size it has in the overview and while it
    /// comes.
    fn push_window_piece(
        &self,
        renderer: &mut GlesRenderer,
        shaders: &Shaders,
        (id, window): (u32, &Window),
        area: (Rectangle<i32, Logical>, i32),
        scale: Scale<f64>,
        out: &mut Vec<Piece>,
    ) {
        let small = self.desk.is_small().then_some(1.0);
        match self.desk.comes(id).or(small) {
            Some(solid) => push_sized_pieces(renderer, shaders, window, area, (scale, solid), out),
            None => push_body_pieces(renderer, shaders, window, area, scale, out),
        }
    }

    /// The shadows on this screen, or the cards of the overview.
    fn push_behind_windows(
        &self,
        shaders: &Shaders,
        (output, eyes): (&Output, Eyes),
        corner: Point<i32, Logical>,
        scale: Scale<f64>,
        out: &mut Vec<Piece>,
    ) {
        let shadows = self.shades_on(output, eyes).into_iter().map(|id| SHADOWS | id);
        for number in shadows.chain([0]) {
            out.extend(self.rings.pieces(shaders, number, corner, scale));
        }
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

    /// Whether nobody sees the arrow: a finger was last on the screen, or the
    /// app below hides it while no question waits.
    fn hides_arrow(&self) -> bool {
        (self.hands.no_arrow || matches!(self.cursor, CursorImageStatus::Hidden)) && !self.is_asked()
    }

    /// The pointer, as seen from `corner`.
    pub fn pointer_pieces(
        &self,
        renderer: &mut GlesRenderer,
        corner: Point<i32, Logical>,
        scale: Scale<f64>,
    ) -> Vec<Piece> {
        let mut out = Vec::new();
        self.push_pointer(renderer, corner, scale, &mut out);
        out
    }

    fn push_pointer(
        &self,
        renderer: &mut GlesRenderer,
        corner: Point<i32, Logical>,
        scale: Scale<f64>,
        out: &mut Vec<Piece>,
    ) {
        let at = Point::<f64, Logical>::from(self.pointer()) - corner.to_f64();
        match &self.cursor {
            _ if self.hides_arrow() => {}
            CursorImageStatus::Surface(surface) if surface.alive() && !self.keeps_arrow() => {
                let at = (at - hotspot(surface).to_f64()).to_physical_precise_round(scale);
                out.extend(tree(renderer, surface, at, scale, Kind::Cursor));
            }
            shape => {
                // A program's own picture that is gone leaves the arrow.
                let icon = match shape {
                    CursorImageStatus::Named(icon) => *icon,
                    _ => CursorIcon::Default,
                };
                if let Some(drawn) = self.pointers.piece(renderer, icon, (at, scale), self.pointer_time()) {
                    out.push(Piece::from(drawn));
                }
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

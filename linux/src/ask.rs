// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a window may ask: who draws its frame, to come to the front, and to
//! draw with the graphics card.

use crate::wm::Wm;
use smithay::{
    backend::{
        allocator::dmabuf::Dmabuf,
        egl::EGLDevice,
        renderer::{ImportDma, gles::GlesRenderer},
    },
    reexports::{
        wayland_protocols::xdg::decoration::zv1::server::zxdg_toplevel_decoration_v1::Mode,
        wayland_server::{DisplayHandle, protocol::wl_surface::WlSurface},
    },
    wayland::{
        dmabuf::{DmabufFeedbackBuilder, DmabufGlobal, DmabufHandler, DmabufState, ImportNotifier},
        shell::{
            kde::decoration::{KdeDecorationHandler, KdeDecorationState},
            xdg::{ToplevelSurface, decoration::XdgDecorationHandler},
        },
        xdg_activation::{XdgActivationHandler, XdgActivationState, XdgActivationToken, XdgActivationTokenData},
    },
};
use std::time::Duration;

/// How long a program that was started has to show its window.
const STARTS: Duration = Duration::from_secs(10);
/// How long after a click or a key in the shell a program may come to the
/// front.
const FROM_SHELL: Duration = Duration::from_secs(3);

/// Let programs hand over pictures that the graphics card made, without a
/// copy. A card that cannot take them, or that has no name to tell, gets no
/// offer: the shell asks for the name at once, and would end without it.
pub fn offer_card(state: &mut DmabufState, display: &DisplayHandle, renderer: &GlesRenderer) {
    let formats = renderer.dmabuf_formats();
    if formats.iter().next().is_none() {
        return;
    }
    let device = EGLDevice::device_for_display(renderer.egl_context().display());
    let node = device.ok().and_then(|d| d.try_get_render_node().ok().flatten());
    let about = node.and_then(|n| DmabufFeedbackBuilder::new(n.dev_id(), formats).build().ok());
    if let Some(about) = about {
        state.create_global_with_default_feedback::<Wm>(display, &about);
    }
}

impl DmabufHandler for Wm {
    fn dmabuf_state(&mut self) -> &mut DmabufState {
        &mut self.protocols.memory
    }

    fn dmabuf_imported(&mut self, _: &DmabufGlobal, picture: Dmabuf, answer: ImportNotifier) {
        let taken = |c: &mut crate::card::Card| c.renderer.import_dmabuf(&picture, None).is_ok();
        if self.card.as_mut().is_some_and(taken) {
            let _ = answer.successful::<Self>();
        } else {
            answer.failed();
        }
    }
}

/// Beonux draws a ring and no title bar, so no window draws one either.
fn frameless(top: &ToplevelSurface) {
    top.with_pending_state(|state| state.decoration_mode = Some(Mode::ServerSide));
    if top.is_initial_configure_sent() {
        top.send_pending_configure();
    }
}

impl XdgDecorationHandler for Wm {
    fn new_decoration(&mut self, top: ToplevelSurface) {
        frameless(&top);
    }

    fn request_mode(&mut self, top: ToplevelSurface, _: Mode) {
        frameless(&top);
    }

    fn unset_mode(&mut self, top: ToplevelSurface) {
        frameless(&top);
    }

    fn decoration_destroyed(&mut self, _: ToplevelSurface) {}
}

impl KdeDecorationHandler for Wm {
    fn kde_decoration_state(&self) -> &KdeDecorationState {
        &self.protocols.frames
    }
}

impl XdgActivationHandler for Wm {
    fn activation_state(&mut self) -> &mut XdgActivationState {
        &mut self.protocols.activation
    }

    /// Only what a person just used may bring a window to the front: it
    /// names a key or a click that is not older than its own focus.
    fn token_created(&mut self, _: XdgActivationToken, data: XdgActivationTokenData) -> bool {
        self.protocols
            .activation
            .retain_tokens(|_, data| data.timestamp.elapsed() < STARTS);
        // A program that a person just started from the launcher or the dock
        // was given no key and no click of its own.
        if self.shell_used.is_some_and(|t| t.elapsed() < FROM_SHELL) {
            return true;
        }
        let Some((serial, _)) = data.serial else { return false };
        let keys = self.seat.get_keyboard().and_then(|k| k.last_enter());
        let mouse = self.seat.get_pointer().and_then(|p| p.last_enter());
        [keys, mouse].iter().flatten().any(|s| serial.is_no_older_than(s))
    }

    fn request_activation(&mut self, token: XdgActivationToken, data: XdgActivationTokenData, surface: WlSurface) {
        if data.timestamp.elapsed() < STARTS
            && let Some(id) = self.window_of(&surface)
        {
            self.bar = None;
            self.desk.focus(id);
            self.dirty = true;
        }
        self.protocols.activation.remove_token(&token);
    }
}

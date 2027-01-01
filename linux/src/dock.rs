// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The open windows, told to a dock (`wlr-foreign-toplevel-management`).
//!
//! A dock shows which programs run, brings a window back that was put away,
//! and closes one. The list is the desk's; here is only what each dock was
//! told last, so that it hears of changes and of nothing else.

use crate::{named::trusted, wm::Wm};
use makiniri_desk::Listed;
use smithay::{
    reexports::{
        wayland_protocols_wlr::foreign_toplevel::v1::server::{
            zwlr_foreign_toplevel_handle_v1::{self as handle, ZwlrForeignToplevelHandleV1 as Handle},
            zwlr_foreign_toplevel_manager_v1::{self as manager, ZwlrForeignToplevelManagerV1 as Manager},
        },
        wayland_server::{Client, DataInit, DisplayHandle, New, Resource, backend::ClientId},
    },
    wayland::{Dispatch2, GlobalDispatch2},
};

/// The offer to docks.
pub struct Offer;

/// The window that a handle stands for.
pub struct Of(u32);

/// One dock, and each window that it was told of.
struct Dock {
    manager: Manager,
    told: Vec<(Handle, Listed)>,
}

/// All docks that listen.
#[derive(Default)]
pub struct Docks(Vec<Dock>);

/// Let programs that run outside a sandbox see and use the open windows.
pub fn offer(display: &DisplayHandle) {
    display.create_global::<Wm, Manager, _>(3, Offer);
}

/// The numbers of the protocol for what a window is.
fn states(window: &Listed, version: u32) -> Vec<u8> {
    let all = [
        (window.screen.is_none(), handle::State::Minimized),
        (window.used, handle::State::Activated),
        (window.full && version >= 2, handle::State::Fullscreen),
    ];
    let said = all.into_iter().filter(|(is, _)| *is);
    said.flat_map(|(_, state)| (state as u32).to_ne_bytes()).collect()
}

impl Dock {
    /// A window is new to this dock.
    fn meet(&mut self, display: &DisplayHandle, window: &Listed) {
        let made = |c: Client| c.create_resource::<_, _, Wm>(display, self.manager.version(), Of(window.id));
        let made: Option<Handle> = self.manager.client().and_then(|c| made(c).ok());
        let Some(handle) = made else { return };
        self.manager.toplevel(&handle);
        let nothing = Listed {
            title: String::new(),
            app: String::new(),
            screen: None,
            ..window.clone()
        };
        self.told.push((handle, nothing));
    }
}

impl Wm {
    /// Tell every dock what changed since the last time.
    pub fn tell_docks(&mut self) {
        let mut docks = std::mem::take(&mut self.docks);
        docks.0.retain(|dock| dock.manager.is_alive());
        if !docks.0.is_empty() {
            let windows = self.desk.listed();
            docks.0.iter_mut().for_each(|dock| self.tell_dock(dock, &windows));
        }
        self.docks = docks;
    }

    fn tell_dock(&self, dock: &mut Dock, windows: &[Listed]) {
        dock.told.retain(|(handle, old)| {
            let here = windows.iter().any(|w| w.id == old.id);
            if !here {
                handle.closed();
            }
            here && handle.is_alive()
        });
        for window in windows {
            let known = |dock: &Dock| dock.told.iter().position(|(_, old)| old.id == window.id);
            let new = known(dock).is_none();
            if new {
                dock.meet(&self.display, window);
            }
            if let Some(at) = known(dock) {
                let (handle, old) = &mut dock.told[at];
                self.tell_change(handle, old, window, new);
            }
        }
    }

    fn tell_change(&self, handle: &Handle, old: &mut Listed, now: &Listed, new: bool) {
        if old == now && !new {
            return;
        }
        tell_identity(handle, old, now);
        self.tell_screen_move(handle, old.screen, now.screen);
        handle.state(states(now, handle.version()));
        handle.done();
        *old = now.clone();
    }

    fn tell_screen_move(&self, handle: &Handle, was: Option<usize>, now: Option<usize>) {
        if was != now {
            self.tell_screen(handle, was, |output| handle.output_leave(output));
            self.tell_screen(handle, now, |output| handle.output_enter(output));
        }
    }

    /// Say something of the screen at this place, by each name that the
    /// dock has for it.
    fn tell_screen(
        &self,
        handle: &Handle,
        at: Option<usize>,
        say: impl Fn(&smithay::reexports::wayland_server::protocol::wl_output::WlOutput),
    ) {
        let output = at.and_then(|at| self.output_of(at));
        if let Some((output, client)) = output.zip(handle.client()) {
            output.client_outputs(&client).for_each(|o| say(&o));
        }
    }

    /// A dock asks something of a window.
    fn asked_by_dock(&mut self, id: u32, request: &handle::Request) {
        if self.locked.state.hides() {
            return;
        }
        match request {
            handle::Request::Activate { .. } | handle::Request::UnsetMinimized => {
                self.bar = None;
                self.desk.focus(id);
            }
            handle::Request::SetMinimized => self.desk.put_away(id),
            handle::Request::SetFullscreen { .. } => self.desk.set_full(id, true),
            handle::Request::UnsetFullscreen => self.desk.set_full(id, false),
            handle::Request::Close => self.ask_to_close(&[id]),
            _ => return,
        }
        self.dirty = true;
    }
}

fn tell_identity(handle: &Handle, old: &Listed, now: &Listed) {
    if old.title != now.title {
        handle.title(now.title.clone());
    }
    if old.app != now.app {
        handle.app_id(now.app.clone());
    }
}

impl GlobalDispatch2<Manager, Wm> for Offer {
    fn bind(&self, wm: &mut Wm, _: &DisplayHandle, _: &Client, new: New<Manager>, init: &mut DataInit<'_, Wm>) {
        let manager = init.init(new, Self);
        wm.docks.0.push(Dock {
            manager,
            told: Vec::new(),
        });
        wm.dirty = true;
    }

    fn can_view(&self, client: &Client) -> bool {
        trusted(client)
    }
}

impl Dispatch2<Manager, Wm> for Offer {
    fn request(
        &self,
        wm: &mut Wm,
        _: &Client,
        gone: &Manager,
        _: manager::Request, // the only one is "stop"
        _: &DisplayHandle,
        _: &mut DataInit<'_, Wm>,
    ) {
        wm.docks.0.retain(|dock| dock.manager != *gone);
        gone.finished();
    }

    fn destroyed(&self, wm: &mut Wm, _: ClientId, gone: &Manager) {
        wm.docks.0.retain(|dock| dock.manager != *gone);
    }
}

impl Dispatch2<Handle, Wm> for Of {
    fn request(
        &self,
        wm: &mut Wm,
        _: &Client,
        _: &Handle,
        request: handle::Request,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Wm>,
    ) {
        wm.asked_by_dock(self.0, &request);
    }
}

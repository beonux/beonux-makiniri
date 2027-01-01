// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The windows of programs, and their menus.

use crate::{named::surfaces_of, plain, rules::Place, wm::Wm};
use makiniri_desk::Told;
use smithay::{
    backend::renderer::utils::on_commit_buffer_handler,
    desktop::{
        PopupKeyboardGrab, PopupKind, PopupManager, PopupPointerGrab, PopupUngrabStrategy, Window,
        find_popup_root_surface, get_popup_toplevel_coords,
    },
    input::pointer::Focus,
    reexports::{
        wayland_protocols::xdg::shell::server::xdg_toplevel::{ResizeEdge, State},
        wayland_server::{
            Client, Resource,
            protocol::{wl_output::WlOutput, wl_seat::WlSeat, wl_surface::WlSurface},
        },
    },
    utils::{Rectangle, SERIAL_COUNTER, Serial},
    wayland::{
        compositor::{
            CompositorClientState, CompositorHandler, CompositorState, get_parent, is_sync_subsurface, with_states,
        },
        shell::xdg::{
            PopupSurface, PositionerState, SurfaceCachedState, ToplevelSurface, XdgShellHandler, XdgShellState,
            XdgToplevelSurfaceData,
        },
    },
};

fn apply_window_states(
    states: &mut smithay::wayland::shell::xdg::ToplevelStateSet,
    tiled: bool,
    flags: [(State, bool); 3],
) {
    let toggle = |states: &mut smithay::wayland::shell::xdg::ToplevelStateSet, flag, on| {
        if on {
            states.set(flag);
        } else {
            states.unset(flag);
        }
    };
    for edge in [State::TiledLeft, State::TiledRight, State::TiledTop, State::TiledBottom] {
        toggle(states, edge, tiled);
    }
    for (flag, on) in flags {
        toggle(states, flag, on);
    }
}

/// The surface that `surface` is part of.
pub fn root(surface: &WlSurface) -> WlSurface {
    let mut root = surface.clone();
    while let Some(parent) = get_parent(&root) {
        root = parent;
    }
    root
}

fn is(window: &Window, surface: &WlSurface) -> bool {
    window.toplevel().is_some_and(|t| t.wl_surface() == surface)
}

/// The parent window, and the size of a window that has only one.
type Shape = (Option<WlSurface>, Option<(i32, i32)>);

/// The largest and the smallest size a window takes, when they are one.
pub fn shape(top: &ToplevelSurface) -> Shape {
    let (min, max) = with_states(top.wl_surface(), |states| {
        let mut cached = states.cached_state.get::<SurfaceCachedState>();
        (cached.current().min_size, cached.current().max_size)
    });
    let fixed = min == max && min.w > 0 && min.h > 0;
    (top.parent(), fixed.then_some((min.w, min.h)))
}

/// The app of a window that does not name one, when Flatpak started it.
/// Chrome's first window, its terms, is such a window.
fn sandbox(pid: Option<i32>) -> Option<String> {
    let cgroup = std::fs::read_to_string(format!("/proc/{}/cgroup", pid?)).ok()?;
    plain::flatpak(&cgroup)
}

/// The program that started this one, the one that started that, and so on.
/// None when it cannot be known, as for a program that has ended.
pub fn parents(pid: Option<i32>) -> Vec<i32> {
    let parent = |pid: &i32| {
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        plain::parent(&stat).filter(|p| *p > 1)
    };
    std::iter::successors(pid.as_ref().and_then(parent), parent)
        .take(32)
        .collect()
}

impl Wm {
    /// The number of the window that `surface` is.
    pub fn window_of(&self, surface: &WlSurface) -> Option<u32> {
        self.windows.iter().find(|(_, w)| is(w, surface)).map(|(id, _)| *id)
    }

    pub fn told(&self, top: &ToplevelSurface) -> Told {
        let client = top.wl_surface().client();
        let pid = client
            .and_then(|c| c.get_credentials(&self.display).ok())
            .map(|c| c.pid);
        with_states(top.wl_surface(), |states| {
            let data = states
                .data_map
                .get::<XdgToplevelSurfaceData>()
                .and_then(|d| d.lock().ok());
            let (title, app) = data.map(|d| (d.title.clone(), d.app_id.clone())).unwrap_or_default();
            Told {
                title: title.unwrap_or_default(),
                app: app
                    .filter(|app| !app.is_empty())
                    .or_else(|| sandbox(pid))
                    .unwrap_or_default(),
                pid,
            }
        })
    }

    /// A window has said what it is, and gets its place.
    fn arrive(&mut self, surface: &WlSurface) {
        let Some((window, top)) = self.take_new_window(surface) else {
            return;
        };
        let told = self.told(&top);
        let width = self.setup.rules.width(&told.app, &told.title);
        let before = self.desk.before();
        if let Some((id, place)) = self.open(&top, told) {
            self.windows.insert(id, window);
            if let Some(width) = width.filter(|_| place == Place::Row) {
                self.desk.open_wide(id, width, before);
            }
            self.finish_arrive(id, place, before);
        }
        top.send_configure();
    }

    fn take_new_window(&mut self, surface: &WlSurface) -> Option<(Window, ToplevelSurface)> {
        let at = self.new.iter().position(|w| is(w, surface))?;
        let window = self.new.remove(at);
        let top = window.toplevel()?.clone();
        Some((window, top))
    }

    fn finish_arrive(&mut self, id: u32, place: Place, before: makiniri_desk::Before) {
        self.desk.waits_for_picture(id);
        self.coming.sizeless.extend((place == Place::Sizeless).then_some(id));
        self.coming.fresh.extend((place == Place::Row).then_some((id, before)));
        self.place_windows();
    }

    /// A window that chooses its size shows it with its first picture. One that
    /// takes a single size may name another one later, as a question does that
    /// has more to say.
    fn sized(&mut self, id: u32, size: (i32, i32)) {
        let only = self.fixed_size(id);
        let is_drawn = size.0 > 0 && size.1 > 0;
        if is_drawn {
            self.first_picture(id, only);
        }
        let wish = only.or_else(|| self.wishes(id).then_some(size));
        if wish.is_some_and(|w| self.desk.fit(id, w)) {
            return self.place_windows();
        }
        self.apply_chosen_size(id, size, is_drawn);
    }

    fn apply_chosen_size(&mut self, id: u32, size: (i32, i32), is_drawn: bool) {
        if is_drawn && self.may_choose(id) {
            self.coming.sizeless.retain(|other| *other != id);
            self.desk.fit(id, size);
        }
    }

    fn fixed_size(&self, id: u32) -> Option<(i32, i32)> {
        self.windows
            .get(&id)
            .and_then(Window::toplevel)
            .and_then(|top| shape(top).1)
    }

    /// The first picture of a window that came into a column. GTK says only
    /// now that a window has a single size: it floats, as one does that said
    /// so at once.
    fn first_picture(&mut self, id: u32, only: Option<(i32, i32)>) {
        self.desk.has_picture(id);
        let Some(at) = self.coming.fresh.iter().position(|(other, _)| *other == id) else {
            return;
        };
        let (_, before) = self.coming.fresh.remove(at);
        match only {
            Some(size) if self.desk.float_new(id, before, size) => self.place_windows(),
            _ => self.shows_first(id),
        }
    }

    /// Whether a window that floats by a rule knows its size, so that another
    /// one is its own wish: a film that begins has another shape. While a
    /// person pulls at it, the hand decides.
    fn wishes(&self, id: u32) -> bool {
        let top = self.windows.get(&id).and_then(Window::toplevel);
        let (Some(top), Some((_, [_, _, w, h])), None) = (top, self.desk.place_of(id), &self.drag) else {
            return false;
        };
        let told = self.told(top);
        let knows = top.with_committed_state(|state| state.and_then(|s| s.size));
        knows == Some((w, h).into()) && self.setup.rules.floats(&told.app, &told.title)
    }

    /// Tell every window its size and whether it has the focus.
    pub fn place_windows(&mut self) {
        let (shown, focused) = (self.desk.shown(), self.desk.focused());
        let full: Vec<u32> = (0..self.desk.screens().len())
            .filter_map(|at| self.desk.full_on(at))
            .collect();
        for (id, [_, _, w, h]) in &shown {
            self.configure_window(*id, (*w, *h), full.contains(id), focused == Some(*id));
        }
    }

    fn configure_window(&mut self, id: u32, size: (i32, i32), is_full: bool, is_focused: bool) {
        let Some(top) = self.windows.get(&id).and_then(Window::toplevel) else {
            return;
        };
        let wide = self.desk.is_wide(id);
        // A program keeps the size of a window with a neighbour. One
        // that floats has none, and may choose another size.
        let floats = self.desk.floats(id);
        let bounds = self.desk.place_of(id).map(|(s, _)| (s.free[2], s.free[3]).into());
        let pending_size = (!self.coming.sizeless.contains(&id)).then_some(size.into());
        let flags = [
            (State::Fullscreen, is_full),
            (State::Maximized, wide),
            (State::Activated, is_focused),
        ];
        top.with_pending_state(|state| {
            state.size = pending_size;
            state.bounds = bounds;
            apply_window_states(&mut state.states, !floats, flags);
        });
        if top.is_initial_configure_sent() {
            top.send_pending_configure();
        }
    }

    /// A program wants its window as wide as the screen, or no longer.
    fn widen(&mut self, top: &ToplevelSurface, wide: bool) {
        if let Some(id) = self.window_of(top.wl_surface()) {
            self.desk.set_wide(id, wide);
            self.place_windows();
            self.dirty = true;
        }
        top.send_configure();
    }

    /// A program wants its window on the whole screen, or no longer.
    fn fill_screen(&mut self, top: &ToplevelSurface, full: bool) {
        if let Some(id) = self.window_of(top.wl_surface()) {
            self.desk.set_full(id, full);
            self.place_windows();
            self.dirty = true;
        }
        top.send_configure();
    }

    /// Keep a menu on the screen its window is on.
    fn fit_popup(&self, popup: &PopupSurface) {
        let kind = PopupKind::Xdg(popup.clone());
        let root = find_popup_root_surface(&kind).ok();
        let bar = || {
            let area = self.bar_area(root.as_ref()?)?;
            let screens = self.desk.screens();
            Some((screens.get(self.desk.screen_at(area[0], area[1]))?, area))
        };
        let window = || self.desk.place_of(self.window_of(root.as_ref()?)?);
        let place = bar().or_else(window);
        let Some((screen, [x, y, _, _])) = place else { return };
        let [left, above, w, h] = screen.area;
        let mut free = Rectangle::new((left - x, above - y).into(), (w, h).into());
        free.loc -= get_popup_toplevel_coords(&kind);
        popup.with_pending_state(|state| state.geometry = state.positioner.get_unconstrained_geometry(free));
    }

    fn popup_committed(&mut self, surface: &WlSurface) {
        self.popups.commit(surface);
        if let Some(PopupKind::Xdg(popup)) = self.popups.find_popup(surface)
            && !popup.is_initial_configure_sent()
        {
            let _ = popup.send_configure();
        }
    }
}

impl CompositorHandler for Wm {
    fn compositor_state(&mut self) -> &mut CompositorState {
        &mut self.protocols.compositor
    }

    fn client_compositor_state<'a>(&self, client: &'a Client) -> &'a CompositorClientState {
        surfaces_of(client)
    }

    fn commit(&mut self, surface: &WlSurface) {
        on_commit_buffer_handler::<Self>(surface);
        if !is_sync_subsurface(surface) {
            let root = root(surface);
            if let Some(id) = self.window_of(&root)
                && let Some(window) = self.windows.get(&id)
            {
                window.on_commit();
                self.sized(id, window.geometry().size.into());
            }
        }
        self.arrive(surface);
        self.popup_committed(surface);
        self.bar_committed(surface);
        self.dirty = true;
    }
}

impl XdgShellHandler for Wm {
    fn xdg_shell_state(&mut self) -> &mut XdgShellState {
        &mut self.protocols.xdg
    }

    fn new_toplevel(&mut self, top: ToplevelSurface) {
        self.new.push(Window::new_wayland_window(top));
    }

    fn toplevel_destroyed(&mut self, top: ToplevelSurface) {
        self.new.retain(|w| !is(w, top.wl_surface()));
        if let Some(id) = self.window_of(top.wl_surface()) {
            self.windows.remove(&id);
            self.agents.held.borrow_mut().forget(id);
            self.coming.sizeless.retain(|other| *other != id);
            self.coming.fresh.retain(|(other, _)| *other != id);
            self.desk.close(id);
        }
        self.dirty = true;
    }

    fn title_changed(&mut self, top: ToplevelSurface) {
        if let Some(id) = self.window_of(top.wl_surface()) {
            let told = self.told(&top);
            let before = self.desk.tell(id, told.clone());
            if let Some(before) = before {
                self.follow_rule(id, &before, &told);
            }
            self.dirty = true;
        }
    }

    fn app_id_changed(&mut self, top: ToplevelSurface) {
        self.title_changed(top);
    }

    fn move_request(&mut self, top: ToplevelSurface, _: WlSeat, serial: Serial) {
        self.grip_for(top.wl_surface(), serial, (0, 0));
    }

    fn resize_request(&mut self, top: ToplevelSurface, _: WlSeat, serial: Serial, edge: ResizeEdge) {
        self.grip_for(top.wl_surface(), serial, crate::drag::edges(edge));
    }

    fn maximize_request(&mut self, top: ToplevelSurface) {
        self.widen(&top, true);
    }

    fn unmaximize_request(&mut self, top: ToplevelSurface) {
        self.widen(&top, false);
    }

    fn fullscreen_request(&mut self, top: ToplevelSurface, _: Option<WlOutput>) {
        self.fill_screen(&top, true);
    }

    fn unfullscreen_request(&mut self, top: ToplevelSurface) {
        self.fill_screen(&top, false);
    }

    fn minimize_request(&mut self, top: ToplevelSurface) {
        if let Some(id) = self.window_of(top.wl_surface()) {
            self.desk.put_away(id);
            self.dirty = true;
        }
    }

    fn new_popup(&mut self, popup: PopupSurface, _: PositionerState) {
        self.fit_popup(&popup);
        let _ = self.popups.track_popup(PopupKind::Xdg(popup));
    }

    fn reposition_request(&mut self, popup: PopupSurface, positioner: PositionerState, token: u32) {
        popup.with_pending_state(|state| {
            state.geometry = positioner.get_geometry();
            state.positioner = positioner;
        });
        self.fit_popup(&popup);
        popup.send_repositioned(token);
    }

    fn grab(&mut self, popup: PopupSurface, _: WlSeat, serial: Serial) {
        let kind = PopupKind::Xdg(popup);
        let root = find_popup_root_surface(&kind).ok();
        let grab = root.and_then(|root| self.popups.grab_popup(root, kind, &self.seat, serial).ok());
        let Some(mut grab) = grab else { return };
        let (keyboard, pointer) = (self.keyboard.clone(), self.mouse.clone());
        let before = grab.previous_serial().unwrap_or(serial);
        let other = |held: bool, ours: bool| held && !ours;
        if other(
            keyboard.is_grabbed(),
            keyboard.has_grab(serial) || keyboard.has_grab(before),
        ) || other(
            pointer.is_grabbed(),
            pointer.has_grab(serial) || pointer.has_grab(before),
        ) {
            grab.ungrab(PopupUngrabStrategy::All);
            return;
        }
        keyboard.set_focus(self, grab.current_grab(), serial);
        keyboard.set_grab(self, PopupKeyboardGrab::new(&grab), serial);
        pointer.set_grab(self, PopupPointerGrab::new(&grab), serial, Focus::Keep);
    }
}

/// Close every menu, as when the screen locks.
pub fn close_menus(wm: &mut Wm) {
    let serial = SERIAL_COUNTER.next_serial();
    let (keyboard, pointer) = (wm.keyboard.clone(), wm.mouse.clone());
    for window in wm.windows.values() {
        let Some(top) = window.toplevel() else { continue };
        for (popup, _) in PopupManager::popups_for_surface(top.wl_surface()) {
            let _ = PopupManager::dismiss_popup(top.wl_surface(), &popup);
        }
    }
    keyboard.unset_grab(wm);
    pointer.unset_grab(wm, serial, smithay::backend::input::InputTime::from_millis(0));
}

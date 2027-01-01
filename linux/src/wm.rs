// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Everything the window manager holds, and what it does after each event.

use crate::kept::kept;
use crate::{
    agent::Agents,
    card::Card,
    copy::Shot,
    dock::Docks,
    idle::Idle,
    lock::Locked,
    named::{Program, trusted},
    pill::Clocks,
    pointers::Pointers,
    rings::Rings,
    session::{self, Programs},
    shell::Shell,
    watch::Watch,
};
use makiniri_desk::{
    Before, Desk, Drag,
    setup::{Keyboard, Setup},
};
use makiniri_ipc::Shape;
use smithay::{
    backend::session::libseat::LibSeatSession,
    desktop::{PopupManager, Window},
    input::{
        Seat, SeatHandler, SeatState,
        keyboard::{KeyboardHandle, LedState, XkbConfig},
        pointer::{CursorImageStatus, PointerHandle},
        tablet::TabletSeatHandler,
    },
    reexports::{
        calloop::{Interest, LoopHandle, Mode as Wakes, PostAction, RegistrationToken, generic::Generic},
        input::Device,
        wayland_protocols_misc::server_decoration::server::org_kde_kwin_server_decoration_manager::Mode,
        wayland_server::{
            Display, DisplayHandle, Resource,
            protocol::{wl_buffer::WlBuffer, wl_surface::WlSurface},
        },
    },
    wayland::{
        background_effect::BackgroundEffectState,
        buffer::BufferHandler,
        compositor::CompositorState,
        cursor_shape::CursorShapeManagerState,
        dmabuf::DmabufState,
        fractional_scale::FractionalScaleManagerState,
        output::OutputManagerState,
        pointer_constraints::PointerConstraintsState,
        pointer_gestures::PointerGesturesState,
        relative_pointer::RelativePointerManagerState,
        security_context::{
            SecurityContext, SecurityContextHandler, SecurityContextListenerSource, SecurityContextState,
        },
        selection::{
            SelectionHandler,
            data_device::{DataDeviceHandler, DataDeviceState, WaylandDndGrabHandler, set_data_device_focus},
            ext_data_control::{DataControlHandler, DataControlState},
            primary_selection::{PrimarySelectionHandler, PrimarySelectionState, set_primary_focus},
        },
        session_lock::SessionLockManagerState,
        shell::{
            kde::decoration::KdeDecorationState,
            wlr_layer::WlrLayerShellState,
            xdg::{XdgShellState, decoration::XdgDecorationState},
        },
        shm::{ShmHandler, ShmState},
        single_pixel_buffer::SinglePixelBufferState,
        socket::ListeningSocketSource,
        text_input::{TextInputManagerState, TextInputSeat as _},
        viewporter::ViewporterState,
        xdg_activation::XdgActivationState,
    },
};
use std::{
    collections::BTreeMap,
    error::Error,
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

/// The space between windows: Beonux's third step, 13.
const GAP: f64 = 13.0;

/// The Wayland protocols' own state.
pub struct Protocols {
    pub compositor: CompositorState,
    pub xdg: XdgShellState,
    pub layers: WlrLayerShellState,
    pub shm: ShmState,
    pub seats: SeatState<Wm>,
    pub data: DataDeviceState,
    pub primary: PrimarySelectionState,
    pub control: DataControlState,
    pub locks: SessionLockManagerState,
    pub activation: XdgActivationState,
    pub frames: KdeDecorationState,
    pub memory: DmabufState,
    pub share: crate::share::Share,
}

/// Windows that have come and shown nothing yet.
#[derive(Default)]
pub struct Coming {
    /// Those that float, and have not said their size.
    pub sizeless: Vec<u32>,
    /// Those in a column, and what a person had when each came.
    pub fresh: Vec<(u32, Before)>,
}

/// The window manager.
pub struct Wm {
    pub display: DisplayHandle,
    pub events: LoopHandle<'static, Wm>,
    pub running: bool,
    pub start: Instant,
    pub protocols: Protocols,
    pub seat: Seat<Wm>,
    pub keyboard: KeyboardHandle<Wm>,
    pub mouse: PointerHandle<Wm>,
    pub popups: PopupManager,
    pub cursor: CursorImageStatus,
    pub pointers: Pointers,
    pub session: LibSeatSession,
    pub card: Option<Card>,
    /// Screens and windows, and where each is.
    pub desk: Desk,
    /// The windows of the desk, by its numbers.
    pub windows: BTreeMap<u32, Window>,
    /// Windows that have not said yet what they are.
    pub new: Vec<Window>,
    /// The bar or launcher that was clicked and takes the keyboard.
    pub bar: Option<WlSurface>,
    /// The window that had the focus when the keyboard was last given.
    pub had_focus: Option<u32>,
    pub locked: Locked,
    pub idle: Idle,
    /// The program that works for the person, and what it may.
    pub agents: Agents,
    pub shell: Shell,
    pub rings: Rings,
    /// What the config file asks.
    pub setup: Setup,
    pub watch: Watch,
    /// What programs asked of the screens since the file last spoke of them.
    pub wishes: Vec<(String, Shape)>,
    /// The config file, when one was asked for.
    pub config: Option<PathBuf>,
    pub programs: Programs,
    /// Keys that did something for us and are still down.
    pub ours: crate::hand::Ours,
    /// The clock of the one that is held and goes on.
    pub held: Option<RegistrationToken>,
    /// The window that a person drags.
    pub drag: Option<Drag>,
    /// Fingers that move together.
    pub hands: crate::gestures::Hands,
    /// What may show the pill of a window.
    pub clocks: Clocks,
    /// Pictures that programs wait for.
    pub shots: Vec<Shot>,
    /// Whether something changed since the last picture.
    pub dirty: bool,
    /// What moves, and the beat it moves to.
    pub moves: crate::rings::Moves,
    /// Those that show the open windows.
    pub docks: Docks,
    /// Windows without a picture yet.
    pub coming: Coming,
    /// When a person last clicked or typed in the shell.
    pub shell_used: Option<Instant>,
    /// The touchpads that are plugged in.
    pub pads: Vec<Device>,
    /// The keyboards that are plugged in.
    pub boards: Vec<Device>,
}

/// The programs that will be started, with what the config file tells them all.
fn start_session(
    setup: &Setup,
    display: Display<Wm>,
    events: &LoopHandle<'static, Wm>,
) -> Result<(Programs, Shell, Pointers), Box<dyn Error>> {
    let mut programs = Programs::default();
    for (name, value) in &setup.env {
        programs.tell(name, value.as_deref());
    }
    programs.tell("WAYLAND_DISPLAY", Some(&listen(display, events)?));
    let shell = Shell::listen(events)?;
    programs.tell("NIRI_SOCKET", Some(&shell.path.display().to_string()));
    programs.tell("XDG_SESSION_TYPE", Some("wayland"));
    let pointers = Pointers::start(setup, &mut programs);
    Ok((programs, shell, pointers))
}

impl Wm {
    /// Start: the socket for programs, the seat, and the screens.
    pub fn new(events: &LoopHandle<'static, Self>, config: Option<PathBuf>) -> Result<Self, Box<dyn Error>> {
        let setup = session::setup(config.as_deref());
        let display: Display<Self> = Display::new()?;
        let handle = display.handle();
        let mut protocols = Self::protocols(&handle);
        let mut seat = protocols.seats.new_wl_seat(&handle, "seat0");
        let (keyboard, mouse) = (add_keyboard(&mut seat, &setup)?, seat.add_pointer());
        // Apps say which field takes text only to somebody who writes there, and
        // GTK leaves the accents to them: see `accents`.
        seat.text_input().set_compositor_input_method(true);
        let session = crate::input::start(events)?;
        let (programs, shell, pointers) = start_session(&setup, display, events)?;
        let mut wm = Self {
            idle: Idle::new(&handle, events),
            agents: Agents::default(),
            ours: crate::hand::Ours::new(&handle),
            display: handle,
            events: events.clone(),
            running: true,
            start: Instant::now(),
            protocols,
            seat,
            keyboard,
            mouse,
            popups: PopupManager::default(),
            cursor: CursorImageStatus::default_named(),
            pointers,
            session,
            card: None,
            desk: Desk::new(setup.gap.unwrap_or(GAP)),
            windows: BTreeMap::new(),
            new: Vec::new(),
            bar: None,
            had_focus: None,
            locked: Locked::default(),
            shell,
            rings: Rings::default(),
            drag: None,
            hands: crate::gestures::Hands::default(),
            clocks: Clocks::default(),
            shots: Vec::new(),
            setup,
            watch: Watch::start(events, config.as_deref())?,
            wishes: Vec::new(),
            config,
            programs,
            held: None,
            dirty: true,
            moves: crate::rings::Moves::default(),
            docks: Docks::default(),
            coming: Coming::default(),
            shell_used: None,
            pads: Vec::new(),
            boards: Vec::new(),
        };
        wm.set_layout();
        wm.open_card()?;
        Ok(wm)
    }

    fn set_layout(&mut self) {
        self.desk.set_look(self.setup.look);
        self.desk.set_share(self.setup.share);
        let (theme, size) = self.setup.pointer.clone();
        self.pointers.choose(theme, size);
        self.desk.set_calm(self.setup.calm);
        self.desk.set_agent(self.setup.agent.is_some());
        // One row through screens side by side, unless the file says no.
        let across = "row-across-screens";
        if !self.setup.layout.iter().any(|line| line[0] == across) {
            kept(self.desk.command(&[across, "on"]), across);
        }
        for line in &self.setup.layout {
            let words: Vec<&str> = line.iter().map(String::as_str).collect();
            kept(self.desk.command(&words), words[0]);
        }
    }

    /// Read the config file again. One with a mistake changes nothing.
    pub fn reload(&mut self) {
        let read = self.read_again();
        self.tell_all(&makiniri_ipc::loaded(read.is_err()));
        match read {
            Ok(setup) => {
                if setup.screens != self.setup.screens {
                    self.wishes.clear();
                }
                self.setup = setup;
                self.set_layout();
                self.set_pads();
                let gap = self.desk.set_gap(self.setup.gap.unwrap_or(GAP));
                kept(gap, "the space between windows stays");
                self.shape_screens();
                let (keyboard, keys) = (self.keyboard.clone(), self.setup.keyboard.clone());
                keyboard.change_repeat_info(keys.rate, keys.delay);
                let set = keyboard.set_xkb_config(self, xkb(&keys));
                kept(
                    set,
                    format_args!("the keyboard layout {:?} cannot be used", keys.layout),
                );
                self.hands.typing.forget();
            }
            Err(why) => eprintln!("makiniri: the config file stays as it was: {why}"),
        }
    }

    /// Start what the config file starts with the session.
    pub fn start_programs(&mut self) {
        for words in std::mem::take(&mut self.setup.start) {
            self.programs.start(&words);
        }
    }

    fn protocols(d: &DisplayHandle) -> Protocols {
        OutputManagerState::new_with_xdg_output::<Self>(d);
        ViewporterState::new::<Self>(d);
        FractionalScaleManagerState::new::<Self>(d);
        CursorShapeManagerState::new::<Self>(d);
        SinglePixelBufferState::new::<Self>(d);
        XdgDecorationState::new::<Self>(d);
        PointerConstraintsState::new::<Self>(d);
        RelativePointerManagerState::new::<Self>(d);
        PointerGesturesState::new::<Self>(d);
        BackgroundEffectState::new::<Self>(d);
        TextInputManagerState::new::<Self>(d);
        crate::dock::offer(d);
        crate::night::offer(d);
        crate::copy::offer(d);
        SecurityContextState::new::<Self, _>(d, trusted);
        let primary = PrimarySelectionState::new::<Self>(d);
        Protocols {
            compositor: CompositorState::new::<Self>(d),
            xdg: XdgShellState::new::<Self>(d),
            layers: WlrLayerShellState::new_with_filter::<Self, _>(d, trusted),
            shm: ShmState::new::<Self>(d, vec![]),
            seats: SeatState::new(),
            data: DataDeviceState::new::<Self>(d),
            control: DataControlState::new::<Self, _>(d, Some(&primary), trusted),
            primary,
            locks: SessionLockManagerState::new::<Self, _>(d, trusted),
            activation: XdgActivationState::new::<Self>(d),
            frames: KdeDecorationState::new::<Self>(d, Mode::Server),
            share: crate::share::Share::offer(d),
            memory: DmabufState::new(),
        }
    }

    /// How long to sleep when nothing happens: for good, unless the lock
    /// or an agent waits for something that sends no event.
    pub fn look_again(&self) -> Option<Duration> {
        (self.locked.waits() || self.agents.waits()).then_some(Duration::from_millis(100))
    }

    /// After each event: everything that follows from it, once.
    pub fn settle(&mut self) {
        self.popups.cleanup();
        self.programs.sweep();
        self.check_lock();
        self.check_idle();
        self.check_agent();
        self.check_tool();
        if self.dirty {
            self.tell_scales();
            self.place_windows();
            self.give_focus();
            self.launcher_came();
            self.tell_shell();
            self.tell_docks();
            self.tell_sharers();
        }
        self.tell_signs_used();
        self.draw_and_count();
        kept(self.display.flush_clients(), "a program could not be told");
    }
}

fn xkb(keys: &Keyboard) -> XkbConfig<'_> {
    XkbConfig {
        layout: &keys.layout,
        variant: &keys.variant,
        options: keys.options.clone(),
        ..XkbConfig::default()
    }
}

/// The keyboard as the config file has it, or a plain one when it names a
/// layout that does not exist: a person must be able to type.
fn add_keyboard(seat: &mut Seat<Wm>, setup: &Setup) -> Result<KeyboardHandle<Wm>, Box<dyn Error>> {
    let keys = &setup.keyboard;
    let wished = seat.add_keyboard(xkb(keys), keys.delay, keys.rate);
    let wrong = format!("the keyboard layout {:?} cannot be used", keys.layout);
    if let Some(keyboard) = kept(wished, wrong) {
        return Ok(keyboard);
    }
    Ok(seat.add_keyboard(XkbConfig::default(), keys.delay, keys.rate)?)
}

/// Take programs that connect, and what they say. The name of the socket
/// comes back.
fn listen(display: Display<Wm>, events: &LoopHandle<'static, Wm>) -> Result<String, Box<dyn Error>> {
    let socket = ListeningSocketSource::new_auto()?;
    let name = socket.socket_name().to_string_lossy().into_owned();
    println!("WAYLAND_DISPLAY={name}");
    events.insert_source(socket, |stream, (), wm| {
        let program = Arc::new(Program::default());
        if let Ok(client) = wm.display.insert_client(stream, program.clone()) {
            program.connected(&client, &wm.display, wm.setup.pictures.as_deref());
        }
    })?;
    let display = Generic::new(display, Interest::READ, Wakes::Level);
    #[allow(unsafe_code)]
    events.insert_source(display, |_, display, wm| {
        // SAFETY: the display is not dropped while its source is here.
        unsafe { display.get_mut() }.dispatch_clients(wm)?;
        Ok(PostAction::Continue)
    })?;
    Ok(name)
}

impl SecurityContextHandler for Wm {
    fn context_created(&mut self, source: SecurityContextListenerSource, _: SecurityContext) {
        let added = self.events.insert_source(source, |stream, (), wm| {
            let program = Program::in_a_sandbox();
            let _ = wm.display.insert_client(stream, Arc::new(program));
        });
        kept(added, "a sandbox could not connect");
    }
}

impl SeatHandler for Wm {
    type KeyboardFocus = WlSurface;
    type PointerFocus = WlSurface;
    type TouchFocus = WlSurface;

    fn seat_state(&mut self) -> &mut SeatState<Self> {
        &mut self.protocols.seats
    }

    fn cursor_image(&mut self, _: &Seat<Self>, image: CursorImageStatus) {
        self.cursor = image;
        self.dirty = true;
    }

    fn led_state_changed(&mut self, _: &Seat<Self>, locks: LedState) {
        self.light_boards(locks);
    }

    fn focus_changed(&mut self, seat: &Seat<Self>, focused: Option<&WlSurface>) {
        let client = focused.and_then(|s| self.display.get_client(s.id()).ok());
        set_data_device_focus(&self.display, seat, client.clone());
        set_primary_focus(&self.display, seat, client);
        self.no_field();
    }
}

impl TabletSeatHandler for Wm {
    type ToolFocus = WlSurface;
}
impl BufferHandler for Wm {
    fn buffer_destroyed(&mut self, _: &WlBuffer) {}
}
impl ShmHandler for Wm {
    fn shm_state(&self) -> &ShmState {
        &self.protocols.shm
    }
}
impl SelectionHandler for Wm {
    type SelectionUserData = ();
}
impl DataDeviceHandler for Wm {
    fn data_device_state(&mut self) -> &mut DataDeviceState {
        &mut self.protocols.data
    }
}
impl PrimarySelectionHandler for Wm {
    fn primary_selection_state(&mut self) -> &mut PrimarySelectionState {
        &mut self.protocols.primary
    }
}
impl DataControlHandler for Wm {
    fn data_control_state(&mut self) -> &mut DataControlState {
        &mut self.protocols.control
    }
}
impl smithay::input::dnd::DndGrabHandler for Wm {}
impl WaylandDndGrabHandler for Wm {}

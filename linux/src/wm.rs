// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Everything the window manager holds, and what it does after each event.

use crate::{
    card::Card,
    copy::Shot,
    dock::Docks,
    idle::Idle,
    lock::Locked,
    pill::Clocks,
    pointers::Pointers,
    rings::Rings,
    session::{self, Programs},
    shell::Shell,
    watch::Watch,
};
use makiniri_desk::{
    Desk, Drag, Swipe,
    setup::{Does, Keyboard, Setup},
};
use makiniri_ipc::{Action, Shape};
use smithay::{
    backend::session::libseat::LibSeatSession,
    desktop::{PopupManager, Window},
    input::{
        Seat, SeatHandler, SeatState,
        keyboard::{Keycode, LedState, XkbConfig},
        pointer::CursorImageStatus,
        tablet::TabletSeatHandler,
    },
    reexports::{
        calloop::{Interest, LoopHandle, Mode as Wakes, PostAction, RegistrationToken, generic::Generic},
        input::Device,
        wayland_protocols_misc::server_decoration::server::org_kde_kwin_server_decoration_manager::Mode,
        wayland_server::{
            Client, Display, DisplayHandle, Resource,
            backend::{ClientData, ClientId, DisconnectReason},
            protocol::{wl_buffer::WlBuffer, wl_surface::WlSurface},
        },
    },
    wayland::{
        buffer::BufferHandler,
        compositor::{CompositorClientState, CompositorState},
        cursor_shape::CursorShapeManagerState,
        dmabuf::DmabufState,
        fractional_scale::FractionalScaleManagerState,
        output::{OutputHandler, OutputManagerState},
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

/// The window manager.
pub struct Wm {
    pub display: DisplayHandle,
    pub events: LoopHandle<'static, Wm>,
    pub running: bool,
    pub start: Instant,
    pub protocols: Protocols,
    pub seat: Seat<Wm>,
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
    pub locked: Locked,
    pub idle: Idle,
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
    pub ours: Vec<Keycode>,
    /// The clock of the one that is held and goes on.
    pub held: Option<RegistrationToken>,
    /// The window that a person drags.
    pub drag: Option<Drag>,
    /// Fingers that move over the touchpad together.
    pub swipe: Option<Swipe>,
    /// What may show the pill of a window.
    pub clocks: Clocks,
    /// Pictures that programs wait for.
    pub shots: Vec<Shot>,
    /// Whether something changed since the last picture.
    pub dirty: bool,
    /// Windows are on their way to a new place.
    pub gliding: bool,
    /// Those that show the open windows.
    pub docks: Docks,
    /// Floating windows that have not shown their size yet.
    pub sizeless: Vec<u32>,
    /// When a person last clicked or typed in the shell.
    pub shell_used: Option<Instant>,
    /// The touchpads that are plugged in.
    pub pads: Vec<Device>,
    /// The keyboards that are plugged in.
    pub boards: Vec<Device>,
}

/// What we know of a program.
#[derive(Default)]
pub struct Program {
    compositor: CompositorClientState,
    /// It runs in a sandbox, such as one from Flathub.
    sandboxed: bool,
}

impl ClientData for Program {
    fn initialized(&self, _: ClientId) {}
    fn disconnected(&self, _: ClientId, _: DisconnectReason) {}
}

/// Whether a program may draw over others, lock the screen and read the
/// clipboard unasked: not from a sandbox.
pub fn trusted(client: &Client) -> bool {
    client.get_data::<Program>().is_some_and(|p| !p.sandboxed)
}

impl Wm {
    /// Start: the socket for programs, the seat, and the screens.
    pub fn new(events: &LoopHandle<'static, Self>, config: Option<PathBuf>) -> Result<Self, Box<dyn Error>> {
        let setup = session::setup(config.as_deref());
        let watch = Watch::start(events, config.as_deref())?;
        let display: Display<Self> = Display::new()?;
        let handle = display.handle();
        let mut protocols = Self::protocols(&handle);
        let mut seat = protocols.seats.new_wl_seat(&handle, "seat0");
        add_keyboard(&mut seat, &setup)?;
        seat.add_pointer();
        let session = crate::input::start(events)?;
        let mut programs = Programs::default();
        for (name, value) in &setup.env {
            programs.tell(name, value.as_deref());
        }
        programs.tell("WAYLAND_DISPLAY", Some(&listen(display, events)?));
        let shell = Shell::listen(events)?;
        programs.tell("NIRI_SOCKET", Some(&shell.path.display().to_string()));
        programs.tell("XDG_SESSION_TYPE", Some("wayland"));
        let pointers = Pointers::start(&setup, &mut programs);
        let mut wm = Self {
            idle: Idle::new(&handle, events),
            display: handle,
            events: events.clone(),
            running: true,
            start: Instant::now(),
            protocols,
            seat,
            popups: PopupManager::default(),
            cursor: CursorImageStatus::default_named(),
            pointers,
            session,
            card: None,
            desk: Desk::new(setup.gap.unwrap_or(GAP)),
            windows: BTreeMap::new(),
            new: Vec::new(),
            bar: None,
            locked: Locked::default(),
            shell,
            rings: Rings::default(),
            drag: None,
            swipe: None,
            clocks: Clocks::default(),
            shots: Vec::new(),
            setup,
            watch,
            wishes: Vec::new(),
            config,
            programs,
            ours: Vec::new(),
            held: None,
            dirty: true,
            gliding: false,
            docks: Docks::default(),
            sizeless: Vec::new(),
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
        for line in &self.setup.layout {
            let words: Vec<&str> = line.iter().map(String::as_str).collect();
            if let Err(why) = self.desk.command(&words) {
                eprintln!("makiniri: {}: {why}", words[0]);
            }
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
                if let Err(why) = self.desk.set_gap(self.setup.gap.unwrap_or(GAP)) {
                    eprintln!("makiniri: the space between windows stays: {why}");
                }
                self.shape_screens();
                if let Some(keyboard) = self.seat.get_keyboard() {
                    let keys = self.setup.keyboard.clone();
                    keyboard.change_repeat_info(keys.rate, keys.delay);
                    if let Err(why) = keyboard.set_xkb_config(self, xkb(&keys)) {
                        eprintln!("makiniri: the keyboard layout {:?} cannot be used: {why}", keys.layout);
                    }
                }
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

    /// Do what a key asks.
    pub fn carry(&mut self, does: &Does) {
        self.dirty = true;
        let action = match does {
            Does::Start(words) => {
                self.programs.start(words);
                return;
            }
            Does::Command(words) => {
                let words: Vec<&str> = words.iter().map(String::as_str).collect();
                // At the end of the strip there is no next column: no fault.
                let _ = self.desk.command(&words);
                return;
            }
            Does::Close => Action::CloseWindow(None),
            Does::Full => Action::Full(None),
            Does::Float => Action::Float(None),
            Does::Overview => Action::Overview(None),
            Does::Quit => Action::Quit,
        };
        if let Ok(Some(effect)) = self.desk.act(&action) {
            self.carry_out(&effect);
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
    /// waits for something that sends no event.
    pub fn look_again(&self) -> Option<Duration> {
        self.locked.waits().then_some(Duration::from_millis(100))
    }

    /// After each event: everything that follows from it, once.
    pub fn settle(&mut self) {
        self.popups.cleanup();
        self.programs.sweep();
        self.check_lock();
        self.check_idle();
        if self.dirty {
            self.tell_scales();
            self.place_windows();
            self.give_focus();
            self.tell_shell();
            self.tell_docks();
            self.tell_sharers();
        }
        self.draw();
        if let Err(why) = self.display.flush_clients() {
            eprintln!("makiniri: a program could not be told: {why}");
        }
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
fn add_keyboard(seat: &mut Seat<Wm>, setup: &Setup) -> Result<(), Box<dyn Error>> {
    let keys = &setup.keyboard;
    if let Err(why) = seat.add_keyboard(xkb(keys), keys.delay, keys.rate) {
        eprintln!("makiniri: the keyboard layout {:?} cannot be used: {why}", keys.layout);
        seat.add_keyboard(XkbConfig::default(), keys.delay, keys.rate)?;
    }
    Ok(())
}

/// Take programs that connect, and what they say. The name of the socket
/// comes back.
fn listen(display: Display<Wm>, events: &LoopHandle<'static, Wm>) -> Result<String, Box<dyn Error>> {
    let socket = ListeningSocketSource::new_auto()?;
    let name = socket.socket_name().to_string_lossy().into_owned();
    println!("WAYLAND_DISPLAY={name}");
    events.insert_source(socket, |stream, (), wm| {
        let _ = wm.display.insert_client(stream, Arc::new(Program::default()));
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

/// The part of a program that the surfaces need.
pub fn surfaces_of(client: &Client) -> &CompositorClientState {
    static NONE: std::sync::OnceLock<CompositorClientState> = std::sync::OnceLock::new();
    client
        .get_data::<Program>()
        .map_or_else(|| NONE.get_or_init(CompositorClientState::default), |p| &p.compositor)
}

impl SecurityContextHandler for Wm {
    fn context_created(&mut self, source: SecurityContextListenerSource, _: SecurityContext) {
        let added = self.events.insert_source(source, |stream, (), wm| {
            let program = Program {
                sandboxed: true,
                ..Program::default()
            };
            let _ = wm.display.insert_client(stream, Arc::new(program));
        });
        if let Err(why) = added {
            eprintln!("makiniri: a sandbox could not connect: {why}");
        }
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
impl OutputHandler for Wm {}

smithay::delegate_dispatch2!(Wm);

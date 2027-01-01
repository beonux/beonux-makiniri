// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! A screen or one window, shared in a call or recorded
//! (`ext-image-copy-capture`).
//!
//! The part of the desktop that asks the person which one is a program of
//! its own, and gets the pictures from here. Each picture waits until
//! something changed, or for a second: who joins late has missed the ones
//! before. While the screen is locked, a shared window stands still, and a
//! shared screen shows the lock. What a person keeps to themselves
//! ([`makiniri_desk::Veil`]) is not on a shared screen, and black by itself.

use crate::kept::kept;
use crate::{
    card::{Card, Head},
    copy::{paint, store},
    draw::{Eyes, Piece, Seen, window_pieces},
    named::{looks, trusted},
    wm::Wm,
};
use makiniri_desk::Listed;
use smithay::{
    backend::{allocator::Fourcc, renderer::damage::OutputDamageTracker},
    output::Output,
    reexports::{
        calloop::timer::{TimeoutAction, Timer},
        wayland_server::{DisplayHandle, protocol::wl_shm::Format},
    },
    utils::{Buffer, Physical, Rectangle, Scale, Size, Transform},
    wayland::{
        foreign_toplevel_list::{ForeignToplevelHandle, ForeignToplevelListHandler, ForeignToplevelListState},
        image_capture_source::{
            ImageCaptureSource, ImageCaptureSourceHandler, OutputCaptureSourceHandler, OutputCaptureSourceState,
            ToplevelCaptureSourceHandler, ToplevelCaptureSourceState,
        },
        image_copy_capture::{
            BufferConstraints, CaptureFailureReason, Frame, FrameRef, ImageCopyCaptureHandler, ImageCopyCaptureState,
            Session, SessionRef,
        },
    },
};
use std::{
    collections::BTreeMap,
    error::Error,
    time::{Duration, Instant},
};

/// After so long the same picture is sent again.
const AGAIN: Duration = Duration::from_secs(1);

/// What is shared.
#[derive(Clone)]
enum Of {
    Screen(Output),
    Window(u32),
}

/// How large it is, which way up, and how fine.
type Form = (Size<i32, Physical>, Transform, Scale<f64>);

/// One program that gets pictures of one thing.
struct Cast {
    session: Session,
    /// What the last picture showed.
    last: Option<(Form, OutputDamageTracker)>,
    /// The memory for the next picture.
    waiting: Option<Frame>,
    /// Something may have changed before that memory came.
    look: bool,
    /// When the last picture was sent.
    sent: Option<Instant>,
}

/// The offers, and who took them.
pub struct Share {
    screens: OutputCaptureSourceState,
    windows: ToplevelCaptureSourceState,
    copies: ImageCopyCaptureState,
    list: ForeignToplevelListState,
    told: BTreeMap<u32, ForeignToplevelHandle>,
    casts: Vec<Cast>,
    /// A clock runs that wakes us to send a picture again.
    ticks: bool,
}

impl Share {
    /// Let programs that run outside a sandbox ask.
    pub fn offer(d: &DisplayHandle) -> Self {
        Self {
            screens: OutputCaptureSourceState::new_with_filter::<Wm, _>(d, looks),
            windows: ToplevelCaptureSourceState::new_with_filter::<Wm, _>(d, looks),
            copies: ImageCopyCaptureState::new_with_filter::<Wm, _>(d, looks),
            list: ForeignToplevelListState::new_with_filter::<Wm>(d, trusted),
            told: BTreeMap::new(),
            casts: Vec::new(),
            ticks: false,
        }
    }

    fn tell(&mut self, window: &Listed) {
        if let Some(told) = self.told.get(&window.id) {
            if told.title() != window.title || told.app_id() != window.app {
                told.send_title(&window.title);
                told.send_app_id(&window.app);
                told.send_done();
            }
            return;
        }
        self.register_window(window);
    }

    fn register_window(&mut self, window: &Listed) {
        let handle = self.list.new_toplevel_with_identifier::<Wm>(
            window.title.as_str(),
            window.app.as_str(),
            // The number that `makiniri windows` gives. The shell finds the picture of a window by it, and it is never
            // given again.
            window.id.to_string(),
        );
        self.told.insert(window.id, handle);
    }
}

fn limits(size: Size<i32, Physical>) -> BufferConstraints {
    BufferConstraints {
        size: (size.w, size.h).into(),
        shm: vec![Format::Xrgb8888],
        dma: None,
    }
}

impl Wm {
    /// Say which windows can be shared.
    pub fn tell_sharers(&mut self) {
        let windows = self.desk.listed();
        let share = &mut self.protocols.share;
        let here = |id: &u32| windows.iter().any(|w| w.id == *id);
        let gone: Vec<u32> = share.told.keys().copied().filter(|id| !here(id)).collect();
        for handle in gone.iter().filter_map(|id| share.told.remove(id)) {
            share.list.remove_toplevel(&handle);
        }
        for window in &windows {
            share.tell(window);
        }
    }

    /// Give a picture to everybody who waits for one and shares something
    /// that changed.
    pub fn share(&mut self, card: &mut Card, changed: bool) {
        let mut casts = std::mem::take(&mut self.protocols.share.casts);
        casts.retain_mut(|cast| {
            let of = cast.session.source().user_data().get::<Of>().cloned();
            // Without its window or screen, the sharing ends.
            let Some((of, form)) = of.and_then(|of| Some((of.clone(), self.form(&card.heads, &of)?))) else {
                return false;
            };
            if cast.waiting.is_some() && (changed || cast.look || cast.is_old()) {
                cast.look = false;
                self.serve(card, cast, &of, form);
            }
            true
        });
        self.protocols.share.casts = casts;
    }

    fn serve(&self, card: &mut Card, cast: &mut Cast, of: &Of, form: Form) {
        let size = (form.0.w, form.0.h).into();
        if cast.session.current_constraints().is_none_or(|c| c.size != size) {
            cast.session.update_constraints(limits(form.0));
            // The memory has the old size. The program comes back with more.
            if let Some(frame) = cast.waiting.take() {
                frame.fail(CaptureFailureReason::BufferConstraints);
            }
            return;
        }
        let pieces = self.shared_pieces(card, of, form, cast.session.draw_cursor());
        let Some(pieces) = pieces else { return };
        if cast.is_same(form, &pieces) && !cast.is_old() {
            return;
        }
        let Some(frame) = cast.waiting.take() else { return };
        let whole = Rectangle::from_size(size);
        if kept(fill(card, &frame, form, &pieces, whole), "no picture to share").is_some() {
            cast.sent = Some(Instant::now());
            frame.success(form.1, vec![whole], self.start.elapsed());
        } else {
            frame.fail(CaptureFailureReason::Unknown);
        }
        self.keep_going(card, of);
    }

    fn form(&self, heads: &[Head], of: &Of) -> Option<Form> {
        match of {
            Of::Screen(output) => {
                let mode = heads.iter().find(|h| h.output == *output)?.output.current_mode()?;
                let scale = output.current_scale().fractional_scale();
                Some((mode.size, output.current_transform(), scale.into()))
            }
            Of::Window(id) => {
                let window = self.windows.get(id)?;
                let scale = self.head_of(heads, *id)?.output.current_scale().fractional_scale();
                let size = window.geometry().size.to_physical_precise_round(scale);
                Some((size, Transform::Normal, scale.into()))
            }
        }
    }

    /// Wake up now and then while something is shared: a still screen has no
    /// other reason to.
    fn tick(&mut self) {
        if std::mem::replace(&mut self.protocols.share.ticks, true) {
            return;
        }
        let added = self.events.insert_source(Timer::from_duration(AGAIN), |_, (), wm| {
            let share = &mut wm.protocols.share;
            share.ticks = !share.casts.is_empty();
            if share.ticks {
                TimeoutAction::ToDuration(AGAIN / 4)
            } else {
                TimeoutAction::Drop
            }
        });
        self.protocols.share.ticks = added.is_ok();
    }

    /// Nothing while a window must not be seen.
    fn shared_pieces(&self, card: &mut Card, of: &Of, form: Form, pointer: bool) -> Option<Vec<Piece>> {
        let hidden = self.locked.state.hides();
        match of {
            Of::Screen(output) => {
                let head = card.heads.iter().find(|h| h.output == *output)?;
                let seen = Seen {
                    hidden,
                    pointer,
                    eyes: Eyes::Others,
                };
                Some(self.pieces(&mut card.renderer, &card.shaders, head, seen))
            }
            Of::Window(_) if hidden => None,
            // Black, so that the other side sees that something is kept back.
            Of::Window(id) if self.is_veiled(&self.setup.veil.shared, *id) => Some(Vec::new()),
            Of::Window(id) => self.shared_window_pieces(card, *id, form, pointer),
        }
    }

    fn shared_window_pieces(&self, card: &mut Card, id: u32, form: Form, pointer: bool) -> Option<Vec<Piece>> {
        let window = self.windows.get(&id)?;
        let mut pieces = match self.desk.place_of(id) {
            Some((_, [x, y, _, _])) if pointer => self.pointer_pieces(&mut card.renderer, (x, y).into(), form.2),
            _ => Vec::new(),
        };
        // A picture has no clear corners, so the window keeps its own.
        let area = (Rectangle::from_size(window.geometry().size), 0);
        pieces.extend(window_pieces(&mut card.renderer, &card.shaders, window, area, form.2));
        Some(pieces)
    }

    /// A window that is shared goes on drawing, also where nobody sees it.
    fn keep_going(&self, card: &Card, of: &Of) {
        let Of::Window(id) = of else { return };
        if let (Some(window), Some(head)) = (self.windows.get(id), self.head_of(&card.heads, *id)) {
            let output = head.output.clone();
            let time = self.start.elapsed();
            window.send_frame(&output, time, Some(Duration::ZERO), |_, _| Some(output.clone()));
        }
    }
}

impl Cast {
    /// Whether the last picture was sent long ago.
    fn is_old(&self) -> bool {
        self.sent.is_some_and(|sent| sent.elapsed() >= AGAIN)
    }

    /// Whether these pieces show what the last picture showed.
    fn is_same(&mut self, form: Form, pieces: &[Piece]) -> bool {
        let last = self.last.take().filter(|(old, _)| *old == form);
        let age = usize::from(last.is_some());
        let new = || OutputDamageTracker::new(form.0, form.2, form.1);
        let mut tracker = last.map_or_else(new, |(_, tracker)| tracker);
        let same = tracker
            .damage_output(age, pieces)
            .is_ok_and(|(damage, _)| damage.is_none());
        self.last = Some((form, tracker));
        same
    }
}

fn fill(
    card: &mut Card,
    frame: &Frame,
    (size, turn, scale): Form,
    pieces: &[Piece],
    whole: Rectangle<i32, Buffer>,
) -> Result<(), Box<dyn Error>> {
    let part = (Fourcc::Xrgb8888, whole);
    let picture = paint(&mut card.renderer, (size, turn), scale, pieces, part)?;
    store(&frame.buffer(), (size.w, size.h), &picture)
}

impl ImageCopyCaptureHandler for Wm {
    fn image_copy_capture_state(&mut self) -> &mut ImageCopyCaptureState {
        &mut self.protocols.share.copies
    }

    fn capture_constraints(&mut self, source: &ImageCaptureSource) -> Option<BufferConstraints> {
        let of = source.user_data().get::<Of>()?;
        Some(limits(self.form(&self.card.as_ref()?.heads, of)?.0))
    }

    fn new_session(&mut self, session: Session) {
        self.protocols.share.casts.push(Cast {
            session,
            last: None,
            waiting: None,
            look: false,
            sent: None,
        });
        self.tick();
    }

    fn frame(&mut self, session: &SessionRef, frame: Frame) {
        let casts = &mut self.protocols.share.casts;
        if let Some(cast) = casts.iter_mut().find(|c| c.session == *session) {
            cast.waiting = Some(frame);
            cast.look = true;
        }
    }

    fn frame_aborted(&mut self, gone: FrameRef) {
        for cast in &mut self.protocols.share.casts {
            cast.waiting.take_if(|frame| **frame == gone);
        }
    }

    fn session_destroyed(&mut self, gone: SessionRef) {
        self.protocols.share.casts.retain(|cast| cast.session != gone);
    }
}

impl ImageCaptureSourceHandler for Wm {}

impl OutputCaptureSourceHandler for Wm {
    fn output_capture_source_state(&mut self) -> &mut OutputCaptureSourceState {
        &mut self.protocols.share.screens
    }

    fn output_source_created(&mut self, source: ImageCaptureSource, output: &Output) {
        source
            .user_data()
            .insert_if_missing_threadsafe(|| Of::Screen(output.clone()));
    }
}

impl ToplevelCaptureSourceHandler for Wm {
    fn toplevel_capture_source_state(&mut self) -> &mut ToplevelCaptureSourceState {
        &mut self.protocols.share.windows
    }

    fn toplevel_source_created(&mut self, source: ImageCaptureSource, window: ForeignToplevelHandle) {
        let told = &self.protocols.share.told;
        if let Some((id, _)) = told.iter().find(|(_, handle)| handle.matches(&window)) {
            source.user_data().insert_if_missing_threadsafe(|| Of::Window(*id));
        }
    }
}

impl ForeignToplevelListHandler for Wm {
    fn foreign_toplevel_list_state(&mut self) -> &mut ForeignToplevelListState {
        &mut self.protocols.share.list
    }
}

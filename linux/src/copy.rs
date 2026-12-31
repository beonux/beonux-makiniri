// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Pictures of a screen, for a program that saves or records them.
//!
//! The shell asks where and what to do with a picture. Here is only the
//! protocol (`wlr-screencopy`) and one more drawing of the screen, into
//! memory of the program. A program in a sandbox does not get the offer. A
//! picture of a locked screen shows the lock, as the screen does.

use crate::kept::kept;
use crate::{
    card::{Card, Head, pixels},
    draw::{Eyes, Piece, Seen, window_pieces},
    named::looks,
    plain, png,
    round::Shaders,
    wm::Wm,
};
use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{
            Bind, ExportMem, Offscreen,
            damage::OutputDamageTracker,
            gles::{GlesRenderer, GlesTexture},
        },
    },
    output::Output,
    reexports::{
        wayland_protocols_wlr::screencopy::v1::server::{
            zwlr_screencopy_frame_v1::{self, Flags, ZwlrScreencopyFrameV1},
            zwlr_screencopy_manager_v1::{self, ZwlrScreencopyManagerV1},
        },
        wayland_server::{
            Client, DataInit, DisplayHandle, New, Resource,
            backend::ClientId,
            protocol::{wl_buffer::WlBuffer, wl_shm::Format},
        },
    },
    utils::{Buffer, Physical, Rectangle, Scale, Size, Transform},
    wayland::{Dispatch2, GlobalDispatch2, shm::with_buffer_contents_mut},
};
use std::{error::Error, fs::File, io::Write, os::unix::fs::OpenOptionsExt, sync::OnceLock};

/// The offer to programs.
pub struct Offer;

/// What a program wants a picture of: decided when it asks, and the same
/// when it has the memory ready.
pub struct Wish {
    output: Option<Output>,
    /// Left, top, width and height on the screen, in pixels.
    area: [i32; 4],
    pointer: bool,
    /// It gave its memory; it can do that once.
    asked: OnceLock<()>,
}

/// A picture to be taken.
pub struct Shot {
    frame: ZwlrScreencopyFrameV1,
    buffer: WlBuffer,
    output: Output,
    area: [i32; 4],
    pointer: bool,
    /// Only when the screen changes next.
    waits: bool,
}

/// The width of a picture, and its pixels.
pub type Look = (u32, Vec<u8>);

/// Let programs that run outside a sandbox take pictures.
pub fn offer(display: &DisplayHandle) {
    display.create_global::<Wm, ZwlrScreencopyManagerV1, _>(3, Offer);
}

impl Wm {
    /// Take the pictures of this screen that were asked for. `changed` is
    /// for those that wait for something new.
    pub fn take_shots(&mut self, renderer: &mut GlesRenderer, shaders: &Shaders, head: &Head, changed: bool) {
        let mine = |s: &Shot| s.output == head.output && (changed || !s.waits);
        let (now, later) = std::mem::take(&mut self.shots).into_iter().partition(mine);
        self.shots = later;
        for shot in Vec::<Shot>::from_iter(now).into_iter().filter(|s| s.frame.is_alive()) {
            // The person takes this picture, so what they see is on it, but
            // no password.
            let seen = Seen {
                hidden: self.locked.state.hides(),
                pointer: shot.pointer,
                eyes: Eyes::Picture,
            };
            let pieces = self.pieces(renderer, shaders, head, seen);
            let taken = shot.take(renderer, &pieces);
            match kept(taken, format_args!("no picture of {}", head.output.name())) {
                Some(()) => shot.done(self.start.elapsed()),
                None => shot.frame.failed(),
            }
        }
    }
}

impl Wm {
    /// Write a picture of a window, whole and with its round corners, to a
    /// new file that only this user can read.
    pub fn shoot(&mut self, id: u32, path: &str, pointer: bool) -> Result<(), Box<dyn Error>> {
        let mut card = self.card.take().ok_or("there is no screen")?;
        let picture = self.window_picture(&mut card, id, pointer);
        self.card = Some(card);
        let (width, pixels) = picture?;
        let mut file = File::options().write(true).create_new(true).mode(0o600).open(path)?;
        Ok(file.write_all(&png::file(width, &pixels))?)
    }

    /// The screen of a window; any for one that was put away.
    pub fn head_of<'a>(&self, heads: &'a [Head], id: u32) -> Option<&'a Head> {
        let place = self.desk.place_of(id);
        let on = |h: &&Head| place.is_some_and(|(screen, _)| screen.name == h.output.name());
        heads.iter().find(on).or(heads.first())
    }

    /// A window with its round corners.
    pub fn window_picture(&self, card: &mut Card, id: u32, pointer: bool) -> Result<Look, Box<dyn Error>> {
        let window = self.windows.get(&id).ok_or("no such window")?;
        if self.is_veiled(&self.setup.veil.pictures, id) {
            return Err("this window is not for pictures".into());
        }
        let place = self.desk.place_of(id);
        let head = self.head_of(&card.heads, id).ok_or("there is no screen")?;
        let scale = Scale::from(head.output.current_scale().fractional_scale());
        let area = Rectangle::from_size(window.geometry().size);
        let mut pieces = Vec::new();
        if let (true, Some((_, [x, y, _, _]))) = (pointer, place) {
            pieces = self.pointer_pieces(&mut card.renderer, (x, y).into(), scale);
        }
        let look = (area, self.desk.radius());
        pieces.extend(window_pieces(&mut card.renderer, &card.shaders, window, look, scale));
        let size: Size<i32, Physical> = area.size.to_physical_precise_round(scale);
        let whole = Rectangle::from_size((size.w, size.h).into());
        let (as_it_is, form) = ((size, Transform::Normal), (Fourcc::Abgr8888, whole));
        let pixels = paint(&mut card.renderer, as_it_is, scale, &pieces, form)?;
        Ok((u32::try_from(size.w)?, pixels))
    }
}

/// Draw into memory of ours and read a part of it.
pub fn paint(
    renderer: &mut GlesRenderer,
    (size, turn): (Size<i32, Physical>, Transform),
    scale: Scale<f64>,
    pieces: &[Piece],
    (format, part): (Fourcc, Rectangle<i32, Buffer>),
) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut picture: GlesTexture = renderer.create_buffer(format, (size.w, size.h).into())?;
    let mut target = renderer.bind(&mut picture)?;
    // Where nothing is drawn, a screen is black and a window is clear.
    let cover = if format == Fourcc::Xrgb8888 { 1.0 } else { 0.0 };
    let (mut all, ground) = (OutputDamageTracker::new(size, scale, turn), [0.0, 0.0, 0.0, cover]);
    all.render_output(renderer, &mut target, 0, pieces, ground)?;
    let copy = renderer.copy_framebuffer(&target, part, format)?;
    Ok(renderer.map_texture(&copy)?.to_vec())
}

impl Shot {
    fn take(&self, renderer: &mut GlesRenderer, pieces: &[Piece]) -> Result<(), Box<dyn Error>> {
        let scale = self.output.current_scale().fractional_scale().into();
        let [x, y, w, h] = self.area;
        let part = (Fourcc::Xrgb8888, Rectangle::new((x, y).into(), (w, h).into()));
        let size = self.output.current_mode().map_or((0, 0).into(), |m| m.size);
        let canvas = (size, self.output.current_transform());
        let picture = paint(renderer, canvas, scale, pieces, part)?;
        store(&self.buffer, (w, h), &picture)
    }

    fn done(&self, time: std::time::Duration) {
        self.frame.flags(Flags::empty());
        if self.waits {
            let [_, _, w, h] = self.area.map(i32::cast_unsigned);
            self.frame.damage(0, 0, w, h);
        }
        let (high, low) = ((time.as_secs() >> 32) as u32, time.as_secs() & 0xFFFF_FFFF);
        #[allow(clippy::cast_possible_truncation)] // the upper half is gone
        self.frame.ready(high, low as u32, time.subsec_nanos());
    }
}

/// The part of an output's own picture, which is not turned, that shows
/// this part of the desktop.
fn within(output: &Output, wish: Option<[i32; 4]>) -> Option<[i32; 4]> {
    let whole = pixels(output);
    let scale = output.current_scale().fractional_scale();
    let [x, y, w, h] = plain::part([whole.w, whole.h], scale, wish)?;
    let part = Rectangle::new((x, y).into(), (w, h).into());
    let turned = output.current_transform().invert().transform_rect_in(part, &whole);
    Some([turned.loc.x, turned.loc.y, turned.size.w, turned.size.h])
}

/// Copy a picture into the memory of a program. It has as many pixels as it
/// was told; its rows may be longer, as graphics cards like them to be.
#[allow(unsafe_code)]
pub fn store(buffer: &WlBuffer, (w, h): (i32, i32), picture: &[u8]) -> Result<(), Box<dyn Error>> {
    with_buffer_contents_mut(buffer, |memory, length, about| {
        let fits = (about.width, about.height, about.format) == (w, h, Format::Xrgb8888);
        let rows = plain::rows([w, h], [about.offset, about.stride], [picture.len(), length]);
        for (from, to) in rows.filter(|_| fits).ok_or("the memory is not what was asked for")? {
            // SAFETY: `rows` gives ranges within the picture, and as many
            // bytes that end within the memory. It is no memory of ours.
            unsafe {
                memory
                    .add(to)
                    .copy_from_nonoverlapping(picture[from.clone()].as_ptr(), from.len());
            };
        }
        Ok(())
    })?
}

impl GlobalDispatch2<ZwlrScreencopyManagerV1, Wm> for Offer {
    fn bind(
        &self,
        _: &mut Wm,
        _: &DisplayHandle,
        _: &Client,
        manager: New<ZwlrScreencopyManagerV1>,
        init: &mut DataInit<'_, Wm>,
    ) {
        init.init(manager, Self);
    }

    fn can_view(&self, client: &Client) -> bool {
        looks(client)
    }
}

impl Dispatch2<ZwlrScreencopyManagerV1, Wm> for Offer {
    fn request(
        &self,
        _: &mut Wm,
        _: &Client,
        _: &ZwlrScreencopyManagerV1,
        request: zwlr_screencopy_manager_v1::Request,
        _: &DisplayHandle,
        init: &mut DataInit<'_, Wm>,
    ) {
        use zwlr_screencopy_manager_v1::Request;
        let (frame, pointer, output, part) = match request {
            Request::CaptureOutput {
                frame,
                overlay_cursor,
                output,
            } => (frame, overlay_cursor, output, None),
            Request::CaptureOutputRegion {
                frame,
                overlay_cursor,
                output,
                x,
                y,
                width,
                height,
            } => (frame, overlay_cursor, output, Some([x, y, width, height])),
            _ => return,
        };
        let output = Output::from_resource(&output);
        let area = output.as_ref().and_then(|o| within(o, part));
        let frame = init.init(
            frame,
            Wish {
                output,
                area: area.unwrap_or_default(),
                pointer: pointer != 0,
                asked: OnceLock::new(),
            },
        );
        let Some([_, _, w, h]) = area.map(|a| a.map(i32::cast_unsigned)) else {
            return frame.failed();
        };
        frame.buffer(Format::Xrgb8888, w, h, w * 4);
        if frame.version() >= 3 {
            frame.buffer_done();
        }
    }
}

impl Dispatch2<ZwlrScreencopyFrameV1, Wm> for Wish {
    fn request(
        &self,
        wm: &mut Wm,
        _: &Client,
        frame: &ZwlrScreencopyFrameV1,
        request: zwlr_screencopy_frame_v1::Request,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Wm>,
    ) {
        use zwlr_screencopy_frame_v1::Request;
        let (buffer, waits) = match request {
            Request::Copy { buffer } => (buffer, false),
            Request::CopyWithDamage { buffer } => (buffer, true),
            _ => return,
        };
        if self.asked.set(()).is_err() {
            let why = "a picture is taken once";
            return frame.post_error(zwlr_screencopy_frame_v1::Error::AlreadyUsed, why);
        }
        match &self.output {
            Some(output) if wm.outputs().contains(output) => {
                wm.shots.push(Shot {
                    frame: frame.clone(),
                    buffer,
                    output: output.clone(),
                    area: self.area,
                    pointer: self.pointer,
                    waits,
                });
            }
            _ => frame.failed(),
        }
    }

    fn destroyed(&self, wm: &mut Wm, _: ClientId, frame: &ZwlrScreencopyFrameV1) {
        wm.shots.retain(|s| s.frame != *frame);
    }
}

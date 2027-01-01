// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The graphics card and the screens on it.

use crate::kept::kept;
use crate::{
    night::{self, Light},
    places,
    round::Shaders,
    wm::Wm,
};
use makiniri_desk::edid::{self, About};
use smithay::{
    backend::{
        allocator::{
            Fourcc,
            gbm::{GbmAllocator, GbmBufferFlags, GbmDevice},
        },
        drm::{
            DrmDevice, DrmDeviceFd, DrmEvent, DrmEventMetadata, DrmEventTime,
            compositor::DrmCompositor,
            exporter::gbm::{GbmFramebufferExporter, NodeFilter},
            output::{DrmOutput, DrmOutputManager, DrmOutputRenderElements},
        },
        egl::{EGLContext, EGLDisplay},
        renderer::gles::GlesRenderer,
        session::Session,
        udev::{UdevBackend, UdevEvent, primary_gpu},
    },
    desktop::layer_map_for_output,
    output::{Mode, Output, PhysicalProperties, Subpixel},
    reexports::{
        drm::control::{Device, Mode as DrmMode, ModeTypeFlags, connector, crtc, property},
        rustix::fs::OFlags,
        wayland_server::backend::GlobalId,
    },
    utils::{Clock, DeviceFd, Logical, Monotonic, Physical, Size},
};
use std::{error::Error, path::PathBuf, time::Duration};

type Allocator = GbmAllocator<DrmDeviceFd>;
type Exporter = GbmFramebufferExporter<DrmDeviceFd>;
/// Each picture carries whether it hid the desktop.
type Manager = DrmOutputManager<Allocator, Exporter, bool, DrmDeviceFd>;

/// The card that draws and shows.
pub struct Card {
    pub manager: Manager,
    pub renderer: GlesRenderer,
    pub shaders: Shaders,
    /// Its screens, left to right.
    pub heads: Vec<Head>,
    /// False while another session has the screens.
    pub active: bool,
    /// Every screen sleeps, also one that connects now.
    pub asleep: bool,
}

impl Card {
    /// Whether a person can see one of its screens.
    pub fn lit(&self) -> bool {
        self.active && self.heads.iter().any(|h| h.now != Now::Off)
    }

    /// Give every screen its colours; another session may have changed them.
    fn colour(&self) {
        for head in &self.heads {
            let done = night::apply(self.manager.device(), head);
            kept(done, format_args!("the colours of {}", head.output.name()));
        }
    }
}

/// What a screen does now.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Now {
    /// It can take a picture.
    Ready,
    /// Its last picture is not on the screen yet.
    Waits,
    /// Dark, to save power.
    Off,
}

/// One screen.
pub struct Head {
    pub output: Output,
    pub drm: DrmOutput<Allocator, Exporter, bool, DrmDeviceFd>,
    pub connector: connector::Handle,
    /// What it can show.
    pub modes: Vec<(i32, i32, i32, bool)>,
    global: GlobalId,
    /// Something changed since its last picture.
    pub stale: bool,
    /// It shows a picture without the desktop.
    pub covered: bool,
    /// The night light, while a program sets one.
    pub light: Option<Light>,
    pub now: Now,
}

/// An output's size in pixels, as it is turned.
pub fn pixels(output: &Output) -> Size<i32, Physical> {
    let mode = output.current_mode().map_or((0, 0).into(), |m| m.size);
    output.current_transform().transform_size(mode)
}

/// An output's size in the units windows are placed in.
pub fn size(output: &Output) -> Size<i32, Logical> {
    pixels(output)
        .to_f64()
        .to_logical(output.current_scale().fractional_scale())
        .to_i32_round()
}

impl Head {
    /// Go dark. One that cannot stays on.
    fn sleep(&mut self) {
        let done = || self.drm.with_compositor(DrmCompositor::clear);
        let name = self.output.name();
        if self.now == Now::Off || kept(done(), format_args!("{name} stays on")).is_some() {
            self.now = Now::Off;
            self.stale = true;
        }
    }
}

impl Wm {
    /// Find the card, start it and light its screens.
    pub fn open_card(&mut self) -> Result<(), Box<dyn Error>> {
        let seat = self.session.seat();
        let (card, notifier) = self.init_card(&seat)?;
        crate::ask::offer_card(&mut self.protocols.memory, &self.display, &card.renderer);
        self.card = Some(card);
        self.watch_card(&seat, notifier)?;
        self.find_screens();
        Ok(())
    }

    fn init_card(&mut self, seat: &str) -> Result<(Card, smithay::backend::drm::DrmDeviceNotifier), Box<dyn Error>> {
        let chosen = std::env::var_os("MAKINIRI_CARD").map(PathBuf::from);
        let path = chosen.or(primary_gpu(seat)?).ok_or("no graphics card on this seat")?;
        let how = OFlags::RDWR | OFlags::CLOEXEC | OFlags::NOCTTY | OFlags::NONBLOCK;
        let fd = DrmDeviceFd::new(DeviceFd::from(self.session.open(&path, how)?));
        let (device, notifier) = DrmDevice::new(fd.clone(), true)?;
        let gbm = GbmDevice::new(fd)?;
        let mut renderer = renderer(&gbm)?;
        let shaders = Shaders::new(&mut renderer)?;
        let allocator = GbmAllocator::new(gbm.clone(), GbmBufferFlags::RENDERING | GbmBufferFlags::SCANOUT);
        let formats = renderer.egl_context().dmabuf_render_formats().clone();
        let exporter = GbmFramebufferExporter::new(gbm.clone(), NodeFilter::None);
        let colours = [Fourcc::Xrgb8888, Fourcc::Argb8888];
        let manager = DrmOutputManager::new(device, allocator, exporter, Some(gbm), colours, formats);
        let card = Card {
            manager,
            renderer,
            shaders,
            heads: Vec::new(),
            active: true,
            asleep: false,
        };
        Ok((card, notifier))
    }

    fn watch_card(
        &mut self,
        seat: &str,
        notifier: smithay::backend::drm::DrmDeviceNotifier,
    ) -> Result<(), Box<dyn Error>> {
        self.events.insert_source(notifier, |event, meta, wm| match event {
            DrmEvent::VBlank(crtc) => wm.shown(crtc, meta.as_ref()),
            DrmEvent::Error(why) => eprintln!("makiniri: the graphics card: {why}"),
        })?;
        self.events.insert_source(UdevBackend::new(seat)?, |event, _, wm| {
            if matches!(event, UdevEvent::Changed { .. }) {
                wm.find_screens();
            }
        })?;
        Ok(())
    }

    /// Screens were plugged in or out, or the card just started.
    pub fn find_screens(&mut self) {
        let Some(mut card) = self.card.take() else { return };
        let found = self.wanted(card.manager.device());
        let order: Vec<_> = found.iter().map(|(info, _)| info.handle()).collect();
        self.drop_gone_heads(&mut card, &found);
        self.add_new_heads(&mut card, found);
        // In the order of the card, so that a screen returns to its place.
        card.heads.sort_by_key(|h| order.iter().position(|c| *c == h.connector));
        let outputs: Vec<_> = card.heads.iter().map(|h| h.output.clone()).collect();
        let sizes: Vec<_> = outputs.iter().map(|o| (size(o).w, size(o).h)).collect();
        let wishes: Vec<_> = outputs.iter().map(|o| self.wished_place(o)).collect();
        for (output, at) in outputs.iter().zip(places::corners(&sizes, &wishes)) {
            output.change_current_state(None, None, None, Some(at.into()));
        }
        self.card = Some(card);
        self.screens_changed();
        self.dirty = true;
    }

    fn drop_gone_heads(&mut self, card: &mut Card, found: &[(connector::Info, crtc::Handle)]) {
        let stays = |h: &Head| found.iter().any(|(info, _)| info.handle() == h.connector);
        let (stay, gone) = std::mem::take(&mut card.heads).into_iter().partition(stays);
        card.heads = stay;
        for head in gone {
            head.light.iter().for_each(Light::end);
            for layer in layer_map_for_output(&head.output).layers() {
                layer.layer_surface().send_close();
            }
            self.display.remove_global::<Self>(head.global);
        }
    }

    fn add_new_heads(&self, card: &mut Card, found: Vec<(connector::Info, crtc::Handle)>) {
        for (info, crtc) in found {
            if card.heads.iter().any(|h| h.connector == info.handle()) {
                continue;
            }
            let lit = self.light(card, &info, crtc);
            if let Some(mut head) = kept(lit, format_args!("{} does not start", name(&info))) {
                if card.asleep {
                    head.sleep();
                }
                card.heads.push(head);
                // What ran before may have left its night light.
                card.colour();
            }
        }
    }

    fn light(&self, card: &mut Card, info: &connector::Info, crtc: crtc::Handle) -> Result<Head, Box<dyn Error>> {
        let output = Output::new(name(info), properties(card.manager.device(), info));
        let mode = self.shape(&output, info).ok_or("it has no mode")?;
        let nothing = DrmOutputRenderElements::<GlesRenderer, crate::draw::Piece>::default();
        let (card, renderer) = (&mut card.manager, &mut card.renderer);
        let drm = card
            .lock()
            .initialize_output(crtc, mode, &[info.handle()], &output, None, renderer, &nothing)?;
        Ok(Head {
            global: output.create_global::<Self>(&self.display),
            connector: info.handle(),
            modes: info.modes().iter().map(plain_mode).collect(),
            output,
            drm,
            stale: true,
            covered: false,
            light: None,
            now: Now::Ready,
        })
    }

    fn head(&mut self, crtc: crtc::Handle) -> Option<&mut Head> {
        self.card.as_mut()?.heads.iter_mut().find(|h| h.drm.crtc() == crtc)
    }

    /// A picture is on the screen.
    fn shown(&mut self, crtc: crtc::Handle, meta: Option<&DrmEventMetadata>) {
        let Some(head) = self.head(crtc) else { return };
        if let Some(Some(hidden)) = kept(head.drm.frame_submitted(), "a picture was lost") {
            head.covered = hidden;
        }
        // The card says when that was. We hear of it later, and not always
        // equally late.
        let late = meta.map_or(Duration::ZERO, |meta| match meta.time {
            DrmEventTime::Monotonic(at) => Duration::from(Clock::<Monotonic>::new().now()).saturating_sub(at),
            DrmEventTime::Realtime(_) => Duration::ZERO,
        });
        self.ready(crtc, late);
    }

    /// The screen may have its next picture, since so long.
    pub fn ready(&mut self, crtc: crtc::Handle, late: Duration) {
        self.count(crtc, late);
        let late = u64::try_from(late.as_millis()).unwrap_or(0);
        self.moves.beat = self.moves.beat.max(self.since_start().saturating_sub(late));
        if let Some(head) = self.head(crtc).filter(|h| h.now == Now::Waits) {
            head.now = Now::Ready;
        }
    }

    /// Another session takes the screens.
    pub fn pause(&mut self) {
        if let Some(card) = &mut self.card {
            card.active = false;
            card.manager.pause();
        }
    }

    /// They are ours again.
    pub fn resume(&mut self) {
        if let Some(card) = &mut self.card {
            kept(card.manager.lock().activate(true), "the screens do not return");
            card.active = true;
            card.colour();
            for head in &mut card.heads {
                if head.now == Now::Waits {
                    head.now = Now::Ready;
                }
                head.stale = true;
                head.drm.reset_buffers();
            }
        }
        self.find_screens();
    }

    /// Switch every screen off, or on again.
    pub fn light_screens(&mut self, on: bool) {
        let Some(card) = &mut self.card else { return };
        card.asleep = !on;
        for head in &mut card.heads {
            if !on {
                head.sleep();
            } else if head.now == Now::Off {
                head.now = Now::Ready;
                head.stale = true;
            }
        }
    }

    /// A person is there. The screens do not wait for the shell, which may
    /// be busy or gone. Whether they were dark.
    pub fn wake_screens(&mut self) -> bool {
        let dark = self.card.as_ref().is_some_and(|card| card.asleep);
        if dark {
            self.light_screens(true);
            self.dirty = true;
        }
        dark
    }
}

/// What draws, on this card.
#[allow(unsafe_code)]
fn renderer(gbm: &GbmDevice<DrmDeviceFd>) -> Result<GlesRenderer, Box<dyn Error>> {
    // SAFETY: the display is made from a device that it keeps open itself.
    let display = unsafe { EGLDisplay::new(gbm.clone())? };
    let context = EGLContext::new(&display)?;
    // SAFETY: the context is new and is used by no other thread.
    Ok(unsafe { GlesRenderer::new(context)? })
}

/// For a screen that does not say.
pub const UNKNOWN: &str = "Unknown";

/// What a screen says of itself.
fn about(device: &DrmDevice, info: &connector::Info) -> Option<About> {
    let all = device.get_properties(info.handle()).ok()?;
    let is_edid = |p: &property::Handle| {
        let info = device.get_property(*p);
        info.is_ok_and(|info| info.name().to_bytes() == b"EDID")
    };
    let (_, blob) = all.iter().find(|(p, _)| is_edid(p))?;
    edid::read(&device.get_property_blob(*blob).ok()?)
}

/// The same as an output has it, whether it is lit or not.
pub fn properties(device: &DrmDevice, info: &connector::Info) -> PhysicalProperties {
    let (across, down) = info.size().unwrap_or_default();
    let about = about(device, info).unwrap_or_default();
    let said = |text: Option<String>| text.unwrap_or_else(|| UNKNOWN.into());
    PhysicalProperties {
        size: (across.cast_signed(), down.cast_signed()).into(),
        subpixel: Subpixel::Unknown,
        make: said(about.make),
        model: said(about.model),
        serial_number: said(about.serial),
    }
}

/// Such as `eDP-1`.
pub fn name(info: &connector::Info) -> String {
    format!("{}-{}", info.interface().as_str(), info.interface_id())
}

/// Width, height, thousandths of a hertz, and whether the screen prefers it.
pub fn plain_mode(mode: &DrmMode) -> (i32, i32, i32, bool) {
    let ((w, h), exact) = (mode.size(), Mode::from(*mode));
    (
        i32::from(w),
        i32::from(h),
        exact.refresh,
        mode.mode_type().contains(ModeTypeFlags::PREFERRED),
    )
}

/// Every connector that has a screen, with a part of the card to drive it.
pub fn connected(device: &DrmDevice) -> Vec<(connector::Info, crtc::Handle)> {
    let Ok(all) = device.resource_handles() else {
        return vec![];
    };
    let mut found: Vec<(connector::Info, crtc::Handle)> = Vec::new();
    for handle in all.connectors() {
        let Ok(info) = device.get_connector(*handle, true) else {
            continue;
        };
        if info.state() != connector::State::Connected || info.modes().is_empty() {
            continue;
        }
        let encoders = info.encoders().iter().filter_map(|e| device.get_encoder(*e).ok());
        let mut can = encoders.flat_map(|e| all.filter_crtcs(e.possible_crtcs()));
        if let Some(crtc) = can.find(|c| found.iter().all(|(_, used)| used != c)) {
            found.push((info, crtc));
        }
    }
    found
}

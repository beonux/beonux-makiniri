// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The graphics card and the screens on it.

use crate::{
    night::{self, Light},
    plain,
    round::Shaders,
    wm::Wm,
};
use makiniri_desk::{
    Screen,
    edid::{self, About},
};
use makiniri_ipc::Shape;
use smithay::{
    backend::{
        allocator::{
            Fourcc,
            gbm::{GbmAllocator, GbmBufferFlags, GbmDevice},
        },
        drm::{
            DrmDevice, DrmDeviceFd, DrmEvent,
            compositor::DrmCompositor,
            exporter::gbm::{GbmFramebufferExporter, NodeFilter},
            output::{DrmOutput, DrmOutputManager, DrmOutputRenderElements},
        },
        egl::{EGLContext, EGLDisplay},
        renderer::{element::memory::MemoryRenderBuffer, gles::GlesRenderer},
        session::Session,
        udev::{UdevBackend, UdevEvent, primary_gpu},
    },
    desktop::layer_map_for_output,
    output::{Mode, Output, PhysicalProperties, Scale, Subpixel},
    reexports::{
        drm::control::{Device, Mode as DrmMode, ModeTypeFlags, connector, crtc, property},
        rustix::fs::OFlags,
        wayland_server::backend::GlobalId,
    },
    utils::{DeviceFd, Logical, Size, Transform},
};
use std::{error::Error, path::PathBuf};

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
}

impl Card {
    /// Whether a person can see one of its screens.
    pub fn lit(&self) -> bool {
        self.active && self.heads.iter().any(|h| h.now != Now::Off)
    }

    /// Give every screen its colours; another session may have changed them.
    fn colour(&self) {
        for head in &self.heads {
            if let Err(why) = night::apply(self.manager.device(), head) {
                eprintln!("makiniri: the colours of {}: {why}", head.output.name());
            }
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
    connector: connector::Handle,
    global: GlobalId,
    /// The pointer at this screen's scale.
    pub arrow: MemoryRenderBuffer,
    /// Something changed since its last picture.
    pub stale: bool,
    /// It shows a picture without the desktop.
    pub covered: bool,
    /// The night light, while a program sets one.
    pub light: Option<Light>,
    pub now: Now,
}

/// An output's size in the units windows are placed in.
pub fn size(output: &Output) -> Size<i32, Logical> {
    let pixels = output.current_mode().map_or((0, 0).into(), |m| m.size);
    pixels
        .to_f64()
        .to_logical(output.current_scale().fractional_scale())
        .to_i32_round()
}

impl Wm {
    /// Find the card, start it and light its screens.
    pub fn open_card(&mut self) -> Result<(), Box<dyn Error>> {
        let seat = self.session.seat();
        let chosen = std::env::var_os("MAKINIRI_CARD").map(PathBuf::from);
        let path = chosen.or(primary_gpu(&seat)?).ok_or("no graphics card on this seat")?;
        let fd = self.session.open(
            &path,
            OFlags::RDWR | OFlags::CLOEXEC | OFlags::NOCTTY | OFlags::NONBLOCK,
        )?;
        let fd = DrmDeviceFd::new(DeviceFd::from(fd));
        let (device, notifier) = DrmDevice::new(fd.clone(), true)?;
        let gbm = GbmDevice::new(fd)?;
        let mut renderer = renderer(&gbm)?;
        let shaders = Shaders::new(&mut renderer)?;
        let allocator = GbmAllocator::new(gbm.clone(), GbmBufferFlags::RENDERING | GbmBufferFlags::SCANOUT);
        let formats = renderer.egl_context().dmabuf_render_formats().clone();
        let exporter = GbmFramebufferExporter::new(gbm.clone(), NodeFilter::None);
        let colours = [Fourcc::Xrgb8888, Fourcc::Argb8888];
        let manager = DrmOutputManager::new(device, allocator, exporter, Some(gbm), colours, formats);
        crate::ask::offer_card(&mut self.protocols.memory, &self.display, &renderer);
        self.card = Some(Card {
            manager,
            renderer,
            shaders,
            heads: Vec::new(),
            active: true,
        });
        self.events.insert_source(notifier, |event, _, wm| match event {
            DrmEvent::VBlank(crtc) => wm.shown(crtc),
            DrmEvent::Error(why) => eprintln!("makiniri: the graphics card: {why}"),
        })?;
        self.events.insert_source(UdevBackend::new(&seat)?, |event, _, wm| {
            if matches!(event, UdevEvent::Changed { .. }) {
                wm.find_screens();
            }
        })?;
        self.find_screens();
        Ok(())
    }

    /// Screens were plugged in or out, or the card just started.
    pub fn find_screens(&mut self) {
        let Some(mut card) = self.card.take() else { return };
        let found = connected(card.manager.device());
        let order: Vec<_> = found.iter().map(|(info, _)| info.handle()).collect();
        let stays = |h: &Head| found.iter().any(|(info, _)| info.handle() == h.connector);
        let (kept, gone) = std::mem::take(&mut card.heads).into_iter().partition(stays);
        card.heads = kept;
        for head in gone {
            head.light.iter().for_each(Light::end);
            for layer in layer_map_for_output(&head.output).layers() {
                layer.layer_surface().send_close();
            }
            self.display.remove_global::<Self>(head.global);
        }
        for (info, crtc) in found {
            if card.heads.iter().all(|h| h.connector != info.handle()) {
                match self.light(&mut card, &info, crtc) {
                    Ok(head) => {
                        card.heads.push(head);
                        // What ran before may have left its night light.
                        card.colour();
                    }
                    Err(why) => eprintln!("makiniri: {} does not start: {why}", name(&info)),
                }
            }
        }
        // In the order of the card, so that a screen returns to its place.
        card.heads.sort_by_key(|h| order.iter().position(|c| *c == h.connector));
        let mut left = 0;
        for head in &card.heads {
            head.output
                .change_current_state(None, None, None, Some((left, 0).into()));
            left += size(&head.output).w;
        }
        self.card = Some(card);
        self.screens_changed();
        self.dirty = true;
    }

    fn light(&self, card: &mut Card, info: &connector::Info, crtc: crtc::Handle) -> Result<Head, Box<dyn Error>> {
        let (across, down) = info.size().unwrap_or_default();
        let about = about(card.manager.device(), info).unwrap_or_default();
        let said = |text: Option<String>| text.unwrap_or_else(|| UNKNOWN.into());
        let output = Output::new(
            name(info),
            PhysicalProperties {
                size: (across.cast_signed(), down.cast_signed()).into(),
                subpixel: Subpixel::Unknown,
                make: said(about.make),
                model: said(about.model),
                serial_number: said(about.serial),
            },
        );
        let mode = self.shape(&output, info).ok_or("it has no mode")?;
        let scale = output.current_scale().fractional_scale();
        let nothing = DrmOutputRenderElements::<GlesRenderer, crate::draw::Piece>::default();
        let drm = card.manager.lock().initialize_output(
            crtc,
            mode,
            &[info.handle()],
            &output,
            None,
            &mut card.renderer,
            &nothing,
        )?;
        Ok(Head {
            global: output.create_global::<Self>(&self.display),
            arrow: crate::draw::arrow(scale),
            connector: info.handle(),
            output,
            drm,
            stale: true,
            covered: false,
            light: None,
            now: Now::Ready,
        })
    }

    /// Give an output the size and the scale that a person asked for, or
    /// else ours. The last wish counts. Its mode comes back.
    fn shape(&self, output: &Output, info: &connector::Info) -> Option<DrmMode> {
        let about = output.physical_properties();
        let identity = format!("{} {} {}", about.make, about.model, about.serial_number);
        let (mut size, mut scale) = (None, None);
        for (name, wish) in self.setup.screens.iter().chain(&self.wishes) {
            if *name == output.name() || *name == identity {
                match wish {
                    Shape::Mode(wish) => size = *wish,
                    Shape::Scale(wish) => scale = *wish,
                }
            }
        }
        let modes: Vec<_> = info.modes().iter().map(plain_mode).collect();
        let best = plain::best_mode(&modes)?;
        let at = size.and_then(|wish| plain::mode_like(&modes, wish)).unwrap_or(best);
        let wayland = |(w, h, refresh, _): (i32, i32, i32, bool)| Mode {
            size: (w, h).into(),
            refresh,
        };
        let (w, h, ..) = modes[at];
        let scale = scale.unwrap_or_else(|| plain::scale((w, h), (about.size.w, about.size.h)));
        output.change_current_state(
            Some(wayland(modes[at])),
            Some(Transform::Normal),
            Some(Scale::Fractional(scale)),
            None,
        );
        output.set_preferred(wayland(modes[best]));
        info.modes().get(at).copied()
    }

    /// Give every screen the size and scale that is wished for now.
    pub fn shape_screens(&mut self) {
        let Some(mut card) = self.card.take() else { return };
        for (info, _) in connected(card.manager.device()) {
            let Some(head) = card.heads.iter_mut().find(|h| h.connector == info.handle()) else {
                continue;
            };
            let before = (head.output.current_mode(), head.output.current_scale());
            let Some(mode) = self.shape(&head.output, &info) else {
                continue;
            };
            let after = (head.output.current_mode(), head.output.current_scale());
            if before.0 != after.0 {
                let nothing = DrmOutputRenderElements::<GlesRenderer, crate::draw::Piece>::default();
                if let Err(why) = head.drm.use_mode(mode, &mut card.renderer, &nothing) {
                    eprintln!("makiniri: {} keeps its size: {why}", head.output.name());
                    head.output.change_current_state(before.0, None, Some(before.1), None);
                }
            }
            head.arrow = crate::draw::arrow(head.output.current_scale().fractional_scale());
            head.stale = true;
            crate::scale::tell_bars(&head.output);
            layer_map_for_output(&head.output).arrange();
        }
        self.card = Some(card);
        self.find_screens();
    }

    /// Tell the desk what screens there are and what the bars leave free.
    pub fn screens_changed(&mut self) {
        let screens = self.outputs().into_iter().map(|output| {
            let (at, size) = (output.current_location(), size(&output));
            let free = layer_map_for_output(&output).non_exclusive_zone();
            let mode = output
                .current_mode()
                .map_or((0, 0, 0), |m| (m.size.w, m.size.h, m.refresh));
            let about = output.physical_properties();
            Screen {
                name: output.name(),
                make: about.make,
                model: about.model,
                serial: Some(about.serial_number).filter(|s| s != UNKNOWN),
                mode,
                area: [at.x, at.y, size.w, size.h],
                free: [at.x + free.loc.x, at.y + free.loc.y, free.size.w, free.size.h],
                scale: output.current_scale().fractional_scale(),
            }
        });
        if let Err(why) = self.desk.set_screens(screens.collect()) {
            eprintln!("makiniri: the screens stay as they were: {why}");
        }
        self.dirty = true;
    }

    fn head(&mut self, crtc: crtc::Handle) -> Option<&mut Head> {
        self.card.as_mut()?.heads.iter_mut().find(|h| h.drm.crtc() == crtc)
    }

    /// A picture is on the screen.
    fn shown(&mut self, crtc: crtc::Handle) {
        let Some(head) = self.head(crtc) else { return };
        match head.drm.frame_submitted() {
            Ok(Some(hidden)) => head.covered = hidden,
            Ok(None) => {}
            Err(why) => eprintln!("makiniri: a picture was lost: {why}"),
        }
        self.ready(crtc);
    }

    /// The screen may have its next picture.
    pub fn ready(&mut self, crtc: crtc::Handle) {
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
            if let Err(why) = card.manager.lock().activate(true) {
                eprintln!("makiniri: the screens do not return: {why}");
            }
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
        for head in self.card.iter_mut().flat_map(|c| &mut c.heads) {
            if !on
                && head.now != Now::Off
                && let Err(why) = head.drm.with_compositor(DrmCompositor::clear)
            {
                eprintln!("makiniri: {} stays on: {why}", head.output.name());
                continue;
            }
            head.now = if on { Now::Ready } else { Now::Off };
            head.stale = true;
        }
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
const UNKNOWN: &str = "Unknown";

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

/// Such as `eDP-1`.
fn name(info: &connector::Info) -> String {
    format!("{}-{}", info.interface().as_str(), info.interface_id())
}

/// Width, height, thousandths of a hertz, and whether the screen prefers it.
fn plain_mode(mode: &DrmMode) -> (i32, i32, i32, bool) {
    let ((w, h), exact) = (mode.size(), Mode::from(*mode));
    (
        i32::from(w),
        i32::from(h),
        exact.refresh,
        mode.mode_type().contains(ModeTypeFlags::PREFERRED),
    )
}

/// Every connector that has a screen, with a part of the card to drive it.
fn connected(device: &DrmDevice) -> Vec<(connector::Info, crtc::Handle)> {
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

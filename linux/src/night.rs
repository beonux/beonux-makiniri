// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The night light: a program says how much of each colour a screen shows.
//!
//! The shell decides the colours and the hours. Here is only the protocol
//! (`wlr-gamma-control`) and the card's own table, so warm light costs no
//! drawing and is in no screenshot. One program at a time has a screen; when
//! it lets go or ends, the screen has its own colours again.

use crate::kept::kept;
use crate::{
    card::Head,
    named::trusted,
    plain::{self, Ramps},
    wm::Wm,
};
use smithay::{
    backend::drm::DrmDevice,
    output::Output,
    reexports::{
        drm::control::{Device, crtc},
        wayland_protocols_wlr::gamma_control::v1::server::{
            zwlr_gamma_control_manager_v1::{self, ZwlrGammaControlManagerV1},
            zwlr_gamma_control_v1::{self, ZwlrGammaControlV1},
        },
        wayland_server::{Client, DataInit, DisplayHandle, New, Resource, backend::ClientId},
    },
    wayland::{Dispatch2, GlobalDispatch2},
};
use std::{
    fs::File,
    io,
    os::{fd::OwnedFd, unix::fs::FileExt},
};

/// Who sets the colours of a screen, and to what.
pub struct Light {
    control: ZwlrGammaControlV1,
    ramps: Option<Ramps>,
}

/// The offer to programs, and what one gets that takes it.
pub struct Offer;

/// Let programs that run outside a sandbox set the night light.
pub fn offer(display: &DisplayHandle) {
    display.create_global::<Wm, ZwlrGammaControlManagerV1, _>(1, Offer);
}

/// How many steps the card has for each colour of a screen; 0 is none.
fn steps(card: &DrmDevice, crtc: crtc::Handle) -> u32 {
    card.get_crtc(crtc).map_or(0, |info| info.gamma_length())
}

/// Give the card what this screen shall have: its program's colours, or its own.
pub fn apply(card: &DrmDevice, head: &Head) -> io::Result<()> {
    let crtc = head.drm.crtc();
    let steps = steps(card, crtc);
    let own = || plain::own_colours(steps);
    let chosen = head.light.as_ref().and_then(|l| l.ramps.clone());
    let [red, green, blue] = chosen.unwrap_or_else(own);
    // A card without such colours has none to set.
    if steps > 0 {
        card.set_gamma(crtc, &red, &green, &blue)
    } else {
        Ok(())
    }
}

/// The colours in a file. Only a real file of the right length is read, so
/// that no program can make the window manager wait for it.
fn read(file: OwnedFd, steps: u32) -> Option<Ramps> {
    let (file, length) = (File::from(file), u64::from(steps) * 6);
    let about = file.metadata().ok()?;
    if !about.is_file() || about.len() != length {
        return None;
    }
    let mut bytes = vec![0; usize::try_from(length).ok()?];
    file.read_exact_at(&mut bytes, 0).ok()?;
    plain::ramps(&bytes)
}

impl Head {
    fn lit_by(&self, control: &ZwlrGammaControlV1) -> bool {
        self.light.as_ref().is_some_and(|l| l.control == *control)
    }
}

impl Wm {
    /// A program wants the colours of a screen.
    fn take_light(&mut self, control: ZwlrGammaControlV1, output: Option<&Output>) {
        let Some(card) = &mut self.card else {
            return control.failed();
        };
        let device = card.manager.device();
        let head = card.heads.iter_mut().find(|h| Some(&h.output) == output);
        match head.map(|h| (steps(device, h.drm.crtc()), h)) {
            Some((steps, head)) if steps > 1 && head.light.is_none() => {
                control.gamma_size(steps);
                head.light = Some(Light { control, ramps: None });
            }
            _ => control.failed(),
        }
    }

    /// It says what they are.
    fn set_light(&mut self, control: &ZwlrGammaControlV1, file: OwnedFd) {
        let Some(card) = &mut self.card else { return };
        let device = card.manager.device();
        let head = card.heads.iter_mut().find(|h| h.lit_by(control));
        let Some(head) = head else { return };
        let Some(ramps) = read(file, steps(device, head.drm.crtc())) else {
            let why = "the table is not a file of three ramps of the size that was told";
            return control.post_error(zwlr_gamma_control_v1::Error::InvalidGamma, why);
        };
        if let Some(light) = &mut head.light {
            light.ramps = Some(ramps);
        }
        // Another session has the card now; this one's colours return with it.
        let wrong = format_args!("{} keeps its colours", head.output.name());
        let done = !card.active || kept(apply(device, head), wrong).is_some();
        head.light.take_if(|_| !done).iter().for_each(Light::end);
    }

    /// It lets go.
    fn drop_light(&mut self, control: &ZwlrGammaControlV1) {
        let Some(card) = &mut self.card else { return };
        let head = card.heads.iter_mut().find(|h| h.lit_by(control));
        let Some(head) = head else { return };
        head.light = None;
        if card.active {
            let done = apply(card.manager.device(), head);
            kept(done, format_args!("{} keeps the night light", head.output.name()));
        }
    }
}

impl Light {
    /// The screen is gone.
    pub fn end(&self) {
        self.control.failed();
    }
}

impl GlobalDispatch2<ZwlrGammaControlManagerV1, Wm> for Offer {
    fn bind(
        &self,
        _: &mut Wm,
        _: &DisplayHandle,
        _: &Client,
        manager: New<ZwlrGammaControlManagerV1>,
        init: &mut DataInit<'_, Wm>,
    ) {
        init.init(manager, Self);
    }

    fn can_view(&self, client: &Client) -> bool {
        trusted(client)
    }
}

impl Dispatch2<ZwlrGammaControlManagerV1, Wm> for Offer {
    fn request(
        &self,
        wm: &mut Wm,
        _: &Client,
        _: &ZwlrGammaControlManagerV1,
        request: zwlr_gamma_control_manager_v1::Request,
        _: &DisplayHandle,
        init: &mut DataInit<'_, Wm>,
    ) {
        if let zwlr_gamma_control_manager_v1::Request::GetGammaControl { id, output } = request {
            let control = init.init(id, Self);
            wm.take_light(control, Output::from_resource(&output).as_ref());
        }
    }
}

impl Dispatch2<ZwlrGammaControlV1, Wm> for Offer {
    fn request(
        &self,
        wm: &mut Wm,
        _: &Client,
        control: &ZwlrGammaControlV1,
        request: zwlr_gamma_control_v1::Request,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Wm>,
    ) {
        if let zwlr_gamma_control_v1::Request::SetGamma { fd } = request {
            wm.set_light(control, fd);
        }
    }

    fn destroyed(&self, wm: &mut Wm, _: ClientId, control: &ZwlrGammaControlV1) {
        wm.drop_light(control);
    }
}

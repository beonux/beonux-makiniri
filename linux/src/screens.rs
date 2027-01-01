// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a person wishes of each screen, and what the desk hears of them:
//! on or off, its size, scale, turn and place.

use crate::kept::kept;
use crate::{
    card::{UNKNOWN, connected, name, plain_mode, properties, size},
    plain,
    wm::Wm,
};
use makiniri_desk::Screen;
use makiniri_ipc::Shape;
use smithay::{
    backend::{
        drm::{DrmDevice, output::DrmOutputRenderElements},
        renderer::gles::GlesRenderer,
    },
    desktop::layer_map_for_output,
    output::{Mode, Output, PhysicalProperties, Scale},
    reexports::drm::control::{Mode as DrmMode, connector, crtc},
    utils::Transform,
    wayland::output::OutputHandler,
};

impl OutputHandler for Wm {}

/// The ways to turn a screen, in the order of `makiniri_ipc::TURNS`.
const TURNS: [Transform; 8] = [
    Transform::Normal,
    Transform::_90,
    Transform::_180,
    Transform::_270,
    Transform::Flipped,
    Transform::Flipped90,
    Transform::Flipped180,
    Transform::Flipped270,
];

fn turned(turn: u8) -> Transform {
    TURNS.get(usize::from(turn)).copied().unwrap_or_default()
}

fn turn(output: &Output) -> u8 {
    let at = TURNS.iter().position(|t| *t == output.current_transform());
    at.and_then(|at| u8::try_from(at).ok()).unwrap_or(0)
}

type ModeWish = (i32, i32, Option<f64>);

fn wayland_mode((w, h, refresh, _): (i32, i32, i32, bool)) -> Mode {
    Mode {
        size: (w, h).into(),
        refresh,
    }
}

/// The size, the turn and the scale of an output.
fn state(output: &Output) -> (Option<Mode>, Transform, Scale) {
    (
        output.current_mode(),
        output.current_transform(),
        output.current_scale(),
    )
}

impl Wm {
    /// The screens to light. One that a person switched off stays dark
    /// while another one is lit; the shell still hears of it.
    pub fn wanted(&mut self, device: &DrmDevice) -> Vec<(connector::Info, crtc::Handle)> {
        let all = connected(device);
        let is_on = |(info, _): &(connector::Info, crtc::Handle)| {
            let on = self
                .wishes_for(&name(info), &properties(device, info))
                .filter_map(|wish| match wish {
                    Shape::On(on) => Some(*on),
                    _ => None,
                });
            on.last().unwrap_or(true)
        };
        let (lit, dark): (Vec<_>, Vec<_>) = all.into_iter().partition(is_on);
        if lit.is_empty() {
            self.desk.set_dark(Vec::new());
            return dark;
        }
        let asleep = dark.iter().map(|(info, _)| {
            let about = properties(device, info);
            Screen {
                name: name(info),
                make: about.make,
                model: about.model,
                serial: Some(about.serial_number).filter(|s| s != UNKNOWN),
                modes: info.modes().iter().map(plain_mode).collect(),
                mode: None,
                area: [0; 4],
                free: [0; 4],
                scale: 1.0,
                turn: 0,
            }
        });
        self.desk.set_dark(asleep.collect());
        lit
    }

    /// The wishes for this output, the last one last.
    fn wishes_for(&self, name: &str, about: &PhysicalProperties) -> impl Iterator<Item = &Shape> + use<'_> {
        let identity = format!("{} {} {}", about.make, about.model, about.serial_number);
        let name = name.to_owned();
        let all = self.setup.screens.iter().chain(&self.wishes);
        all.filter(move |(of, _)| *of == name || *of == identity)
            .map(|(_, wish)| wish)
    }

    pub fn wished_place(&self, output: &Output) -> Option<(i32, i32)> {
        let places = self
            .wishes_for(&output.name(), &output.physical_properties())
            .filter_map(|wish| match wish {
                Shape::Place(at) => Some(*at),
                _ => None,
            });
        places.last().flatten()
    }

    /// Give an output the size and the scale that a person asked for, or
    /// else ours. The last wish counts. Its mode comes back.
    pub fn shape(&self, output: &Output, info: &connector::Info) -> Option<DrmMode> {
        let about = output.physical_properties();
        let (size, scale, turn) = self.shape_wishes(&output.name(), &about);
        let modes: Vec<_> = info.modes().iter().map(plain_mode).collect();
        let best = plain::best_mode(&modes)?;
        let at = size.and_then(|wish| plain::mode_like(&modes, wish)).unwrap_or(best);
        let (w, h, ..) = modes[at];
        let scale = scale.unwrap_or_else(|| plain::scale((w, h), (about.size.w, about.size.h)));
        output.change_current_state(
            Some(wayland_mode(modes[at])),
            Some(turned(turn)),
            Some(Scale::Fractional(scale)),
            None,
        );
        output.set_preferred(wayland_mode(modes[best]));
        info.modes().get(at).copied()
    }

    fn shape_wishes(&self, name: &str, about: &PhysicalProperties) -> (Option<ModeWish>, Option<f64>, u8) {
        let (mut size, mut scale, mut turn) = (None, None, 0);
        for wish in self.wishes_for(name, about) {
            match wish {
                Shape::Mode(wish) => size = *wish,
                Shape::Scale(wish) => scale = *wish,
                Shape::Turn(wish) => turn = *wish,
                Shape::Place(_) | Shape::On(_) => {}
            }
        }
        (size, scale, turn)
    }

    /// Give every screen the size and scale that is wished for now.
    pub fn shape_screens(&mut self) {
        let Some(mut card) = self.card.take() else { return };
        for (info, _) in connected(card.manager.device()) {
            let head = card.heads.iter_mut().find(|h| h.connector == info.handle());
            let before = head.as_ref().map(|h| state(&h.output));
            let shaped = head.and_then(|h| Some((self.shape(&h.output, &info)?, h)));
            let (Some(before), Some((mode, head))) = (before, shaped) else {
                continue;
            };
            let after = state(&head.output);
            if before.0 != after.0 {
                let nothing = DrmOutputRenderElements::<GlesRenderer, crate::draw::Piece>::default();
                let used = head.drm.use_mode(mode, &mut card.renderer, &nothing);
                let used = kept(used, format_args!("{} keeps its size", head.output.name()));
                let (mode, turn, scale) = used.map_or(before, |()| after);
                head.output.change_current_state(mode, Some(turn), Some(scale), None);
            }
            head.stale = true;
            crate::scale::tell_bars(&head.output);
            layer_map_for_output(&head.output).arrange();
        }
        self.card = Some(card);
        self.find_screens();
    }

    /// Tell the desk what screens there are and what the bars leave free.
    pub fn screens_changed(&mut self) {
        let heads = self.card.iter().flat_map(|c| &c.heads);
        let screens = heads.map(|head| {
            let output = &head.output;
            let (at, size) = (output.current_location(), size(output));
            let free = layer_map_for_output(output).non_exclusive_zone();
            let shows = output.current_mode().map(|m| (m.size.w, m.size.h, m.refresh));
            let about = output.physical_properties();
            Screen {
                name: output.name(),
                make: about.make,
                model: about.model,
                serial: Some(about.serial_number).filter(|s| s != UNKNOWN),
                modes: head.modes.clone(),
                mode: head
                    .modes
                    .iter()
                    .position(|(w, h, rate, _)| Some((*w, *h, *rate)) == shows),
                area: [at.x, at.y, size.w, size.h],
                free: [at.x + free.loc.x, at.y + free.loc.y, free.size.w, free.size.h],
                scale: output.current_scale().fractional_scale(),
                turn: turn(output),
            }
        });
        kept(
            self.desk.set_screens(screens.collect()),
            "the screens stay as they were",
        );
        self.dirty = true;
    }
}

// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What an agent sees: one window, or the windows of a screen on the
//! wallpaper. No part of the shell is on it, so no message, no copied text
//! and no question, no window that a person keeps from a shared screen, and
//! no terminal without a yes of its own.

use crate::{
    acts::{ASK_FIRST, Shown},
    agent::agent_folder,
    card::{Card, pixels},
    copy::{Look, paint},
    draw::{Eyes, Seen},
    png, small,
    terminals::Kind,
    wm::Wm,
};
use makiniri_ipc::{agent_picture, failed};
use smithay::{
    backend::allocator::Fourcc,
    utils::{Rectangle, Scale, Transform},
};
use std::{
    error::Error,
    fs::{DirBuilder, File},
    io::Write,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
};

/// The longer side of a picture, in pixels: enough for a letter to be read
/// at the one end, and as much as an agent can use at the other.
const SIDES: std::ops::RangeInclusive<u32> = 256..=2576;

impl Wm {
    /// Make a picture for the agent that may see one.
    pub fn agent_sees(&mut self, window: Option<u64>, largest: u32) -> String {
        let window = match window.map(u32::try_from).transpose() {
            Ok(None) => None,
            Ok(Some(id)) if self.agent_may_read(id) => Some(id),
            Ok(Some(id)) if self.kind_of(id) == Kind::Terminal => {
                return failed(&format!("{}: {}", ASK_FIRST.0, ASK_FIRST.1));
            }
            _ => return failed("no_window: there is no such window, or the person keeps it private"),
        };
        let done = self.picture_for_agent(window, largest.clamp(*SIDES.start(), *SIDES.end()));
        done.unwrap_or_else(|why| failed(&format!("no_picture: {why}")))
    }

    fn picture_for_agent(&mut self, window: Option<u32>, largest: u32) -> Result<String, Box<dyn Error>> {
        let mut card = self.card.take().ok_or("there is no screen")?;
        let area = self.area_shown(&card, window);
        let picture = match window {
            Some(id) => self.window_picture(&mut card, id, false),
            None => self.screen_picture(&mut card),
        };
        self.card = Some(card);
        let (wide, seen) = picture?;
        let high = u32::try_from(seen.len() / 4)? / wide.max(1);
        let size = small::fit([wide, high], largest);
        let file = png::file(size[0], &small::shrink(&seen, [wide, high], size));

        let folder = agent_folder().ok_or("there is no folder for it")?;
        // Only the newest one is kept, also when the agent leaves them there.
        let _ = std::fs::remove_dir_all(&folder);
        DirBuilder::new().mode(0o700).create(&folder)?;
        self.agents.pictures += 1;
        self.agents.noted.pictures += 1;
        self.agents.shown = Shown {
            picture: self.agents.pictures,
            size,
            ..area
        };
        self.agents.used_window = self.desk.focused();
        let path = folder.join(format!("{}.png", self.agents.pictures));
        let mut to = File::options().write(true).create_new(true).mode(0o600).open(&path)?;
        to.write_all(&file)?;
        Ok(agent_picture(self.agents.pictures, &path.display().to_string(), size))
    }

    /// The part of the desktop that a picture shows, and the windows there.
    /// Of a window that is on no screen it is nothing: nobody can click it.
    fn area_shown(&self, card: &Card, window: Option<u32>) -> Shown {
        let used = window.or(self.desk.focused()).unwrap_or_default();
        let Some(head) = self.head_of(&card.heads, used) else {
            return Shown::default();
        };
        let corner = head.output.current_location();
        let (size, scale) = (pixels(&head.output), head.output.current_scale().fractional_scale());
        let whole = [
            f64::from(corner.x),
            f64::from(corner.y),
            f64::from(size.w) / scale,
            f64::from(size.h) / scale,
        ];
        let place = window.map(|id| self.desk.place_of(id).map_or([0; 4], |(_, area)| area));
        Shown {
            area: place.map_or(whole, |area| area.map(f64::from)),
            windows: self.windows_on(&head.output),
            ..Shown::default()
        }
    }

    /// The screen in use, upright, also when it is turned.
    fn screen_picture(&self, card: &mut Card) -> Result<Look, Box<dyn Error>> {
        let used = self.desk.focused().unwrap_or_default();
        let head = self.head_of(&card.heads, used).ok_or("there is no screen")?;
        let seen = Seen {
            hidden: self.locked.state.hides(),
            pointer: true,
            eyes: Eyes::Agent,
        };
        let pieces = self.pieces(&mut card.renderer, &card.shaders, head, seen);
        let (size, scale) = (pixels(&head.output), head.output.current_scale().fractional_scale());
        let whole = (Fourcc::Abgr8888, Rectangle::from_size((size.w, size.h).into()));
        let upright = (size, Transform::Normal);
        let mut picture = paint(&mut card.renderer, upright, Scale::from(scale), &pieces, whole)?;
        // Where nothing is drawn, a screen is black, not clear.
        picture.iter_mut().skip(3).step_by(4).for_each(|cover| *cover = 255);
        Ok((u32::try_from(size.w)?, picture))
    }
}

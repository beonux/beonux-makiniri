// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! A change to the config file, or to one it includes, is used at once.
//!
//! What is kept is every path that was read, with its text. The kernel says
//! when something changes in their folders; only another text counts, so
//! that a program that writes the same again changes nothing.

use crate::kept::kept;
use crate::{
    session::{self, Files},
    wm::Wm,
};
use smithay::reexports::{
    calloop::{
        Interest, LoopHandle, Mode, PostAction,
        generic::Generic,
        timer::{TimeoutAction, Timer},
    },
    rustix::{
        fs::inotify::{self, CreateFlags, WatchFlags},
        io,
    },
};
use std::{
    collections::BTreeSet,
    error::Error,
    os::fd::OwnedFd,
    path::{Path, PathBuf},
    time::Duration,
};

/// How long to wait for the rest of a change: a program may write several
/// files.
const REST: Duration = Duration::from_millis(144);

/// The files in use, and the one through which the kernel speaks.
pub struct Watch {
    files: Files,
    kernel: OwnedFd,
    /// A look at them is on its way.
    waits: bool,
}

impl Watch {
    /// Watch the config file and those it includes.
    pub fn start(events: &LoopHandle<'static, Wm>, config: Option<&Path>) -> Result<Self, Box<dyn Error>> {
        let kernel = inotify::init(CreateFlags::NONBLOCK | CreateFlags::CLOEXEC)?;
        let source = Generic::new(kernel.try_clone()?, Interest::READ, Mode::Level);
        events.insert_source(source, |_, kernel, wm| {
            let mut news = [0; 4096];
            while io::read(&*kernel, &mut news).is_ok_and(|n| n > 0) {}
            wm.look_soon();
            Ok(PostAction::Continue)
        })?;
        let mut watch = Self {
            files: Files::new(),
            kernel,
            waits: false,
        };
        watch.follow(session::read_now(config).1);
        Ok(watch)
    }

    /// These are the files now. A folder that is watched already stays so.
    fn follow(&mut self, files: Files) {
        // A link has its text in another folder.
        let real = files.iter().filter_map(|(path, _)| path.canonicalize().ok());
        let paths: Vec<_> = files.iter().map(|(path, _)| path.clone()).chain(real).collect();
        // A folder that is not there yet comes in the one above it.
        let above = |path: &PathBuf| path.ancestors().skip(1).find(|f| f.is_dir()).map(Path::to_owned);
        let folders: BTreeSet<PathBuf> = paths.iter().filter_map(above).collect();
        let what = WatchFlags::CREATE
            | WatchFlags::CLOSE_WRITE
            | WatchFlags::MOVED_TO
            | WatchFlags::MOVED_FROM
            | WatchFlags::DELETE;
        for folder in folders {
            let watched = inotify::add_watch(&self.kernel, &folder, what);
            kept(watched, format_args!("changes in {} are not seen", folder.display()));
        }
        self.files = files;
    }
}

impl Wm {
    /// Look at the files when the change is over.
    fn look_soon(&mut self) {
        if self.watch.waits {
            return;
        }
        let added = self.events.insert_source(Timer::from_duration(REST), |_, (), wm| {
            wm.watch.waits = false;
            let (_, files) = session::read_now(wm.config.as_deref());
            let same = files == wm.watch.files;
            wm.watch.follow(files);
            if !same {
                wm.reload();
            }
            TimeoutAction::Drop
        });
        self.watch.waits = added.is_ok();
    }

    /// Read the config file again and note what was read.
    pub fn read_again(&mut self) -> Result<makiniri_desk::setup::Setup, String> {
        let (read, files) = session::read_now(self.config.as_deref());
        self.watch.follow(files);
        read
    }
}

// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Which programs may take pictures of the screen without a question: with
//! `pictures-by` in the config file only those that it names, by the file
//! that runs. A named program that another one started, such as the
//! screenshot tool in the hands of a script, may not: all who stand between
//! it and the session have to be named as well. The same programs alone may
//! draw the parts of the desktop on which a person gives their word.
//!
//! This stops programs that look at the screen by the usual way. A program
//! of the same person that wants to get around it, by letting systemd start
//! a named one, still can: only a sandbox is a wall.

use smithay::{
    reexports::wayland_server::{Client, DisplayHandle, backend::ClientData},
    wayland::compositor::CompositorClientState,
};
use std::{path::PathBuf, sync::OnceLock};

/// What we know of a program.
#[derive(Default)]
pub struct Program {
    compositor: CompositorClientState,
    /// It runs in a sandbox, such as one from Flathub.
    sandboxed: bool,
    /// It may take pictures of the screen: known when it has connected.
    looks: OnceLock<bool>,
}

impl ClientData for Program {}

impl Program {
    /// One that asks from a sandbox.
    pub fn in_a_sandbox() -> Self {
        Self {
            sandboxed: true,
            ..Self::default()
        }
    }

    /// It has connected, and now it shows whether it may take pictures.
    pub fn connected(&self, client: &Client, display: &DisplayHandle, names: Option<&[String]>) {
        let pid = client.get_credentials(display).ok().map(|c| c.pid);
        let _ = self.looks.set(may_look(pid, names));
    }
}

/// Whether a program may draw over others, lock the screen and read the
/// clipboard unasked: not from a sandbox.
pub fn trusted(client: &Client) -> bool {
    client.get_data::<Program>().is_some_and(|p| !p.sandboxed)
}

/// Whether a program may take pictures of the screen without a question.
pub fn looks(client: &Client) -> bool {
    let named = |p: &Program| p.looks.get().is_some_and(|looks| *looks);
    trusted(client) && client.get_data::<Program>().is_some_and(named)
}

/// Whether a program may draw a surface with this name. The pill, the question
/// of an agent and the keyboard belong to the desktop: what a person presses
/// there counts as their word, so a stranger must not draw them.
pub fn may_draw(client: &Client, namespace: &str) -> bool {
    !namespace.starts_with("beonux:") || looks(client)
}

/// The part of a program that the surfaces need.
pub fn surfaces_of(client: &Client) -> &CompositorClientState {
    static NONE: OnceLock<CompositorClientState> = OnceLock::new();
    client
        .get_data::<Program>()
        .map_or_else(|| NONE.get_or_init(CompositorClientState::default), |p| &p.compositor)
}

/// Of a program and those that started it, the nearest first, the ones that
/// have to be named: up to `own`, the window manager itself, or up to the
/// manager of the session, which is the last one.
fn line(pid: i32, parents: &[i32], own: i32) -> Vec<i32> {
    let before = match parents.iter().position(|p| *p == own) {
        Some(at) => &parents[..at],
        None => parents.split_last().map_or(&[][..], |(_, rest)| rest),
    };
    std::iter::once(pid).chain(before.iter().copied()).collect()
}

/// Whether each of these processes runs a file that is named. One that
/// cannot be known is not.
fn all_named(line: &[i32], names: &[String], runs: impl Fn(i32) -> Option<PathBuf>) -> bool {
    let known = |file: PathBuf| names.iter().any(|name| file.as_os_str() == name.as_str());
    line.iter().all(|pid| runs(*pid).is_some_and(known))
}

/// Whether this program may look. Without a list, each one may.
pub fn may_look(pid: Option<i32>, names: Option<&[String]>) -> bool {
    let Some(names) = names else { return true };
    let Some(pid) = pid else { return false };
    let own = std::process::id().cast_signed();
    let line = line(pid, &crate::windows::parents(Some(pid)), own);
    all_named(&line, names, |pid| std::fs::read_link(format!("/proc/{pid}/exe")).ok())
}

#[cfg(test)]
mod tests {
    use super::{all_named, line, may_look};
    use std::path::PathBuf;

    #[test]
    fn those_between_a_program_and_the_session_count() {
        // The screenshot tool from a key: the window manager started it.
        assert_eq!(line(9, &[5, 3, 2], 5), [9]);
        // From the shell, which systemd started.
        assert_eq!(line(9, &[7, 3], 5), [9, 7]);
        // From a script in a terminal, which the window manager started.
        assert_eq!(line(9, &[8, 7, 5, 2], 5), [9, 8, 7]);
        // Nobody is known.
        assert_eq!(line(9, &[], 5), [9]);
    }

    #[test]
    fn one_stranger_in_the_line_is_enough_for_a_no() {
        let names = ["/usr/bin/dms".to_owned(), "/usr/bin/quickshell".to_owned()];
        let runs = |pid: i32| {
            let file = ["/usr/bin/dms", "/usr/bin/quickshell", "/usr/bin/kitty", "/home/me/dms"];
            file.get(usize::try_from(pid).ok()?).map(PathBuf::from)
        };
        assert!(all_named(&[0, 1], &names, runs));
        assert!(!all_named(&[0, 2], &names, runs), "a terminal started it");
        assert!(!all_named(&[3], &names, runs), "the same name in another place");
        assert!(!all_named(&[0, 4], &names, runs), "one that is gone");
        assert!(!all_named(&[0], &[], runs), "nobody is named");
    }

    #[test]
    fn without_a_list_each_program_may_look() {
        assert!(may_look(None, None));
        assert!(!may_look(None, Some(&[])));
        assert!(!may_look(Some(std::process::id().cast_signed()), Some(&[])));
    }
}

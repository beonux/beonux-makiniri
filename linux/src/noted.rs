// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What agents did here, for the person to read later: when, how often, and
//! in which apps.
//!
//! Never what was written, what a picture showed, or the title of a window.
//! It is one line for each question, in a file that only this user opens.
//! Another program of the same user can change it, so it is no proof.

use crate::kept::kept;
use std::{
    collections::BTreeSet,
    fs::{DirBuilder, File},
    io::{self, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::{Path, PathBuf},
    time::SystemTime,
};

/// So many questions are remembered.
const KEPT: usize = 50;
/// No name of a program or an app is longer.
const LONGEST: usize = 80;

/// What one agent did since it asked.
#[derive(Debug, Default)]
pub struct Noted {
    /// When it asked, in seconds since 1970.
    pub since: u64,
    pub pictures: u32,
    /// Clicks, and turns of the wheel.
    pub clicks: u32,
    /// Texts and keys, each counted once, however long.
    pub writings: u32,
    apps: BTreeSet<String>,
}

impl Noted {
    /// Begin a new line.
    pub fn new() -> Self {
        Self {
            since: now(),
            ..Self::default()
        }
    }

    /// It did something in this app. Some windows do not say which it is.
    pub fn app(&mut self, app: String) {
        if !app.is_empty() {
            self.apps.insert(app);
        }
    }

    /// The line. `end` says how it ended, or that it goes on.
    fn line(&self, name: &str, uses: bool, end: &str) -> String {
        let apps: Vec<_> = self.apps.iter().map(|app| plain(app)).collect();
        let what = if uses { "use" } else { "look" };
        let ended = if end == "working" { 0 } else { now() };
        let (since, name, apps) = (self.since, plain(name), apps.join(" "));
        let counts = format!("{}\t{}\t{}", self.pictures, self.clicks, self.writings);
        format!("{since}\t{ended}\t{end}\t{what}\t{counts}\t{name}\t{apps}")
    }

    /// Write it down, in place of what was said of the same question before.
    pub fn keep(&self, name: &str, uses: bool, end: &str) {
        if let Some(file) = place("agents.tsv") {
            kept(self.write(&file, &self.line(name, uses, end)), file.display());
        }
    }

    fn write(&self, file: &Path, line: &str) -> io::Result<()> {
        let folder = file.parent().unwrap_or(Path::new("/"));
        DirBuilder::new().recursive(true).mode(0o700).create(folder)?;
        // One that cannot be read is begun anew.
        let old = std::fs::read_to_string(file).unwrap_or_default();
        let same = format!("{}\t", self.since);
        let mut lines: Vec<_> = old.lines().filter(|line| !line.starts_with(&same)).collect();
        lines.push(line);
        let from = lines.len().saturating_sub(KEPT);
        let new = file.with_extension("new");
        let _ = std::fs::remove_file(&new);
        let mut to = File::options().write(true).create_new(true).mode(0o600).open(&new)?;
        to.write_all(format!("{}\n", lines[from..].join("\n")).as_bytes())?;
        std::fs::rename(new, file)
    }
}

fn now() -> u64 {
    let since = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
    since.map_or(0, |time| time.as_secs())
}

/// A name without what would break the line. A program chose it.
fn plain(name: &str) -> String {
    let whole = name.chars().filter(|c| !c.is_control());
    whole.take(LONGEST).collect()
}

/// Such as `~/.local/state/beonux/agents.tsv`, where System Settings reads it.
pub fn place(name: &str) -> Option<PathBuf> {
    let state = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from);
    let state = state.filter(|folder| folder.is_absolute());
    let state = state.or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/state")))?;
    Some(state.join("beonux").join(name))
}

#[cfg(test)]
mod tests {
    use super::{KEPT, Noted, plain};
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn a_name_cannot_break_the_list() {
        assert_eq!(plain("Co\tdex\n1\u{1b}[2J"), "Codex1[2J");
        assert_eq!(plain(&"é".repeat(200)).chars().count(), 80);
    }

    #[test]
    fn one_question_has_one_line_and_old_ones_go() {
        let folder = std::env::temp_dir().join(format!("noted-{}", std::process::id()));
        let file = folder.join("beonux/agents.tsv");
        for since in 1..=60 {
            let mut one = Noted {
                since,
                ..Noted::default()
            };
            one.write(&file, &one.line("Codex", false, "working")).unwrap();
            one.pictures = 2;
            for app in ["org.gnome.Nautilus", ""] {
                one.app(app.into());
            }
            one.write(&file, &one.line("Codex", true, "stopped")).unwrap();
        }
        let text = std::fs::read_to_string(&file).unwrap();
        let mode = std::fs::metadata(&file).unwrap().permissions().mode();
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(mode & 0o777, 0o600);
        assert_eq!(text.lines().count(), KEPT);
        assert!(text.starts_with("11\t"));
        assert!(
            text.ends_with("\tstopped\tuse\t2\t0\t0\tCodex\torg.gnome.Nautilus\n"),
            "{text}"
        );
    }
}

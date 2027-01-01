// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Markdown check (C8): a few of markdownlint's rules, in-house, as
//! `~/Code/AGENTS.md` §11 asks, for every Markdown file the repository
//! tracks. Each finding names its file, line and markdownlint's rule:
//!
//! - MD001: a heading goes down one level at a time.
//! - MD009, MD010: no trailing whitespace, no tab, outside code.
//! - MD012: no two blank lines in a row, outside code.
//! - MD018: a line starting `#` is a heading with a space, or not one
//!   (a wrapped `#123` reads as a broken heading).
//! - MD031 and MD040: a fence is closed, and names its language.
//! - MD047: the file ends with exactly one newline.

/// Running state while scanning a Markdown file line by line.
struct Scan<'a> {
    path: &'a str,
    fence: Option<&'static str>,
    blanks: usize,
    level: usize,
    found: Vec<String>,
}

impl Scan<'_> {
    fn note(&mut self, line: usize, rule: &str, what: &str) {
        self.found.push(format!("{}:{line}: {rule} {what}", self.path));
    }

    fn line(&mut self, number: usize, line: &str, is_last: bool) {
        let trimmed = line.trim_start();
        if self.in_fence(number, trimmed) {
            return;
        }
        if line.trim_end() != line {
            self.note(number, "MD009", "trailing whitespace");
        }
        if line.contains('\t') {
            self.note(number, "MD010", "a tab");
        }
        self.blanks = if line.trim().is_empty() { self.blanks + 1 } else { 0 };
        if self.blanks == 2 && !is_last {
            self.note(number, "MD012", "two blank lines in a row");
        }
        self.check_heading(number, line);
    }

    fn in_fence(&mut self, number: usize, trimmed: &str) -> bool {
        if let Some(open) = self.fence {
            if trimmed.starts_with(open) {
                self.fence = None;
            }
            self.blanks = 0;
            return true;
        }
        let Some(open) = ["```", "~~~"].into_iter().find(|f| trimmed.starts_with(f)) else {
            return false;
        };
        if trimmed.trim_end() == open {
            self.note(number, "MD040", "a fence names its language");
        }
        self.fence = Some(open);
        self.blanks = 0;
        true
    }

    fn check_heading(&mut self, number: usize, line: &str) {
        if let Some(depth) = heading(line) {
            if self.level > 0 && depth > self.level + 1 {
                self.note(number, "MD001", "a heading skips a level");
            }
            self.level = depth;
        } else if line.starts_with('#') {
            self.note(number, "MD018", "a line starting `#` that is not a heading");
        }
    }
}

/// The findings in `text`, the file at `path`.
#[must_use]
pub fn check(path: &str, text: &str) -> Vec<String> {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut scan = Scan {
        path,
        fence: None,
        blanks: 0,
        level: 0,
        found: Vec::new(),
    };
    for (index, line) in lines.iter().enumerate() {
        scan.line(index + 1, line, index + 1 == lines.len());
    }
    if scan.fence.is_some() {
        scan.note(lines.len(), "MD031", "a fence is never closed");
    }
    if !text.ends_with('\n') || text.ends_with("\n\n") {
        scan.note(lines.len(), "MD047", "end with exactly one newline");
    }
    scan.found
}

/// The level of an ATX heading: one to six `#` and a space.
fn heading(line: &str) -> Option<usize> {
    let depth = line.bytes().take_while(|&b| b == b'#').count();
    ((1..=6).contains(&depth) && line[depth..].starts_with(' ')).then_some(depth)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules(text: &str) -> Vec<String> {
        check("a.md", text)
            .into_iter()
            .map(|f| f.split(' ').nth(1).unwrap_or_default().to_owned())
            .collect()
    }

    #[test]
    fn a_clean_file_has_no_findings() {
        let text = "# Title\n\nText.\n\n## Part\n\n```sh\nmake check\n\n\n```\n\n### Deeper\n";
        assert_eq!(check("a.md", text), Vec::<String>::new());
    }

    #[test]
    fn each_rule_names_its_line() {
        assert_eq!(
            check("a.md", "# A\n\n### C\n"),
            ["a.md:3: MD001 a heading skips a level"]
        );
        assert_eq!(rules("# A \n"), ["MD009"]);
        assert_eq!(rules("# A\n\tb\n"), ["MD010"]);
        assert_eq!(rules("# A\n\n\nb\n"), ["MD012"]);
        assert_eq!(rules("# A\nissues #1030 and\n#1163 too\n"), ["MD018"]);
        assert_eq!(rules("# A\n```\nx\n```\n"), ["MD040"]);
        assert_eq!(rules("# A\n~~~text\nx\n"), ["MD031"]);
        assert_eq!(rules("# A"), ["MD047"]);
        assert_eq!(rules("# A\n\n"), ["MD047"]);
    }

    #[test]
    fn a_shebang_or_seven_hashes_is_not_a_heading() {
        assert_eq!(heading("####### x"), None);
        assert_eq!(heading("#!/bin/sh"), None);
        assert_eq!(heading("## x"), Some(2));
    }
}

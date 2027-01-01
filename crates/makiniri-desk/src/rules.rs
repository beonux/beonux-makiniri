// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! How the windows of some apps open: floating or in the row, and how wide.
//!
//! **Data.** Two lists in file order, each with the plain names of a
//! `window-rule` and what it says. The last rule that names a window wins, as
//! in niri. The title counts at any time and not only when a window opens: the
//! window of a film leaves the row when the film begins.

use crate::{Desk, Names, dock::Before};
use makiniri_layout::{
    Width, WindowId,
    kdl::{Node, Value},
};

/// What the rules say about windows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rules {
    floats: Vec<(Names, bool)>,
    widths: Vec<(Names, Width)>,
}

impl Rules {
    /// Whether the window of this app with this title floats.
    #[must_use]
    pub fn floats(&self, app: &str, title: &str) -> bool {
        last(&self.floats, app, title) == Some(true)
    }

    /// How wide the window of this app with this title opens in the row, when
    /// that is not for the person's usual width to say.
    #[must_use]
    pub fn width(&self, app: &str, title: &str) -> Option<Width> {
        last(&self.widths, app, title)
    }

    /// Take a `window-rule`.
    pub(crate) fn read(&mut self, rule: &Node) {
        let Some(names) = Names::of(rule) else { return };
        for child in &rule.children {
            match (child.name.as_str(), child.args.first()) {
                ("open-floating", Some(Value::Bool(floats))) => self.floats.push((names.clone(), *floats)),
                ("default-column-width", None) => {
                    let wide = child.children.first().and_then(width);
                    self.widths.extend(wide.map(|wide| (names.clone(), wide)));
                }
                _ => {}
            }
        }
    }
}

/// What the last rule that names this window says.
fn last<T: Copy>(rules: &[(Names, T)], app: &str, title: &str) -> Option<T> {
    let named = rules.iter().rev().find(|(names, _)| names.has_window(app, title));
    named.map(|(_, says)| *says)
}

/// A share of the screen, or a width in points.
fn width(node: &Node) -> Option<Width> {
    match (node.name.as_str(), node.args.as_slice()) {
        ("proportion", [Value::Num(n)]) if (0.05..=1.0).contains(n) => Some(Width::Proportion(*n)),
        ("fixed", [Value::Num(n)]) if (55.0..=10_000.0).contains(n) => Some(Width::Fixed(*n)),
        _ => None,
    }
}

impl Desk {
    /// A new window in the row is this wide. It opened in the usual width,
    /// and the row has moved for that one: it goes back to where it stood
    /// `before`, and from there no further than this width needs.
    pub fn open_wide(&mut self, id: u32, width: Width, before: Before) {
        let Some(strip) = self.layout.strip_of(WindowId(id)) else {
            return;
        };
        strip.set_width(WindowId(id), width);
        let is_same_row = before.focused.is_some_and(|other| strip.contains(WindowId(other)));
        if is_same_row && strip.focused() == Some(WindowId(id)) {
            strip.show_from(before.view);
        }
    }

    /// The rules say something else about this window since it has another
    /// title: it leaves the row and floats, or comes back into it. Whether it
    /// did. One that fills the screen, or is kept in view, stays.
    pub fn follow_rule(&mut self, id: u32, floats: bool) -> bool {
        let stays = self.place_of(id).is_none() || self.is_full(id) || self.is_pinned(id);
        if stays || self.floats(id) == floats {
            return false;
        }
        self.forget_squeeze(id);
        // Without a setting the layout opens a window in half of the screen.
        let wide = Width::Proportion(self.share.unwrap_or(0.5));
        let strip = self.layout.strip_of(WindowId(id)).into_iter();
        strip.for_each(|strip| {
            strip.toggle_floating(WindowId(id));
            if !floats {
                strip.set_width(WindowId(id), wide);
            }
        });
        true
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        desk::tests::{desk, told},
        dock::Before,
        setup::Setup,
    };
    use makiniri_layout::Width;

    fn read(text: &str) -> super::Rules {
        Setup::read(text, &|_| None).unwrap().rules
    }

    #[test]
    fn the_last_rule_that_names_a_window_wins() {
        let rules = read(
            "window-rule { match app-id=\"^film$\"; open-floating true; }\n\
             window-rule { match app-id=\"^film$\" title=\"^Video Player$\"; open-floating false; }\n\
             window-rule { match app-id=\"^other$\"; open-floating 1; }",
        );
        assert!(rules.floats("film", "A day at the sea") && rules.floats("film", ""));
        assert!(!rules.floats("film", "Video Player") && !rules.floats("other", ""));
    }

    #[test]
    fn a_rule_says_how_wide_an_app_opens() {
        let rules = read(
            "window-rule { match app-id=\"^sums$\"; default-column-width { fixed 377; }; }\n\
             window-rule { match app-id=\"^notes$\"; default-column-width { proportion 0.25; }; }\n\
             window-rule { match app-id=\"^a$\"; default-column-width { proportion 7; }; }\n\
             window-rule { match app-id=\"^b$\"; default-column-width { fixed 1; }; }\n\
             window-rule { match app-id=\"^c$\"; default-column-width { }; }",
        );
        assert_eq!(rules.width("sums", "Any"), Some(Width::Fixed(377.0)));
        assert_eq!(rules.width("notes", ""), Some(Width::Proportion(0.25)));
        for app in ["a", "b", "c", "d"] {
            assert_eq!(rules.width(app, ""), None, "{app}");
        }
    }

    #[test]
    fn a_window_opens_as_wide_as_its_rule() {
        let mut desk = desk(1);
        desk.open_wide(1, Width::Fixed(377.0), Before::default());
        desk.open_wide(99, Width::Fixed(377.0), Before::default());
        assert_eq!(desk.place_of(1).unwrap().1[2], 377);
    }

    #[test]
    fn a_narrow_window_moves_the_row_no_further_than_it_needs() {
        let (mut desk, large) = (desk(1), 1);
        desk.set_share(Some(0.618));
        desk.open_wide(large, Width::Proportion(0.618), Before::default());
        let (stood, before) = (desk.place_of(large).unwrap().1, desk.before());
        let small = desk.open(told("small"), 0).unwrap();
        let share = Width::Proportion(0.25);
        assert_ne!(desk.place_of(large).unwrap().1, stood, "the usual width has no room");
        desk.open_wide(small, share, before);
        assert_eq!(desk.place_of(large).unwrap().1, stood, "both have room now");
        assert_eq!(desk.focused(), Some(small));
    }

    #[test]
    fn a_window_leaves_the_row_and_comes_back() {
        let mut desk = desk(2);
        desk.set_share(Some(0.5));
        let usual = desk.open(told("usual"), 0).unwrap();
        let before = desk.place_of(usual).unwrap().1;
        assert!(desk.follow_rule(usual, true) && desk.floats(usual));
        assert!(!desk.follow_rule(usual, true), "it floats already");
        desk.fit(usual, (300, 300));
        assert_eq!(desk.place_of(usual).unwrap().1[2..], [300, 300]);
        assert!(desk.follow_rule(usual, false) && !desk.floats(usual));
        assert_eq!(desk.place_of(usual).unwrap().1[2..], before[2..]);
        assert_eq!(desk.focused(), Some(usual));
    }

    #[test]
    fn without_a_usual_width_it_comes_back_as_others_open() {
        let mut desk = desk(1);
        let before = desk.place_of(1).unwrap().1;
        assert!(desk.follow_rule(1, true) && desk.follow_rule(1, false));
        assert_eq!(desk.place_of(1).unwrap().1, before);
    }

    #[test]
    fn a_full_or_kept_window_stays_where_it_is() {
        let mut desk = desk(2);
        desk.set_full(1, true);
        assert!(!desk.follow_rule(1, true) && !desk.floats(1));
        assert!(!desk.follow_rule(99, true), "nobody knows it");
        desk.set_full(1, false);
        desk.pin(1);
        assert!(desk.is_pinned(1));
        assert!(!desk.follow_rule(1, true) && desk.is_pinned(1));
    }
}

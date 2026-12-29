// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What nobody else sees when a person shares the screen.
//!
//! **Data.** Two lists of plain names: of panels and of apps. The file says
//! them as niri does, a `layer-rule` or a `window-rule` with
//! `block-out-from "screencast"`. A rule that cannot be followed is told,
//! because a person who hides something counts on it.

use makiniri_layout::kdl::{Node, Value};

/// The panels and apps that are left out of a shared screen.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Veil {
    panels: Vec<String>,
    apps: Vec<String>,
}

impl Veil {
    /// Whether this panel is left out.
    #[must_use]
    pub fn hides_panel(&self, name: &str) -> bool {
        self.panels.iter().any(|p| p == name)
    }

    /// Whether the windows of this app are left out.
    #[must_use]
    pub fn hides_app(&self, name: &str) -> bool {
        self.apps.iter().any(|a| a == name)
    }

    /// Take a rule that hides something. The answer is what of it cannot be
    /// followed, and why.
    pub(crate) fn read(&mut self, node: &Node) -> Vec<String> {
        let (names, by) = match node.name.as_str() {
            "layer-rule" => (&mut self.panels, "namespace"),
            "window-rule" => (&mut self.apps, "app-id"),
            _ => return Vec::new(),
        };
        let Some(hides) = node.children.iter().find(|c| c.name == "block-out-from") else {
            return Vec::new();
        };
        let why = |line, why: &str| format!("line {line}: {}: {why}", node.name);
        if hides.args != [Value::Str("screencast".into())] {
            return vec![why(hides.line, "block-out-from takes \"screencast\"")];
        }
        let mut left = Vec::new();
        let mut any = false;
        for child in node
            .children
            .iter()
            .filter(|c| matches!(c.name.as_str(), "match" | "exclude"))
        {
            any = true;
            match child.props.as_slice() {
                [(key, Value::Str(pattern))] if key == by && child.name == "match" => match plain(pattern) {
                    Some(name) => names.push(name),
                    None => left.push(why(child.line, "takes one plain name, such as ^dms:launcher$")),
                },
                _ => left.push(why(child.line, "takes match with one name alone")),
            }
        }
        if !any {
            left.push(why(node.line, "names nothing to hide"));
        }
        left
    }
}

/// A regular expression that is one whole name, as that name.
fn plain(pattern: &str) -> Option<String> {
    let name = pattern.strip_prefix('^')?.strip_suffix('$')?.replace("\\.", ".");
    let fits = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ':');
    (!name.is_empty() && name.chars().all(fits)).then_some(name)
}

#[cfg(test)]
mod tests {
    use crate::setup::Setup;

    fn read(text: &str) -> Setup {
        Setup::read(text, &|_| None).unwrap()
    }

    #[test]
    fn a_rule_hides_panels_and_apps() {
        let setup = read(
            "layer-rule { match namespace=\"^dms:notification-popup$\"; match namespace=\"^dms:clipboard$\"; block-out-from \"screencast\"; }\n\
             window-rule { match app-id=\"^org\\\\.beonux\\\\.Security$\"; block-out-from \"screencast\"; }",
        );
        assert_eq!(setup.left, Vec::<String>::new());
        let veil = &setup.veil;
        assert!(veil.hides_panel("dms:notification-popup") && veil.hides_panel("dms:clipboard"));
        assert!(veil.hides_app("org.beonux.Security"));
        assert!(!veil.hides_panel("dms:clipboard-more") && !veil.hides_panel("org.beonux.Security"));
        assert!(!veil.hides_app("orgxbeonux.Security") && !veil.hides_app("dms:clipboard"));
    }

    #[test]
    fn other_rules_hide_nothing() {
        let setup = read(
            "layer-rule { match namespace=\"^dms:wallpaper$\"; place-within-backdrop true; }\n\
             window-rule { match app-id=\"^a$\"; open-floating true; }\nprefer-no-csd",
        );
        assert_eq!(setup, Setup::default());
    }

    #[test]
    fn a_rule_that_cannot_be_followed_is_told() {
        for (rule, why) in [
            (
                "match namespace=\"^dms:(a|b)$\"; block-out-from \"screencast\";",
                "plain name",
            ),
            ("match namespace=\"dms\"; block-out-from \"screencast\";", "plain name"),
            ("match namespace=\"^dms\"; block-out-from \"screencast\";", "plain name"),
            ("match namespace=\"^$\"; block-out-from \"screencast\";", "plain name"),
            ("match app-id=\"^a$\"; block-out-from \"screencast\";", "one name alone"),
            (
                "exclude namespace=\"^a$\"; block-out-from \"screencast\";",
                "one name alone",
            ),
            (
                "match namespace=\"^a$\"; block-out-from \"screen-capture\";",
                "takes \"screencast\"",
            ),
            ("block-out-from \"screencast\";", "names nothing"),
        ] {
            let setup = read(&format!("layer-rule {{ {rule} }}"));
            assert_eq!(setup.veil, super::Veil::default(), "{rule}");
            assert!(
                setup.left.len() == 1 && setup.left[0].contains(why),
                "{rule}: {:?}",
                setup.left
            );
        }
    }
}

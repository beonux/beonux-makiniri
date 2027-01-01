// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What nobody else sees when a person shares the screen or takes a picture.
//!
//! **Data.** A list of the plain names of panels, and one of apps, where an
//! app can come with the title of its one window that is meant: once for a
//! shared screen, once for pictures. The file says them as niri does, a
//! `layer-rule` or a `window-rule` with `block-out-from "screencast"`, or with
//! `"screen-capture"` for both. A rule that cannot be followed is told,
//! because a person who hides something counts on it. For the same reason
//! another word than these two hides from both.

use makiniri_layout::kdl::{Node, Value};

/// The panels and windows that others do not see.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Veil {
    /// Left out of a shared screen.
    pub shared: Names,
    /// Left out of a picture that the person takes: each is in `shared` too.
    pub pictures: Names,
}

/// Names of panels and windows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Names {
    panels: Vec<String>,
    windows: Vec<(String, Option<String>)>,
}

impl Names {
    /// Whether this panel is one of them.
    #[must_use]
    pub fn has_panel(&self, name: &str) -> bool {
        self.panels.iter().any(|p| p == name)
    }

    /// Whether the window of this app with this title is one of them.
    #[must_use]
    pub fn has_window(&self, app: &str, title: &str) -> bool {
        let same = |(a, t): &(String, Option<String>)| a == app && t.as_ref().is_none_or(|t| t == title);
        self.windows.iter().any(same)
    }

    /// The windows of a `window-rule`, all of them or, when one is not plain,
    /// none.
    pub(crate) fn of(rule: &Node) -> Option<Self> {
        let mut names = Self::default();
        let matches = |c: &&Node| matches!(c.name.as_str(), "match" | "exclude");
        let mut all = rule.children.iter().filter(matches);
        all.all(|c| names.take(false, c).is_ok()).then_some(names)
    }

    fn extend(&mut self, more: Self) {
        self.panels.extend(more.panels);
        self.windows.extend(more.windows);
    }
}

impl Veil {
    /// Take a rule that hides something. The answer is what of it cannot be
    /// followed, and why.
    pub(crate) fn read(&mut self, node: &Node) -> Vec<String> {
        let panel = match node.name.as_str() {
            "layer-rule" => true,
            "window-rule" => false,
            _ => return Vec::new(),
        };
        let Some(hides) = node.children.iter().find(|c| c.name == "block-out-from") else {
            return Vec::new();
        };
        let mut left = check_hide_scope(node, hides);
        let names = collect_names(node, panel, &mut left);
        if hides.args != [Value::Str("screencast".into())] {
            self.pictures.extend(names.clone());
        }
        self.shared.extend(names);
        left
    }
}

fn check_hide_scope(node: &Node, hides: &Node) -> Vec<String> {
    let is = |word: &str| hides.args == [Value::Str(word.into())];
    if is("screencast") || is("screen-capture") {
        return Vec::new();
    }
    let words = "block-out-from takes \"screencast\" or \"screen-capture\", so this hides from both";
    vec![format!("line {}: {}: {words}", hides.line, node.name)]
}

fn collect_names(node: &Node, panel: bool, left: &mut Vec<String>) -> Names {
    let mut names = Names::default();
    let mut any = false;
    for child in node
        .children
        .iter()
        .filter(|c| matches!(c.name.as_str(), "match" | "exclude"))
    {
        any = true;
        if let Err(wrong) = names.take(panel, child) {
            left.push(format!("line {}: {}: {wrong}", child.line, node.name));
        }
    }
    if !any {
        left.push(format!("line {}: {}: names nothing to hide", node.line, node.name));
    }
    names
}

impl Names {
    /// Take one `match`, or say why it cannot be followed.
    fn take(&mut self, panel: bool, node: &Node) -> Result<(), &'static str> {
        const BAD: &str = "takes match with one name alone, or app-id with title";
        if node.name != "match" || !node.args.is_empty() {
            return Err(BAD);
        }
        if panel {
            return match (node.props.len(), plain_prop(node, "namespace")) {
                (1, Some(name)) => {
                    self.panels.push(name?);
                    Ok(())
                }
                _ => Err(BAD),
            };
        }
        self.take_window(node, BAD)
    }

    fn take_window(&mut self, node: &Node, bad: &'static str) -> Result<(), &'static str> {
        match (node.props.len(), plain_prop(node, "app-id"), plain_prop(node, "title")) {
            (1, Some(app), _) => self.windows.push((app?, None)),
            (2, Some(app), Some(title)) => self.windows.push((app?, Some(title?))),
            _ => return Err(bad),
        }
        Ok(())
    }
}

fn plain_prop(node: &Node, key: &str) -> Option<Result<String, &'static str>> {
    const PLAIN: &str = "takes one plain name, such as ^dms:launcher$";
    let (_, value) = node.props.iter().find(|(k, _)| k == key)?;
    Some(match value {
        Value::Str(pattern) => plain(pattern).ok_or(PLAIN),
        _ => Err(PLAIN),
    })
}

/// A regular expression that is one whole name, as that name. A title can have
/// spaces and the letters of any language.
fn plain(pattern: &str) -> Option<String> {
    let name = pattern.strip_prefix('^')?.strip_suffix('$')?.replace("\\.", ".");
    let fits = |c: char| c.is_alphanumeric() || matches!(c, '.' | '-' | '_' | ':' | ' ' | '\'' | '\u{2019}');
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
        let veil = &setup.veil.shared;
        assert!(veil.has_panel("dms:notification-popup") && veil.has_panel("dms:clipboard"));
        assert!(veil.has_window("org.beonux.Security", "") && veil.has_window("org.beonux.Security", "Any"));
        assert!(!veil.has_panel("dms:clipboard-more") && !veil.has_panel("org.beonux.Security"));
        assert!(!veil.has_window("orgxbeonux.Security", "") && !veil.has_window("dms:clipboard", ""));
    }

    #[test]
    fn a_rule_can_be_for_pictures_too() {
        let setup = read(
            "window-rule { match app-id=\"^a$\"; block-out-from \"screencast\"; }\n\
             window-rule { match app-id=\"^b$\"; block-out-from \"screen-capture\"; }\n\
             layer-rule { match namespace=\"^c$\"; block-out-from \"screen-capture\"; }",
        );
        assert_eq!(setup.left, Vec::<String>::new());
        let veil = &setup.veil;
        assert!(veil.shared.has_window("a", "") && !veil.pictures.has_window("a", ""));
        assert!(veil.shared.has_window("b", "") && veil.pictures.has_window("b", ""));
        assert!(veil.shared.has_panel("c") && veil.pictures.has_panel("c"));
    }

    #[test]
    fn a_word_that_is_not_known_hides_from_both_and_is_told() {
        for word in ["\"screen\"", "", "1", "\"screencast\" \"screencast\""] {
            let setup = read(&format!(
                "window-rule {{ match app-id=\"^a$\"; block-out-from {word}; }}"
            ));
            let veil = &setup.veil;
            assert!(
                veil.shared.has_window("a", "") && veil.pictures.has_window("a", ""),
                "{word}"
            );
            assert!(
                setup.left.len() == 1 && setup.left[0].contains("hides from both"),
                "{:?}",
                setup.left
            );
        }
    }

    #[test]
    fn a_title_means_one_window_of_the_app() {
        let setup = read(
            "window-rule { match app-id=\"^shell$\" title=\"^Demande d\u{2019}accès$\"; match title=\"^Two words$\" app-id=\"^shell$\"; block-out-from \"screencast\"; }",
        );
        assert_eq!(setup.left, Vec::<String>::new());
        let veil = &setup.veil.shared;
        assert!(veil.has_window("shell", "Demande d\u{2019}accès") && veil.has_window("shell", "Two words"));
        assert!(
            !veil.has_window("shell", "Two") && !veil.has_window("shell", "") && !veil.has_window("other", "Two words")
        );
    }

    #[test]
    fn a_window_needs_its_app_and_plain_names() {
        for (rule, why) in [
            ("match title=\"^a$\"", "app-id with title"),
            ("match app-id=\"^a$\" is-floating=true", "app-id with title"),
            ("match app-id=\"^a$\" title=\"b\"", "plain name"),
            ("match app-id=\"a\" title=\"^b$\"", "plain name"),
            ("match app-id=1", "plain name"),
            ("match \"^a$\" app-id=\"^a$\"", "app-id with title"),
        ] {
            let setup = read(&format!("window-rule {{ {rule}; block-out-from \"screencast\"; }}"));
            assert_eq!(setup.veil, super::Veil::default(), "{rule}");
            assert!(
                setup.left.len() == 1 && setup.left[0].contains(why),
                "{rule}: {:?}",
                setup.left
            );
        }
    }

    #[test]
    fn other_rules_hide_nothing() {
        let setup = read(
            "layer-rule { match namespace=\"^dms:wallpaper$\"; place-within-backdrop true; }\n\
             window-rule { match app-id=\"^a$\"; opacity 0.9; }\nprefer-no-csd",
        );
        assert_eq!(setup, Setup::default());
    }

    #[test]
    fn a_rule_lets_the_windows_of_an_app_float() {
        let setup = read(
            "window-rule { match app-id=\"^a$\"; match app-id=\"^b$\" title=\"^Ask$\"; open-floating true; }\n\
             window-rule { match app-id=\"^c$\"; open-floating false; }\n\
             window-rule { match app-id=\"^d$\"; match app-id=\"e.*\"; open-floating true; }\n\
             window-rule { match app-id=\"^f$\"; exclude app-id=\"^f$\" title=\"^No$\"; open-floating true; }\n\
             window-rule { open-floating true; }",
        );
        let rules = &setup.rules;
        assert!(rules.floats("a", "") && rules.floats("b", "Ask"));
        for (app, title) in [("b", "Tell"), ("c", ""), ("d", ""), ("e.*", ""), ("f", ""), ("", "")] {
            assert!(!rules.floats(app, title), "{app}");
        }
        assert_eq!(setup.veil, super::Veil::default());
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

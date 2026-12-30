// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

use super::super::Layout;
use crate::{Rect, Strip, WindowId};
use std::collections::BTreeMap;

fn strip(x: f64) -> Strip {
    let (y, w, h) = (0.0, 1200.0, 800.0);
    Strip::new(Rect { x, y, w, h }, 0.0)
}

/// Two displays, keys 0 and 1, with windows 1 and 2 on two workspaces of
/// the first and window 3 on the second, which has the focus.
fn two() -> Layout {
    let mut l = Layout::new(strip(0.0));
    l.add_display(strip(1200.0)).unwrap();
    l.open(WindowId(1), 0).unwrap();
    l.switch_workspace(false);
    l.open(WindowId(2), 0).unwrap();
    l.open(WindowId(3), 1).unwrap();
    l.go_to_display(1).unwrap();
    l
}

/// The number of the workspace each window is focused on.
fn numbers(l: &Layout) -> BTreeMap<u32, u64> {
    l.spaces().filter_map(|s| Some((s.window?.0, s.number))).collect()
}

#[test]
fn a_bar_learns_what_every_display_shows() {
    let mut l = two();
    l.set_names(&["mail"]).unwrap();
    let told: Vec<_> = l
        .spaces()
        .map(|s| (s.key, s.place, s.name, s.shown, s.focused, s.window.map(|w| w.0)))
        .collect();
    assert_eq!(
        told,
        [
            (0, 0, Some("mail"), false, false, None),
            (0, 1, None, false, false, Some(1)),
            (0, 2, None, true, false, Some(2)),
            (0, 3, None, false, false, None),
            (1, 0, None, true, true, Some(3)),
            (1, 1, None, false, false, None),
        ]
    );
}

#[test]
fn a_workspace_keeps_its_number_wherever_it_goes() {
    let mut l = two();
    let before = numbers(&l);
    l.focus(WindowId(2));
    l.move_workspace(true);
    assert_eq!(numbers(&l), before, "moved up");
    l.rearrange(vec![(0, strip(0.0))]).unwrap();
    assert_eq!(numbers(&l), before, "its display is gone");
    l.rearrange(vec![(1, strip(0.0)), (0, strip(1200.0))]).unwrap();
    assert_eq!(numbers(&l), before, "and back, on the other side");
    let mut all: Vec<u64> = l.spaces().map(|s| s.number).collect();
    let count = all.len();
    all.sort_unstable();
    all.dedup();
    assert_eq!(all.len(), count, "each has its own");
}

#[test]
fn a_click_in_the_bar_goes_to_that_workspace() {
    let mut l = two();
    let first = numbers(&l)[&1];
    l.go_to(first).unwrap();
    assert_eq!(l.focused(), Some(WindowId(1)));
    assert_eq!(
        l.spaces().filter(|s| s.focused).map(|s| s.number).collect::<Vec<_>>(),
        [first]
    );
    l.close(WindowId(1));
    l.switch_workspace(false);
    assert_eq!(
        l.go_to(first),
        Err("no such workspace".into()),
        "empty and left, it is gone"
    );
    assert_eq!(l.focused(), Some(WindowId(2)));
    assert_eq!(l.go_to_display(9), Err("no such display".into()));
    l.check().unwrap();
}

#[test]
fn workspaces_take_names_without_moving() {
    let area = crate::Rect {
        x: 0.0,
        y: 0.0,
        w: 1200.0,
        h: 800.0,
    };
    let mut l = Layout::new(crate::Strip::new(area, 13.0));
    l.open(WindowId(1), 0).unwrap();
    let names = |all: &[&str]| all.iter().map(|n| (*n).to_owned()).collect::<Vec<_>>();
    l.rename(names(&["mail"])).unwrap();
    let first = l.spaces().next().unwrap();
    assert_eq!((first.name, first.window), (Some("mail"), Some(WindowId(1))));
    for wrong in [&["a", "a"][..], &["7"], &["a", "b", "c"]] {
        assert!(l.rename(names(wrong)).is_err(), "{wrong:?}");
    }
    assert_eq!(l.names(), ["mail"]);
    l.rename(vec![]).unwrap();
    assert_eq!(l.spaces().filter(|s| s.name.is_some()).count(), 0);
}

// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

fn pane(x: f64, w: f64) -> Strip {
    let area = Rect {
        x,
        y: 40.0,
        w,
        h: 1040.0,
    };
    Strip::checked(area, 8.0).unwrap()
}

fn both() -> Vec<(u64, Strip)> {
    vec![(1, pane(0.0, 1728.0)), (2, pane(1728.0, 1920.0))]
}

/// One row through both, with these windows.
fn row(windows: u32) -> Layout {
    let mut layout = Layout::new(pane(0.0, 1728.0));
    layout.rearrange_as_row(both()).unwrap();
    for id in 1..=windows {
        layout.open(WindowId(id), 1).unwrap();
        layout.check().unwrap();
    }
    layout
}

fn homes(layout: &Layout) -> Vec<(u32, usize)> {
    let mut all = Vec::new();
    layout.each_everywhere(|at, _, window, _| all.push((window.0, at)));
    all
}

#[test]
fn windows_fill_the_first_screen_and_go_on_at_the_next() {
    let layout = row(4);
    assert!(layout.in_row());
    assert_eq!(homes(&layout), [(1, 0), (2, 0), (3, 1), (4, 1)]);
    assert_eq!((layout.display_in_use(), layout.focused_on(1)), (1, Some(WindowId(4))));
    assert_eq!(layout.focused_on(0), None);
    let mut placed = Vec::new();
    layout.each_placed(|at, window, _| placed.push((window.0, at)));
    assert_eq!(placed, homes(&layout));
}

#[test]
fn a_screen_that_goes_and_returns_changes_no_place_in_the_row() {
    let mut layout = row(5);
    layout.rearrange_as_row(vec![(2, pane(0.0, 1920.0))]).unwrap();
    layout.check().unwrap();
    assert_eq!((layout.in_row(), layout.focused()), (false, Some(WindowId(5))));
    layout.rearrange_as_row(both()).unwrap();
    layout.check().unwrap();
    let ids: Vec<u32> = homes(&layout).iter().map(|(id, _)| *id).collect();
    assert_eq!(ids, [1, 2, 3, 4, 5]);
    assert_eq!(layout.keys().collect::<Vec<_>>(), [1, 2]);
}

#[test]
fn each_screen_takes_its_windows_when_the_row_ends() {
    let mut layout = row(4);
    layout.switch_workspace(false);
    layout.open(WindowId(8), 0).unwrap();
    layout.move_to_display(false);
    layout.switch_workspace(true);
    layout.focus(WindowId(3));
    let before = homes(&layout);
    layout.rearrange(both()).unwrap();
    layout.check().unwrap();
    assert!(!layout.in_row());
    assert_eq!(layout.focused(), Some(WindowId(3)));
    let mut after = homes(&layout);
    after.sort_unstable();
    let mut wanted = before;
    wanted.sort_unstable();
    assert_eq!(after, wanted);
    // And back: what both show stands in one row again.
    layout.rearrange_as_row(both()).unwrap();
    layout.check().unwrap();
    assert_eq!(layout.windows(), 5);
    let places: Vec<_> = layout.homes().map(|(d, w, id)| (id.0, d, w)).collect();
    assert!(
        places.iter().all(|(id, d, w)| *d == 0 && (*w == 0) == (*id != 8)),
        "{places:?}"
    );
}

#[test]
fn the_way_to_the_screen_beside_is_the_way_along_the_row() {
    let mut layout = row(4);
    layout.focus_display(true);
    assert_eq!(layout.focused(), Some(WindowId(2)));
    layout.focus_display(true);
    assert_eq!(layout.focused(), Some(WindowId(2)), "there is none further left");
    layout.focus_display(false);
    assert_eq!(layout.focused(), Some(WindowId(3)));
    layout.go_to_display(2).unwrap();
    assert_eq!(layout.focused(), Some(WindowId(3)), "it is there already");
    layout.go_to_display(1).unwrap();
    assert_eq!(layout.focused(), Some(WindowId(2)));
    layout.go_to_display(9).unwrap_err();
    layout.focus_column(false);
    layout.focus_column(false);
    layout.focus_column(false);
    assert_eq!(layout.focused(), Some(WindowId(4)), "the row ends there");
    layout.move_to_display(true);
    assert_eq!((layout.focused(), layout.display_in_use()), (Some(WindowId(4)), 0));
    layout.check().unwrap();
}

#[test]
fn displays_that_cannot_make_a_row_change_nothing() {
    let mut layout = row(2);
    let mut low = both();
    low[1].1 = Strip::new(
        Rect {
            x: 1728.0,
            y: 2000.0,
            w: 1920.0,
            h: 1080.0,
        },
        8.0,
    );
    layout.rearrange_as_row(low).unwrap_err();
    layout.rearrange_as_row(Vec::new()).unwrap_err();
    layout.set_area(1, pane(0.0, 1000.0).viewport(), 8.0).unwrap_err();
    layout.open(WindowId(9), 7).unwrap_err();
    layout.float(WindowId(9), None, (10.0, 10.0), 7).unwrap_err();
    assert!(layout.in_row());
    layout.float(WindowId(9), None, (10.0, 10.0), 1).unwrap();
    layout.check().unwrap();
}

#[test]
fn the_option_takes_two_words() {
    let mut layout = row(0);
    assert!(layout.options().across, "it is on by itself");
    layout.row_across_screens("off").unwrap();
    assert!(!layout.options().across);
    layout.row_across_screens("on").unwrap();
    assert!(layout.options().across);
    layout.row_across_screens("maybe").unwrap_err();
}

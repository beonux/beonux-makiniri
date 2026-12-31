// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

pub(crate) fn screen(name: &str, x: i32, w: i32) -> Screen {
    Screen {
        name: name.into(),
        make: "Maker".into(),
        model: "Model".into(),
        serial: None,
        modes: vec![(w, 1080, 60_000, true)],
        mode: Some(0),
        area: [x, 0, w, 1080],
        free: [x, 39, w, 1041],
        scale: 1.0,
        turn: 0,
    }
}

pub(crate) fn told(app: &str) -> Told {
    Told {
        title: format!("{app} window"),
        app: app.into(),
        pid: Some(7),
    }
}

/// A desk with these many screens, 1920 wide, and one window on each.
pub(crate) fn desk(screens: i32) -> Desk {
    let mut desk = Desk::new(13.0);
    // Each with a row of its own; `across_tests` has one through both.
    desk.command(&["row-across-screens", "off"]).unwrap();
    let all = (0..screens).map(|n| screen(&format!("S{n}"), n * 1920, 1920));
    desk.set_screens(all.collect()).unwrap();
    for at in 0..screens {
        desk.open(told("app"), usize::try_from(at).unwrap()).unwrap();
    }
    desk
}

fn ids(desk: &Desk) -> Vec<u32> {
    desk.shown().iter().map(|(id, _)| *id).collect()
}

#[test]
fn windows_wait_for_the_first_screen() {
    let mut desk = Desk::new(13.0);
    let id = desk.open(told("early"), 0).unwrap();
    assert_eq!((id, desk.shown()), (1, vec![]));
    desk.set_screens(vec![screen("A", 0, 1920)]).unwrap();
    let (id, [x, y, w, h]) = desk.shown()[0];
    assert_eq!((id, desk.shown().len()), (1, 1));
    assert_eq!((x, y, y + h), (13, 39 + 13, 1080 - 13));
    assert!(x + w <= 1920 - 13, "inside the screen: {w}");
}

/// A bar or a sign that comes sets the screens again, with the same ones.
#[test]
fn the_workspace_before_is_known_after_the_screens_are_set_again() {
    let mut desk = desk(1);
    let first = desk.shown();
    desk.command(&["workspace", "2"]).unwrap();
    assert_eq!(desk.shown(), vec![]);
    desk.set_screens(desk.screens().to_vec()).unwrap();
    desk.command(&["workspace-previous"]).unwrap();
    assert_eq!(desk.shown(), first);
    desk.set_screens(desk.screens().to_vec()).unwrap();
    desk.act(&makiniri_ipc::Action::WorkspaceBefore).unwrap();
    assert_eq!(desk.shown(), vec![]);
}

#[test]
fn windows_return_with_their_screen() {
    let mut desk = desk(2);
    let before = desk.shown();
    assert_eq!(desk.screens().len(), 2);
    desk.set_screens(vec![screen("S0", 0, 1920)]).unwrap();
    assert!(desk.shown().iter().all(|(_, r)| r[0] < 1920));
    desk.set_screens(vec![]).unwrap();
    assert_eq!(desk.shown(), vec![], "nothing is shown on no screen");
    desk.set_screens(vec![screen("S1", 1920, 1920), screen("S0", 0, 1920)])
        .unwrap();
    assert_eq!(desk.shown(), before);
}

#[test]
fn a_window_out_of_view_is_not_on_the_next_screen() {
    let mut desk = desk(2);
    for _ in 0..3 {
        desk.open(told("more"), 0).unwrap();
    }
    desk.focus(1);
    let beyond: Vec<u32> = desk
        .shown()
        .iter()
        .filter(|(_, r)| r[0] >= 1920)
        .map(|(id, _)| *id)
        .collect();
    assert!(beyond.len() > 1, "some lie where the next screen is: {beyond:?}");
    let here = |desk: &Desk, at| desk.shown_on(at).into_iter().map(|(id, _)| id).collect::<Vec<_>>();
    assert_eq!(here(&desk, 1), [2]);
    assert_eq!(here(&desk, 2), [], "no such screen");
    let last = *here(&desk, 0).last().unwrap();
    let (screen, place) = desk.place_of(last).unwrap();
    assert_eq!(screen.name, "S0");
    assert!(place[0] >= 1920);
    assert_eq!(desk.place_of(2).unwrap().0.name, "S1");
    desk.set_screens(vec![]).unwrap();
    assert_eq!((here(&desk, 0), desk.place_of(1).is_none()), (vec![], true));
}

#[test]
fn a_wrong_set_of_screens_changes_nothing() {
    let mut desk = desk(1);
    let before = (desk.shown(), desk.screens().to_vec());
    let mut small = screen("small", 1920, 1920);
    small.free = [1920, 0, 1920, 0];
    let twice = vec![screen("S0", 0, 1920), screen("S0", 1920, 1920)];
    assert!(desk.set_screens(twice).is_err());
    assert!(desk.set_screens(vec![small]).is_err());
    assert_eq!(before, (desk.shown(), desk.screens().to_vec()));
    assert_eq!(desk.screen_key("small"), None);
}

#[test]
fn a_point_is_on_one_screen() {
    let desk = desk(2);
    let at = |x, y| desk.screen_at(x, y);
    assert_eq!([at(0, 0), at(1919, 1079), at(1920, 0), at(3839, 5)], [0, 0, 1, 1]);
    assert_eq!([at(-1, 0), at(3840, 0), at(5, 1080)], [0, 0, 0], "none: the first");
}

#[test]
fn a_click_beside_the_windows_chooses_the_screen() {
    let mut desk = desk(2);
    assert_eq!(desk.screen_in_use(), 0);
    desk.use_screen_at(1920, 5);
    assert_eq!(desk.screen_in_use(), 1);
    desk.use_screen_at(5, 5);
    assert_eq!(desk.screen_in_use(), 0);
}

#[test]
fn windows_that_touch_still_touch_in_whole_units() {
    let left = whole(Rect {
        x: 0.4,
        y: 0.0,
        w: 10.2,
        h: 5.0,
    });
    let right = whole(Rect {
        x: 10.6,
        y: 0.0,
        w: 10.2,
        h: 5.0,
    });
    assert_eq!(left[0] + left[2], right[0]);
}

#[test]
fn a_window_opens_takes_the_focus_and_closes() {
    let mut desk = desk(1);
    assert_eq!(desk.open(told("two"), 0), Ok(2));
    assert_eq!(desk.focused(), Some(2));
    assert!(desk.open(told("no"), 5).is_err());
    assert_eq!(desk.open(told("three"), 0), Ok(3), "a failure uses up no number");
    desk.tell(1, told("renamed"));
    assert_eq!(desk.windows[&1], told("renamed"));
    desk.focus(1);
    assert_eq!(desk.focused(), Some(1));
    desk.close(1);
    assert!(!ids(&desk).contains(&1) && !desk.windows.contains_key(&1));
    desk.tell(1, told("ghost"));
    assert!(!desk.windows.contains_key(&1), "a closed window says nothing");
}

#[test]
fn a_dialog_floats_over_its_window_and_goes_away_with_it() {
    let mut desk = desk(1);
    let dialog = desk.open_floating(told("app"), Some(1), (400, 300), 0).unwrap();
    let place = desk.shown().iter().find(|(id, _)| *id == dialog).unwrap().1;
    assert_eq!(&place[2..], &[400, 300]);
    desk.put_away(dialog);
    assert_eq!((desk.away(), ids(&desk)), (vec![1], vec![]));
    desk.focus(1);
    assert_eq!((desk.away(), ids(&desk).len()), (vec![], 2));
    assert!(desk.open_floating(told("x"), None, (1, 1), 9).is_err());
}

#[test]
fn a_key_runs_a_command_by_its_name() {
    let mut desk = desk(1);
    desk.open(told("two"), 0).unwrap();
    desk.command(&["focus-left"]).unwrap();
    assert_eq!(desk.focused(), Some(1));
    for wrong in [&[][..], &["fly"], &["undo"], &["share", "nine"]] {
        assert!(desk.command(wrong).is_err(), "{wrong:?}");
    }
}

#[test]
fn a_new_window_takes_the_share_asked_for() {
    let mut desk = Desk::new(10.0);
    desk.set_screens(vec![screen("A", 0, 1010)]).unwrap();
    let half = desk.open(Told::default(), 0).unwrap();
    desk.set_share(Some(0.8));
    let wide = desk.open(Told::default(), 0).unwrap();
    let width = |id| desk.shown().iter().find(|(w, _)| *w == id).map(|(_, a)| a[2]);
    assert_eq!((width(half), width(wide)), (Some(490), Some(790)));
}

#[test]
fn a_new_gap_moves_the_windows_that_are_there() {
    let mut desk = Desk::new(10.0);
    desk.set_gap(10.0).unwrap();
    desk.set_screens(vec![screen("A", 0, 1010)]).unwrap();
    let id = desk.open(Told::default(), 0).unwrap();
    let place = |desk: &Desk| desk.shown().iter().find(|(w, _)| *w == id).unwrap().1;
    let [left, top, wide, high] = place(&desk);
    desk.set_gap(30.0).unwrap();
    assert_eq!(place(&desk), [left + 20, top + 20, wide - 30, high - 40]);
    let before = place(&desk);
    assert!(desk.set_gap(5000.0).is_err());
    assert_eq!(place(&desk), before);
    assert_eq!(desk.set_gap(30.0), Ok(()));
}

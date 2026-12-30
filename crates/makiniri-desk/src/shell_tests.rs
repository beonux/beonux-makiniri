// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;
use crate::desk::tests::{desk, screen, told};

pub(crate) fn act(desk: &mut Desk, line: &str) -> Result<Option<Effect>, String> {
    match makiniri_ipc::Request::parse(line)? {
        makiniri_ipc::Request::Act(action) => desk.act(&action),
        other => Err(format!("{other:?} asks, and does nothing")),
    }
}

/// The place of the workspace in use, from 1, and its name.
fn here(desk: &Desk) -> (u64, Option<String>) {
    let state = desk.state();
    let used = state.workspaces.iter().find(|w| w.focused).unwrap();
    (used.index, used.name.clone())
}

#[test]
fn some_things_only_the_host_can_do() {
    let mut desk = desk(1);
    let mut asks = |line| act(&mut desk, line);
    assert!(asks("\"Version\"").is_err());
    assert_eq!(asks(r#"{"Action":{"Quit":{}}}"#), Ok(Some(Effect::Quit)));
    let reload = asks(r#"{"Action":{"LoadConfigFile":{}}}"#);
    assert_eq!(reload, Ok(Some(Effect::Reload)));
    assert_eq!(asks(r#"{"Action":{"FullscreenWindow":{"id":1}}}"#), Ok(None));
    assert!(asks(r#"{"Action":{"FullscreenWindow":{"id":99}}}"#).is_err());
    assert_eq!(asks(r#"{"Action":{"FullscreenWindow":{"id":null}}}"#), Ok(None));
    let shoot = asks(r#"{"Action":{"ScreenshotWindow":{"id":1,"path":"/a","show_pointer":true}}}"#);
    assert_eq!(shoot, Ok(Some(Effect::Shoot(1, "/a".into(), true))));
    assert!(asks(r#"{"Action":{"ScreenshotWindow":{"id":99,"path":"/a"}}}"#).is_err());
    let shape = asks(r#"{"Output":{"output":"DP-1","action":{"Mode":{"mode":"Automatic"}}}}"#);
    let auto = Effect::ShapeScreen("DP-1".into(), makiniri_ipc::Shape::Mode(None));
    assert_eq!(shape, Ok(Some(auto)));
    assert_eq!(makiniri_ipc::loaded(true), r#"{"ConfigLoaded":{"failed":true}}"#);
    assert_eq!(
        asks(r#"{"Action":{"PowerOffMonitors":{}}}"#),
        Ok(Some(Effect::Screens(false)))
    );
    let key = asks(r#"{"Action":{"TypeKey":{"code":16,"level":2,"ctrl":true}}}"#);
    assert_eq!(
        key,
        Ok(Some(Effect::Keyboard(Key::Type {
            code: 16,
            level: 2,
            ctrl: true
        })))
    );
    let next = asks(r#"{"Action":{"SwitchLayout":{"layout":"Next"}}}"#);
    assert_eq!(next, Ok(Some(Effect::Keyboard(Key::NextLayout))));
}

#[test]
fn a_window_is_closed_by_its_number_or_because_it_is_in_use() {
    let mut desk = desk(1);
    let mut asks = |line| act(&mut desk, line);
    assert_eq!(
        asks(r#"{"Action":{"CloseWindow":{"id":1}}}"#),
        Ok(Some(Effect::Close(vec![1])))
    );
    assert_eq!(
        asks(r#"{"Action":{"CloseWindow":{"id":null}}}"#),
        Ok(Some(Effect::Close(vec![1])))
    );
    assert!(asks(r#"{"Action":{"CloseWindow":{"id":9}}}"#).is_err());
    assert!(
        asks(r#"{"Action":{"CloseWindow":{"id":4294967297}}}"#).is_err(),
        "never cut to 1"
    );
    desk.close(1);
    assert!(act(&mut desk, r#"{"Action":{"CloseWindow":{}}}"#).is_err());
}

#[test]
fn the_shell_moves_the_focus() {
    let mut desk = desk(2);
    assert_eq!(act(&mut desk, r#"{"Action":{"FocusWindow":{"id":2}}}"#), Ok(None));
    assert_eq!(desk.focused(), Some(2));
    assert!(act(&mut desk, r#"{"Action":{"FocusWindow":{"id":3}}}"#).is_err());
    act(&mut desk, r#"{"Action":{"FocusMonitor":{"output":"S0"}}}"#).unwrap();
    assert_eq!(desk.focused(), Some(1));
    assert!(act(&mut desk, r#"{"Action":{"FocusMonitor":{"output":"S7"}}}"#).is_err());
    desk.open(told("three"), 0).unwrap();
    act(&mut desk, r#"{"Action":{"FocusColumnLeft":{}}}"#).unwrap();
    assert_eq!(desk.focused(), Some(1));
}

#[test]
fn the_shell_goes_to_a_workspace() {
    let mut desk = desk(1);
    let empty = desk.state().workspaces[1].id;
    act(&mut desk, r#"{"Action":{"FocusWorkspace":{"reference":{"Index":9}}}}"#).unwrap();
    assert_eq!(here(&desk).0, 2, "past the last is the last");
    act(&mut desk, r#"{"Action":{"FocusWorkspace":{"reference":{"Index":0}}}}"#).unwrap();
    assert_eq!(here(&desk).0, 1);
    act(
        &mut desk,
        &format!(r#"{{"Action":{{"FocusWorkspace":{{"reference":{{"Id":{empty}}}}}}}}}"#),
    )
    .unwrap();
    assert_eq!(here(&desk).0, 2);
    assert!(act(&mut desk, r#"{"Action":{"FocusWorkspace":{"reference":{"Name":"x"}}}}"#).is_err());
}

fn name(desk: &mut Desk, at: u64, name: &str) -> Result<Option<Effect>, String> {
    act(
        desk,
        &format!(r#"{{"Action":{{"SetWorkspaceName":{{"name":"{name}","workspace":{{"Index":{at}}}}}}}}}"#),
    )
}

fn unname(desk: &mut Desk, at: u64) -> Result<Option<Effect>, String> {
    act(
        desk,
        &format!(r#"{{"Action":{{"UnsetWorkspaceName":{{"reference":{{"Index":{at}}}}}}}}}"#),
    )
}

#[test]
fn workspaces_take_and_lose_names() {
    let mut desk = desk(1);
    assert!(name(&mut desk, 2, "two").is_err(), "the one above has none");
    name(&mut desk, 1, "one").unwrap();
    assert_eq!(here(&desk), (1, Some("one".into())));
    assert_eq!(desk.state().workspaces.len(), 2, "no workspace came with the name");
    name(&mut desk, 2, "two").unwrap();
    name(&mut desk, 1, "first").unwrap();
    assert!(name(&mut desk, 2, "first").is_err(), "one name, one workspace");
    assert!(unname(&mut desk, 1).is_err());
    act(
        &mut desk,
        r#"{"Action":{"FocusWorkspace":{"reference":{"Name":"two"}}}}"#,
    )
    .unwrap();
    assert_eq!(here(&desk), (2, Some("two".into())));
    unname(&mut desk, 2).unwrap();
    unname(&mut desk, 1).unwrap();
    assert_eq!(unname(&mut desk, 1), Ok(None), "none to lose");
    assert!(desk.state().workspaces.iter().all(|w| w.name.is_none()));
}

#[test]
fn only_the_first_screen_has_names() {
    let mut desk = desk(2);
    act(&mut desk, r#"{"Action":{"FocusMonitor":{"output":"S1"}}}"#).unwrap();
    assert!(name(&mut desk, 1, "right").is_err());
    assert!(name(&mut desk, 0, "").is_err());
    let unknown = r#"{"Action":{"SetWorkspaceName":{"name":"x","workspace":{"Id":4000000000}}}}"#;
    assert!(act(&mut desk, unknown).is_err());
}

#[test]
fn a_workspace_moves_to_a_place() {
    let mut desk = desk(1);
    act(&mut desk, r#"{"Action":{"FocusWorkspace":{"reference":{"Index":2}}}}"#).unwrap();
    desk.open(told("two"), 0).unwrap();
    let order = |desk: &Desk| desk.state().workspaces.iter().map(|w| w.window).collect::<Vec<_>>();
    assert_eq!(order(&desk), [Some(1), Some(2), None]);
    act(
        &mut desk,
        r#"{"Action":{"MoveWorkspaceToIndex":{"index":1,"reference":null}}}"#,
    )
    .unwrap();
    assert_eq!(order(&desk), [Some(2), Some(1), None]);
    assert_eq!(here(&desk).0, 1, "the focus goes along");
    act(
        &mut desk,
        r#"{"Action":{"MoveWorkspaceToIndex":{"index":99,"reference":{"Index":1}}}}"#,
    )
    .unwrap();
    assert_eq!(order(&desk), [Some(1), Some(2), None], "the empty one stays last");
    act(
        &mut desk,
        r#"{"Action":{"MoveWorkspaceToIndex":{"index":2,"reference":{"Index":2}}}}"#,
    )
    .unwrap();
    assert_eq!(order(&desk), [Some(1), Some(2), None]);
    assert!(
        act(
            &mut desk,
            r#"{"Action":{"MoveWorkspaceToIndex":{"index":1,"reference":{"Id":4000000000}}}}"#
        )
        .is_err()
    );
}

#[test]
fn the_shell_is_told_everything() {
    let mut desk = desk(2);
    desk.open(told("two"), 0).unwrap();
    desk.command(&["consume-or-expel-left"]).unwrap();
    let dialog = desk.open_floating(told("two"), Some(3), (400, 300), 0).unwrap();
    desk.put_away(2);
    let state = desk.state();
    assert_eq!(state.outputs[1].name, "S1");
    let window = |id: u32| state.windows.iter().find(|w| w.id == u64::from(id)).unwrap();
    assert_eq!((window(1).place, window(3).place), (Some((1, 1)), Some((1, 2))));
    assert_eq!((window(dialog).place, window(dialog).size), (None, (400, 300)));
    assert_eq!(window(dialog).workspace, window(1).workspace);
    assert_eq!((window(2).workspace, window(2).size), (None, (941, 1015)), "put away");
    assert_eq!(state.windows.iter().filter(|w| w.focused).count(), 1);
    assert_eq!(state.workspaces.iter().filter(|w| w.focused).count(), 1);
}

#[test]
fn no_workspace_is_told_of_a_screen_that_left() {
    let mut desk = desk(1);
    desk.set_screens(vec![]).unwrap();
    assert_eq!(desk.state().workspaces, vec![]);
    desk.set_screens(vec![screen("new", 0, 1920)]).unwrap();
    assert!(act(&mut desk, r#"{"Action":{"FocusMonitor":{"output":"S0"}}}"#).is_err());
    desk.set_screens(vec![screen("S0", 0, 1920)]).unwrap();
    assert!(desk.state().workspaces.iter().all(|w| w.output == "S0"));
    assert_eq!(Desk::new(13.0).state().workspaces, vec![]);
}

#[test]
fn the_shell_hears_of_a_screen_that_is_off() {
    let mut desk = desk(1);
    let mut dark = screen("S1", 0, 1920);
    dark.mode = None;
    desk.set_dark(vec![dark]);
    let state = desk.state();
    let told: Vec<_> = state.outputs.iter().map(|o| (o.name.as_str(), o.mode)).collect();
    assert_eq!(told, [("S0", Some(0)), ("S1", None)]);
    assert!(state.workspaces.iter().all(|w| w.output == "S0"));
}

#[test]
fn a_window_stands_somewhere_on_its_own_screen() {
    let mut desk = desk(2);
    let corners = desk.state().corners;
    assert_eq!(corners[&1], (13, 52));
    assert_eq!(corners[&2], corners[&1], "measured from its own screen");
    let line = r#"{"Action":{"ToggleOverview":{}}}"#;
    assert_eq!(act(&mut desk, line), Ok(None));
    assert!(desk.state().corners.is_empty(), "all are small now");
}

#[test]
fn a_program_gives_the_column_in_use_its_share() {
    let mut desk = desk(1);
    let used = desk.focused().unwrap();
    let wide = |desk: &Desk| desk.place_of(used).unwrap().1[2];
    let mut change = |how: &str, percent: f64| {
        let line = format!(r#"{{"Action":{{"SetColumnWidth":{{"change":{{"{how}":{percent}}}}}}}}}"#);
        assert_eq!(act(&mut desk, &line), Ok(None));
        wide(&desk)
    };
    let (part, half, all) = (
        change("SetProportion", 25.0),
        change("SetProportion", 50.0),
        change("SetProportion", 100.0),
    );
    assert!(part * 2 <= half && half * 2 <= all, "{part} {half} {all}");
    assert_eq!(change("AdjustProportion", -50.0), half);
    assert_eq!(change("AdjustProportion", 50.0), all);
}

#[test]
fn without_a_window_there_is_no_column_to_size() {
    let mut desk = desk(1);
    desk.set_screens(vec![screen("S0", 0, 1920)]).unwrap();
    let used = desk.focused().unwrap();
    desk.close(used);
    let line = r#"{"Action":{"SetColumnWidth":{"change":{"SetProportion":50}}}}"#;
    assert_eq!(act(&mut desk, line), Err("no column to size".into()));
}

#[test]
fn asking_for_the_same_app_again_shows_the_desk() {
    let mut desk = desk(1);
    let line = r#"{"Action":{"ShowAppWindows":{"id":1}}}"#;
    assert_eq!(act(&mut desk, line), Ok(None));
    assert!(desk.state().corners.is_empty(), "small windows have no corners");
    assert_eq!(act(&mut desk, line), Ok(None));
    assert!(!desk.state().corners.is_empty(), "the desk is back");
}

// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

use super::{Action, Key, Request, Which};
use alloc::{format, string::String};

fn act(words: &str) -> Result<Action, String> {
    action(&format!("{{\"Action\":{words}}}"))
}

fn action(line: &str) -> Result<Action, String> {
    match Request::parse(line)? {
        Request::Act(action) => Ok(action),
        other => Err(format!("{other:?}")),
    }
}

#[test]
fn a_question_is_no_action() {
    assert_eq!(action("\"Version\""), Err("Version".into()));
}

#[test]
fn the_status_and_the_pill_of_a_window_are_understood() {
    assert_eq!(
        act(r#"{"SetStatus":{"id":3,"status":"streaming","role":"agent"}}"#),
        Ok(Action::SetStatus {
            id: 3,
            status: "streaming".into(),
            role: Some("agent".into())
        })
    );
    assert_eq!(
        act(r#"{"SetStatus":{"id":3,"status":"idle"}}"#),
        Ok(Action::SetStatus {
            id: 3,
            status: "idle".into(),
            role: None
        })
    );
    let seen = r#"{"AcknowledgeStatus":{"id":3}}"#;
    assert_eq!(act(seen), Ok(Action::AcknowledgeStatus(3)));
    assert_eq!(
        act(r#"{"WindowAction":{"id":3,"action":"yield"}}"#),
        Ok(Action::WindowAction {
            id: 3,
            name: "yield".into()
        })
    );
    assert_eq!(
        act(r#"{"ClusterAction":{"id":3,"action":"park"}}"#),
        Ok(Action::ClusterAction {
            id: 3,
            name: "park".into()
        })
    );
    for (words, code, level, ctrl) in [("", 16, 0, false), (r#","level":9,"ctrl":true"#, 111, 3, true)] {
        let line = format!(r#"{{"TypeKey":{{"code":{code}{words}}}}}"#);
        assert_eq!(act(&line), Ok(Action::Keyboard(Key::Type { code, level, ctrl })));
    }
    assert_eq!(
        act(r#"{"SwitchLayout":{"layout":"Next"}}"#),
        Ok(Action::Keyboard(Key::NextLayout))
    );
    let still = r#"{"ReduceMotion":{"on":true}}"#;
    assert_eq!(act(still), Ok(Action::ReduceMotion(true)));
}

#[test]
fn an_action_with_wrong_words_is_none() {
    for wrong in [
        r#"{"Explode":{"id":3}}"#,
        r#"{"ReduceMotion":{"on":1}}"#,
        r#"{"TypeKey":{"level":1}}"#,
        r#"{"TypeKey":{"code":0}}"#,
        r#"{"TypeKey":{"code":116}}"#,
        r#"{"TypeKey":{"code":4294967312}}"#,
        r#"{"SwitchLayout":{"layout":"Prev"}}"#,
        r#"{"SwitchLayout":{}}"#,
        r#"{"SwitchLayout":{"layout":3}}"#,
        r#"{"TypeKey":{"code":"a"}}"#,
        r#"{"SetStatus":{"status":"idle"}}"#,
        r#"{"SetStatus":{"id":3}}"#,
        r#"{"WindowAction":{"id":3}}"#,
        r#"{"ClusterAction":{"action":"park"}}"#,
        r#"{"AcknowledgeStatus":{}}"#,
    ] {
        assert!(act(wrong).is_err(), "{wrong}");
    }
}

#[test]
fn every_question_of_the_shell_is_understood() {
    for (name, request) in [
        ("Version", Request::Version),
        ("Outputs", Request::Outputs),
        ("Workspaces", Request::Workspaces),
        ("Windows", Request::Windows),
        ("FocusedWindow", Request::FocusedWindow),
        ("FocusedOutput", Request::FocusedOutput),
        ("OverviewState", Request::OverviewState),
        ("EventStream", Request::EventStream),
    ] {
        assert_eq!(Request::parse(&format!("\"{name}\"")), Ok(request));
    }
}

#[test]
fn every_action_of_the_shell_is_understood() {
    for (words, action) in [
        ("{\"Quit\":{\"skip_confirmation\":true}}", Action::Quit),
        ("{\"LoadConfigFile\":{}}", Action::Reload),
        ("{\"FullscreenWindow\":{\"id\":null}}", Action::Full(None)),
        ("{\"FullscreenWindow\":{\"id\":7}}", Action::Full(Some(7))),
        ("{\"ToggleWindowFloating\":{\"id\":null}}", Action::Float(None)),
        ("{\"ToggleWindowFloating\":{\"id\":7}}", Action::Float(Some(7))),
        (
            "{\"ScreenshotWindow\":{\"id\":null,\"path\":\"/tmp/a.png\",\"write_to_disk\":true}}",
            Action::ShootWindow {
                id: None,
                path: "/tmp/a.png".into(),
                pointer: false,
            },
        ),
        ("{\"PowerOnMonitors\":{}}", Action::Screens(true)),
        ("{\"PowerOffMonitors\":{}}", Action::Screens(false)),
        ("{\"FocusColumnLeft\":{}}", Action::FocusColumn { left: true }),
        ("{\"FocusColumnRight\":{}}", Action::FocusColumn { left: false }),
        ("{\"FocusWindow\":{\"id\":7}}", Action::FocusWindow(7)),
        ("{\"CloseWindow\":{\"id\":7}}", Action::CloseWindow(Some(7))),
        ("{\"CloseWindow\":{\"id\":null}}", Action::CloseWindow(None)),
        ("{\"CloseWindow\":{}}", Action::CloseWindow(None)),
    ] {
        assert_eq!(act(words), Ok(action), "{words}");
    }
}

#[test]
fn every_workspace_action_of_the_shell_is_understood() {
    let named = |n: &str| Some(Which::Name(n.into()));
    for (words, action) in [
        (
            "{\"FocusWorkspace\":{\"reference\":{\"Id\":3}}}",
            Action::FocusWorkspace(Which::Id(3)),
        ),
        (
            "{\"FocusWorkspace\":{\"reference\":{\"Index\":2}}}",
            Action::FocusWorkspace(Which::Index(2)),
        ),
        (
            "{\"FocusMonitor\":{\"output\":\"DP-1\"}}",
            Action::FocusMonitor("DP-1".into()),
        ),
        (
            "{\"MoveWorkspaceToIndex\":{\"index\":1,\"reference\":{\"Name\":\"mail\"}}}",
            Action::MoveWorkspace {
                index: 1,
                which: named("mail"),
            },
        ),
        (
            "{\"SetWorkspaceName\":{\"name\":\"mail\",\"workspace\":null}}",
            Action::NameWorkspace {
                name: Some("mail".into()),
                which: None,
            },
        ),
        (
            "{\"UnsetWorkspaceName\":{\"reference\":{\"Name\":\"mail\"}}}",
            Action::NameWorkspace {
                name: None,
                which: named("mail"),
            },
        ),
    ] {
        assert_eq!(act(words), Ok(action), "{words}");
    }
}

#[test]
fn the_overview_and_the_ways_through_it_are_understood() {
    for (words, action) in [
        ("{\"ToggleOverview\":{}}", Action::Overview(None)),
        ("{\"OpenOverview\":{}}", Action::Overview(Some(true))),
        ("{\"CloseOverview\":{}}", Action::Overview(Some(false))),
        ("{\"ShowAppWindows\":{\"id\":7}}", Action::ShowApp(Some(7))),
        ("{\"ShowAppWindows\":{}}", Action::ShowApp(None)),
        ("{\"ShowDesktop\":{}}", Action::ShowDesktop),
        ("{\"FocusWorkspaceUp\":{}}", Action::StepWorkspace { up: true }),
        ("{\"FocusWorkspaceDown\":{}}", Action::StepWorkspace { up: false }),
        ("{\"FocusWorkspacePrevious\":{}}", Action::WorkspaceBefore),
    ] {
        assert_eq!(act(words), Ok(action), "{words}");
    }
}

#[test]
fn a_wrong_word_never_passes_for_the_window_or_workspace_in_use() {
    for words in [
        "{\"CloseWindow\":{\"id\":\"7\"}}",
        "{\"CloseWindow\":{\"id\":-7}}",
        "{\"ShowAppWindows\":{\"id\":\"7\"}}",
        "{\"SetColumnWidth\":{}}",
        "{\"SetColumnWidth\":{\"change\":{\"SetProportion\":\"wide\"}}}",
        "{\"SetColumnWidth\":{\"change\":{\"SetFixed\":300}}}",
        "{\"SetColumnWidth\":{\"change\":{\"SetProportion\":101}}}",
        "{\"SetColumnWidth\":{\"change\":{\"AdjustProportion\":-101}}}",
        "{\"SetColumnWidth\":{\"change\":{\"AdjustProportion\":\"far\"}}}",
        "{\"FocusWindow\":{}}",
        "{\"FocusWorkspace\":{}}",
        "{\"FocusWorkspace\":{\"reference\":{\"Id\":-1}}}",
        "{\"FocusMonitor\":{}}",
        "{\"FullscreenWindow\":{\"id\":\"a\"}}",
        "{\"ScreenshotWindow\":{\"id\":1,\"path\":\"a.png\"}}",
        "{\"Fly\":{\"id\":1}}",
        "{\"MoveWorkspaceToIndex\":{\"index\":1,\"reference\":7}}",
        "{\"MoveWorkspaceToIndex\":{}}",
        "{\"SetWorkspaceName\":{}}",
        "{\"SetWorkspaceName\":{\"name\":\"a\",\"workspace\":7}}",
        "{\"UnsetWorkspaceName\":{\"reference\":7}}",
        "{\"Spawn\":{\"command\":[\"rm\"]}}",
        "{\"Quit\":{},\"FocusColumnLeft\":{}}",
        "{}",
        "\"Quit\"",
    ] {
        assert!(act(words).is_err(), "{words}");
    }
}

#[test]
fn what_is_no_request_is_said() {
    assert_eq!(Request::parse("Windows").unwrap_err(), "not JSON: not a value");
    assert_eq!(Request::parse("\"Dance\"").unwrap_err(), "unknown request: Dance");
    assert_eq!(Request::parse("7").unwrap_err(), "unknown request");
}

#[test]
fn a_screen_is_changed_only_as_far_as_makes_sense() {
    for (action, why) in [
        (r#"{"Mode":{"mode":{"Specific":{"width":0,"height":600}}}}"#, "no width"),
        (r#"{"Mode":{"mode":{"Specific":{"width":800}}}}"#, "no height"),
        (
            r#"{"Mode":{"mode":{"Specific":{"width":"800","height":600}}}}"#,
            "width is text",
        ),
        (r#"{"Mode":{"mode":"Wide"}}"#, "no such mode"),
        (r#"{"Scale":{"scale":"Large"}}"#, "no such scale"),
        (r#"{"Transform":{"transform":"45"}}"#, "no such turn"),
        (r#"{"Position":{"position":"Left"}}"#, "no such place"),
        (r#"{"Position":{"position":{"Specific":{"x":1}}}}"#, "half a place"),
        (r#"{"Position":{"position":{"Specific":{"y":1}}}}"#, "the other half"),
        (r#"{"Position":{"position":{"Specific":{"x":1,"y":99999}}}}"#, "too far"),
        (
            r#"{"Position":{"position":{"Specific":{"x":1,"y":"up"}}}}"#,
            "no number",
        ),
        (r#"{"Scale":{"scale":{"Specific":99}}}"#, "too large"),
        (r#"{"Scale":{"scale":{"Specific":"big"}}}"#, "no number"),
        (r#"{"Off":{}}"#, "not here yet"),
    ] {
        let line = format!(r#"{{"Output":{{"output":"DP-1","action":{action}}}}}"#);
        assert!(super::Request::parse(&line).is_err(), "{why}");
    }
    for line in [
        r#"{"Output":{}}"#,
        r#"{"Output":{"output":7}}"#,
        r#"{"Output":{"output":"DP-1"}}"#,
    ] {
        assert!(super::Request::parse(line).is_err(), "{line}");
    }
    let line = r#"{"Output":{"output":"DP-1","action":{"Scale":{"scale":{"Specific":2}}}}}"#;
    let scale = super::Action::ShapeScreen("DP-1".into(), super::Shape::Scale(Some(2.0)));
    assert_eq!(super::Request::parse(line), Ok(super::Request::Act(scale)));
}

#[test]
fn a_request_turns_a_screen_and_puts_it_in_its_place() {
    use super::Shape;
    let shape = |action: &str| {
        let line = format!(r#"{{"Output":{{"output":"DP-1","action":{action}}}}}"#);
        match super::Request::parse(&line) {
            Ok(super::Request::Act(super::Action::ShapeScreen(_, shape))) => Some(shape),
            _ => None,
        }
    };
    for (at, name) in super::TURNS.into_iter().enumerate() {
        let turn = shape(&format!(r#"{{"Transform":{{"transform":"{name}"}}}}"#));
        assert_eq!(turn, Some(Shape::Turn(u8::try_from(at).unwrap())));
    }
    let place = |at| shape(&format!(r#"{{"Position":{{"position":{at}}}}}"#));
    assert_eq!(place(r#""Automatic""#), Some(Shape::Place(None)));
    let exact = place(r#"{"Specific":{"x":1920,"y":-40}}"#);
    assert_eq!(exact, Some(Shape::Place(Some((1920, -40)))));
    assert_eq!(shape(r#""On""#), Some(Shape::On(true)));
    assert_eq!(shape(r#""Off""#), Some(Shape::On(false)));
    assert_eq!(shape(r#"{"Off":1}"#), None);
}

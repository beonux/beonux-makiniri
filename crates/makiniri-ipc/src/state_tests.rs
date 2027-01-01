// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

use super::{Mark, Output, Pill, State, Window, Workspace, awake, chosen, failed, keys, text_wanted, touched, used};
use crate::json::{Value, parse};
use crate::{Action, Request};
use alloc::{
    borrow::ToOwned,
    format,
    string::{String, ToString},
    vec,
    vec::Vec,
};

fn state() -> State {
    let output = Output {
        name: "eDP-1".into(),
        make: "Beonux".into(),
        model: "Test".into(),
        serial: Some("7".into()),
        modes: vec![(2560, 1600, 60_000, true)],
        mode: Some(0),
        area: [0, 0, 1280, 800],
        scale: 2.0,
        turn: 0,
    };
    let workspace = |id, focused| Workspace {
        id,
        index: id,
        name: None,
        output: "eDP-1".into(),
        active: focused,
        focused,
        window: focused.then_some(8),
    };
    let window = |id, place, workspace| Window {
        id,
        title: format!("Window {id}"),
        app: "org.beonux.Settings".into(),
        pid: Some(100),
        workspace,
        focused: id == 8,
        place,
        size: (600, 400),
        mark: Mark {
            status: if id == 8 { "awaiting_approval" } else { "idle" },
            role: "agent",
            cluster: 7,
            away: id == 9,
            offers: vec![["diff", "Diff", "Super+Alt+D"]],
        },
    };
    State {
        outputs: vec![output],
        workspaces: vec![workspace(1, false), workspace(2, true)],
        windows: vec![
            window(7, Some((1, 1)), Some(1)),
            window(8, None, Some(2)),
            window(9, None, None),
        ],
        corners: [(8, (12, 34))].into(),
        overview: false,
        pill: None,
    }
}

/// The answer to `request`, below its name.
fn ask(state: &State, request: &Request, name: &str) -> Value {
    let answer = parse(&state.answer(request, "0.0.1")).unwrap();
    answer.get("Ok").and_then(|ok| ok.get(name)).cloned().unwrap()
}

fn member(value: &Value, path: &str) -> String {
    let found = path.split('.').try_fold(value, |v, name| v.get(name));
    found.map_or("missing".into(), Value::to_string)
}

fn list(value: Value) -> Vec<Value> {
    match value {
        Value::List(all) => all,
        other => vec![other],
    }
}

#[test]
fn a_question_and_no_event_tells_where_a_window_stands() {
    let corner = |w: &Value| member(w, "layout.tile_pos_in_workspace_view");
    let windows = list(ask(&state(), &Request::Windows, "Windows"));
    let corners: Vec<_> = windows.iter().map(corner).collect();
    assert_eq!(corners, ["null", "[12.0,34.0]", "null"]);
    let focused = ask(&state(), &Request::FocusedWindow, "FocusedWindow");
    assert_eq!(corner(&focused), "[12.0,34.0]");
    let mut moved = state();
    moved.corners.clear();
    assert_eq!(moved.events(Some(&state())), [] as [String; 0]);
    assert!(!state().events(None).concat().contains("[12.0,34.0]"));
}

#[test]
fn the_shell_hears_how_the_work_in_a_window_stands() {
    let windows = list(ask(&state(), &Request::Windows, "Windows"));
    let urgent: Vec<_> = windows.iter().map(|w| member(w, "is_urgent")).collect();
    assert_eq!(urgent, ["false", "true", "false"]);
    let told = r#"{"status":"awaiting_approval","role":"agent","cluster":7,"away":false,"actions":[{"action":"diff","label":"Diff","keys":"Super+Alt+D"}]}"#;
    assert_eq!(member(&windows[1], "beonux"), told);
    assert_eq!(list(Value::Null), [Value::Null]);
    let line = r#"{"WindowActionChosen":{"id":8,"action":"approve"}}"#;
    assert_eq!(chosen(8, "approve"), line);
}

#[test]
fn the_shell_hears_shortcuts_touch_and_awake_events() {
    let line = r#"{"BeonuxShortcutUsed":{"keys":"Super+C","title":null}}"#;
    assert_eq!(used("Super+C", None), line);
    let line = r#"{"BeonuxShortcutUsed":{"keys":"Super+Q","title":"Close"}}"#;
    assert_eq!(used("Super+Q", Some("Close")), line);
    assert_eq!(touched(Some("eDP-1")), r#"{"BeonuxTouchUsed":{"output":"eDP-1"}}"#);
    assert_eq!(touched(None), r#"{"BeonuxTouchUsed":{"output":null}}"#);
    let film = r#"{"BeonuxAwake":{"app":"org.beonux.Video"}}"#;
    assert_eq!(awake(Some("org.beonux.Video")), film);
    assert_eq!(awake(None), r#"{"BeonuxAwake":{"app":null}}"#);
    assert_eq!(text_wanted(true), r#"{"BeonuxTextWanted":{"wanted":true}}"#);
}

#[test]
fn the_shell_hears_keyboard_keys_and_off_desktop_errors() {
    let line = r#"{"Ok":{"BeonuxKeys":{"layout":"German","layouts":2,"keys":[{"code":16,"says":["q","","^",""],"waits":[false,false,true,false]}]}}}"#;
    assert_eq!(
        keys(
            "German",
            2,
            &[(
                16,
                [("q", false), ("", false), ("^", true), ("", false)]
                    .map(|(s, w)| (s.into(), w))
                    .into()
            )]
        ),
        line
    );
    let asked = Request::parse(r#""BeonuxKeys""#).unwrap();
    assert_eq!(state().answer(&asked, ""), failed("no keyboard"));
    let asked = Request::parse(r#"{"BeonuxAgent":"Windows"}"#).unwrap();
    assert_eq!(
        state().answer(&asked, ""),
        failed("off: agents cannot see this desktop")
    );
    let asked = Request::parse(r#"{"BeonuxTool":{"Answer":{"serial":1,"said":"no"}}}"#).unwrap();
    assert_eq!(
        state().answer(&asked, ""),
        failed("off: this desktop asks nothing about tools")
    );
}

#[test]
fn the_shell_finds_every_field_it_reads() {
    let s = state();
    let outputs = ask(&s, &Request::Outputs, "Outputs");
    let screen = outputs.get("eDP-1").unwrap();
    assert_eq!(member(screen, "logical.scale"), "2.0");
    assert_eq!(
        (member(screen, "logical.width"), member(screen, "logical.transform")),
        ("1280".into(), "\"Normal\"".into())
    );
    assert_eq!(
        (member(screen, "current_mode"), member(screen, "vrr_enabled")),
        ("0".into(), "false".into())
    );
    let mode = "[{\"width\":2560,\"height\":1600,\"refresh_rate\":60000,\"is_preferred\":true}]";
    assert_eq!(member(screen, "modes"), mode);
    let mut dark = state();
    dark.outputs[0].mode = None;
    let outputs = ask(&dark, &Request::Outputs, "Outputs");
    let screen = outputs.get("eDP-1").unwrap();
    assert_eq!(member(screen, "logical") + &member(screen, "current_mode"), "nullnull");

    let workspaces = list(ask(&s, &Request::Workspaces, "Workspaces"));
    let second = "{\"id\":2,\"idx\":2,\"name\":null,\"output\":\"eDP-1\",\"is_urgent\":false,\"is_active\":true,\"is_focused\":true,\"active_window_id\":8}";
    assert_eq!(workspaces[1].to_string(), second);

    let windows = list(ask(&s, &Request::Windows, "Windows"));
    let place = |w: &Value| {
        [
            member(w, "workspace_id"),
            member(w, "is_floating"),
            member(w, "layout.pos_in_scrolling_layout"),
        ]
    };
    assert_eq!(
        windows.iter().map(place).collect::<Vec<_>>(),
        [
            ["1", "false", "[1,1]"],
            ["2", "true", "null"],
            ["null", "false", "null"]
        ]
    );
    assert_eq!(
        (member(&windows[0], "layout.tile_size"), member(&windows[0], "pid")),
        ("[600.0,400.0]".into(), "100".into())
    );
}

#[test]
fn what_has_the_focus_is_told_or_that_nothing_has() {
    let s = state();
    assert_eq!(member(&ask(&s, &Request::FocusedWindow, "FocusedWindow"), "id"), "8");
    assert_eq!(
        member(&ask(&s, &Request::FocusedOutput, "FocusedOutput"), "name"),
        "\"eDP-1\""
    );
    let empty = State::default();
    assert_eq!(ask(&empty, &Request::FocusedWindow, "FocusedWindow"), Value::Null);
    assert_eq!(ask(&empty, &Request::FocusedOutput, "FocusedOutput"), Value::Null);
    assert_eq!(ask(&empty, &Request::Version, "Version"), "0.0.1".into());
}

#[test]
fn an_action_and_a_stream_are_heard_and_a_fault_is_said() {
    for request in [Request::EventStream, Request::Act(Action::Quit)] {
        assert_eq!(state().answer(&request, ""), "{\"Ok\":\"Handled\"}");
    }
    assert_eq!(failed("no \"b\""), "{\"Err\":\"no \\\"b\\\"\"}");
}

#[test]
fn a_listener_hears_all_at_first_and_then_only_what_changed() {
    let names = |lines: Vec<String>| {
        lines
            .iter()
            .map(|l| l[2..].split('"').next().unwrap_or_default().to_owned())
            .collect::<Vec<_>>()
    };
    let old = state();
    assert_eq!(
        names(old.events(None)),
        [
            "WorkspacesChanged",
            "WindowsChanged",
            "OverviewOpenedOrClosed",
            "BeonuxPillChanged"
        ]
    );
    assert_eq!(old.events(Some(&old)), Vec::<String>::new());
    let mut new = state();
    new.windows[0].title = "Other".into();
    assert_eq!(names(new.events(Some(&old))), ["WindowsChanged"]);
    new = state();
    new.workspaces[0].name = Some("mail".into());
    assert_eq!(names(new.events(Some(&old))), ["WorkspacesChanged"]);
    new = state();
    new.overview = true;
    let told = r#"{"OverviewOpenedOrClosed":{"is_open":true}}"#;
    assert_eq!(new.events(Some(&old)), [told]);
    let answer = r#"{"Ok":{"OverviewState":{"is_open":true}}}"#;
    assert_eq!(new.answer(&Request::OverviewState, ""), answer);
}

#[test]
fn a_pill_is_told_when_it_comes_and_goes() {
    let mut new = state();
    new.pill = Some(Pill {
        window: 7,
        output: "eDP-1".into(),
        x: 8,
        y: 34,
        width: 900,
        height: 44,
    });
    let told = r#"{"BeonuxPillChanged":{"pill":{"window":7,"output":"eDP-1","x":8,"y":34,"width":900,"height":44}}}"#;
    assert_eq!(new.events(Some(&state())), [told]);
    let gone = state().events(Some(&new));
    assert_eq!(gone, [r#"{"BeonuxPillChanged":{"pill":null}}"#]);
}

#[test]
fn a_title_that_is_kept_back_is_in_no_answer_and_no_event() {
    let mut now = state();
    let kept = |state: &State| state.without_titles(&[8]);
    let answers = [Request::Windows, Request::FocusedWindow].map(|r| kept(&now).answer(&r, ""));
    let told = kept(&now).events(None);
    for line in answers.iter().chain(&told) {
        assert!(!line.contains("Window 8"), "{line}");
    }
    assert!(answers[0].contains("Window 7") && answers[0].contains(r#""id":8"#));
    let before = now.clone();
    now.windows[1].title = "ssh".into();
    assert_eq!(now.events(Some(&before)).len(), 1);
    assert!(
        kept(&now).events(Some(&kept(&before))).is_empty(),
        "nor is there a sign of a new one"
    );
}

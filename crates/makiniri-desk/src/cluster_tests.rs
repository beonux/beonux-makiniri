// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;
use crate::desk::tests::{desk as screens, told};
use crate::shell::tests::act;

/// One screen with these many windows.
fn desk(windows: usize) -> Desk {
    let mut desk = screens(1);
    for _ in 1..windows {
        desk.open(told("app"), 0).unwrap();
    }
    desk
}

fn child(desk: &mut Desk, from: u32) -> u32 {
    desk.open_from(told("child"), from, 0).unwrap()
}

fn say(desk: &mut Desk, id: u32, status: &str, role: &str) {
    let line = format!(r#"{{"Action":{{"SetStatus":{{"id":{id},"status":"{status}","role":"{role}"}}}}}}"#);
    assert_eq!(act(desk, &line), Ok(None));
}

fn pill(desk: &mut Desk, id: u32, name: &str) -> Result<Option<Effect>, String> {
    act(
        desk,
        &format!(r#"{{"Action":{{"WindowAction":{{"id":{id},"action":"{name}"}}}}}}"#),
    )
}

fn group(desk: &mut Desk, id: u32, name: &str) -> Result<Option<Effect>, String> {
    act(
        desk,
        &format!(r#"{{"Action":{{"ClusterAction":{{"id":{id},"action":"{name}"}}}}}}"#),
    )
}

fn order(desk: &Desk) -> Vec<u32> {
    let mut shown = desk.shown();
    shown.sort_by_key(|(_, r)| (r[0], r[1]));
    shown.into_iter().map(|(id, _)| id).collect()
}

fn clusters(desk: &Desk) -> Vec<u64> {
    desk.state().windows.iter().map(|w| w.mark.cluster).collect()
}

#[test]
fn a_window_joins_the_one_whose_program_opened_it() {
    let mut desk = desk(3);
    desk.windows.get_mut(&1).unwrap().pid = Some(100);
    desk.windows.get_mut(&2).unwrap().pid = Some(200);
    assert_eq!(desk.window_from(None, &[300, 200, 100, 1]), Some(2), "the nearest");
    assert_eq!(desk.window_from(None, &[1]), None);
    desk.focus(3);
    let new = child(&mut desk, 1);
    assert_eq!(desk.focused(), Some(3), "nobody loses the window they work in");
    assert_eq!(clusters(&desk), [1, 2, 3, 1]);
    desk.focus(new);
    assert_eq!(child(&mut desk, new), 5);
    assert_eq!(desk.focused(), Some(5), "it was in the cluster in use");
    assert_eq!(clusters(&desk), [1, 2, 3, 1, 1], "all follow the first");
    let places: Vec<_> = desk.state().windows.iter().map(|w| w.place.unwrap().0).collect();
    assert_eq!(places, [1, 4, 5, 2, 3], "side by side");
}

#[test]
fn a_window_opens_on_the_screen_of_its_cluster() {
    let mut desk = screens(2);
    let new = desk.open_from(told("child"), 2, 0).unwrap();
    let windows = desk.state().windows;
    assert_eq!(windows[1].workspace, windows[2].workspace);
    assert_eq!((new, desk.focused()), (3, Some(1)));
}

#[test]
fn a_cluster_leaves_and_returns_as_one() {
    let mut desk = desk(2);
    let new = child(&mut desk, 1);
    assert_eq!(group(&mut desk, new, "park"), Ok(None));
    assert_eq!((order(&desk), desk.away()), (vec![2], vec![1, 3]));
    let late = child(&mut desk, 1);
    assert_eq!(desk.away(), [1, 3, late], "what it opens stays in the background too");
    assert_eq!(desk.focused(), Some(2));
    assert_eq!(group(&mut desk, late, "promote"), Ok(None));
    assert_eq!((desk.away(), desk.focused()), (vec![], Some(1)));
    let shown = order(&desk);
    assert!(
        [1, 3, late].iter().all(|id| shown.contains(id)),
        "all in view: {shown:?}"
    );
}

#[test]
fn a_finished_cluster_leaves_only_its_lead() {
    let mut desk = desk(1);
    let (a, b) = (child(&mut desk, 1), child(&mut desk, 1));
    let commit = Effect::Commit {
        lead: 1,
        close: vec![a, b],
    };
    assert_eq!(group(&mut desk, b, "commit"), Ok(Some(commit)));
    assert_eq!(desk.focused(), Some(1));
    assert!(group(&mut desk, 1, "explode").is_err());
    desk.close(1);
    assert_eq!(clusters(&desk), [2, 2], "the oldest leads when the first is gone");
}

#[test]
fn the_keys_are_for_the_window_in_use() {
    let mut desk = desk(2);
    say(&mut desk, 1, "awaiting_approval", "agent");
    assert_eq!(desk.offer_for('a'), None, "window 2 is in use");
    desk.focus(1);
    assert_eq!(desk.offer_for('a'), Some((1, "approve")));
    assert_eq!(desk.offer_for('q'), None);
    assert_eq!(screens(0).offer_for('a'), None);
}

#[test]
fn only_a_moving_ring_wakes_the_screen() {
    let mut desk = desk(3);
    assert_eq!(desk.rings(0).1, None);
    say(&mut desk, 1, "streaming", "agent");
    say(&mut desk, 2, "awaiting_approval", "agent");
    let (rings, next) = desk.rings(234);
    assert_eq!((rings.len(), next), (3, Some(232)));
    assert_eq!(act(&mut desk, r#"{"Action":{"ReduceMotion":{"on":true}}}"#), Ok(None));
    assert_eq!(desk.rings(234).1, None, "it stands still for who wants that");
    assert_eq!(desk.rings(0).0, desk.rings(999).0);
}

#[test]
fn a_dialog_belongs_to_its_window() {
    let mut desk = desk(2);
    let dialog = desk.open_floating(told("ask"), Some(1), (300, 200), 0).unwrap();
    assert_eq!(clusters(&desk), [1, 2, 1]);
    assert_eq!(group(&mut desk, dialog, "promote"), Ok(None));
}

#[test]
fn the_pill_does_what_it_offers_and_nothing_else() {
    let mut desk = desk(2);
    assert!(pill(&mut desk, 1, "approve").is_err(), "nothing to approve");
    assert!(pill(&mut desk, 1, "spawn_agent").is_err(), "not built, so not offered");
    assert_eq!(pill(&mut desk, 1, "dismiss"), Ok(Some(Effect::Close(vec![1]))));
    say(&mut desk, 1, "awaiting_approval", "agent");
    assert_eq!(pill(&mut desk, 1, "approve"), Ok(Some(Effect::Tell(1, "approve"))));
    assert_eq!(pill(&mut desk, 1, "yield"), Ok(None));
    assert_eq!(desk.away(), [1]);
    assert_eq!(desk.status(1), Status::AwaitingApproval, "it still waits, out of sight");
    say(&mut desk, 2, "idle", "editor");
    desk.focus(1);
    let places = |desk: &Desk| -> Vec<_> { desk.state().windows.iter().filter_map(|w| w.place).collect() };
    assert_eq!(places(&desk), [(2, 1), (1, 1)], "1 came back on the right");
    for (then, why) in [
        ([(1, 1), (1, 2)], "the first joins its right neighbour"),
        ([(1, 1), (2, 1)], "it leaves again"),
        ([(1, 1), (1, 2)], "from the right it joins the left one"),
    ] {
        assert_eq!(pill(&mut desk, 2, "split_column"), Ok(None));
        assert_eq!(places(&desk), then, "{why}");
    }
    assert_eq!(pill(&mut desk, 2, "archive"), Ok(None));
    assert_eq!(desk.away(), [2]);
}

#[test]
fn an_agent_starts_beside_the_window_it_is_for() {
    let mut desk = desk(2);
    say(&mut desk, 1, "idle", "editor");
    desk.focus(1);
    assert_eq!(desk.offer_for('n'), None, "there is no agent to start");
    desk.set_agent(true);
    assert_eq!(desk.offer_for('n'), Some((1, "spawn_agent")));
    assert_eq!(pill(&mut desk, 1, "spawn_agent"), Ok(Some(Effect::Agent(1))));
    desk.agent_started(700, 1);
    let mut child = told("agent");
    child.pid = Some(700);
    assert_eq!(desk.window_from(Some(700), &[1]), Some(1));
    assert_eq!(desk.window_from(Some(701), &[700]), Some(1), "started by it");
    let id = desk.open_from(child, 1, 0).unwrap();
    let mark = desk.mark(id);
    assert_eq!((mark.role, mark.cluster), ("agent", 1));
    // It has a window now. And nothing joins a window that is gone.
    assert_eq!(desk.window_from(Some(700), &[]), None);
    desk.agent_started(800, 2);
    desk.close(2);
    assert_eq!(desk.window_from(Some(800), &[]), None);
}

#[test]
fn an_error_is_shown_until_it_is_acknowledged() {
    let mut desk = desk(1);
    say(&mut desk, 1, "error", "agent");
    say(&mut desk, 1, "streaming", "agent");
    let mark = desk.state().windows[0].mark.clone();
    assert_eq!((mark.status, mark.role), ("error", "agent"));
    let seen = r#"{"Action":{"AcknowledgeStatus":{"id":1}}}"#;
    assert_eq!(act(&mut desk, seen), Ok(None));
    assert_eq!(desk.status(1), Status::Streaming);
    say(&mut desk, 1, "error", "agent");
    assert_eq!(pill(&mut desk, 1, "acknowledge"), Ok(None));
    assert_eq!(desk.status(1), Status::Idle);
    for wrong in [r#""status":"busy""#, r#""status":"idle","role":"king""#] {
        let line = format!(r#"{{"Action":{{"SetStatus":{{"id":1,{wrong}}}}}}}"#);
        assert!(act(&mut desk, &line).is_err(), "{wrong}");
    }
    assert_eq!(desk.status(9), Status::Idle, "no such window");
}

#[test]
fn what_is_not_there_is_an_error() {
    let mut desk = desk(1);
    for line in [
        "not JSON",
        r#"{"Action":{"SetStatus":{"id":9,"status":"idle"}}}"#,
        r#"{"Action":{"AcknowledgeStatus":{"id":9}}}"#,
        r#"{"Action":{"WindowAction":{"id":9,"action":"yield"}}}"#,
        r#"{"Action":{"ClusterAction":{"id":9,"action":"park"}}}"#,
    ] {
        assert!(act(&mut desk, line).is_err(), "{line}");
    }
    let nowhere = Desk::new(13.0).open_from(told("child"), 1, 7);
    assert!(nowhere.is_err(), "no such screen");
}

#[test]
fn only_a_person_accepts_work() {
    let window = |name: &str| Action::WindowAction {
        id: 1,
        name: name.into(),
    };
    let cluster = |name: &str| Action::ClusterAction {
        id: 1,
        name: name.into(),
    };
    for (action, needs) in [
        (window("approve"), true),
        (window("dismiss"), false),
        (cluster("commit"), true),
        (cluster("park"), false),
        (Action::Float(None), false),
    ] {
        assert_eq!(Desk::needs_a_person(&action), needs, "{action:?}");
    }
}

#[test]
fn width_goes_through_the_widths_and_a_floating_window_goes_back() {
    let mut desk = desk(1);
    let wide = |desk: &Desk| desk.place_of(1).unwrap().1[2];
    let first = wide(&desk);
    let mut seen = vec![first];
    for _ in 0..5 {
        assert_eq!(pill(&mut desk, 1, "width"), Ok(None));
        seen.push(wide(&desk));
    }
    assert!(
        seen[1] != first && seen[1..].contains(&first),
        "it comes round: {seen:?}"
    );
    assert_eq!(pill(&mut desk, 1, "pop_out"), Ok(None));
    let names: Vec<_> = desk.mark(1).offers.iter().map(|o| o[1]).collect();
    assert_eq!(names, ["Put back", "Hide", "Close"]);
    assert!(pill(&mut desk, 1, "width").is_err());
    assert_eq!(pill(&mut desk, 1, "pop_out"), Ok(None));
    assert!(!desk.floats(1));
}

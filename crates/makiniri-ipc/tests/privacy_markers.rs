// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Synthetic-marker privacy regression suite (plan P1.17): verifies that
//! sensitive canary strings placed in window titles never leak into redacted
//! IPC snapshots, incremental event streams, reused serialization buffers,
//! request answers, or agent window listings.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use makiniri_ipc::{Mark, Request, State, Window, Workspace, agent_windows};

const CANARIES: [&str; 3] = [
    "CANARY-SECRET-TITLE-9f8e7d6c",
    "PASSWD-VAULT-42a1b2c3",
    "BANK-TOKEN-x9y8z7",
];

fn sample_state() -> State {
    State {
        workspaces: vec![Workspace {
            id: 1,
            index: 1,
            name: Some("work".into()),
            output: "DP-1".into(),
            active: true,
            focused: true,
            window: Some(1),
        }],
        windows: vec![
            Window {
                id: 1,
                title: CANARIES[0].into(),
                app: "org.beonux.Terminal".into(),
                pid: Some(1001),
                workspace: Some(1),
                focused: true,
                place: Some((1, 1)),
                size: (960, 1000),
                mark: Mark {
                    status: "awaiting_approval",
                    role: "editor",
                    cluster: 1,
                    away: false,
                    offers: vec![["approve", "Approve", "Super+Y"]],
                },
            },
            Window {
                id: 2,
                title: CANARIES[1].into(),
                app: "org.keepassxc.KeePassXC".into(),
                pid: Some(1002),
                workspace: Some(1),
                focused: false,
                place: None,
                size: (600, 500),
                mark: Mark::default(),
            },
            Window {
                id: 3,
                title: CANARIES[2].into(),
                app: "org.mozilla.firefox".into(),
                pid: Some(1003),
                workspace: Some(1),
                focused: false,
                place: Some((2, 1)),
                size: (960, 1000),
                mark: Mark::default(),
            },
        ],
        ..State::default()
    }
}

fn assert_no_canary(surface: &str, text: &str) {
    for canary in CANARIES {
        assert!(!text.contains(canary), "canary {canary} leaked in {surface}: {text}");
    }
}

#[test]
fn synthetic_title_secrets_never_leak_into_redacted_ipc_outputs() {
    let raw = sample_state();
    let redacted = raw.without_titles(&[1, 2, 3]);
    let mut updated = redacted.clone();
    updated.windows[0].focused = false;
    updated.windows[2].focused = true;

    for line in redacted.events(None) {
        assert_no_canary("initial events", &line);
    }
    for line in updated.events(Some(&redacted)) {
        assert_no_canary("delta events", &line);
    }
    let mut reused = String::new();
    redacted.windows_changed_into(&mut reused);
    assert_no_canary("windows_changed_into", &reused);
    assert_no_canary("Request::Windows", &redacted.answer(&Request::Windows, "0.0.1"));
    assert_no_canary(
        "Request::FocusedWindow",
        &redacted.answer(&Request::FocusedWindow, "0.0.1"),
    );

    let agent_list = agent_windows(
        &redacted
            .windows
            .iter()
            .map(|w| (w.id, w.app.clone(), w.title.clone()))
            .collect::<Vec<_>>(),
    );
    assert_no_canary("agent_windows", &agent_list);

    // Partial redaction keeps non-private titles while stripping closed ones.
    let partial = raw.without_titles(&[1, 2]);
    assert_eq!(partial.windows[0].title, "");
    assert_eq!(partial.windows[1].title, "");
    assert_eq!(partial.windows[2].title, CANARIES[2]);
}

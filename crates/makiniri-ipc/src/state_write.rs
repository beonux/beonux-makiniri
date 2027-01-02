// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Direct single-buffer JSON serialization for hot `State` events, avoiding
//! intermediate `Value::Map` and per-key `String` allocations.

use super::{Mark, Window};
use crate::json::quote;
use alloc::string::String;
use core::fmt::Write as _;

/// Serialize `{"WindowsChanged":{"windows":[...]}}` into one pre-sized buffer.
pub(super) fn windows_changed(windows: &[Window]) -> String {
    let mut out = String::with_capacity(windows.len() * 340 + 36);
    out.push_str("{\"WindowsChanged\":{\"windows\":[");
    for (at, window) in windows.iter().enumerate() {
        if at > 0 {
            out.push(',');
        }
        write_window(&mut out, window);
    }
    out.push_str("]}}");
    out
}

fn write_window(out: &mut String, w: &Window) {
    let _ = write!(out, "{{\"id\":{},\"title\":", w.id);
    quote(out, &w.title);
    out.push_str(",\"app_id\":");
    quote(out, &w.app);
    out.push_str(",\"pid\":");
    write_opt(out, w.pid);
    out.push_str(",\"workspace_id\":");
    write_opt(out, w.workspace);
    let floating = w.place.is_none() && w.workspace.is_some();
    let urgent = matches!(w.mark.status, "awaiting_approval" | "error");
    let _ = write!(
        out,
        ",\"is_focused\":{},\"is_floating\":{floating},\"is_urgent\":{urgent},\"layout\":",
        w.focused
    );
    write_layout(out, w);
    out.push_str(",\"focus_timestamp\":null,\"beonux\":");
    write_mark(out, &w.mark);
    out.push('}');
}

fn write_layout(out: &mut String, w: &Window) {
    let (wide, high) = w.size;
    out.push_str("{\"pos_in_scrolling_layout\":");
    match w.place {
        Some((col, row)) => {
            let _ = write!(out, "[{col},{row}]");
        }
        None => out.push_str("null"),
    }
    let _ = write!(
        out,
        ",\"tile_size\":[{:?},{:?}],\"window_size\":[{wide},{high}],\"tile_pos_in_workspace_view\":null,\"window_offset_in_tile\":[0.0,0.0]}}",
        f64::from(wide),
        f64::from(high)
    );
}

fn write_mark(out: &mut String, mark: &Mark) {
    out.push_str("{\"status\":");
    quote(out, mark.status);
    out.push_str(",\"role\":");
    quote(out, mark.role);
    let _ = write!(
        out,
        ",\"cluster\":{},\"away\":{},\"actions\":[",
        mark.cluster, mark.away
    );
    for (at, [name, label, keys]) in mark.offers.iter().enumerate() {
        if at > 0 {
            out.push(',');
        }
        write_offer(out, name, label, keys);
    }
    out.push_str("]}");
}

fn write_offer(out: &mut String, name: &str, label: &str, keys: &str) {
    out.push_str("{\"action\":");
    quote(out, name);
    out.push_str(",\"label\":");
    quote(out, label);
    out.push_str(",\"keys\":");
    quote(out, keys);
    out.push('}');
}

fn write_opt<T: core::fmt::Display>(out: &mut String, value: Option<T>) {
    match value {
        Some(n) => {
            let _ = write!(out, "{n}");
        }
        None => out.push_str("null"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json::parse;
    use alloc::{string::ToString, vec};

    #[test]
    fn direct_windows_event_handles_multiple_windows_offers_and_null_fields() {
        let windows = vec![
            Window {
                id: 1,
                title: "One".into(),
                app: "app.one".into(),
                pid: Some(42),
                workspace: Some(7),
                focused: true,
                place: Some((1, 2)),
                size: (800, 600),
                mark: Mark {
                    status: "error",
                    role: "agent",
                    cluster: 1,
                    away: false,
                    offers: vec![["a", "A", "Super+A"], ["b", "B", "Super+B"]],
                },
            },
            Window {
                id: 2,
                title: "Two".into(),
                app: "app.two".into(),
                pid: None,
                workspace: None,
                focused: false,
                place: None,
                size: (640, 480),
                mark: Mark::default(),
            },
        ];
        let text = windows_changed(&windows);
        let parsed = parse(&text).unwrap();
        assert_eq!(parsed.to_string(), text);
    }
}

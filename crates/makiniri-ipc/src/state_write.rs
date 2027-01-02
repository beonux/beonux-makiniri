// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Direct single-buffer JSON serialization for hot `State` events, avoiding
//! intermediate `Value::Map` trees, per-key `String` allocations, and
//! `core::fmt` float/integer formatting overhead.

use super::{Mark, Window};
use crate::json::quote;
use alloc::string::String;

/// Buffer size below which [`windows_changed_into`] keeps its allocation.
const SHRINK_FLOOR: usize = 64 * 1024;

/// Serialize `{"WindowsChanged":{"windows":[...]}}` into one pre-sized buffer.
pub(super) fn windows_changed(windows: &[Window]) -> String {
    let mut out = String::with_capacity(windows.len() * 340 + 36);
    windows_changed_into(windows, &mut out);
    out
}

/// Write `{"WindowsChanged":{"windows":[...]}}` into a reusable `out` buffer.
/// If a transient burst grew `out` well past the current payload, reclaim the
/// excess capacity so steady-state embedded shells stay small.
pub(super) fn windows_changed_into(windows: &[Window], out: &mut String) {
    let need = windows.len() * 340 + 36;
    let ceiling = need.saturating_mul(4).max(SHRINK_FLOOR);
    out.clear();
    if out.capacity() > ceiling {
        out.shrink_to(need.max(SHRINK_FLOOR));
    }
    out.reserve(need);
    out.push_str("{\"WindowsChanged\":{\"windows\":[");
    for (at, window) in windows.iter().enumerate() {
        if at > 0 {
            out.push(',');
        }
        write_window(out, window);
    }
    out.push_str("]}}");
}

fn write_window(out: &mut String, w: &Window) {
    out.push_str("{\"id\":");
    push_u64(out, w.id);
    out.push_str(",\"title\":");
    quote(out, &w.title);
    out.push_str(",\"app_id\":");
    quote(out, &w.app);
    out.push_str(",\"pid\":");
    write_opt_i32(out, w.pid);
    out.push_str(",\"workspace_id\":");
    write_opt_u64(out, w.workspace);
    write_flags(out, w);
    out.push_str(",\"layout\":");
    write_layout(out, w);
    out.push_str(",\"focus_timestamp\":null,\"beonux\":");
    write_mark(out, &w.mark);
    out.push('}');
}

fn write_flags(out: &mut String, w: &Window) {
    let floating = w.place.is_none() && w.workspace.is_some();
    let urgent = matches!(w.mark.status, "awaiting_approval" | "error");
    out.push_str(",\"is_focused\":");
    push_bool(out, w.focused);
    out.push_str(",\"is_floating\":");
    push_bool(out, floating);
    out.push_str(",\"is_urgent\":");
    push_bool(out, urgent);
}

fn write_layout(out: &mut String, w: &Window) {
    let (wide, high) = w.size;
    out.push_str("{\"pos_in_scrolling_layout\":");
    match w.place {
        Some((col, row)) => {
            out.push('[');
            push_u64(out, col);
            out.push(',');
            push_u64(out, row);
            out.push(']');
        }
        None => out.push_str("null"),
    }
    out.push_str(",\"tile_size\":[");
    push_i32(out, wide);
    out.push_str(".0,");
    push_i32(out, high);
    out.push_str(".0],\"window_size\":[");
    push_i32(out, wide);
    out.push(',');
    push_i32(out, high);
    out.push_str("],\"tile_pos_in_workspace_view\":null,\"window_offset_in_tile\":[0.0,0.0]}");
}

fn write_mark(out: &mut String, mark: &Mark) {
    out.push_str("{\"status\":");
    quote(out, mark.status);
    out.push_str(",\"role\":");
    quote(out, mark.role);
    out.push_str(",\"cluster\":");
    push_u64(out, mark.cluster);
    out.push_str(",\"away\":");
    push_bool(out, mark.away);
    out.push_str(",\"actions\":[");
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

#[inline]
fn push_bool(out: &mut String, value: bool) {
    out.push_str(if value { "true" } else { "false" });
}

fn write_opt_i32(out: &mut String, value: Option<i32>) {
    match value {
        Some(n) => push_i32(out, n),
        None => out.push_str("null"),
    }
}

fn write_opt_u64(out: &mut String, value: Option<u64>) {
    match value {
        Some(n) => push_u64(out, n),
        None => out.push_str("null"),
    }
}

#[inline]
fn push_i32(out: &mut String, value: i32) {
    if value < 0 {
        out.push('-');
    }
    push_u64(out, u64::from(value.unsigned_abs()));
}

#[inline]
fn push_u64(out: &mut String, mut value: u64) {
    let mut digits = [0u8; 20];
    let mut at = digits.len();
    loop {
        at -= 1;
        digits[at] = b'0' + (value % 10) as u8;
        value /= 10;
        if value == 0 {
            break;
        }
    }
    out.push_str(core::str::from_utf8(&digits[at..]).unwrap_or_default());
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
                pid: Some(-7),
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
                title: "Two \"quoted\"".into(),
                app: "app.two".into(),
                pid: None,
                workspace: None,
                focused: false,
                place: None,
                size: (0, 480),
                mark: Mark::default(),
            },
        ];
        let text = windows_changed(&windows);
        let parsed = parse(&text).unwrap();
        assert_eq!(parsed.to_string(), text);
        let mut reused = String::with_capacity(256 * 1024);
        let state = crate::State {
            windows,
            ..crate::State::default()
        };
        state.windows_changed_into(&mut reused);
        assert_eq!(reused, text);
        assert!(reused.capacity() < 256 * 1024, "transient spike buffer must shrink");
    }
}

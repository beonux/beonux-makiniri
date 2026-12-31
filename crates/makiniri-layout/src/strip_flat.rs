// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Strips written flat, for `undo` (plan P1.14): a strip's head, then its
//! columns' heads, then every row, each kind in one buffer. Taking a copy
//! costs a few allocations however many windows there are, where cloning
//! a strip costs two per column; reading it back is rare.

use super::{Column, Loose, Rect, Strip, Width, WindowId};

#[derive(Clone, Copy, Debug, PartialEq)]
struct StripHead {
    viewport: Rect,
    gap: f64,
    focus: usize,
    view_x: f64,
    home: Option<u64>,
    columns: usize,
    loose: usize,
    on_loose: bool,
    pin: Option<super::pin::Pin>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct ColumnHead {
    active: usize,
    width: Width,
    extent: super::Extent,
    tabbed: bool,
    rows: usize,
}

/// Strips in the order pushed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Flat {
    strips: Vec<StripHead>,
    columns: Vec<ColumnHead>,
    rows: Vec<(WindowId, f64)>,
    loose: Vec<Loose>,
}

impl Flat {
    /// Empty, keeping the buffers to write into again.
    pub fn clear(&mut self) {
        self.strips.clear();
        self.columns.clear();
        self.rows.clear();
        self.loose.clear();
    }

    /// Write `strip` after the ones already pushed.
    pub fn push(&mut self, strip: &Strip) {
        self.strips.push(StripHead {
            viewport: strip.viewport,
            gap: strip.gap,
            focus: strip.focus,
            view_x: strip.view_x,
            home: strip.home,
            columns: strip.columns.len(),
            loose: strip.loose.len(),
            on_loose: strip.on_loose,
            pin: strip.pin,
        });
        self.loose.extend(&strip.loose);
        for column in &strip.columns {
            self.columns.push(ColumnHead {
                active: column.active,
                width: column.width,
                extent: column.extent,
                tabbed: column.tabbed,
                rows: column.windows.len(),
            });
            let rows = column.windows.iter().copied().zip(column.weights.iter().copied());
            self.rows.extend(rows);
        }
    }

    /// Every strip pushed, rebuilt.
    #[must_use]
    pub fn strips(&self) -> Vec<Strip> {
        let mut columns = self.columns.iter();
        let mut rows = self.rows.iter();
        let mut loose = self.loose.iter().copied();
        self.strips
            .iter()
            .map(|head| Strip {
                viewport: head.viewport,
                gap: head.gap,
                focus: head.focus,
                view_x: head.view_x,
                home: head.home,
                // The layout gives back its centring (`Layout::restore`).
                centre: super::Centre::default(),
                shown: head.focus,
                loose: loose.by_ref().take(head.loose).collect(),
                on_loose: head.on_loose,
                pin: head.pin,
                // Undo gives new numbers: a step back is a new arrangement.
                number: super::number::fresh(),
                panes: Vec::new(),
                columns: columns
                    .by_ref()
                    .take(head.columns)
                    .map(|c| {
                        let (windows, weights) = rows.by_ref().take(c.rows).copied().unzip();
                        Column {
                            windows,
                            active: c.active,
                            width: c.width,
                            extent: c.extent,
                            weights,
                            tabbed: c.tabbed,
                        }
                    })
                    .collect(),
            })
            .collect()
    }
}

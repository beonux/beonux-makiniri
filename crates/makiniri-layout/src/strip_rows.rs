// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The windows of one column, top to bottom. A single-window column (the
//! common case) holds its window inline with zero heap allocations.

use super::WindowId;

#[derive(Clone, Debug)]
pub(crate) enum Rows {
    One(WindowId),
    Stack(Vec<WindowId>, Vec<f64>),
}

impl Rows {
    #[inline]
    pub(crate) fn windows(&self) -> &[WindowId] {
        match self {
            Self::One(w) => core::slice::from_ref(w),
            Self::Stack(ws, _) => ws,
        }
    }

    #[inline]
    pub(crate) fn weights(&self) -> &[f64] {
        match self {
            Self::One(_) => &[1.0],
            Self::Stack(_, ws) => ws,
        }
    }

    #[inline]
    pub(crate) fn len(&self) -> usize {
        match self {
            Self::One(_) => 1,
            Self::Stack(ws, _) => ws.len(),
        }
    }

    pub(crate) fn from_parts(windows: Vec<WindowId>, weights: Vec<f64>) -> Self {
        if windows.len() == 1 {
            Self::One(windows[0])
        } else {
            Self::Stack(windows, weights)
        }
    }

    pub(crate) fn push(&mut self, window: WindowId) {
        match self {
            Self::One(first) => *self = Self::Stack(vec![*first, window], vec![1.0, 1.0]),
            Self::Stack(ws, weights) => {
                ws.push(window);
                weights.clear();
                weights.resize(ws.len(), 1.0);
            }
        }
    }

    pub(crate) fn remove(&mut self, row: usize) -> Option<WindowId> {
        let Self::Stack(ws, weights) = self else {
            return None;
        };
        let window = ws.remove(row);
        weights.remove(row);
        if ws.len() == 1 {
            *self = Self::One(ws[0]);
        }
        Some(window)
    }
}

// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Property tests comparing `makiniri_layout::protocol::Session` against an
//! independent minimal reference strip model (plan P1.1): 500 deterministic
//! seeds of 120 random open, close, focus, move, width and centring commands.
//! After every step the reference model and `Session` must agree on every live
//! window, their exact left-to-right column order, the focused window, exact
//! inter-column gaps, and viewport containment of the focused column.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use std::collections::BTreeMap;

use makiniri_layout::Rect;
use makiniri_layout::protocol::Session;

const SEEDS: u64 = 500;
const STEPS: usize = 120;
const VIEW_W: f64 = 1920.0;
const VIEW_H: f64 = 1080.0;
const GAP: f64 = 12.0;

struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: usize) -> usize {
        let n = u64::try_from(n).unwrap_or(u64::MAX);
        usize::try_from(self.next() % n).unwrap_or_default()
    }
}

/// Minimal independent reference model of a single-row scrolling strip.
#[derive(Default)]
struct RefStrip {
    columns: Vec<u32>,
    focused: Option<usize>,
}

impl RefStrip {
    fn focused_id(&self) -> Option<u32> {
        self.focused.map(|i| self.columns[i])
    }

    fn open(&mut self, id: u32) {
        let at = self.focused.map_or(self.columns.len(), |i| i + 1);
        self.columns.insert(at, id);
        self.focused = Some(at);
    }

    fn close(&mut self, id: u32) {
        let Some(at) = self.columns.iter().position(|&w| w == id) else {
            return;
        };
        self.columns.remove(at);
        self.focused = if self.columns.is_empty() {
            None
        } else {
            let cur = self.focused.unwrap_or(0);
            Some(if cur > at {
                cur - 1
            } else {
                cur.min(self.columns.len() - 1)
            })
        };
    }

    fn focus_id(&mut self, id: u32) {
        if let Some(at) = self.columns.iter().position(|&w| w == id) {
            self.focused = Some(at);
        }
    }

    fn focus_step(&mut self, delta: isize) {
        if let Some(cur) = self.focused {
            let next = cur.saturating_add_signed(delta).min(self.columns.len() - 1);
            self.focused = Some(next);
        }
    }

    fn move_step(&mut self, delta: isize) {
        if let Some(cur) = self.focused {
            let next = cur.saturating_add_signed(delta).min(self.columns.len() - 1);
            if next != cur {
                self.columns.swap(cur, next);
                self.focused = Some(next);
            }
        }
    }

    fn move_edge(&mut self, first: bool) {
        if let Some(cur) = self.focused {
            let win = self.columns.remove(cur);
            let target = if first { 0 } else { self.columns.len() };
            self.columns.insert(target, win);
            self.focused = Some(target);
        }
    }
}

struct Harness {
    session: Session,
    model: RefStrip,
    random: Random,
    next_id: u32,
}

impl Harness {
    fn new(seed: u64) -> Self {
        let mut session = Session::default();
        session.reply_to(&format!("viewport 0 0 {VIEW_W} {VIEW_H} {GAP}"));
        Self {
            session,
            model: RefStrip::default(),
            random: Random(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1),
            next_id: 1,
        }
    }

    fn step(&mut self) {
        match self.random.below(11) {
            0..=2 => self.do_open(),
            3 => self.do_close(),
            4 => self.do_focus(),
            5 => self.do_pair("focus-left", -1, false),
            6 => self.do_pair("focus-right", 1, false),
            7 => self.do_pair("move-left", -1, true),
            8 => self.do_pair("move-right", 1, true),
            9 => self.do_edge(),
            _ => self.do_view(),
        }
    }

    fn do_open(&mut self) {
        if self.model.columns.len() >= 18 {
            return;
        }
        let id = self.next_id;
        self.next_id += 1;
        self.model.open(id);
        self.session.reply_to(&format!("open {id}"));
    }

    fn do_close(&mut self) {
        if self.model.columns.is_empty() {
            return;
        }
        let id = self.model.columns[self.random.below(self.model.columns.len())];
        self.model.close(id);
        self.session.reply_to(&format!("close {id}"));
    }

    fn do_focus(&mut self) {
        if self.model.columns.is_empty() {
            return;
        }
        let id = self.model.columns[self.random.below(self.model.columns.len())];
        self.model.focus_id(id);
        self.session.reply_to(&format!("focus {id}"));
    }

    fn do_pair(&mut self, cmd: &str, delta: isize, moves: bool) {
        if moves {
            self.model.move_step(delta);
        } else {
            self.model.focus_step(delta);
        }
        self.session.reply_to(cmd);
    }

    fn do_edge(&mut self) {
        let first = self.random.below(2) == 0;
        self.model.move_edge(first);
        self.session.reply_to(if first { "move-first" } else { "move-last" });
    }

    fn do_view(&mut self) {
        let cmd = ["cycle-width", "toggle-full-width", "center-column"][self.random.below(3)];
        self.session.reply_to(cmd);
    }

    fn assert_matches(&self, seed: u64, step: usize) {
        let mut frames: BTreeMap<u32, Rect> = BTreeMap::new();
        let focused = self.session.layout().and_then(|layout| {
            layout.each_shown(|w, r| {
                frames.insert(w.0, r);
            });
            layout.focused().map(|w| w.0)
        });
        assert!(self.session.layout().is_some(), "seed {seed} step {step}");
        assert_eq!(focused, self.model.focused_id(), "seed {seed} step {step}");
        assert_eq!(frames.len(), self.model.columns.len(), "seed {seed} step {step}");
        let ordered: Vec<Rect> = self.model.columns.iter().map(|id| frames[id]).collect();
        check_geometry(&ordered, self.model.focused, seed, step);
    }
}

fn check_geometry(ordered: &[Rect], focused: Option<usize>, seed: u64, step: usize) {
    for rect in ordered {
        assert!(rect.w > 0.0 && rect.h > 0.0, "seed {seed} step {step}");
        assert!((rect.y - GAP).abs() < 1e-4, "seed {seed} step {step}");
        assert!((rect.h - (VIEW_H - 2.0 * GAP)).abs() < 1e-4, "seed {seed} step {step}");
    }
    for pair in ordered.windows(2) {
        let actual_gap = pair[1].x - (pair[0].x + pair[0].w);
        assert!(
            (actual_gap - GAP).abs() < 1e-4,
            "seed {seed} step {step}: gap {actual_gap}"
        );
    }
    if let Some(at) = focused {
        let rect = ordered[at];
        assert!(rect.x >= GAP - 1e-4, "seed {seed} step {step}: left clipped {}", rect.x);
        assert!(
            rect.x + rect.w <= VIEW_W - GAP + 1e-4,
            "seed {seed} step {step}: right clipped {}",
            rect.x + rect.w
        );
    }
}

#[test]
fn reference_strip_matches_session_across_random_sequences() {
    for seed in 0..SEEDS {
        let mut harness = Harness::new(seed);
        for step in 0..STEPS {
            harness.step();
            harness.assert_matches(seed, step);
        }
    }
}

// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Random sequences of what a person does with dialogs, floating windows
//! and windows put away, on two screens. After every step the model's
//! invariants hold, no window is lost or doubled, and there is a focus
//! whenever the workspace shown has a window. In the end every window can
//! still be reached. A failure prints the seed and the
//! steps.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use std::collections::BTreeSet;

use makiniri_layout::{Layout, Rect, Strip, WindowId};

const SEEDS: u64 = 600;
const STEPS: usize = 200;
const LAST: usize = 9;

/// xorshift64*: small, fast and the same on every machine.
struct Random(u64);

impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        let next = self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 32;
        usize::try_from(next).unwrap_or_default() % n
    }

    fn window(&mut self) -> WindowId {
        WindowId(u32::try_from(1 + self.below(LAST)).unwrap_or_default())
    }

    fn points(&mut self) -> f64 {
        f64::from(u32::try_from(self.below(3000)).unwrap_or_default()) - 600.0
    }
}

fn area(x: f64, w: f64) -> Rect {
    Rect {
        x,
        y: 34.0,
        w,
        h: 700.0,
    }
}

fn arrange_strip(l: &mut Layout, window: WindowId, side: bool, kind: usize) {
    match kind {
        5 => l.switch_workspace(side),
        6 => l.focus_column(side),
        7 => l.current_mut().switch_layer(),
        8 => l.current_mut().toggle_floating(window),
        _ => l.current_mut().consume_or_expel(side),
    }
}

struct World {
    layout: Layout,
    open: BTreeSet<u32>,
}

impl World {
    fn open(&mut self, random: &mut Random) -> Result<(), String> {
        let (window, screen) = (random.window(), random.below(2) % self.layout.shape(0).0);
        if self.open.contains(&window.0) {
            return Ok(());
        }
        let parent = random.window();
        match random.below(3) {
            0 => self.layout.open(window, screen)?,
            1 => self.layout.float(window, None, (300.0, 200.0), screen)?,
            _ => self.layout.float(window, Some(parent), (300.0, 200.0), screen)?,
        }
        self.open.insert(window.0);
        Ok(())
    }

    fn close(&mut self, window: WindowId) {
        self.layout.close(window);
        self.open.remove(&window.0);
    }

    fn arrange(&mut self, random: &mut Random) {
        let (window, side) = (random.window(), random.below(2) == 0);
        let l = &mut self.layout;
        match random.below(10) {
            0 => l.put_away(window),
            1 => l.bring_back(window),
            2 => l.focus(window),
            3 => l.move_to_workspace(side),
            4 => l.move_to_display(side),
            other => arrange_strip(l, window, side, other),
        }
    }

    fn screens(&mut self, random: &mut Random) -> Result<(), String> {
        let width = 700.0 + random.points().abs();
        let first = (0, Strip::new(area(0.0, width), 12.0));
        match random.below(3) {
            0 => self.layout.rearrange(vec![first]),
            1 => {
                let second = (1, Strip::new(area(width, 900.0), 8.0));
                self.layout.rearrange(vec![first, second])
            }
            _ => self.layout.set_area(0, area(0.0, width), 4.0),
        }
    }

    fn step(&mut self, random: &mut Random) -> Result<(), String> {
        match random.below(12) {
            0..=2 => self.open(random)?,
            3 => self.close(random.window()),
            4 => self.screens(random)?,
            5 => {
                let (window, x, y) = (random.window(), random.points(), random.points());
                self.layout.current_mut().move_to(window, x, y);
                self.layout.current_mut().resize_to(window, y, x);
            }
            _ => self.arrange(random),
        }
        self.check()
    }

    fn check(&self) -> Result<(), String> {
        self.layout.check()?;
        if self.layout.windows() != self.open.len() {
            return Err(format!("{} windows of {}", self.layout.windows(), self.open.len()));
        }
        if self.layout.focused().is_none() && !self.layout.current().is_empty() {
            return Err("windows, and no focus".into());
        }
        Ok(())
    }
}

#[test]
fn no_window_is_lost_whatever_a_person_does() {
    for seed in 1..=SEEDS {
        let mut random = Random(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let mut world = World {
            layout: Layout::new(Strip::new(area(0.0, 1200.0), 12.0)),
            open: BTreeSet::new(),
        };
        for step in 0..STEPS {
            let done = world.step(&mut random);
            assert_eq!(done, Ok(()), "seed {seed}, step {step}: {:?}", world.layout);
        }
        for window in world.open.clone().into_iter().map(WindowId) {
            world.layout.focus(window);
            assert!(
                world.layout.ids().any(|w| w == window),
                "seed {seed}: {window:?} cannot be reached"
            );
            world.close(window);
        }
        assert_eq!(world.layout.windows(), 0);
    }
}

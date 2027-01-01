#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""Windows glide to a new place, on a real screen.

Run it as `lock_test.py` is run. It takes about five seconds.
"""

import sys
import time
import unittest

import screen
from trial import HERE, WINDOW, Trial


class GlideTests(Trial):
    """The first window goes to the other side of a second one."""

    def setUp(self):
        """Open the second window, and let both rest."""
        super().setUp()
        other = self.start([sys.executable, str(HERE / "window.py"), "1e6b52"])
        other.stdout.readline()
        time.sleep(0.7)

    def edge(self):
        """The left edge of the first window, in the middle of the screen's height."""
        width, height, pixels = screen.grab(self.card)
        row = pixels[height // 2 * width * 3 :][: width * 3]
        return next((x for x in range(width) if row[3 * x : 3 * x + 3] == bytes(WINDOW)), None)

    def edges(self):
        """Where it is seen, from one place to the other and until it rests."""
        self.act("FocusWindow", id=1)
        time.sleep(0.7)
        seen = [self.edge()]
        self.act("ToggleWindowFloating", id=1)
        end = time.monotonic() + 0.8
        while time.monotonic() < end:
            seen.append(self.edge())
        return seen

    def test_a_window_glides(self):
        """It is seen on the way, goes one way only, and then it rests."""
        seen = self.edges()
        self.assertGreater(len(set(seen)), 3, seen)
        self.assertIn(seen, (sorted(seen), sorted(seen, reverse=True)))
        self.assertEqual(len(set(seen[-3:])), 1, seen)

    def test_it_jumps_for_who_wants_no_movement(self):
        """It is seen at the two places and nowhere else."""
        self.assertEqual(self.act("ReduceMotion", on=True), {"Ok": "Handled"})
        seen = self.edges()
        self.assertEqual(len(set(seen)), 2, seen)

    def widths(self, colour):
        """How wide a new window is in each picture until it rests, once it is seen."""
        other = self.start([sys.executable, str(HERE / "window.py"), colour])
        end, seen = time.monotonic() + 1.5, []
        while time.monotonic() < end:
            width, height, pixels = screen.grab(self.card)
            row = pixels[height // 2 * width * 3 :][: width * 3]
            seen.append(sum(row[3 * x : 3 * x + 3] == bytes.fromhex(colour) for x in range(width)))
        other.stdout.readline()
        return [wide for wide in seen if wide]

    def test_a_new_window_comes_a_little_past_its_size_and_back(self):
        """It is seen larger than it is, and then it rests."""
        seen = self.widths("a03050")
        self.assertGreater(max(seen), seen[-1], seen)
        self.assertLess(max(seen), seen[-1] * 1.02, seen)
        self.assertEqual(len(set(seen[-5:])), 1, seen)

    def test_a_new_window_is_there_at_once_for_who_wants_no_movement(self):
        """It has one size from the first picture."""
        self.act("ReduceMotion", on=True)
        self.assertEqual(len(set(self.widths("a03050"))), 1)

    def test_no_picture_is_half_drawn(self):
        """A window that jumps to and fro is at one place or the other."""
        self.act("ReduceMotion", on=True)
        self.act("FocusWindow", id=1)
        for _ in range(2):  # it comes back as the second one, not the first
            self.act("ToggleWindowFloating", id=1)
            time.sleep(0.6)
        seen = set()
        for _ in range(40):
            self.act("ToggleWindowFloating", id=1)
            end = time.monotonic() + 0.1
            while time.monotonic() < end:
                seen.add(self.edge())
        self.assertEqual(len(seen), 2, seen)


if __name__ == "__main__":
    unittest.main()

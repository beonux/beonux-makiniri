#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""Windows that float, and windows that a person drags with the mouse.

Run it as `session_test.py` is run. It takes about ten seconds.
"""

import sys
import threading
import time
import unittest

import screen
from keyboard import glass, keyboard, pointer
from trial import HERE, WINDOW, Trial


class DragTests(Trial):
    """One window, a keyboard and a mouse."""

    def setUp(self):
        """Plug both in."""
        super().setUp()
        for plug, name in ((keyboard, "press"), (pointer, "mouse")):
            device = plug()
            setattr(self, name, device.__enter__())
            self.addCleanup(device.__exit__, None, None, None)

    def place(self):
        """Where the window is: left, top, right and bottom."""
        time.sleep(0.4)
        self.wide, _, pixels = screen.grab(self.card)
        self.high = len(pixels) // 3 // self.wide
        spots = [n // 3 for n in range(0, len(pixels), 3) if pixels[n : n + 3] == bytes(WINDOW)]
        across, down = [s % self.wide for s in spots], [s // self.wide for s in spots]
        return min(across), min(down), max(across) + 1, max(down) + 1

    def pull(self, start, by, button=0x110):
        """Hold Super, press at `start`, and let go `by` further."""
        share = lambda x, y: (x / self.wide, y / self.high)
        held = threading.Thread(target=self.press, args=("super", 0.8))
        held.start()
        time.sleep(0.1)
        self.mouse(*share(*start), button=button, to=share(start[0] + by[0], start[1] + by[1]))
        held.join()

    def test_a_window_floats_and_follows_the_mouse(self):
        """It moves with Super and left, and takes another size with right."""
        tiled = self.place()
        self.act("ToggleWindowFloating")
        left, top, right, bottom = self.place()
        self.assertAlmostEqual((right - left) / self.wide, 0.618, delta=0.01)
        self.pull((left + 40, top + 40), (60, 50))
        moved = self.place()
        for now, before, by in zip(moved, (left, top, right, bottom), (60, 50, 60, 50)):
            self.assertAlmostEqual(now, before + by, delta=1)
        self.pull((moved[2] - 40, moved[3] - 40), (-70, -30), 0x111)
        sized = self.place()
        self.assertEqual(sized[:2], moved[:2])
        self.assertAlmostEqual(sized[2], moved[2] - 70, delta=1)
        self.assertAlmostEqual(sized[3], moved[3] - 30, delta=1)
        self.act("ToggleWindowFloating")
        back = self.place()
        self.assertEqual((back[1], back[3]), (tiled[1], tiled[3]))

    def test_a_window_in_a_column_only_takes_another_width(self):
        """Super and left does not move it, unless it goes far."""
        before = self.place()
        middle = (before[2] - 40, (before[1] + before[3]) // 2)
        self.pull(middle, (30, 60))
        self.assertEqual(self.place(), before)
        self.pull(middle, (80, 60), 0x111)
        after = self.place()
        self.assertEqual((after[0], after[1], after[3]), (before[0], before[1], before[3]))
        self.assertAlmostEqual(after[2], before[2] + 80, delta=1)
        self.pull(middle, (0, -200))
        (window,) = self.ask("Windows")["Ok"]["Windows"]
        self.assertIsNone(window["workspace_id"], "flicked off the strip")
        self.act("FocusWindow", id=window["id"])
        self.assertEqual(self.place(), after)

    def test_the_mouse_alone_is_the_programs(self):
        """Without Super nothing moves."""
        self.act("ToggleWindowFloating")
        left, top, right, bottom = self.place()
        start = ((left + 40) / self.wide, (top + 40) / self.high)
        self.mouse(*start, to=(start[0] + 0.05, start[1] + 0.05))
        self.assertEqual(self.place(), (left, top, right, bottom))

    def test_a_finger_holds_the_rim(self):
        """Beside the window and at its lower corners. A tap there, or a finger that moves further inside, does not."""
        self.act("ToggleWindowFloating")
        left, top, right, bottom = self.place()
        plug = glass()
        tap = plug.__enter__()
        self.addCleanup(plug.__exit__, None, None, None)
        share = lambda x, y: (x / self.wide, y / self.high)
        tap(*share(right + 18, top + 90))
        tap(*share(right - 60, bottom - 60), seconds=0.2, to=share(right - 160, bottom - 60))
        self.assertEqual(self.place(), (left, top, right, bottom))
        tap(*share(right + 18, top + 90), seconds=0.2, to=share(right - 62, top + 90))
        now = self.place()
        self.assertEqual((now[0], now[1], now[3]), (left, top, bottom))
        self.assertAlmostEqual(now[2], right - 80, delta=1)
        tap(*share(now[2] - 18, bottom - 18), seconds=0.2, to=share(now[2] + 22, bottom - 48))
        after = self.place()
        self.assertEqual(after[:2], (left, top))
        self.assertAlmostEqual(after[2], now[2] + 40, delta=1)
        self.assertAlmostEqual(after[3], bottom - 30, delta=1)

    def test_a_pinned_window_stays_while_the_others_scroll(self):
        """And they have the rest of the screen."""
        for colour in ("1e6b52", "5a2d82", "2d5a82"):
            window = self.start([sys.executable, str(HERE / "window.py"), colour])
            window.stdout.readline()
        self.act("WindowAction", id=1, action="pin")
        stays = self.place()
        self.assertLessEqual(stays[2] - stays[0], 0.382 * self.wide)
        for number in (4, 3, 2):
            self.act("FocusWindow", id=number)
            self.assertEqual(self.place(), stays, number)
        self.act("WindowAction", id=1, action="pin")
        self.assertGreater(self.place()[2] - stays[0], stays[2] - stays[0])


if __name__ == "__main__":
    unittest.main()

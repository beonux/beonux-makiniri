#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""All windows at once, on a real screen, with a real keyboard and mouse.

Run it as `session_test.py` is run. It takes about ten seconds.
"""

import pathlib
import sys
import time
import unittest

import screen
import trial
from keyboard import keyboard, pointer
from trial import HERE, WINDOW, Trial

CONFIG = """
input { keyboard { xkb { layout "us"; }; }; }
binds { Mod+Tab repeat=false { toggle-overview; }; }
"""
OTHER = (0x20, 0xA0, 0x40)
SMALL = 0.381966


class OverviewTests(Trial):
    """One window on the first workspace, another one on the second."""

    def setUp(self):
        """Start with a keyboard."""
        super().setUp()
        keys = keyboard()
        self.press = keys.__enter__()
        self.addCleanup(keys.__exit__, None, None, None)

    def call(self):
        """With a key for it."""
        config = pathlib.Path(self.folder.name) / "config.kdl"
        config.write_text(CONFIG, encoding="utf-8")
        return [trial.PROGRAM, "-c", str(config)]

    def place(self, colour=WINDOW):
        """Where a colour is on the screen: left, top, width and height."""
        time.sleep(0.4)
        width, _, pixels = screen.grab(self.card)
        spots = [n // 3 for n in range(0, len(pixels), 3) if pixels[n : n + 3] == bytes(colour)]
        if not spots:
            return None
        across, down = [s % width for s in spots], [s // width for s in spots]
        left, top = min(across), min(down)
        return left, top, max(across) - left + 1, max(down) - top + 1

    def click_on(self, area):
        """Click in the middle of this part of the screen."""
        width, _, pixels = screen.grab(self.card)
        height = len(pixels) // 3 // width
        with pointer() as click:
            click((area[0] + area[2] / 2) / width, (area[1] + area[3] / 2) / height)
            time.sleep(0.3)

    def is_open(self):
        """What the shell hears."""
        return self.ask("OverviewState")["Ok"]["OverviewState"]["is_open"]

    def windows(self):
        """Each window's size, and whether it has the focus."""
        return [(w["layout"]["tile_size"], w["is_focused"]) for w in self.ask("Windows")["Ok"]["Windows"]]

    def test_all_windows_are_seen_small_and_come_back(self):
        """A window keeps its size; only its picture is small."""
        before, told = self.place(), self.windows()
        self.press("super+tab")
        small = self.place()
        self.assertTrue(self.is_open())
        self.assertEqual(self.windows(), told)
        for big, little in zip(before[2:], small[2:]):
            self.assertAlmostEqual(little, big * SMALL, delta=2)
        self.press("super+tab")
        self.assertEqual(self.place(), before)
        self.assertFalse(self.is_open())

    def test_keys_and_the_mouse_choose_a_window(self):
        """Down goes to the other workspace, Escape leaves, a click opens."""
        first = self.place()
        self.act("FocusWorkspace", reference={"Index": 2})
        window = self.start([sys.executable, str(HERE / "window.py"), bytes(OTHER).hex()])
        window.stdout.readline()
        self.assertEqual(self.place(), None, "it is on the other workspace")
        self.press("super+tab")
        above, here = self.place(), self.place(OTHER)
        self.assertLess(above[1] + above[3], here[1], "one above the other")
        self.press("up")
        self.assertGreater(self.place()[1], above[1])
        self.press("esc")
        self.assertFalse(self.is_open())
        self.assertEqual((self.place(), self.place(OTHER)), (first, None))
        self.press("super+tab")
        below = self.place(OTHER)
        self.click_on(below)
        self.assertFalse(self.is_open())
        self.assertEqual(self.place(), None)
        self.assertIsNotNone(self.place(OTHER))

    def test_a_window_put_away_is_seen_beside_the_others(self):
        """Smaller than they are, and a click brings it back."""
        first = self.place()
        window = self.start([sys.executable, str(HERE / "window.py"), bytes(OTHER).hex()])
        window.stdout.readline()
        other = self.place(OTHER)
        self.press("super+alt+y")
        self.assertIsNone(self.place(OTHER))
        self.press("super+tab")
        small, others = self.place(OTHER), self.place()
        self.assertGreater(small[0], others[0] + others[2])
        self.assertAlmostEqual(small[2], other[2] * SMALL * 0.618034, delta=2)
        self.assertEqual([w["beonux"]["away"] for w in self.ask("Windows")["Ok"]["Windows"]], [False, True])
        self.click_on(small)
        self.assertFalse(self.is_open())
        self.assertIsNotNone(self.place(OTHER))
        self.assertIsNotNone(first)

    def test_the_keys_bring_a_window_back_that_was_put_away(self):
        """Right of the last window, and Return."""
        window = self.start([sys.executable, str(HERE / "window.py"), bytes(OTHER).hex()])
        window.stdout.readline()
        for keys, back in ((("right", "esc"), False), (("right", "right", "return"), True)):
            if self.place(OTHER):
                self.press("super+alt+y")
            self.press("super+tab")
            for key in keys:
                self.press(key)
            self.assertFalse(self.is_open())
            self.assertEqual(self.place(OTHER) is not None, back, keys)
        self.assertEqual([w["is_focused"] for w in self.ask("Windows")["Ok"]["Windows"]], [False, True])


if __name__ == "__main__":
    unittest.main()

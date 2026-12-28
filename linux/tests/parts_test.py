#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""The corners of the screen, the bare desktop and the windows of one app, on
a real screen, with a real keyboard and mouse.

Run it as `session_test.py` is run. It takes about fifteen seconds.
"""

import pathlib
import sys
import time
import unittest

import screen
import trial
from keyboard import keyboard, pointer
from trial import ACCENT, BLACK, HERE, WINDOW, Trial

CONFIG = """
input { keyboard { xkb { layout "us"; }; }; }
gestures { hot-corners { bottom-left "windows"; bottom-right "app"; top-right "desktop"; }; }
binds { Mod+D { show-desktop; }; Mod+A { show-app-windows; }; Mod+L { maximize-column; }; }
"""
OTHER = (0x20, 0xA0, 0x40)
STAYS = 21


class PartsTests(Trial):
    """One window, and what the corners do with it."""

    def setUp(self):
        """Start with a keyboard and a mouse in the middle."""
        super().setUp()
        for name, tool in (("press", keyboard()), ("point", pointer())):
            setattr(self, name, tool.__enter__())
            self.addCleanup(tool.__exit__, None, None, None)
        time.sleep(0.3)
        self.go(0.5, 0.3)

    def call(self):
        """With the corners and two keys."""
        config = pathlib.Path(self.folder.name) / "config.kdl"
        config.write_text(CONFIG, encoding="utf-8")
        return [trial.PROGRAM, "-c", str(config)]

    def go(self, right, down):
        """Move the pointer there and let it rest."""
        self.point(right, down, press=False)
        time.sleep(0.25)

    def spots(self, colour=WINDOW):
        """Every place of a colour, and the size of the screen."""
        width, height, pixels = screen.grab(self.card)
        found = [n // 3 for n in range(0, len(pixels), 3) if pixels[n : n + 3] == bytes(colour)]
        return {(s % width, s // width) for s in found}, width, height

    def is_open(self):
        """What the shell hears of the overview."""
        return self.ask("OverviewState")["Ok"]["OverviewState"]["is_open"]

    def test_the_desktop_is_free_and_a_piece_stays_in_each_corner(self):
        """All of the window is near a corner; a key brings it back."""
        before, width, height = self.spots()
        self.press("super+d")
        time.sleep(0.8)
        after, _, _ = self.spots()
        near = [x < STAYS or x >= width - STAYS for x, _ in after] + [y < STAYS or y >= height - STAYS for _, y in after]
        self.assertTrue(all(near), "nothing is left in the middle")
        accent, _, _ = self.spots(ACCENT)
        corners = {(x > width / 2, y > height / 2) for x, y in accent}
        self.assertEqual(len(corners), 4, "an edge in each corner")
        self.press("super+d")
        time.sleep(0.6)
        self.assertEqual(self.spots()[0], before)
        self.sees(BLACK, WINDOW, ACCENT)

    def test_the_way_is_along_the_four_arms(self):
        """Half way there the middle of each side is free, and each quarter
        still has its part of the window."""
        self.press("super+l")
        time.sleep(0.6)
        self.press("super+d")
        films = [screen.grab(self.card) for _ in range(6)]
        seen = []
        for width, height, pixels in films:
            at = lambda x, y, wide=width, all=pixels: all[(y * wide + x) * 3 :][:3] == bytes(WINDOW)
            cross = [at(width // 2, height // 4), at(width // 2, height * 3 // 4)]
            cross += [at(width // 4, height // 2), at(width * 3 // 4, height // 2)]
            corners = [at(x, y) for x in (40, width - 40) for y in (40, height - 40)]
            seen.append((any(cross), all(corners)))
        self.assertIn((False, True), seen, "four parts, and a gap between them")

    def test_corners_open_and_close_and_wait(self):
        """Each does its own work, once, and not on the way past."""
        self.go(0.0, 1.0)
        self.assertTrue(self.is_open(), "all windows")
        time.sleep(0.5)
        self.assertTrue(self.is_open(), "it stays while the pointer rests")
        self.go(0.5, 0.3)
        self.go(0.0, 1.0)
        self.assertFalse(self.is_open(), "the second time it closes")
        self.go(0.5, 0.3)
        self.point(1.0, 0.0, press=False)
        self.go(0.5, 0.3)
        self.assertTrue(self.spots()[0], "too short to do anything")
        self.go(1.0, 0.0)
        time.sleep(0.6)
        _, width, _ = self.spots()
        self.assertFalse([x for x, _ in self.spots()[0] if STAYS <= x < width - STAYS])
        self.go(0.0, 0.0)
        self.assertFalse(self.is_open(), "a corner without work")

    def test_only_the_windows_of_the_app_in_use(self):
        """The other one is not seen; Escape brings both back."""
        window = self.start(["env", "APP=other", sys.executable, str(HERE / "window.py"), bytes(OTHER).hex()])
        window.stdout.readline()
        time.sleep(0.5)
        self.go(1.0, 1.0)
        time.sleep(0.5)
        self.assertTrue(self.is_open())
        self.assertTrue(self.spots(OTHER)[0])
        self.assertFalse(self.spots()[0])
        self.press("esc")
        time.sleep(0.6)
        self.assertFalse(self.is_open())
        self.assertTrue(self.spots(OTHER)[0])

    def test_no_key_reaches_a_window_that_is_aside(self):
        """Escape and a click on a piece bring the windows back."""
        whole = len(self.spots()[0])
        for back in (lambda: self.press("esc"), lambda: self.point(0.005, 0.99)):
            self.press("super+d")
            time.sleep(0.6)
            self.assertLess(len(self.spots()[0]), whole / 9)
            back()
            time.sleep(0.6)
            self.assertGreater(len(self.spots()[0]), whole * 0.98)


if __name__ == "__main__":
    unittest.main()

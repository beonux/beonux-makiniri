#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""Fingers on a touchpad: along the strip, to a workspace, to all windows.

Run it as `session_test.py` is run. It takes about ten seconds.
"""

import os
import pathlib
import sys
import time
import unittest

from keyboard import pointer, touchpad
from trial import HERE, PROGRAM, Trial


class FingersTests(Trial):
    """Three windows and a touchpad."""

    def setUp(self):
        """Plug it in."""
        super().setUp()
        for colour in ("1e6b52", "5a2d82"):
            window = self.start([sys.executable, str(HERE / "window.py"), colour])
            window.stdout.readline()
        pad = touchpad()
        self.move = pad.__enter__()
        self.addCleanup(pad.__exit__, None, None, None)

    def swipe(self, fingers, right=0, down=0):
        """Fingers side by side, from the middle, so many millimetres."""
        starts = [(1300 + 450 * n, 1600) for n in range(fingers)]
        self.move(*((s, (s[0] + 40 * right, s[1] + 40 * down)) for s in starts))

    def used(self):
        """The window in use, or none."""
        window = self.ask("FocusedWindow")["Ok"]["FocusedWindow"]
        return window and window["id"]

    def workspace(self):
        """The place of the workspace in use."""
        (one,) = (w["idx"] for w in self.ask("Workspaces")["Ok"]["Workspaces"] if w["is_focused"])
        return one

    def test_three_fingers_go_to_windows_and_workspaces(self):
        """The desktop follows them."""
        self.assertEqual(self.used(), 3)
        self.swipe(3, right=12)
        self.assertEqual(self.used(), 2)
        self.swipe(3, right=-12)
        self.assertEqual(self.used(), 3)
        self.swipe(3, down=-12)
        self.assertEqual((self.workspace(), self.used()), (2, None))
        self.swipe(3, down=12)
        self.assertEqual((self.workspace(), self.used()), (1, 3))

    def test_four_fingers_show_all_windows(self):
        """Up opens the overview, down leaves it."""
        opened = lambda: self.ask("OverviewState")["Ok"]["OverviewState"]["is_open"]
        self.swipe(4, down=-15)
        self.assertTrue(opened())
        self.swipe(4, down=15)
        self.assertFalse(opened())
        self.swipe(2, down=15)
        self.assertEqual((opened(), self.used()), (False, 3), "two fingers scroll")

    def test_four_fingers_go_down_to_the_desktop(self):
        """Down once more moves the windows aside, so the way up to all of them is one step longer."""
        seen = []
        for way in (15, -15, -15):
            self.swipe(4, down=way)
            seen.append(self.ask("OverviewState")["Ok"]["OverviewState"]["is_open"])
        self.assertEqual(seen, [False, False, True])


class SetupTests(Trial):
    """A touchpad that is plugged in while the config file changes."""

    def call(self):
        """With a config file that says nothing of touchpads."""
        self.config = pathlib.Path(self.folder.name) / "config.kdl"
        self.config.write_text("", encoding="utf-8")
        return [PROGRAM, "-c", str(self.config)]

    def said(self, guest):
        """What it printed since the last time, perhaps nothing."""
        os.set_blocking(guest.stdout.fileno(), False)
        try:
            return os.read(guest.stdout.fileno(), 9999)
        except BlockingIOError:
            return b""

    def test_a_tap_is_a_click_as_soon_as_it_is_asked_for(self):
        """The guest says each click. Nobody signs in again."""
        guest = self.start([sys.executable, str(HERE / "guest.py"), "menu"])
        with pointer() as go, touchpad() as move:
            go(0.75, 0.5, press=False)
            tap = lambda: move(((2000, 1600), (2000, 1600)), steps=1, rest=0.02)
            time.sleep(0.5)
            tap()
            self.config.write_text("input { touchpad { tap; }; }\n", encoding="utf-8")
            self.act("LoadConfigFile")
            time.sleep(0.5)
            self.assertNotIn(b"open", self.said(guest))
            tap()
            self.assertIn(b"open", self.said(guest))


if __name__ == "__main__":
    unittest.main()

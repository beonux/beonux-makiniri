#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""Windows have round corners and a shadow, on a real screen.

Run it as `lock_test.py` is run. It takes about five seconds.
"""

import pathlib
import sys
import time
import unittest

import screen
import trial
from trial import ACCENT, BLACK, WINDOW, Trial

RADIUS = 13
CORNERS = "window-rule { geometry-corner-radius 13; }\n"
SHADOW = "layout { shadow { on; }; }\n"


class LookTests(Trial):
    """One window manager, with a config file, for each test."""

    def call(self):
        """Start it with round corners and nothing else."""
        self.config = pathlib.Path(self.folder.name) / "config.kdl"
        self.config.write_text(CORNERS, encoding="utf-8")
        return [trial.PROGRAM, "-c", str(self.config)]

    def sees(self, *wanted):
        """Round edges mix colours: only ask that these are there."""
        for _ in range(20):
            if {bytes(colour) for colour in wanted} <= trial.colours(self.card):
                return
            time.sleep(0.1)
        self.fail(f"not all of {wanted}")

    def picture(self):
        """The colour at a point of the screen, and the window's edges."""
        time.sleep(0.4)
        width, _, pixels = screen.grab(self.card)

        def at(x, y):
            return tuple(pixels[3 * (y * width + x) : 3 * (y * width + x) + 3])

        spots = [n // 3 for n in range(0, len(pixels), 3) if pixels[n : n + 3] == bytes(WINDOW)]
        across, down = [s % width for s in spots], [s // width for s in spots]
        return at, (min(across), min(down), max(across), max(down))

    def test_corners_are_round(self):
        """Each corner of the window shows what is behind; its sides do not."""
        at, (left, top, right, low) = self.picture()
        for x, y in ((left, top), (right, top), (left, low), (right, low)):
            self.assertNotEqual(at(x, y), WINDOW)
        for x in (left + RADIUS + 1, right - RADIUS - 1):
            self.assertEqual((at(x, top), at(x, low)), (WINDOW, WINDOW))
        for y in (top + RADIUS + 1, low - RADIUS - 1):
            self.assertEqual((at(left, y), at(right, y)), (WINDOW, WINDOW))
        # The ring goes round the corner: its middle lies on the diagonal.
        middle, far = RADIUS, round((RADIUS + 1) * 0.7071)
        ring = at(left + middle - far, top + middle - far)
        self.assertLess(sum(abs(a - b) for a, b in zip(ring, ACCENT)), 60, ring)
        # And nothing sticks out beyond it.
        self.assertEqual(at(left - 2, top - 2), BLACK)

    def test_a_sharp_picture_with_an_edge_around_it_is_cut_at_the_window(self):
        """The dialog for files of GTK 3 lost a strip at its left and its top on a MacBook."""
        (name,) = self.ask("Outputs")["Ok"]["Outputs"]
        self.ask({"Output": {"output": name, "action": {"Scale": {"scale": {"Specific": 2}}}}})
        _, plain = self.picture()
        self.act("CloseWindow", id=1)
        self.env["EDGE"] = "21"
        self.start([sys.executable, str(trial.HERE / "window.py"), bytes(WINDOW).hex()]).stdout.readline()
        at, edges = self.picture()
        self.assertEqual(edges, plain)
        left, top, right, low = edges
        for x, y in ((left, top), (right, top), (left, low), (right, low)):
            self.assertNotEqual(at(x, y), WINDOW)
        for x in (left + 2 * RADIUS + 1, right - 2 * RADIUS - 1):
            self.assertEqual((at(x, top), at(x, low)), (WINDOW, WINDOW))
        for y in (top + 2 * RADIUS + 1, low - 2 * RADIUS - 1):
            self.assertEqual((at(left, y), at(right, y)), (WINDOW, WINDOW))

    def test_a_full_window_has_its_corners(self):
        """It fills the screen to the last pixel."""
        self.act("FullscreenWindow", id=None)
        time.sleep(0.4)
        self.assertEqual(trial.colours(self.card), {bytes(WINDOW)})

    def test_a_new_gap_is_used_at_once(self):
        """Also between windows that are there; a wrong line is left out, as at sign-in."""
        _, (left, top, _, _) = self.picture()
        for gap, more in ((24, 24 - 13), (9000, 0)):
            self.config.write_text(CORNERS + f"layout {{ gaps {gap}; }}\n", encoding="utf-8")
            self.act("LoadConfigFile")
            _, seen = self.picture()
            self.assertEqual(seen[:2], (left + more, top + more), gap)
        # What Settings writes is in a file of its own, below our lines.
        self.config.with_name("windows.kdl").write_text("layout { gaps 34; }\n", encoding="utf-8")
        self.config.write_text(CORNERS + 'layout { gaps 13; }\ninclude "windows.kdl"\n', encoding="utf-8")
        self.act("LoadConfigFile")
        _, seen = self.picture()
        self.assertEqual(seen[:2], (left + 21, top + 21), "the included file")

    def test_the_window_in_use_sits_in_the_middle(self):
        """As soon as Settings says so. Before, it is at the left of two."""
        self.start([sys.executable, str(trial.HERE / "window.py"), "1e6b52"]).stdout.readline()
        self.act("FocusWindow", id=1)
        width, _, _ = screen.grab(self.card)
        _, (left, _, right, _) = self.picture()
        self.assertGreater(width - left - right, 100)
        self.config.write_text(CORNERS + 'layout { center-focused-column "always"; }\n', encoding="utf-8")
        self.act("LoadConfigFile")
        time.sleep(0.4)
        _, (left, _, right, _) = self.picture()
        self.assertAlmostEqual(left + right, width, delta=2)

    def test_the_ring_follows_the_look(self):
        """By day it is dark with a white line beside it."""
        self.config.write_text(CORNERS + 'overview { backdrop-color "#F2ECE3"; }\n', encoding="utf-8")
        self.act("LoadConfigFile")
        self.sees((0x39, 0x3D, 0x8F), (0xFF, 0xFF, 0xFF), WINDOW)
        self.assertNotIn(bytes(ACCENT), trial.colours(self.card))

    def test_a_shadow_falls(self):
        """Below the window more than above, and only when it is asked for."""
        at, (left, top, right, low) = self.picture()
        middle = (left + right) // 2
        self.assertEqual(at(middle, low + 6), BLACK)
        self.config.write_text(CORNERS + SHADOW, encoding="utf-8")
        self.act("LoadConfigFile")
        at, _ = self.picture()
        below, above = at(middle, low + 6), at(middle, top - 6)
        self.assertGreater(sum(below), sum(above), "its colour is lighter than black")


if __name__ == "__main__":
    unittest.main()

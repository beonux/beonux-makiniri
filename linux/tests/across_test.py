#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""One row of windows through two screens that stand side by side.

Run it as `screens_test.py` is run. The windows are a quarter, a half and a
half of a screen wide, so the edge between the screens cuts the third one.
"""

import pathlib
import time
import unittest

import crossing_test
import screens_test
import trial
from keyboard import mouse
from trial import WINDOW, colours

GREEN, PURPLE, BLUE = 0x1E6B52, 0x5A2D82, 0x2D5A82
CONFIG = """
layout {
    gaps 8
    default-column-width { proportion 0.5; }
}
binds {
    Mod+Alt+Left { focus-column-or-monitor-left; }
    Mod+Alt+Right { focus-column-or-monitor-right; }
}
"""
APART = CONFIG.replace("gaps 8", "gaps 8\n    row-across-screens false")
LEFT, RIGHT = crossing_test.GO + "left", crossing_test.GO + "right"


class AcrossTests(crossing_test.Rows):
    """The drawing of the owner."""

    def setUp(self):
        """The quarter, the half that is in use, and the half that is cut."""
        super().setUp()
        self.act("SetColumnWidth", change={"SetProportion": 25.0})
        self.row = [self.windows()[0]["id"], self.opened(GREEN), self.opened(PURPLE)]
        self.walk(LEFT, 1)

    def call(self):
        """With gaps and widths, and nothing said about the row."""
        self.config = pathlib.Path(self.folder.name) / "config.kdl"
        self.config.write_text(CONFIG, encoding="utf-8")
        return [trial.PROGRAM, "-c", str(self.config)]

    def shows(self, *wanted):
        """Which of these windows each screen shows, once nothing moves."""
        known = [int.from_bytes(bytes(WINDOW)), GREEN, PURPLE, BLUE]
        self.picture(0), self.picture(1)
        seen = [[colour.to_bytes(3) in colours(self.card, at) for colour in known] for at in (0, 1)]
        self.assertEqual([[n + 1 for n, there in enumerate(one) if there] for one in seen], list(wanted))

    def test_the_edge_cuts_a_window_and_the_row_goes_on(self):
        """It goes to the display whole with the key, the others along, and back again to the pixel."""
        self.assertEqual(self.focus(), self.row[1])
        self.shows([1, 2, 3], [3])
        before = self.picture(0), self.picture(1)
        self.assertEqual(self.walk(RIGHT, 1), [self.row[2]])
        self.shows([1, 2], [3])
        self.assertEqual(self.homes()[self.row[2]], self.names[1], "the shell hears of the display")
        self.assertEqual(self.walk(LEFT, 1), [self.row[1]])
        self.assertEqual((self.picture(0), self.picture(1)), before)

    def test_a_new_window_opens_on_the_display(self):
        """Right of the one in use there. The way back is the same."""
        self.walk(RIGHT, 1)
        self.row.append(self.opened(BLUE))
        self.assertEqual(self.homes()[self.row[3]], self.names[1])
        self.shows([1, 2], [3, 4])
        self.assertEqual(self.walk(LEFT, 3), self.row[2::-1])
        self.shows([1, 2, 3], [3, 4])

    def test_a_click_beyond_the_edge_reaches_the_cut_window(self):
        """On the display, where the rest of it is."""
        with mouse() as push:
            time.sleep(0.5)
            push(9000, -9000)
            push(0, 150)
            # From the right edge of the display to the left, up to the window.
            for _ in range(200):
                push(-20, 0, press=True)
                if self.focus() != self.row[1]:
                    break
        self.waits(lambda: self.focus() == self.row[2])
        self.shows([1, 2], [3])

    def test_the_file_gives_each_screen_its_own_row_and_takes_it_back(self):
        """Read again, it counts at once, and no window is lost."""
        self.walk(RIGHT, 1)
        self.config.write_text(APART, encoding="utf-8")
        self.act("LoadConfigFile")
        self.shows([1, 2], [3])
        self.act("FocusWindow", id=self.row[1])
        self.shows([1, 2], [3])
        self.config.write_text(CONFIG, encoding="utf-8")
        self.act("LoadConfigFile")
        self.assertEqual(self.walk(LEFT, 2), [self.row[0]] * 2)
        self.assertEqual(self.walk(RIGHT, 2), self.row[1:])

    def test_the_cable_goes_out_and_the_row_stays(self):
        """All windows are on the screen that is left, and the display takes its part again."""
        for n in screens_test.PAIRS:
            screens_test.write(f"connectors/{n}/status", "2")
            self.waits(lambda: len(self.places()) == 1)
            self.walk(LEFT, 3)
            self.assertEqual(self.walk(RIGHT, 2), self.row[1:])
            screens_test.write(f"connectors/{n}/status", "1")
            self.waits(lambda: len(self.places()) == 2)
            self.walk(LEFT, 3)
            self.assertEqual(self.walk(RIGHT, 2), self.row[1:])


if __name__ == "__main__":
    unittest.main()

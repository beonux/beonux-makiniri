#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""Rules for some windows, and the ground of an empty screen, on a real screen.

Run it as `lock_test.py` is run. It takes about six seconds.
"""

import os
import pathlib
import time
import unittest
from unittest import mock

import trial
from programs_test import Program
from trial import Trial

QUIET = (0x2F, 0x34, 0x54)
RULES = """
layout { background-color "#2f3454"; }
window-rule { match app-id="^org\\\\.beonux\\\\.Trial$"; open-floating true; }
window-rule {
    match app-id="^org\\\\.beonux\\\\.Trial$" title="^Player$"
    open-floating false
}
"""


class RulesTests(Trial):
    """One window manager, with rules, for each test."""

    def call(self):
        """Start it with the rules."""
        config = pathlib.Path(self.folder.name) / "config.kdl"
        config.write_text(RULES, encoding="utf-8")
        return [trial.PROGRAM, "-c", str(config)]

    def sees(self, *wanted, corner=0):
        """The ground has a colour; black is only the line beside the accent."""
        super().sees(QUIET, *wanted, corner=corner)

    def test_the_arrow_comes_with_the_first_window(self):
        """An empty screen is only its ground."""
        self.act("CloseWindow", id=1)
        for _ in range(20):
            if trial.colours(self.card) == {bytes(QUIET)}:
                return
            time.sleep(0.1)
        self.fail("an empty screen has one colour and no arrow")

    def test_a_window_follows_its_rule_when_its_title_changes(self):
        """The window of a film leaves the row in the size it chooses, and comes back when the film is closed."""
        with mock.patch.dict(os.environ, self.env):
            program = Program()
        self.addCleanup(program.socket.close)
        program.open()
        program.look()
        (top,) = program.sizes

        def name(code, text):
            """Say the title (2) or the app (3) of the window."""
            program.send(top, code, text)
            program.look(0.5)
            window = self.ask("Windows")["Ok"]["Windows"][-1]
            return window["is_floating"], window["layout"]["window_size"]

        name(2, "Player")
        before = name(3, "org.beonux.Trial")
        self.assertFalse(before[0], "the second rule names it too")
        program.sizes[top] = (420, 220)
        self.assertEqual(name(2, "A film"), (True, [420, 220]))
        self.assertEqual(name(2, "Player"), before)


if __name__ == "__main__":
    unittest.main()

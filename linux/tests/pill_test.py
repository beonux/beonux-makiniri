#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""When the shell is told to show the pill of a window, and when not.

Run it as `session_test.py` is run. It takes about ten seconds.
"""

import json
import socket
import threading
import time
import unittest

from keyboard import keyboard, pointer
from trial import Trial


class PillTests(Trial):
    """One window, a keyboard, and a shell that listens."""

    def setUp(self):
        """Listen from the start."""
        super().setUp()
        self.heard = []
        shell = socket.socket(socket.AF_UNIX)
        self.addCleanup(shell.close)
        shell.connect(self.env["NIRI_SOCKET"])
        shell.sendall(b'"EventStream"\n')
        threading.Thread(target=self.listen, args=(shell.makefile(),), daemon=True).start()
        (screen,) = self.ask("Outputs")["Ok"]["Outputs"].values()
        self.wide, self.high = screen["logical"]["width"], screen["logical"]["height"]
        (self.window,) = self.ask("Windows")["Ok"]["Windows"]

    def listen(self, lines):
        """Keep every pill that is told."""
        for line in lines:
            event = json.loads(line)
            if "BeonuxPillChanged" in event:
                self.heard.append(event["BeonuxPillChanged"]["pill"])

    def pill(self):
        """The last one told, when there was time for it."""
        time.sleep(0.5)
        return self.heard[-1]

    def test_super_shows_it_and_a_shortcut_does_not(self):
        """Held alone; and it goes when Super does."""
        self.assertIsNone(self.pill())
        with keyboard() as press:
            press("super+l", 0.5)
            self.assertEqual(self.heard, [None])
            press("super", 0.5)
            self.assertIsNone(self.pill())
        _, seen, _ = self.heard
        self.assertEqual((seen["window"], seen["height"]), (self.window["id"], 44))
        self.assertEqual(seen["width"], self.window["layout"]["window_size"][0])

    def test_a_pointer_that_rests_at_the_edge_shows_it(self):
        """Crossing the edge does not, and the pill stays while it is used."""
        middle = (13 + self.window["layout"]["window_size"][0] / 2) / self.wide
        with pointer() as go:
            go(middle, 0.5, press=False)
            go(middle, 10 / self.high, press=False)
            time.sleep(0.05)
            go(middle, 0.5, press=False)
            self.assertIsNone(self.pill())
            self.assertEqual(self.heard, [None])
            go(middle, 10 / self.high, press=False)
            self.assertEqual(self.pill()["window"], self.window["id"])
            go(middle, 30 / self.high, press=False)
            self.assertIsNotNone(self.pill())
            go(middle, 0.5, press=False)
            self.assertIsNone(self.pill())

    def test_a_window_that_waits_for_a_person_shows_it(self):
        """By itself, until they have seen it."""
        self.assertIn("Ok", self.act("SetStatus", id=self.window["id"], status="error"))
        self.assertIsNotNone(self.pill())
        self.act("WindowAction", id=self.window["id"], action="acknowledge")
        self.assertIsNone(self.pill())


if __name__ == "__main__":
    unittest.main()

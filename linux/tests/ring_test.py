#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""The ring around a window says how its work stands, on a real screen.

Run it as `lock_test.py` is run. It takes about ten seconds.
"""

import sys
import time
import unittest

import screen
from trial import ACCENT, BLACK, HERE, WINDOW, Trial

AMBER, RED, QUIET = (0xF2, 0xB4, 0x51), (0xFF, 0x8D, 0x80), (0x6B, 0x6E, 0x94)
CHILD = (0x1E, 0x6B, 0x52)


class RingTests(Trial):
    """One window manager for each test."""

    def pictures(self, seconds):
        """How many different pictures are seen in this time."""
        end, seen = time.monotonic() + seconds, set()
        while time.monotonic() < end:
            seen.add(screen.grab(self.card)[2])
            time.sleep(0.05)
        return len(seen)

    def work(self):
        """Ticks of work the window manager has done."""
        number = self.env["NIRI_SOCKET"].rsplit(".", 2)[-2]
        with open(f"/proc/{number}/stat", encoding="utf-8") as stat:
            return sum(map(int, stat.read().split()[13:15]))

    def test_each_status_is_seen(self):
        """Its colour is there; an error stays until a person has seen it."""
        for status, colour in (("awaiting_approval", AMBER), ("error", RED)):
            told = self.act("SetStatus", id=1, status=status, role="agent")
            self.assertIn("Ok", told)
            self.sees(BLACK, WINDOW, colour)
        self.act("SetStatus", id=1, status="idle")
        self.sees(BLACK, WINDOW, RED)
        self.act("WindowAction", id=1, action="acknowledge")
        self.sees(BLACK, WINDOW, ACCENT)

    def test_only_work_moves(self):
        """The ring moves while a program works, and for nobody who minds."""
        self.assertEqual(self.pictures(1), 1)
        self.act("SetStatus", id=1, status="streaming")
        self.assertGreater(self.pictures(1.5), 3)
        before = self.work()
        time.sleep(2)
        self.assertLess(self.work() - before, 20, "a tenth of one processor")
        self.act("ReduceMotion", on=True)
        time.sleep(0.5)
        self.assertEqual(self.pictures(1), 1)

    def test_a_cluster_is_one(self):
        """What a program in a window opens joins it, and leaves with it."""
        opener = [sys.executable, str(HERE / "window.py"), bytes(WINDOW).hex()]
        first = self.start([*opener, bytes(CHILD).hex()])
        first.stdout.readline()
        self.sees(BLACK, WINDOW, CHILD, ACCENT, QUIET)
        windows = self.ask("Windows")["Ok"]["Windows"]
        clusters = [w["beonux"]["cluster"] for w in windows]
        self.assertEqual(clusters, [1, 2, 2])
        self.act("ClusterAction", id=3, action="park")
        self.sees(BLACK, WINDOW, ACCENT)
        self.act("ClusterAction", id=3, action="promote")
        self.sees(BLACK, WINDOW, CHILD, ACCENT, QUIET)


if __name__ == "__main__":
    unittest.main()

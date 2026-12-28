#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""Another console takes the screen, and gives it back.

Run it as `lock_test.py` is run, on a computer that has consoles: it goes to
another one and back. It takes about ten seconds.
"""

import os
import pathlib
import subprocess
import sys
import time
import unittest

from keyboard import pointer
from trial import ACCENT, BLACK, HERE, WINDOW, Trial

ACTIVE = pathlib.Path("/sys/class/tty/tty0/active")
LOCK = (0x5A, 0x2D, 0x82)


@unittest.skipUnless(ACTIVE.exists(), "no consoles here")
class ConsoleTests(Trial):
    """One window manager for each test, on the console that is seen."""

    console = "1"

    def go(self, console):
        """Show this console, as a person does with Ctrl, Alt and its key."""
        subprocess.run(["chvt", console.removeprefix("tty")], check=True, timeout=5)
        self.assertEqual(ACTIVE.read_text().strip(), console)

    def away_and_back(self):
        """To the console after ours, and back again."""
        ours = ACTIVE.read_text().strip()
        self.go(f"tty{int(ours.removeprefix('tty')) + 1}")
        time.sleep(1)
        self.assertIsNone(self.manager.poll(), "it ended")
        self.go(ours)
        time.sleep(0.5)

    def drawn(self):
        """How many layers of the card show a picture: the desktop, the pointer."""
        card = os.path.basename(self.card).removeprefix("card")
        state = pathlib.Path(f"/sys/kernel/debug/dri/{card}/state").read_text()
        return sum(
            line.strip().startswith("fb=") and line.strip() != "fb=0"
            for line in state.splitlines()
        )

    def test_the_desktop_and_the_pointer_return(self):
        """All that was seen before is seen again, before anybody moves."""
        with pointer() as go:
            go(0.5, 0.5, press=False)
            time.sleep(0.3)
            before = self.drawn()
            self.assertEqual(before, 2, "the desktop and the pointer")
            for _ in range(2):
                self.away_and_back()
                self.sees(BLACK, WINDOW, ACCENT)
                self.assertEqual(self.drawn(), before)

    def test_the_lock_returns(self):
        """A locked screen shows the lock, and never what is under it."""
        lock = self.start([sys.executable, str(HERE / "locker.py"), bytes(LOCK).hex()])
        self.assertEqual(lock.stdout.readline().strip(), "locked")
        self.away_and_back()
        self.sees(LOCK)


if __name__ == "__main__":
    unittest.main()

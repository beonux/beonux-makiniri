#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""The lock on a real screen output: nothing but the right end opens it.

Needs Linux with the `vkms` module loaded (a graphics card without a
monitor), root, and the built program: `sudo python3 linux/tests/lock_test.py
target/debug/makiniri`. It takes about ten seconds.
"""

import signal
import sys
import unittest

from trial import ACCENT, BLACK, HERE, WINDOW, Trial

LOCK, OTHER = (0x5A, 0x2D, 0x82), (0x1E, 0x6B, 0x52)


class LockTests(Trial):
    """One window manager for each test."""

    def lock(self, colour):
        """A lock program, and what it was told."""
        program = self.start(
            [sys.executable, str(HERE / "locker.py"), bytes(colour).hex()]
        )
        return program, program.stdout.readline().strip()

    def test_a_dead_lock_stays_locked(self):
        """Killed while it held the lock: black, and only a new lock opens."""
        first, told = self.lock(LOCK)
        self.assertEqual(told, "locked")
        self.sees(LOCK)
        first.send_signal(signal.SIGKILL)
        first.wait()
        self.sees(BLACK)
        close = self.act("FocusWorkspace", reference={"Index": 1})
        self.assertEqual(close, {"Err": "the screen is locked"})
        second, told = self.lock(OTHER)
        self.assertEqual(told, "locked")
        self.sees(OTHER)
        second.communicate("unlock\n")
        self.sees(BLACK, WINDOW, ACCENT)
        self.assertIn("Ok", self.act("FocusWorkspace", reference={"Index": 1}))

    def test_a_second_lock_is_refused(self):
        """A second program is refused, and changes nothing."""
        _, told = self.lock(LOCK)
        self.assertEqual(told, "locked")
        self.assertEqual(self.lock(OTHER)[1], "refused")
        self.sees(LOCK)


if __name__ == "__main__":
    unittest.main()

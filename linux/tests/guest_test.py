#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""What programs may ask of the desktop, and what they do not get.

Run it like `session_test.py`. It takes about fifteen seconds.
"""

import select
import sys
import time
import unittest

from keyboard import keyboard, mouse, touchpad
from trial import HERE, Trial


class GuestTests(Trial):
    """One window manager for each test."""

    def guest(self, what):
        """Start it. Its output is read in lines, so nothing may buffer."""
        guest = self.start([sys.executable, str(HERE / "guest.py"), what])
        self.bytes = b""
        return guest

    def says(self, guest, wait=2.0):
        """Its next line, or None after so long."""
        end = time.monotonic() + wait
        while b"\n" not in self.bytes:
            left = max(0, end - time.monotonic())
            if not select.select([guest.stdout], [], [], left)[0]:
                return None
            more = guest.stdout.buffer.raw.read(4096)
            if not more:
                return None
            self.bytes += more
        line, _, self.bytes = self.bytes.partition(b"\n")
        return line.decode()

    def plug(self, device):
        """A keyboard or a mouse until the test ends."""
        use = device.__enter__()
        self.addCleanup(device.__exit__, None, None, None)
        return use

    def focused(self):
        """The window with the focus."""
        time.sleep(0.2)
        windows = self.ask("Windows")["Ok"]["Windows"]
        return next(w["id"] for w in windows if w["is_focused"])

    def test_no_window_draws_a_frame(self):
        """Whatever it wants: 2 says that the desktop does it."""
        self.assertEqual(self.says(self.guest("frame")), "frame 2")

    def test_a_program_hears_its_scale_before_its_size(self):
        """At the start, and when the screen changes."""
        guest = self.guest("scale")
        first = self.lines(guest)
        self.assertEqual(first[0], "scale 1.0")
        name = next(iter(self.ask("Outputs")["Ok"]["Outputs"]))
        for wish, scale in (({"Specific": 1.5}, 1.5), ("Automatic", 1.0)):
            self.ask({"Output": {"output": name, "action": {"Scale": {"scale": wish}}}})
            said = self.lines(guest)
            self.assertEqual(said[0], f"scale {scale}")
            self.assertEqual(said[1].split()[0], "size")
            self.assertEqual(sum(line.startswith("scale") for line in said), 1)

    def test_only_a_person_brings_a_window_forward(self):
        """An old key press does nothing; the last one does."""
        guest = self.guest("front")
        for wanted in (3, 3, 2):
            self.assertEqual(self.says(guest), "ready")
            self.assertEqual(self.focused(), wanted)
            guest.stdin.write("\n")
            guest.stdin.flush()

    def test_a_guest_hears_that_nobody_is_there(self):
        """It is told, and again when a key is pressed."""
        press = self.plug(keyboard())
        guest = self.guest("idle")
        self.assertEqual(self.says(guest), "ready")
        self.assertEqual(self.says(guest), "idle")
        press("a")
        self.assertEqual(self.says(guest), "back")
        self.assertEqual(self.says(guest), "idle")

    def test_a_film_plays_on(self):
        """While it is seen; not when the screen is locked."""
        guest = self.guest("film")
        self.assertEqual(self.says(guest), "ready")
        self.assertIsNone(self.says(guest, 1.5))
        lock = self.start([sys.executable, str(HERE / "locker.py"), "203040"])
        self.assertEqual(lock.stdout.readline(), "locked\n")
        self.assertEqual(self.says(guest), "idle")

    def held(self, guest, push):
        """Push the mouse until the program has it."""
        for _ in range(200):
            push(9, 5)
            while line := self.says(guest, 0.01):
                if line == "held":
                    return
        self.fail("it never had the mouse")

    def lines(self, guest):
        """All that it says now."""
        return list(iter(lambda: self.says(guest, 0.3), None))

    def test_a_game_holds_the_mouse_still(self):
        """It hears of each push, and the pointer stays; the lock frees it."""
        push = self.plug(mouse())
        guest = self.guest("still")
        self.held(guest, push)
        self.lines(guest)
        push(7, -3)
        self.assertEqual(self.lines(guest), ["push 7.0 -3.0"])
        lock = self.start([sys.executable, str(HERE / "locker.py"), "203040"])
        self.assertEqual(lock.stdout.readline(), "locked\n")
        push(7, -3)
        self.assertIn("free", self.lines(guest))

    def test_a_program_keeps_the_mouse_inside(self):
        """It moves there and does not leave; the focus elsewhere frees it."""
        push = self.plug(mouse())
        guest = self.guest("inside")
        self.held(guest, push)
        for step in [5] * 20 + [-20] * 100:
            push(step, 0)
        said = self.lines(guest)
        self.assertTrue(any(line.startswith("at") for line in said))
        self.assertNotIn("left", said)
        self.act("FocusWindow", id=1)
        time.sleep(0.2)
        for _ in range(3):
            push(-20, 0)
        self.assertIn("free", self.lines(guest))

    def test_a_pinch_is_for_the_program(self):
        """Under the pointer: two fingers go apart, then together."""
        push, move = self.plug(mouse()), self.plug(touchpad())
        guest = self.guest("pinch")
        for _ in range(200):
            push(9, 5)
            if self.says(guest, 0.01) == "ready":
                break
        self.lines(guest)
        near, far = ((1800, 1600), (2200, 1600)), ((900, 1600), (3100, 1600))
        move(*zip(near, far))
        self.assertEqual(self.lines(guest), ["fingers 2", "larger"])
        move(*zip(far, near))
        self.assertEqual(self.lines(guest), ["fingers 2", "smaller"])


if __name__ == "__main__":
    unittest.main()

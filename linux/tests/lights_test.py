#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""The lights of a keyboard say which locks are on.

Run it as `lock_test.py` is run. The shell reads the same lights for its sign
in the bar, so a dark light also hides that sign. It needs a console of its
own: without one the kernel itself lights them, and nothing is tested.
"""

import fcntl
import pathlib
import sys
import time
import unittest

from keyboard import keyboard
from trial import Trial

DEVICES = pathlib.Path("/sys/class/input")
# Asks a device which of its lights are on, one bit for each; and their order.
EVIOCGLED = 0x80014519
LOCKS = ("numlock", "capslock", "scrolllock")
CONSOLES = pathlib.Path("/sys/class/tty/tty0/active")


def light(name, lock):
    """Whether this light of the keyboard with this name is on."""
    (board,) = [b for b in DEVICES.glob("input*") if (b / "name").read_text().strip() == name]
    (event,) = board.glob("event*")
    with open(f"/dev/input/{event.name}", "rb", buffering=0) as device:
        (lights,) = fcntl.ioctl(device, EVIOCGLED, bytes(1))
    return bool(lights >> LOCKS.index(lock) & 1)


@unittest.skipUnless(CONSOLES.exists(), "no consoles here")
class LightTests(Trial):
    """One window manager for each test, on the console that is seen."""

    console = "1"

    def shows(self, name, lock, on):
        """The light is so, within a second."""
        for _ in range(20):
            if light(name, lock) == on:
                return
            time.sleep(0.05)
        self.fail(f"{lock} of {name} is not {on}")

    def test_each_lock_has_its_light(self):
        """On with the first press, off with the second, and only its own."""
        name = "Beonux test keyboard"
        with keyboard() as press:
            for key, lock, other in (("caps", "capslock", "numlock"), ("num", "numlock", "capslock")):
                self.shows(name, lock, False)
                press(key)
                self.shows(name, lock, True)
                self.shows(name, other, False)
                press(key)
                self.shows(name, lock, False)

    def test_a_keyboard_that_joins_shows_them_too(self):
        """All keyboards share the locks, so a new one starts with the light on."""
        with keyboard() as press:
            press("caps")
            with keyboard(b"Beonux second keyboard") as second:
                self.shows("Beonux second keyboard", "capslock", True)
                second("caps")
                self.shows("Beonux test keyboard", "capslock", False)
            press("caps")
            self.shows("Beonux test keyboard", "capslock", True)
            press("caps")


if __name__ == "__main__":
    unittest.main(argv=sys.argv[:1])

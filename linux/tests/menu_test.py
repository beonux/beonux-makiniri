#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""An open menu lies over the window beside its own.

Run it as `session_test.py` is run. It takes about five seconds.
"""

import struct
import unittest

import programs_test
import screen
from keyboard import pointer
from locker import paint
from programs_test import MENU
from trial import Trial

WIDE, HIGH = 90, 55
OVER = 80  # of its width, how much lies over the other window


class MenuTests(Trial):
    """Two windows of one program, side by side."""

    program = programs_test.ProgramTests.program

    def menu(self, program, window, left):
        """Open one at this place in the window. Its surface."""
        shell = program.bind("xdg_wm_base", 3)
        spot, surface, frame, popup = (program.new() for _ in range(4))
        program.send(shell, 1, spot)
        program.send(spot, 1, WIDE, HIGH)
        program.send(spot, 2, left, 100, 1, 1)
        program.send(spot, 3, 8)  # it grows to the right and down from there
        program.send(spot, 4, 8)
        program.send(program.compositor, 0, surface)
        program.send(shell, 2, frame, surface)
        program.send(frame, 2, popup, window, spot)
        program.send(surface, 6)
        program.look()
        program.send(frame, 4, *struct.unpack("<I", program.last_of(frame, 0)))
        paint(program, program.shm, surface, (WIDE, HIGH), MENU)
        program.look()
        return surface

    def seen(self):
        """How many points of the menu are on the screen, and where one is."""
        wide, _, pixels = screen.grab(self.card)
        colour = MENU.to_bytes(3)
        at = [n // 3 for n in range(0, len(pixels), 3) if pixels[n : n + 3] == colour]
        middle = at[len(at) // 2]
        return len(at), (middle % wide / wide, middle // wide / (len(pixels) // 3 // wide))

    def test_it_is_whole_and_hears_the_click(self):
        """To the right from the first window, and to the left from the second."""
        for first in (True, False):
            with self.subTest(first=first):
                program = self.program()
                mouse = program.new()
                program.send(program.seat, 0, mouse)
                program.open()
                program.open()
                program.look(0.6)
                windows, sizes = list(program.windows), list(program.sizes.values())
                ids = sorted(w["id"] for w in self.ask("Windows")["Ok"]["Windows"])[-2:]
                self.act("FocusWindow", id=ids[0 if first else 1])
                program.look(0.6)
                window = windows[0 if first else 1]
                surface = self.menu(program, window, sizes[0][0] - WIDE + OVER if first else -OVER)
                many, at = self.seen()
                self.assertGreater(many, WIDE * HIGH * 0.9)
                with pointer() as go:
                    go(*at, press=False)
                    program.look()
                    self.assertEqual(struct.unpack_from("<2I", program.last_of(mouse, 0))[1], surface)
                program.socket.close()


if __name__ == "__main__":
    unittest.main()

#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""A screen that goes with all that was on it, and who is told: a bar, a
night light, a picture, a film in a bar, a listener that does not listen.

Run it as `session_test.py` is run. It takes about ten seconds.
"""

import json
import select
import socket
import struct
import tempfile
import time
import unittest

from blur_test import Glass
from edges import Edges
from keyboard import pointer
from screens_test import PAIRS, Screens, write

TOP, ALONG_THE_TOP, NO_KEYS = 2, 1 | 4 | 8, 0
CLOSED, FAILED, IDLED, NO_PICTURE = 1, 1, 0, 3


class UnpluggedTests(Screens, Glass):
    """Two screens, and what programs had on them."""

    def test_a_bar_and_a_night_light_hear_that_their_screen_is_gone(self):
        """Each is told once, and the other screen goes on."""
        program = self.program()
        output, lights, light = program.bind("wl_output"), program.bind("zwlr_gamma_control_manager_v1"), program.new()
        program.send(lights, 0, light, output)
        layers, surface, bar = program.bind("zwlr_layer_shell_v1", 4), program.new(), program.new()
        program.send(program.compositor, 0, surface)
        program.send(layers, 0, bar, surface, output, TOP, "bar")
        for code, words in ((0, (0, 34)), (1, (ALONG_THE_TOP,)), (4, (NO_KEYS,))):
            program.send(bar, code, *words)
        program.send(surface, 6)
        program.look()
        told = [(light, FAILED), (bar, CLOSED)]
        self.assertFalse([e for e in program.heard if e[:2] in told])
        for n in PAIRS:
            write(f"connectors/{n}/status", "2")
            self.waits(lambda: len(self.places()) == 1)
            write(f"connectors/{n}/status", "1")
            self.waits(lambda: len(self.places()) == 2)
        program.look()
        self.assertEqual(sorted(e[:2] for e in program.heard if e[:2] in told), sorted(told))

    def test_a_picture_of_a_screen_that_is_gone(self):
        """It was asked for while the screen was there; the program hears that it failed."""
        program = self.program()
        output, pictures, frame = program.bind("wl_output"), program.bind("zwlr_screencopy_manager_v1"), program.new()
        program.send(pictures, 0, frame, 0, output)
        program.look()
        _, wide, high, row = struct.unpack("<4I", program.last_of(frame, 0))
        with tempfile.TemporaryFile() as file:
            file.truncate(row * high)
            pool, buffer = program.new(), program.new()
            program.send(program.shm, 0, pool, row * high, fd=file.fileno())
        program.send(pool, 0, buffer, 0, wide, high, row, 1)
        for n in PAIRS:
            write(f"connectors/{n}/status", "2")
            self.waits(lambda: len(self.places()) == 1)
            write(f"connectors/{n}/status", "1")
            self.waits(lambda: len(self.places()) == 2)
        program.send(frame, 0, buffer)
        program.look()
        self.assertEqual((program.last_of(frame, NO_PICTURE), program.last_of(frame, 2)), (b"", None))


class GoneTests(Edges, Glass):
    """One screen."""

    config = 'gestures { hot-corners { bottom-left "windows"; }; }\n'

    def test_a_film_in_a_bar_keeps_the_screen_on(self):
        """As one in a window does, until it ends."""
        program = self.program()
        surface, _ = self.sheet(program, TOP, 0xFF000000, 0xFF000000)
        films, watcher = program.bind("zwp_idle_inhibit_manager_v1"), program.bind("ext_idle_notifier_v1")
        film, rest = program.new(), program.new()
        program.send(films, 1, film, surface)
        program.send(watcher, 1, rest, 300, program.seat)
        program.look(1)
        self.assertIsNone(program.last_of(rest, IDLED), "the film plays")
        program.send(film, 0)
        program.look(1)
        self.assertIsNotNone(program.last_of(rest, IDLED), "the film has ended")

    def test_a_listener_that_reads_late_misses_nothing(self):
        """What does not fit waits for it, and the desktop does not wait."""
        with socket.socket(socket.AF_UNIX) as shell:
            shell.connect(self.env["NIRI_SOCKET"])
            shell.sendall(b'"EventStream"\n')
            time.sleep(0.2)
            start, times = time.monotonic(), 600
            for turn in range(times):
                self.act("FocusWorkspace", reference={"Index": 2 - turn % 2})
            self.assertLess(time.monotonic() - start, 10)
            heard = _drain_socket(shell)
        moves = _focused_workspaces(heard)[-times:]
        self.assertEqual(len(moves), times)
        self.assertTrue(all(a != b for a, b in zip(moves, moves[1:])), "in their order")

    def test_a_corner_does_nothing_once_the_screen_is_locked(self):
        """The pointer came there just before."""
        program = self.program()
        locks, lock = program.bind("ext_session_lock_manager_v1"), program.new()
        point = self.use(pointer())
        point(0.5, 0.3, press=False)
        time.sleep(0.3)
        point(0.0, 1.0, press=False)
        program.send(locks, 1, lock)
        program.look()
        self.assertIsNotNone(program.last_of(lock, 0), "locked")
        program.send(lock, 2)
        program.look()
        self.assertFalse(self.ask("OverviewState")["Ok"]["OverviewState"]["is_open"])


def _drain_socket(shell):
    """Read all buffered bytes from the event stream until idle."""
    heard = b""
    while select.select([shell], [], [], 0.5)[0]:
        heard += shell.recv(65536)
    return heard


def _focused_workspaces(heard):
    """Return focused workspace indices from WorkspacesChanged lines."""
    news = [json.loads(line) for line in heard.splitlines()]
    lists = [n["WorkspacesChanged"]["workspaces"] for n in news if "WorkspacesChanged" in n]
    return [next(space["idx"] for space in spaces if space["is_focused"]) for spaces in lists]


if __name__ == "__main__":
    unittest.main()

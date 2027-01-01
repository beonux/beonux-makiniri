#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""Shared Wayland test program helpers for `programs_test.py`."""

import os
import select
import struct
import time
from unittest import mock

import screen
from guest import Guest
from locker import paint
from trial import Trial

HAND, MENU = 0x2E86C1, 0xC0392B
SERVER = 2  # who draws the frame, in both protocols


class Program(Guest):
    """A program inside this test. It reads only when the test looks."""

    def __init__(self):
        """Its events, each as what, which and the rest."""
        super().__init__()
        self.heard = []

    def look(self, seconds=0.3):
        """Take what comes in this time, and answer as a window must."""
        end, fresh = time.monotonic() + seconds, []
        while (left := end - time.monotonic()) > 0:
            if not self.whole() and not select.select([self.socket], [], [], left)[0]:
                break
            event = self.next()
            self.draw(*event)
            fresh.append(event)
        self.heard += fresh
        return fresh

    def whole(self):
        """Whether an event was read already."""
        return len(self.bytes) >= 8 and len(self.bytes) >= struct.unpack_from("<I", self.bytes, 4)[0] >> 16

    def last_of(self, thing, code):
        """The body of the last such event."""
        return next((body for sender, which, body in reversed(self.heard) if (sender, which) == (thing, code)), None)


class Programs(Trial):
    """The first window, and programs of the test."""

    def program(self, kind=Program, **env):
        """It connects as the others do."""
        with mock.patch.dict(os.environ, {**self.env, **env}):
            made = kind()
        self.addCleanup(made.socket.close)
        return made

    def own_pointer(self, program, mouse):
        """The program draws the pointer. Returns the number of its arrival."""
        serial = struct.unpack_from("<I", program.last_of(mouse, 0))[0]
        hand = program.new()
        program.send(program.compositor, 0, hand)
        program.send(mouse, 0, serial, hand, 5, 5)
        paint(program, program.shm, hand, (21, 21), HAND)
        program.look()
        return serial

    def where(self, colour):
        """The first place with this colour, as left and top."""
        wide, _, pixels = screen.grab(self.card)
        at = next(n // 3 for n in range(0, len(pixels), 3) if pixels[n : n + 3] == colour.to_bytes(3))
        return at % wide, at // wide

    def bar(self, program, over, edges, high, keys):
        """A bar of the program, painted, with what it wants of the keyboard."""
        layers = program.bind("zwlr_layer_shell_v1", 4)
        surface, layer = program.new(), program.new()
        program.send(program.compositor, 0, surface)
        program.send(layers, 0, layer, surface, 0, over, "bar")
        for code, words in ((0, (0, high)), (1, (edges,)), (2, (-1,)), (4, (keys,))):
            program.send(layer, code, *words)
        program.send(surface, 6)
        program.look()
        serial, wide, high = struct.unpack("<III", program.last_of(layer, 0))
        program.send(layer, 6, serial)
        paint(program, program.shm, surface, (wide, high), MENU)
        program.look()
        return surface

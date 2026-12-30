#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""One window manager on a virtual screen, for the tests beside this file.

They need Linux with the `vkms` module loaded (a graphics card without a
monitor), root, and the built program as their first argument.
"""

import glob
import json
import os
import pathlib
import socket
import subprocess
import sys
import tempfile
import threading
import time
import unittest

import screen

HERE = pathlib.Path(__file__).parent
PROGRAM = os.path.abspath(sys.argv.pop(1)) if len(sys.argv) > 1 else ""
BLACK, WINDOW = (0, 0, 0), (0xF2, 0xEC, 0xE3)
ACCENT = (0x9C, 0xA2, 0xFF)


def virtual_card():
    """The card of `vkms`."""
    for path in glob.glob("/sys/class/drm/card*"):
        if "-" not in os.path.basename(path) and "vkms" in os.path.realpath(path):
            return "/dev/dri/" + os.path.basename(path)
    raise unittest.SkipTest("the vkms module is not loaded")


def colours(card, which=0, corner=0):
    """Every colour on the screen; none while it is off.

    Without a square of `corner` pixels at the top left: the pointer waits
    there, and a card may draw it into the picture.
    """
    try:
        width, _, pixels = screen.grab(card, which)
    except LookupError:
        return set()
    top = corner * width * 3
    rows = (pixels[at + corner * 3 : at + width * 3] for at in range(0, top, width * 3))
    seen = b"".join(rows) + pixels[top:]
    return {seen[at : at + 3] for at in range(0, len(seen), 3)}


class Trial(unittest.TestCase):
    """One window manager for each test."""

    # Whether it holds a real console, which another may take from it.
    console = "0"

    def setUp(self):
        """Start it on the virtual card."""
        self.card = virtual_card()
        self.folder = tempfile.TemporaryDirectory()
        self.addCleanup(self.folder.cleanup)
        self.env = dict(
            os.environ,
            XDG_RUNTIME_DIR=self.folder.name,
            XDG_STATE_HOME=self.folder.name,
            LIBSEAT_BACKEND="builtin",
            SEATD_VTBOUND=self.console,
            MAKINIRI_CARD=self.card,
        )
        self.manager = self.start(self.call())
        for _ in range(2):
            name, _, value = self.manager.stdout.readline().strip().partition("=")
            self.env[name] = value
        window = self.start([sys.executable, str(HERE / "window.py"), bytes(WINDOW).hex()])
        window.stdout.readline()
        self.sees(BLACK, WINDOW, ACCENT)

    def call(self):
        """How it is started."""
        return [PROGRAM]

    def start(self, command):
        """A program that ends with the test."""
        program = subprocess.Popen(
            command,
            env=self.env,
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            text=True,
        )
        self.addCleanup(program.communicate)
        self.addCleanup(program.kill)
        # A test that waits for a word which never comes fails; it does not hang.
        end = threading.Timer(60, program.kill)
        end.start()
        self.addCleanup(end.cancel)
        return program

    def sees(self, *wanted, corner=0):
        """The screen has these colours and no other, within two seconds."""
        for _ in range(20):
            seen = colours(self.card, corner=corner)
            if seen == {bytes(colour) for colour in wanted}:
                return
            time.sleep(0.1)
        self.fail(f"{len(seen)} colours, such as {sorted(seen)[:3]}, not {wanted}")

    def ask(self, request):
        """What the shell's socket answers."""
        with socket.socket(socket.AF_UNIX) as shell:
            shell.connect(self.env["NIRI_SOCKET"])
            shell.sendall(json.dumps(request).encode() + b"\n")
            return json.loads(shell.makefile().readline())

    def act(self, name, **words):
        """The answer to an action."""
        return self.ask({"Action": {name: words}})

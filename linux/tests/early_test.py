#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""A person opens the launcher with a key and types at once. The letters are
for the launcher, also when it needs a moment to come.

Run it as `session_test.py` is run. It takes about ten seconds.
"""

import pathlib
import struct
import time
import unittest

import trial
from keyboard import keyboard
from programs_test import Program, Programs

LETTERS = {20: "t", 18: "e", 30: "a"}
OVERLAY, ALL_EDGES, EXCLUSIVE = 3, 1 | 2 | 4 | 8, 1


class Slow(Program):
    """A program as Qt makes them. It asks one thing back when the keys come,
    and is deaf until it has the answer."""

    keys = answer = None

    def draw(self, sender, code, body):
        """Ask, and say so in what was heard when the answer is there."""
        super().draw(sender, code, body)
        if (sender, code) == (self.keys, 1):
            self.answer = self.new()
            self.send(1, 0, self.answer)

    def deaf(self):
        """The keys that came too early."""
        told = [event[:2] for event in self.heard]
        ready = told.index((self.answer, 0)) if (self.answer, 0) in told else len(told)
        return told[:ready].count((self.keys, 3))


class EarlyTests(Programs):
    """A window in use, and a launcher that comes when the test says so."""

    def call(self):
        """One key that opens something to type into, and one that does not."""
        config = pathlib.Path(self.folder.name) / "config.kdl"
        config.write_text(
            'binds { Mod+S repeat=false types-into=true { spawn "true"; }; Mod+D repeat=false { spawn "true"; }; }', encoding="utf-8"
        )
        return [trial.PROGRAM, "-c", str(config)]

    def setUp(self):
        """The window has the keys."""
        super().setUp()
        self.window, self.launcher = self.listener(), self.listener()
        self.window[0].open()
        self.window[0].look(0.5)
        plug = keyboard()
        self.press = plug.__enter__()
        self.addCleanup(plug.__exit__, None, None, None)

    def listener(self):
        """A program that hears keys, and what tells of them."""
        program = self.program(Slow)
        keys = program.new()
        program.send(program.seat, 1, keys)
        program.keys = keys
        return program, keys

    def heard(self, who, seconds=0.3):
        """The letters that went down there and came up again."""
        program, keys = who
        program.look(seconds)
        self.assertEqual(program.deaf(), 0, "it was not ready for them")
        said = [struct.unpack("<4I", body)[2:] for sender, code, body in program.heard if (sender, code) == (keys, 3)]
        program.heard = [event for event in program.heard if event[:2] != (keys, 3)]
        down = "".join(LETTERS.get(key, "") for key, state in said if state)
        self.assertEqual(down, "".join(LETTERS.get(key, "") for key, state in said if not state), "each came up again")
        return down

    def opens(self):
        """The launcher is there."""
        self.bar(self.launcher[0], OVERLAY, ALL_EDGES, 0, EXCLUSIVE)

    def test_letters_wait_for_the_launcher(self):
        """All of them, in their order, and none for the window below."""
        self.press("super+s")
        self.press("t")
        self.press("e")
        self.assertEqual(self.heard(self.window), "")
        self.opens()
        self.assertEqual((self.heard(self.launcher), self.heard(self.window)), ("te", ""))
        self.press("a")
        self.assertEqual((self.heard(self.launcher), self.heard(self.window)), ("a", ""))

    def test_nothing_is_lost_when_no_launcher_comes(self):
        """After a second the window gets them; from then on it hears at once."""
        self.press("super+s")
        self.press("t")
        time.sleep(1)
        self.assertEqual(self.heard(self.window), "t")
        self.press("e")
        self.assertEqual(self.heard(self.window), "e")

    def test_the_same_key_twice_waits_once(self):
        """Someone changed their mind: the second one is for later, too."""
        self.press("super+s")
        self.press("super+s")
        self.press("t")
        self.assertEqual(self.heard(self.window), "")
        self.opens()
        self.assertEqual(self.heard(self.launcher), "t")

    def test_other_keys_make_nobody_wait(self):
        """Nor does the one that closes a launcher which is open."""
        self.press("super+d")
        self.press("t")
        self.assertEqual(self.heard(self.window), "t")
        self.opens()
        self.heard(self.launcher)
        self.press("super+s")
        self.press("e")
        self.assertEqual(self.heard(self.launcher), "e")


if __name__ == "__main__":
    unittest.main()

#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""Super and a letter reaches an app as Control and that letter.

Run it as `session_test.py` is run. It takes about five seconds.
"""

import json
import os
import pathlib
import socket
import struct
import time
import unittest
from unittest import mock

import trial
from keyboard import keyboard
from programs_test import Program
from trial import Trial

SHIFT, CONTROL, LOGO = 1, 4, 64
LETTER_A, LETTER_C, LETTER_T = 30, 46, 20


class HandTests(Trial):
    """A program that writes down every key and what was held with it."""

    asks = "input { keyboard { super-for-apps; }; }"

    binds = 'binds { Mod+T { spawn "true"; }; Mod+M { minimize-window; }; Mod+1 { spawn "touch" "FOLDER/one"; }; }'

    def call(self):
        """With one key of our own, and with or without the setting."""
        config = pathlib.Path(self.folder.name) / "config.kdl"
        config.write_text(f"{self.asks}\n{self.binds.replace('FOLDER', self.folder.name)}\n", encoding="utf-8")
        return [trial.PROGRAM, "-c", str(config)]

    def asked(self, program, surface):
        """It asks for nothing."""

    def heard(self, *chords, app=None):
        """The key presses and releases a program hears, each with what is held."""
        with mock.patch.dict(os.environ, self.env):
            program = Program()
        self.addCleanup(program.socket.close)
        keys = program.new()
        program.send(program.seat, 1, keys)
        surface = program.open()
        if app:
            ((_, window),) = program.windows.values()
            program.send(window, 3, app)
            program.send(surface, 6)
        self.asked(program, surface)
        program.look(0.5)
        with keyboard() as press:
            program.look(0.5)
            program.heard.clear()
            for chord in chords:
                press(chord)
            program.look(0.5)
        held, said = 0, []
        for sender, code, body in program.heard:
            if (sender, code) == (keys, 4):
                held = struct.unpack("<5I", body)[1]
            elif (sender, code) == (keys, 3):
                _, _, key, down = struct.unpack("<4I", body)
                said.append((key, down, held))
        return [each for each in said if each[0] in (LETTER_A, LETTER_C, LETTER_T)], held

    def test_a_letter_comes_with_control(self):
        """And afterwards the program hears what is really held: nothing."""
        said, held = self.heard("super+a", "a")
        self.assertEqual(
            [(key, down, with_ & (SHIFT | CONTROL | LOGO)) for key, down, with_ in said],
            [(LETTER_A, 1, CONTROL), (LETTER_A, 0, CONTROL), (LETTER_A, 1, 0), (LETTER_A, 0, 0)],
        )
        self.assertEqual(held, 0)

    def test_shift_stays_with_a_shortcut(self):
        """Super, Shift and A is Control, Shift and A."""
        said, _ = self.heard("super+shift+a")
        self.assertEqual(said[0][2] & (SHIFT | CONTROL | LOGO), SHIFT | CONTROL)

    def test_a_terminal_and_another_computer_are_different(self):
        """Control and Shift in the first, and what was pressed in the second."""
        for app, wanted in (("kitty", SHIFT | CONTROL), ("org.gnome.Boxes", LOGO)):
            said, _ = self.heard("super+c", app=app)
            self.assertEqual(said[0][2] & (SHIFT | CONTROL | LOGO), wanted, app)

    def test_a_terminal_writes_no_signs_for_a_key_that_does_nothing(self):
        """Super, Alt and A is bound to nothing. Kitty wrote "[97;11u" for it. Another app may use it."""
        said, held = self.heard("super+alt+a", "a", app="kitty")
        self.assertEqual([(key, down) for key, down, _ in said], [(LETTER_A, 1), (LETTER_A, 0)])
        self.assertEqual((said[0][2], held), (0, 0))
        said, _ = self.heard("super+alt+a", app="org.gnome.TextEditor")
        self.assertEqual(said[0][2] & (CONTROL | LOGO), LOGO)

    def test_our_own_keys_reach_no_app(self):
        """Super and T is ours here."""
        said, _ = self.heard("super+t")
        self.assertEqual(said, [])


class SignTests(HandTests):
    """What the shell hears, to show it for a moment."""

    binds = (
        'binds { Mod+T hotkey-overlay-title="A test" { spawn "true"; }; Mod+Alt+Right { focus-column-right; }; Ctrl+Y { spawn "true"; }; }'
    )
    test_a_letter_comes_with_control = test_shift_stays_with_a_shortcut = None
    test_a_terminal_and_another_computer_are_different = test_our_own_keys_reach_no_app = None
    test_a_terminal_writes_no_signs_for_a_key_that_does_nothing = None

    def test_it_hears_of_shortcuts_and_not_of_typing(self):
        """Not of letters alone, nor of Control, which belongs to the app."""
        with socket.socket(socket.AF_UNIX) as shell:
            shell.connect(self.env["NIRI_SOCKET"])
            shell.sendall(b'"EventStream"\n')
            self.heard("a", "shift+a", "super+a", "ctrl+a", "ctrl+y", "super+t", "super+alt+right")
            shell.setblocking(False)
            lines = shell.recv(1 << 20).decode().splitlines()
        told = [json.loads(line).get("BeonuxShortcutUsed") for line in lines]
        self.assertEqual(
            [(t["keys"], t["title"]) for t in told if t],
            [("Super+A", None), ("Super+T", "A test"), ("Super+Alt+Right", None)],
        )


class EveryKeyTests(HandTests):
    """A program that asks for every key, as Settings does for a new shortcut."""

    test_a_letter_comes_with_control = test_shift_stays_with_a_shortcut = test_our_own_keys_reach_no_app = None
    test_a_terminal_and_another_computer_are_different = test_a_terminal_writes_no_signs_for_a_key_that_does_nothing = None

    def asked(self, program, surface):
        """It asks as soon as it has a window."""
        manager = program.bind("zwp_keyboard_shortcuts_inhibit_manager_v1")
        program.send(manager, 1, program.new(), surface, program.seat)

    def test_a_program_that_asks_hears_our_own_keys(self):
        """They do now, with what is held."""
        said, _ = self.heard("super+t")
        self.assertEqual([(key, with_ & (CONTROL | LOGO)) for key, _, with_ in said[:1]], [(LETTER_T, LOGO)])


class AsPressedTests(HandTests):
    """Without the setting an app hears what a person presses."""

    asks = ""
    test_a_letter_comes_with_control = test_shift_stays_with_a_shortcut = None
    test_a_terminal_and_another_computer_are_different = None
    test_a_terminal_writes_no_signs_for_a_key_that_does_nothing = None  # it does, and nobody asked for more

    def test_a_letter_comes_with_super(self):
        """It comes with Super."""
        said, _ = self.heard("super+a")
        self.assertEqual(said[0][2] & (CONTROL | LOGO), LOGO)

    def test_shift_and_super_stay_as_pressed(self):
        """With Super, too."""
        said, _ = self.heard("super+shift+a")
        self.assertEqual(said[0][2] & (SHIFT | CONTROL | LOGO), SHIFT | LOGO)

    def test_a_terminal_hears_the_same_as_every_app(self):
        """They are not, without the setting."""
        said, _ = self.heard("super+a", app="kitty")
        self.assertEqual(said[0][2] & (SHIFT | CONTROL | LOGO), LOGO)


class NumberTests(HandTests):
    """A French keyboard, where the first number needs Shift."""

    asks = 'input { keyboard { xkb { layout "fr"; }; }; }'
    test_a_letter_comes_with_control = test_shift_stays_with_a_shortcut = None
    test_a_terminal_and_another_computer_are_different = test_our_own_keys_reach_no_app = None
    test_a_terminal_writes_no_signs_for_a_key_that_does_nothing = None

    def test_a_number_is_known_by_its_place(self):
        """Super and the key of the 1, and one that puts the window away."""
        with keyboard() as press:
            time.sleep(0.5)
            press("super+1")
            press("super+semicolon")  # an M there
            time.sleep(0.3)
        self.assertTrue((pathlib.Path(self.folder.name) / "one").exists())
        (window,) = self.ask("Windows")["Ok"]["Windows"]
        self.assertFalse(window["is_focused"], "it waits in the dock")


if __name__ == "__main__":
    unittest.main()

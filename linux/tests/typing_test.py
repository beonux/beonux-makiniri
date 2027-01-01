#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""The keyboard on the screen types into the app in use, in the person's layout.

Run it as `session_test.py` is run. It takes about eight seconds.
"""

import contextlib
import json
import os
import pathlib
import socket
import struct
import sys
import threading
import time
import unittest
from unittest import mock

import screen
import trial
from keyboard import glass, keyboard
from programs_test import Program
from trial import HERE, Trial

SHIFT, CONTROL, THIRD = 1, 4, 128
LETTER_Q, NUMBER_7, NUMBER_1 = 16, 8, 2
CARET, LETTER_E, LETTER_X = 41, 18, 45


class TypingTests(Trial):
    """A glass, a keyboard that is drawn at the top, and an app."""

    def call(self):
        """With a German layout, and a Russian one beside it."""
        config = pathlib.Path(self.folder.name) / "config.kdl"
        layouts = 'input { keyboard { xkb { layout "de,ru"; options "grp:alt_shift_toggle"; }; }; }\n'
        config.write_text(layouts, encoding="utf-8")
        return [trial.PROGRAM, "-c", str(config)]

    def setUp(self):
        """The app is open and has the focus."""
        super().setUp()
        plug = glass()
        self.tap = plug.__enter__()
        self.addCleanup(plug.__exit__, None, None, None)
        self.drawn = self.start([sys.executable, str(HERE / "guest.py"), "keys"])
        self.drawn.stdout.readline()
        with mock.patch.dict(os.environ, self.env):
            self.app = Program()
        self.addCleanup(self.app.socket.close)
        self.keys = self.app.new()
        self.app.send(self.app.seat, 1, self.keys)
        self.app.open()
        self.app.look(0.5)

    def says(self, request):
        """The program that drew the keyboard asks."""
        print(json.dumps(request), file=self.drawn.stdin, flush=True)
        return json.loads(self.drawn.stdout.readline())

    def types(self, code, level=0, ctrl=False):
        """It asks for a key."""
        return self.says({"Action": {"TypeKey": {"code": code, "level": level, "ctrl": ctrl}}})

    def heard(self):
        """Each key that the app got, and what was held with it."""
        self.app.heard.clear()
        self.app.look(0.3)
        held, got = 0, []
        for sender, code, body in self.app.heard:
            if (sender, code) == (self.keys, 4):
                held = struct.unpack("<5I", body)[1]
            elif (sender, code) == (self.keys, 3):
                _, _, key, down = struct.unpack("<4I", body)
                got.append((key, held, bool(down)))
        return got, held

    def test_a_touched_key_types_its_sign(self):
        """Alone, with Shift, with AltGr and with Control; afterwards nothing is held."""
        for code, level, ctrl, held in (
            (LETTER_Q, 0, False, 0),
            (LETTER_Q, 1, False, SHIFT),
            (LETTER_Q, 2, False, THIRD),
            (NUMBER_7, 2, False, THIRD),
            (LETTER_Q, 0, True, CONTROL),
        ):
            self.tap(0.5, 0.02)
            self.assertEqual(self.types(code, level, ctrl), {"Ok": "Handled"})
            both = [(code, held, True), (code, held, False)]
            self.assertEqual(self.heard(), (both, 0), (code, level, ctrl))

    def test_nobody_types_without_a_finger(self):
        """Not the keyboard on its own, not another program, and not after a touch elsewhere."""
        self.assertIn("Err", self.types(LETTER_Q))
        holds = threading.Thread(target=self.tap, args=(0.5, 0.02), kwargs={"seconds": 1.6})
        holds.start()
        time.sleep(1.2)
        self.assertIn("Ok", self.types(LETTER_Q), "it goes on while the finger rests")
        self.assertIn("Err", self.ask({"Action": {"TypeKey": {"code": LETTER_Q}}}), "another program")
        holds.join()
        time.sleep(1.1)
        self.assertIn("Err", self.types(LETTER_Q), "long after the finger left")
        self.tap(0.5, 0.02)
        self.tap(0.75, 0.6)
        self.assertIn("Err", self.types(LETTER_Q), "the finger is in the window now")

    def test_a_launcher_does_not_cover_the_keyboard(self):
        """It opens later and takes the whole screen, but the keys stay in front, for the eye and for the finger."""
        over = self.start([sys.executable, str(HERE / "guest.py"), "cover"])
        self.assertEqual(over.stdout.readline(), "ready\n")
        time.sleep(0.3)
        width, height, pixels = screen.grab(self.card)
        seen = [pixels[3 * (y * width + width // 2) :][:3].hex() for y in (height // 50, height // 2)]
        self.assertEqual(seen, ["5a2d82", "2d825a"])
        self.tap(0.5, 0.02)
        self.assertEqual(self.types(LETTER_Q), {"Ok": "Handled"})

    def test_the_keys_say_what_the_layout_has(self):
        """And the next layout is there after it is asked for."""
        told = self.says("BeonuxKeys")["Ok"]["BeonuxKeys"]
        signs = {key["code"]: key["says"] for key in told["keys"]}
        self.assertEqual((told["layout"], told["layouts"]), ("German", 2))
        self.assertEqual(signs[LETTER_Q][:3], ["q", "Q", "@"])
        self.assertEqual(signs[NUMBER_1][:2], ["1", "!"])
        self.assertEqual(signs[41][0], "^")
        waits = {key["code"]: key["waits"] for key in told["keys"]}
        self.assertEqual((waits[41][0], waits[LETTER_Q]), (True, [False] * 4), "an accent waits for its letter")
        self.says({"Action": {"SwitchLayout": {"layout": "Next"}}})
        told = self.says("BeonuxKeys")["Ok"]["BeonuxKeys"]
        self.assertEqual((told["layout"], told["keys"][13]["says"][:2]), ("Russian", ["й", "Й"]))

    def test_the_shell_hears_when_a_person_uses_the_glass(self):
        """Then it offers the keyboard, and takes it back at the first key."""
        with keyboard() as press, socket.socket(socket.AF_UNIX) as shell:
            shell.connect(self.env["NIRI_SOCKET"])
            shell.sendall(b'"EventStream"\n')
            time.sleep(0.2)
            self.tap(0.75, 0.6)
            press("a")
            time.sleep(0.3)
            shell.setblocking(False)
            lines = [json.loads(line) for line in shell.recv(1 << 20).decode().splitlines()]
        said = [line["BeonuxTouchUsed"]["output"] for line in lines if "BeonuxTouchUsed" in line]
        (name,) = self.ask("Outputs")["Ok"]["Outputs"]
        self.assertEqual(said, [None, name, None])

    def wishes(self):
        """What the shell heard since it was last asked: whether text is wanted."""
        shell = socket.socket(socket.AF_UNIX)
        self.addCleanup(shell.close)
        shell.connect(self.env["NIRI_SOCKET"])
        shell.sendall(b'"EventStream"\n')
        time.sleep(0.2)
        shell.recv(1 << 20)
        shell.settimeout(0.3)

        def told():
            heard = b""
            with contextlib.suppress(TimeoutError):
                while True:
                    heard += shell.recv(1 << 20)
            lines = map(json.loads, heard.decode().splitlines())
            return [line["BeonuxTextWanted"]["wanted"] for line in lines if "BeonuxTextWanted" in line]

        return told

    def test_a_touch_into_a_terminal_asks_again(self):
        """It said once that it wants text; the person closed the keyboard since."""
        told = self.wishes()
        self.tap(0.75, 0.6)
        self.assertEqual(told(), [], "another app says it itself")
        ((_, top),) = self.app.windows.values()
        self.app.send(top, 3, "kitty")
        self.app.look(0.2)
        self.tap(0.75, 0.6)
        self.assertEqual(told(), [True])
        self.tap(0.75, 0.6, to=(0.75, 0.8))
        self.assertEqual(told(), [], "a finger that scrolls does not write")
        self.tap(0.5, 0.05)
        self.assertNotIn(True, told(), "nor one on the keyboard itself")

    def _written_text(self, field):
        """The text that the field got, and what waits in it."""
        self.app.look(0.2)
        said = [
            (code, body[4 : 4 + struct.unpack("<I", body[:4])[0] - 1].decode())
            for sender, code, body in self.app.heard
            if sender == field and code in (2, 3) and body[:4] != bytes(4)
        ]
        return [text for code, text in said if code == 3], [text for code, text in said if code == 2]

    def _heard_key_codes(self):
        """Key codes delivered to `self.keys` since the last clear."""
        return [struct.unpack("<4I", body)[2] for sender, code, body in self.app.heard if (sender, code) == (self.keys, 3)]

    def test_an_accent_and_a_letter_write_one_sign(self):
        """GTK drops the first of the two keys, and waits for the window manager to write (^ and e gave e on image 235)."""
        manager = self.app.bind("zwp_text_input_manager_v3")
        field = self.app.new()
        self.app.send(manager, 1, field, self.app.seat)
        self.app.look(0.2)
        self.assertIsNotNone(self.app.last_of(field, 0), "the app hears that somebody writes")
        with keyboard() as press:
            press("grave")
            press("e")
            self.assertEqual([key for key, *_ in self.heard()[0]], [CARET, CARET, LETTER_E, LETTER_E], "no field: the app gets both")
            self.app.send(field, 1)
            self.app.send(field, 7)
            self.app.look(0.2)
            for keys, text, waits, passed in (
                (("grave", "e"), ["ê"], ["^"], []),
                (("grave", "x"), ["^"], ["^"], [LETTER_X, LETTER_X]),
                (("grave", "esc", "e"), [], ["^"], [LETTER_E, LETTER_E]),
                (("e",), [], [], [LETTER_E, LETTER_E]),
            ):
                self.app.heard.clear()
                for key in keys:
                    press(key)
                self.assertEqual(self._written_text(field), (text, waits), keys)
                self.assertEqual(self._heard_key_codes(), passed, keys)
            self.tap(0.5, 0.02)
            self.app.heard.clear()
            self.assertEqual([self.types(CARET), self.types(LETTER_E)], [{"Ok": "Handled"}] * 2)
            self.assertEqual(self._written_text(field), (["ê"], ["^"]), "on the screen as well")

    def test_a_tap_beside_the_field_does_not_open_the_keyboard(self):
        """On image 235 a tap on a row of System Settings opened it, as the search field was in use."""
        manager = self.app.bind("zwp_text_input_manager_v3")
        field = self.app.new()
        self.app.send(manager, 1, field, self.app.seat)

        def caret(top, high):
            """The field says where its next letter goes."""
            self.app.send(field, 6, 0, top, 2, high)
            self.app.send(field, 7)
            self.app.look(0.1)

        told = self.wishes()
        self.app.look(0.2)
        self.app.send(field, 1)
        self.app.send(field, 5, 0, 0)
        caret(-900, 20)
        time.sleep(1.1)
        self.tap(0.75, 0.6)
        self.assertEqual(told(), [], "a row far below the search field")
        caret(-900, 20)
        self.assertEqual(told(), [], "the field says the same again")
        caret(-800, 20)
        self.assertEqual(told(), [True], "the tap moved the caret, so it was in the text")
        time.sleep(1.1)
        self.tap(0.75, 0.6)
        self.assertEqual(told(), [])
        caret(0, 5000)
        told()
        time.sleep(1.1)
        self.tap(0.75, 0.6)
        self.assertEqual(told(), [True], "on the line of the caret")

    def test_our_terminal_asks_for_the_keyboard_by_itself(self):
        """A tap on what it wrote before chose that block, moved the caret and covered half of the screen with keys."""
        ((_, top),) = self.app.windows.values()
        self.app.send(top, 3, "org.beonux.Terminal")
        manager = self.app.bind("zwp_text_input_manager_v3")
        field = self.app.new()
        self.app.send(manager, 1, field, self.app.seat)
        self.app.look(0.2)

        def says(down, *first):
            """The place of the caret, after the requests before it."""
            for request in first:
                self.app.send(field, *request)
            self.app.send(field, 6, 0, down, 2, 20)
            self.app.send(field, 7)
            self.app.look(0.1)

        says(-900, (1,), (5, 0, 0))
        told = self.wishes()
        time.sleep(1.1)
        self.tap(0.75, 0.6)
        says(-800)
        self.tap(0.75, 0.6)
        self.assertEqual(told(), [], "the caret moved, before a tap and after one")
        says(-800, (1,))
        self.assertEqual(told(), [True], "it says again that it is in use")
        time.sleep(1.1)
        says(-800, (1,))
        self.assertEqual(told(), [], "without a finger nothing opens")

    def test_a_field_for_text_opens_the_keyboard(self):
        """When a finger is in it. Nothing is asked of apps before, nor after a real key."""
        manager = self.app.bind("zwp_text_input_manager_v3")
        field = self.app.new()
        self.app.send(manager, 1, field, self.app.seat)

        def use(on, kind=True):
            self.app.send(field, 1 if on else 2)
            if on and kind:
                self.app.send(field, 5, 0, 0)  # what is written there: anything
            self.app.send(field, 7)
            self.app.look(0.2)

        told = self.wishes()
        with keyboard() as press:
            self.app.heard.clear()
            use(True)
            self.assertEqual(told(), [], "no finger yet")
            self.tap(0.75, 0.6)
            self.assertEqual(told(), [True], "a finger in the window with that field")
            self.tap(0.75, 0.6)
            self.assertEqual(told(), [True], "the person had closed the keyboard, and the app says nothing new")
            use(False)
            self.tap(0.75, 0.6)
            self.assertEqual(told(), [False], "no field any more")
            use(True, kind=False)
            self.tap(0.75, 0.6)
            self.assertNotIn(True, told(), "a window of Qt has the keyboard, and no field")
            self.app.send(field, 5, 0, 0)
            self.app.send(field, 7)
            self.assertIn(True, told(), "now the person is in a field of that window")
            use(False)
            self.assertEqual(told(), [False])
            time.sleep(1.1)
            use(True)
            self.assertEqual(told(), [], "nobody touched it")
            self.tap(0.75, 0.6)
            use(True)
            press("a")
            self.app.look(0.2)
            self.assertEqual(told(), [True, False], "once, however often the app says it, and a real key ends it")
            self.tap(0.75, 0.6)
            use(True)
            self.assertEqual(told(), [True], "a finger again, and the same field")
            use(False)
            told()
            self.tap(0.5, 0.05)
            use(True)
            self.assertEqual(told(), [True], "a key of the keyboard went to the next field")
            use(False)
            told()
            self.drawn.kill()
            self.drawn.wait()
            bar = self.start([sys.executable, str(HERE / "guest.py"), "presses"])
            self.assertEqual(bar.stdout.readline(), "ready\n")
            self.tap(0.5, 0.02)
            use(True)
            self.assertEqual(told(), [], "the finger was on the bar, and the window only came back")


if __name__ == "__main__":
    unittest.main()

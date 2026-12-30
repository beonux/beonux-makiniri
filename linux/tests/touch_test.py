#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""Fingers on a touch screen: on a window, on a turned screen, at the edge.

Run it as `session_test.py` is run. It takes about ten seconds.
"""

import json
import signal
import socket
import sys
import threading
import time
import unittest

from keyboard import glass
from trial import HERE, Trial


class TouchTests(Trial):
    """A window that says what it feels, beside a plain one."""

    def setUp(self):
        """Plug the glass in first: programs ask for it when they start."""
        super().setUp()
        screen = glass()
        self.tap = screen.__enter__()
        self.addCleanup(screen.__exit__, None, None, None)
        self.guest = self.start([sys.executable, str(HERE / "guest.py"), "touch"])
        for _ in range(30):
            if len(self.ask("Windows")["Ok"]["Windows"]) == 2:
                break
            time.sleep(0.1)
        time.sleep(0.5)

    def size(self):
        """Of the picture, as a person sees it."""
        (screen,) = self.ask("Outputs")["Ok"]["Outputs"].values()
        return screen["logical"]["width"], screen["logical"]["height"]

    def used(self):
        """The window in use."""
        return self.ask("FocusedWindow")["Ok"]["FocusedWindow"]["id"]

    def felt(self, count):
        """The next words of the window."""
        return [self.guest.stdout.readline().split() for _ in range(count)]

    def test_a_finger_uses_a_window(self):
        """It gets the focus, and hears where the finger is."""
        self.act("FocusColumnLeft")
        self.assertEqual(self.used(), 1)
        self.tap(0.75, 0.5, to=(0.8, 0.5))
        down, move, up = self.felt(3)
        self.assertEqual(self.used(), 2)
        self.assertEqual((down[0], move[0], up), ("down", "move", ["up"]))
        self.assertAlmostEqual(int(move[1]) - int(down[1]), 0.05 * self.size()[0], delta=2)
        self.assertEqual(move[2], down[2])

    def test_a_finger_that_rests_on_the_bar_asks_for_its_menu(self):
        """As the right button does, when it leaves without having moved. A short one is a click."""
        bar = self.start([sys.executable, str(HERE / "guest.py"), "presses"])
        self.assertEqual(bar.stdout.readline(), "ready\n")
        right = ["down", "cancel", "button 0x111 1", "button 0x111 0"]
        for seconds, to, wanted in ((0.05, None, ["down", "up"]), (0.4, None, right), (0.4, (0.6, 0.02), ["down", "up"])):
            self.tap(0.5, 0.02, seconds=seconds, to=to)
            self.assertEqual([bar.stdout.readline().strip() for _ in wanted], wanted, (seconds, to))

    def test_a_tap_stays_a_tap_on_a_busy_computer(self):
        """The window manager comes to its end late: what counts is how long the finger was there."""
        bar = self.start([sys.executable, str(HERE / "guest.py"), "presses"])
        self.assertEqual(bar.stdout.readline(), "ready\n")
        finger = threading.Thread(target=self.tap, args=(0.5, 0.02, 0.1))
        finger.start()
        time.sleep(0.1)
        self.manager.send_signal(signal.SIGSTOP)
        time.sleep(0.8)
        self.manager.send_signal(signal.SIGCONT)
        finger.join()
        self.assertEqual([bar.stdout.readline().strip() for _ in range(2)], ["down", "up"])

    def test_three_fingers_go_along_the_strip(self):
        """From the window that was in use, not from the one under the first finger."""
        self.act("FocusColumnRight")
        self.assertEqual(self.used(), 2)
        self.tap.hand(3, right=0.1)
        self.assertEqual(self.used(), 1)
        self.tap.hand(3, right=-0.1)
        self.assertEqual(self.used(), 2)
        self.tap.hand(2, right=-0.1)
        self.assertEqual(self.used(), 1, "two fingers are the program's, and use the window under them")

    def test_a_window_hears_that_its_fingers_no_longer_count(self):
        """When the third one comes. A later finger is a new one."""
        self.act("FocusColumnRight")
        self.tap.hand(3, start=0.7)
        self.tap(0.75, 0.5)
        words = []
        while "up" not in words:
            words += [word for word, *_ in self.felt(1) if word != "move"]
        self.assertEqual(words, ["down", "down", "cancel", "down", "up"])

    def test_four_fingers_on_the_screen_show_all_windows(self):
        """Up opens the overview, down leaves it."""
        for way, wanted in ((-0.2, True), (0.2, False)):
            self.tap.hand(4, down=way)
            self.assertEqual(self.ask("OverviewState")["Ok"]["OverviewState"]["is_open"], wanted)

    def test_four_fingers_on_the_screen_go_down_to_the_desktop(self):
        """One step for a short way. A long one goes from all windows to the desktop at once."""
        for way, wanted in ((0.12, False), (-0.12, False), (-0.12, True), (0.3, False), (-0.12, False)):
            self.tap.hand(4, down=way)
            self.assertEqual(self.ask("OverviewState")["Ok"]["OverviewState"]["is_open"], wanted)

    def test_the_glass_does_not_turn_with_the_picture(self):
        """On a screen on its side, each corner of the glass is another one."""
        (name,) = self.ask("Outputs")["Ok"]["Outputs"]
        places = {"Normal": lambda x, y: (x, y), "90": lambda x, y: (1 - y, x), "270": lambda x, y: (y, 1 - x)}
        for turn, seen in places.items():
            self.act_on(name, turn)
            self.act("FullscreenWindow", id=2)
            time.sleep(0.6)
            wide, high = self.size()
            self.tap(0.2, 0.4)
            down, _ = self.felt(2)
            right, below = seen(0.2, 0.4)
            self.assertAlmostEqual(int(down[1]), right * wide, delta=2, msg=turn)
            self.assertAlmostEqual(int(down[2]), below * high, delta=2, msg=turn)
            self.act("FullscreenWindow", id=2)

    def act_on(self, name, turn):
        """Turn a screen."""
        said = self.ask({"Output": {"output": name, "action": {"Transform": {"transform": turn}}}})
        self.assertIn("Ok", said)

    def test_a_finger_that_rests_at_the_edge_shows_the_pill(self):
        """And one that touches the middle hides it."""
        heard = []
        shell = socket.socket(socket.AF_UNIX)
        self.addCleanup(shell.close)
        shell.connect(self.env["NIRI_SOCKET"])
        shell.sendall(b'"EventStream"\n')
        lines = shell.makefile()

        def listen():
            """Keep every pill that is told."""
            for line in lines:
                if "BeonuxPillChanged" in line:
                    heard.append(json.loads(line)["BeonuxPillChanged"]["pill"])

        threading.Thread(target=listen, daemon=True).start()
        # Beside the handle, which opens it at once, and still on the middle third of the edge.
        self.tap(0.33, 0.04)
        time.sleep(0.5)
        self.assertEqual(heard, [None], "a tap")
        self.tap(0.33, 0.04, seconds=0.25)
        time.sleep(0.3)
        self.assertEqual(heard[-1]["window"], 1)
        self.tap(0.25, 0.5)
        time.sleep(0.3)
        self.assertIsNone(heard[-1])


if __name__ == "__main__":
    unittest.main()

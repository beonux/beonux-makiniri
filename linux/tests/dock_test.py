#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""A dock hears of every open window, and brings one back that was put away.

Run it as `lock_test.py` is run. It takes about ten seconds.
"""

import os
import struct
import sys
import time
import unittest
from unittest import mock

from keyboard import keyboard, pointer
from locker import Wayland
from trial import HERE, Trial

AWAY, BACK, USE, CLOSE, FULL, SMALL = 2, 3, 4, 5, 8, 9
MINIMIZED, ACTIVATED, FULLSCREEN = 1, 2, 3


class Dock(Wayland):
    """What a dock knows: for each window its title, its program and more."""

    def __init__(self):
        super().__init__()
        self.windows, self.closed = {}, []
        self.find()
        self.seat, self.output = self.bind("wl_seat"), self.bind("wl_output")
        self.manager = self.bind("zwlr_foreign_toplevel_manager_v1", 3)

    def look(self):
        """Read all that was said until now."""
        time.sleep(0.3)
        done = self.new()
        self.send(1, 0, done)
        while True:
            sender, code, body = self.next()
            if sender == done:
                return [self.windows[key] for key in sorted(self.windows)]
            if (sender, code) == (self.manager, 0):
                self.windows[struct.unpack("<I", body)[0]] = {"states": [], "screens": 0, "app": ""}
            elif sender in self.windows:
                self.heard(sender, code, body)

    def heard(self, sender, code, body):
        """One thing about one window."""
        window = self.windows[sender]
        if code in (0, 1):
            window[["title", "app"][code]] = body[4:].rstrip(b"\0").decode()
        elif code in (2, 3):
            window["screens"] += 1 if code == 2 else -1
        elif code == 4:
            window["states"] = sorted(struct.unpack(f"<{len(body) // 4 - 1}I", body[4:]))
        elif code == 6:
            self.closed.append(self.windows.pop(sender))

    def ask(self, place, code, *words):
        """Something of the window at this place."""
        self.send(sorted(self.windows)[place], code, *words)
        return self.look()


class DockTests(Trial):
    """Two windows and a dock."""

    def setUp(self):
        """Open the second window, then the dock."""
        super().setUp()
        self.other = self.start([sys.executable, str(HERE / "window.py"), "1e6b52"])
        self.other.stdout.readline()
        with mock.patch.dict(os.environ, self.env):
            self.dock = Dock()
        self.addCleanup(self.dock.socket.close)
        self.dock.look()

    def states(self, windows=None):
        """The states of each window."""
        return [w["states"] for w in windows or self.dock.look()]

    def test_a_window_put_away_comes_back(self):
        """However it went away, and by the button that a dock has."""
        self.assertEqual(self.states(), [[], [ACTIVATED]])
        for name in ("yield", "archive"):
            role = "editor" if name == "archive" else "reference"
            self.act("SetStatus", id=2, status="idle", role=role)
            self.assertEqual(self.act("WindowAction", id=2, action=name), {"Ok": "Handled"})
            seen = self.dock.look()
            self.assertEqual((self.states(seen)[1], seen[1]["screens"]), ([MINIMIZED], 0), name)
            seen = self.dock.ask(1, USE, self.dock.seat)
            self.assertEqual((self.states(seen)[1], seen[1]["screens"]), ([ACTIVATED], 1), name)
        self.act("ClusterAction", id=2, action="park")
        self.assertIn(MINIMIZED, self.states()[1])
        self.assertEqual(self.states(self.dock.ask(1, BACK))[1], [ACTIVATED])

    def test_a_dock_closes_and_fills(self):
        """And hears when a window is gone."""
        self.assertIn(FULLSCREEN, self.states(self.dock.ask(0, FULL, 0))[0])
        self.assertNotIn(FULLSCREEN, self.states(self.dock.ask(0, SMALL))[0])
        self.assertEqual(self.states(self.dock.ask(0, AWAY))[0], [MINIMIZED])
        self.assertEqual(len(self.dock.ask(1, CLOSE)), 1)
        self.assertEqual(len(self.dock.closed), 1)
        self.assertEqual(self.other.wait(timeout=2), 0)

    def test_a_locked_screen_hears_no_dock(self):
        """Nothing behind the lock changes."""
        lock = self.start([sys.executable, str(HERE / "locker.py"), "203040"])
        self.assertEqual(lock.stdout.readline(), "locked\n")
        self.assertNotIn(MINIMIZED, self.states(self.dock.ask(1, AWAY))[1])

    def test_a_dialog_has_the_size_it_chose(self):
        """And lies over the middle of its window."""
        self.start([sys.executable, str(HERE / "guest.py"), "dialog"])
        time.sleep(0.6)
        windows = {w["id"]: w["layout"] for w in self.ask("Windows")["Ok"]["Windows"]}
        self.assertEqual(windows[4]["window_size"], [300, 200])

    def test_a_dialog_that_says_its_size_late_floats(self):
        """GTK says it with the first picture. It stood in a column of its own and pushed the others away."""

        def layouts():
            return {w["id"]: w["layout"] for w in self.ask("Windows")["Ok"]["Windows"]}

        before = layouts()
        self.start([sys.executable, str(HERE / "guest.py"), "late"])
        time.sleep(0.8)
        after = layouts()
        self.assertEqual(after[max(after)]["window_size"], [420, 220])
        self.assertTrue(self.ask("Windows")["Ok"]["Windows"][-1]["is_floating"])
        self.assertEqual({key: after[key] for key in before}, before)

    def test_a_window_of_one_size_may_change_it(self):
        """As the question for a password does when it has more to say."""
        guest = self.start([sys.executable, str(HERE / "guest.py"), "fixed"])
        self.assertEqual(guest.stdout.readline(), "ready\n")

        def layout():
            return self.ask("Windows")["Ok"]["Windows"][-1]["layout"]

        before = layout()
        self.assertEqual(before["window_size"], [420, 220])
        guest.stdin.write("\n")
        guest.stdin.flush()
        time.sleep(0.6)
        after = layout()
        self.assertEqual(after["window_size"], [420, 260])

    def test_the_first_letter_after_a_menu_is_not_lost(self):
        """It goes to the window that opened then, not to the one below: it
        may be the first letter of a password."""
        guest = self.start([sys.executable, str(HERE / "guest.py"), "choice"])
        time.sleep(0.5)
        with keyboard() as press, pointer() as click:
            for word in ("open", "closed"):
                click(0.75, 0.5)
                while guest.stdout.readline() != f"{word}\n":
                    pass
            time.sleep(0.6)
            for letter in "aa":
                press(letter)
            time.sleep(0.3)
        guest.kill()
        keys = [line for line in guest.stdout.read().splitlines() if line.startswith("key")]
        self.assertEqual(keys, ["key 30 in 2", "key 30 in 2"])

    def test_the_first_move_after_a_menu_counts(self):
        """The program below is told the new place, not the one before."""
        menu = self.start([sys.executable, str(HERE / "guest.py"), "menu"])
        time.sleep(0.5)
        said = []

        def until(word):
            while not said or said[-1] != word:
                said.append(menu.stdout.readline().strip())
            time.sleep(0.3)

        def last(lines):
            places = [line.split()[1:] for line in lines if line.startswith("move")]
            return [int(word) for word in places[-1]]

        (screen,) = self.ask("Outputs")["Ok"]["Outputs"].values()
        with pointer() as go:
            go(0.75, 0.5)
            until("open")
            first = last(said)
            go(0.75, 0.5)
            until("closed")
            go(0.76, 0.52, press=False)
            time.sleep(0.3)
        menu.kill()
        x, y = last(menu.stdout.read().splitlines())
        self.assertAlmostEqual(x - first[0], 0.01 * screen["logical"]["width"], delta=2)
        self.assertAlmostEqual(y - first[1], 0.02 * screen["logical"]["height"], delta=2)


if __name__ == "__main__":
    unittest.main()

#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""The keys that go along a row and on to the next screen, each with its own row.

Run it as `screens_test.py` is run, with the keys of the image. It takes
about a minute.
"""

import json
import pathlib
import socket
import sys
import time
import unittest

import screen
import screens_test
import trial
from keyboard import keyboard
from trial import HERE

KEYS = """
layout { row-across-screens false; }
binds {
    Mod+Alt+Left { focus-column-or-monitor-left; }
    Mod+Alt+Right { focus-column-or-monitor-right; }
    Mod+Alt+Ctrl+Left { move-column-left-or-to-monitor-left; }
    Mod+Alt+Ctrl+Right { move-column-right-or-to-monitor-right; }
    Mod+Alt+Page_Up { focus-workspace-up; }
    Mod+Alt+Page_Down { focus-workspace-down; }
}
"""
GO, TAKE = "super+alt+", "super+ctrl+alt+"


class Rows(screens_test.Screens):
    """Two screens, a keyboard, and what a test asks of the windows."""

    def setUp(self):
        """Plug the keyboard in."""
        super().setUp()
        press = keyboard()
        self.press = press.__enter__()
        self.addCleanup(press.__exit__, None, None, None)
        time.sleep(0.5)
        self.names = [name for _, name in self.places()]

    def windows(self):
        """All windows, the oldest first."""
        return sorted(self.ask("Windows")["Ok"]["Windows"], key=lambda w: w["id"])

    def opened(self, colour):
        """Open a window; its number."""
        window = self.start([sys.executable, str(HERE / "window.py"), f"{colour:06x}"])
        window.stdout.readline()
        return self.windows()[-1]["id"]

    def focus(self):
        """The window in use; none on an empty workspace."""
        window = self.ask("FocusedWindow")["Ok"]["FocusedWindow"]
        return window and window["id"]

    def walk(self, keys, count):
        """Press this so many times; the window in use after each."""
        seen = []
        for _ in range(count):
            self.press(keys)
            time.sleep(0.1)
            seen.append(self.focus())
        return seen

    def picture(self, which):
        """What a screen shows, when nothing moves on it any more."""
        before = None
        for _ in range(30):
            now = screen.grab(self.card, which)
            if now == before:
                return now
            before = now
            time.sleep(0.1)
        return self.fail("the screen does not hold still")


class CrossingTests(Rows):
    """Two windows on the first screen and two on the second."""

    def setUp(self):
        """Open the windows; `row` has them from the left to the right."""
        super().setUp()
        self.row = [w["id"] for w in self.windows()]
        for name, count in zip(self.names, (1, 2)):
            self.act("FocusMonitor", output=name)
            self.row += [self.opened(0x1E6B52) for _ in range(count)]

    def call(self):
        """With the keys of the image."""
        config = pathlib.Path(self.folder.name) / "config.kdl"
        config.write_text(KEYS, encoding="utf-8")
        return [trial.PROGRAM, "-c", str(config)]

    def there_and_back(self):
        """From one end of both rows to the other: every window in its turn, and none beyond the ends."""
        self.act("FocusWindow", id=self.row[0])
        self.assertEqual(self.walk(GO + "right", 5), self.row[1:] + self.row[-1:] * 2)
        self.assertEqual(self.walk(GO + "left", 5), self.row[-2::-1] + self.row[:1] * 2)

    def sizes(self):
        """The width and height of every window."""
        return {w["id"]: w["layout"]["window_size"] for w in self.windows()}

    def test_the_focus_goes_on_to_the_nearest_window_of_the_next_screen(self):
        """And not to the one that was in use there last."""
        self.act("FocusWindow", id=self.row[3])
        self.there_and_back()

    def test_each_screen_keeps_its_own_row(self):
        """What moves along one leaves the other as it is, to the pixel, and no window changes its size."""
        sizes = self.sizes()
        for here, other, ends in ((0, 1, self.row[:2]), (1, 0, self.row[2:])):
            self.act("FocusWindow", id=ends[0])
            still, mine = self.picture(other), self.picture(here)
            self.assertEqual(self.walk(GO + "right", 1), ends[1:])
            self.assertNotEqual(self.picture(here), mine)
            self.assertEqual(self.picture(other), still)
        self.there_and_back()
        self.assertEqual(self.sizes(), sizes)

    def test_a_window_beyond_the_edge_casts_no_shadow_on_the_other_screen(self):
        """What waits there belongs to the first screen, and so does its shadow."""
        config = pathlib.Path(self.folder.name) / "config.kdl"
        for _ in range(2):
            self.act("FocusMonitor", output=self.names[0])
            self.opened(0x336699)
        self.act("FocusWindow", id=self.row[0])
        plain = self.picture(1)
        config.write_text(KEYS + "layout { shadow { on; }; }\n", encoding="utf-8")
        self.act("LoadConfigFile")
        self.act("FocusWindow", id=self.row[0])
        time.sleep(0.4)
        first = self.picture(1)
        self.assertNotEqual(first, plain, "its own windows have shadows now")
        # The row of the first screen moves on: what waited comes in, and nothing changes here.
        self.act("FocusWindow", id=self.windows()[-1]["id"])
        time.sleep(0.4)
        self.assertEqual(self.picture(1), first)

    def test_the_shell_hears_of_the_key_after_its_work(self):
        """It shows the shortcut on the screen in use, which is the new one by then."""
        self.act("FocusWindow", id=self.row[1])
        with socket.socket(socket.AF_UNIX) as shell:
            shell.connect(self.env["NIRI_SOCKET"])
            shell.sendall(b'"EventStream"\n')
            time.sleep(0.3)
            shell.recv(1 << 20)
            self.press(GO + "right")
            time.sleep(0.3)
            news = [next(iter(json.loads(line))) for line in shell.recv(1 << 20).splitlines()]
        self.assertIn("WorkspacesChanged", news)
        self.assertEqual(news[-1], "BeonuxShortcutUsed")

    def test_nothing_happens_at_the_end_of_the_only_screen(self):
        """The window stays in use and nothing moves."""
        screens_test.write("connectors/1/status", "2")
        self.waits(lambda: len(self.places()) == 1)
        self.act("FocusWindow", id=self.row[0])
        for way, end in (("left", 0), ("right", 1)):
            last = self.walk(GO + way, 2)[-1]
            self.assertEqual(last, self.row[end])
            still = self.picture(0)
            self.assertEqual(self.walk(GO + way, 3), [last] * 3)
            self.assertEqual(self.walk(TAKE + way, 3), [last] * 3)
            self.assertEqual(self.picture(0), still)

    def test_it_follows_the_order_the_size_and_the_scale_of_the_screens(self):
        """The other way round, with the second one smaller and drawn larger."""
        first, second = self.names
        modes = self.ask("Outputs")["Ok"]["Outputs"][second]["modes"]
        small = min(modes, key=lambda m: m["width"])
        wish = {k: small[k] for k in ("width", "height")} | {"refresh": None}
        self.ask({"Output": {"output": second, "action": {"Mode": {"mode": {"Specific": wish}}}}})
        self.ask({"Output": {"output": second, "action": {"Scale": {"scale": {"Specific": 1.5}}}}})
        self.waits(lambda: self.ask("Outputs")["Ok"]["Outputs"][second]["logical"]["scale"] == 1.5)
        self.there_and_back()
        wide = self.ask("Outputs")["Ok"]["Outputs"][second]["logical"]["width"]
        for name, x in ((second, 0), (first, wide)):
            place = {"Position": {"position": {"Specific": {"x": x, "y": 0}}}}
            self.ask({"Output": {"output": name, "action": place}})
        self.waits(lambda: [name for _, name in self.places()] == [second, first])
        self.row = self.row[2:] + self.row[:2]
        self.there_and_back()

    def test_it_works_after_the_cable_was_out(self):
        """The windows of the other screen are a workspace of the one that is left, and go home with it."""
        homes = self.homes()
        for n in screens_test.PAIRS:
            screens_test.write(f"connectors/{n}/status", "2")
            self.waits(lambda: len(self.places()) == 1)
            self.walk(GO + "pageup", 2)
            reached = []
            for _ in range(2):
                self.walk(GO + "left", 2)
                reached += [self.focus(), *self.walk(GO + "right", 1)]
                self.walk(GO + "pagedown", 1)
            self.assertCountEqual(reached, self.row)
            self.act("FocusWindow", id=self.row[2 - 2 * n])
            screens_test.write(f"connectors/{n}/status", "1")
            self.waits(lambda: len(self.places()) == 2)
            self.waits(lambda: self.homes() == homes)
            self.there_and_back()

    def test_control_takes_the_window_along(self):
        """Within its row first, then on to the next screen, and back."""
        window = self.row[0]
        self.act("FocusWindow", id=window)
        homes = []
        for way in ("right",) * 2 + ("left",) * 2:
            self.assertEqual(self.walk(TAKE + way, 1), [window])
            homes.append(self.names.index(self.homes()[window]))
        self.assertEqual(homes, [0, 1, 0, 0])
        self.there_and_back()


if __name__ == "__main__":
    unittest.main()

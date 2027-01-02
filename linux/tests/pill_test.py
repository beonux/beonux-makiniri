#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""When the shell is told to show the pill of a window, and when not.

Run it as `session_test.py` is run. It takes about ten seconds.
"""

import json
import pathlib
import socket
import sys
import threading
import time
import unittest

import screen
from keyboard import EV_KEY, EV_SYN, glass, keyboard, plugged, pointer
from trial import HANDLE, HERE, PROGRAM, Trial, colours


class PillTests(Trial):
    """One window, a keyboard, and a shell that listens."""

    def setUp(self):
        """Listen from the start."""
        super().setUp()
        self.heard = []
        shell = socket.socket(socket.AF_UNIX)
        self.addCleanup(shell.close)
        shell.connect(self.env["NIRI_SOCKET"])
        shell.sendall(b'"EventStream"\n')
        threading.Thread(target=self.listen, args=(shell.makefile(),), daemon=True).start()
        (screen,) = self.ask("Outputs")["Ok"]["Outputs"].values()
        self.wide, self.high = screen["logical"]["width"], screen["logical"]["height"]
        (self.window,) = self.ask("Windows")["Ok"]["Windows"]

    def listen(self, lines):
        """Keep every pill that is told."""
        for line in lines:
            event = json.loads(line)
            if "BeonuxPillChanged" in event:
                self.heard.append(event["BeonuxPillChanged"]["pill"])

    def pill(self):
        """The last one told, when there was time for it."""
        time.sleep(0.5)
        return self.heard[-1]

    def test_super_shows_it_and_a_shortcut_does_not(self):
        """Held alone; and it goes when Super does."""
        self.assertIsNone(self.pill())
        with keyboard() as press:
            press("super+l", 0.5)
            self.assertEqual(self.heard, [None])
            press("super", 0.5)
            self.assertIsNone(self.pill())
        _, seen, _ = self.heard
        self.assertEqual((seen["window"], seen["height"]), (self.window["id"], 54))
        self.assertEqual(seen["width"], self.window["layout"]["window_size"][0])

    def test_a_pointer_that_rests_at_the_edge_shows_it(self):
        """Crossing the edge does not, and the pill stays while it is used."""
        middle = (13 + self.window["layout"]["window_size"][0] / 2) / self.wide
        with pointer() as go:
            go(middle, 0.5, press=False)
            go(middle, 10 / self.high, press=False)
            time.sleep(0.05)
            go(middle, 0.5, press=False)
            self.assertIsNone(self.pill())
            self.assertEqual(self.heard, [None])
            go(middle, 10 / self.high, press=False)
            self.assertEqual(self.pill()["window"], self.window["id"])
            go(middle, 30 / self.high, press=False)
            self.assertIsNotNone(self.pill())
            go(middle, 0.5, press=False)
            self.assertIsNone(self.pill())

    def test_the_bar_above_does_not_hide_the_edge(self):
        """It reaches down to the window, but shows nothing there."""
        bar = self.start([sys.executable, str(HERE / "guest.py"), "bar"])
        self.assertEqual(bar.stdout.readline(), "ready\n")
        middle = (13 + self.window["layout"]["window_size"][0] / 2) / self.wide
        with pointer() as go:
            for down in (45, 51, 54):  # the window begins at 52
                go(middle, 0.5, press=False)
                self.assertIsNone(self.pill())
                go(middle, (down + 0.5) / self.high, press=False)
                self.assertIsNotNone(self.pill(), down)
            go(middle, 30.5 / self.high, press=False)
            self.assertIsNone(self.pill(), "on the bar itself")

    def middle_of_handle(self):
        """The middle of the handle, as shares of the screen. The window begins at 13, 13."""
        return (13 + self.window["layout"]["window_size"][0] / 2) / self.wide, 20 / self.high

    def test_a_click_on_the_handle_keeps_the_pill(self):
        """Until a press elsewhere, also when the pointer goes away."""
        with pointer() as go:
            go(*self.middle_of_handle())
            self.assertEqual(self.pill()["window"], self.window["id"])
            go(0.5, 0.9, press=False)
            self.assertIsNotNone(self.pill(), "the pointer only left")
            go(0.2, 0.6)
            self.assertIsNone(self.pill())

    def test_pulling_the_handle_moves_the_window(self):
        """Dragging the handle past the stillness threshold starts a window move."""
        second = self.start([sys.executable, str(HERE / "window.py"), "2d5a82"])
        second.stdout.readline()
        before = [w["id"] for w in self.ask("Windows")["Ok"]["Windows"]]
        with pointer() as go:
            go(*self.middle_of_handle(), to=(0.85, 0.5))
        time.sleep(0.4)
        after = [w["id"] for w in self.ask("Windows")["Ok"]["Windows"]]
        self.assertEqual(set(after), set(before))
        self.assertIsNone(self.pill())

    def test_the_window_makes_room_for_its_open_pill(self):
        """Its top is below the pill while that is open, and back where it was after."""

        def top():
            """The first row that the window fills, below the middle of its top edge."""
            time.sleep(0.8)
            width, height, pixels = screen.grab(self.card, 0)
            across = round(self.middle_of_handle()[0] * width) + 40
            fill = pixels[(height // 2 * width + across) * 3 :][:3]
            rows = (pixels[(row * width + across) * 3 :][:3] for row in range(height))
            return next(row for row, colour in enumerate(rows) if colour == fill)

        before = top()
        with pointer() as go:
            go(*self.middle_of_handle())
            self.assertIsNotNone(self.pill())
            self.assertEqual(top() - before, 51)
            go(0.2, 0.6)
            self.assertIsNone(self.pill())
            self.assertEqual(top(), before)

    def test_the_handle_under_the_pointer_lights_up(self):
        """Its own colour goes from the screen, and comes back."""
        middle, down = self.middle_of_handle()
        with pointer() as go:
            for across, is_lit in ((0.5, False), (middle - 60 / self.wide, True), (0.5, False)):
                go(across, down if is_lit else 0.6, press=False)
                time.sleep(0.2)
                self.assertEqual(bytes(HANDLE) in colours(self.card), not is_lit)

    def test_who_types_is_done_with_the_pill(self):
        """A key that is only held, such as Shift, is no typing."""
        with pointer() as go, plugged(b"Beonux test keyboard", range(1, 249)) as send:
            time.sleep(0.3)
            go(*self.middle_of_handle())
            for key, is_there in ((42, True), (30, False)):
                for down in (1, 0):
                    send(EV_KEY, key, down)
                    send(EV_SYN, 0, 0)
                time.sleep(0.2)
                self.assertEqual(self.pill() is not None, is_there, key)

    def test_a_tap_on_the_handle_keeps_the_pill(self):
        """At once, without a rest, and what is chosen is done."""
        with glass() as tap:
            time.sleep(0.3)
            tap(*self.middle_of_handle())
            self.assertEqual(self.pill()["window"], self.window["id"])
            before = self.window["layout"]["window_size"][0]
            self.assertIn("Ok", self.act("WindowAction", id=self.window["id"], action="width"))
            self.assertIsNone(self.pill())
            (after,) = self.ask("Windows")["Ok"]["Windows"]
            self.assertNotEqual(after["layout"]["window_size"][0], before)

    @staticmethod
    def wait_for(heard, count):
        """The other program may be slow to say what it saw. A moment more, for what should not come."""
        end = time.monotonic() + 5
        while len(heard) < count and time.monotonic() < end:
            time.sleep(0.05)
        time.sleep(0.3)

    def test_a_double_click_on_the_handle_chooses_nothing(self):
        """The pill lies under the second press by then. A finger does the same, and a press that comes later counts."""
        with pointer() as click, glass() as tap:
            for press, words in ((click, ["button 0x110 1", "button 0x110 0"]), (tap, ["down", "up"])):
                time.sleep(0.3)
                shown = self.start([sys.executable, str(HERE / "guest.py"), "presses", "pill"])
                self.assertEqual(shown.stdout.readline(), "waits\n")
                heard = []
                threading.Thread(target=heard.extend, args=(map(str.strip, shown.stdout),), daemon=True).start()
                press(*self.middle_of_handle())
                time.sleep(0.15)
                press(*self.middle_of_handle())
                self.assertIsNotNone(self.pill())
                self.wait_for(heard, 1)
                self.assertEqual(heard, ["ready"])
                press(*self.middle_of_handle())
                self.wait_for(heard, 1 + len(words))
                self.assertEqual(heard, ["ready", *words])
                shown.kill()
                shown.wait(5)
                press(0.2, 0.6)
                self.assertIsNone(self.pill())

    def test_a_press_that_meets_the_pill_chooses_nothing(self):
        """The pill came by itself, 0.144 seconds after the pointer. A press that comes later counts."""
        with pointer() as click, glass():
            time.sleep(0.3)
            shown = self.start([sys.executable, str(HERE / "guest.py"), "presses", "pill"])
            self.assertEqual(shown.stdout.readline(), "waits\n")
            heard = []
            threading.Thread(target=heard.extend, args=(map(str.strip, shown.stdout),), daemon=True).start()
            edge = (self.middle_of_handle()[0], 11 / self.high)
            click(*edge, press=False)
            time.sleep(0.25)
            click(*edge)
            self.assertIsNotNone(self.pill())
            self.wait_for(heard, 1)
            self.assertEqual(heard, ["ready"])
            click(*edge)
            self.wait_for(heard, 3)
            self.assertEqual(heard, ["ready", "button 0x110 1", "button 0x110 0"])

    def test_a_finger_drags_a_window_by_its_handle(self):
        """Out of its column: it floats where it is let go."""
        with glass() as tap:
            time.sleep(0.3)
            middle, top = self.middle_of_handle()
            tap(middle, top, to=(middle, 0.5))
            time.sleep(0.5)
            (window,) = self.ask("Windows")["Ok"]["Windows"]
            self.assertTrue(window["is_floating"])
            self.assertIsNone(self.pill())

    def test_a_window_that_waits_for_a_person_shows_it(self):
        """By itself, until they have seen it."""
        self.assertIn("Ok", self.act("SetStatus", id=self.window["id"], status="error"))
        self.assertIsNotNone(self.pill())
        self.act("WindowAction", id=self.window["id"], action="acknowledge")
        self.assertIsNone(self.pill())


class FirstTests(Trial):
    """A person who has never seen a pill."""

    def call(self):
        """With the line that asks for it."""
        config = pathlib.Path(self.folder.name, "config.kdl")
        config.write_text("first-pill\n", encoding="utf-8")
        return [PROGRAM, "-c", str(config)]

    def pill(self):
        """What a shell hears that listens from now on."""
        with socket.socket(socket.AF_UNIX) as shell:
            shell.connect(self.env["NIRI_SOCKET"])
            shell.sendall(b'"EventStream"\n')
            events = map(json.loads, shell.makefile())
            return next(event["BeonuxPillChanged"]["pill"] for event in events if "BeonuxPillChanged" in event)

    def test_the_first_window_opens_its_pill_once(self):
        """Not the second one."""
        (window,) = self.ask("Windows")["Ok"]["Windows"]
        self.assertEqual(self.pill()["window"], window["id"])
        self.assertTrue(pathlib.Path(self.folder.name, "beonux/pill-shown").exists())
        self.act("WindowAction", id=window["id"], action="width")
        self.assertIsNone(self.pill())
        self.start([sys.executable, str(HERE / "window.py"), "336699"]).stdout.readline()
        time.sleep(0.3)
        self.assertIsNone(self.pill(), "a second window")

    def test_the_first_pill_goes_when_a_person_types(self):
        """It lies over a field at the top of the window, such as a search."""
        self.assertIsNotNone(self.pill())
        with keyboard() as press:
            time.sleep(0.5)
            press("return")
            time.sleep(0.3)
            self.assertIsNone(self.pill())

    def test_the_first_pill_goes_when_the_next_window_is_in_use(self):
        """It would lie over that one, as the row has moved on."""
        self.assertIsNotNone(self.pill())
        self.start([sys.executable, str(HERE / "window.py"), "336699"]).stdout.readline()
        time.sleep(0.3)
        self.assertIsNone(self.pill())


class ApprovalTests(Trial):
    """An agent that waits, and programs that would like to answer for the person."""

    def setUp(self):
        """The window waits."""
        super().setUp()
        self.act("SetStatus", id=1, status="awaiting_approval", role="agent")

    def approve(self):
        """What the window manager answers to any program."""
        return "Ok" in self.act("WindowAction", id=1, action="approve")

    def test_no_program_approves(self):
        """Neither one window nor a whole group; other actions still work."""
        self.assertFalse(self.approve())
        self.assertNotIn("Ok", self.act("ClusterAction", id=1, action="commit"))
        self.assertIn("Ok", self.act("WindowAction", id=1, action="yield"))

    def test_a_click_on_the_pill_approves_once(self):
        """A click elsewhere is none, and an old one is worth nothing."""
        shown = self.start([sys.executable, str(HERE / "guest.py"), "pill"])
        self.assertEqual(shown.stdout.readline(), "ready\n")

        def chosen():
            """What the program that drew the pill is answered."""
            asked = {"Action": {"WindowAction": {"id": 1, "action": "approve"}}}
            print(json.dumps(asked), file=shown.stdin, flush=True)
            return "Ok" in shown.stdout.readline()

        with pointer() as go:
            go(0.25, 0.5)
            time.sleep(0.2)
            self.assertFalse(chosen(), "a click on the window")
            go(0.25, 0.03)
            time.sleep(0.2)
            self.assertFalse(self.approve(), "another program that waits for a click")
            self.assertTrue(chosen())
            self.assertFalse(chosen(), "a second time")
            go(0.25, 0.03)
            time.sleep(1.2)
            self.assertFalse(chosen(), "too late")

    def test_the_keys_of_the_pill_choose_too(self):
        """Super, Alt and a letter are a person. On a locked screen they are nothing."""
        away = lambda: self.ask("Windows")["Ok"]["Windows"][0]["workspace_id"] is None
        with keyboard() as press, socket.socket(socket.AF_UNIX) as shell:
            shell.connect(self.env["NIRI_SOCKET"])
            shell.settimeout(3)
            shell.sendall(b'"EventStream"\n')
            press("super+alt+a")
            chosen = next(line for line in shell.makefile() if "Chosen" in line)
            self.assertEqual(json.loads(chosen), {"WindowActionChosen": {"id": 1, "action": "approve"}})
            locker = self.start([sys.executable, str(HERE / "locker.py"), "5a2d82"])
            self.assertEqual(locker.stdout.readline(), "locked\n")
            press("super+alt+y")
            print("unlock", file=locker.stdin, flush=True)
            locker.wait(5)
            self.assertFalse(away())
            press("super+alt+y")
            time.sleep(0.5)
            self.assertTrue(away())


class AgentTests(Trial):
    """A setup that names a program for an agent."""

    def call(self):
        """With that setup."""
        config = pathlib.Path(self.folder.name) / "config.kdl"
        program = [sys.executable, str(HERE / "window.py"), "5a2d82"]
        config.write_text("spawn-agent " + " ".join(map(json.dumps, program)) + "\n")
        return [PROGRAM, "-c", str(config)]

    def spawn(self):
        """An agent for the first window, and what the desktop knows then."""
        self.act("SetStatus", id=1, status="idle", role="editor")
        self.act("WindowAction", id=1, action="spawn_agent")
        return self.windows(2)

    def windows(self, many):
        """All windows, once there are so many."""
        for _ in range(30):
            time.sleep(0.1)
            windows = self.ask("Windows")["Ok"]["Windows"]
            if len(windows) == many:
                break
        return windows

    def test_an_agent_starts_beside_the_window(self):
        """It joins the group of the window and is an agent there."""
        told = {w["id"]: (w["beonux"]["role"], w["beonux"]["cluster"]) for w in self.spawn()}
        self.assertEqual(told, {1: ("editor", 1), 2: ("agent", 1)})
        self.act("WindowAction", id=2, action="terminate")
        self.assertEqual([w["id"] for w in self.windows(1)], [1])

    def test_a_person_takes_the_work_and_the_agents_go(self):
        """The first window is told, keeps the focus and stays."""
        self.spawn()
        shown = self.start([sys.executable, str(HERE / "guest.py"), "pill"])
        shown.stdout.readline()
        with pointer() as go, socket.socket(socket.AF_UNIX) as shell:
            shell.connect(self.env["NIRI_SOCKET"])
            shell.settimeout(3)
            shell.sendall(b'"EventStream"\n')
            go(0.25, 0.03)
            time.sleep(0.2)
            commit = {"Action": {"ClusterAction": {"id": 2, "action": "commit"}}}
            print(json.dumps(commit), file=shown.stdin, flush=True)
            self.assertIn("Ok", shown.stdout.readline())
            chosen = next(line for line in shell.makefile() if "Chosen" in line)
        self.assertEqual(json.loads(chosen), {"WindowActionChosen": {"id": 1, "action": "commit"}})
        self.assertEqual([(w["id"], w["is_focused"]) for w in self.windows(1)], [(1, True)])


if __name__ == "__main__":
    unittest.main()

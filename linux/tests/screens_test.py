#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""Two screens beside each other, and one that is unplugged and returns.

Run it as `lock_test.py` is run. It makes a second virtual card, with two
screens, and removes it at the end; a kernel that cannot do that skips it.
It takes about ten seconds.
"""

import glob
import itertools
import os
import pathlib
import struct
import sys
import threading
import time
import unittest
from unittest import mock

import programs_test
import screen
import trial
from keyboard import glass, keyboard, mouse, plugged, pointer
from trial import BLACK, HERE, WINDOW, Trial, colours

CARD = pathlib.Path("/sys/kernel/config/vkms/makiniri")
PAIRS = range(2)
PARTS = [
    f"{kind}{n}" if "arrow" in kind else f"{kind}/{n}"
    for n in PAIRS
    for kind in ("planes", "planes/arrow", "crtcs", "encoders", "connectors")
]


def write(name, value):
    """Set one property of the card."""
    (CARD / name).write_text(value, encoding="utf-8")


def remove():
    """Take the card away, the links between its parts first."""
    if not CARD.exists():
        return
    write("enabled", "0")
    for link in CARD.glob("*/*/possible_*/*"):
        link.unlink()
    for part in PARTS:
        if (CARD / part).exists():
            (CARD / part).rmdir()
    CARD.rmdir()


def make():
    """A card with two screens; the path of its device."""
    before = set(glob.glob("/dev/dri/card*"))
    CARD.mkdir()
    for part in PARTS:
        (CARD / part).mkdir()
    for n in PAIRS:
        write(f"planes/{n}/type", "1")
        write(f"planes/arrow{n}/type", "2")
        for part, goes in (
            (f"planes/{n}/possible_crtcs", f"crtcs/{n}"),
            (f"planes/arrow{n}/possible_crtcs", f"crtcs/{n}"),
            (f"encoders/{n}/possible_crtcs", f"crtcs/{n}"),
            (f"connectors/{n}/possible_encoders", f"encoders/{n}"),
        ):
            (CARD / part / "to").symlink_to(CARD / goes)
    write("enabled", "1")
    for _ in range(50):
        new = set(glob.glob("/dev/dri/card*")) - before
        if new:
            return new.pop()
        time.sleep(0.1)
    raise RuntimeError("the card did not come")


class Screens(Trial):
    """One window manager and two screens for each test."""

    def setUp(self):
        """Start on the card with two screens."""
        if not CARD.parent.is_dir():
            self.skipTest("this kernel makes no virtual cards")
        remove()
        self.addCleanup(remove)
        card = make()
        self.addCleanup(setattr, trial, "virtual_card", trial.virtual_card)
        trial.virtual_card = lambda: card
        super().setUp()

    def places(self):
        """The screens and where each starts, left to right."""
        outputs = self.ask("Outputs")["Ok"]["Outputs"]
        return sorted((o["logical"]["x"], name) for name, o in outputs.items())

    def homes(self):
        """The screen of each window."""
        spaces = {s["id"]: s["output"] for s in self.ask("Workspaces")["Ok"]["Workspaces"]}
        return {w["id"]: spaces[w["workspace_id"]] for w in self.ask("Windows")["Ok"]["Windows"]}

    def waits(self, ready):
        """Go on when this is so, within three seconds."""
        for _ in itertools.repeat(None, 30):
            if ready():
                return
            time.sleep(0.1)
        self.fail("the screens did not change")


class ScreensTests(Screens):
    """What the screens do, and the windows on them."""

    def test_a_window_stays_on_its_screen(self):
        """One that is scrolled out of view does not appear beside it."""
        self.assertEqual(len(self.places()), 2)
        self.assertEqual(colours(self.card, 1), {bytes(BLACK)})
        for colour in (0x1E6B52, 0x5A2D82, 0x2D5A82):
            window = self.start([sys.executable, str(HERE / "window.py"), f"{colour:06x}"])
            window.stdout.readline()
        self.act("FocusWindow", id=1)
        time.sleep(0.5)
        self.assertIn(bytes(WINDOW), colours(self.card, 0))
        self.assertEqual(colours(self.card, 1), {bytes(BLACK)})

    def call(self):
        """With the keys of the image for the way to the next screen."""
        config = pathlib.Path(self.folder.name) / "config.kdl"
        ways = ("Left", "Right")
        keys = "".join(f"Mod+Ctrl+{way} {{ move-column-to-monitor-{way.lower()}; }}\n" for way in ways)
        config.write_text(f"layout {{ row-across-screens false; }}\nbinds {{\n{keys}}}\n", encoding="utf-8")
        return [trial.PROGRAM, "-c", str(config)]

    def test_a_window_hears_on_which_screen_it_is(self):
        """With its menus. A program asks how large that screen is before it chooses a size."""
        with mock.patch.dict(os.environ, self.env):
            program = programs_test.Program()
        self.addCleanup(program.socket.close)
        outputs = [program.bind_one(name, which) for name, which in program.every if name == "wl_output"]
        surface = program.open()
        program.look()
        first = struct.unpack("<I", program.last_of(surface, 0))[0]
        self.assertIn(first, outputs)
        self.assertIsNone(program.last_of(surface, 1), "it left none")
        with keyboard() as press:
            time.sleep(0.5)
            press("super+ctrl+right")
            program.look(1)
        (other,) = set(outputs) - {first}
        self.assertEqual(struct.unpack("<I", program.last_of(surface, 0))[0], other)
        self.assertEqual(struct.unpack("<I", program.last_of(surface, 1))[0], first)

    def test_a_window_glides_to_the_next_screen(self):
        """It arrives there while it still leaves the first one, and then it is gone from it."""

        def seen(which):
            """Whether the window is on this screen. The way takes a quarter of a second, so this has to be quick."""
            return bytes(WINDOW) in screen.grab(self.card, which)[2]

        both = 0
        with keyboard() as press:
            time.sleep(0.5)
            for way, start, goal in (("right", 0, 1), ("left", 1, 0)) * 4:
                press(f"super+ctrl+{way}")
                end = time.monotonic() + 0.5
                while time.monotonic() < end:
                    # The goal is read first: what is seen there has arrived before the start is read.
                    both += seen(goal) and seen(start)
                self.assertEqual((seen(start), seen(goal)), (False, True))
        # Two pictures are read in about a third of one way, so not every way is caught.
        self.assertGreater(both, 4)

    def test_a_screen_goes_where_a_person_puts_it(self):
        """Above the other; and over the other is no place."""
        (_, first), (beside, second) = self.places()
        for x, y, seen in ((0, -768, (0, -768)), (10, 10, (beside, 0))):
            for name, at in ((first, (0, 0)), (second, (x, y))):
                place = {"Position": {"position": {"Specific": dict(zip("xy", at))}}}
                self.ask({"Output": {"output": name, "action": place}})
            where = self.ask("Outputs")["Ok"]["Outputs"][second]["logical"]
            self.assertEqual((where["x"], where["y"]), seen)

    def test_one_wish_is_enough(self):
        """A person moves the second screen to the left, and says nothing about the first."""
        (_, first), (_, second) = self.places()
        self.put(second, -5000)
        self.assertEqual([name for _, name in self.places()], [second, first])
        now = self.ask("Outputs")["Ok"]["Outputs"]
        left, right = (now[name]["logical"] for name in (second, first))
        self.assertEqual(left["x"] + left["width"], right["x"])

    def put(self, name, x, y=0):
        """Wish this place for a screen."""
        place = {"Position": {"position": {"Specific": {"x": x, "y": y}}}}
        self.ask({"Output": {"output": name, "action": place}})

    def test_a_click_reaches_what_is_below_it_when_the_second_screen_is_on_the_left(self):
        """The order in which the screens were connected does not matter."""
        (_, first), (_, second) = self.places()
        for name in (first, second):
            self.act("FocusMonitor", output=name)
            window = self.start([sys.executable, str(HERE / "window.py"), "1e6b52"])
            window.stdout.readline()

        def in_use():
            """The screen of the window that has the keyboard."""
            return self.homes()[self.ask("FocusedWindow")["Ok"]["FocusedWindow"]["id"]]

        with pointer() as click:
            time.sleep(0.5)
            # This pointer goes over the screen on the left only.
            for name, other in ((first, second), (second, first)) * 2:
                self.put(name, 0)
                self.put(other, 9000)
                self.assertEqual([name for _, name in self.places()], [name, other])
                self.act("FocusMonitor", output=other)
                self.assertEqual(in_use(), other)
                click(0.3, 0.5)
                self.waits(lambda name=name: in_use() == name)

    def test_the_mouse_goes_to_the_next_screen_after_one_became_smaller(self):
        """Screens that stood side by side still do, with another scale and after one was off."""
        (_, left), (width, right) = self.places()
        self.put(left, 0)
        self.put(right, width)

        def side_by_side():
            outputs = self.ask("Outputs")["Ok"]["Outputs"]
            here, there = outputs[left]["logical"], outputs[right]["logical"]
            return here["x"] + here["width"] == there["x"]

        for name in (left, right):
            self.act("FocusMonitor", output=name)
            window = self.start([sys.executable, str(HERE / "window.py"), "1e6b52"])
            window.stdout.readline()

        def crosses():
            """All the way to the left, then to the right: a click there is on the right screen."""
            self.act("FocusMonitor", output=left)
            push(-9000, -9000)
            push(0, 100)
            for _ in range(200):
                push(20, 0, press=True)
                if self.homes()[self.ask("FocusedWindow")["Ok"]["FocusedWindow"]["id"]] == right:
                    return True
            return False

        with mouse() as push:
            time.sleep(0.5)
            for scale in (2.0, 1.0):
                self.ask({"Output": {"output": left, "action": {"Scale": {"scale": {"Specific": scale}}}}})
                self.assertTrue(side_by_side(), scale)
                self.assertTrue(crosses(), scale)
            for action in ("Off", "On"):
                self.ask({"Output": {"output": left, "action": action}})
                time.sleep(0.5)
            self.assertTrue(side_by_side())

    def test_a_screen_is_switched_off_and_on(self):
        """The shell still hears of it, and one of them always stays on."""
        before = self.places()
        first, second = (name for _, name in before)

        def switch(name, action):
            self.ask({"Output": {"output": name, "action": action}})
            time.sleep(0.5)
            return self.ask("Outputs")["Ok"]["Outputs"]

        for name, other in ((first, second), (second, first)):
            told = switch(name, "Off")
            self.assertIsNone(told[name]["logical"])
            self.assertIsNone(told[name]["current_mode"])
            self.assertGreater(len(told[name]["modes"]), 1)
            self.assertEqual(told[other]["logical"]["x"], 0)
            told = switch(name, "On")
            self.assertEqual(self.places(), before)
        switch(first, "Off")
        told = switch(second, "Off")
        self.assertTrue(all(told[name]["logical"] for name in (first, second)))

    def test_a_screen_returns_to_its_place(self):
        """Unplugged and plugged in again, it is where it was."""
        before = self.places()
        for n in PAIRS:
            write(f"connectors/{n}/status", "2")
            self.waits(lambda: len(self.places()) == 1)
            write(f"connectors/{n}/status", "1")
            self.waits(lambda: len(self.places()) == 2)
            self.assertEqual(self.places(), before)

    def listens(self):
        """A window that says what it hears, and the list of it."""
        hears, lines = self.start([sys.executable, str(HERE / "hears.py"), "hears", "336699"]), []
        threading.Thread(target=lambda: lines.extend(iter(hears.stdout.readline, "")), daemon=True).start()
        self.waits(lambda: any(line.startswith("ready") for line in lines))
        time.sleep(0.5)
        return lambda word: [line.split()[2] for line in lines if line.startswith(f"{word} ")]

    def wakes(self, *ways):
        """All screens go dark, and these things that a person does at once light them."""
        time.sleep(0.6)
        self.act("PowerOffMonitors")
        self.waits(lambda: self.lit() == [False, False])
        for way in ways:
            way()
        self.waits(lambda: self.lit() == [True, True])
        time.sleep(0.6)

    def test_what_wakes_the_screens_reaches_no_app(self):
        """A letter and a finger in the dark do nothing but light them. The next ones are heard."""
        with glass() as tap, keyboard() as press:
            heard = self.listens()
            press("a")
            self.waits(lambda: heard("key") == ["1", "0"])
            self.wakes(lambda: press("a"), lambda: press("a"))
            self.wakes(lambda: tap(0.5, 0.5))
            self.assertEqual(heard("key"), ["1", "0"])
            press("a")
            self.waits(lambda: heard("key") == ["1", "0"] * 2)

    def test_a_mouse_in_the_dark_presses_and_turns_nothing(self):
        """It moves a little before it clicks. A button that came down in the dark takes only its own release with it."""
        left, right = (lambda value, button=button: self.button(button, value) for button in (0x110, 0x111))
        with plugged(b"Beonux test buttons", (0x110, 0x111), (0, 1, 8, 11)) as self.send, pointer() as go:
            heard = self.listens()
            go(0.75, 0.5)
            self.waits(lambda: heard("button") == ["1", "0"])
            self.turn()
            self.waits(lambda: len(heard("axis")) == 1)
            self.wakes(lambda: go(0.7, 0.5), self.turn, lambda: left(1))
            self.assertEqual((heard("button"), len(heard("axis"))), (["1", "0"], 1))
            right(1)
            right(0)
            left(0)
            self.waits(lambda: heard("button") == ["1", "0"] * 2)
            self.turn()
            self.waits(lambda: len(heard("axis")) == 2)
            time.sleep(0.3)
            self.assertEqual(heard("button"), ["1", "0"] * 2)

    def button(self, button, value):
        """Press this one or let it go."""
        self.send(1, button, value)
        self.send(0, 0, 0)
        time.sleep(0.05)

    def turn(self):
        """One step of the wheel."""
        for code, much in ((8, -1), (11, -120)):
            self.send(2, code, much)
        self.send(0, 0, 0)
        time.sleep(0.05)

    def test_a_shortcut_in_the_dark_moves_no_window(self):
        """Super lights the screens, and the letter after it comes too early to be meant."""
        with keyboard() as press:
            on = lambda which: bytes(WINDOW) in colours(self.card, which)  # noqa: E731
            self.wakes(lambda: press("super+ctrl+right"))
            self.assertEqual((on(0), on(1)), (True, False))
            press("super+ctrl+right")
            self.waits(lambda: (on(0), on(1)) == (False, True))

    def test_a_person_wakes_the_screens_without_the_shell(self):
        """With a key, and with a small push of the mouse. Letting go of the key that sent them to sleep is not enough."""
        with keyboard() as press, mouse() as push:
            for wakes in (lambda: press("shift"), lambda: push(1, 0)):
                self.act("PowerOffMonitors")
                self.waits(lambda: self.lit() == [False, False])
                wakes()
                self.waits(lambda: self.lit() == [True, True])

            def sleep_with_a_key():
                time.sleep(0.3)
                self.act("PowerOffMonitors")

            sender = threading.Thread(target=sleep_with_a_key)
            sender.start()
            press("shift", 0.8)
            sender.join()
            time.sleep(0.3)
            self.assertEqual(self.lit(), [False, False])

    def test_a_screen_that_comes_while_all_sleep_stays_dark(self):
        """Some leave and return each time they are switched off. A person who comes then finds both lit."""
        with keyboard() as press:
            self.act("PowerOffMonitors")
            self.waits(lambda: self.lit() == [False, False])
            for n in PAIRS:
                write(f"connectors/{n}/status", "2")
                self.waits(lambda: len(self.places()) == 1)
                write(f"connectors/{n}/status", "1")
                self.waits(lambda: len(self.places()) == 2)
                time.sleep(0.5)
                self.assertEqual(self.lit(), [False, False])
            press("shift")
            self.waits(lambda: self.lit() == [True, True])

    def lit(self):
        """Which screens show a picture."""
        return [bool(colours(self.card, which)) for which in PAIRS]

    def test_windows_return_after_the_cable_was_out(self):
        """Each goes to the screen that is left, can be used there, and comes back to its own screen."""
        names = [name for _, name in self.places()]
        for name in names:
            self.act("FocusMonitor", output=name)
            window = self.start([sys.executable, str(HERE / "window.py"), "1e6b52"])
            window.stdout.readline()
        before = self.homes()
        self.assertEqual(set(before.values()), set(names))
        for n in PAIRS:
            write(f"connectors/{n}/status", "2")
            self.waits(lambda: len(self.places()) == 1)
            ((_, left),) = self.places()
            self.assertEqual(set(self.homes().values()), {left})
            for window in before:
                self.act("FocusWindow", id=window)
                self.waits(lambda window=window: self.ask("FocusedWindow")["Ok"]["FocusedWindow"]["id"] == window)
            write(f"connectors/{n}/status", "1")
            self.waits(lambda: len(self.places()) == 2)
            self.waits(lambda: self.homes() == before)

    def test_a_window_opens_on_the_screen_in_use(self):
        """Where the pointer rests does not matter, and it has the keyboard."""
        for _, name in reversed(self.places()):
            self.act("FocusMonitor", output=name)
            before = {w["id"] for w in self.ask("Windows")["Ok"]["Windows"]}
            window = self.start([sys.executable, str(HERE / "window.py"), "1e6b52"])
            window.stdout.readline()
            windows = self.ask("Windows")["Ok"]["Windows"]
            (new,) = (w for w in windows if w["id"] not in before)
            spaces = self.ask("Workspaces")["Ok"]["Workspaces"]
            (space,) = (s for s in spaces if s["id"] == new["workspace_id"])
            self.assertEqual((space["output"], new["is_focused"]), (name, True))


if __name__ == "__main__":
    unittest.main()

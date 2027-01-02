#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""What happens seldom to a person: a file with a mistake, a click between two
things. Nothing of it may end the desktop.

Run it as `session_test.py` is run.
"""

import pathlib
import struct
import subprocess
import sys
import tempfile
import threading
import time
import unittest

import trial
from edges import SEEN, Edges
from keyboard import CODES, EV_KEY, EV_SW, EV_SYN, glass, keyboard, mouse, plugged, pointer
from locker import paint
from trial import HERE, WINDOW, colours


class HandTests(Edges):
    """A person who presses and clicks where little is to be had."""

    config = """
input { keyboard { repeat-rate 0; }; }
binds {
    F10 { toggle-window-floating; }
    F11 { fullscreen-window; }
    Mod+Tab { toggle-overview; }
    Mod+D { show-desktop; }
    Mod+N { minimize-window; }
    Mod+A { spawn "sh" "-c" "echo a >> FOLDER"; }
}
"""

    def call(self):
        """The file that a key writes to."""
        self.many = pathlib.Path(self.folder.name) / "many"
        self.config = self.config.replace("FOLDER", str(self.many))
        return super().call()

    def setUp(self):
        """With a keyboard."""
        super().setUp()
        self.press = self.use(keyboard())

    def test_a_window_floats_and_fills_with_a_key(self):
        """And goes back with the same."""
        own = self.layouts()[1]["window_size"]
        self.press("f11")
        time.sleep(0.5)
        self.assertGreater(self.layouts()[1]["window_size"], own)
        self.press("f11")
        self.press("f10")
        time.sleep(0.5)
        self.assertTrue(self.ask("Windows")["Ok"]["Windows"][0]["is_floating"])

    def test_a_held_key_counts_once_when_the_file_says_so(self):
        """A rate of 0 is no repeating."""
        self.press("super+a", 1.0)
        self.assertEqual(self.many.read_text(encoding="utf-8"), "a\n")

    def test_every_arrow_works_in_the_overview(self):
        """Also down, desktop-aside keys, minimize, and a key that means nothing there."""
        self.press("super+tab")
        for key in ("down", "up", "a"):
            self.press(key)
        self.assertTrue(self.ask("OverviewState")["Ok"]["OverviewState"]["is_open"])
        self.press("esc")
        self.assertFalse(self.ask("OverviewState")["Ok"]["OverviewState"]["is_open"])
        self.press("super+d")
        self.press("a")
        self.press("esc")
        self.press("super+n")
        time.sleep(0.3)
        self.assertIsNone(self.ask("Windows")["Ok"]["Windows"][0]["workspace_id"])
        self.press("super+n")
        time.sleep(0.1)

    def test_super_and_a_click_on_what_is_no_window(self):
        """A bar, the space between, the button in the middle: nothing moves."""
        program = self.program()
        self.bar(program, 2, 1 | 4 | 8, 39, 0)
        with plugged(b"Beonux test Super", range(1, 128)) as send, pointer() as go:
            before = self.layouts()
            send(EV_KEY, CODES["super"], 1)
            send(EV_SYN, 0, 0)
            go(0.5, 0.01, to=(0.6, 0.3))
            go(0.3, 0.5, button=0x112, to=(0.6, 0.6))
            send(EV_KEY, CODES["super"], 0)
            send(EV_SYN, 0, 0)
        time.sleep(0.3)
        self.assertEqual(self.layouts(), before)

    def test_a_click_on_a_part_of_a_window_brings_it_to_the_front(self):
        """A picture inside it, such as a film, belongs to it: the window comes to the front."""
        program = self.program()
        hand = program.new()
        program.send(program.seat, 0, hand)
        surface = program.open()
        program.look()
        parts, part, bound = program.bind("wl_subcompositor"), program.new(), program.new()
        program.send(program.compositor, 0, part)
        program.send(parts, 1, bound, part, surface)
        program.send(bound, 1, 40, 40)
        program.send(bound, 5)
        paint(program, program.shm, part, (200, 200), SEEN)
        program.send(surface, 6)
        inner, joined = program.new(), program.new()
        program.send(program.compositor, 0, inner)
        program.send(parts, 1, joined, inner, part)
        paint(program, program.shm, inner, (50, 50), SEEN)  # it waits for the part it is on
        program.send(part, 6)
        program.look()
        self.act("FocusWindow", id=1)
        x, y = self.where(SEEN)
        wide, high = self.size()
        with pointer() as go:
            go((x + 9) / wide, (y + 9) / high)
        program.look()
        self.assertEqual(self.ask("FocusedWindow")["Ok"]["FocusedWindow"]["id"], 2)

    def test_a_finger_on_a_part_of_a_window_brings_it_to_the_front(self):
        """As a click; and a palm is no finger."""
        program = self.program()
        surface = program.open()
        program.look()
        parts, part, bound = program.bind("wl_subcompositor"), program.new(), program.new()
        program.send(program.compositor, 0, part)
        program.send(parts, 1, bound, part, surface)
        program.send(bound, 5)
        paint(program, program.shm, part, (200, 200), SEEN)
        program.send(surface, 6)
        program.look()
        self.act("FocusWindow", id=1)
        x, y = self.where(SEEN)
        wide, high = self.size()
        with glass() as tap:
            tap((x + 9) / wide, (y + 9) / high)
            program.look()
            self.assertEqual(self.ask("FocusedWindow")["Ok"]["FocusedWindow"]["id"], 2)
            for _ in range(2):
                tap.palm((x + 9) / wide, (y + 9) / high)
            program.look()
            tap(0.25, 0.5)
        self.assertEqual(self.ask("FocusedWindow")["Ok"]["FocusedWindow"]["id"], 1, "the palms are gone")

    def test_a_laptop_folded_into_a_tablet_changes_no_window(self):
        """Never try the lid here: the system puts the test machine to sleep."""
        before = self.layouts()
        with plugged(b"Beonux test hinge", (), switches=(1,)) as send:
            for folded in (1, 0):
                send(EV_SW, 1, folded)
                send(EV_SYN, 0, 0)
                time.sleep(0.1)
        self.assertEqual(self.layouts(), before)

    def test_a_program_started_from_the_launcher_comes_to_the_front(self):
        """A key was pressed in the launcher just before."""
        program = self.program()
        first = program.open()
        program.look()
        self.start([sys.executable, str(HERE / "window.py"), "1e6b52"]).stdout.readline()
        self.bar(program, 3, 15, 0, 1)
        self.press("a")
        manager, names = program.bind("xdg_activation_v1"), []
        for token in (program.new(), program.new()):
            program.send(manager, 1, token)
            program.send(token, 3)
            program.look()
            names.append(program.last_of(token, 0)[4:].rstrip(b"\0").decode())
        bare = program.new()
        program.send(program.compositor, 0, bare)
        program.send(manager, 2, names[0], bare)
        program.look()
        front = self.ask("FocusedWindow")["Ok"]["FocusedWindow"] or {}
        self.assertNotEqual(front.get("id"), 2, "what is no window comes nowhere")
        program.send(manager, 2, names[1], first)
        program.look()
        self.assertEqual(self.ask("FocusedWindow")["Ok"]["FocusedWindow"]["id"], 2)

    def size(self):
        """Width and height of the screen."""
        (output,) = self.ask("Outputs")["Ok"]["Outputs"].values()
        return output["logical"]["width"], output["logical"]["height"]

    def test_the_wheel_turns_in_steps(self):
        """The program hears how far, in parts of a step."""
        program = self.program()
        seat = program.bind("wl_seat", 8)
        hand = program.new()
        program.send(seat, 0, hand)
        program.open()
        program.look()
        with mouse() as push:
            for _ in range(200):
                push(9, 5)
                if any(e[:2] == (hand, 0) for e in program.look(0.02)):
                    break
            push.wheel(-1)
            program.look()
        self.assertEqual(struct.unpack("<Ii", program.last_of(hand, 9))[1], 120)

    def test_a_click_on_the_lock_changes_no_window(self):
        """Behind it nothing gets the focus."""
        window = self.start([sys.executable, str(HERE / "window.py"), "1e6b52"])
        window.stdout.readline()
        lock = self.lock()
        with pointer() as go:
            go(0.25, 0.5)
            time.sleep(0.2)
        lock.communicate("unlock\n")
        time.sleep(0.3)
        self.assertEqual(self.ask("FocusedWindow")["Ok"]["FocusedWindow"]["id"], 2)


class RoundTests(Edges):
    """Round windows with a shadow, moved aside."""

    config = """
layout { shadow { on; }; }
window-rule { geometry-corner-radius 13; }
binds { Mod+D { show-desktop; }; }
"""

    def sees(self, *wanted):
        """Round edges mix colours: only ask that these are there."""
        time.sleep(0.5)
        self.assertLessEqual(set(map(bytes, wanted)), colours(self.card))

    def test_their_parts_are_cut_too(self):
        """A piece of the window stays, with its round corner and its ring."""
        press = self.use(keyboard())
        press("super+d")
        time.sleep(0.6)
        self.assertIn(bytes(WINDOW), colours(self.card))
        press("esc")
        self.alive()


class HeldTests(Edges):
    """A key that is held while the screen is locked."""

    config = 'binds { Mod+A { spawn "sh" "-c" "echo a >> FOLDER"; }; }'

    def test_the_lock_ends_it(self):
        """What a key did before does not go on behind the lock."""
        many = pathlib.Path(self.folder.name) / "many"
        self.path.write_text(self.config.replace("FOLDER", str(many)), encoding="utf-8")
        time.sleep(0.5)
        press = self.use(keyboard())
        held = threading.Thread(target=press, args=("super+a", 2.5))
        held.start()
        time.sleep(0.9)
        self.lock()
        time.sleep(0.2)
        before = many.read_text(encoding="utf-8")
        time.sleep(0.6)
        self.assertEqual(many.read_text(encoding="utf-8"), before)
        held.join()


class FileTests(Edges):
    """A config file with things that are not there."""

    config = 'input { keyboard { xkb { layout "nowhere"; }; }; }\nbinds { Mod+T { fly-away; }; }\n'

    def test_a_wrong_layout_still_types(self):
        """The usual one takes its place, at the start and when the file is read again."""
        program = self.program()
        keys = program.new()
        program.send(program.seat, 1, keys)
        program.open()
        with keyboard() as press:
            program.look()
            press("a")
            program.look()
        self.assertIsNotNone(program.last_of(keys, 3), "a key is heard")
        name = next(iter(self.ask("Outputs")["Ok"]["Outputs"]))
        self.path.write_text(self.config + f'output "{name}" {{ scale 2.0; }}\n', encoding="utf-8")
        for _ in range(30):
            time.sleep(0.1)
            if self.ask("Outputs")["Ok"]["Outputs"][name]["logical"]["scale"] == 2.0:
                break
        self.assertEqual(self.ask("Outputs")["Ok"]["Outputs"][name]["logical"]["scale"], 2.0)


class QuietTests(trial.Trial):
    """A session without a systemd, and with a D-Bus tool that fails."""

    def call(self):
        """As a session, told to nobody."""
        tool = pathlib.Path(self.folder.name) / "bin/dbus-update-activation-environment"
        tool.parent.mkdir()
        tool.write_text("#!/bin/sh\nexit 1\n", encoding="utf-8")
        tool.chmod(0o755)
        self.env["PATH"] = f"{tool.parent}:{self.env['PATH']}"
        self.env.pop("NOTIFY_SOCKET", None)
        return [trial.PROGRAM, "--session"]

    def test_it_starts_all_the_same(self):
        """A person can sign in, and CLI flags answer with the right exit codes."""
        self.assertIn("Ok", self.ask("Version"))
        ver = subprocess.run([trial.PROGRAM, "--version"], capture_output=True, text=True, check=False)
        self.assertEqual(ver.returncode, 0)
        self.assertTrue(ver.stdout.startswith("makiniri "))
        bad = subprocess.run([trial.PROGRAM, "--not-an-option"], capture_output=True, text=True, check=False)
        self.assertEqual(bad.returncode, 2)
        msg = subprocess.run([trial.PROGRAM, "msg", "version"], env=self.env, capture_output=True, text=True, check=False)
        self.assertEqual(msg.returncode, 0)
        self.assertTrue(msg.stdout.strip())
        quiet = subprocess.run(
            [trial.PROGRAM, "msg", "action", "focus-column-left"], env=self.env, capture_output=True, text=True, check=False
        )
        self.assertEqual((quiet.returncode, quiet.stdout), (0, ""))


class NoThemeTests(Edges):
    """A computer without any theme for the pointer."""

    config = 'cursor { xcursor-theme "Nowhere"; }\n'

    def call(self):
        """No folder has one."""
        empty = tempfile.mkdtemp(dir=self.folder.name)
        self.env.update(XDG_DATA_HOME=empty, XDG_DATA_DIRS=empty, XCURSOR_PATH=empty, HOME=empty)
        return super().call()

    def test_there_is_an_arrow(self):
        """Our own: black, with a white edge."""
        with pointer() as go:
            go(0.25, 0.5, press=False)
            words = [sys.executable, str(HERE / "camera.py"), "all", "pointer"]
            shot = self.start(words).communicate(timeout=5)[0].split()
        self.assertIn("ffffff", shot)


if __name__ == "__main__":
    unittest.main()

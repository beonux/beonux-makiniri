#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""A session: what starts with it, what keys do, and how it ends.

Run it like `lock_test.py`. It makes a keyboard with `uinput`, so the test
machine must have no other window manager running.
"""

import json
import os
import pathlib
import socket
import subprocess
import sys
import time
import unittest

import trial
from keyboard import keyboard
from trial import ACCENT, BLACK, HERE, WINDOW, Trial

CONFIG = """
spawn-at-startup "sh" "-c" "env > started"
spawn-at-startup "/no/such/program"
environment { BEONUX_WORD "hello"; HOME null; }
layout { gaps 8; default-column-width { proportion 0.61803; }; }
input { keyboard { xkb { layout "us"; }; }; }
binds {
    Mod+Return { spawn "sh" "-c" "env > opened"; }
    Mod+Q { close-window; }
    Mod+Shift+E { quit; }
    Mod+H { focus-column-left; }
    Mod+L { focus-column-right; }
    Mod+T { spawn "touch" "open-only"; }
    Mod+A { spawn "sh" "-c" "echo a >> many"; }
    Mod+Alt+T repeat=false { spawn "sh" "-c" "echo a >> one"; }
    XF86AudioMute allow-when-locked=true { spawn "sh" "-c" "echo yes > muted"; }
}
"""


class SessionTests(Trial):
    """One session for each test, with a config file of its own."""

    config = CONFIG

    def setUp(self):
        """Start as the service of a session does, with a systemd to tell."""
        self.here = os.getcwd()
        self.addCleanup(os.chdir, self.here)
        super().setUp()
        keys = keyboard()
        self.press = keys.__enter__()
        self.addCleanup(keys.__exit__, None, None, None)

    def call(self):
        """The program with its own folder, D-Bus stand-in and config."""
        folder = pathlib.Path(self.folder.name)
        os.chdir(folder)
        (folder / "config.kdl").write_text(self.config, encoding="utf-8")
        tool = folder / "bin/dbus-update-activation-environment"
        tool.parent.mkdir()
        tool.write_text('#!/bin/sh\nprintf "%s\\n" "$@" > told\n', encoding="utf-8")
        tool.chmod(0o755)
        self.env["PATH"] = f"{tool.parent}:{self.env['PATH']}"
        self.systemd = socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM)
        self.addCleanup(self.systemd.close)
        self.systemd.bind("notify")
        self.systemd.settimeout(5)
        self.env["NOTIFY_SOCKET"] = str(folder / "notify")
        return [trial.PROGRAM, "-c", "config.kdl", "--session"]

    def appears(self, name):
        """The text of a file that a program writes, within two seconds."""
        path = pathlib.Path(self.folder.name, name)
        for _ in range(20):
            if path.exists() and path.stat().st_size:
                return path.read_text(encoding="utf-8")
            time.sleep(0.1)
        return None

    def focused(self):
        """The window that has the focus."""
        windows = self.ask("Windows")["Ok"]["Windows"]
        return next((w["id"] for w in windows if w["is_focused"]), None)

    def becomes(self, wanted):
        """This window gets the focus, within a second."""
        for _ in range(20):
            if self.focused() == wanted:
                return
            time.sleep(0.05)
        self.assertEqual(self.focused(), wanted)

    def test_programs_find_the_session(self):
        """The one that starts with it, the one a key opens, and D-Bus."""
        display = f"WAYLAND_DISPLAY={self.env['WAYLAND_DISPLAY']}"
        self.press("super+return")
        for name in ("started", "opened", "told"):
            text = (self.appears(name) or "").splitlines()
            with self.subTest(name):
                self.assertIn(display, text)
                self.assertIn(f"NIRI_SOCKET={self.env['NIRI_SOCKET']}", text)
                self.assertIn("BEONUX_WORD=hello", text)
                self.assertFalse([line for line in text if line.startswith("HOME=")])
        self.assertEqual(self.systemd.recv(100), b"READY=1")

    def test_keys_move_the_focus_and_close(self):
        """Left, right, and close; a dead end changes nothing."""
        second = self.start(
            [sys.executable, str(HERE / "window.py"), "1e6b52", "2f7c63"]
        )
        second.stdout.readline()
        ids = sorted(w["id"] for w in self.ask("Windows")["Ok"]["Windows"])
        for _ in ids:
            self.press("super+h")
        self.becomes(ids[0])
        self.press("super+l")
        self.becomes(ids[1])
        self.press("super+q")
        for _ in range(20):
            left = [w["id"] for w in self.ask("Windows")["Ok"]["Windows"]]
            if ids[1] not in left:
                break
            time.sleep(0.05)
        self.assertNotIn(ids[1], left)

    def test_a_held_key_goes_on(self):
        """After a moment, until it is let go; but not every key."""
        self.press("super+a", 1.0)
        many = self.appears("many").count("a")
        self.assertIn(many, range(5, 30))
        time.sleep(0.5)
        self.assertLessEqual(self.appears("many").count("a"), many + 1)
        self.press("super+alt+t", 1.0)
        self.assertEqual(self.appears("one"), "a\n")

    def test_a_locked_screen_opens_nothing(self):
        """Only the keys that the config file allows there."""
        locker = self.start([sys.executable, str(HERE / "locker.py"), "5a2d82"])
        self.assertEqual(locker.stdout.readline().strip(), "locked")
        self.press("super+t")
        self.press("super+shift+e")
        self.press("mute")
        self.assertIsNotNone(self.appears("muted"))
        self.assertFalse(os.path.exists("open-only"))
        self.assertIsNone(self.manager.poll())

    def test_the_config_file_is_read_again(self):
        """A new key works at once, and a mistake keeps the old keys."""
        config = pathlib.Path("config.kdl")
        new = 'binds { Mod+T { spawn "sh" "-c" "echo a > again"; }; }'
        for text, seen in ((new, "again"), (new[:-2], "again")):
            config.write_text(text, encoding="utf-8")
            checked = subprocess.run(
                [trial.PROGRAM, "validate", "--config", "config.kdl"],
                capture_output=True, text=True, timeout=5, check=False,
            )  # fmt: skip
            self.assertEqual(checked.returncode == 0, text == new)
            self.assertEqual("×" in checked.stderr, text != new)
            time.sleep(0.5)  # it sees the change by itself
            self.press("super+t")
            self.assertEqual(self.appears(seen), "a\n")
            os.remove(seen)

    def test_a_key_that_does_nothing_is_named(self):
        """The file is good without it, but whoever checks the file is told."""
        lines = "binds {\n Mod+T { close-window; }\n Mod+Y { fly-away; }\n}\n"
        pathlib.Path("keys.kdl").write_text(lines, encoding="utf-8")
        checked = subprocess.run(
            [trial.PROGRAM, "validate", "-c", "keys.kdl"],
            capture_output=True, text=True, timeout=5, check=False,
        )  # fmt: skip
        self.assertEqual((checked.returncode, checked.stderr), (0, ""))
        (said,) = checked.stdout.splitlines()
        self.assertIn("Mod+Y", said)

    def test_a_file_it_includes_is_read_again(self):
        """Also one that was not there, and a screen keeps what it was asked."""
        config, more = pathlib.Path("config.kdl"), pathlib.Path("more/keys.kdl")
        config.write_text(CONFIG + 'include "more/keys.kdl"\n', encoding="utf-8")
        time.sleep(0.5)
        (name,) = self.ask("Outputs")["Ok"]["Outputs"]
        self.ask({"Output": {"output": name, "action": {"Scale": {"scale": {"Specific": 2}}}}})
        for word in ("one", "two"):
            more.parent.mkdir(exist_ok=True)
            time.sleep(0.5 if word == "one" else 0)
            fresh = pathlib.Path("more/new")
            keys = 'binds { Mod+T { spawn "sh" "-c" "echo a > ' + word + '-more"; }; }'
            fresh.write_text(keys, encoding="utf-8")
            fresh.rename(more)  # as editors save
            time.sleep(0.5)
            self.press("super+t")
            self.assertIsNotNone(self.appears(f"{word}-more"))
        (_, screen), = self.ask("Outputs")["Ok"]["Outputs"].items()
        self.assertEqual(screen["logical"]["scale"], 2.0)

    def test_a_window_takes_the_golden_share(self):
        """Of the screen, less the gap on each side."""
        _, screen = next(iter(self.ask("Outputs")["Ok"]["Outputs"].items()))
        size = self.ask("Windows")["Ok"]["Windows"][0]["layout"]["window_size"]
        wide = screen["logical"]["width"]
        self.assertAlmostEqual(size[0], 0.61803 * (wide - 8) - 8, delta=1)

    def test_a_window_fills_the_screen(self):
        """No bar, no ring and no gap around it; and back."""
        for _ in range(2):
            self.assertEqual(self.act("FullscreenWindow", id=None), {"Ok": "Handled"})
            self.sees(WINDOW)
            self.act("FullscreenWindow", id=1)
            self.sees(BLACK, WINDOW, ACCENT)

    def test_a_screen_takes_another_size_and_scale(self):
        """Asked for by a program, and then left to us again."""
        name, before = next(iter(self.ask("Outputs")["Ok"]["Outputs"].items()))
        wide = before["logical"]["width"]
        for words, width in (("mode 800x600", 800), ("scale 2", 400),
                             ("mode 1x1", wide // 2), ("scale auto", wide)):  # fmt: skip
            done = subprocess.run(
                [trial.PROGRAM, "msg", "output", name, *words.split()],
                env=self.env, capture_output=True, text=True, timeout=5, check=True,
            )  # fmt: skip
            self.assertEqual(done.stdout, '"Applied"\n')
            now = self.ask("Outputs")["Ok"]["Outputs"][name]["logical"]["width"]
            self.assertEqual(now, width, words)
            self.sees(BLACK, WINDOW, ACCENT, corner=48)

    def test_it_answers_and_ends(self):
        """A request from the command line, and the end by a key."""
        asked = subprocess.run(
            [trial.PROGRAM, "msg", "--json", "windows"],
            env=self.env, capture_output=True, text=True, timeout=5, check=True,
        )  # fmt: skip
        self.assertEqual(len(json.loads(asked.stdout)), 1)
        self.press("super+shift+e")
        self.assertEqual(self.manager.wait(5), 0)


class BrokenConfigTests(SessionTests):
    """A config file with a mistake still lets a person in."""

    config = 'binds { Mod+T { spawn "touch"'
    test_programs_find_the_session = None
    test_keys_move_the_focus_and_close = None
    test_a_locked_screen_opens_nothing = None
    test_a_held_key_goes_on = None
    test_the_config_file_is_read_again = None
    test_a_screen_takes_another_size_and_scale = None
    test_a_window_fills_the_screen = None
    test_a_window_takes_the_golden_share = None
    test_it_answers_and_ends = None

    def test_the_window_is_there_and_requests_are_answered(self):
        """The window of the test is there, and requests are answered."""
        self.assertIn("Ok", self.ask("Version"))


if __name__ == "__main__":
    unittest.main()

#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""When an agent sees the desktop, what it sees, and how a person stops it.

Run it as `session_test.py` is run. It takes about forty seconds.
"""

import json
import os
import pathlib
import socket
import struct
import sys
import time
import unittest
import zlib

import trial
from keyboard import glass, keyboard, pointer
from trial import BLACK, HERE, WINDOW, Trial

SECRET, OTHER = "org.beonux.Secret", (0x5A, 0x2D, 0x82)
ON = f"""
agents "ask"
window-rule {{ match app-id="^{SECRET.replace(".", chr(92) * 2 + ".")}$"; block-out-from "screen-capture"; }}
"""


def colours(path):
    """Width, height and colours of a picture. Every pixel must be covered or clear."""
    data, parts = pathlib.Path(path).read_bytes()[8:], {}
    while data:
        size, name = struct.unpack(">I4s", data[:8])
        parts[name] = data[8 : 8 + size]
        data = data[12 + size :]
    width, height = struct.unpack(">II", parts[b"IHDR"][:8])
    rows = zlib.decompress(parts[b"IDAT"])
    pixels = b"".join(rows[at + 1 : at + 1 + width * 4] for at in range(0, len(rows), width * 4 + 1))
    return width, height, {tuple(pixels[at : at + 3]) for at in range(0, len(pixels), 4)}


class Connection:
    """One program that stays connected. News and answers come apart."""

    def __init__(self, test):
        self.socket = socket.socket(socket.AF_UNIX)
        test.addCleanup(self.socket.close)
        self.socket.connect(test.env["NIRI_SOCKET"])
        self.socket.settimeout(3)
        self.lines, self.news = self.socket.makefile(), []

    def ask(self, request):
        """The answer: what is Ok, or the first word of the refusal."""
        said = self.ask_plainly({"BeonuxAgent": request})
        return said["Ok"] if "Ok" in said else said["Err"].partition(":")[0]

    def ask_for_tool(self, request):
        """The same about the call of a tool."""
        said = self.ask_plainly({"BeonuxTool": request})
        return said["Ok"] if "Ok" in said else said["Err"].partition(":")[0]

    def ask_plainly(self, request):
        """The answer to a request that any program may make."""
        self.socket.sendall(json.dumps(request).encode() + b"\n")
        while True:
            said = json.loads(self.lines.readline())
            if "BeonuxAgentState" not in said:
                return said
            self.news.append(said["BeonuxAgentState"])

    def until(self, state):
        """The news that the permission stands like this."""
        while not self.news or self.news[-1]["state"] != state:
            self.news.append(json.loads(self.lines.readline())["BeonuxAgentState"])
        return self.news[-1]

    def begin(self, name="Codex", use=False):
        """Ask for the permission, to see or to use the desktop."""
        return self.ask({"Ask": {"name": name, "use": use}})

    def see(self, window=None, largest=1568):
        """Ask for a picture."""
        return self.ask({"See": {"window": window, "largest": largest}})


class Agents(Trial):
    """One window, and a config file that lets agents ask."""

    setup = ON

    def call(self):
        """With this file."""
        self.config = pathlib.Path(self.folder.name) / "config.kdl"
        self.config.write_text(self.setup, encoding="utf-8")
        return [trial.PROGRAM, "-c", str(self.config)]

    def question(self, *more):
        """A program that shows the question at the top, and passes on what it is given."""
        shown = self.start([sys.executable, str(HERE / "guest.py"), "agent", *more])
        self.assertEqual(shown.stdout.readline(), "ready\n")
        time.sleep(1.2)
        return shown

    @staticmethod
    def through(shown, request):
        """What that program is answered: Ok, or the word."""
        print(json.dumps({"BeonuxAgent": request}), file=shown.stdin, flush=True)
        said = json.loads(shown.stdout.readline())
        return "Ok" if "Ok" in said else said["Err"].partition(":")[0]

    def allowed(self, go, asks=False, may=False):
        """An agent that a person let work, and the program with the Stop button."""
        agent = Connection(self)
        self.assertEqual(agent.begin(use=asks), "Handled")
        shown = self.question()
        go(0.5, 0.03)
        time.sleep(0.2)
        answer = {"serial": self.serial(), "yes": True, "use": may}
        self.assertEqual(self.through(shown, {"Answer": answer}), "Ok")
        agent.until("working")
        return agent, shown

    def serial(self):
        """The number of the question there is, as the shell hears it."""
        return self.told()["serial"]

    def noted(self):
        """The lines of the file, each in its parts."""
        text = (pathlib.Path(self.folder.name) / "beonux/agents.tsv").read_text(encoding="utf-8")
        return [line.split("\t") for line in text.splitlines()]

    def told(self):
        """What a shell that begins to listen hears of the agent."""
        with socket.socket(socket.AF_UNIX) as shell:
            shell.connect(self.env["NIRI_SOCKET"])
            shell.settimeout(3)
            shell.sendall(b'"EventStream"\n')
            for line in shell.makefile():
                if "BeonuxAgentChanged" in line:
                    return json.loads(line)["BeonuxAgentChanged"]["agent"]


class NotedTests(Agents):
    """What a person can read later of what agents did."""

    def test_an_agent_that_got_no_yes_is_noted_too(self):
        """With nothing that it did, as it did nothing."""
        agent = Connection(self)
        self.assertEqual(agent.begin("Claude Code"), "Handled")
        shown = self.question()
        answer = {"serial": self.serial(), "yes": False, "use": False}
        self.assertEqual(self.through(shown, {"Answer": answer}), "Ok")
        agent.until("ended")
        self.assertEqual([line[2:] for line in self.noted()], [["refused", "look", "0", "0", "0", "Claude Code", ""]])


class QuestionTests(Agents):
    """Nothing but a person says yes."""

    def test_an_agent_sees_nothing_before_a_person_says_yes(self):
        """It is told how things stand, and the shell what to ask."""
        agent = Connection(self)
        self.assertEqual(agent.see(), "not_granted")
        self.assertEqual(agent.begin("Claude\u202e Code"), "Handled")
        agent.until("asked")
        self.assertEqual((agent.see(), agent.ask("Windows")), ("asking", "asking"))
        told = self.told()
        self.assertEqual((told["name"], told["state"], told["use"]), ("Claude Code", "asked", False))
        self.assertEqual(told["program"], os.readlink(f"/proc/{os.getppid()}/exe"))
        self.assertEqual(Connection(self).begin(), "busy")

    def test_no_program_answers_for_the_person(self):
        """Neither the agent, nor the program with the question without a press, nor with an early one."""
        agent = Connection(self)
        agent.begin()
        yes = {"Answer": {"serial": 1, "yes": True}}
        self.assertEqual(agent.ask(yes), "not_granted")
        with pointer() as go:
            shown = self.start([sys.executable, str(HERE / "guest.py"), "agent"])
            shown.stdout.readline()
            go(0.5, 0.03)
            time.sleep(0.1)
            self.assertEqual(self.through(shown, yes), "not_granted", "nobody reads so fast")
            time.sleep(1.1)
            self.assertEqual(self.through(shown, yes), "not_granted", "no press")
            go(0.5, 0.5)
            time.sleep(0.1)
            self.assertEqual(self.through(shown, yes), "not_granted", "a press on the window")
            go(0.5, 0.03)
            time.sleep(0.1)
            self.assertEqual(agent.ask(yes), "not_granted", "it was not the agent that drew the question")
            self.assertEqual(self.through(shown, {"Answer": {"serial": 9, "yes": True}}), "not_granted", "another one")
            self.assertEqual(self.through(shown, yes), "Ok")
        agent.until("working")

    def test_a_finger_and_the_return_key_say_yes_too(self):
        """Each on the question."""
        for how in ("finger", "keys"):
            with self.subTest(how), keyboard() as press, glass() as tap:
                agent = Connection(self)
                self.assertEqual(agent.begin(), "Handled")
                shown = self.question(*["keys"] * (how == "keys"))
                if how == "keys":
                    press("return")
                else:
                    tap(0.5, 0.03)
                time.sleep(0.2)
                self.assertEqual(self.through(shown, {"Answer": {"serial": self.serial(), "yes": True}}), "Ok")
                agent.until("working")
                self.assertEqual(agent.ask("End"), "Handled")
                self.assertEqual(agent.until("ended")["why"], "gone")
                shown.kill()
                time.sleep(0.3)

    def test_after_a_no_nobody_asks_again(self):
        """This agent never, and another one not at once."""
        agent = Connection(self)
        agent.begin()
        self.assertEqual(Connection(self).ask({"Answer": {"serial": 1, "yes": False}}), "Handled")
        self.assertEqual(agent.until("ended")["why"], "refused")
        self.assertEqual((agent.begin(), agent.see()), ("refused", "refused"))
        self.assertEqual(Connection(self).begin(), "refused")
        self.assertIsNone(self.told())

    def test_agents_ask_only_when_the_person_lets_them(self):
        """Without the line in the config file, and when it goes away."""
        with pointer() as go:
            agent, _ = self.allowed(go)
            self.config.write_text("", encoding="utf-8")
            self.assertEqual(agent.until("ended")["why"], "stopped")
        self.assertEqual(Connection(self).begin(), "off")


class SightTests(Agents):
    """What is on a picture."""

    def test_a_picture_shows_windows_and_no_part_of_the_shell(self):
        """Neither a bar, nor the question, which lies in front of all, is on it."""
        with pointer() as go:
            agent, _ = self.allowed(go)
            picture = agent.see()["Picture"]
            self.assertEqual(os.stat(picture["path"]).st_mode & 0o777, 0o600)
            width, height, seen = colours(picture["path"])
            self.assertEqual((width, height), (picture["width"], picture["height"]))
            self.assertLessEqual(max(width, height), 1568)
            self.assertIn(WINDOW, seen)
            self.assertIn(BLACK, seen)
            self.assertIn(bytes(OTHER), trial.colours(self.card), "the person sees the question")
            self.assertNotIn(OTHER, seen)
            bar = self.start([sys.executable, str(HERE / "guest.py"), "bar"])
            self.assertEqual(bar.stdout.readline(), "ready\n")
            self.assertNotIn(OTHER, colours(agent.see()["Picture"]["path"])[2])
            small = agent.see(window=1, largest=300)["Picture"]
            self.assertEqual(max(small["width"], small["height"]), 300)
            self.assertIn(WINDOW, colours(small["path"])[2])
            self.assertFalse(os.path.exists(picture["path"]), "only the newest one is kept")
            agent.ask("End")
            self.assertFalse(os.path.exists(small["path"]))

    def test_a_private_window_is_not_there(self):
        """Neither on a picture, nor alone, nor in the list."""
        self.env["APP"] = SECRET
        self.start([sys.executable, str(HERE / "window.py"), "337755"]).stdout.readline()
        time.sleep(0.5)
        with pointer() as go:
            agent, _ = self.allowed(go)
            self.assertIn(bytes((0x33, 0x77, 0x55)), trial.colours(self.card), "the person sees it")
            self.assertNotIn((0x33, 0x77, 0x55), colours(agent.see()["Picture"]["path"])[2])
            self.assertEqual((agent.see(window=2), agent.see(window=99), agent.see(window=2**40)), ("no_window",) * 3)
            windows = agent.ask("Windows")["Windows"]
            self.assertEqual([w["id"] for w in windows], [1])
            watcher = Connection(self)
            watcher.ask("Windows")
            self.assertEqual(watcher.ask_plainly("EventStream"), {"Ok": "Handled"})
            extra = self.start([sys.executable, str(HERE / "window.py"), "2d5a82"])
            extra.stdout.readline()
            self.act("FocusColumnRight")
            time.sleep(0.2)


class StopTests(Agents):
    """The person comes first."""

    def test_a_touch_pauses_until_the_person_says_go_on(self):
        """Any device does it. Time alone changes nothing, and nobody else resumes."""
        with pointer() as go, keyboard() as press:
            agent, shown = self.allowed(go)
            press("a")
            agent.until("paused")
            self.assertEqual((agent.see(), agent.ask("Windows")), ("paused", "paused"))
            time.sleep(1.5)
            self.assertEqual(agent.see(), "paused")
            self.assertEqual((agent.ask("Resume"), self.through(shown, "Resume")), ("not_granted", "not_granted"))
            go(0.5, 0.03)
            time.sleep(0.1)
            self.assertEqual(self.through(shown, "Resume"), "Ok")
            self.assertEqual(agent.see(), "paused", "the hand still moves")
            agent.until("working")
            self.assertIn("Picture", agent.see())
            go(0.4, 0.4, press=False)
            agent.until("paused")
            self.assertEqual(agent.see(), "paused")

    def test_the_person_stops_it_with_a_key_or_the_button(self):
        """Super, Alt and Escape work in every app. After that it cannot ask again."""
        with pointer() as go, keyboard() as press:
            agent, _ = self.allowed(go)
            press("super+alt+esc")
            self.assertEqual(agent.until("ended")["why"], "stopped")
            self.assertEqual((agent.see(), agent.begin()), ("stopped", "stopped"))

    def test_without_a_stop_button_there_is_no_agent(self):
        """The program that showed it is gone."""
        with pointer() as go:
            agent, shown = self.allowed(go)
            shown.kill()
            self.assertEqual(agent.until("ended")["why"], "stopped")

    def test_anyone_can_stop_it(self):
        """That only takes away."""
        with pointer() as go:
            agent, _ = self.allowed(go)
            self.assertEqual(Connection(self).ask("End"), "Handled")
            self.assertIn("Picture", agent.see(), "another agent ends only its own")
            self.assertEqual(Connection(self).ask("Stop"), "Handled")
            self.assertEqual(agent.until("ended")["why"], "stopped")
            self.assertEqual(Connection(self).ask("Stop"), "Handled", "stopping again is a no-op")
            lock = self.start([sys.executable, str(HERE / "locker.py"), "203040"])
            self.assertEqual(lock.stdout.readline().strip(), "locked")
            self.assertEqual(Connection(self).begin(), "locked")
            lock.communicate("unlock\n")

    def test_the_lock_ends_what_an_agent_may(self):
        """After it, a new question is needed."""
        with pointer() as go:
            agent, _ = self.allowed(go)
            locker = self.start([sys.executable, str(HERE / "locker.py"), "112233"])
            self.assertEqual(agent.until("ended")["why"], "locked")
            self.assertEqual((agent.see(), agent.begin()), ("not_granted", "locked"))
            locker.kill()

    def test_an_agent_that_is_gone_leaves_nothing(self):
        """The shell hears of it, and the next one may ask."""
        with pointer() as go:
            agent, _ = self.allowed(go)
            path = agent.see()["Picture"]["path"]
            agent.lines.close()
            agent.socket.close()
            time.sleep(0.3)
            self.assertIsNone(self.told())
            self.assertFalse(os.path.exists(path))
            self.assertEqual(Connection(self).begin(), "Handled")


if __name__ == "__main__":
    unittest.main()

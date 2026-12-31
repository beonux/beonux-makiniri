#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""When an agent may call a tool: only after a person said so, on the question.

Run it as `session_test.py` is run. It takes about twenty seconds.
"""

import json
import socket
import sys
import time
import unittest

from agent_test import Agents, Connection
from keyboard import glass, keyboard, pointer
from trial import HERE

CALL = {"server": "files", "agent": "Codex", "tool": "read_file", "about": "path: ~/notes.txt"}


class ToolTests(Agents):
    """A guard asks, and a program shows the question."""

    def asks(self):
        """A guard whose question is open."""
        guard = Connection(self)
        self.assertEqual(guard.ask_for_tool({"Ask": CALL}), "Handled")
        return guard

    def shows(self, *more):
        """The program with the question, once nobody could have pressed too early."""
        shown = self.start([sys.executable, str(HERE / "guest.py"), "tool", *more])
        self.assertEqual(shown.stdout.readline(), "ready\n")
        time.sleep(1.2)
        return shown

    def open_question(self):
        """What a shell that begins to listen hears of the question."""
        with socket.socket(socket.AF_UNIX) as shell:
            shell.connect(self.env["NIRI_SOCKET"])
            shell.settimeout(3)
            shell.sendall(b'"EventStream"\n')
            for line in shell.makefile():
                if "BeonuxToolChanged" in line:
                    return json.loads(line)["BeonuxToolChanged"]["question"]

    @staticmethod
    def says(shown, said, serial):
        """What the program with the question is answered: Ok, or the word."""
        print(json.dumps({"BeonuxTool": {"Answer": {"serial": serial, "said": said}}}), file=shown.stdin, flush=True)
        answer = json.loads(shown.stdout.readline())
        return "Ok" if "Ok" in answer else answer["Err"].partition(":")[0]

    @staticmethod
    def hears(guard):
        """The word that the guard is told."""
        return json.loads(guard.lines.readline())["BeonuxToolAnswered"]["said"]

    def test_no_program_allows_a_tool(self):
        """Neither the guard, nor the program with the question without a press on it."""
        guard = self.asks()
        self.assertEqual({**CALL, "serial": 1}, self.open_question())
        yes = {"Answer": {"serial": 1, "said": "once"}}
        with pointer() as go:
            shown = self.start([sys.executable, str(HERE / "guest.py"), "tool"])
            shown.stdout.readline()
            go(0.5, 0.03)
            time.sleep(0.1)
            self.assertEqual(self.says(shown, "once", 1), "not_granted", "nobody reads so fast")
            time.sleep(1.2)
            self.assertEqual(self.says(shown, "session", 1), "not_granted", "no press")
            go(0.5, 0.5)
            time.sleep(0.1)
            self.assertEqual(self.says(shown, "once", 1), "not_granted", "a press on the window")
            go(0.5, 0.03)
            time.sleep(0.1)
            self.assertEqual(Connection(self).ask_for_tool(yes), "not_granted", "another program")
            self.assertEqual(self.says(shown, "once", 9), "not_granted", "another question")
            self.assertEqual(self.says(shown, "once", 1), "Ok")
        self.assertEqual(self.hears(guard), "once")
        self.assertIsNone(self.open_question())

    def test_a_finger_and_the_return_key_allow_a_tool_too(self):
        """Each on the question."""
        for serial, how in enumerate(("finger", "keys"), 1):
            with self.subTest(how), keyboard() as press, glass() as tap:
                guard = self.asks()
                shown = self.shows(*["keys"] * (how == "keys"))
                if how == "keys":
                    press("return")
                else:
                    tap(0.5, 0.03)
                time.sleep(0.2)
                self.assertEqual(self.says(shown, "session", serial), "Ok")
                self.assertEqual(self.hears(guard), "session")
                shown.kill()
                time.sleep(0.3)

    def test_a_no_to_a_tool_needs_no_press(self):
        """It only takes away. The next call is a new question."""
        guard = self.asks()
        self.assertEqual(Connection(self).ask_for_tool({"Answer": {"serial": 1, "said": "no"}}), "Handled")
        self.assertEqual(self.hears(guard), "no")
        self.assertEqual(guard.ask_for_tool({"Ask": CALL}), "Handled")

    def test_there_is_one_question_at_a_time(self):
        """About a tool or about the desktop, so that nobody presses on one and means the other."""
        guard = self.asks()
        self.assertEqual(Connection(self).ask_for_tool({"Ask": CALL}), "busy")
        self.assertEqual(Connection(self).begin(), "busy")
        guard.lines.close()
        guard.socket.close()
        time.sleep(0.3)
        self.assertIsNone(self.open_question(), "the guard is gone")
        self.assertEqual(Connection(self).begin(), "Handled")
        self.assertEqual(Connection(self).ask_for_tool({"Ask": CALL}), "busy")

    def test_a_press_on_the_question_of_an_agent_allows_no_tool(self):
        """Each question has a name of its own."""
        guard = self.asks()
        shown = Agents.question(self)
        with pointer() as go:
            go(0.5, 0.03)
            time.sleep(0.2)
            self.assertEqual(self.says(shown, "once", 1), "not_granted")
        self.assertEqual({**CALL, "serial": 1}, self.open_question())
        self.assertIsNotNone(guard)

    def test_a_locked_screen_asks_nothing_about_tools(self):
        """The open question ends without an answer, and an agent never hears of one."""
        guard = self.asks()
        locker = self.start([sys.executable, str(HERE / "locker.py"), "112233"])
        self.assertIsNone(self.hears(guard))
        self.assertEqual(guard.ask_for_tool({"Ask": CALL}), "locked")
        locker.kill()


if __name__ == "__main__":
    unittest.main()

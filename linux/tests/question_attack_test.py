#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""Presses that a person did not mean as a yes, and an agent that does not stop asking.

Run it as `session_test.py` is run. It takes about twenty seconds.
"""

import sys
import time
import unittest

import screen
from agent_test import Connection
from guest import COLOUR
from keyboard import pointer
from tool_test import CALL
from tool_test import ToolTests as Tools
from trial import HERE


class QuestionAttacks(Tools):
    """Only the new tests."""

    def test_a_press_in_the_first_second_never_counts(self):
        """Not even when its answer comes after that second."""
        self.asks()
        with pointer() as go:
            shown = self.start([sys.executable, str(HERE / "guest.py"), "tool"])
            shown.stdout.readline()
            time.sleep(0.4)
            go(0.5, 0.03)
            time.sleep(0.8)
            self.assertEqual(self.says(shown, "once", 1), "not_granted")

    def test_the_press_that_wakes_the_screen_allows_nothing(self):
        """Nobody has read a question on a dark screen."""
        with pointer() as go:
            self.act("PowerOffMonitors")
            self.asks()
            shown = self.shows()
            go(0.5, 0.03)
            time.sleep(0.1)
            self.assertEqual(self.says(shown, "once", 1), "not_granted")

    def test_nobody_covers_a_question(self):
        """A stranger that lets presses through lies behind it: what the person presses is what they see."""
        self.asks()
        shown = self.shows()
        cover = self.start([sys.executable, str(HERE / "cover_guest.py"), "cover"])
        self.assertEqual(cover.stdout.readline(), "ready\n")
        time.sleep(0.3)
        width, height, pixels = screen.grab(self.card)
        at = 3 * (int(height * 0.03) * width + width // 2)
        self.assertEqual(pixels[at : at + 3], COLOUR.to_bytes(3, "big"))
        with pointer() as go:
            go(0.5, 0.03)
            time.sleep(0.1)
            self.assertEqual(self.says(shown, "once", 1), "Ok")

    def test_a_question_without_a_picture_is_not_read(self):
        """The second begins with the first picture."""
        self.asks()
        with pointer() as go:
            shown = self.start([sys.executable, str(HERE / "cover_guest.py"), "late"])
            self.assertEqual(shown.stdout.readline(), "ready\n")
            go(0.5, 0.5)
            time.sleep(0.1)
            self.assertEqual(self.says(shown, "once", 1), "not_granted")

    def test_a_yes_to_a_tool_takes_no_desktop_back(self):
        """The hand came down on the question, so the agent that worked goes on once that hand rests."""
        with pointer() as go:
            agent, _ = self.allowed(go)
            self.asks()
            shown = self.shows()
            go(0.5, 0.03)
            time.sleep(0.1)
            self.assertEqual(self.says(shown, "once", 1), "Ok")
            agent.until("paused")
            agent.until("working")
            self.assertIn("Picture", agent.see())
            go(0.4, 0.4, press=False)
            agent.until("paused")

    def test_after_three_noes_there_is_a_pause(self):
        """An agent that goes on asking would keep a person from working. A no that nobody pressed does not count."""
        for serial in range(1, 5):
            guard = self.asks()
            Connection(self).ask_for_tool({"Answer": {"serial": serial, "said": "no"}})
            self.assertEqual(self.hears(guard), "no")
        shown = self.shows()
        with pointer() as go:
            for serial in range(5, 8):
                guard = self.asks()
                go(0.5, 0.03)
                time.sleep(0.1)
                self.assertEqual(self.says(shown, "no", serial), "Ok")
                self.assertEqual(self.hears(guard), "no")
        self.assertEqual(Connection(self).ask_for_tool({"Ask": CALL}), "refused")
        self.assertIsNone(self.open_question())


def load_tests(loader, _tests, _pattern):
    """Leave out the ones that are inherited."""
    names = [name for name in vars(QuestionAttacks) if name.startswith("test_")]
    return unittest.TestSuite(map(QuestionAttacks, names))


if __name__ == "__main__":
    unittest.main()

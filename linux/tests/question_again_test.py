#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""More presses that a person did not mean as a yes: on the last question, below a picture, or from far away.

Run it as `session_test.py` is run. It takes about twenty seconds.
"""

import select
import sys
import time
import unittest

import screen
from console_test import ACTIVE, ConsoleTests
from guest import COLOUR
from keyboard import pointer
from tool_test import ToolTests as Tools
from trial import HERE


class QuestionAgain(Tools):
    """Only the new tests."""

    def top(self):
        """The colour in the middle of the upper edge, where a question lies."""
        width, height, pixels = screen.grab(self.card)
        at = 3 * (int(height * 0.03) * width + width // 2)
        return pixels[at : at + 3]

    def test_a_press_on_one_question_allows_no_other(self):
        """The person pressed on the first. The second came a moment later, under the same name."""
        self.asks()
        shown = self.shows()
        with pointer() as go:
            go(0.5, 0.03)
            time.sleep(0.1)
            self.assertEqual(self.says(shown, "no", 1), "Ok")
            second = self.asks()
            self.assertEqual(self.says(shown, "once", 2), "not_granted")
            self.assertIsNotNone(second)

    def test_no_pointer_of_an_app_covers_a_question(self):
        """The pointer rests on a window while the person uses a finger or the keys."""
        app = self.start([sys.executable, str(HERE / "cursor_guest.py")])
        self.assertEqual(app.stdout.readline(), "open\n")
        time.sleep(0.5)
        with pointer() as go:
            for place in (0.1, 0.3, 0.5, 0.7, 0.9):
                go(place, 0.5, press=False)
                if select.select([app.stdout], [], [], 0.5)[0]:
                    break
            self.assertEqual(app.stdout.readline(), "ready\n")
            time.sleep(0.3)
            self.assertEqual(self.top(), (0x00C000).to_bytes(3, "big"), "the picture is that large")
            guard, shown = self.asks(), self.shows()
            self.assertEqual(self.top(), COLOUR.to_bytes(3, "big"))
            self.assertIsNotNone((guard, shown))

    def test_a_yes_to_a_tool_starts_no_agent_that_the_person_paused(self):
        """While the question was open they went back to their window and used it."""
        with pointer() as go:
            agent, _ = self.allowed(go)
            self.asks()
            shown = self.shows()
            go(0.4, 0.5)
            agent.until("paused")
            time.sleep(1.5)
            go(0.5, 0.03)
            time.sleep(0.1)
            self.assertEqual(self.says(shown, "once", 1), "Ok")
            time.sleep(1.5)
            self.assertEqual(agent.see(), "paused")


@unittest.skipUnless(ACTIVE.exists(), "no consoles here")
class FromAnotherConsole(Tools):
    """The person was on another console while the question came."""

    console, go_to = ConsoleTests.console, ConsoleTests.go

    def test_a_question_is_not_read_from_another_console(self):
        """Nobody can read it there."""
        ours = ACTIVE.read_text().strip()
        with pointer() as go:
            self.go_to(f"tty{int(ours.removeprefix('tty')) + 1}")
            try:
                guard = self.asks()
                shown = self.shows()
            finally:
                self.go_to(ours)
            time.sleep(0.3)
            go(0.5, 0.03)
            time.sleep(0.1)
            self.assertEqual(self.says(shown, "once", 1), "not_granted")
            self.assertIsNotNone(guard)


def load_tests(_loader, _tests, _pattern):
    """Leave out the ones that are inherited."""
    kinds = (QuestionAgain, FromAnotherConsole)
    return unittest.TestSuite(kind(name) for kind in kinds for name in vars(kind) if name.startswith("test_"))


if __name__ == "__main__":
    unittest.main()

#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""A panel in which a person types, such as the notepad of the desktop: it
has the keys once it is there, and the window has them again after it.

Run it as `session_test.py` is run. It takes about five seconds.
"""

import sys
import time
import unittest

from edges import Edges
from keyboard import keyboard
from locker import paint
from trial import HERE

BOTTOM, TOP, ALONG_THE_TOP = 1, 2, 1 | 4 | 8
NO_KEYS, WHEN_ASKED = 0, 2
ENTER, LEAVE, KEY = 1, 2, 3


class PanelTests(Edges):
    """The first window has the keys, and a panel opens."""

    config = "input { keyboard { repeat-rate 0; }; }\n"

    def setUp(self):
        """A program that listens to the keyboard."""
        super().setUp()
        self.press = self.use(keyboard())
        self.panel = self.program()
        self.keys = self.panel.new()
        self.panel.send(self.panel.seat, 1, self.keys)
        self.panel.look()

    def window(self, colour):
        """Another window, which gets the keys as it opens."""
        window = self.start([sys.executable, str(HERE / "window.py"), f"{colour:06x}"])
        window.stdout.readline()
        time.sleep(0.3)
        return window

    def heard(self, code):
        """How often the keyboard told the panel this."""
        return sum(event[:2] == (self.keys, code) for event in self.panel.heard)

    def types(self):
        """One letter, and whether the panel has got it."""
        before = self.heard(KEY)
        self.press("a")
        self.panel.look()
        return self.heard(KEY) > before

    def test_a_panel_gets_the_letters_as_soon_as_it_opens(self):
        """Nobody clicked it. The notepad showed a cursor, and the letters went to the window behind."""
        surface = self.bar(self.panel, TOP, ALONG_THE_TOP, 200, WHEN_ASKED)
        self.assertTrue(self.types())
        self.panel.send(surface, 1, 0, 0, 0)
        self.panel.send(surface, 6)
        self.panel.look()
        self.assertEqual(self.heard(LEAVE), 1, "it is closed")
        self.assertFalse(self.types())

    def test_a_panel_that_opens_again_gets_them_again(self):
        """The second time as the first."""
        surface = self.bar(self.panel, TOP, ALONG_THE_TOP, 200, WHEN_ASKED)
        self.panel.send(surface, 1, 0, 0, 0)
        self.panel.send(surface, 6)
        self.panel.look()
        self.assertFalse(self.types())
        self.bar(self.panel, TOP, ALONG_THE_TOP, 200, WHEN_ASKED)
        self.assertEqual(self.heard(ENTER), 2)
        self.assertTrue(self.types())

    def test_a_panel_takes_the_keys_only_when_it_opens(self):
        """A person goes to a window with a shortcut. The panel draws again, and the letters stay in the window."""
        other = self.window(0x1E6B52)
        surface = self.bar(self.panel, TOP, ALONG_THE_TOP, 200, WHEN_ASKED)
        self.assertTrue(self.types())
        self.act("FocusColumnLeft")
        self.panel.look()
        self.assertEqual((self.heard(ENTER), self.heard(LEAVE)), (1, 1))
        paint(self.panel, self.panel.shm, surface, (1024, 200), 0x2E86C1)
        self.panel.look()
        self.assertFalse(self.types())
        self.assertIsNone(other.poll())

    def test_a_window_that_closes_behind_a_panel_leaves_it_the_keys(self):
        """The person goes on writing. A new window does get them."""
        other = self.window(0x1E6B52)
        self.bar(self.panel, TOP, ALONG_THE_TOP, 200, WHEN_ASKED)
        other.kill()
        self.panel.look(1)
        self.assertTrue(self.types())
        self.window(0x203040)
        self.panel.look()
        self.assertFalse(self.types())

    def test_what_lies_behind_the_windows_takes_no_keys(self):
        """Nor does a bar that wants none."""
        self.bar(self.panel, BOTTOM, ALONG_THE_TOP, 40, WHEN_ASKED)
        self.bar(self.panel, TOP, ALONG_THE_TOP, 40, NO_KEYS)
        self.assertEqual(self.heard(ENTER), 0)
        self.assertFalse(self.types())


if __name__ == "__main__":
    unittest.main()

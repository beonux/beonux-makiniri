#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""What a program asks for its own window, as GTK and Qt programs do.

Run it as `session_test.py` is run. It takes about fifteen seconds.
"""

import sys
import time
import unittest

import screen
from guest import COLOUR, EDGES
from keyboard import glass, pointer
from trial import HERE, Trial

MAXIMIZED, FULL = "1", "2"


class AskTests(Trial):
    """One program beside the first window, which is number 1."""

    def setUp(self):
        """It has the focus and says its states."""
        super().setUp()
        self.ready("asks")

    def ready(self, *words):
        """Start it with these words."""
        self.guest = self.start([sys.executable, str(HERE / "guest.py"), *words])
        time.sleep(0.6)

    def wish(self, words):
        """It asks, and then the desktop says how it is."""
        print(words, file=self.guest.stdin, flush=True)
        time.sleep(0.5)
        return self.window()

    def window(self, number=2):
        """What the desktop knows of it, or None when it is gone."""
        windows = self.ask("Windows")["Ok"]["Windows"]
        return next((w for w in windows if w["id"] == number), None)

    def size(self):
        """Its width and its height."""
        return self.window()["layout"]["window_size"]

    def states(self):
        """What the program was told of itself, the last time."""
        self.guest.kill()
        said = [line.split()[1:] for line in self.guest.stdout if line.startswith("states")]
        return [now for now, before in zip(said, [None, *said]) if now != before]

    def test_it_is_as_wide_as_it_asked(self):
        """Twice the same is not back again, and it is told each time."""
        own = self.size()
        first, again, back, still = (self.wish(words)["layout"]["window_size"][0] for words in ("wide", "wide", "own", "own"))
        self.assertGreater(first, own[0] * 1.5)
        self.assertEqual((again, still), (first, back))
        self.assertAlmostEqual(back, own[0], delta=1)
        self.assertEqual(self.states(), [[], [MAXIMIZED], []])

    def test_it_fills_the_screen_and_gives_it_back(self):
        """A film does."""
        own = self.size()
        full = self.wish("full")["layout"]["window_size"]
        (output,) = self.ask("Outputs")["Ok"]["Outputs"].values()
        self.assertEqual(full, [output["logical"]["width"], output["logical"]["height"]])
        self.assertEqual(self.wish("window")["layout"]["window_size"], own)
        self.assertEqual(self.states(), [[], [FULL], []])

    def test_the_picture_tool_is_told_where_it_stands(self):
        """A person taps a window to take a picture of it."""
        corner, wide = ([w["layout"][name] for w in map(self.window, (1, 2))] for name in ("tile_pos_in_workspace_view", "window_size"))
        self.assertEqual(corner[0][1], corner[1][1])
        self.assertGreater(corner[1][0], corner[0][0] + wide[0][0])

    def test_its_names_are_heard(self):
        """The bar and the dock show them."""
        self.assertEqual(self.wish("title A new page")["title"], "A new page")
        self.assertEqual(self.wish("app org.beonux.Test")["app_id"], "org.beonux.Test")

    def test_it_goes_away(self):
        """The first window has the focus then."""
        self.wish("away")
        self.assertTrue(self.window(1)["is_focused"])

    def test_a_person_drags_it_by_its_own_bar(self):
        """Only while a button is down on it: a wish alone moves nothing."""
        with pointer() as go:
            self.follows(go)

    def follows(self, go):
        """The window moves with the bar and changes with each edge."""
        self.act("ToggleWindowFloating")
        self.act("WindowAction", id=1, action="yield")

        def place():
            """Its left, top, right and bottom, from the picture of the screen."""
            time.sleep(0.4)
            wide, _, pixels = screen.grab(self.card)
            spots = [n // 3 for n in range(0, len(pixels), 3) if pixels[n : n + 3] == COLOUR.to_bytes(3)]
            across, down = [s % wide for s in spots], [s // wide for s in spots]
            return [min(across), min(down), max(across) + 1, max(down) + 1]

        wide, _, pixels = screen.grab(self.card)
        high = len(pixels) // 3 // wide
        for word, moves in (("drag", (1, 1, 1, 1)), *((e, None) for e in EDGES)):
            before = place()
            middle = [(before[0] + before[2]) / 2, (before[1] + before[3]) / 2]
            print(word, file=self.guest.stdin, flush=True)
            time.sleep(0.1)
            # From the middle to 21 right and 13 down, let go there.
            go(middle[0] / wide, middle[1] / high, to=((middle[0] + 21) / wide, (middle[1] + 13) / high))
            moves = moves or ["left" in word, "top" in word, "right" in word, "bottom" in word]
            for now, was, by, moved in zip(place(), before, (21, 13, 21, 13), moves):
                self.assertAlmostEqual(now, was + by * moved, delta=1.5, msg=word)


class FingerTests(AskTests):
    """The same program, used with a finger."""

    def setUp(self):
        """Plug the glass in first: programs ask for it when they start."""
        glassy = glass()
        self.tap = glassy.__enter__()
        self.addCleanup(glassy.__exit__, None, None, None)
        super().setUp()

    def ready(self, *words):
        """It waits for a finger, not for a button."""
        super().ready(*words, "finger")

    test_a_person_drags_it_by_its_own_bar = None

    def test_a_finger_drags_it_by_its_own_bar(self):
        """A finger does what a button does."""
        self.follows(self.tap)


if __name__ == "__main__":
    unittest.main()

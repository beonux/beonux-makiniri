#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""The night light reaches the screen, and leaves it as it was.

Run it as `lock_test.py` is run. It takes about ten seconds.
"""

import glob
import sys
import time
import unittest

import screen
from night import table
from trial import ACCENT, BLACK, HERE, WINDOW, Trial

OWN, WARM = (100, 100, 100), (100, 80, 60)


def sums():
    """Sums over the light that leaves the card, from three pictures in a row."""
    folder = glob.glob("/sys/kernel/debug/dri/vkms/crtc-*/crc")[0]
    with open(folder + "/control", "w", encoding="utf-8") as control:
        control.write("auto")
    with open(folder + "/data", encoding="utf-8") as data:
        return {data.readline().split()[1] for _ in range(3)}


class NightTests(Trial):
    """One window manager for each test."""

    def night(self):
        """A night light, and what it was told."""
        program = self.start([sys.executable, str(HERE / "night.py")])
        return program, program.stdout.readline().strip()

    def set(self, program, words):
        """What it says after it was told to set this."""
        program.stdin.write(words + "\n")
        program.stdin.flush()
        return program.stdout.readline().strip()

    def shows(self, percents):
        """The card has these colours within two seconds."""
        for _ in range(20):
            seen = screen.light(self.card)
            if seen == table(len(seen) // 6, percents):
                return
            time.sleep(0.1)
        self.fail(f"the card does not show {percents}")

    def test_warm_light_comes_and_goes(self):
        """The light changes, a screenshot does not, and it ends with its program."""
        self.shows(OWN)
        before = sums()
        light, steps = self.night()
        self.assertGreater(int(steps), 1)
        self.assertEqual(self.set(light, "100 80 60"), "set")
        self.shows(WARM)
        self.assertTrue(before.isdisjoint(sums()), "the light is the same")
        self.sees(BLACK, WINDOW, ACCENT)
        light.kill()
        self.shows(OWN)
        self.assertEqual(before, sums())

    def test_the_light_stays_through_the_dark(self):
        """A screen that was off has the same light when it is on again."""
        light, _ = self.night()
        self.assertEqual(self.set(light, "100 80 60"), "set")
        self.act("PowerOffMonitors")
        self.sees()
        self.act("PowerOnMonitors")
        # The first picture after dark has the pointer in it, at the corner.
        self.sees(BLACK, WINDOW, ACCENT, corner=48)
        self.shows(WARM)
        light.kill()
        self.shows(OWN)

    def test_one_program_has_the_light(self):
        """A second one is refused until the first lets go."""
        first, _ = self.night()
        self.set(first, "100 80 60")
        self.assertEqual(self.night()[1], "refused")
        self.shows(WARM)
        first.communicate()
        self.shows(OWN)
        self.assertNotEqual(self.night()[1], "refused")

    def test_a_table_that_is_none(self):
        """The program is sent away; the window manager neither waits nor ends."""
        for words in ("short", "pipe"):
            light, _ = self.night()
            self.assertEqual(self.set(light, words), "")
            self.shows(OWN)
        self.sees(BLACK, WINDOW, ACCENT)


if __name__ == "__main__":
    unittest.main()

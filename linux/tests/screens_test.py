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
import pathlib
import sys
import time
import unittest

import trial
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


class ScreensTests(Trial):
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

    def test_a_window_stays_on_its_screen(self):
        """One that is scrolled out of view does not appear beside it."""
        self.assertEqual(len(self.places()), 2)
        self.assertEqual(colours(self.card, 1), {bytes(BLACK)})
        for colour in (0x1E6B52, 0x5A2D82, 0x2D5A82):
            window = self.start(
                [sys.executable, str(HERE / "window.py"), f"{colour:06x}"]
            )
            window.stdout.readline()
        self.act("FocusWindow", id=1)
        time.sleep(0.5)
        self.assertIn(bytes(WINDOW), colours(self.card, 0))
        self.assertEqual(colours(self.card, 1), {bytes(BLACK)})

    def test_a_screen_returns_to_its_place(self):
        """Unplugged and plugged in again, it is where it was."""
        before = self.places()
        for n in PAIRS:
            write(f"connectors/{n}/status", "2")
            self.waits(lambda: len(self.places()) == 1)
            write(f"connectors/{n}/status", "1")
            self.waits(lambda: len(self.places()) == 2)
            self.assertEqual(self.places(), before)

    def waits(self, ready):
        """Go on when this is so, within three seconds."""
        for _ in itertools.repeat(None, 30):
            if ready():
                return
            time.sleep(0.1)
        self.fail("the screens did not change")


if __name__ == "__main__":
    unittest.main()

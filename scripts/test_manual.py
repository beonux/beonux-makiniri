#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""The manual for Linux names the keys that hold without a settings file."""

import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
WORDS = {"Mod": "Super", "Ctrl": "Control", "Return": "Enter", "Page_Up": "Page Up", "Page_Down": "Page Down"}
ARROWS = {"Left", "Right", "Up", "Down"}


def of_the_program(text):
    """Each chord of the built-in file, in the words of the manual."""
    chords = re.findall(r"^    ([\w+]+) .*hotkey-overlay-title", text, re.MULTILINE)
    return {tuple(sorted("an arrow" if key in ARROWS else WORDS.get(key, key) for key in chord.split("+"))) for chord in chords}


def of_the_manual(text):
    """Each chord in the table of keys, one for each key after an "or"."""
    table = text.split("## The keys")[1].split("\n\nOn a touchpad")[0]
    found = set()
    for cell in re.findall(r"^\| .* \| (Super.*|Control.*) \|$", table, re.MULTILINE):
        *held, last = cell.replace("← or →", "an arrow").split(" + ")
        found |= {tuple(sorted([*held, key])) for key in last.split(" or ")}
    return found


class ManualTests(unittest.TestCase):
    """The manual and the program say the same."""

    def test_the_manual_names_each_key_of_the_program_and_no_other(self):
        """A key that is added, changed or taken away has to change here too."""
        program = of_the_program((ROOT / "linux/src/default.kdl").read_text(encoding="utf-8"))
        self.assertGreater(len(program), 10)
        self.assertEqual(of_the_manual((ROOT / "docs/USER-MANUAL.md").read_text(encoding="utf-8")), program)

    def test_a_key_that_the_manual_forgets_is_seen(self):
        """The comparison itself can fail."""
        self.assertEqual(of_the_program('    Mod+Page_Up a hotkey-overlay-title="x" { y; }'), {("Page Up", "Super")})
        self.assertEqual(of_the_manual("## The keys\n| Go | Super + Page Up or Page Down |\n\nOn a touchpad"), {("Page Up", "Super"), ("Page Down", "Super")})


if __name__ == "__main__":
    unittest.main()

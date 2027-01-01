#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""The pointer has the pictures of the theme that a person chose.

Run it as `lock_test.py` is run. It takes about eight seconds.
"""

import pathlib
import struct
import sys
import time
import unittest

from keyboard import glass, mouse, pointer
from trial import HERE, PROGRAM, Trial

ARROW, LARGE, TEXT, SECOND, END = 0x112233, 0x445566, 0x778899, 0xAABBCC, 0xDDEEFF


def theme(*pictures):
    """A cursor file: for each picture its size, its colour and its time.

    The last quarter of each has a colour of its own, to see that it is there.
    """
    head, parts, at = [0x72756358, 16, 0x10000, len(pictures)], [], 16 + 12 * len(pictures)
    for size, colour, length in pictures:
        head += [0xFFFD0002, size, at + 4 * len(parts)]
        parts += [36, 0xFFFD0002, size, 1, size, size, 0, 0, length]
        rows = size // 4
        parts += [0xFF000000 | colour] * size * (size - rows)
        parts += [0xFF000000 | END] * size * rows
    return struct.pack(f"<{len(head) + len(parts)}I", *head, *parts)


class PointerTests(Trial):
    """A theme of plain colours, which takes its text pointer from another."""

    def call(self):
        """Start it with this theme."""
        folder = pathlib.Path(self.folder.name)
        for name, files in {
            "Ours": {"default": theme((24, ARROW, 0), (48, LARGE, 0))},
            "Other": {"text": theme((24, TEXT, 100), (24, SECOND, 100))},
        }.items():
            place = folder / "icons" / name / "cursors"
            place.mkdir(parents=True)
            for file, data in files.items():
                (place / file).write_bytes(data)
        (folder / "icons/Ours/index.theme").write_text("[Icon Theme]\nInherits=Other\n")
        self.env["XDG_DATA_HOME"] = str(folder)
        config = folder / "config.kdl"
        config.write_text('cursor { xcursor-theme "Ours"; xcursor-size 24; }\n')
        return [PROGRAM, "-c", str(config)]

    def seen(self, *wanted):
        """Which of these colours a picture with the pointer has."""
        words = [sys.executable, str(HERE / "camera.py"), "all", "pointer"]
        shot = self.start(words).communicate(timeout=5)[0].split()
        return {colour for colour in wanted if f"{colour:06x}" in shot}

    def test_the_arrow_is_the_theme_s(self):
        """And the large one, all of it, on a screen with a scale of two."""
        self.assertEqual(self.seen(ARROW, LARGE, END), {ARROW, END})
        (name,) = self.ask("Outputs")["Ok"]["Outputs"]
        self.ask({"Output": {"output": name, "action": {"Scale": {"scale": {"Specific": 2.0}}}}})
        time.sleep(0.5)
        self.assertEqual(self.seen(ARROW, LARGE, END), {LARGE, END})

    def test_a_finger_puts_the_arrow_away(self):
        """Nobody looks for it then. It is back as soon as the mouse moves."""
        with glass() as tap, mouse() as push:
            push(5, 5)
            time.sleep(0.3)
            self.assertEqual(self.seen(ARROW), {ARROW})
            tap(0.5, 0.5)
            time.sleep(0.3)
            self.assertEqual(self.seen(ARROW), set())
            push(5, 5)
            time.sleep(0.3)
            self.assertEqual(self.seen(ARROW), {ARROW})

    def test_a_program_chooses_the_shape(self):
        """It comes from the other theme, and moves unless a person minds."""
        guest = self.start([sys.executable, str(HERE / "guest.py"), "shape"])
        time.sleep(0.5)
        (area,) = (w["layout"] for w in self.ask("Windows")["Ok"]["Windows"] if w["is_focused"])
        self.assertTrue(area)
        with pointer() as go:
            go(0.75, 0.5, press=False)
            self.assertEqual(guest.stdout.readline(), "ready\n")
            time.sleep(0.2)
            seen = set().union(*(self.seen(ARROW, TEXT, SECOND) for _ in range(9)))
            self.assertEqual(seen, {TEXT, SECOND})
            self.act("ReduceMotion", on=True)
            seen = set().union(*(self.seen(ARROW, TEXT, SECOND) for _ in range(9)))
            self.assertEqual(seen, {TEXT})


if __name__ == "__main__":
    unittest.main()

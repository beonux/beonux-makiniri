#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""How even the movement of ten windows is, on a real screen.

Run it as `lock_test.py` is run. It takes about ten seconds and prints what
`makiniri` says of each movement.
"""

import re
import sys
import time
import unittest
from pathlib import Path

from trial import HERE, PROGRAM, Trial

LINE = re.compile(
    r"makiniri: movement: (\d+) pictures, (\d+) late, longest wait [\d.]+ ms "
    r"where the screen has [\d.]+, longest work ([\d.]+) ms"
)


class TimesTests(Trial):
    """A row of ten windows, and somebody who holds the key."""

    def call(self):
        """It counts, and its words go to a file."""
        self.said = Path(self.folder.name) / "said"
        return ["env", "MAKINIRI_TIMES=1", "sh", "-c", f'exec "{PROGRAM}" 2>"{self.said}"']

    def lines(self):
        """What it said of each movement."""
        return [found[0] for found in LINE.finditer(self.said.read_text(encoding="utf-8"))]

    def test_ten_windows_are_counted_while_the_key_is_held(self):
        """Each movement has one line, and a desk at rest has none."""
        for number in range(1, 10):
            other = self.start([sys.executable, str(HERE / "window.py"), f"1e{number * 20:02x}52"])
            other.stdout.readline()
        time.sleep(0.8)
        before = len(self.lines())
        for name in ("FocusColumnLeft", "FocusColumnRight"):
            for _ in range(9):
                self.act(name)
                time.sleep(0.04)
            time.sleep(0.8)
        found = self.lines()
        print("\n" + "\n".join(found[before:]))
        self.assertEqual(len(found) - before, 2, found)
        time.sleep(0.5)
        self.assertEqual(self.lines(), found)


if __name__ == "__main__":
    unittest.main()

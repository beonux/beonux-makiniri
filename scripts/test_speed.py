#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""Unit tests for the key-to-picture latency script (`linux/tests/speed.py`).

    python3 scripts/test_speed.py
"""

import pathlib
import sys
import time
import unittest

ROOT = pathlib.Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "linux" / "tests"))

import speed  # noqa: E402


class SpeedTests(unittest.TestCase):
    """Percentiles, delay detection, and command-line parsing."""

    def test_percentiles_pick_middle_ninety_fifth_and_slowest(self):
        """A sorted sequence of 100 values picks 50, 95, and 100."""
        samples = [float(step) for step in range(1, 101)]
        self.assertEqual(speed.summary(samples), (51.0, 95.0, 100.0))
        with self.assertRaises(ValueError):
            speed.summary([])

    def test_a_fifty_millisecond_delay_fails_the_budget(self):
        """Plan P1.21 test-first: a 50 ms wait in the key path fails a 30 ms budget."""
        samples = speed.measure_rounds(4, lambda _: time.sleep(0.05))
        passed, line = speed.report_line(samples, 30.0, "test-host")
        self.assertFalse(passed, line)
        self.assertIn("computer: test-host", line)

    def test_a_fast_key_passes_the_budget(self):
        """Immediate picture flips stay well below the budget."""
        samples = speed.measure_rounds(20, lambda _: None)
        passed, line = speed.report_line(samples, 30.0, "test-host")
        self.assertTrue(passed, line)
        self.assertIn("keys: 20", line)

    def test_command_line_accepts_limit_and_optional_program(self):
        """The interface takes `<limit in ms>` and optional program and card flags."""
        parsed = speed.parse_args(["150"])
        self.assertEqual((parsed.limit, parsed.program, parsed.keys), (150.0, None, 200))
        custom = speed.parse_args(["80", "/tmp/makiniri", "--card", "/dev/dri/card0", "--keys", "50"])
        self.assertEqual((custom.limit, custom.program, custom.card, custom.keys), (80.0, "/tmp/makiniri", "/dev/dri/card0", 50))


if __name__ == "__main__":
    unittest.main()

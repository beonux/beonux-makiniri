# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""One window manager with a config file of its own, for the tests of what happens seldom."""

import pathlib
import sys

import programs_test
import trial
from trial import HERE

LOCK = "203040"
SEEN = 0x2E86C1
CLICK, TITLE = 3, 0


class Edges(programs_test.Programs):
    """One window manager with a config file for each test."""

    config = ""

    def call(self):
        """With the keys of the class."""
        self.path = pathlib.Path(self.folder.name) / "config.kdl"
        self.path.write_text(self.config, encoding="utf-8")
        return [trial.PROGRAM, "-c", str(self.path)]

    def use(self, tool):
        """A device until the end of the test."""
        self.addCleanup(tool.__exit__, None, None, None)
        return tool.__enter__()

    def lock(self):
        """Lock the screen."""
        lock = self.start([sys.executable, str(HERE / "locker.py"), LOCK])
        self.assertEqual(lock.stdout.readline(), "locked\n")
        return lock

    def alive(self):
        """The window manager still answers."""
        self.assertIsNone(self.manager.poll())
        self.assertIn("Ok", self.ask("Version"))

    def layouts(self):
        """Size and place of each window."""
        return {w["id"]: w["layout"] for w in self.ask("Windows")["Ok"]["Windows"]}

#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""Tests of install-linux.sh, in a folder of their own. It needs `install` and `sed` of Linux.

python3 scripts/test_install_linux.py
"""

import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


class InstallTests(unittest.TestCase):
    """What the script puts on a computer, and what it leaves."""

    def setUp(self):
        """A copy of the files that it reads, with a program that does nothing."""
        self.source, self.system = (Path(tempfile.mkdtemp()) for _ in range(2))
        self.addCleanup(shutil.rmtree, self.source)
        self.addCleanup(shutil.rmtree, self.system)
        shutil.copytree(ROOT / "linux/session", self.source / "linux/session")
        shutil.copytree(ROOT / "linux/man", self.source / "linux/man")
        shutil.copytree(ROOT / "completions", self.source / "completions")
        (self.source / "scripts").mkdir()
        shutil.copy2(ROOT / "scripts/install-linux.sh", self.source / "scripts")
        shutil.copy2(ROOT / "LICENSE", self.source)
        (self.source / "linux/target/release").mkdir(parents=True)
        (self.source / "linux/target/release/makiniri").write_text("#!/bin/sh\n")

    def run_script(self, word, **more):
        """The script with a system folder of its own."""
        world = {"PATH": os.environ["PATH"], "DESTDIR": str(self.system), **more}
        return subprocess.run([self.source / "scripts/install-linux.sh", word], env=world, text=True, capture_output=True)

    def files(self):
        """Each file in the system folder."""
        return sorted(str(path.relative_to(self.system)) for path in self.system.rglob("*") if path.is_file())

    def test_every_installed_file_goes_away_again(self):
        """Nothing is left, also with the second name."""
        self.assertEqual(self.run_script("install", NIRI_NAME="1").returncode, 0)
        self.assertEqual(len(self.files()), 11)
        self.assertEqual(self.run_script("uninstall").returncode, 0)
        self.assertEqual(self.files(), [])

    def test_the_service_starts_the_program_where_it_was_put(self):
        """The prefix is in the file, and the program can be started."""
        self.run_script("install", PREFIX="/usr/local", NIRI_NAME="1")
        folder = self.system / "usr/local"
        self.assertIn("ExecStart=/usr/local/bin/makiniri --session", (folder / "lib/systemd/user/makiniri.service").read_text())
        self.assertIn("exec /usr/local/bin/makiniri", (folder / "bin/niri").read_text())
        self.assertTrue(all(os.access(folder / "bin" / name, os.X_OK) for name in ("makiniri", "makiniri-session", "niri")))

    def test_the_real_niri_stays_where_it_is(self):
        """It is not replaced unasked, and never removed."""
        theirs = self.system / "usr/bin/niri"
        theirs.parent.mkdir(parents=True)
        theirs.write_text("the real one")
        self.run_script("install")
        self.run_script("uninstall")
        self.assertEqual(self.files(), ["usr/bin/niri"])
        self.assertEqual(theirs.read_text(), "the real one")

    def test_a_word_it_does_not_know_changes_nothing(self):
        """It says which words there are."""
        done = self.run_script("remove")
        self.assertEqual((done.returncode, self.files()), (2, []))
        self.assertIn("say install or uninstall", done.stderr)


if __name__ == "__main__":
    unittest.main()

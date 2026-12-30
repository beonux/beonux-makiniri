# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""The check on the README: its headings, its links and its pictures."""

import re
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

CHECK = Path(__file__).parents[1] / "scripts/check-readme.py"


class ReadmeTests(unittest.TestCase):
    """The README here is right, and each fault in a copy is named."""

    def setUp(self):
        """A copy of the pages; everything else is only linked to."""
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        for path in CHECK.parents[1].iterdir():
            if path.name not in ("README.md", "docs"):
                (self.root / path.name).symlink_to(path)
        (self.root / "docs").mkdir()
        for path in (CHECK.parents[1] / "docs").iterdir():
            (self.root / "docs" / path.name).symlink_to(path)
        shutil.copy(CHECK.parents[1] / "README.md", self.root)

    def answer(self):
        """What the check says."""
        call = [sys.executable, CHECK]
        return subprocess.run(call, cwd=self.root, capture_output=True, text=True, check=False).stderr

    def test_every_fault_is_named(self):
        """And without one it says nothing."""
        self.assertEqual(self.answer(), "")
        page = self.root / "README.md"
        right = page.read_text(encoding="utf-8")
        for old, new, words in (
            ("## Install", "## Setup", "heading order"),
            (r"\Z", "{{NAME}}", "Unfilled"),
            (r"\Z", "[a](#nowhere)", "Missing README target #nowhere"),
            (r"\Z", "[a](docs/NOWHERE.md)", "Missing README target docs/NOWHERE.md"),
            (r"\Z", "<img >", "Check logo"),
        ):
            with self.subTest(words=words):
                page.write_text(re.sub(old, new, right, count=1), encoding="utf-8")
                self.assertIn(words, self.answer())
        page.write_text(right, encoding="utf-8")
        guide = self.root / "docs/BENCHMARKS.md"
        guide.unlink()
        guide.write_text("[a](https://beonux.com) [b](NOWHERE.md)", encoding="utf-8")
        self.assertIn("Missing link in docs/BENCHMARKS.md to NOWHERE.md", self.answer())


class MakefileFilters(unittest.TestCase):
    """A test that got another name would silently no longer run."""

    def test_every_filter_names_a_test_that_exists(self):
        """`make soak` is run by hand and rarely, so nobody would notice."""
        root = Path(__file__).resolve().parents[1]
        filters = re.findall(r"--filter '?([\w|]+)", (root / "Makefile").read_text(encoding="utf-8"))
        self.assertTrue(filters)
        tests = "".join(path.read_text(encoding="utf-8") for path in (root / "app/Tests").rglob("*.swift"))
        for name in "|".join(filters).split("|"):
            self.assertRegex(tests, rf"(func|struct) {name}\b")


if __name__ == "__main__":
    unittest.main()

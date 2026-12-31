#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""The manual page says what --help says, and nothing else.

python3 scripts/test_man.py
"""

import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OPTION = re.compile(r"(?<![\w-])--?[a-zA-Z][a-z]*")


class ManualPageTests(unittest.TestCase):
    """The page against the text in the program."""

    def setUp(self):
        """Both texts, the page without the marks of its format."""
        source = (ROOT / "linux/src/session.rs").read_text(encoding="utf-8")
        self.help = re.search(r'HELP: &str = "(.*?)";', source, re.S).group(1)
        page = (ROOT / "linux/man/makiniri.1").read_text(encoding="utf-8")
        self.page = re.sub(r"\\f[A-Z]", "", page).replace("\\-", "-")

    def test_the_page_names_each_option_of_the_help_and_no_other(self):
        """In both directions, the short ones too."""
        self.assertEqual(set(OPTION.findall(self.page)), set(OPTION.findall(self.help)))

    def test_the_page_names_each_command_and_the_version_of_the_program(self):
        """A command is the word behind the name in the help."""
        commands = set(re.findall(r"^(?:usage:|\s+) makiniri ([a-z]+)", self.help, re.M))
        self.assertEqual(commands, {"msg", "validate"})
        for command in commands:
            self.assertRegex(self.page, rf"(?m)^{command}\b")
        version = re.search(r'^version = "(.*)"', (ROOT / "linux/Cargo.toml").read_text(encoding="utf-8"), re.M).group(1)
        self.assertIn(f'"makiniri {version}"', self.page)


if __name__ == "__main__":
    unittest.main()

#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""What a shell offers on Tab is what the program takes: its options, its requests and its actions.

python3 scripts/test_completions.py
"""

import re
import shutil
import subprocess
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
FILES = {shell: ROOT / "completions" / name for shell, name in {"bash": "makiniri.bash", "fish": "makiniri.fish", "zsh": "_makiniri"}.items()}
OPTION = re.compile(r"(?<![\w-])--?[a-zA-Z][a-z]*(?!\w)")


def typed(name):
    """A name of a message as a person types it: FocusWindow is focus-window."""
    return re.sub(r"(?<!^)([A-Z])", r"-\1", name).lower()


def taken():
    """The requests and the actions that the program reads."""
    source = (ROOT / "crates/makiniri-ipc/src/request.rs").read_text(encoding="utf-8")
    requests = {typed(name) for name in re.findall(r'^    \("([A-Z]\w+)", Request::\w+\),$', source, re.M)}
    arms = re.findall(r'^ +((?:"[A-Z]\w+"(?: \| )?)+) =>', source.partition("fn plain(")[2], re.M)
    return requests | {"action", "output"}, {typed(name) for arm in arms for name in re.findall(r"\w+", arm)}


def offered(text, kind):
    """The words of one list in a file, in the writing of any of the three shells."""
    listed = re.search(rf"_?{kind}(?:='|=\(| \\)\n(.*?)(?:'|\n\)|\nset |\n\n)", text, re.S)
    return listed[1].replace("\\", " ").split()


def options(shell, text):
    """The options that a file offers."""
    if shell == "fish":
        found = re.findall(r" -([ls]) ([\w-]+)", re.sub(r" -d .*", "", text))
        return {"-" * (1 + (kind == "l")) + name for kind, name in found}
    places = {"bash": r"words=(.*?);;", "zsh": r"^ +(.*?)\["}
    return set(OPTION.findall(" ".join(re.findall(places[shell], text, re.M))))


class CompletionTests(unittest.TestCase):
    """The three files against the source of the program."""

    def test_each_shell_offers_every_request_and_every_action_once(self):
        """Nothing more, nothing less."""
        requests, actions = taken()
        self.assertGreater(len(actions), 30)
        for shell, file in FILES.items():
            text = file.read_text(encoding="utf-8")
            for kind, wanted in (("requests", requests), ("actions", actions)):
                with self.subTest(shell=shell, kind=kind):
                    self.assertEqual(offered(text, kind), sorted(wanted))

    def test_each_shell_offers_the_options_of_the_help(self):
        """The short ones too."""
        source = (ROOT / "linux/src/session.rs").read_text(encoding="utf-8")
        wanted = set(OPTION.findall(re.search(r'HELP: &str = "(.*?)";', source, re.S)[1]))
        for shell, file in FILES.items():
            with self.subTest(shell=shell):
                self.assertEqual(options(shell, file.read_text(encoding="utf-8")), wanted)

    def test_each_shell_that_is_here_can_read_its_file(self):
        """A shell that is not installed is left out by name."""
        for shell, file in FILES.items():
            with self.subTest(shell=shell):
                if not shutil.which(shell):
                    self.skipTest(f"{shell} is not here")
                done = subprocess.run([shell, "--no-execute" if shell == "fish" else "-n", file], capture_output=True, text=True)
                self.assertEqual((done.returncode, done.stderr), (0, ""))


if __name__ == "__main__":
    unittest.main()

# SPDX-FileCopyrightText: 2026 Sebastien Rousseau
# SPDX-License-Identifier: GPL-3.0-or-later
"""scripts/check_links.py, check_versions.py and check_form.py: a broken link, a forgotten version and a bad form are found."""

import contextlib
import importlib.util
import io
import runpy
import subprocess
import sys
import tempfile
import unittest
import urllib.error
from pathlib import Path
from unittest import mock

SCRIPTS = Path(__file__).resolve().parent


def load(name):
    """A script of this repository as a module."""
    spec = importlib.util.spec_from_file_location(name, SCRIPTS / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module


links, versions, form = load("check_links"), load("check_versions"), load("check_form")

PAGE = """# One page

## One page

[here](#one-page-1) [there](other.md#Part) ![a picture](gone.png) [no part](other.md#none)
[code](a.py#L2) [too far](a.py#L1-L9) `[not a link](nowhere.md)` [mail](mailto:a@example.org)
<https://example.org/good> <https://example.org/busy> <https://example.org/gone> <https://example.org/off>
[root](/other.md) [folder](sub) <a href="other.md">same</a> http://127.0.0.1/ [own](http://127.0.0.1:1/x)
```sh
[inside code](nowhere.md)
```
[ref]: nowhere.md
"""
OTHER = '# Other\n\n<a id="Part"></a>\n'


class Folder(unittest.TestCase):
    """A small repository made for the test."""

    def setUp(self):
        """A small repository with files of every kind."""
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name).resolve()
        (self.root / "sub").mkdir()
        for name, text in {"page.md": PAGE, "other.md": OTHER, "a.py": "1\n2\n", "sub/bad.md": "[x](y.md)\n"}.items():
            (self.root / name).write_text(text)

    def run_check(self, module, *words):
        """The answer of a check, and what it says."""
        said = io.StringIO()
        with mock.patch.object(sys, "argv", [module.__name__, *words]), contextlib.redirect_stdout(said):
            return module.main(), said.getvalue()


class TestLinks(Folder):
    """Links that lead nowhere."""

    def test_every_broken_link_is_named_with_its_line(self):
        """Links in code, to mail and to pages outside are left alone."""
        code, said = self.run_check(links, "--root", str(self.root), "--except", "sub/bad.md")
        self.assertEqual(code, 1)
        self.assertEqual(
            said.splitlines()[:-1],
            [
                "page.md:5: gone.png is not in the repository",
                "page.md:5: other.md#none has no such heading",
                "page.md:6: a.py#L1-L9 has 2 lines",
                "page.md:12: nowhere.md is not in the repository",
            ],
        )
        self.assertIn("4 outside (not asked for), 4 broken", said)

    def test_a_page_outside_that_is_gone_counts_as_broken(self):
        """One that only refuses a program is unknown."""

        def answer(request, timeout):
            """What each address says."""
            self.assertEqual(timeout, 20)
            end = request.full_url.rsplit("/", 1)[1]
            if end == "off":
                raise OSError("no network")
            if end != "good":
                raise urllib.error.HTTPError(request.full_url, {"busy": 429, "gone": 404}[end], "", None, io.BytesIO())
            return contextlib.nullcontext()

        with mock.patch("urllib.request.urlopen", answer):
            code, said = self.run_check(links, "--root", str(self.root), "--network")
        self.assertEqual(code, 1)
        for line in (
            "unknown: https://example.org/busy answers 429",
            "https://example.org/gone answers 404",
            "https://example.org/off cannot be reached: no network",
            "sub/bad.md:1: y.md is not",
        ):
            self.assertIn(line, said)
        self.assertNotIn("example.org/good", said)

    def test_links_count_only_files_that_git_knows(self):
        """A file that Git ignores is not there for anybody else."""
        subprocess.run(["git", "init", "-q", str(self.root)], check=True)  # noqa: S603, S607 - fixed words
        (self.root / ".gitignore").write_text("other.md\n")
        self.assertNotIn(self.root / "other.md", links.files_in(self.root))
        self.assertIn(self.root / "page.md", links.files_in(self.root))


class TestVersions(Folder):
    """A version that was forgotten."""

    def test_a_version_that_was_forgotten_is_named(self):
        """Each file is compared with Cargo.toml, or else with the first entry of the changelog."""
        files = {
            "README.md": "badge/source-v0.0.2-blue",
            "CITATION.cff": 'version: "0.0.1"\n',
            "CHANGELOG.md": "## [0.0.2]\n",
        }
        for name, text in files.items():
            (self.root / name).write_text(text)
        with mock.patch.object(versions, "ROOT", self.root):
            self.assertEqual(self.run_check(versions), (1, "CITATION.cff names 0.0.1, and Cargo.toml 0.0.2\n"))
            (self.root / "CITATION.cff").write_text("title: x\n")
            self.assertEqual(self.run_check(versions), (1, "CITATION.cff names no version\n"))
            (self.root / "CITATION.cff").write_text("version: 0.0.2\n")
            self.assertEqual(self.run_check(versions), (0, "versions: 3 files name 0.0.2\n"))
            (self.root / "Cargo.toml").write_text('[workspace.package]\nversion = "0.0.3"\n')
            code, said = self.run_check(versions, "--readme", "")
            self.assertEqual((code, "CHANGELOG.md begins with 0.0.2" in said), (1, True))
            (self.root / "Cargo.toml").write_text('[package]\nversion = "0.0.4"\n')
            self.assertEqual(self.run_check(versions, "--print"), (0, "0.0.4\n"))

    def test_both_checks_run_as_programs(self):
        """As the gate calls them."""
        for name in ("check_links", "check_versions"):
            asked = mock.patch.object(sys, "argv", [name, "--help"])
            with asked, contextlib.redirect_stdout(io.StringIO()), self.assertRaises(SystemExit) as end:
                runpy.run_path(str(SCRIPTS / f"{name}.py"), run_name="__main__")
            self.assertEqual(end.exception.code, 0)


class FormTests(unittest.TestCase):
    """The form of a page, as a person with a screen reader needs it."""

    def test_a_page_in_good_form_has_no_faults(self):
        """What stands inside code is not part of the form."""
        page = "# One\n\n## Two\n\n| a | b |\n| :--- | --- |\n| `x\\|y` | 2 |\n\nA text | with a bar.\n\n"
        page += "```sh\n# not a title\n```\n\n![A lake](a.svg) `![](b)` <img src='c' alt='A hill'>\n"
        self.assertEqual(form.faults("a.md", page), [])

    def test_each_fault_of_form_is_named_with_its_line(self):
        """One page with everything that can be wrong."""
        page = "# One\n### Three\n# Again\n![](a.svg)\n<img src='b'>\n\n| a | b |\n|---|---|\n| 1 |\n\n```\ncode\n```\n"
        self.assertEqual(form.faults("a.md", page), [
            (2, "a heading of level 3 after one of level 1"), (3, "a second title"), (4, "a picture without words for it"),
            (5, "a picture without words for it"), (9, "1 cells in a table of 2"), (11, "a block of code without its language")])

    def test_only_github_may_give_a_page_its_title(self):
        """A template begins with a heading of the second level."""
        self.assertEqual(form.faults(".github/a.md", "## What\n"), [])
        self.assertEqual([fault for _, fault in form.faults("a.md", "Text\n")], ["no title"])
        self.assertEqual(form.faults("a.md", "## Two\n"), [(1, "a heading of level 2 after one of level 0"), (1, "no title")])

    def test_the_form_of_each_page_is_told_and_a_fault_ends_it(self):
        """Git says which pages there are, and `--except` leaves some out."""
        with tempfile.TemporaryDirectory() as folder, contextlib.chdir(folder):
            for name, text in (("good.md", "# One\n"), ("bad.md", "Text\n")):
                Path(name).write_text(text, encoding="utf-8")
            said = subprocess.CompletedProcess([], 0, stdout="good.md\0bad.md\0")
            for words, code, last in (([], 1, "form: 2 pages, 1 faults"), (["--except", "bad.md"], 0, "form: 1 pages, 0 faults")):
                out = io.StringIO()
                with mock.patch.object(subprocess, "run", return_value=said), mock.patch.object(sys, "argv", ["x", *words]):
                    with contextlib.redirect_stdout(out):
                        self.assertEqual(form.main(), code)
                self.assertEqual(out.getvalue().splitlines()[-1], last)
            with mock.patch.object(subprocess, "run", return_value=said), mock.patch.object(sys, "argv", ["x", "--except", "bad.md"]):
                with contextlib.redirect_stdout(io.StringIO()), self.assertRaises(SystemExit) as end:
                    runpy.run_path(str(SCRIPTS / "check_form.py"), run_name="__main__")
        self.assertEqual(end.exception.code, 0)


if __name__ == "__main__":
    unittest.main()

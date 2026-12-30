#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""Every shortcut that the image ships is pressed, on an English, a German and a French keyboard.

Run it as `session_test.py` is run. The keys that hold without a settings file
are in this repository. With `beonux-core` beside it, those of the image are
pressed too: the list is read there, so that no copy of it can grow old. Each
shortcut makes a file here instead of what it does. It takes about half a minute.
"""

import pathlib
import re
import time
import unittest

import trial
from keyboard import EV_KEY, EV_SYN, plugged

BUILT_IN = pathlib.Path(__file__).resolve().parents[1] / "src/default.kdl"
SHIPPED = pathlib.Path(__file__).resolve().parents[3] / "beonux-core/mkosi.extra/usr/share/beonux/niri/config.kdl"
# The kernel of the test machine hears this one too, and starts it again.
NOT_PRESSED = "Ctrl+Alt+Delete"
# The pill of the window takes this one first, and does the same. See pill_test.py.
OF_THE_PILL = "Mod+Alt+F"
ROWS = {2: "1234567890", 16: "qwertyuiop", 30: "asdfghjkl", 44: "zxcvbnm"}
ENGLISH = {sign: first + at for first, row in ROWS.items() for at, sign in enumerate(row)} | {
    "escape": 1, "minus": 12, "equal": 13, "tab": 15, "bracketleft": 26, "bracketright": 27, "return": 28,
    "backslash": 43, "space": 57, "print": 99, "home": 102, "up": 103, "page_up": 104, "left": 105, "right": 106,
    "end": 107, "down": 108, "page_down": 109, "delete": 111, "xf86audiomute": 113, "xf86audiolowervolume": 114,
    "xf86audioraisevolume": 115, "xf86audionext": 163, "xf86audioplay": 164, "xf86audioprev": 165,
    "xf86monbrightnessdown": 224, "xf86monbrightnessup": 225, "xf86kbdlightonoff": 228, "xf86kbdbrightnessdown": 229, "xf86kbdbrightnessup": 230, "xf86audiomicmute": 248,
}  # fmt: skip
# Where a letter is on the other keyboards.
MOVED = {
    "us": {},
    "de": {"y": 44, "z": 21},
    "fr": {"a": 16, "q": 30, "z": 17, "w": 44, "m": 39},
}
HELD = {"mod": 125, "alt": 56, "ctrl": 29, "shift": 42}


def names_in(settings):
    """The names of all shortcuts of a settings file, such as Mod+Alt+Left."""
    text = settings.read_text(encoding="utf-8")
    body = text.split("\nbinds {\n", 1)[1].split("\n}\n", 1)[0]
    lines = [line.strip() for line in body.splitlines()]
    return [re.split(r"[ {]", line)[0] for line in lines if line and not line.startswith("//")]


def all_names():
    """Those of every settings file that is here, each once."""
    files = [settings for settings in (BUILT_IN, SHIPPED) if settings.exists()]
    return list(dict.fromkeys(name for settings in files for name in names_in(settings)))


class ShortcutTests(trial.Trial):
    """The list with a file for each shortcut."""

    layout = "us"

    def call(self):
        """The same names, and nothing else of the setup."""
        self.names = all_names()
        made = pathlib.Path(self.folder.name)
        made.chmod(0o755)
        binds = "".join(f'{name} repeat=false {{ spawn "touch" "{made}/{at}"; }}\n' for at, name in enumerate(self.names))
        config = made / "config.kdl"
        asks = f'input {{ keyboard {{ xkb {{ layout "{self.layout}"; }}; super-for-apps; }}; }}\n'
        config.write_text(f"{asks}binds {{\n{binds}}}\n", encoding="utf-8")
        return [trial.PROGRAM, "-c", str(config)]

    def press_all(self):
        """Press each one as a hand does, and return those that did nothing."""
        keys = ENGLISH | MOVED[self.layout]
        with plugged(b"Beonux test keyboard", range(1, 249), lights=range(3)) as send:
            for name in self.names:
                if name == NOT_PRESSED:
                    continue
                *held, key = name.lower().split("+")
                codes = [*(HELD[each] for each in held), keys[key]]
                for down, order in ((1, codes), (0, codes[::-1])):
                    for code in order:
                        send(EV_KEY, code, down)
                        send(EV_SYN, 0, 0)
                        time.sleep(0.008)
                time.sleep(0.02)
            time.sleep(1)
        made = {path.name for path in pathlib.Path(self.folder.name).glob("[0-9]*")}
        return [name for at, name in enumerate(self.names) if str(at) not in made]

    def expect_all(self):
        """Only the one that is not pressed has made nothing."""
        for settings, least in ((BUILT_IN, 15), (SHIPPED, 50)):
            names = names_in(settings) if settings.exists() else []
            self.assertTrue(not settings.exists() or len(names) > least, f"{settings} has too few shortcuts")
            self.assertEqual(len(names), len(set(names)), f"{settings} has a shortcut twice")
        others = {NOT_PRESSED, OF_THE_PILL}
        self.assertEqual(self.press_all(), [name for name in self.names if name in others])


class English(ShortcutTests):
    """QWERTY."""

    def test_every_shortcut_works_on_an_english_keyboard(self):
        """Each one does something."""
        self.expect_all()


class German(ShortcutTests):
    """QWERTZ."""

    layout = "de"

    def test_every_shortcut_works_on_a_german_keyboard(self):
        """Each one does something."""
        self.expect_all()


class French(ShortcutTests):
    """AZERTY, where the digits need Shift."""

    layout = "fr"

    def test_every_shortcut_works_on_a_french_keyboard(self):
        """Each one does something."""
        self.expect_all()


if __name__ == "__main__":
    unittest.main()

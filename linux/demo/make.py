#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""Film the window manager on a virtual screen, for the README.

    sudo python3 demo/make.py target/debug/makiniri WALLPAPER.png DEMO.gif

It needs Linux with `vkms`, `uinput` and ImageMagick. The keys are pressed on a
keyboard of the kernel, so run it in a test machine only. `make demo`
in the folder of the repository calls it with the usual paths.
"""

import os
import pathlib
import subprocess
import sys
import tempfile
import time

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "tests"))

import screen  # noqa: E402  (its folder is named just above)
from keyboard import keyboard  # noqa: E402

CONFIG = """
layout {
    gaps 21
    default-column-width { proportion 0.45; }
    preset-column-widths { proportion 0.38197; proportion 0.61803; }
    shadow { on; softness 40; }
}
window-rule { geometry-corner-radius 13; }
binds {
    Mod+Alt+Left { focus-column-left; }
    Mod+Alt+Right { focus-column-right; }
    Mod+Alt+Ctrl+Left { move-column-left; }
    Mod+Alt+R { switch-preset-column-width; }
    Mod+Alt+O { toggle-overview; }
}
"""
# What a person does, and how many seconds are filmed after it.
FILM = [
    ("open", "notes", 1.0),
    ("open", "files", 1.0),
    ("open", "photos", 1.2),
    ("open", "terminal", 1.4),
    ("press", "super+alt+left", 0.9),
    ("press", "super+alt+left", 0.9),
    ("press", "super+alt+ctrl+left", 1.1),
    ("press", "super+alt+r", 1.1),
    ("press", "super+alt+o", 1.8),
    ("press", "super+alt+o", 1.2),
    ("press", "super+alt+right", 0.9),
    ("press", "super+alt+right", 1.4),
]
STEP = 0.066


class Film:
    """The window manager, its programs, and the pictures so far."""

    def __init__(self, program, card):
        """Start it on the virtual card."""
        self.card, self.programs, self.frames = card, [], []
        self.room = tempfile.TemporaryDirectory()
        config = pathlib.Path(self.room.name) / "config.kdl"
        config.write_text(CONFIG, encoding="utf-8")
        self.env = dict(
            os.environ,
            XDG_RUNTIME_DIR=self.room.name,
            LIBSEAT_BACKEND="builtin",
            SEATD_VTBOUND="0",
            MAKINIRI_CARD=card,
        )
        manager = self.start([program, "-c", str(config)])
        for _ in range(2):
            name, _, value = manager.stdout.readline().strip().partition("=")
            self.env[name] = value

    def start(self, command):
        """A program that ends with the film."""
        program = subprocess.Popen(command, env=self.env, stdout=subprocess.PIPE, text=True)
        self.programs.append(program)
        return program

    def open(self, *words):
        """One of the stand-ins. It is there when this returns."""
        self.start([sys.executable, str(HERE / "app.py"), *words]).stdout.readline()

    def take(self, seconds):
        """Film for so long. A picture that stays the same is kept once, and stands longer."""
        end = time.monotonic() + seconds
        while (now := time.monotonic()) < end:
            seen = screen.grab(self.card)
            if self.frames and self.frames[-1][0] == seen:
                self.frames[-1][1] += STEP
            else:
                self.frames.append([seen, STEP])
            time.sleep(max(0, now + STEP - time.monotonic()))

    def save(self, target):
        """Make the GIF, 960 wide. Each picture stands as long as it was seen."""
        words = ["magick", "-loop", "0"]
        for number, ((wide, high, pixels), stands) in enumerate(self.frames):
            picture = pathlib.Path(self.room.name) / f"{number:03}.ppm"
            picture.write_bytes(b"P6 %d %d 255\n" % (wide, high) + pixels)
            words += ["-delay", str(round(stands * 100)), str(picture)]
        subprocess.run([*words, "-resize", "960x", "-ordered-dither", "o4x4,24", "-layers", "optimize", target], check=True)

    def end(self):
        """Stop what was started here."""
        for program in reversed(self.programs):
            program.kill()
            program.wait()
        self.room.cleanup()


def main():
    """Play the film once."""
    program, picture, target = sys.argv[1:]
    cards = pathlib.Path("/sys/class/drm").glob("card?")
    card = next(f"/dev/dri/{c.name}" for c in cards if "vkms" in os.path.realpath(c))
    film = Film(os.path.abspath(program), card)
    try:
        time.sleep(0.5)
        wide, high, _ = screen.grab(card)
        raw = pathlib.Path(film.room.name) / "wallpaper"
        size = f"{wide}x{high}"
        fill = ["-resize", size + "^", "-gravity", "center", "-extent", size, "-depth", "8"]
        subprocess.run(["magick", picture, *fill, f"bgra:{raw}"], check=True)
        film.open("wallpaper", str(raw))
        with keyboard() as press:
            for what, name, seconds in FILM:
                (press if what == "press" else film.open)(name)
                film.take(seconds)
        film.save(target)
    finally:
        film.end()


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""A program takes pictures of the screen.

Run it as `lock_test.py` is run. It takes about five seconds.
"""

import pathlib
import struct
import sys
import time
import unittest
import zlib

import screen
from trial import ACCENT, BLACK, HERE, WINDOW, Trial, colours, without_handle

LOCK = (0x20, 0x30, 0x40)


def names(*wanted):
    """Colours as the camera prints them."""
    return sorted(bytes(colour).hex() for colour in wanted)


class CopyTests(Trial):
    """One window manager for each test."""

    def camera(self, *words):
        """Start it."""
        return self.start([sys.executable, str(HERE / "camera.py"), *words])

    def shot(self, *words):
        """What it prints."""
        return self.camera(*words).communicate(timeout=5)[0].split()

    def test_the_picture_is_the_screen(self):
        """All of it, and the same colours, the right way round."""
        width, height, _ = screen.grab(self.card)
        seen = self.shot("all", "now")
        self.assertEqual(seen[:2], [str(width), str(height)])
        self.assertEqual(without_handle(seen[2:]), names(BLACK, WINDOW, ACCENT))
        # The gap above the window, and the middle of the window.
        self.assertEqual(self.shot("0", "0", str(width), "9", "now")[2:], names(BLACK))
        self.assertEqual(self.shot("100", "100", "50", "20", "now"), ["50", "20", *names(WINDOW)])
        self.assertEqual(self.shot("0", "0", "5", "9", "now"), ["5", "9", *names(BLACK)])

    def test_a_turned_screen_is_turned_in_pictures_too(self):
        """The desktop is turned as a whole; a part is where it is seen."""
        wide, high, _ = screen.grab(self.card)
        (name,) = self.ask("Outputs")["Ok"]["Outputs"]
        # Which corner of the panel shows the top left of the desktop.
        corners = {
            "Normal": (0, 0), "90": (0, 1), "180": (1, 1), "270": (1, 0),
            "Flipped": (1, 0), "Flipped90": (0, 0), "Flipped180": (0, 1), "Flipped270": (1, 1),
        }  # fmt: skip
        for turn, (right, low) in corners.items():
            with self.subTest(turn=turn):
                turned = {"Transform": {"transform": turn}}
                self.ask({"Output": {"output": name, "action": turned}})
                time.sleep(0.5)
                logical = self.ask("Outputs")["Ok"]["Outputs"][name]["logical"]
                self.assertEqual(logical["transform"], turn)
                sides = (high, wide) if turn.endswith(("90", "270")) else (wide, high)
                self.assertEqual((logical["width"], logical["height"]), sides)
                _, _, pixels = screen.grab(self.card)
                near = (wide - 41 if right else 40) + (high - 41 if low else 40) * wide
                self.assertEqual(pixels[3 * near :][:3], bytes(WINDOW))
                size = self.ask("Windows")["Ok"]["Windows"][0]["layout"]["window_size"]
                # Below the handle, which is at the top of the window.
                part = ["20", "40", str(size[0] - 20), str(size[1] - 40), "now"]
                self.assertEqual(self.shot(*part)[2:], names(WINDOW))
                self.assertEqual(self.shot("0", "0", str(sides[0]), "9", "now")[2:], names(BLACK))
                self.assertEqual(self.shot("0", "0", "9", str(sides[1]), "now")[2:], names(BLACK))

    def test_a_picture_waits_for_a_change(self):
        """As a recorder wants, which has the last picture already."""
        camera = self.camera("all", "next")
        self.assertEqual(camera.stdout.readline(), "waits\n")
        self.act("FullscreenWindow", id=None)
        self.act("FullscreenWindow", id=None)
        self.assertIn(bytes(WINDOW).hex(), camera.communicate(timeout=5)[0])

    def test_a_picture_fits_into_memory_with_longer_rows(self):
        """A program may round its rows up. The camera looks that nothing is written beside the picture."""
        self.assertEqual(self.shot("all", "wide"), self.shot("all", "now"))
        self.assertEqual(self.shot("100", "100", "50", "20", "wide"), ["50", "20", *names(WINDOW)])

    def test_a_wrong_wish_gets_nothing(self):
        """No picture beyond the screen or the memory, and no harm."""
        self.assertEqual(self.shot("99999", "0", "10", "10", "now"), ["failed"])
        self.assertEqual(self.shot("0", "0", "-10", "10", "now"), ["failed"])
        self.assertEqual(self.shot("all", "small"), ["failed"])
        self.assertEqual(self.shot("all", "twice"), [])
        self.sees(BLACK, WINDOW, ACCENT)

    def test_a_picture_shows_one_window_and_nothing_around_it(self):
        """A file with the window and nothing around it, that hides no other."""
        path = pathlib.Path(self.folder.name) / "window.png"
        wish = {"id": None, "path": str(path), "write_to_disk": True, "show_pointer": False}
        self.assertEqual(self.act("ScreenshotWindow", **wish), {"Ok": "Handled"})
        data = path.read_bytes()
        self.assertEqual(path.stat().st_mode & 0o777, 0o600)
        width, height = struct.unpack(">II", data[16:24])
        rows = zlib.decompress(data[41 : 41 + struct.unpack(">I", data[33:37])[0]])
        self.assertEqual(rows, (b"\0" + bytes([*WINDOW, 255]) * width) * height)
        sizes = [w["layout"]["window_size"] for w in self.ask("Windows")["Ok"]["Windows"]]
        self.assertEqual(sizes, [[width, height]])
        path.write_bytes(b"mine")
        self.act("ScreenshotWindow", **wish)
        self.assertEqual(path.read_bytes(), b"mine", "it writes over nothing")

    def test_a_picture_of_a_locked_screen_shows_the_lock(self):
        """The picture shows the lock and nothing behind it."""
        lock = self.start([sys.executable, str(HERE / "locker.py"), bytes(LOCK).hex()])
        self.assertEqual(lock.stdout.readline(), "locked\n")
        self.sees(LOCK)
        self.assertEqual(self.shot("all", "now")[2:], names(LOCK))
        self.assertEqual(colours(self.card), {bytes(LOCK)})
        path = pathlib.Path(self.folder.name) / "secret.png"
        self.act("ScreenshotWindow", id=1, path=str(path))
        self.assertFalse(path.exists())


if __name__ == "__main__":
    unittest.main()

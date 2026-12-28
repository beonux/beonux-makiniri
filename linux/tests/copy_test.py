#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""A program takes pictures of the screen.

Run it as `lock_test.py` is run. It takes about five seconds.
"""

import pathlib
import struct
import sys
import unittest
import zlib

import screen
from trial import ACCENT, BLACK, HERE, WINDOW, Trial, colours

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
        self.assertEqual(
            self.shot("all", "now"),
            [str(width), str(height), *names(BLACK, WINDOW, ACCENT)],
        )
        # The gap above the window, and the middle of the window.
        self.assertEqual(self.shot("0", "0", str(width), "9", "now")[2:], names(BLACK))
        self.assertEqual(self.shot("100", "100", "50", "20", "now"), ["50", "20", *names(WINDOW)])
        self.assertEqual(self.shot("0", "0", "5", "9", "now"), ["5", "9", *names(BLACK)])

    def test_a_picture_waits_for_a_change(self):
        """As a recorder wants, which has the last picture already."""
        camera = self.camera("all", "next")
        self.assertEqual(camera.stdout.readline(), "waits\n")
        self.act("FullscreenWindow", id=None)
        self.act("FullscreenWindow", id=None)
        self.assertIn(bytes(WINDOW).hex(), camera.communicate(timeout=5)[0])

    def test_a_wrong_wish_gets_nothing(self):
        """No picture beyond the screen or the memory, and no harm."""
        self.assertEqual(self.shot("99999", "0", "10", "10", "now"), ["failed"])
        self.assertEqual(self.shot("0", "0", "-10", "10", "now"), ["failed"])
        self.assertEqual(self.shot("all", "small"), ["failed"])
        self.assertEqual(self.shot("all", "twice"), [])
        self.sees(BLACK, WINDOW, ACCENT)

    def test_a_window_alone(self):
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

    def test_a_locked_screen_stays_secret(self):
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

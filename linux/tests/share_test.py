#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""A program shares the screen or one window, as in a call.

Run it as `lock_test.py` is run. It takes about ten seconds.
"""

import select
import sys
import time
import unittest

import screen
from keyboard import pointer
from trial import ACCENT, BLACK, HERE, WINDOW, Trial, without_handle

LOCK, OTHER = (0x20, 0x30, 0x40), (0x11, 0x66, 0x22)


def names(*wanted):
    """Colours as the caller prints them."""
    return sorted(bytes(colour).hex() for colour in wanted)


class ShareTests(Trial):
    """One window manager for each test."""

    def caller(self, what):
        """Start to share."""
        caller = self.start([sys.executable, str(HERE / "caller.py"), what])
        self.assertEqual(caller.stdout.readline(), "shares\n")
        return caller

    def answer(self, caller, seconds=2.0):
        """The next line, or nothing when none comes in time."""
        ready, _, _ = select.select([caller.stdout], [], [], seconds)
        return caller.stdout.readline().split() if ready else None

    def next(self, caller, seconds=2.0, rows=""):
        """Ask for a picture and get what is on it."""
        caller.stdin.write(f"{rows}\n")
        caller.stdin.flush()
        return self.answer(caller, seconds)

    def window_size(self, which=0):
        """The size of a window, as the shell knows it."""
        windows = sorted(self.ask("Windows")["Ok"]["Windows"], key=lambda window: window["id"])
        return [str(side) for side in windows[which]["layout"]["window_size"]]

    def second(self):
        """Another window, in another colour."""
        window = self.start([sys.executable, str(HERE / "window.py"), bytes(OTHER).hex()])
        window.stdout.readline()
        time.sleep(0.5)
        return window

    def test_a_shared_screen_shows_what_a_person_sees(self):
        """As it is seen; the next picture waits until something changes."""
        width, height, _ = screen.grab(self.card)
        caller = self.caller("screen")
        seen = self.next(caller)
        self.assertEqual(seen[:2], [str(width), str(height)])
        self.assertEqual(without_handle(seen[2:]), names(BLACK, WINDOW, ACCENT))
        self.assertIsNone(self.next(caller, 0.4), "a still screen gives no second picture at once")
        self.act("FullscreenWindow", id=None)
        self.assertIn(bytes(WINDOW).hex(), self.answer(caller))

    def test_a_change_between_two_pictures_is_not_lost(self):
        """The program was busy with the last picture when the screen changed."""
        caller = self.caller("screen")
        self.next(caller)
        self.act("FullscreenWindow", id=None)
        time.sleep(0.5)
        self.assertEqual(self.next(caller)[2:], names(WINDOW))

    def test_a_shared_window_shows_nothing_else(self):
        """Whole, with its corners, also after it has left the screen."""
        caller = self.caller("0")
        self.assertEqual(self.next(caller), [*self.window_size(), *names(WINDOW)])
        self.assertIsNone(self.next(caller, 0.4), "a still window gives no second picture at once")
        self.act("ToggleOverview")
        self.assertIsNone(self.answer(caller, 0.1), "the screen changed, and the window did not")
        self.act("ToggleOverview")
        self.second()
        other = self.caller("1")
        self.assertEqual(self.next(other), [*self.window_size(1), *names(OTHER)])
        self.act("FullscreenWindow", id=None)
        self.assertEqual(self.next(self.caller("0"))[2:], names(WINDOW), "it is out of sight now")

    def test_a_shared_window_fits_into_memory_with_longer_rows(self):
        """As the dock gives it, which showed no small pictures."""
        self.assertEqual(self.next(self.caller("0"), rows="wide"), [*self.window_size(), *names(WINDOW)])

    def test_each_window_has_its_number_in_the_list(self):
        """Two windows may have one title, and the question must know which is which."""
        self.second()
        told = self.start([sys.executable, str(HERE / "caller.py"), "list"]).communicate(timeout=5)[0].split()
        windows = self.ask("Windows")["Ok"]["Windows"]
        self.assertEqual(sorted(told), sorted(str(window["id"]) for window in windows))

    def test_a_still_window_is_sent_again(self):
        """Who joins a call late has missed the first picture. One each second is enough."""
        for what in ("0", "screen"):
            caller, start = self.caller(what), time.monotonic()
            pictures = [self.next(caller) for _ in range(4)]
            self.assertEqual(pictures, [pictures[0]] * 4, what)
            self.assertGreater(time.monotonic() - start, 2, "not more often")
            self.assertLess(time.monotonic() - start, 5)

    def test_a_new_size_is_said(self):
        """The picture for the old size fails, and the next one fits."""
        caller = self.caller("0")
        self.next(caller)
        self.act("FullscreenWindow", id=None)
        time.sleep(0.5)
        self.assertEqual(self.next(caller), ["failed"])
        width, height, _ = screen.grab(self.card)
        self.assertEqual(self.next(caller), [str(width), str(height), *names(WINDOW)])

    def test_the_end_of_a_window_ends_its_sharing(self):
        """The person on the other side does not see the next one."""
        window = self.second()
        caller = self.caller("1")
        self.next(caller)
        window.kill()
        time.sleep(0.5)
        self.assertEqual(self.next(caller), ["stopped"])

    def test_a_shared_screen_that_is_locked_shows_the_lock(self):
        """A shared screen shows the lock, and a shared window stands still."""
        whole, one = self.caller("screen"), self.caller("0")
        self.next(whole)
        lock = self.start([sys.executable, str(HERE / "locker.py"), bytes(LOCK).hex()])
        self.assertEqual(lock.stdout.readline(), "locked\n")
        self.sees(LOCK)
        self.assertEqual(self.next(whole)[2:], names(LOCK))
        self.assertIsNone(self.next(one), "nothing of a window while the screen is locked")
        lock.stdin.write("unlock\n")
        lock.stdin.flush()
        self.sees(BLACK, WINDOW, ACCENT)
        self.assertEqual(self.answer(one)[2:], names(WINDOW))

    def test_a_shared_window_can_show_the_pointer(self):
        """The arrow is on it; when nobody shares any more, the work for it ends."""
        with pointer() as go:
            go(0.25, 0.5, press=False)
            caller = self.caller("0+")
            self.assertGreater(len(self.next(caller)[2:]), 1)
        caller.kill()
        caller.wait()
        time.sleep(1)
        self.sees(BLACK, WINDOW, ACCENT)

    def test_a_program_that_leaves_does_no_harm(self):
        """In the middle of a picture, too."""
        caller = self.caller("screen")
        self.next(caller)
        self.assertIsNone(self.next(caller, 0.1))
        caller.kill()
        self.act("FullscreenWindow", id=None)
        self.sees(WINDOW)


if __name__ == "__main__":
    unittest.main()

#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""What lies behind a panel is soft where the panel asks for it.

Run it as `session_test.py` is run. It takes about fifteen seconds.
"""

import struct
import tempfile
import time
import unittest

import look_test
import screen
from keyboard import keyboard
from programs_test import Programs

DARK, LIGHT, CLEAR, RED = 0xFF000000, 0xFFFFFFFF, 0, 0xFFFF0000
TOP, OVERLAY, BACKGROUND = 2, 3, 0
EVERY_EDGE, HIGH, GAP = 15, 200, 13


def halves(program, surface, size, left, right, border=None):
    """Paint a surface: its left part and its right one, each a half without a `border`."""
    wide, high = size
    border = border or wide // 2
    row = struct.pack("<I", left) * border + struct.pack("<I", right) * (wide - border)
    with tempfile.TemporaryFile() as file:
        file.write(row * high)
        file.flush()
        pool, buffer = program.new(), program.new()
        program.send(program.shm, 0, pool, wide * high * 4, fd=file.fileno())
        program.send(pool, 0, buffer, 0, wide, high, wide * 4, 0)
    program.send(surface, 1, buffer, 0, 0)
    program.send(surface, 2, 0, 0, wide, high)
    program.send(surface, 6)


class Glass(Programs):
    """Surfaces of clear glass, and what is behind them."""

    def sheet(self, program, over, left, right):
        """A surface over the whole screen. The surface and its size."""
        layers = program.bind("zwlr_layer_shell_v1", 4)
        surface, layer = program.new(), program.new()
        program.send(program.compositor, 0, surface)
        program.send(layers, 0, layer, surface, 0, over, "sheet")
        for code, words in ((1, (EVERY_EDGE,)), (2, (-1,))):
            program.send(layer, code, *words)
        program.send(surface, 6)
        program.look()
        serial, *size = struct.unpack("<III", program.last_of(layer, 0))
        program.send(layer, 6, serial)
        halves(program, surface, size, left, right)
        program.look()
        return surface, size

    def soften(self, program, surface, *areas):
        """Ask for blur behind these areas of the surface."""
        manager = program.bind("ext_background_effect_manager_v1")
        effect = program.new()
        program.send(manager, 1, effect, surface)
        self.region(program, surface, effect, *areas)
        return effect

    def region(self, program, surface, effect, *areas):
        """Another region, or none."""
        region = program.new() if areas else 0
        if region:
            program.send(program.compositor, 1, region)
        for code, *area in areas:
            program.send(region, code, *area)
        program.send(effect, 1, region)
        program.send(surface, 6)
        program.look()

    def row(self, high):
        """How light each point of this row is, once the picture rests."""
        time.sleep(0.3)
        wide, _, pixels = screen.grab(self.card)
        return [sum(pixels[3 * (high * wide + x) :][:3]) // 3 for x in range(wide)]

    def assert_sharp(self, row):
        """Dark, and then light."""
        middle = len(row) // 2
        self.assertEqual((row[middle - 1], row[middle]), (0, 255))

    def assert_soft(self, row):
        """It goes from dark to light step by step, over more than 60 points, and never back."""
        middle = len(row) // 2
        self.assertLess(abs(row[middle] - 128), 24)
        self.assertGreater(row[middle - 30], 8)
        self.assertLess(row[middle + 30], 247)
        near = row[middle - 200 : middle + 200]
        self.assertTrue(all(b - a in range(-1, 9) for a, b in zip(near, near[1:])), near)
        self.assertEqual((near[0], near[-1]), (0, 255))


class BlurTests(Glass):
    """A panel of clear glass over a picture that is half dark and half light."""

    def glass(self, turned=False):
        """The picture and the glass in front of it, soft in its upper part."""
        program = self.program()
        below, size = self.sheet(program, TOP, DARK, LIGHT)
        surface, _ = self.sheet(program, OVERLAY, CLEAR, CLEAR)
        if not turned:
            self.assert_sharp(self.row(HIGH // 2))
        effect = self.soften(program, surface, (1, 0, 0, size[0], HIGH))
        return program, below, size, surface, effect

    def test_only_what_the_panel_asks_for_is_soft(self):
        """Below its region everything is as sharp as before."""
        self.glass()
        self.assert_soft(self.row(HIGH // 2))
        for high in (HIGH, HIGH + 1, HIGH * 2):
            self.assert_sharp(self.row(high))

    def test_it_follows_what_is_behind(self):
        """Another picture behind the glass is seen at once, soft again."""
        program, below, size, *_ = self.glass()
        halves(program, below, size, RED, RED)
        program.look()
        self.assertEqual(set(self.row(HIGH // 2)), {85})
        halves(program, below, size, DARK, LIGHT)
        program.look()
        self.assert_soft(self.row(HIGH // 2))

    def test_a_region_may_have_holes_and_may_go(self):
        """What is taken out of it is sharp; without a region all is."""
        program, _, (wide, _), surface, effect = self.glass()
        self.region(program, surface, effect, (1, 0, 0, wide, HIGH), (2, 0, 50, wide, 40))
        self.assert_sharp(self.row(60))
        self.assert_soft(self.row(30))
        self.region(program, surface, effect)
        self.assert_sharp(self.row(30))

    def test_a_sharp_screen_has_it_as_soft(self):
        """With twice as many points for everything, the soft part is twice as wide."""

        def wide(row):
            return sum(26 < light < 229 for light in row)

        program, *_ = self.glass()
        plain = wide(self.row(HIGH // 2))
        program.socket.close()
        (name,) = self.ask("Outputs")["Ok"]["Outputs"]
        self.ask({"Output": {"output": name, "action": {"Scale": {"scale": {"Specific": 2}}}}})
        self.glass(turned=True)
        self.assertAlmostEqual(wide(self.row(HIGH)), 2 * plain, delta=plain / 5)

    def test_a_turned_screen_has_it_the_right_way_round(self):
        """The soft part stays on the panel's upper side, and dark stays dark."""
        (name,) = self.ask("Outputs")["Ok"]["Outputs"]
        for turn in ("90", "180", "270", "Flipped90"):
            with self.subTest(turn=turn):
                self.ask({"Output": {"output": name, "action": {"Transform": {"transform": turn}}}})
                program, *_ = self.glass(turned=True)
                sharp, soft = sorted(self.sides(turn), key=lambda line: -max(b - a for a, b in zip(line, line[1:])))
                self.assert_sharp(sharp)
                self.assert_soft(soft)
                program.socket.close()

    def sides(self, turn):
        """The line near one edge of the panel's height, and the one near the other, from dark to light."""
        time.sleep(0.3)
        wide, high, pixels = screen.grab(self.card)
        light = [sum(pixels[n : n + 3]) // 3 for n in range(0, len(pixels), 3)]
        near = HIGH // 2
        if "90" in turn or "270" in turn:
            pair = [light[x::wide] for x in (near, wide - near)]
        else:
            pair = [light[y * wide :][:wide] for y in (near, high - near)]
        return [line[::-1] for line in pair] if pair[0][0] and pair[1][0] else pair


class WindowTests(Glass):
    """A window of clear glass over the wallpaper, with round corners."""

    sees = look_test.LookTests.sees

    def call(self):
        """With a key for the free desktop."""
        command = look_test.LookTests.call(self)
        with self.config.open("a", encoding="utf-8") as config:
            config.write("binds { Mod+D { show-desktop; }; }\n")
        return command

    def test_a_window_has_it_too(self):
        """Behind its own picture, and not outside its round corners."""
        program = self.program()
        wallpaper, whole = self.sheet(program, BACKGROUND, DARK, LIGHT)
        window = program.open()
        program.look()
        (_, top), size = next(iter(program.windows.values())), next(iter(program.sizes.values()))
        self.assertEqual(program.sizes[top], size)
        halves(program, window, size, CLEAR, CLEAR)
        left = 2 * GAP + size[0]  # beside the first window
        middle, right = left + size[0] // 2, left + size[0]
        halves(program, wallpaper, whole, DARK, LIGHT, right - 3)
        program.look()
        before = [self.row(high)[right - 1] for high in (GAP, HIGH)]
        self.assertEqual(before[1], 255)
        self.soften(program, window, (1, 0, 0, *size))
        after = [self.row(high)[right - 1] for high in (GAP, HIGH)]
        self.assertEqual(after[0], before[0])
        self.assertLess(after[1], 200)
        halves(program, wallpaper, whole, DARK, LIGHT, middle)
        program.look()
        self.assert_soft(self.row(HIGH)[left:right])
        with keyboard() as press:
            time.sleep(0.3)
            press("super+d")
            self.assert_sharp(self.row(HIGH)[left:right])
            press("super+d")
            time.sleep(1)  # until the four parts are home
            self.assert_soft(self.row(HIGH)[left:right])


if __name__ == "__main__":
    unittest.main()

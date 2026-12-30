#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""What programs ask of the desktop beside their windows: to copy, to run in
a sandbox, who draws a frame, a pointer of their own, menus that move.

Run it as `session_test.py` is run. It takes about twenty seconds.
"""

import json
import os
import select
import shutil
import socket
import struct
import sys
import threading
import time
import unittest
from unittest import mock

import screen
from guest import COLOUR, Guest
from keyboard import glass, keyboard, pointer
from locker import paint
from trial import HERE, Trial, colours

HAND, MENU = 0x2E86C1, 0xC0392B
SERVER = 2  # who draws the frame, in both protocols


class Program(Guest):
    """A program inside this test. It reads only when the test looks."""

    def __init__(self):
        """Its events, each as what, which and the rest."""
        super().__init__()
        self.heard = []

    def look(self, seconds=0.3):
        """Take what comes in this time, and answer as a window must."""
        end, fresh = time.monotonic() + seconds, []
        while (left := end - time.monotonic()) > 0:
            if not self.whole() and not select.select([self.socket], [], [], left)[0]:
                break
            event = self.next()
            self.draw(*event)
            fresh.append(event)
        self.heard += fresh
        return fresh

    def whole(self):
        """Whether an event was read already."""
        return len(self.bytes) >= 8 and len(self.bytes) >= struct.unpack_from("<I", self.bytes, 4)[0] >> 16

    def last_of(self, thing, code):
        """The body of the last such event."""
        return next((body for sender, which, body in reversed(self.heard) if (sender, which) == (thing, code)), None)


class NamelessTests(Trial):
    """Windows that do not say which app they are of."""

    def test_flatpak_names_a_window_that_does_not(self):
        """Its first window has no name, as Chrome's; systemd knows whose it is."""
        if not shutil.which("systemd-run") or not os.path.isdir("/run/systemd/system"):
            self.skipTest("no systemd runs here")
        unit = f"app-flatpak-org.example.Two\\x2dwords-{os.getpid()}.scope"
        window = self.start(["systemd-run", "--quiet", "--scope", f"--unit={unit}", sys.executable, str(HERE / "window.py"), "1e6b52"])
        window.stdout.readline()
        names = [w["app_id"] for w in self.ask("Windows")["Ok"]["Windows"]]
        self.assertEqual(sorted(name or "" for name in names), ["", "org.example.Two-words"])


class Programs(Trial):
    """The first window, and programs of the test."""

    def program(self, kind=Program, **env):
        """It connects as the others do."""
        with mock.patch.dict(os.environ, {**self.env, **env}):
            made = kind()
        self.addCleanup(made.socket.close)
        return made

    def own_pointer(self, program, mouse):
        """The program draws the pointer. Returns the number of its arrival."""
        serial = struct.unpack_from("<I", program.last_of(mouse, 0))[0]
        hand = program.new()
        program.send(program.compositor, 0, hand)
        program.send(mouse, 0, serial, hand, 5, 5)
        paint(program, program.shm, hand, (21, 21), HAND)
        program.look()
        return serial

    def where(self, colour):
        """The first place with this colour, as left and top."""
        wide, _, pixels = screen.grab(self.card)
        at = next(n // 3 for n in range(0, len(pixels), 3) if pixels[n : n + 3] == colour.to_bytes(3))
        return at % wide, at // wide

    def bar(self, program, over, edges, high, keys):
        """A bar of the program, painted, with what it wants of the keyboard."""
        layers = program.bind("zwlr_layer_shell_v1", 4)
        surface, layer = program.new(), program.new()
        program.send(program.compositor, 0, surface)
        program.send(layers, 0, layer, surface, 0, over, "bar")
        for code, words in ((0, (0, high)), (1, (edges,)), (2, (-1,)), (4, (keys,))):
            program.send(layer, code, *words)
        program.send(surface, 6)
        program.look()
        serial, wide, high = struct.unpack("<III", program.last_of(layer, 0))
        program.send(layer, 6, serial)
        paint(program, program.shm, surface, (wide, high), MENU)
        program.look()
        return surface


class ProgramTests(Programs):
    """What such a program asks for."""

    def copying(self, program):
        """A program with a clipboard, which need not have a window."""
        manager = program.bind("ext_data_control_manager_v1")
        device = program.new()
        program.send(manager, 1, device, program.seat)
        return manager, device

    def test_one_program_copies_and_another_pastes(self):
        """The clipboard, and what is only marked, each with its own text."""
        giver, taker = self.program(), self.program()
        manager, device = self.copying(giver)
        _, other = self.copying(taker)
        texts = {}
        for code, text in ((0, b"copied"), (2, b"marked")):
            source = giver.new()
            texts[source] = text
            giver.send(manager, 0, source)
            giver.send(source, 0, "text/plain")
            giver.send(device, code, source)
        taker.look()
        for event, text in ((1, b"copied"), (3, b"marked")):
            offer = struct.unpack("<I", taker.last_of(other, event))[0]
            self.assertIn(b"text/plain", taker.last_of(offer, 0))
            end, start = os.pipe()
            taker.send(offer, 0, "text/plain", fd=start)
            os.close(start)
            asked = [(sender, body) for sender, code, body in giver.look() if sender in texts and code == 0]
            self.assertEqual([texts[sender] for sender, _ in asked], [text])
            file = giver.files.pop()
            os.write(file, texts[asked[0][0]])
            os.close(file)
            with open(end, "rb") as paper:
                self.assertEqual(paper.read(), text)

    def test_a_sandbox_sees_less(self):
        """It has windows, but no clipboard of others, no picture of the screen and no lock."""
        maker = self.program()
        manager = maker.bind("wp_security_context_manager_v1")
        path = os.path.join(self.folder.name, "sandbox-0")
        end, start = os.pipe()
        with socket.socket(socket.AF_UNIX) as door:
            door.bind(path)
            door.listen()
            context = maker.new()
            maker.send(manager, 1, context, fd=(door.fileno(), end))
            for code, word in ((1, "org.flatpak"), (2, "org.beonux.Test"), (3, "1")):
                maker.send(context, code, word)
            maker.send(context, 4)
            maker.look()
        os.close(end)
        inside = self.program(WAYLAND_DISPLAY="sandbox-0")
        hidden = set(maker.globals) - set(inside.globals)
        self.assertLessEqual(
            {
                "ext_data_control_manager_v1",
                "ext_session_lock_manager_v1",
                "wp_security_context_manager_v1",
                "zwlr_foreign_toplevel_manager_v1",
                "zwlr_layer_shell_v1",
                "zwlr_screencopy_manager_v1",
            },
            hidden,
        )
        inside.open()
        inside.look()
        self.assertEqual(len(self.ask("Windows")["Ok"]["Windows"]), 2)
        os.close(start)

    def test_pictures_of_the_card_come_with_its_name(self):
        """The shell asks for the name at once, and an offer without one would end it. This computer
        draws without a card, so there is no offer here."""
        self.assertGreaterEqual(self.program().versions.get("zwp_linux_dmabuf_v1", 4), 4)

    def test_no_program_draws_a_frame(self):
        """Whichever way it asks, also when it changes its mind."""
        program = self.program()
        old = program.bind("org_kde_kwin_server_decoration_manager")
        new = program.bind("zxdg_decoration_manager_v1")
        surface = program.open()
        (top,) = program.sizes
        first, second = program.new(), program.new()
        program.send(old, 0, first, surface)
        program.send(first, 1, 1)  # it would like to draw its own
        program.send(new, 1, second, top)
        for change in ((), (2,), (1, 1), (2,)):
            if change:
                program.send(second, *change)
            program.look()
            self.assertEqual(struct.unpack("<I", program.last_of(second, 0))[0], SERVER)
        self.assertEqual(struct.unpack("<I", program.last_of(old, 0))[0], SERVER)
        program.send(second, 0)
        program.look()

    def test_a_program_draws_its_own_pointer(self):
        """And hides it, as a player does while a film runs."""
        program = self.program()
        mouse = program.new()
        program.send(program.seat, 0, mouse)
        program.open()
        program.look()
        with pointer() as go:
            go(0.75, 0.5, press=False)
            program.look()
            serial = self.own_pointer(program, mouse)
            self.assertIn(HAND.to_bytes(3), colours(self.card))
            program.send(mouse, 0, serial, 0, 0, 0)
            program.look()
            self.assertNotIn(HAND.to_bytes(3), colours(self.card))

    def test_a_window_that_comes_under_a_resting_pointer_hears_of_it(self):
        """Else a click without a move goes to what was there before."""
        program = self.program()
        mouse = program.new()
        program.send(program.seat, 0, mouse)
        program.open()
        program.look()
        with pointer() as go:
            go(0.25, 0.5, press=False)
            program.look()
            self.assertIsNone(program.last_of(mouse, 0), "it is over the first window")
            self.act("FullscreenWindow", id=2)
            program.look(0.6)
            x, y = struct.unpack("<2i", program.last_of(mouse, 0)[-8:])
            wide, _, pixels = screen.grab(self.card)
            self.assertAlmostEqual(x / 256 / wide, 0.25, delta=0.01)
            self.assertAlmostEqual(y / 256 / (len(pixels) // 3 // wide), 0.5, delta=0.01)
            go(0.25, 0.5)
            program.look()
            self.assertIsNotNone(program.last_of(mouse, 3), "the click")
            self.act("FullscreenWindow", id=2)
            program.look(0.6)
            self.assertIsNotNone(program.last_of(mouse, 1), "it left")

    def test_a_menu_moves(self):
        """A list that follows what a person types does the first."""
        program = self.program()
        shell = program.bind("xdg_wm_base", 3)
        program.open()
        program.look()
        (window,) = program.windows
        spots = []
        for at in ((100, 100), (150, 121)):
            spot = program.new()
            program.send(shell, 1, spot)
            for code, words in ((1, (90, 55)), (2, (*at, 1, 1))):
                program.send(spot, code, *words)
            spots.append(spot)
        surface, frame, popup = (program.new() for _ in range(3))
        program.send(program.compositor, 0, surface)
        program.send(shell, 2, frame, surface)
        program.send(frame, 2, popup, window, spots[0])
        program.windows[frame], program.sizes[popup] = (surface, popup), (90, 55)
        program.send(surface, 6)
        program.look()
        first = struct.unpack("<4i", program.last_of(popup, 0))
        program.send(popup, 2, spots[1], 34)
        program.look()
        self.assertEqual(struct.unpack("<I", program.last_of(popup, 2))[0], 34)
        second = struct.unpack("<4i", program.last_of(popup, 0))
        self.assertEqual((second[0] - first[0], second[1] - first[1], second[2:]), (50, 21, (90, 55)))

    def test_a_finger_beside_a_menu_closes_it(self):
        """And does nothing else; a finger on the menu is the menu's."""
        program = self.program()
        mouse = program.new()
        program.send(program.seat, 0, mouse)
        program.open()
        program.look()
        (window,) = program.windows
        with pointer() as go, glass() as tap:
            fingers = program.new()  # there is a touch screen only now
            program.send(program.seat, 2, fingers)
            go(0.75, 0.5)
            program.look()
            serial = struct.unpack_from("<I", program.last_of(mouse, 3))[0]
            spot, surface, frame, popup = (program.new() for _ in range(4))
            program.send(program.shell, 1, spot)
            program.send(spot, 1, 90, 55)
            program.send(spot, 2, 0, 0, 1, 1)
            program.send(spot, 4, 8)  # to the right of the corner and below it
            program.send(program.compositor, 0, surface)
            program.send(program.shell, 2, frame, surface)
            program.send(frame, 2, popup, window, spot)
            program.send(popup, 1, program.seat, serial)
            program.windows[frame], program.sizes[popup] = (surface, popup), (90, 55)
            program.send(surface, 6)
            program.look()
            wide, _, pixels = screen.grab(self.card)
            high = len(pixels) // 3 // wide
            left = self.where(COLOUR)
            tap((left[0] + 21) / wide, (left[1] + 13) / high)
            program.look()
            self.assertIsNone(program.last_of(popup, 1), "a finger on it")
            self.assertEqual(struct.unpack_from("<III", program.last_of(fingers, 0))[2], surface)
            before = len([1 for sender, code, _ in program.heard if (sender, code) == (fingers, 0)])
            tap(0.25, 0.5)
            program.look()
            self.assertIsNotNone(program.last_of(popup, 1), "it is told to close")
            after = len([1 for sender, code, _ in program.heard if (sender, code) == (fingers, 0)])
            self.assertEqual(before, after)
            focused = next(w["id"] for w in self.ask("Windows")["Ok"]["Windows"] if w["is_focused"])
            self.assertEqual(focused, 2)

    def awake(self):
        """The app that keeps the screen awake, as a shell that begins to listen hears it."""
        with socket.socket(socket.AF_UNIX) as shell:
            shell.connect(self.env["NIRI_SOCKET"])
            shell.settimeout(3)
            shell.sendall(b'"EventStream"\n')
            return next(json.loads(line)["BeonuxAwake"]["app"] for line in shell.makefile() if "BeonuxAwake" in line)

    def test_a_film_that_ends_lets_the_screen_rest(self):
        """Nobody touches anything for half a second then."""
        program = self.program()
        surface = program.open()
        manager = program.bind("zwp_idle_inhibit_manager_v1")
        film = program.new()
        program.send(manager, 1, film, surface)
        notifier = program.bind("ext_idle_notifier_v1")
        notice = program.new()
        program.send(notifier, 1, notice, 500, program.seat)
        program.look(1)
        self.assertIsNone(program.last_of(notice, 0))
        app = self.ask("FocusedWindow")["Ok"]["FocusedWindow"]["app_id"]
        self.assertEqual(self.awake(), app, "the bar can name it")
        program.send(film, 0)
        program.look(1)
        self.assertIsNone(self.awake())
        self.assertIsNotNone(program.last_of(notice, 0))

    def test_a_lock_taken_back_opens_the_screen(self):
        """A program that asks for the lock and at once does not want it."""
        program = self.program()
        manager, lock = program.bind("ext_session_lock_manager_v1"), program.new()
        program.send(manager, 1, lock)
        program.send(lock, 0)
        program.look()
        self.assertIn(bytes((0xF2, 0xEC, 0xE3)), colours(self.card))
        locker = self.start([sys.executable, str(HERE / "locker.py"), "5a2d82"])
        self.assertEqual(locker.stdout.readline(), "locked\n")

    def test_a_dock_that_stops_hears_no_more(self):
        """It says so first."""
        program = self.program()
        dock = program.bind("zwlr_foreign_toplevel_manager_v1", 3)
        program.look()
        self.assertIsNotNone(program.last_of(dock, 0))
        program.send(dock, 0)
        program.look()
        self.assertIsNotNone(program.last_of(dock, 1))
        self.start([sys.executable, str(HERE / "window.py"), "1e6b52"]).stdout.readline()
        self.assertEqual(program.look(), [])

    def test_a_game_says_where_the_pointer_was(self):
        """It holds the pointer still and draws its own; let go, the pointer is there."""
        program = self.program()
        constraints = program.bind("zwp_pointer_constraints_v1")
        mouse = program.new()
        program.send(program.seat, 0, mouse)
        surface = program.open()
        program.look()
        with pointer() as go:
            go(0.75, 0.5, press=False)
            program.look()
            self.own_pointer(program, mouse)
            x, y = struct.unpack("<2i", program.last_of(mouse, 0)[-8:])
            before = self.where(HAND)
            held = program.new()
            program.send(constraints, 1, held, surface, mouse, 0, 1)
            program.look()
            self.assertIsNotNone(program.last_of(held, 0), "it is held")
            program.send(held, 1, x + 34 * 256, y + 21 * 256)
            program.send(surface, 6)
            program.look()
            program.send(held, 0)
            program.look()
            self.assertEqual(self.where(HAND), (before[0] + 34, before[1] + 21))

    def test_a_bar_has_menus(self):
        """Below it and over the windows."""
        program = self.program()
        layers = program.bind("zwlr_layer_shell_v1", 3)
        surface, layer = program.new(), program.new()
        program.send(program.compositor, 0, surface)
        program.send(layers, 0, layer, surface, 0, 2, "bar")
        program.send(layer, 0, 0, 39)
        program.send(layer, 1, 1 | 4 | 8)
        program.send(surface, 6)
        program.look()
        serial, wide, high = struct.unpack("<III", program.last_of(layer, 0))
        program.send(layer, 6, serial)
        paint(program, program.shm, surface, (wide, high), HAND)
        spot, menu, frame, popup = (program.new() for _ in range(4))
        program.send(program.shell, 1, spot)
        program.send(spot, 1, 90, 55)
        program.send(spot, 2, 100, 60, 1, 1)
        program.send(program.compositor, 0, menu)
        program.send(program.shell, 2, frame, menu)
        program.send(frame, 2, popup, 0, spot)
        program.send(layer, 5, popup)
        program.send(menu, 6)
        program.look()
        *_, serial = struct.unpack("<I", program.last_of(frame, 0))
        program.send(frame, 4, serial)
        paint(program, program.shm, menu, (90, 55), MENU)
        program.look()
        self.assertIn(MENU.to_bytes(3), colours(self.card))

    def test_a_window_that_floats_has_no_neighbours(self):
        """A program keeps the size of a tiled window, so one that floats is not told that it is."""
        program = self.program()
        program.open()
        program.look()
        (top,) = program.sizes

        def tiled():
            """The states of the four sides, 5 to 8, in the last configure."""
            body = program.last_of(top, 0)
            states = struct.unpack(f"<{(len(body) - 12) // 4}I", body[12:])
            return [state for state in states if 5 <= state <= 8]

        self.assertEqual(tiled(), [5, 6, 7, 8])
        for floats in (True, False):
            self.act("ToggleWindowFloating", id=None)
            program.look()
            self.assertEqual(tiled(), [] if floats else [5, 6, 7, 8])

    def test_a_window_floats_where_its_title_bar_is_let_go(self):
        """Far enough down it is not put away; with Super it would be."""
        self.act("CloseWindow", id=1)
        program = self.program()
        mouse = program.new()
        program.send(program.seat, 0, mouse)
        surface = program.open()
        program.look()
        with pointer() as go:
            pulled = threading.Thread(target=go, args=(0.3, 0.3), kwargs={"to": (0.5, 0.6), "rest": 0.5})
            pulled.start()
            press = next(e for _ in range(20) for e in program.look(0.05) if e[:2] == (mouse, 3))
            serial = struct.unpack_from("<I", press[2])[0]
            program.send(next(t for s, t in program.windows.values() if s == surface), 5, program.seat, serial)
            program.look(0.2)
            pulled.join()
        program.look()
        (window,) = self.ask("Windows")["Ok"]["Windows"]
        self.assertIsNotNone(window["workspace_id"], "not put away")
        self.assertTrue(window["is_floating"])

    def test_a_menu_without_keys_leaves_them_to_its_bar(self):
        """A click on it reaches the menu, and the bar keeps the keyboard: a
        program that loses it during a click drops the click."""
        program = self.program()
        keys, mouse = program.new(), program.new()
        program.send(program.seat, 1, keys)
        program.send(program.seat, 0, mouse)
        dock = self.bar(program, 2, 1 | 4 | 8, 39, 2)
        with pointer() as go:
            go(0.5, 0.01)
            program.look()
            self.assertEqual(struct.unpack_from("<2I", program.last_of(keys, 1))[1], dock)
            self.bar(program, 3, 15, 0, 0)
            program.heard.clear()
            go(0.5, 0.75)
            program.look()
            self.assertIsNotNone(program.last_of(mouse, 3), "the menu hears the click")
            self.assertIsNone(program.last_of(keys, 2), "the bar keeps the keys")

    def keys_leave_a_bar(self, over, edges, high):
        """A dock has the keys; then a click further down, on a window or on
        this bar without keys."""
        program = self.program()
        keys = program.new()
        program.send(program.seat, 1, keys)
        if over is None:
            program.open()
            program.look()
        else:
            self.bar(program, over, edges, high, 0)
        dock = self.bar(program, 2, 1 | 4 | 8, 39, 2)
        with pointer() as go:
            go(0.5, 0.01)
            program.look()
            self.assertEqual(struct.unpack_from("<2I", program.last_of(keys, 1))[1], dock)
            program.heard.clear()
            go(0.75, 0.75)
            program.look()
            left = program.last_of(keys, 2)
            self.assertIsNotNone(left, "the dock loses the keys")
            self.assertEqual(struct.unpack("<2I", left)[1], dock)

    def test_a_window_takes_the_keys_from_a_bar(self):
        """A click on it ends what the bar had."""
        self.keys_leave_a_bar(None, 0, 0)

    def test_a_wallpaper_gives_the_keys_back(self):
        """Else a person types into a dock that nobody uses any more."""
        self.act("CloseWindow", id=1)
        self.keys_leave_a_bar(0, 15, 0)

    def test_a_bar_without_keys_gives_them_back(self):
        """Its empty part is no menu."""
        self.keys_leave_a_bar(2, 2 | 4 | 8, 377)

    def test_another_console_that_is_not_there(self):
        """The key asks for it; nothing else happens."""
        with keyboard() as press:
            press("ctrl+alt+f3")
        self.assertIn("Ok", self.ask("Version"))


if __name__ == "__main__":
    unittest.main()

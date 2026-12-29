#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""What happens seldom in a program: a wish that comes too late or makes no
sense. Nothing of it may end the desktop or give a program more than it has.

Run it as `session_test.py` is run.
"""

import contextlib
import json
import pathlib
import socket
import struct
import subprocess
import tempfile
import threading
import time
import unittest

import programs_test
import trial
from edges import CLICK, LOCK, Edges
from keyboard import mouse, pointer
from trial import colours


class WordTests(Edges):
    """Programs that say something unusual."""

    def test_a_program_copies_only_while_it_is_in_use(self):
        """Copied with a key, the old way: the text is there for the next one."""
        giver = self.program()
        keys = giver.new()
        giver.send(giver.seat, 1, keys)
        giver.open()
        giver.look(0.8)
        serial = struct.unpack_from("<I", giver.last_of(keys, 1))[0]
        for name, code, more in (("wl_data_device_manager", 1, (serial,)), ("zwp_primary_selection_device_manager_v1", 0, (serial,))):
            manager, device, source = giver.bind(name), giver.new(), giver.new()
            giver.send(manager, 1, device, giver.seat)
            giver.send(manager, 0, source)
            giver.send(source, 0, "text/plain")
            giver.send(device, code, source, *more)
        giver.look()
        taker, devices = self.program(), []
        for name in ("wl_data_device_manager", "zwp_primary_selection_device_manager_v1"):
            manager, device = taker.bind(name), taker.new()
            taker.send(manager, 1, device, taker.seat)
            devices.append(device)
        taker.open()
        taker.look(0.8)
        for device, event in zip(devices, (5, 1), strict=True):
            self.assertNotEqual(struct.unpack("<I", taker.last_of(device, event))[0], 0)

    def test_a_dock_hears_new_names_and_may_stop_early(self):
        """The title and the app of a window change; then the dock forgets it."""
        dock, program = self.program(), self.program()
        manager = dock.bind("zwlr_foreign_toplevel_manager_v1", 3)
        program.open()
        program.look()
        dock.look()
        ((_, top),) = program.windows.values()
        program.send(top, 2, "A new page")
        program.send(top, 3, "org.beonux.Test")
        program.look()
        dock.look()
        texts = b"".join(body for _, code, body in dock.heard if code in (0, 1) and len(body) > 8)
        self.assertIn(b"A new page", texts)
        self.assertIn(b"org.beonux.Test", texts)
        handle = struct.unpack("<I", dock.last_of(manager, 0))[0]
        dock.send(handle, 7)
        dock.look()
        self.alive()

    def test_a_menu_may_not_take_the_keys_without_a_press(self):
        """It names no key and no click of a person, so it is closed or gets nothing."""
        program = self.program()
        program.open()
        program.look()
        (window,) = program.windows
        spot, surface, frame, popup = (program.new() for _ in range(4))
        program.send(program.shell, 1, spot)
        program.send(spot, 1, 90, 55)
        program.send(spot, 2, 100, 60, 1, 1)
        program.send(program.compositor, 0, surface)
        program.send(program.shell, 2, frame, surface)
        program.send(frame, 2, popup, window, spot)
        program.send(popup, 1, program.seat, 1)
        program.send(surface, 6)
        program.look()
        self.alive()

    def menu(self, program, holder, serial=None, bar=False):
        """A menu of a window, of a menu or of a bar, that may ask for the keys."""
        spot, surface, frame, popup = (program.new() for _ in range(4))
        program.send(program.shell, 1, spot)
        program.send(spot, 1, 90, 55)
        program.send(spot, 2, 100, 10, 1, 1)
        program.send(program.compositor, 0, surface)
        program.send(program.shell, 2, frame, surface)
        program.send(frame, 2, popup, 0 if bar else holder, spot)
        if bar:
            program.send(holder, 5, popup)
        if serial is not None:
            program.send(popup, 1, program.seat, serial)
        program.windows[frame], program.sizes[-popup] = (surface, -popup), (90, 55)
        program.send(surface, 6)
        return frame, popup

    def test_menus_of_what_is_not_there_yet(self):
        """Of a window without a place, and of a bar: both get a size."""
        program = self.program()
        surface, window, top = (program.new() for _ in range(3))
        program.send(program.compositor, 0, surface)
        program.send(program.shell, 2, window, surface)
        program.send(window, 1, top)
        _, early = self.menu(program, window)
        program.look()
        self.assertIsNotNone(program.last_of(early, 0))
        program.send(top, 0)
        program.look()
        self.bar(program, 2, 1 | 4 | 8, 39, 0)
        (layer,) = [thing for thing, code, body in program.heard if code == 0 and len(body) == 12 and thing > top]
        _, menu = self.menu(program, layer, bar=True)
        program.look()
        self.assertIsNotNone(program.last_of(menu, 0))
        self.alive()

    def test_a_menu_that_uses_an_old_click_is_closed(self):
        """Somebody else's press is not its own: it is closed."""
        program = self.program()
        hand = program.new()
        program.send(program.seat, 0, hand)
        program.open()
        program.look()
        (window,) = program.windows
        with pointer() as go:
            pulled = threading.Thread(target=go, args=(0.75, 0.5), kwargs={"to": (0.76, 0.5), "rest": 0.6})
            pulled.start()
            next(e for _ in range(20) for e in program.look(0.05) if e[:2] == (hand, CLICK))
            _, popup = self.menu(program, window, serial=1)
            program.look(0.3)
            pulled.join()
        self.assertIsNotNone(program.last_of(popup, 1), "closed")
        self.alive()

    def test_a_menu_below_another_may_not_take_the_keys(self):
        """The program breaks the rules, and is told so; nobody else suffers."""
        program = self.program()
        program.open()
        program.look()
        (window,) = program.windows
        self.menu(program, window, serial=1)
        program.look()
        with self.assertRaises(SystemExit):
            self.menu(program, window, serial=1)
            program.look()
        self.alive()

    def test_a_frame_that_is_given_back(self):
        """The window stays without one."""
        program = self.program()
        with contextlib.redirect_stdout(None):
            program.open(frame=True)
        asked = program.last
        program.look()
        program.send(asked, 0)
        program.look()
        self.alive()

    def test_who_was_refused_the_light_changes_nothing(self):
        """Only the program that holds a screen's colours sets them."""
        colours_of = [self.program(), self.program()]
        for program in colours_of:
            output, manager, light = program.bind("wl_output"), program.bind("zwlr_gamma_control_manager_v1"), program.new()
            program.send(manager, 0, light, output)
            program.look()
        with tempfile.TemporaryFile() as file:
            program.send(light, 0, fd=file.fileno())
        program.look()
        self.alive()

    def test_the_shell_ends_while_it_listens(self):
        """The next news goes to nobody."""
        with socket.socket(socket.AF_UNIX) as shell:
            shell.connect(self.env["NIRI_SOCKET"])
            shell.sendall(b'"EventStream"\n')
            shell.recv(9)
        for on in (True, False, True):
            self.act("ReduceMotion", on=on)
            self.act("FullscreenWindow", id=None)
        self.alive()

    def test_a_hint_of_a_game_that_is_gone_from_the_screen(self):
        """Where its pointer was counts only while it is below ours."""
        program = self.program()
        holder, hand = program.bind("zwp_pointer_constraints_v1"), program.new()
        program.send(program.seat, 0, hand)
        surface = program.open()
        held = program.new()
        program.send(holder, 1, held, surface, hand, 0, 2)
        program.look()
        with mouse() as push:
            for _ in range(200):
                push(9, 5)
                if any(e[:2] == (held, 0) for e in program.look(0.02)):
                    break
            self.act("FocusWorkspace", reference={"Index": 2})
            program.look()
            program.send(held, 1, 256, 256)
            program.send(surface, 6)
            program.look()
        self.alive()

    def test_only_the_button_that_is_down_moves_a_window(self):
        """An old number moves nothing; pulled without a side, a window comes along."""
        self.act("CloseWindow", id=1)
        program = self.program()
        hand = program.new()
        program.send(program.seat, 0, hand)
        program.open()
        program.look()
        ((_, top),) = program.windows.values()
        floats = []
        with pointer() as go:
            for words in ((5, 1), (6, None, 0)):
                pulled = threading.Thread(target=go, args=(0.3, 0.3), kwargs={"to": (0.5, 0.6), "rest": 0.4})
                pulled.start()
                press = next(e for _ in range(20) for e in program.look(0.05) if e[:2] == (hand, CLICK))
                serial = struct.unpack_from("<I", press[2])[0]
                code, *rest = words
                program.send(top, code, program.seat, *(serial if word is None else word for word in rest))
                program.look(0.2)
                pulled.join()
                program.look()
                floats.append(self.ask("Windows")["Ok"]["Windows"][0]["is_floating"])
        self.assertEqual(floats, [False, True])

    def test_a_pointer_that_is_destroyed_leaves_the_arrow(self):
        """The program forgets the picture it had drawn."""
        program = self.program()
        hand = program.new()
        program.send(program.seat, 0, hand)
        program.open()
        program.look()
        with pointer() as go:
            go(0.75, 0.5, press=False)
            program.look()
            self.own_pointer(program, hand)
            self.assertIn(programs_test.HAND.to_bytes(3), colours(self.card))
            program.send(program.last - 2, 0)  # the surface, before the file and the picture on it
            go(0.75, 0.52, press=False)
            program.look()
            self.assertNotIn(programs_test.HAND.to_bytes(3), colours(self.card))
        self.alive()

    def test_pictures_and_light_that_are_given_back(self):
        """Without being used: the makers of pictures and a light that was refused."""
        first, second = self.program(), self.program()
        lights = []
        for program in (first, second):
            output, manager = program.bind("wl_output"), program.bind("zwlr_gamma_control_manager_v1")
            lights.append(program.new())
            program.send(manager, 0, lights[-1], output)
            program.look()
        self.assertIsNotNone(second.last_of(lights[1], 1), "refused")
        second.send(lights[1], 1)
        maker, output, frame = first.bind("zwlr_screencopy_manager_v1", 3), first.bind("wl_output"), first.new()
        first.send(maker, 0, frame, 0, output)
        first.look()
        first.send(frame, 1)
        first.send(maker, 2)
        for program in (first, second):
            program.look()
        self.alive()

    def test_a_refused_lock_shows_nothing(self):
        """Its surface has no place, whatever it draws."""
        lock = self.lock()
        program = self.program()
        output, manager, other = program.bind("wl_output"), program.bind("ext_session_lock_manager_v1"), program.new()
        program.send(manager, 1, other)
        surface, shown = program.new(), program.new()
        program.send(program.compositor, 0, surface)
        program.send(other, 1, shown, surface, output)
        program.look()
        self.assertIsNotNone(program.last_of(other, 1), "refused")
        self.assertIsNone(program.last_of(shown, 0), "it has no size")
        self.assertEqual(colours(self.card), {bytes.fromhex(LOCK)})
        lock.communicate("unlock\n")

    def test_what_the_socket_cannot_do(self):
        """No request, no such window, a line without an end, and one that hangs up at once."""
        with socket.socket(socket.AF_UNIX) as shell:
            shell.connect(self.env["NIRI_SOCKET"])
            shell.sendall(b"nonsense\n")
            self.assertIn("Err", json.loads(shell.makefile().readline()))
        self.assertIn("Err", self.act("FocusWindow", id=99))
        for last in (b'"Version"\n', b'"Vers'):
            with socket.socket(socket.AF_UNIX) as shell:
                shell.connect(self.env["NIRI_SOCKET"])
                shell.sendall(last)
                shell.shutdown(socket.SHUT_WR)
                time.sleep(0.1)
        self.alive()

    def test_a_picture_of_a_window_can_show_the_pointer(self):
        """The arrow is on it."""
        sizes = []
        with pointer() as go:
            go(0.25, 0.5, press=False)
            for shown in (False, True):
                path = pathlib.Path(self.folder.name) / f"{shown}.png"
                self.assertIn("Ok", self.act("ScreenshotWindow", id=1, path=str(path), write_to_disk=True, show_pointer=shown))
                sizes.append(path.read_bytes())
        self.assertNotEqual(*sizes)

    def test_help_names_what_can_be_asked(self):
        """It names what can be asked."""
        said = subprocess.run([trial.PROGRAM, "--help"], check=True, capture_output=True, text=True).stdout
        self.assertIn("msg", said)


if __name__ == "__main__":
    unittest.main()

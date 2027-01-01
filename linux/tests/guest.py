#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""A program that asks for one thing, for `guest_test.py`.

Its first argument says what: "frame", "front", "scale", "idle", "film",
"still", "inside", "pinch", "shape", "bar", "dialog", "menu", "pill", "agent", "tool", "touch", "presses", "asks",
"fixed", "late" or "choice". It prints what it is told. "front" waits for a line on its input
between two tries.
"""

import os
import socket
import struct
import sys
import threading

from locker import Wayland, paint

COLOUR = 0x5A2D82


def number(data):
    """A number with 24 bits before the point and 8 after."""
    return struct.unpack("<i", data)[0] / 256


class Guest(Wayland):
    """A program with one or two windows."""

    def __init__(self):
        super().__init__()
        self.find()
        self.compositor = self.bind("wl_compositor", 4)
        self.shm, self.shell = self.bind("wl_shm"), self.bind("xdg_wm_base", 2)
        self.seat = self.bind("wl_seat")
        self.windows, self.sizes = {}, {}

    def open(self, frame=False, scales=None, parent=None, only=None):
        """A window; it is drawn when its size comes. Its surface.

        With the manager of `scales`, the next object tells its scale. A window
        with `only` has that one size.
        """
        manager = self.bind("zxdg_decoration_manager_v1") if frame else None
        surface, window, top = self.new(), self.new(), self.new()
        self.send(self.compositor, 0, surface)
        self.send(self.shell, 2, window, surface)
        self.send(window, 1, top)
        self.windows[window], self.sizes[top] = (surface, top), (0, 0)
        if parent:
            self.send(top, 1, parent)
            self.sizes[top] = (300, 200)
        if only:
            self.only(top, only)
        if scales:
            self.send(scales, 1, self.new(), surface)
        if frame:
            asked = self.new()
            self.send(manager, 1, asked, top)
            self.send(asked, 1, 1)  # it wants to draw its own
            self.send(surface, 6)
            print("frame", *struct.unpack("<I", self.until(asked, 0)), flush=True)
        self.send(surface, 6)
        return surface

    def only(self, top, size):
        """The largest size of a window, and the smallest, are this one."""
        self.send(top, 7, *size)
        self.send(top, 8, *size)

    def until(self, thing, *codes):
        """The body of the next such event; the windows draw meanwhile."""
        while True:
            sender, code, body = self.next()
            if sender == thing and code in codes:
                return body
            self.draw(sender, code, body)

    def draw(self, sender, code, body):
        """What every window must answer."""
        if (sender, code) == (self.shell, 0):
            self.send(self.shell, 3, *struct.unpack("<I", body))
        if sender in self.sizes and code == 0:
            told = struct.unpack_from("<ii", body)
            self.sizes[sender] = told if told[0] else self.sizes[sender]
        if sender in self.windows and code == 0:
            surface, top = self.windows[sender]
            self.send(sender, 4, *struct.unpack("<I", body))
            paint(self, self.shm, surface, self.sizes[top], COLOUR)


def front(way):
    """Bring the first window back: with an old key press, then a new one."""
    manager = way.bind("xdg_activation_v1")
    keyboard = way.new()
    way.send(way.seat, 1, keyboard)
    serials = []
    first = way.open()
    serials.append(struct.unpack_from("<I", way.until(keyboard, 1))[0])
    way.open()
    serials.append(struct.unpack_from("<I", way.until(keyboard, 1))[0])
    for serial in serials:
        print("ready", flush=True)
        sys.stdin.readline()
        token = way.new()
        way.send(manager, 1, token)
        way.send(token, 0, serial, way.seat)
        way.send(token, 3)
        name = way.until(token, 0)[4:].rstrip(b"\0").decode()
        way.send(manager, 2, name, first)
        done = way.new()
        way.send(1, 0, done)
        way.until(done, 0)
    print("ready", flush=True)
    sys.stdin.readline()


def idle(way, film):
    """Say when nobody has been there for half a second."""
    if film:
        surface, manager = way.open(), way.bind("zwp_idle_inhibit_manager_v1")
        way.send(manager, 1, way.new(), surface)
    notifier = way.bind("ext_idle_notifier_v1")
    notice = way.new()
    way.send(notifier, 1, notice, 500, way.seat)
    print("ready", flush=True)
    while True:
        sender, code, body = way.next()
        if sender == notice:
            print(["idle", "back"][code], flush=True)
        way.draw(sender, code, body)


def scale(way):
    """Say the scale and the size, in the order they come."""
    manager = way.bind("wp_fractional_scale_manager_v1")
    way.open(scales=manager)
    asked = way.last
    while True:
        sender, code, body = way.next()
        if sender == asked:
            print("scale", struct.unpack("<I", body)[0] / 120, flush=True)
        if sender in way.sizes and code == 0:
            print("size", struct.unpack_from("<i", body)[0], flush=True)
        way.draw(sender, code, body)


def hold(way, how):
    """Hold the mouse, and say how it was pushed and where it is."""
    relative = way.bind("zwp_relative_pointer_manager_v1")
    constraints = way.bind("zwp_pointer_constraints_v1")
    pointer, pushes = way.new(), way.new()
    way.send(way.seat, 0, pointer)
    way.send(relative, 1, pushes, pointer)
    surface = way.open()
    held = way.new()
    way.send(constraints, ["still", "inside"].index(how) + 1, held, surface, pointer, 0, 2)
    while True:
        sender, code, body = way.next()
        if sender == held:
            print(["held", "free"][code], flush=True)
        if (sender, code) == (pushes, 0):
            print("push", number(body[16:20]), number(body[20:24]), flush=True)
        if (sender, code) == (pointer, 2):
            print("at", number(body[4:8]), number(body[8:12]), flush=True)
        if (sender, code) == (pointer, 1):
            print("left", flush=True)
        way.draw(sender, code, body)


def pinch(way):
    """Say with how many fingers a pinch began, and what it made larger."""
    gestures = way.bind("zwp_pointer_gestures_v1")
    pointer, pinched, size = way.new(), way.new(), 1.0
    way.send(way.seat, 0, pointer)
    way.send(gestures, 1, pinched, pointer)
    way.open()
    while True:
        sender, code, body = way.next()
        if (sender, code) == (pointer, 0):
            print("ready", flush=True)
        if (sender, code) == (pinched, 0):
            print("fingers", struct.unpack_from("<I", body, 12)[0], flush=True)
        if (sender, code) == (pinched, 1):
            size = number(body[12:16])
        if (sender, code) == (pinched, 2):
            print("larger" if size > 1 else "smaller", flush=True)
        way.draw(sender, code, body)


def shape(way):
    """A window over which the pointer is a line for text."""
    shapes = way.bind("wp_cursor_shape_manager_v1")
    pointer, shaped = way.new(), way.new()
    way.send(way.seat, 0, pointer)
    way.send(shapes, 1, shaped, pointer)
    way.open()
    while True:
        sender, code, body = way.next()
        if (sender, code) == (pointer, 0):
            way.send(shaped, 1, struct.unpack_from("<I", body)[0], 9)
            print("ready", flush=True)
        way.draw(sender, code, body)


def bar(way, name="bar", keeps=39, told=lambda what, body: None, front=2):
    """A bar at the top that keeps 39 free and reaches 13 further down. It says what `told` makes of an event."""
    shell = way.bind("zwlr_layer_shell_v1")
    surface, layer = way.new(), way.new()
    way.send(way.compositor, 0, surface)
    way.send(shell, 0, layer, surface, 0, front, name)
    way.send(layer, 0, 0, 52)
    way.send(layer, 1, 1 | 4 | 8)
    way.send(layer, 2, keeps)
    way.send(surface, 6)
    size = struct.unpack("<III", way.until(layer, 0))
    way.send(layer, 6, size[0])
    paint(way, way.shm, surface, size[1:], COLOUR)
    print("ready", flush=True)
    while True:
        sender, code, body = way.next()
        words = told((sender, code), body)
        if words:
            print(words, flush=True)


def pass_on():
    """Ask what the input says, and print each answer."""
    for line in sys.stdin:
        with socket.socket(socket.AF_UNIX) as shell:
            shell.connect(os.environ["NIRI_SOCKET"])
            shell.sendall(line.encode())
            print(shell.makefile().readline(), end="", flush=True)


def pill(way):
    """A surface with the name of the pill, and as high as the bar. Each
    line on its input goes to the window manager from here."""
    threading.Thread(target=pass_on, daemon=True).start()
    bar(way, "beonux:pill", -1)


def agent(way, name="beonux:agent"):
    """The question of an agent, or about a tool, at the top, from a program that listens as
    the shell does. With "keys" it has the keyboard."""
    shell = socket.socket(socket.AF_UNIX)
    shell.connect(os.environ["NIRI_SOCKET"])
    shell.sendall(b'"EventStream"\n')
    threading.Thread(target=lambda: [None for _ in shell.makefile()], daemon=True).start()
    threading.Thread(target=pass_on, daemon=True).start()
    if sys.argv[2:] == ["keys"]:
        cover(way, name)
    bar(way, name, -1, front=3)


def keys(way):
    """The keyboard on the screen, at the top. It asks as the pill does."""
    threading.Thread(target=pass_on, daemon=True).start()
    bar(way, "beonux:keyboard", front=3)


def cover(way, name="dms:spotlight"):
    """What a launcher is: over the whole screen, in front, and it takes the keys."""
    shell = way.bind("zwlr_layer_shell_v1")
    surface, layer = way.new(), way.new()
    way.send(way.compositor, 0, surface)
    way.send(shell, 0, layer, surface, 0, 3, name)
    way.send(layer, 0, 0, 0)
    way.send(layer, 1, 1 | 2 | 4 | 8)
    way.send(layer, 2, -1)
    way.send(layer, 4, 1)
    way.send(surface, 6)
    size = struct.unpack("<III", way.until(layer, 0))
    way.send(layer, 6, size[0])
    paint(way, way.shm, surface, size[1:], 0x2D825A)
    print("ready", flush=True)
    way.until(0, 0)


def shown():
    """Say when it listens, and come back when the window manager says that a pill is there."""
    shell = socket.socket(socket.AF_UNIX)
    shell.connect(os.environ["NIRI_SOCKET"])
    shell.sendall(b'"EventStream"\n')
    lines = shell.makefile()
    lines.readline()
    print("waits", flush=True)
    next(line for line in lines if '"BeonuxPillChanged":{"pill":{' in line.replace(" ", ""))


def presses(way):
    """A bar that says when a finger comes and goes, and which button of a mouse is pressed. With "pill" it is the
    pill, and comes when the shell would draw that."""
    name, keeps = ("beonux:pill", -1) if sys.argv[2:] == ["pill"] else ("bar", 39)
    mouse, fingers = way.new(), way.new()
    way.send(way.seat, 0, mouse)
    way.send(way.seat, 2, fingers)
    words = {(fingers, 0): "down", (fingers, 1): "up", (fingers, 4): "cancel"}
    if name != "bar":
        shown()
    bar(
        way,
        name,
        keeps,
        told=lambda what, body: words.get(what) or what == (mouse, 3) and "button {2:#x} {3}".format(*struct.unpack("<4I", body)),
    )


def touch(way):
    """A window that says what each finger does on it."""
    fingers = way.new()
    way.send(way.seat, 2, fingers)
    way.open()
    while True:
        sender, code, body = way.next()
        way.draw(sender, code, body)
        if sender == fingers and code != 3:
            at = [n // 256 for n in struct.unpack("<2i", body[-8:])] if code in (0, 2) else []
            print(("down", "up", "move", "", "cancel")[code], *at, flush=True)


def fixed(way):
    """A window of one size only. After a line on the input it needs another one."""
    keyboard = way.new()
    way.send(way.seat, 1, keyboard)

    surface = way.open(only=(420, 220))
    way.until(keyboard, 1)
    print("ready", flush=True)
    sys.stdin.readline()
    ((_, top),) = way.windows.values()
    way.only(top, (420, 260))
    way.send(surface, 6)
    way.until(0, 0)


def late(way):
    """A window that says with its first picture that it has one size, as those of GTK do."""
    surface = way.open()
    ((window, top),) = [(key, top) for key, (_, top) in way.windows.items()]
    del way.windows[window]
    told = way.until(window, 0)
    way.send(window, 4, *struct.unpack("<I", told))
    way.only(top, (420, 220))
    paint(way, way.shm, surface, (420, 220), COLOUR)
    way.windows[window] = (surface, top)
    way.until(0, 0)


def dialog(way):
    """A window, and one that belongs to it and chooses its own size."""
    way.open()
    way.open(parent=next(iter(way.sizes)))
    way.until(0, 0)


class Typed:
    """Says which window hears each key: 1 is the first."""

    def __init__(self, way):
        self.keyboard, self.windows, self.heard = way.new(), [], None
        way.send(way.seat, 1, self.keyboard)

    def hear(self, sender, code, body):
        """Where the keys go now, and each one that is pressed."""
        if (sender, code) == (self.keyboard, 1):
            self.heard = struct.unpack_from("<2I", body)[1]
        if (sender, code) == (self.keyboard, 3) and struct.unpack("<4I", body)[3] == 1:
            number = self.windows.index(self.heard) + 1 if self.heard in self.windows else 0
            print("key", struct.unpack("<4I", body)[2], "in", number, flush=True)


def choice(way):
    """As `menu`, and a second window opens when the menu closes, as the
    question for a password does after a choice from a list."""
    menu(way, Typed(way))


def _open_popup(way, window, serial):
    """Open a popup menu grabbed on `serial` and return its Wayland objects."""
    place, surface, frame, popup = way.new(), way.new(), way.new(), way.new()
    way.send(way.shell, 1, place)
    way.send(place, 1, 90, 90)
    way.send(place, 2, 100, 100, 1, 1)
    way.send(way.compositor, 0, surface)
    way.send(way.shell, 2, frame, surface)
    way.send(frame, 2, popup, window, place)
    way.send(popup, 1, way.seat, serial)
    way.send(surface, 6)
    way.windows[frame], way.sizes[popup] = (surface, popup), (90, 90)
    print("open", flush=True)
    return [popup, frame, surface]


def _close_popup(way, menus, typed):
    """Destroy the open popup menu and optionally open a follow-up window."""
    for thing in menus:
        way.send(thing, 0)
    print("closed", flush=True)
    if typed:
        typed.windows.append(way.open())


def menu(way, typed=None):
    """A click opens a menu, the next one closes it. Say each move."""
    pointer = way.new()
    way.send(way.seat, 0, pointer)
    first = way.open()
    (window,) = way.windows
    menus = []
    if typed:
        typed.windows.append(first)
    while True:
        sender, code, body = way.next()
        way.draw(sender, code, body)
        if typed:
            typed.hear(sender, code, body)
        if (sender, code) in ((pointer, 0), (pointer, 2)):
            x, y = struct.unpack("<2i", body[-8:])
            print("move", x // 256, y // 256, flush=True)
        if (sender, code) != (pointer, 3) or struct.unpack("<4I", body)[3] != 1:
            continue
        if menus:
            _close_popup(way, menus, typed)
        else:
            menus = _open_popup(way, window, struct.unpack_from("<I", body)[0])


# What a window can ask for, by its number in xdg_toplevel.
ASKS = {"title": 2, "app": 3, "wide": 9, "own": 10, "full": 11, "window": 12, "away": 13}
EDGES = {"top": 1, "bottom": 2, "left": 4, "right": 8, "top-left": 5, "bottom-left": 6, "top-right": 9,
         "bottom-right": 10}  # fmt: skip


def _read_asks(way, top, wish):
    """Forward commands from stdin to the toplevel or queue drag/resize wishes."""
    for line in sys.stdin:
        word, _, more = line.strip().partition(" ")
        if word in ASKS:
            extra = [more] if more else ([0] if word == "full" else [])
            way.send(top, ASKS[word], *extra)
        else:
            wish.append(word)


def _send_grab(way, top, body, word):
    """Start a drag or resize grab using the triggering input serial."""
    serial = struct.unpack_from("<I", body)[0]
    args = (5, way.seat, serial) if word == "drag" else (6, way.seat, serial, EDGES[word])
    way.send(top, *args)


def _print_states(body):
    """Print maximized/fullscreen states from an xdg_toplevel configure body."""
    states = struct.unpack(f"<{(len(body) - 12) // 4}I", body[12:])
    print("states", *(n for n in states if n in (1, 2)), flush=True)


def asks(way):
    """A window that asks for what its input says. "drag" and an edge wait
    for the next press of a button, or for a finger when that is the second
    argument. Say each new state."""
    pointer, wish, finger = way.new(), [], sys.argv[2:] == ["finger"]
    way.send(way.seat, 2 if finger else 0, pointer)
    way.open()
    (top,) = way.sizes
    threading.Thread(target=_read_asks, args=(way, top, wish), daemon=True).start()
    while True:
        sender, code, body = way.next()
        way.draw(sender, code, body)
        if (sender, code) == (top, 0):
            _print_states(body)
        pressed = code == 0 if finger else code == 3 and struct.unpack("<4I", body)[3] == 1
        if sender == pointer and pressed and wish:
            _send_grab(way, top, body, wish.pop())


def main():
    """Do what the first argument says."""
    way, what = Guest(), sys.argv[1]
    handlers = {
        "frame": lambda w: (w.open(frame=True), w.until(0, 0)),
        "front": front,
        "idle": lambda w: idle(w, False),
        "film": lambda w: idle(w, True),
        "still": lambda w: hold(w, "still"),
        "inside": lambda w: hold(w, "inside"),
        "scale": scale, "pinch": pinch, "shape": shape, "bar": bar, "dialog": dialog,
        "menu": menu, "pill": pill, "agent": agent, "tool": lambda w: agent(w, "beonux:tool"),
        "keys": keys, "cover": cover, "touch": touch, "presses": presses,
        "asks": asks, "fixed": fixed, "late": late, "choice": choice,
    }  # fmt: skip
    handlers[what](way)


if __name__ == "__main__":
    main()

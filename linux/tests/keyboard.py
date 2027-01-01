#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""A keyboard and a mouse that a test uses, made with the kernel's `uinput`.

It is a real device to every program on the computer, so use it in a test
machine only. It must be there before the window manager starts, or join
while it runs.
"""

import contextlib
import fcntl
import os
import pathlib
import struct
import time

UI_SET_EVBIT, UI_SET_KEYBIT = 0x40045564, 0x40045565
UI_DEV_CREATE, UI_DEV_DESTROY = 0x5501, 0x5502
UI_DEV_SETUP = 0x405C5503
UI_GET_SYSNAME = 0x8020552C  # into 32 bytes
UI_SET_PROPBIT = 0x4004556E
UI_SET_LEDBIT, EV_LED = 0x40045569, 0x11
UI_SET_SWBIT, EV_SW = 0x4004556D, 5
UI_SET_RELBIT, UI_SET_ABSBIT = 0x40045566, 0x40045567
UI_ABS_SETUP = 0x401C5504
EV_SYN, EV_KEY, EV_REL, EV_ABS = 0, 1, 2, 3
# The last place of a pointer that says where it is.
FAR = 32767
CODES = {
    "ctrl": 29, "alt": 56, "shift": 42, "super": 125, "return": 28,
    "d": 32, "h": 35, "l": 38, "q": 16, "e": 18, "t": 20, "a": 30, "c": 46, "enter": 28, "f": 33, "r": 19, "n": 49, "i": 23, "o": 24, "s": 31, "mute": 113,
    "caps": 58, "num": 69, "tab": 15, "esc": 1, "up": 103, "y": 21, "left": 105, "right": 106, "down": 108, "pageup": 104, "pagedown": 109, "f3": 61, "f10": 68, "f11": 87, "1": 2,
    "semicolon": 39, "space": 57, "grave": 41, "x": 45,
}  # fmt: skip


def managers():
    """The window managers that run now."""
    for name in pathlib.Path("/proc").glob("[0-9]*/comm"):
        with contextlib.suppress(OSError):
            if name.read_text().strip() == "makiniri":
                yield name.parent


def holds(manager, node):
    """Whether this program has the device open."""
    for link in (manager / "fd").glob("*"):
        with contextlib.suppress(OSError):
            if os.readlink(link) == node:
                return True
    return False


def opened(device):
    """Wait until the window manager has it: what is pressed before that is lost."""
    folder = fcntl.ioctl(device, UI_GET_SYSNAME, bytes(32)).rstrip(b"\0").decode()
    deadline = time.monotonic() + 10
    while any(managers()):
        (node,) = pathlib.Path("/sys/devices/virtual/input", folder).glob("event*")
        if any(holds(manager, f"/dev/input/{node.name}") for manager in managers()):
            break
        if time.monotonic() > deadline:
            raise AssertionError("the window manager does not open the device")
        time.sleep(0.05)
    time.sleep(0.2)  # it reads what the device can do


def _set_bits(device, request, codes):
    """Enable a sequence of uinput capability bits."""
    for code in codes:
        fcntl.ioctl(device, request, code)


def _setup_device(device, name, keys, axes, places, direct, lights, switches):
    """Configure a virtual uinput device before creating it."""
    _set_bits(device, UI_SET_EVBIT, (EV_KEY, EV_REL)[: 1 + bool(axes)])
    _set_bits(device, UI_SET_KEYBIT, keys)
    _set_bits(device, UI_SET_RELBIT, axes)
    if lights:
        fcntl.ioctl(device, UI_SET_EVBIT, EV_LED)
        _set_bits(device, UI_SET_LEDBIT, lights)
    if switches:
        fcntl.ioctl(device, UI_SET_EVBIT, EV_SW)
        _set_bits(device, UI_SET_SWBIT, switches)
    if direct:
        fcntl.ioctl(device, UI_SET_PROPBIT, 1)  # the fingers are on the picture
    if places:
        fcntl.ioctl(device, UI_SET_EVBIT, EV_ABS)
        for axis in places:
            fcntl.ioctl(device, UI_SET_ABSBIT, axis)
            fcntl.ioctl(device, UI_ABS_SETUP, struct.pack("=HH6i", axis, 0, 0, 0, 4 if axis == SLOT else FAR, 0, 0, 0))
    fcntl.ioctl(device, UI_DEV_SETUP, struct.pack("=4H80sI", 3, 1, 1, 1, name, 0))
    fcntl.ioctl(device, UI_DEV_CREATE)


@contextlib.contextmanager
def plugged(name, keys, axes=(), places=(), direct=False, lights=(), switches=()):
    """Plug a device in, and give the function that sends its events."""
    with open("/dev/uinput", "wb", buffering=0) as device:
        _setup_device(device, name, keys, axes, places, direct, lights, switches)
        opened(device)

        def send(kind, code, value):
            device.write(struct.pack("@llHHi", 0, 0, kind, code, value))

        try:
            yield send
        finally:
            fcntl.ioctl(device, UI_DEV_DESTROY)


@contextlib.contextmanager
def keyboard(name=b"Beonux test keyboard"):
    """Give the function that presses a chord. It has the three usual lights."""
    with plugged(name, range(1, 128), lights=range(3)) as send:

        def press(chord, seconds=0):
            """Press `super+shift+e`, hold it, let go in the other order."""
            codes = [CODES[key] for key in chord.split("+")]
            for value, order in ((1, codes), (0, codes[::-1])):
                for code in order:
                    send(EV_KEY, code, value)
                    send(EV_SYN, 0, 0)
                    time.sleep(0.01)
                time.sleep(seconds * value)

        yield press


@contextlib.contextmanager
def mouse():
    """Give the function that pushes it, right and down."""
    with plugged(b"Beonux test mouse", (0x110, 0x111), (0, 1, 8, 11)) as send:

        def push(right, down, press=False):
            """One push, and a click after it."""
            send(EV_REL, 0, right)
            send(EV_REL, 1, down)
            send(EV_SYN, 0, 0)
            time.sleep(0.01)
            for value in (1, 0) if press else ():
                send(EV_KEY, 0x110, value)
                send(EV_SYN, 0, 0)
                time.sleep(0.05)

        def wheel(steps):
            """Turn it; more than 0 is away from the person."""
            send(EV_REL, 8, steps)
            send(EV_REL, 11, steps * 120)
            send(EV_SYN, 0, 0)

        push.wheel = wheel
        yield push


@contextlib.contextmanager
def pointer():
    """Give the function that clicks at a place, as a virtual machine's
    pointer does: right and down as shares of the screen."""
    with plugged(b"Beonux test pointer", (0x110, 0x111, 0x112), (), (0, 1)) as send:

        def click(right, down, press=True, button=0x110, to=None, rest=0.05):
            """Go there, then press and let go; `to` is where it is let go, and
            `rest` how long the button is down before."""
            for axis, share in enumerate((right, down)):
                send(EV_ABS, axis, round(share * FAR))
            send(EV_SYN, 0, 0)
            for value in (1, 0) if press else ():
                time.sleep(rest if to and not value else 0.05)
                if to and not value:
                    click(*to, press=False)
                    time.sleep(0.05)
                send(EV_KEY, button, value)
                send(EV_SYN, 0, 0)

        yield click


# How a touchpad tells of its fingers: which one, its number, and where it is.
SLOT, FINGER, ACROSS, DOWN, KIND = 47, 57, 53, 54, 55
TOUCH, TOOLS = 0x14A, {1: 0x145, 2: 0x14D, 3: 0x14E, 4: 0x14F}


def _glass_tap(send, right, down, seconds=0.05, to=None):
    """Down, perhaps along to another place, and up."""
    for step, (x, y) in enumerate([(right, down), to or (right, down)]):
        number = ((EV_ABS, SLOT, 0), (EV_ABS, FINGER, 7), (EV_KEY, TOUCH, 1)) if not step else ()
        where = [
            (EV_ABS, axis, round(share * FAR))
            for share, axes in ((x, (ACROSS, 0)), (y, (DOWN, 1)))
            for axis in axes
        ]
        for event in (*number, *where, (EV_SYN, 0, 0)):
            send(*event)
        time.sleep(seconds)
    for event in ((EV_ABS, FINGER, -1), (EV_KEY, TOUCH, 0), (EV_SYN, 0, 0)):
        send(*event)


def _glass_finger_step(send, at, step, steps, start, right, down):
    """Emit one finger's position or lift for one step of a hand gesture."""
    part = min(step, steps) / steps
    send(EV_ABS, SLOT, at)
    if step in (0, steps + 1):
        send(EV_ABS, FINGER, 20 + at if not step else -1)
    if step <= steps:
        send(EV_ABS, ACROSS, round((start + at * 0.06 + right * part) * FAR))
        send(EV_ABS, DOWN, round((0.5 + down * part) * FAR))
    if not step:
        # As with a real hand, they do not come at the same moment.
        send(EV_KEY, TOUCH, 1)
        send(EV_SYN, 0, 0)
        time.sleep(0.02)


def _glass_hand(send, fingers, right=0, down=0, steps=30, start=0.4):
    """Fingers side by side, from `start`, over shares of the screen."""
    for step in range(steps + 2):
        for at in range(fingers):
            _glass_finger_step(send, at, step, steps, start, right, down)
        send(EV_KEY, TOUCH, int(step <= steps))
        send(EV_SYN, 0, 0)
        time.sleep(0.01)
    time.sleep(0.4)


def _glass_palm(send, right, down):
    """A finger comes down, and turns out to be the side of the hand."""
    for event in (
        (EV_ABS, SLOT, 0), (EV_ABS, FINGER, 9), (EV_ABS, ACROSS, round(right * FAR)),
        (EV_ABS, DOWN, round(down * FAR)), (EV_KEY, TOUCH, 1), (EV_SYN, 0, 0),
    ):  # fmt: skip
        send(*event)
    time.sleep(0.1)
    for event in ((EV_ABS, KIND, 2), (EV_SYN, 0, 0)):
        send(*event)
    time.sleep(0.1)
    for event in ((EV_ABS, KIND, 0), (EV_ABS, FINGER, -1), (EV_KEY, TOUCH, 0), (EV_SYN, 0, 0)):
        send(*event)


@contextlib.contextmanager
def glass():
    """Give the function that puts a finger on the screen, as shares of it."""
    with plugged(b"Beonux test glass", (TOUCH,), (), (0, 1, SLOT, FINGER, ACROSS, DOWN, KIND), direct=True) as send:
        def tap(right, down, seconds=0.05, to=None):
            _glass_tap(send, right, down, seconds, to)

        tap.hand = lambda *args, **kwargs: _glass_hand(send, *args, **kwargs)
        tap.palm = lambda right, down: _glass_palm(send, right, down)
        yield tap


def _setup_touchpad(device):
    """Configure a virtual multitouch pad of 100 by 80 mm."""
    for request, codes in (
        (UI_SET_EVBIT, (EV_KEY, EV_ABS)),
        (UI_SET_KEYBIT, (0x110, 0x111, TOUCH, *TOOLS.values())),
        (UI_SET_ABSBIT, (0, 1, SLOT, FINGER, ACROSS, DOWN)),
        (UI_SET_PROPBIT, (0,)),
    ):
        _set_bits(device, request, codes)
    for axis, most, fine in (
        (0, 4000, 40), (1, 3200, 40), (SLOT, 4, 0), (FINGER, 65535, 0), (ACROSS, 4000, 40), (DOWN, 3200, 40),
    ):  # fmt: skip
        fcntl.ioctl(device, UI_ABS_SETUP, struct.pack("=HH6i", axis, 0, 0, 0, most, 0, 0, fine))
    fcntl.ioctl(device, UI_DEV_SETUP, struct.pack("=4H80sI", 3, 1, 1, 1, b"Beonux test touchpad", 0))
    fcntl.ioctl(device, UI_DEV_CREATE)
    time.sleep(1)


def _pad_places(ways, share):
    """Interpolated finger positions at `share` along each stroke."""
    for at, (start, end) in enumerate(ways):
        here = [round(a + (b - a) * share) for a, b in zip(start, end)]
        yield from ((EV_ABS, SLOT, at), (EV_ABS, ACROSS, here[0]), (EV_ABS, DOWN, here[1]))


def _pad_move(send, ways, steps=30, rest=0.1):
    """Each finger goes from one place to another, in tenths of a millimetre times four."""
    for at in range(len(ways)):
        send(
            (EV_ABS, SLOT, at), (EV_ABS, FINGER, 100 + at), *list(_pad_places(ways[: at + 1], 0))[-2:],
            (EV_KEY, TOUCH, 1), *((EV_KEY, tool, int(n == at + 1)) for n, tool in TOOLS.items()),
        )
    time.sleep(rest)
    for step in range(1, steps + 1):
        send(*_pad_places(ways, step / steps))
    time.sleep(rest)
    up = [event for at in range(len(ways)) for event in ((EV_ABS, SLOT, at), (EV_ABS, FINGER, -1))]
    send(*up, (EV_KEY, TOUCH, 0), *((EV_KEY, tool, 0) for tool in TOOLS.values()))
    time.sleep(0.4)


@contextlib.contextmanager
def touchpad():
    """Give the function that moves fingers over a pad of 100 by 80 mm."""
    with open("/dev/uinput", "wb", buffering=0) as device:
        _setup_touchpad(device)

        def send(*events):
            for kind, code, value in (*events, (EV_SYN, 0, 0)):
                device.write(struct.pack("@llHHi", 0, 0, kind, code, value))
            time.sleep(0.01)

        try:
            yield lambda *ways, steps=30, rest=0.1: _pad_move(send, ways, steps, rest)
        finally:
            fcntl.ioctl(device, UI_DEV_DESTROY)

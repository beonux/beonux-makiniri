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
import struct
import time

UI_SET_EVBIT, UI_SET_KEYBIT = 0x40045564, 0x40045565
UI_DEV_CREATE, UI_DEV_DESTROY = 0x5501, 0x5502
UI_DEV_SETUP = 0x405C5503
UI_SET_RELBIT, UI_SET_ABSBIT = 0x40045566, 0x40045567
UI_ABS_SETUP = 0x401C5504
EV_SYN, EV_KEY, EV_REL, EV_ABS = 0, 1, 2, 3
# The last place of a pointer that says where it is.
FAR = 32767
CODES = {
    "ctrl": 29, "alt": 56, "shift": 42, "super": 125, "return": 28,
    "h": 35, "l": 38, "q": 16, "e": 18, "t": 20, "a": 30, "mute": 113,
    "tab": 15, "esc": 1, "up": 103, "left": 105, "right": 106, "down": 108,
}  # fmt: skip


@contextlib.contextmanager
def plugged(name, keys, axes=(), places=()):
    """Plug a device in, and give the function that sends its events."""
    with open("/dev/uinput", "wb", buffering=0) as device:
        for kind in (EV_KEY, EV_REL)[: 1 + bool(axes)]:
            fcntl.ioctl(device, UI_SET_EVBIT, kind)
        for code in keys:
            fcntl.ioctl(device, UI_SET_KEYBIT, code)
        for axis in axes:
            fcntl.ioctl(device, UI_SET_RELBIT, axis)
        if places:
            fcntl.ioctl(device, UI_SET_EVBIT, EV_ABS)
        for axis in places:
            fcntl.ioctl(device, UI_SET_ABSBIT, axis)
            fcntl.ioctl(device, UI_ABS_SETUP, struct.pack("=HH6i", axis, 0, 0, 0, FAR, 0, 0, 0))
        fcntl.ioctl(device, UI_DEV_SETUP, struct.pack("=4H80sI", 3, 1, 1, 1, name, 0))
        fcntl.ioctl(device, UI_DEV_CREATE)
        time.sleep(1)  # udev names it, then the window manager opens it

        def send(kind, code, value):
            device.write(struct.pack("@llHHi", 0, 0, kind, code, value))

        try:
            yield send
        finally:
            fcntl.ioctl(device, UI_DEV_DESTROY)


@contextlib.contextmanager
def keyboard():
    """Give the function that presses a chord."""
    with plugged(b"Beonux test keyboard", range(1, 128)) as send:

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
    with plugged(b"Beonux test mouse", (0x110, 0x111), (0, 1)) as send:

        def push(right, down):
            """One push."""
            send(EV_REL, 0, right)
            send(EV_REL, 1, down)
            send(EV_SYN, 0, 0)
            time.sleep(0.01)

        yield push


@contextlib.contextmanager
def pointer():
    """Give the function that clicks at a place, as a virtual machine's
    pointer does: right and down as shares of the screen."""
    with plugged(b"Beonux test pointer", (0x110, 0x111), (), (0, 1)) as send:

        def click(right, down, press=True, button=0x110, to=None):
            """Go there, then press and let go; `to` is where it is let go."""
            for axis, share in enumerate((right, down)):
                send(EV_ABS, axis, round(share * FAR))
            send(EV_SYN, 0, 0)
            for value in (1, 0) if press else ():
                time.sleep(0.05)
                if to and not value:
                    click(*to, press=False)
                    time.sleep(0.05)
                send(EV_KEY, button, value)
                send(EV_SYN, 0, 0)

        yield click

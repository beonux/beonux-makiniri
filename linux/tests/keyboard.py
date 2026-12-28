#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""A keyboard that a test types on, made with the kernel's `uinput`.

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
EV_SYN, EV_KEY = 0, 1
CODES = {
    "ctrl": 29, "alt": 56, "shift": 42, "super": 125, "return": 28,
    "h": 35, "l": 38, "q": 16, "e": 18, "t": 20, "a": 30, "mute": 113,
}  # fmt: skip


@contextlib.contextmanager
def keyboard():
    """Plug it in, and give the function that presses a chord."""
    with open("/dev/uinput", "wb", buffering=0) as device:
        fcntl.ioctl(device, UI_SET_EVBIT, EV_KEY)
        for code in range(1, 128):
            fcntl.ioctl(device, UI_SET_KEYBIT, code)
        name = b"Beonux test keyboard"
        fcntl.ioctl(device, UI_DEV_SETUP, struct.pack("=4H80sI", 3, 1, 1, 1, name, 0))
        fcntl.ioctl(device, UI_DEV_CREATE)
        time.sleep(1)  # udev names it, then the window manager opens it

        def send(kind, code, value):
            device.write(struct.pack("@llHHi", 0, 0, kind, code, value))

        def press(chord):
            """Press `super+shift+e`, and let go in the other order."""
            codes = [CODES[key] for key in chord.split("+")]
            for value, order in ((1, codes), (0, codes[::-1])):
                for code in order:
                    send(EV_KEY, code, value)
                    send(EV_SYN, 0, 0)
                    time.sleep(0.01)

        try:
            yield press
        finally:
            fcntl.ioctl(device, UI_DEV_DESTROY)

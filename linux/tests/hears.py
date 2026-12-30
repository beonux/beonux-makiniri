#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""A window that says what it hears, for `acts_test.py`.

Its first argument is the name of its app, the second its colour. With "ptmx"
as the third it holds a terminal in its hands, as every terminal does, until a
line comes on its input.
"""

import os
import struct
import sys
import threading

from guest import Guest, number
from locker import paint


def heard(event, body):
    """The words for an event of the pointer (0) or the keyboard (1)."""
    if event == (0, 0):
        return f"at {number(body[8:12]):.0f} {number(body[12:16]):.0f}"
    if event == (0, 2):
        return f"at {number(body[4:8]):.0f} {number(body[8:12]):.0f}"
    if event == (0, 3):
        return "button {} {}".format(*struct.unpack_from("<II", body, 8))
    if event == (0, 4):
        return f"axis {struct.unpack_from('<I', body, 4)[0]} {number(body[8:12]):.0f}"
    if event == (1, 3):
        return "key {} {}".format(*struct.unpack_from("<II", body, 8))
    if event == (1, 4):
        return f"held {struct.unpack_from('<I', body, 4)[0]}"
    return None


def main():
    """Open the window, and say all that comes."""
    way, (name, colour) = Guest(), sys.argv[1:3]
    terminal = os.open("/dev/ptmx", os.O_RDWR) if sys.argv[3:] else None
    if terminal is not None:
        threading.Thread(target=lambda: sys.stdin.readline() and os.close(terminal), daemon=True).start()
    pointer, keyboard = way.new(), way.new()
    way.send(way.seat, 0, pointer)
    way.send(way.seat, 1, keyboard)
    surface = way.open()
    ((_, top),) = way.windows.values()
    way.send(top, 2, f"{name} says")
    way.send(top, 3, name)
    devices, drawn = {pointer: 0, keyboard: 1}, False
    while True:
        sender, code, body = way.next()
        words = heard((devices[sender], code), body) if sender in devices else None
        if words:
            print(words, flush=True)
        way.draw(sender, code, body)
        if sender in way.windows and code == 0:
            paint(way, way.shm, surface, way.sizes[top], int(colour, 16))
            if not drawn:
                print("ready", terminal is not None, flush=True)
                drawn = True


if __name__ == "__main__":
    main()

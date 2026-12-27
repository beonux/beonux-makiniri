#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""A night light for tests: it takes the first screen and sets its colours.

It prints "refused", or how many steps a colour has. Each line on its input
is how much of red, green and blue to show, in percent, or "short" or "pipe"
for a table that is none. It prints "set", or the error, when it is dealt
with.
"""

import os
import struct
import sys
import tempfile

from locker import Wayland


def table(steps, percents):
    """Three ramps, one after the other."""
    levels = (
        at * 65535 * percent // (steps - 1) // 100
        for percent in percents
        for at in range(steps)
    )
    return struct.pack(f"={steps * 3}H", *levels)


def give(way, control, data):
    """Send a file with these bytes."""
    with tempfile.TemporaryFile() as file:
        file.write(data)
        file.flush()
        way.send(control, 0, fd=file.fileno())


def main():
    """Ask for the screen, then do as told."""
    way = Wayland()
    way.find()
    output, manager = way.bind("wl_output"), way.bind("zwlr_gamma_control_manager_v1")
    control = way.new()
    way.send(manager, 0, control, output)
    thing, code, body = way.next()
    while thing != control:
        thing, code, body = way.next()
    if code == 1:
        print("refused", flush=True)
        return
    steps = struct.unpack("<I", body)[0]
    print(steps, flush=True)
    for line in sys.stdin:
        if line.strip() == "short":
            give(way, control, bytes(steps * 6 - 2))
        elif line.strip() == "pipe":
            way.send(control, 0, fd=os.pipe()[0])
        else:
            give(way, control, table(steps, [int(word) for word in line.split()]))
        done = way.new()
        way.send(1, 0, done)
        while way.next()[0] != done:
            pass
        print("set", flush=True)


if __name__ == "__main__":
    main()

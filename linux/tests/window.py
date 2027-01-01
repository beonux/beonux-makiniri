#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""A window for tests, filled with one colour (RRGGBB, the first argument).

With a second colour, it starts another window of that colour. `APP` in its
environment is the name of its app, and `TITLE` its title. With `EDGE`, its
picture has two pixels for each point, and so many points around the window.

It prints its size each time it draws, and stays until it is asked to close.
"""

import os
import struct
import subprocess
import sys
import threading

from locker import Wayland, paint


def grow(way, shm, surface):
    """Draw it at each size that comes on the input, such as 400x225: its own wish."""
    # Not `sys.stdin`: a program that ends while a thread reads from it is stuck in its lock.
    while line := os.read(0, 64):
        size = tuple(map(int, line.split(b"x")))
        paint(way, shm, surface, size, int(sys.argv[1], 16))


def draw(way, shm, surface, window, size):
    """Fill it. As GTK 3 does it on a sharp screen, if `EDGE` says so."""
    if edge := int(os.environ.get("EDGE", "0")):
        way.send(surface, 8, 2)
        way.send(window, 3, edge, edge, *size)
        size = [2 * (side + 2 * edge) for side in size]
    paint(way, shm, surface, size, int(sys.argv[1], 16))


def _open_window(way):
    """Bind Wayland globals and commit the initial toplevel surface."""
    compositor, shm, shell = way.bind("wl_compositor", 4), way.bind("wl_shm"), way.bind("xdg_wm_base")
    surface, window, top = way.new(), way.new(), way.new()
    way.send(compositor, 0, surface)
    way.send(shell, 2, window, surface)
    way.send(window, 1, top)
    if os.environ.get("APP"):
        way.send(top, 3, os.environ["APP"])
    if os.environ.get("TITLE"):
        way.send(top, 2, os.environ["TITLE"])
    way.send(surface, 6)
    if os.environ.get("APP") == "film":
        threading.Thread(target=grow, args=(way, shm, surface), daemon=True).start()
    return shm, shell, surface, window, top


def _spawn_child():
    """Launch the optional second window without inheriting stdout/stderr."""
    return subprocess.Popen(
        [sys.executable, __file__, sys.argv[2]],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )


def main():
    """Open the window and draw it at every size it is given."""
    way = Wayland()
    way.find()
    shm, shell, surface, window, top = _open_window(way)
    size, child = (0, 0), None
    while True:
        thing, code, body = way.next()
        if (thing, code) == (shell, 0):
            way.send(shell, 3, *struct.unpack("<I", body))
        elif (thing, code) == (top, 0):
            size = struct.unpack_from("<ii", body)
            size = size if all(size) else (300, 200)  # it may choose
        elif (thing, code) == (top, 1):
            return  # asked to close
        elif (thing, code) == (window, 0):
            way.send(window, 4, *struct.unpack("<I", body))
            draw(way, shm, surface, window, size)
            print(*size, flush=True)
            if len(sys.argv) > 2 and child is None:
                # Without our output: who reads it waits for the last writer.
                child = _spawn_child()


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""A stand-in for an app in the demo: "notes", "files", "photos", "terminal" or "wallpaper".

It draws rectangles in the colours of Beonux and shows no real data. The
wallpaper is a file of raw pixels, the second argument, as large as the screen.
"""

import pathlib
import struct
import sys
import tempfile

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent.parent / "tests"))

from locker import Wayland  # noqa: E402  (its folder is named just above)

INK, SIDE, PALE, DIM, INDIGO, SOFT = 0xFF15161F, 0xFF1D1F2C, 0xFFE8E8F0, 0xFF6E7187, 0xFF9CA2FF, 0xFF4349C8
TINTS = (0xFFE07A5F, 0xFFF2CC8F, 0xFF81B29A, 0xFF5B8DEF, 0xFFB388EB, 0xFF3D9A9B)
EVERY_EDGE = 15


def lines(width, start, lengths, colour, left=34):
    """Lines of text, each a bar this share of the room wide."""
    room = width - left - 34
    return [(left, start + n * 26, int(room * share), 8, colour) for n, share in enumerate(lengths)]


def notes(width, _height):
    """A heading and a few paragraphs."""
    text = (0.92, 0.88, 0.95, 0.41, 0, 0.9, 0.84, 0.93, 0.62, 0, 0.87, 0.94, 0.3)
    return [(34, 38, min(233, width - 68), 18, PALE), *lines(width, 89, text, DIM)]


def files(width, height):
    """A list of places, and folders."""
    side = min(144, width // 3)
    shapes = [(0, 0, side, height, SIDE), *[(21, 42 + n * 30, side - 55, 8, INDIGO if n == 1 else DIM) for n in range(7)]]
    for n in range(24):
        across = max(1, (width - side - 21) // 110)
        left, top = side + 21 + n % across * 110, 38 + n // across * 110
        shapes += [(left, top, 34, 8, SOFT), (left, top + 5, 76, 50, INDIGO), (left + 8, top + 68, 55, 6, DIM)]
    return shapes


def photos(width, _height):
    """A wall of pictures."""
    across = max(2, width // 150)
    size = (width - 13 * (across + 1)) // across
    place = ((13 + n % across * (size + 13), 13 + n // across * (size + 13)) for n in range(40))
    return [(left, top, size, size, TINTS[(n * 5 + n // across) % 6]) for n, (left, top) in enumerate(place)]


def terminal(width, _height):
    """Commands and what they answered."""
    shapes = []
    for n, share in enumerate((0.3, 0.7, 0.62, 0.66, 0.22, 0.8, 0.35, 0.5, 0.58, 0.18)):
        asked = n in (0, 4, 6, 9)
        shapes += [(21, 34 + n * 26, 13, 8, TINTS[2])] if asked else []
        shapes += lines(width, 34 + n * 26, (share,), PALE if asked else DIM)
    return shapes


def painted(size, shapes):
    """The pixels of these rectangles, the last one on top."""
    width, height = size
    rows = [bytearray(struct.pack("<I", INK) * width) for _ in range(height)]
    for left, top, wide, high, colour in shapes:
        left, right = max(0, left), min(width, left + wide)
        for row in rows[max(0, top) : top + high]:
            row[left * 4 : right * 4] = struct.pack("<I", colour) * max(0, right - left)
    return b"".join(rows)


def show(way, shm, surface, size, pixels):
    """Give the surface this picture."""
    with tempfile.TemporaryFile() as file:
        file.write(pixels)
        file.flush()
        pool, buffer = way.new(), way.new()
        way.send(shm, 0, pool, len(pixels), fd=file.fileno())
        way.send(pool, 0, buffer, 0, *size, size[0] * 4, 1)
    way.send(surface, 1, buffer, 0, 0)
    way.send(surface, 2, 0, 0, *size)
    way.send(surface, 6)


def wallpaper(way, compositor, shm):
    """Lie behind every window."""
    layers, surface, layer = way.bind("zwlr_layer_shell_v1", 4), way.new(), way.new()
    way.send(compositor, 0, surface)
    way.send(layers, 0, layer, surface, 0, 0, "wallpaper")
    way.send(layer, 1, EVERY_EDGE)
    way.send(layer, 2, -1)
    way.send(surface, 6)
    while True:
        thing, code, body = way.next()
        if (thing, code) == (layer, 0):
            serial, *size = struct.unpack("<III", body)
            way.send(layer, 6, serial)
            show(way, shm, surface, size, pathlib.Path(sys.argv[2]).read_bytes())
            print("there", flush=True)


def window(way, compositor, shm):
    """An ordinary window, drawn again at every size."""
    shell, surface, frame, top = way.bind("xdg_wm_base"), way.new(), way.new(), way.new()
    way.send(compositor, 0, surface)
    way.send(shell, 2, frame, surface)
    way.send(frame, 1, top)
    way.send(top, 3, f"org.beonux.demo.{sys.argv[1]}")
    way.send(surface, 6)
    size = drawn = (0, 0)
    while True:
        thing, code, body = way.next()
        if (thing, code) == (shell, 0):
            way.send(shell, 3, *struct.unpack("<I", body))
        elif (thing, code) == (top, 0):
            size = struct.unpack_from("<ii", body)
        elif (thing, code) == (top, 1):
            return
        elif (thing, code) == (frame, 0):
            way.send(frame, 4, *struct.unpack("<I", body))
            if size == drawn:
                way.send(surface, 6)
                continue
            drawn = size
            show(way, shm, surface, size, painted(size, KINDS[sys.argv[1]](*size)))
            print("there", flush=True)


KINDS = {"notes": notes, "files": files, "photos": photos, "terminal": terminal}


def main():
    """Connect, and be what the first argument says."""
    way = Wayland()
    way.find()
    compositor, shm = way.bind("wl_compositor", 4), way.bind("wl_shm")
    (wallpaper if sys.argv[1] == "wallpaper" else window)(way, compositor, shm)


if __name__ == "__main__":
    main()

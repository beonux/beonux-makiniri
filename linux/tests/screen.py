#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""What a screen of the graphics card shows now, read from the card itself.

So a test sees what a person would see, not what the window manager
believes it drew. Run as root. The pointer is not in it: the card draws it
on its own.
"""

import ctypes
import fcntl
import mmap
import os
import struct
import sys


def ask(card, number, data):
    """One question to the card (an ioctl of DRM)."""
    fcntl.ioctl(card, 0xC0006400 | len(data) << 16 | number, data)
    return data


def lit(card, which=0):
    """A lit screen, the first or the one asked for, and the number of its picture."""
    count = struct.unpack_from("<I", ask(card, 0xA0, bytearray(64)), 36)[0]
    screens = (ctypes.c_uint32 * max(1, count))()
    data = bytearray(64)
    struct.pack_into("<Q", data, 8, ctypes.addressof(screens))
    struct.pack_into("<I", data, 36, count)
    ask(card, 0xA0, data)
    seen = []
    for screen in screens:
        data = bytearray(104)
        struct.pack_into("<I", data, 12, screen)
        picture = struct.unpack_from("<I", ask(card, 0xA1, data), 16)[0]
        if picture:
            seen.append((screen, picture))
    if len(seen) > which:
        return seen[which]
    raise LookupError("no screen is lit")


def grab(path, which=0):
    """Width, height and the pixels of the picture, row by row, as RGB.

    While we read, the next picture may be shown and this one drawn over.
    Then it is a mixture that nobody saw, and we read again.
    """
    card = os.open(path, os.O_RDWR)
    try:
        for _ in range(100):
            picture = lit(card, which)[1]
            seen = read(card, picture)
            if lit(card, which)[1] == picture:
                break
        return seen
    finally:
        os.close(card)


def read(card, picture):
    """The same, of the picture with this number."""
    data = bytearray(104)
    struct.pack_into("<I", data, 0, picture)
    ask(card, 0xCE, data)
    width, height = struct.unpack_from("<II", data, 4)
    handle, pitch, start = (
        struct.unpack_from("<I", data, at)[0] for at in (20, 36, 52)
    )
    share = bytearray(12)
    struct.pack_into("<IIi", share, 0, handle, os.O_CLOEXEC, -1)
    file = struct.unpack_from("<i", ask(card, 0x2D, share), 8)[0]
    rows = bytearray()
    with mmap.mmap(
        file, start + pitch * height, mmap.MAP_SHARED, mmap.PROT_READ
    ) as memory:
        for y in range(height):
            row = memory[start + y * pitch : start + y * pitch + width * 4]
            pixels = bytearray(width * 3)
            pixels[0::3], pixels[1::3], pixels[2::3] = row[2::4], row[1::4], row[0::4]
            rows += pixels
    os.close(file)
    return width, height, bytes(rows)


def light(path):
    """How much red, green and blue the first lit screen lets out, step by step."""
    card = os.open(path, os.O_RDWR)
    number, data = lit(card)[0], bytearray(104)
    struct.pack_into("<I", data, 12, number)
    steps = struct.unpack_from("<I", ask(card, 0xA1, data), 28)[0]
    ramps = (ctypes.c_uint16 * (steps * 3))()
    first, length = ctypes.addressof(ramps), steps * 2
    places = (first, first + length, first + 2 * length)
    ask(card, 0xA4, bytearray(struct.pack("<IIQQQ", number, steps, *places)))
    os.close(card)
    return bytes(ramps)


if __name__ == "__main__":
    wide, high, picture = grab(sys.argv[1])
    sys.stdout.buffer.write(b"P6 %d %d 255\n" % (wide, high) + picture)

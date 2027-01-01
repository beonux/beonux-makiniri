#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""A program that takes one picture of the first screen, for tests.

Its arguments are "all", or left, top, width and height; then "now", "next"
(when the screen changes), "pointer" (it is in the picture), "small" (too little memory), "wide" (its rows are
longer, as graphics cards like them) or "twice". It prints
the size of the picture and its colours in hexadecimal, or "failed".
"""

import struct
import sys
import tempfile

from locker import Wayland


def until(way, thing):
    """The next event of this object."""
    while True:
        event = way.next()
        if event[0] == thing:
            return event[1:]


def memory(way, shm, size, form):
    """A buffer of this size, and its file."""
    width, height, stride = size
    file = tempfile.TemporaryFile()  # pylint: disable=consider-using-with
    file.truncate(stride * height)
    pool, buffer = way.new(), way.new()
    way.send(shm, 0, pool, stride * height, fd=file.fileno())
    way.send(pool, 0, buffer, 0, width, height, stride, form)
    return file, buffer


def longer(width):
    """The bytes of a row in steps of 256, and never as few as the pixels need."""
    return (width * 4 // 256 + 1) * 256


def colours(file, width, height, stride):
    """What is in the picture, and that nothing was written beside it."""
    seen = set()
    for row in range(height):
        file.seek(row * stride)
        line = file.read(stride)
        seen |= {line[at : at + 3][::-1].hex() for at in range(0, width * 4, 4)}
        assert not any(line[width * 4 :]), "a row ends where the picture ends"
    return seen


def _wait_ready(way, frame, how):
    """Wait for the frame copy to finish or fail; return True on success."""
    while True:
        code, _ = until(way, frame)
        if code == 3:
            print("failed", flush=True)
            return False
        # The first picture may be there before the second wish arrives, which ends the connection.
        if code == 2 and how != "twice":
            return True


def main():
    """Ask, give the memory, wait, and say what is on it."""
    way = Wayland()
    way.find()
    output, shm = way.bind("wl_output"), way.bind("wl_shm")
    manager, frame = way.bind("zwlr_screencopy_manager_v1", 3), way.new()
    *area, how = sys.argv[1:]
    if area == ["all"]:
        way.send(manager, 0, frame, int(how == "pointer"), output)
    else:
        way.send(manager, 1, frame, 0, output, *map(int, area))
    code, body = until(way, frame)
    if code == 3:
        print("failed", flush=True)
        return
    form, width, height, stride = struct.unpack("<IIII", body)
    assert until(way, frame)[0] == 6, "that is all of it"
    height -= int(how == "small")
    stride = longer(width) if how == "wide" else stride
    file, buffer = memory(way, shm, (width, height, stride), form)
    way.send(frame, 2 if how == "next" else 0, buffer)
    if how == "next":
        print("waits", flush=True)
    if how == "twice":
        way.send(frame, 0, buffer)
    if _wait_ready(way, frame, how):
        seen = colours(file, width, height, stride)
        print(width, height, *sorted(seen), flush=True)


if __name__ == "__main__":
    main()

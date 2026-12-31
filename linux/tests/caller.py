#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""A program that shares the first screen or a window, for tests.

Its argument is "screen", "pointer" (a screen, with the pointer) or the place
of a window in the list; "list" prints what the windows are called there. For each line of its input it asks for one picture and prints the
size and the colours of it, or "failed". With "wide" on the line, the rows
of the memory are longer than the picture is wide. When what it shares is gone, it
prints "stopped".
"""

import struct
import sys

from camera import colours, longer, memory
from locker import Wayland


def handle_of(way, wanted):
    """The window at this place in the list."""
    listed, handles = way.bind("ext_foreign_toplevel_list_v1"), []
    done = way.new()
    way.send(1, 0, done)
    while True:
        thing, code, body = way.next()
        if thing == done:
            return handles[wanted]
        if (thing, code) == (listed, 0):
            handles.append(struct.unpack("<I", body)[0])


def source_of(way, what):
    """What is shared, as the protocol names it."""
    what = what.removesuffix("+")
    if what in ("screen", "pointer"):
        maker, thing = way.bind("ext_output_image_capture_source_manager_v1"), way.bind("wl_output")
    else:
        maker, thing = way.bind("ext_foreign_toplevel_image_capture_source_manager_v1"), handle_of(way, int(what))
    source = way.new()
    way.send(maker, 0, source, thing)
    return source


class Call:
    """One sharing."""

    def __init__(self, what):
        """Start it and learn the size."""
        self.way, self.size, self.form, self.told = Wayland(), None, None, False
        self.way.find()
        self.shm = self.way.bind("wl_shm")
        manager = self.way.bind("ext_image_copy_capture_manager_v1")
        source = source_of(self.way, what)
        self.session = self.way.new()
        self.way.send(manager, 0, self.session, source, int(what == "pointer" or what.endswith("+")))
        while not self.told:
            self.hear()

    def hear(self):
        """The next event, after what the session says of itself."""
        thing, code, body = self.way.next()
        if thing == self.session:
            if code == 0:
                self.size = struct.unpack("<II", body)
            elif code == 1:
                self.form = struct.unpack("<I", body)[0]
            elif code == 4:
                self.told = True
            elif code == 5:
                print("stopped", flush=True)
                sys.exit()
        return thing, code

    def picture(self, is_wide):
        """Ask for one, and say what is on it."""
        width, height = self.size
        stride = longer(width) if is_wide else width * 4
        frame = self.way.new()
        self.way.send(self.session, 0, frame)
        file, buffer = memory(self.way, self.shm, (width, height, stride), self.form)
        self.way.send(frame, 1, buffer)
        self.way.send(frame, 2, 0, 0, width, height)
        self.way.send(frame, 3)
        while (event := self.hear()) not in ((frame, 3), (frame, 4)):
            pass
        self.way.send(frame, 0)
        if event[1] == 4:
            print("failed", flush=True)
            return
        print(width, height, *sorted(colours(file, width, height, stride)), flush=True)


def identifiers():
    """What each window in the list is called for good."""
    way, called, handles = Wayland(), [], set()
    way.find()
    listed = way.bind("ext_foreign_toplevel_list_v1")
    done = way.new()
    way.send(1, 0, done)
    while (event := way.next())[0] != done:
        if event[:2] == (listed, 0):
            handles.add(struct.unpack("<I", event[2])[0])
        elif event[0] in handles and event[1] == 4:
            called.append(event[2][4:].rstrip(b"\0").decode())
    return called


if __name__ == "__main__":
    if sys.argv[1] == "list":
        print(*identifiers())
        sys.exit()
    CALL = Call(sys.argv[1])
    print("shares", flush=True)
    for LINE in sys.stdin:
        CALL.picture(LINE.strip() == "wide")

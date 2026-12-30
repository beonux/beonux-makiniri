#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""A lock program for tests: one colour, no password.

It asks for the lock and fills the screen with a colour (RRGGBB, the first
argument). It prints what the window manager answers: "locked" or "refused".
A line on its input, "unlock", opens the desktop. Any other end of it is one
that must leave the screen locked.
"""

import os
import socket
import struct
import sys
import tempfile


class Wayland:
    """The few messages of Wayland that a lock needs."""

    def __init__(self):
        path = os.path.join(os.environ["XDG_RUNTIME_DIR"], os.environ["WAYLAND_DISPLAY"])
        self.socket = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        self.socket.connect(path)
        self.last = 1
        self.bytes = b""
        self.globals, self.versions, self.files = {}, {}, []
        self.every = []  # each global: its name and number

    def new(self):
        """The next free object number."""
        self.last += 1
        return self.last

    def send(self, thing, code, *words, fd=None):
        """Send request `code` to `thing`; a word is a number or a text."""
        body = b""
        for word in words:
            if isinstance(word, str):
                text = word.encode() + b"\0"
                body += struct.pack("<I", len(text)) + text + b"\0" * (-len(text) % 4)
            else:
                body += struct.pack("<i" if word < 0 else "<I", word)
        packet = struct.pack("<II", thing, (len(body) + 8) << 16 | code) + body
        if fd is None:
            self.socket.sendall(packet)
        else:
            socket.send_fds(self.socket, [packet], fd if isinstance(fd, tuple) else [fd])

    def next(self):
        """The next event: from what, which, and its body."""
        while len(self.bytes) < 8 or len(self.bytes) < struct.unpack_from("<I", self.bytes, 4)[0] >> 16:
            more, files, _, _ = socket.recv_fds(self.socket, 4096, 4)
            self.files += files
            if not more:
                sys.exit("the window manager is gone")
            self.bytes += more
        thing, head = struct.unpack_from("<II", self.bytes)
        body, self.bytes = self.bytes[8 : head >> 16], self.bytes[head >> 16 :]
        if thing == 1 and head & 0xFFFF == 0:
            sys.exit("error: " + body[12:].rstrip(b"\0").decode())
        return thing, head & 0xFFFF, body

    def find(self):
        """Ask what there is to bind."""
        self.registry, done = self.new(), self.new()
        self.send(1, 1, self.registry)
        self.send(1, 0, done)
        while True:
            thing, _, body = self.next()
            if thing == done:
                return
            if thing == self.registry:
                number, length = struct.unpack_from("<II", body)
                name = body[8 : 7 + length].decode()
                self.every.append((name, number))
                self.globals[name], self.versions[name] = number, struct.unpack("<I", body[-4:])[0]

    def bind(self, name, version=1):
        """Bind a global by its name."""
        if name not in self.globals:
            sys.exit(f"no {name}")
        return self.bind_one(name, self.globals[name], version)

    def bind_one(self, name, which, version=1):
        """Bind one of several with this name, by its number."""
        number = self.new()
        self.send(self.registry, 0, which, name, version, number)
        return number


def paint(way, shm, surface, size, colour):
    """Fill `surface` with one colour."""
    width, height = size
    with tempfile.TemporaryFile() as file:
        file.write(struct.pack("<I", colour) * (width * height))
        file.flush()
        pool, buffer = way.new(), way.new()
        way.send(shm, 0, pool, width * height * 4, fd=file.fileno())
        way.send(pool, 0, buffer, 0, width, height, width * 4, 1)
    way.send(surface, 1, buffer, 0, 0)
    way.send(surface, 2, 0, 0, width, height)
    way.send(surface, 6)


def main():
    """Lock, say so, and wait."""
    way = Wayland()
    way.find()
    compositor, shm = way.bind("wl_compositor", 4), way.bind("wl_shm")
    output, manager = way.bind("wl_output"), way.bind("ext_session_lock_manager_v1")
    lock, surface, shown = way.new(), way.new(), way.new()
    way.send(manager, 1, lock)
    way.send(compositor, 0, surface)
    way.send(lock, 1, shown, surface, output)
    while True:
        thing, code, body = way.next()
        if thing == shown:
            serial, width, height = struct.unpack("<III", body)
            way.send(shown, 1, serial)
            paint(way, shm, surface, (width, height), int(sys.argv[1], 16))
        if thing == lock:
            print(["locked", "refused"][code], flush=True)
            break
    if sys.stdin.readline().strip() == "unlock":
        way.send(lock, 2)
        done = way.new()
        way.send(1, 0, done)
        while way.next()[0] != done:
            pass


if __name__ == "__main__":
    main()

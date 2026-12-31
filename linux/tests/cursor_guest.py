#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""A plain window whose pointer picture is 2400 wide and 1600 high, for `question_again_test.py`. It needs no right of any kind."""

import struct

from guest import Guest, paint

way = Guest()
mouse = way.new()
way.send(way.seat, 0, mouse)
way.open()
print("open", flush=True)
while True:
    sender, code, body = way.next()
    if (sender, code) == (mouse, 0):
        picture = way.new()
        way.send(way.compositor, 0, picture)
        way.send(mouse, 0, struct.unpack_from("<I", body)[0], picture, 1200, 800)
        paint(way, way.shm, picture, (2400, 1600), 0x00C000)
        print("ready", flush=True)
    way.draw(sender, code, body)

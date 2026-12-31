#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""Two programs for `question_attack_test.py`, beside `guest.py`.

"cover" draws over everything and lets each press through to what is below.
"late" is the question, but its first picture comes only after 1.2 seconds.
"""

import struct
import sys
import threading
import time

from guest import Guest, paint, pass_on


def layer_of(way, name):
    """A surface in front of all, over the whole screen. It has no picture yet."""
    shell = way.bind("zwlr_layer_shell_v1")
    surface, layer = way.new(), way.new()
    way.send(way.compositor, 0, surface)
    way.send(shell, 0, layer, surface, 0, 3, name)
    way.send(layer, 0, 0, 0)
    way.send(layer, 1, 1 | 2 | 4 | 8)
    way.send(layer, 2, -1)
    if sys.argv[1] == "cover":
        region = way.new()
        way.send(way.compositor, 1, region)
        way.send(surface, 5, region)  # an empty one: it takes no press
    way.send(surface, 6)
    size = struct.unpack("<III", way.until(layer, 0))
    way.send(layer, 6, size[0])
    return surface, size[1:]


way = Guest()
if sys.argv[1] == "cover":
    surface, size = layer_of(way, "stranger")
else:
    threading.Thread(target=pass_on, daemon=True).start()
    surface, size = layer_of(way, "beonux:tool")
    time.sleep(1.2)
paint(way, way.shm, surface, size, 0x2D825A)
print("ready", flush=True)
way.until(0, 0)

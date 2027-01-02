#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""Measure the time from a key press to a changed picture on screen (plan P1.21).

    sudo python3 tests/speed.py <limit in ms> [program]

Runs on a virtual screen (`vkms`) in CI and on a real graphics card on a PC.
Sends 200 alternating focus keys over `uinput` with motion reduced, polls the
DRM framebuffer's middle row until it changes, and fails if p95 exceeds the
limit.
"""

import argparse
import glob
import json
import math
import mmap
import os
import pathlib
import platform
import socket
import struct
import subprocess
import sys
import tempfile
import time

HERE = pathlib.Path(__file__).resolve().parent
if str(HERE) not in sys.path:
    sys.path.insert(0, str(HERE))

import keyboard  # noqa: E402
import screen  # noqa: E402

KEYS = 200
POLL_SECONDS = 0.0005
TIMEOUT_SECONDS = 2.0
SPEED_CONFIG = (
    "layout { default-column-width { proportion 0.5; } }\n"
    "binds {\n"
    "    Mod+Alt+Left { focus-column-left; }\n"
    "    Mod+Alt+Right { focus-column-right; }\n"
    "}\n"
)


def summary(samples):
    """Return `(middle, ninety_fifth, slowest)` in milliseconds from `samples`."""
    if not samples:
        raise ValueError("at least one sample is needed")
    ordered = sorted(samples)
    count = len(ordered)
    middle = ordered[count // 2]
    at_95 = min(count - 1, max(0, math.ceil(count * 0.95) - 1))
    return middle, ordered[at_95], ordered[-1]


def measure_rounds(rounds, step):
    """Run `rounds` timed calls to `step(index)` and return latencies in ms."""
    samples = []
    for index in range(rounds):
        began = time.perf_counter()
        step(index)
        samples.append((time.perf_counter() - began) * 1000.0)
    return samples


def report_line(samples, limit, host):
    """Format the summary line and return `(passed, line)`."""
    middle, ninety_fifth, slowest = summary(samples)
    line = (
        f"computer: {host} | keys: {len(samples)} | "
        f"middle: {middle:.2f} ms | 95th: {ninety_fifth:.2f} ms | "
        f"slowest: {slowest:.2f} ms | limit: {limit:.1f} ms"
    )
    return ninety_fifth <= limit, line


def choose_card(given=None):
    """Return `given`, a `vkms` card if loaded, or the first lit DRM card."""
    if given:
        return given
    cards = sorted(p for p in glob.glob("/sys/class/drm/card*") if "-" not in os.path.basename(p))
    for path in cards:
        if "vkms" in os.path.realpath(path):
            return "/dev/dri/" + os.path.basename(path)
    for path in cards:
        device = "/dev/dri/" + os.path.basename(path)
        if _is_lit(device):
            return device
    raise RuntimeError("no lit graphics card found")


def _is_lit(device):
    """Whether `device` currently displays a lit CRTC."""
    try:
        card_file = os.open(device, os.O_RDWR)
    except OSError:
        return False
    try:
        screen.lit(card_file)
        return True
    except (LookupError, OSError):
        return False
    finally:
        os.close(card_file)


def middle_row(card_file):
    """Read the middle pixel row of the active framebuffer on `card_file`."""
    picture = screen.lit(card_file)[1]
    data = bytearray(104)
    struct.pack_into("<I", data, 0, picture)
    screen.ask(card_file, 0xCE, data)
    width, height = struct.unpack_from("<II", data, 4)
    handle, pitch, start = (struct.unpack_from("<I", data, at)[0] for at in (20, 36, 52))
    share = bytearray(12)
    struct.pack_into("<IIi", share, 0, handle, os.O_CLOEXEC, -1)
    buffer_file = struct.unpack_from("<i", screen.ask(card_file, 0x2D, share), 8)[0]
    offset = start + (height // 2) * pitch
    try:
        with mmap.mmap(buffer_file, offset + width * 4, mmap.MAP_SHARED, mmap.PROT_READ) as memory:
            return bytes(memory[offset : offset + width * 4])
    finally:
        os.close(buffer_file)


def wait_for_change(card_file, before):
    """Poll `middle_row` until the picture differs from `before`."""
    deadline = time.monotonic() + TIMEOUT_SECONDS
    while time.monotonic() < deadline:
        after = middle_row(card_file)
        if after != before:
            return after
        time.sleep(POLL_SECONDS)
    raise TimeoutError("screen picture did not change after key press")


def send_action(socket_path, name, **words):
    """Send one IPC Action request over `socket_path`."""
    with socket.socket(socket.AF_UNIX) as client:
        client.connect(socket_path)
        payload = json.dumps({"Action": {name: words}}).encode() + b"\n"
        client.sendall(payload)
        return json.loads(client.makefile().readline())


def start_session(program, card):
    """Start `program` on `card` with two contrasting windows and reduced motion."""
    folder = tempfile.TemporaryDirectory()
    config = pathlib.Path(folder.name) / "config.kdl"
    config.write_text(SPEED_CONFIG, encoding="utf-8")
    env = dict(
        os.environ,
        XDG_RUNTIME_DIR=folder.name,
        XDG_STATE_HOME=folder.name,
        LIBSEAT_BACKEND="builtin",
        SEATD_VTBOUND="0",
        MAKINIRI_CARD=card,
    )
    children = []
    manager = subprocess.Popen([program, "-c", str(config)], env=env, stdout=subprocess.PIPE, text=True)
    children.append(manager)
    for _ in range(2):
        name, _, value = manager.stdout.readline().strip().partition("=")
        env[name] = value
    send_action(env["NIRI_SOCKET"], "ReduceMotion", on=True)
    for colour in ("f2ece3", "1e6b52"):
        child = subprocess.Popen([sys.executable, str(HERE / "window.py"), colour], env=env, stdout=subprocess.PIPE, text=True)
        children.append(child)
        child.stdout.readline()
    time.sleep(0.3)
    return folder, children


def stop_session(folder, children):
    """Terminate all started processes and remove `folder`."""
    for child in reversed(children):
        child.kill()
        child.wait()
    folder.cleanup()


def run_benchmark(program, card, keys):
    """Measure `keys` alternating focus flips on `card` and return ms latencies."""
    folder, children = start_session(program, card)
    card_file = os.open(card, os.O_RDWR)
    try:
        with keyboard.plugged(b"Beonux speed keyboard", range(1, 128)) as send:
            return _timed_flips(card_file, send, keys)
    finally:
        os.close(card_file)
        stop_session(folder, children)


def _timed_flips(card_file, send, keys):
    """Hold Super+Alt and time `keys` alternating Left/Right focus changes."""
    modifiers = (keyboard.CODES["super"], keyboard.CODES["alt"])
    arrows = (keyboard.CODES["left"], keyboard.CODES["right"])
    for code in modifiers:
        send(keyboard.EV_KEY, code, 1)
        send(keyboard.EV_SYN, 0, 0)
    time.sleep(0.05)
    try:
        samples = []
        for index in range(keys):
            before = middle_row(card_file)
            key = arrows[index % 2]
            began = time.perf_counter()
            send(keyboard.EV_KEY, key, 1)
            send(keyboard.EV_SYN, 0, 0)
            wait_for_change(card_file, before)
            samples.append((time.perf_counter() - began) * 1000.0)
            send(keyboard.EV_KEY, key, 0)
            send(keyboard.EV_SYN, 0, 0)
            time.sleep(0.005)
        return samples
    finally:
        for code in reversed(modifiers):
            send(keyboard.EV_KEY, code, 0)
            send(keyboard.EV_SYN, 0, 0)


def default_program():
    """Find a built `makiniri` binary beside `linux/tests`."""
    linux_dir = HERE.parent
    for name in ("target/release/makiniri", "target/debug/makiniri", "target/coverage/debug/makiniri"):
        candidate = linux_dir / name
        if candidate.is_file():
            return str(candidate)
    return str(linux_dir / "target/debug/makiniri")


def parse_args(argv=None):
    """Parse `<limit in ms> [program] [--card PATH] [--keys N]`."""
    parser = argparse.ArgumentParser(description="Measure key-to-picture latency on Linux.")
    parser.add_argument("limit", type=float, help="Maximum allowed p95 latency in milliseconds.")
    parser.add_argument("program", nargs="?", default=None, help="Path to the makiniri binary.")
    parser.add_argument("--card", default=None, help="DRM card path (default: vkms or first lit card).")
    parser.add_argument("--keys", type=int, default=KEYS, help="Number of key presses to time.")
    return parser.parse_args(argv)


def main(argv=None):
    """Run the key-to-picture speed gate."""
    args = parse_args(argv)
    program = os.path.abspath(args.program or default_program())
    card = choose_card(args.card)
    samples = run_benchmark(program, card, args.keys)
    host = f"{platform.node()} ({platform.system()} {platform.machine()})"
    passed, line = report_line(samples, args.limit, host)
    print(line)
    if not passed:
        sys.exit(1)


if __name__ == "__main__":
    main()

<!-- SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Benchmarks

`make bench` times the layout model and fails above its budget. CI runs it
with every change.

One sample is one command and its reply through the line protocol, on the
monotonic clock, in a release build. The commands repeat a mix of focus,
move, resize, close and open. Each size runs 20,000 commands five times, and
the middle run counts.

| Windows | p50 | p95 | p99 |
| ---: | ---: | ---: | ---: |
| 10 | 0.46 µs | 0.63 µs | 0.67 µs |
| 50 | 0.79 µs | 0.92 µs | 0.96 µs |
| 200 | 1.79 µs | 2.08 µs | 2.21 µs |
| 500 | 1.88 µs | 3.58 µs | 4.96 µs |

Measured on 2026-12-29 with a MacBook Pro (Apple M1 Pro), macOS 27.3 and
Rust 1.101.0. The budget is 12 µs for the p95 at 200 windows.

| Windows | p50 | p95 | p99 |
| ---: | ---: | ---: | ---: |
| 10 | 0.44 µs | 0.52 µs | 0.55 µs |
| 50 | 1.06 µs | 1.18 µs | 1.23 µs |
| 200 | 2.00 µs | 2.15 µs | 2.32 µs |
| 500 | 2.03 µs | 3.83 µs | 5.06 µs |

Measured on 2027-01-01 on Linux x86_64 (GEEKOM A9, Rust 1.100.1) with thin
LTO, inline single-window columns and allocation-free frame traversal
(down from 2.90 µs p95 at 200 windows and 5.29 µs p95 at 500 windows on
the same host before those changes).

## From a key to the picture on Linux

`sudo python3 linux/tests/speed.py <limit in ms>` (plan P1.21) sends 200
alternating focus keys over `uinput` with motion reduced and polls the DRM
framebuffer's middle row until the picture changes, reporting middle (p50),
95th (p95) and slowest latencies along with the computer name. CI gates it
on a virtual screen (`vkms`) in the Linux workflow (initial ceiling 250 ms
on software GLES; tightened once the first CI run is recorded here).

## What is not measured yet

- How fast macOS applies a frame after the model has decided it.
- The time from a key to the picture on Linux, on a computer with a real
  graphics card.

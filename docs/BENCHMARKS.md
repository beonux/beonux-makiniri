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

## Scalability and footprint stress suite

Measured on 2027-01-02 on Linux x86_64 (GEEKOM A9, Rust 1.100.1, release
profile with `lto = "thin"`, `codegen-units = 1`, `strip = "symbols"`):

### Layout engine (`makiniri-layout`, 10 to 4,096 windows)

| Windows | p25 | p50 | p95 | p99 | Throughput | Process RSS |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 10 | 0.53 µs | 0.56 µs | 0.68 µs | 0.71 µs | 1.77M cmd/s | 3.03 MB |
| 50 | 0.88 µs | 0.97 µs | 1.19 µs | 1.84 µs | 1.00M cmd/s | 3.14 MB |
| 200 | 2.14 µs | 2.38 µs | 2.69 µs | 2.75 µs | 423k cmd/s | 3.38 MB |
| 500 | 4.73 µs | 5.26 µs | 5.72 µs | 6.34 µs | 195k cmd/s | 3.60 MB |
| 1,000 | 9.09 µs | 10.10 µs | 11.04 µs | 13.28 µs | 101k cmd/s | 3.49 MB |
| 2,000 | 17.72 µs | 19.64 µs | 24.45 µs | 53.21 µs | 50k cmd/s | 3.65 MB |
| 4,096 | 35.64 µs | 39.47 µs | 62.51 µs | 112.29 µs | 23k cmd/s | 3.84 MB |

Total RSS delta from 10 to 4,096 windows (`MAX_WINDOWS`) is 356 KB (~87 bytes
per window).

### Desktop frame loop (`makiniri-desk`: `glide` + `seen_on` + `rings` + `handles`)

| Windows | p25 | p50 | p95 | p99 | 60 Hz CPU budget | 120 Hz CPU budget |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 10 | 4.70 µs | 4.75 µs | 4.93 µs | 5.24 µs | 0.03% | 0.06% |
| 50 | 8.06 µs | 8.13 µs | 8.46 µs | 13.71 µs | 0.05% | 0.10% |
| 200 | 18.87 µs | 18.93 µs | 19.28 µs | 31.40 µs | 0.12% | 0.23% |
| 500 | 40.26 µs | 40.33 µs | 40.75 µs | 43.37 µs | 0.24% | 0.49% |

### Embedded `#![no_std]` IPC (`makiniri-ipc`) and binary footprint

| Operation | p25 | p50 | p95 | p99 |
| --- | ---: | ---: | ---: | ---: |
| `Request::parse` (JSON command) | 0.26 µs | 0.27 µs | 0.31 µs | 0.32 µs |
| `State::events` delta (10 windows) | 6.13 µs | 6.15 µs | 6.23 µs | 6.51 µs |
| `State::events` delta (50 windows) | 29.09 µs | 29.22 µs | 30.54 µs | 32.00 µs |
| `State::events` delta (200 windows) | 107.67 µs | 109.44 µs | 114.74 µs | 118.15 µs |

- Stripped `makiniri-strip` release binary (x86_64): **680 KB** (down from
  951 KB before `strip = "symbols"` and `codegen-units = 1`).
- `makiniri-rules` (`#![no_std]`, zero-alloc) + `makiniri-ipc` (`#![no_std]`
  + `alloc`) compile cleanly for `thumbv7em-none-eabihf` (ARM Cortex-M4F),
  `aarch64-unknown-linux-gnu` (Raspberry Pi 4/5), and `wasm32`.
- Frosted glass blur shader (`linux/src/shaders/frost.frag`) renders at 1/8
  resolution with 13 precomputed bilinear hardware-filtered taps (0 `exp()`
  calls, 0 divisions per pixel, cached when nothing below changes).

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

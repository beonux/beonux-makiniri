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

| Windows | p50 | p95 | p99 |
| ---: | ---: | ---: | ---: |
| 10 | 0.45 µs | 0.51 µs | 0.54 µs |
| 50 | 0.98 µs | 1.09 µs | 1.12 µs |
| 200 | 2.08 µs | 2.26 µs | 2.33 µs |
| 500 | 2.12 µs | 4.03 µs | 5.52 µs |

Measured on 2027-01-02 on Linux ARM64 (`ubuntu-24.04-arm`, CI run
53231501688, `cargo xtask bench`, budget 12 µs at 200 windows).

## Scalability and footprint stress suite

Measured on 2027-01-02 on Linux x86_64 (GEEKOM A9, `rustc 1.100.1 (20ddd0171 2026-11-25)`,
pinned to one core via `taskset -c 0`, release profile with `lto = "thin"`,
`codegen-units = 1`, `strip = "symbols"`):

### Layout engine (`makiniri-layout`, 10 to 4,096 windows)

| Windows | p25 | p50 | p95 | p99 | Throughput | RssAnon | PSS |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 10 | 0.34 µs | 0.37 µs | 0.45 µs | 0.48 µs | 2.70M cmd/s | 188 KB | 908 KB |
| 50 | 0.56 µs | 0.62 µs | 0.73 µs | 0.76 µs | 1.60M cmd/s | 236 KB | 953 KB |
| 200 | 1.43 µs | 1.58 µs | 1.81 µs | 1.85 µs | 624k cmd/s | 484 KB | 1.20 MB |
| 500 | 3.15 µs | 3.50 µs | 3.98 µs | 4.55 µs | 279k cmd/s | 696 KB | 1.41 MB |
| 1,000 | 6.26 µs | 6.92 µs | 7.85 µs | 10.95 µs | 143k cmd/s | 612 KB | 1.33 MB |
| 2,000 | 12.09 µs | 13.35 µs | 15.85 µs | 30.67 µs | 74k cmd/s | 772 KB | 1.49 MB |
| 4,096 | 23.17 µs | 25.68 µs | 38.57 µs | 88.02 µs | 34.5k cmd/s | 968 KB | 1.69 MB |

Baseline process memory is `RssAnon = 180 KB`, `PSS = 632 KB`, `VmRSS = 2.84 MB`.
Private anonymous memory (`RssAnon`) at 4,096 windows (`MAX_WINDOWS`) stays under
1 MB (~192 bytes/window including undo/watch buffers).

### Desktop frame loop (`makiniri-desk`: `glide` + `seen_on` + `rings` + `handles`)

| Windows | p25 | p50 | p95 | p99 | 60 Hz CPU budget | 120 Hz CPU budget |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 10 | 3.39 µs | 3.44 µs | 3.62 µs | 3.77 µs | 0.02% | 0.04% |
| 50 | 5.74 µs | 5.78 µs | 5.92 µs | 6.17 µs | 0.03% | 0.07% |
| 200 | 13.16 µs | 13.22 µs | 13.49 µs | 15.75 µs | 0.08% | 0.16% |
| 500 | 28.13 µs | 28.27 µs | 28.65 µs | 31.64 µs | 0.17% | 0.34% |

Steady-state desktop memory at 500 windows: `RssAnon = 676 KB`, `PSS = 1.65 MB`.

### Embedded `#![no_std]` IPC (`makiniri-ipc`) and binary footprint

| Operation | p25 | p50 | p95 | p99 |
| --- | ---: | ---: | ---: | ---: |
| `Request::parse` (JSON command) | 0.17 µs | 0.18 µs | 0.20 µs | 0.21 µs |
| `State::events` (10 windows) | 2.16 µs | 2.23 µs | 2.32 µs | 2.35 µs |
| `State::events` (50 windows) | 9.13 µs | 9.18 µs | 9.27 µs | 10.69 µs |
| `State::events` (200 windows) | 34.85 µs | 35.05 µs | 37.01 µs | 39.14 µs |
| `State::windows_changed_into` (200w, reused buf) | 30.9 µs | 31.06 µs | 31.62 µs | 34.37 µs |
| `State::windows_changed_into` (200w, mixed UTF-8 + escapes) | 42.04 µs | 42.16 µs | 43.05 µs | 45.69 µs |

- Direct integer/slice serialization cut 200-window `State::events` from
  626.8 µs p50 to 35.05 µs (17.9x faster; 20.2x faster with a reused buffer).
  Single-pass chunked escaping in `json.rs::quote` avoids char-by-char
  fallbacks on mixed Unicode/quoted/control titles (42.16 µs p50 across 200
  escaped UTF-8 titles, handling `0x7F` and `U+0080..=U+009F` without
  `core::fmt`), and `windows_changed_into` shrinks oversized buffers after
  transient spikes (`SHRINK_FLOOR = 64 KB`, shrinking when `cap > max(4 * need, 64 KB)`;
  the single shrinking call may incur one allocator `realloc`/`munmap`
  outlier off the compositor render path).
- Hardware-GLES RSS/PSS breakdown on Linux (including Raspberry Pi 4/5) is
  captured reproducibly with `scripts/profile-rss.sh [pid]`, separating
  private heap (`RssAnon`) from shared/DMA-BUF/GBM mappings (`Pss`,
  `RssShmem`, `SwapPss`).
- Wire-format delta schema is intentionally deferred: at 31 to 35 µs p50 for
  200 windows, keeping wire compatibility with Beonux shells outweighs the
  coordination cost unless high-frequency 200+ window churn demands it.
- Stripped `makiniri-strip` release binary (x86_64): **680 KB** (down from
  951 KB before `strip = "symbols"` and `codegen-units = 1`).
- `thumbv7em-none-eabihf` (ARM Cortex-M4F) machine-code symbol audit
  (`llvm-nm -u` with `CARGO_PROFILE_RELEASE_LTO=false`):
  - `makiniri-rules` (`#![no_std]`): **0 undefined symbols** (no `__aeabi_d*`,
    no `__aeabi_f*`, no `core::fmt`, no `panic`, no `alloc`).
  - `makiniri-ipc` (`#![no_std]` + `alloc`): hot event serialization
    (`state_write.rs` and `json.rs::quote`) pulls zero `f64` and zero
    `core::fmt`; `__aeabi_d*` soft-float helpers exist only for RFC 8259
    `Value::Real(f64)` parsing/formatting and are dead-stripped under LTO
    when an embedded target only emits events.
- Frosted glass blur (`linux/src/frost.rs` + `frost.frag`) renders at 1/8
  resolution with 13 precomputed bilinear hardware-filtered taps (0 `exp()`
  calls, 0 divisions), caches when content beneath is unchanged, and skips
  the GLES draw call when element-local physical `damage` is empty (after
  Smithay's `OutputDamageTracker` accounts for scroll/glide viewport shifts
  and `is_framebuffer_effect()` backdrop capture).

## From a key to the picture on Linux

`sudo python3 linux/tests/speed.py <limit in ms>` (plan P1.21) sends 200
alternating focus keys over `uinput` with motion reduced and polls the DRM
framebuffer's middle row until the picture changes, reporting middle (p50),
95th (p95) and slowest latencies along with the computer name.

| Environment | Keys | Middle (p50) | 95th (p95) | Slowest | CI limit |
| :--- | ---: | ---: | ---: | ---: | ---: |
| GitHub Actions `ubuntu-latest` (`vkms` + software GLES, instrumented debug binary, CI run 53231501688, 2027-01-02) | 200 | 11.52 ms | 12.02 ms | 17.09 ms | 50 ms |
| GitHub Actions `ubuntu-latest` (`vkms` + software GLES, instrumented debug binary, CI run 53273643268, 2027-01-02) | 200 | 11.37 ms | 14.46 ms | 20.36 ms | 50 ms |

CI tightened the gate from its initial 250 ms ceiling to 50 ms after the
measured runs recorded 11.37 to 11.52 ms median and 12.02 to 14.46 ms p95
(sub-frame at 60 Hz even on software GLES).

## What is not measured yet

- How fast macOS applies a frame after the model has decided it.
- The time from a key to the picture on Linux, on a computer with a real
  graphics card.

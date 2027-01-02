<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

<p align="center">
  <img src="https://cloudcdn.pro/makiniri/v1/logos/makiniri-0.0.2.svg" alt="Makiniri logo" width="128" />
</p>

<h1 align="center">beonux-makiniri</h1>

<p align="center">
  The window manager of Beonux. Windows stand side by side in a strip. In the row, no window covers another. A Mac app has the same layout.
</p>

<p align="center">
  <a href="https://github.com/beonux/beonux-makiniri/actions"><img src="https://img.shields.io/github/actions/workflow/status/beonux/beonux-makiniri/ci.yml?event=pull_request&amp;style=for-the-badge&amp;logo=github" alt="Build" height="28" /></a>
  <a href="https://github.com/beonux/beonux-makiniri"><img src="https://img.shields.io/badge/source-v0.0.1-fc8d62?style=for-the-badge&amp;logo=github" alt="Source v0.0.1" height="28" /></a>
  <a href="DEVELOPMENT.md"><img src="https://img.shields.io/badge/docs-guide-4349C8?style=for-the-badge&amp;labelColor=555555&amp;logo=readthedocs" alt="Docs" height="28" /></a>
  <a href="https://scorecard.dev/viewer/?uri=github.com/beonux/beonux-makiniri"><img src="https://img.shields.io/ossf-scorecard/github.com/beonux/beonux-makiniri?style=for-the-badge&amp;label=OpenSSF%20Scorecard&amp;logo=openssf" alt="OpenSSF Scorecard" height="28" /></a>
  <a href="https://www.bestpractices.dev/projects/19066"><img src="https://img.shields.io/cii/percentage/19066?style=for-the-badge&amp;label=OpenSSF%20Best%20Practices&amp;logo=openssf" alt="OpenSSF Best Practices" height="28" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0--or--later-blue.svg?style=for-the-badge" alt="License: GPL-3.0-or-later" height="28" /></a>
  <a href="#requirements"><img src="https://img.shields.io/badge/Rust-1.88-93450a.svg?style=for-the-badge&amp;logo=rust" alt="Rust 1.88" height="28" /></a>
</p>

<p align="center">
  <img src="https://cloudcdn.pro/makiniri/v1/images/demo-0.0.1.gif" alt="Four windows open side by side. Keys move the focus and a window along the strip, make a window wider, and show all windows at once." width="100%" />
</p>

---

## Contents

**Getting started**

- [Install](#install)
- [Requirements](#requirements)
- [Quick Start](#quick-start)

**The beonux-makiniri ecosystem**

- [The beonux-makiniri ecosystem](#the-beonux-makiniri-ecosystem)

**Desktop reference**

- [Capabilities at a glance](#capabilities-at-a-glance)
- [Ecosystem comparison](#ecosystem-comparison)
- [Benchmarks](#benchmarks)
- [Features](#features)
- [Configuration](#configuration)
- [Examples](#examples)

**Operational**

- [When not to use beonux-makiniri](#when-not-to-use-beonux-makiniri)
- [Development](#development)
- [Security](#security)
- [Documentation](#documentation)
- [Stability guarantees](#stability-guarantees)
- [License](#license)

---

## Install

The window manager is part of the Beonux image and starts with it. To read or build the code, or to build the Mac app, clone this repository.

```sh
git clone https://github.com/beonux/beonux-makiniri.git
cd beonux-makiniri
```

---

## Requirements

- **On Linux:** Rust 1.88 or later, and the files for developers of EGL, GBM, GLES, libinput, libseat, libudev, Wayland and xkbcommon.
- **On a Mac:** Apple silicon, Xcode 27.3 and Rust 1.85 or later. Tested on macOS 27.3. The oldest supported version is 27.2.1. Intel Macs are not supported.

---

## Quick Start

On Linux, build the window manager and let it check a settings file:

```sh
cargo build --manifest-path linux/Cargo.toml
echo 'layout { gaps 13; }' > config.kdl
linux/target/debug/makiniri validate -c config.kdl
```

To choose it at the login screen, where the session is called Beonux, build and install it. `sudo make uninstall-linux` takes away what this puts there:

```sh
make linux
sudo make install-linux
```

Super + Enter opens a terminal, and Ctrl + Alt + Delete leaves. [Using Makiniri on Linux](docs/USER-MANUAL.md) has every key and the way over from niri. This was not tried on another distribution so far.

On a Mac with the full Xcode, build the app and open it. `SIGN=-` signs it for your Mac alone; without it the build asks for our own certificate. Then turn on **Tiling** in its menu:

```sh
SIGN=- make bundle
open build/Makiniri.app
build/Makiniri.app/Contents/MacOS/Makiniri --list
```

`--list` says which windows it would arrange, and changes nothing. The [Mac guide](docs/MAC.md) has every key.

---

## The beonux-makiniri ecosystem

Start with the [Beonux website](https://beonux.com/) for a tour of the desktop, or read the [USB guide](https://github.com/beonux/beonux-core/blob/main/docs/LIVE-ISO.md) to try it on your computer.

| Component | Purpose | Use case |
| :--- | :--- | :--- |
| [beonux.github.io](https://github.com/beonux/beonux.github.io) | The website, beonux.com. | Discover |
| [beonux-wiki](https://github.com/beonux/beonux-wiki) | The handbook, from the first start to troubleshooting. | Discover |
| [beonux-typography](https://github.com/beonux/beonux-typography) | How Beonux uses type, as a website in English and French. | Discover |
| [beonux-core](https://github.com/beonux/beonux-core) | The system image, its installer and its image tests. | Install |
| [beonux-mac](https://github.com/beonux/beonux-mac) | A Mac app that puts Beonux beside macOS. In preparation. | Install |
| [beonux-iso](https://github.com/beonux/beonux-iso) | The earlier builder of a live USB key. Archived: beonux-core does this now. | Install |
| [beonux-calamares](https://github.com/beonux/beonux-calamares) | The earlier graphical installer. Archived: beonux-core does this now. | Install |
| [beonux-shell](https://github.com/beonux/beonux-shell) | The top bar, dock, launcher, control centre and lock screen. | Desktop |
| [beonux-makiniri](https://github.com/beonux/beonux-makiniri) | The window manager of Beonux, and a Mac app with the same layout. | Desktop |
| [beonux-settings](https://github.com/beonux/beonux-settings) | System Settings, one app for every setting. | Desktop |
| [beonux-ai](https://github.com/beonux/beonux-ai) | The offline assistant, off until you turn it on. | Desktop |
| [beonux-fonts](https://github.com/beonux/beonux-fonts) | Beonux Sans, its terminal cut, and fonts for other languages. | Desktop |
| [beonux-icons](https://github.com/beonux/beonux-icons) | The icons, for light and dark. | Desktop |
| [beonux-wallpapers](https://github.com/beonux/beonux-wallpapers) | The wallpapers, each for light and dark. | Desktop |
| [beonux-plymouth](https://github.com/beonux/beonux-plymouth) | The picture while the computer starts. | Desktop |
| [beonux-common](https://github.com/beonux/beonux-common) | The code that the Beonux apps share. In preparation. | Apps |
| [beonux-preview](https://github.com/beonux/beonux-preview) | Pictures and PDF files. In preparation. | Apps |
| [beonux-video](https://github.com/beonux/beonux-video) | Video Player. In preparation. | Apps |
| [beonux-music](https://github.com/beonux/beonux-music) | Audio Player. In preparation. | Apps |
| [beonux-terminal](https://github.com/beonux/beonux-terminal) | Terminal, for people who type commands. In preparation. | Apps |
| [beonux-calculator](https://github.com/beonux/beonux-calculator) | Calculator, with exact fractions, units and a list of sums. In preparation. | Apps |
| [beonux-calendar](https://github.com/beonux/beonux-calendar) | Calendar, kept in one file on the computer. In preparation. | Apps |
| [beonux-clock](https://github.com/beonux/beonux-clock) | Clock: world times, alarms, a stopwatch and timers. In preparation. | Apps |
| [beonux-qr](https://github.com/beonux/beonux-qr) | QR codes, as a Rust library. | System |
| [beonux-passkey](https://github.com/beonux/beonux-passkey) | Passkeys kept on the computer. In preparation. | System |
| [beonux-decisions](https://github.com/beonux/beonux-decisions) | The rules for updates and for going back, with their proofs. | System |
| [beonux-upgrade](https://github.com/beonux/beonux-upgrade) | Updates: look for one, try it, keep it or go back. | Maintenance |
| [beonux-recovery](https://github.com/beonux/beonux-recovery) | Tools that repair a computer that does not start. | Maintenance |
| [beonux-press](https://github.com/beonux/beonux-press) | Pictures, artwork and facts for reviewers. | Project |
| [beonux-inventory](https://github.com/beonux/beonux-inventory) | Search everything that Beonux is made of. | System |
| [beonux-i18n](https://github.com/beonux/beonux-i18n) | The words of every translation, their style rules and one check. | Project |
| [.github](https://github.com/beonux/.github) | The page of the organisation and the rules of the community. | Project |

---

## Capabilities at a glance

| Area | Capability | Status |
| :--- | :--- | :--- |
| Layout | A strip of windows on each screen, with workspaces above and below | In the image |
| Views | All windows, the windows of one app, or the desktop | In the image |
| Privacy | Panels and apps that others do not see when you share the screen | Tested |
| Mac app | The same layout, and every window goes back when you stop | Tested, not released |

---

## Ecosystem comparison

| Project | Start here for | What you get | What you need |
| :--- | :---: | :---: | :---: |
| Makiniri | Windows in a row that never cover each other | One layout on Beonux and on the Mac | The Beonux image, or a Mac |
| niri | A scrolling window manager for Linux | The project whose layout and settings Makiniri follows | Linux |

No speed or feature ranking is claimed. [The list of commands](docs/PARITY.md) says what Makiniri has of niri's, one by one, and [what differs from niri](docs/COMPARISON.md) helps you choose.

---

## Benchmarks

| Scenario | Result | Environment |
| :--- | ---: | :--- |
| One command to the layout, 200 windows, p95 | 2.1 µs (limit: 12 µs) | MacBook Pro (M1 Pro), `make bench`, 2026-12-29 |
| One command to the layout, 200 windows, p95 | 2.26 µs (limit: 12 µs) | Linux ARM64 (`ubuntu-24.04-arm`), `make bench`, 2027-01-02 |
| One command to the layout, 200 windows, p95 | 1.81 µs (624k cmd/s) | Linux x86_64 (`taskset -c 0`), release + thin LTO, 2027-01-02 |
| One command to the layout, 4,096 windows, p95 | 38.57 µs (`RssAnon`: 968 KB) | Linux x86_64 (`taskset -c 0`), release + thin LTO, 2027-01-02 |
| Desktop frame loop (`makiniri-desk`), 500 windows, p95 | 28.65 µs (0.17% of 60 Hz, 0.34% of 120 Hz) | Linux x86_64 (`taskset -c 0`), release + thin LTO, 2027-01-02 |
| `#![no_std]` IPC `WindowsChanged`, 200 windows, p50 | 31.06 µs (42.16 µs mixed UTF-8 + escapes) | Linux x86_64 (`taskset -c 0`), reused buffer, 2027-01-02 |
| Key press to changed DRM picture (200 keys), p95 | 12.02 to 14.46 ms (middle: 11.37 to 11.52 ms, limit: 50 ms) | Linux x86_64 (`vkms` + software GLES), `speed.py`, 2027-01-02 |

See [all results and how to measure them](docs/BENCHMARKS.md).

---

## Features

### A strip instead of a pile

A new window opens beside the one in use. The strip moves so that the window you work in is in view, and the others keep their size and place.

### All windows, one app, or the desktop

Rest the pointer in a corner of the screen, or press a key. All windows become small, or they leave for the corners and show the desktop. The same key brings them back.

### Your screen stays yours

On Beonux, the window that asks for a password and the panels you choose are missing on a screen that you share. You still see them.

---

## Configuration

Makiniri reads `~/.config/makiniri/config.kdl`, and where that is missing `~/.config/niri/config.kdl`, which Beonux writes at the first sign-in. Both have the format of niri's file: gaps, widths, rules for apps, keys and corners. A mistake keeps the last good file in use. Beonux starts with [these settings](https://github.com/beonux/beonux-core/blob/main/mkosi.extra/usr/share/beonux/niri/config.kdl), and System Settings changes them for you, in `~/.config/niri/beonux/`.

[What is read](docs/CONFIG.md) lists every setting, for Linux and for the Mac.

---

## Examples

Ask the window manager which windows are open, from a terminal in Beonux:

```sh
niri msg windows
```

It answers to the name `niri` as well, so that programs made for niri work.

---

## When not to use beonux-makiniri

- You want windows that lie over each other as a rule. A window can float, but the strip is the normal place.
- You need programs that only speak X11. They do not run.
- You have an Intel Mac. The [limits of the Mac app](docs/MAC.md#limits) name the rest.

---

## Development

```sh
make check
```

`make check` runs every check of the shared code and the Mac app, on a Mac. `make shared` runs those that need no Mac. The window manager is tested on virtual screens, on Linux. See the [developer guide](DEVELOPMENT.md).

---

## Security

The Mac app runs no code of others, calls no private function of macOS, and never reads the title of a window. The Linux window manager draws the lock screen over everything, and stays locked when the lock program fails.

Use the [security policy](SECURITY.md) for vulnerability reports. Keep sensitive findings out of public issues.

---

## Documentation

- [Using it on Linux](docs/USER-MANUAL.md) and [on the Mac](docs/MAC.md)
- [What differs from niri](docs/COMPARISON.md)
- [Settings that are read](docs/CONFIG.md) and [commands](docs/IPC.md)
- [Architecture](docs/ARCHITECTURE.md) and [decisions](docs/adr/)
- [Supported systems](docs/POLICIES.md)
- [Packages](docs/PACKAGING.md)
- [Implementation plan](docs/IMPLEMENTATION-PLAN.md)
- [Origin of the code](docs/legal/PROVENANCE.md)
- [Contributing](CONTRIBUTING.md)
- [Beonux organisation](https://github.com/beonux)

---

## Stability guarantees

Settings and commands can change in a preview, before 0.1.0. The names that macOS keeps permissions under are [fixed](docs/adr/0001-bundle-identity.md), so an update does not ask again.

---

## License

The [GNU General Public License, version 3 or later](LICENSE), covers this repository. Makiniri is an independent project and not affiliated with niri.

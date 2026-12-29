<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

<p align="center">
  <img src="https://cloudcdn.pro/makiniri/v1/logos/makiniri-0.0.2.svg" alt="Makiniri logo" width="128" />
</p>

<h1 align="center">Makiniri</h1>

<p align="center">
  A scrolling window manager for macOS, built so you can always get back to your work.
</p>

<p align="center">
  <a href="https://github.com/beonux/beonux-makiniri/actions"><img src="https://img.shields.io/github/actions/workflow/status/beonux/beonux-makiniri/ci.yml?style=for-the-badge&logo=github" alt="Build" height="28" /></a>
  <a href="https://github.com/beonux/beonux-makiniri/releases"><img src="https://img.shields.io/github/v/release/beonux/beonux-makiniri?style=for-the-badge&color=fc8d62&logo=apple" alt="Registry" height="28" /></a>
  <a href="https://github.com/beonux/beonux-makiniri/tree/main/docs"><img src="https://img.shields.io/badge/docs-in%20repository-blue?style=for-the-badge&labelColor=555555&logo=markdown" alt="Docs" height="28" /></a>
  <a href="https://scorecard.dev/viewer/?uri=github.com/beonux/beonux-makiniri"><img src="https://img.shields.io/ossf-scorecard/github.com/beonux/beonux-makiniri?style=for-the-badge&label=OpenSSF%20Scorecard&logo=openssf" alt="OpenSSF Scorecard" height="28" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0--or--later-blue.svg?style=for-the-badge" alt="License: GPL-3.0-or-later" height="28" /></a>
  <a href="https://github.com/beonux/beonux-makiniri/blob/main/docs/POLICIES.md"><img src="https://img.shields.io/badge/macOS-27.3%20%7C%20Rust%201.85-93450a.svg?style=for-the-badge&logo=apple" alt="macOS 27.3, Rust 1.85" height="28" /></a>
</p>

<p align="center">
  <img src="https://cloudcdn.pro/makiniri/v1/images/demo-0.0.1.gif" alt="Makiniri tiling three windows into a scrolling strip from its menu-bar menu, then putting them back with Stop Tiling" width="100%" />
</p>

---

## Contents

**Getting started**

- [Install](#install): build from source; no release yet
- [Requirements](#requirements): toolchain floor, platforms
- [Quick Start](#quick-start): build, open Makiniri.app, turn Tiling on

**The Makiniri ecosystem**

- [The Makiniri ecosystem](#the-makiniri-ecosystem): one repository: core, app, fixtures

**Library reference**

- [Capabilities at a glance](#capabilities-at-a-glance): the current surface by theme
- [Ecosystem comparison](#ecosystem-comparison): what is compared, and what is not yet
- [Benchmarks](#benchmarks): headline numbers; full table at [`docs/BENCHMARKS.md`](docs/BENCHMARKS.md)
- [Features](#features): module-level capability list
- [Configuration](#configuration): core options
- [Examples](#examples): runnable example index

**Operational**

- [When not to use Makiniri](#when-not-to-use-makiniri): limitations
- [Development](#development): make targets, fuzzing, CI
- [Security](#security): guarantees and compliance
- [Documentation](#documentation): all reference docs
- [Stability guarantees](#stability-guarantees): SemVer axis, output stability, minimum toolchain discipline
- [License](#license)

---

## Install

### As a Swift library

```text
Not offered: Makiniri is an app. MakiniriPlatform is internal and unpublished.
```

Build the app from source:

```sh
git clone https://github.com/beonux/beonux-makiniri && cd beonux-makiniri
make bundle   # builds and signs build/Makiniri.app
make install  # bundles, then copies Makiniri.app into ~/Applications
```

`make install` needs no administrator rights; set `PREFIX=/Applications`
to install for every account. Quit Makiniri first: nothing is replaced
while it runs. `make uninstall` removes the app, its state folder, its
settings and its Accessibility grant. It stops, changing nothing, while
a recovery journal holds windows not yet put back: choose Rescue Windows
first.

0.0.1 is the first public release, with a signed installer (plan
D23); an earlier 0.0.1 pre-release of 2026-12-18 was source only and is
withdrawn. `scripts/bundle.sh` signs with the maintainer's Developer ID; set
`SIGN=-` for an ad hoc signature.

---

## Requirements

- An Apple silicon Mac. macOS 27.3 is the first qualification target;
  27.2.1 is the baseline (`docs/POLICIES.md`). Intel Macs are not supported.
- Xcode 27.3 (Swift 6.4), Rust 1.85 or later, SwiftLint, reuse and typos
  for `make check`.
- Accessibility access: Makiniri.app asks for it when you choose Start
  Tiling or Capability Report; run from a terminal (`--tile`), the
  terminal needs it.

---

## Quick Start

Makiniri puts the standard windows on your main display in niri's
scrolling strip: one column per window, side by side, scrolling to keep
the focused one in view.

```sh
make bundle
open build/Makiniri.app
```

The first time, a welcome window explains what Makiniri does and shows
the keys; choose **Start Tiling** there, or turn on the **Tiling** switch
in the Makiniri menu in the menu bar. macOS then asks you to allow
Makiniri in Privacy & Security > System & App Protection Override
(Accessibility before macOS 27.3); allow it, then turn
Tiling on again. From then on Makiniri tiles as soon as it opens, until
you turn Tiling off or press Option-Command-Q. If tiling stops on its
own, the menu says why, under the switch.

The keys are niri's own, with Option-Command where niri uses its Mod
(Super) key: Option and Command sit side by side, where Super is on a
PC keyboard. niri's Control and Shift layers are kept. Where macOS
already uses one of niri's keys, macOS keeps it: Option-Command-W, -H,
-D, -M and -V. Any shortcut can be changed, or turned off, in
**Settings… > Shortcuts**: click its keys and type new ones.

| Keys | Action |
| :--- | :--- |
| Option-Command-Left / Right | focus the column left / right |
| Option-Command-Up / Down | focus the window above / below in the column |
| Control-Option-Command-Left / Right | move the column left / right, and past the end to the next display |
| Control-Option-Command-Up / Down | move the window up / down its column |
| Option-Command-Home / End | focus the first / last column (Fn-Left / Fn-Right on a laptop) |
| Control-Option-Command-Home / End | move the column to the start / end |
| Option-Command-Page Up / Page Down | show the workspace above / below (Fn-Up / Fn-Down on a laptop) |
| Control-Option-Command-Page Up / Page Down | move the column to the workspace above / below |
| Option-Shift-Command-Page Up / Page Down | move the workspace up / down the list |
| Option-Command-1 to 9 | show workspace 1 to 9; Option-Command-0, the one shown before |
| Control-Option-Command-1 to 9 | move the column to workspace 1 to 9 |
| Option-Shift-Command-Left / Right | focus the display on the left / right |
| Control-Option-Shift-Command-Left / Right | move the column to the display on the left / right |
| Option-Command-R | next width: thirds, half, two thirds; with Shift, the width before |
| Option-Shift-Command-1 / 2 / 3 / 4 | width: 1/4, 1/2, 3/4, the whole screen |
| Option-Command-F | full width, and back; with Control, widen into the room left on screen |
| Option-Command-minus / equals | narrower / wider by a tenth of the screen |
| Option-Command-C | centre the column on the screen; with Control, the columns on screen together |
| Option-Command-[ / ] | stack the window into the column on the left / right, or take it out |
| Control-Option-Command-R | equal heights in the column; with Shift too, the next height |
| Option-Command-\\ | show the column as tabs (one window, full height), and back |
| Option-Command-Return | float the window (back where it was), or tile it again |
| Option-Command + drag | move the column along the strip (hold it at a screen edge to keep going); any other window moves freely |
| Option-Command-Shift + drag | set the column's width, and a stacked window's height; any other window resizes freely |
| Option-Command + two-finger swipe | scroll the strip, one column per step |
| Option-Command-O | overview: every workspace's windows by app; click one to go to it, Escape to close |
| Option-Command-Z | undo the last layout change |
| Option-Shift-Command-/ | show the everyday keys; press again for every key, a third time to hide |
| Option-Command-Q | stop tiling and put every window back |

Windows glide into place, an accent-coloured ring marks the focused
column, and the menu-bar icon becomes a small map of the strip. New
windows open right of the focused one; clicking a window focuses its
column. Each display has its own strip, and workspaces stacked top to
bottom, as in niri; there is always an empty one at the bottom. Focus
left or right past the last column goes on to the nearest column of
the next display. Windows
on a workspace not shown wait in a corner of their display, and
switching to one with Command-Tab shows its workspace. Connecting or
disconnecting a display puts every window back and tiles again. Each
macOS Desktop keeps its layout: when you switch Desktop, the windows
left on the other one are set aside, not moved, and go back to their
columns when you return.
**Width for** the app in use, in the menu, sets the width its windows
open at, from Full Width to 1/4, or Default; it is remembered for that
app and resizes its open windows at once. Rules can also go in
`~/.config/makiniri/apps.conf`, one per line, as niri's
`default-column-width`: `com.apple.Safari full` or
`com.apple.Terminal 1/2`. A choice in the menu wins over the file.
Turning **Tiling** off, Option-Command-Q, **Quit Makiniri** and an
error all put every window back where it was; turning Tiling off with
Option held leaves every window where it is instead. If Makiniri
crashes or is force quit, the next start, or **Rescue Windows** (in the
menu while not tiling), puts the
windows it held back from its recovery journal, and brings back any
other window more than half off screen.
**Keyboard Shortcuts…**, in the menu or Option-Shift-Command-/, shows the
eight everyday keys over your
windows; press it again for every key. They also show for a few seconds
the first time you start tiling.
Everything set once is in **Settings…** (Command-Comma): how the view
scrolls, how the pointer and the focus follow each other, presentation
mode, Open at Login, whether each display has its own Spaces, and which
apps are in the layout. Presentation mode keeps app names off the screen
while you share it: the overview shows icons only. VoiceOver still
names every window's app. With Reduce Motion on (System Settings >
Accessibility > Display), windows go straight to their place instead
of gliding. While nothing is tiled, the menu-bar icon is the logo's
mark; while tiling, it maps your columns, the focused one filled.
**Show Report…**, in Settings > General, shows, for each running app,
whether Makiniri may read its windows (allowed, denied, unknown or
unavailable) and the raw answer macOS gave. **Report a Problem…** opens
a new GitHub issue with that report filled in: you read it and submit
it yourself, and Makiniri sends nothing. It names apps, never window
titles.

The same binary works from a terminal:

```sh
build/Makiniri.app/Contents/MacOS/Makiniri --list   # what it would tile; changes nothing
build/Makiniri.app/Contents/MacOS/Makiniri --tile   # tile; Control-C puts every window back
```

---

## The Makiniri ecosystem

Makiniri is part of the [Beonux](https://github.com/beonux) family. The layout
core is shared by the Mac app and by the program in `linux/`, which is the
window manager of the Beonux image. Everything lives in this repository until a
split is justified: the Rust crates, the Linux program, the Swift app, and the
fixture apps used to test it.

Start with the [Beonux website](https://beonux.com/) for a tour of the desktop, or read the [USB guide](https://github.com/beonux/beonux-core/blob/main/docs/LIVE-ISO.md) to try it on your computer.

| Component | Purpose | Use case |
| :--- | :--- | :--- |
| [beonux.github.io](https://github.com/beonux/beonux.github.io) | The website, beonux.com. | Discover |
| [beonux-wiki](https://github.com/beonux/beonux-wiki) | The handbook, from the first start to troubleshooting. | Discover |
| [beonux-typography](https://github.com/beonux/beonux-typography) | How Beonux uses type, as a website in English and French. | Discover |
| [beonux-core](https://github.com/beonux/beonux-core) | The system image, its installer and its image tests. | Install |
| [beonux-iso](https://github.com/beonux/beonux-iso) | The earlier builder of a live USB key. beonux-core replaces it. | Install |
| [beonux-calamares](https://github.com/beonux/beonux-calamares) | The earlier graphical installer. beonux-core replaces it. | Install |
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
| [beonux-video](https://github.com/beonux/beonux-video) | Videos. In preparation. | Apps |
| [beonux-music](https://github.com/beonux/beonux-music) | Music. In preparation. | Apps |
| [beonux-qr](https://github.com/beonux/beonux-qr) | QR codes, as a Rust library. | System |
| [beonux-passkey](https://github.com/beonux/beonux-passkey) | Passkeys kept on the computer. In preparation. | System |
| [beonux-decisions](https://github.com/beonux/beonux-decisions) | The rules for updates and for going back, with their proofs. | System |
| [beonux-upgrade](https://github.com/beonux/beonux-upgrade) | Updates: look for one, try it, keep it or go back. | Maintenance |
| [beonux-recovery](https://github.com/beonux/beonux-recovery) | Tools that repair a computer that does not start. | Maintenance |
| [beonux-press](https://github.com/beonux/beonux-press) | Pictures, artwork and facts for reviewers. | Project |
| [beonux-i18n](https://github.com/beonux/beonux-i18n) | The words of every translation, their style rules and one check. | Project |
| [.github](https://github.com/beonux/.github) | The page of the organisation and the rules of the community. | Project |

---

## Capabilities at a glance

| Area | Capability | Status |
| :--- | :--- | :--- |
| Observation | per-app capability report with raw AX errors | 0.0.1 |
| Safety | Stop Tiling puts every window back; no private calls | 0.0.1 |
| Layout | niri's scrolling strip, stacked columns, workspaces, every display | 0.0.1 |
| Recovery | restore on stop, quit, Control-C and error; Rescue Windows after a crash | 0.0.1 |
| Recovery | a journal written before every move: windows go back after a crash or forced quit | 0.0.1 |
| Layout | named workspaces, display reconnect that keeps workspaces home | planned (plan section 7) |
| Recovery | Undo Layout (⌥⌘Z), release all (Option while turning Tiling off), the overview to find a window, and a chooser when recovery cannot tell two windows apart | 0.0.1 |

---

## Ecosystem comparison

No comparison is claimed yet. The plan measures Makiniri against OmniWM,
paneru, rift, AeroSpace, Nehir, Stay and Moom in five recorded workflows
(plan P1.18); until those run, there is nothing honest to show.

| Project | Scrolling strip | SIP on | Third-party runtime code |
| :--- | :---: | :---: | :---: |
| **Makiniri** | alpha | yes | none |

What it has of niri's commands, one by one, is in [`docs/PARITY.md`](docs/PARITY.md).

---

## Benchmarks

The layout model is measured; how fast macOS applies a frame is not yet
(the interaction latency study, plan P0.2).

| Scenario | Result | Environment |
| :--- | ---: | :--- |
| `makiniri-strip` command and reply, 200 windows, p95 | 2.1 µs (gate: 12 µs) | MacBook Pro (M1 Pro), `make bench`, 2026-12-29 |

See [`docs/BENCHMARKS.md`](docs/BENCHMARKS.md) for methodology and full results.

---

## Features

- `MakiniriPlatform`: the capability model, the read-only observer, the
  private API inventory and the report.
- `Makiniri`: the app and its command line; `MakiniriHost` holds its menu.
- `makiniri-layout`: the strip model in Rust, and `makiniri-strip`, its line
  protocol.
- `Tiling`: tiling real windows (the app's Start Tiling and `--tile`) and
  `makiniri-strip-preview` (fixtures only), both driven by `makiniri-strip`.
- `FixtureKit`: the fixture apps' window, state and control socket.

---

## Configuration

`~/.config/makiniri/config.kdl` is written in niri's own format (KDL):
gaps, centring, width presets, focus-follows-mouse, named workspaces,
window rules, binds and hot corners. Makiniri reads it again as it
changes, and keeps the last good file when a save has an error, which the
menu then shows. A niri `config.kdl` can be copied there as it is: what
macOS cannot do (outputs, input devices, spawn) is ignored with its
reason, never an error. To see what a file would do before using it:

```sh
Makiniri --check-config ~/.config/niri/config.kdl
```

prints every node with its line, `applied` or `ignored` and why, and
changes nothing. [docs/CONFIG.md](docs/CONFIG.md) lists what is read.
`Makiniri --tile` also takes `--exclude BUNDLE-ID` and `--pid PID`.

---

## Examples

- `make baseline`: record the signed app's capability report, launched
  as itself, into `docs/research/baseline/`.
- `build/Makiniri.app/Contents/MacOS/Makiniri --tile --exclude com.apple.finder`:
  tile everything but Finder.
- `build/Makiniri.app/Contents/MacOS/Makiniri --rescue`: bring back windows
  left off screen.
- `build/makiniri-fixture-driver move A 300 200`: move fixture A's window.

---

## When not to use Makiniri

- If you need workspaces kept when a display comes or goes: Makiniri
  forgets them and starts again on the displays there are. An app that
  hangs can delay it by up to a quarter of a second each time it looks.
- If you need native Spaces control, sticky windows across Spaces or
  window animation by the window server: those need SIP off, and
  Makiniri keeps SIP on.
- On Intel Macs or macOS before 26.

---

## Development

```bash
make check      # every gate CI runs
make source     # source checks only, no build
make bundle     # signed app bundles in build/
```

`make check` runs `cargo xtask ci`: rustfmt, clippy at zero warnings,
Rust tests, the observation-only and dependency checks, the Swift build
and tests with and without private symbols, SwiftLint, reuse and typos.
See [`DEVELOPMENT.md`](DEVELOPMENT.md).

---

## Security

Makiniri runs no third-party code, calls no private symbol, makes no
network request and never reads window titles. The host cannot change
another app's windows in 0.0.1, which the gate enforces.

Report vulnerabilities according to [`SECURITY.md`](SECURITY.md).

---

## Documentation

- [Implementation plan](docs/IMPLEMENTATION-PLAN.md)
- [Architecture](docs/ARCHITECTURE.md) and [ADRs](docs/adr/)
- [Config file](docs/CONFIG.md) and [`Makiniri msg`](docs/IPC.md)
- [Policies and supported platforms](docs/POLICIES.md)
- [Developer guide](DEVELOPMENT.md)
- [Provenance](docs/legal/PROVENANCE.md)

---

## Stability guarantees

Nothing is stable before 0.1.0: the menu, the report format and every
interface may change between internal builds. The bundle identifiers are
fixed from 0.0.1 so permission grants survive upgrades
([ADR 0001](docs/adr/0001-bundle-identity.md)). The Rust floor (1.85)
rises only for a feature the code uses, recorded in the CHANGELOG.

---

## License

Makiniri is licensed under the GNU General Public License, version 3 or
(at your option) any later version. See [`LICENSE`](LICENSE).
Makiniri is an independent project, not affiliated with niri.

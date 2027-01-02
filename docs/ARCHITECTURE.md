<!-- SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Architecture

This describes what exists in 0.0.1. The target design is in
`docs/IMPLEMENTATION-PLAN.md` sections 3 and 7 (the reducer and the
core crates arrive later; D17 brought the alpha tiler into 0.0.1, and
D27 keeps the line protocol to `makiniri-strip` as the bridge, with no
C ABI).

## Processes

- **Makiniri.app** (`app/Sources/MakiniriHost`): a menu-bar agent with no
  Dock icon. Its menu starts and stops tiling, rescues windows and shows
  the capability report. `makiniri-strip` runs beside it in
  `Contents/MacOS`. `Makiniri --report` prints the report and exits,
  moving nothing; `--tile`, `--list` and `--rescue` run tiling from a
  terminal.
- **Fixture apps** (`MakiniriFixtureA` to `MakiniriFixtureD`): ordinary windowed
  apps that hold no user data. Each listens on a Unix socket in the
  user's private temporary folder, mode 0600, for one-line commands:
  `ping`, `pid`, `generation`, `redraw`, `frame`, `quit`, and
  `stall <ms>`, which replies and then blocks the app's main thread as a
  hung app does, so AX calls to it time out (at most 10 s).
- **makiniri-fixture-driver**: a command-line tool that asks a fixture for
  its pid over that socket and moves the fixture's window through AX. It
  cannot address any other app.
- **makiniri-strip** (`crates/makiniri-layout`): the layout model. It reads one
  command per line on stdin (`viewport X Y W H GAP`, `open ID`,
  `close ID`, `focus ID`, `focus-left`, `focus-right`, `move-left`,
  `move-right`, `cycle-width`, `toggle-full-width`) and answers with every window's frame,
  the focus and `end`. It never touches a window (plan D2). Each line
  is read into a typed input first (`input.rs`), then handed to
  `Session::step`, the one place the model's state changes (plan
  P1.4), so a line that cannot be read changes nothing.
  `displays KEY X Y W H GAP ...` gives every display at once, each by
  the system's number for it: a display kept keeps its workspaces, one
  gone lends them to the first display until it returns, and every
  window is planned again at a new revision, so a frame read back from
  before the change is never judged (plan P1.16, F19).
- **Tiling** (`app/Sources/Tiling`), run by Makiniri.app's Start Tiling
  or `Makiniri --tile` (plan D17). Twice
  a second it lists the standard, movable, resizable windows of the
  regular apps (or of `--pid`), tells `makiniri-strip` which opened, closed
  or took focus, and writes the frames it returns. A window already on
  screen glides there: its size is set once, then its position eases
  out over 0.16 s in ten steps; a step slower than 50 ms ends the glide
  at once, so a slow app never holds the strip. Global shortcuts
  (Carbon hot keys, no event tap) send the strip commands, and a global
  scroll monitor (no event tap, nothing consumed) turns a sideways swipe
  with Option-Command held into focus moves. A click-through window of
  Makiniri's own draws the focus ring; the menu-bar icon is redrawn
  from each layout. The key guide (a non-activating, click-through
  panel, and the welcome window) is written from the registered
  chords, so it cannot drift from them. `--list` only reads; `--rescue` moves back windows
  more than half off screen.
- **makiniri-strip-preview**: the same strip over the fixture apps only.
- **makiniri** (`linux/`): the window manager for Linux, one process with
  one thread. It holds the screens, the devices and the Wayland socket,
  starts the programs that the settings name, and speaks with the shell
  over a socket of its own (`linux/src/shell.rs`, [IPC.md](IPC.md)). Its
  loop waits for an event, answers it, and draws once if something changed
  (`Wm::settle`). `makiniri msg` and `makiniri validate` are the same
  program, run once from a terminal.
- **The shell** is not part of this repository. It draws the bar, the
  questions and the lock screen as an ordinary Wayland program. The window
  manager counts its answers only after a press of the person.

## Data

- `AppCapability`: pid, app name, bundle id, access (allowed, denied,
  unknown, unavailable), window count and the raw `AXError`. Built fresh
  on each survey; nothing is stored. No window title is read.
- `SurfaceState`: the state of each private symbol, found by lookup and
  never called. `compiledOut` in the build without private symbols.
- `FixtureState`: a fixture's name and redraw generation.
- `Tiler`: model ID to window (its `AXUIElement`, matched with
  `CFEqual`, and the frame it had when first seen), plus the last frame
  written to each, while tiling. Nothing is written to
  disk; `--rescue` needs no record.

## Movement on Linux

`crates/makiniri-desk` decides where each window is drawn at a given
millisecond, and `linux/` draws it there. The place itself changes at once:
a click and the keyboard never wait for a picture.

- **One curve** (`motion.rs`): the speed grows for 0.236 of the time, stays
  the same for 0.382 and falls for 0.382, along `3a² - 2a³`. A window takes
  236 milliseconds, a whole view 382; the ratio is 1.618.
- **Changes on the way**: each new goal adds a step of its own to those that
  still run. Each step begins and ends at rest, so place and speed go on
  without a jump. No older step is behind a newer one, so the window is
  always between the goals it had:
  [a proof in Lean](../crates/makiniri-desk/proofs/TerminalProofs/Between.lean)
  shows it for any number of them.
- **The pop** (`pop.rs`): a window that comes grows from 0.8 to 1 along a
  golden-ratio damped spring (damping `0.618`) in 618 milliseconds,
  rising smoothly to at most 1.7 % past its size with a whisper-light
  rebound into rest, and fades to solid over the first 0.236 of the time.
  One that slides in starts when 22 % of it has room. Its ring, its
  shadow and its handle go with it.
- **The beat** (`Wm::picture_time`): what moves takes its time from the
  screen's own report of its last picture, not from the moment at which we
  come to draw.
- **Cost**: a pair of numbers for each change of a window's goal, for as
  long as it lasts. A desk at rest draws nothing.
- **Measured** (`times.rs`): with `MAKINIRI_TIMES=1` in its environment,
  `makiniri` writes one line after each movement: how many pictures there
  were, how many came more than half a picture late, the longest wait
  between two, and the longest work of the processor for one round. The
  work of the graphics chip is not in it; a chip that is too slow shows as
  late pictures.

## Boundaries

- `MakiniriPlatform`, `MakiniriHost` and `Makiniri` contain no call that
  changes another app; they move windows only through `Tiling`.
  `cargo xtask source` refuses one.
- Every AX read sets a 0.25 s messaging timeout on the element it uses.
- `Tiling` writes position and size only to windows it has recorded,
  raises the focused one, and restores every recorded frame when it
  ends. A window is tiled when first seen with its centre on the main
  display, and stays tiled wherever the strip scrolls it.
- Accessibility access is requested only after the person chooses
  Start Tiling or Capability Report.

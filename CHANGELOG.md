<!-- SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Changelog

All notable changes are recorded here, in the form of
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Versions follow
`~/Code/AGENTS.md` section 3.

## [0.0.1] - Unreleased

### Highlights

* **A strip instead of a pile**: a new window opens beside the one in use, and the others keep their size and place.
* **Your screen stays yours**: on Beonux, the window that asks for a password is missing on a screen that you share.
* **For Linux and the Mac**: recipes for Arch, Fedora, Debian and Ubuntu. An app for macOS with the same layout is tested and not released yet.

### Windows, on both systems

- Windows stand in a strip on each screen, with workspaces above and below. They can be stacked, shown as tabs, made to float, and moved and sized with the mouse or the fingers.
- The window in use is never behind a floating one, and the view of all windows shows each of them once.
- A window made narrower step by step stops at 377 points, the width of a phone, so that its text can still be read.
- The settings are a file, read again when it changes. A mistake in it keeps nobody out, and it is named line by line.
- Windows can be listed and moved from a terminal and from scripts. The Linux one is called `makiniri msg`, the one of the Mac `Makiniri msg`.

### Linux

- The ground of a screen can have a colour of its own, `background-color`, so that it is not black until the wallpaper is there. The arrow comes with the first panel or window.
- A rule for some windows can say how wide they open, and that they do not float. A narrow one moves the row no further than it needs. The last rule that names a window wins, and a window follows its rule when its title changes: the window of a film leaves the row when the film begins.
- One row of windows runs through screens that stand side by side. A window that the edge cuts goes on at the next screen, and the row moves until the window you choose stands whole on one of them. `row-across-screens false` gives each screen its own row. We have tried this on virtual screens, and not yet on two real ones.
- Windows speed up softly, keep their speed and slow down softly, in step with the screen. A new window opens with a subtle golden-ratio spring settle (`618 ms`, damping `0.618`). Who changes their mind on the way sees no jump. Less motion leaves it out.
- The window in which an app asks for a file shows all of itself on a sharp screen. A strip at its left and its top was missing.
- Each window has a handle in the middle of its top edge. A click or a tap on it opens the pill: Width, Keep in view, Hide, Close. Pulling it moves the window. While the pill is open the window stands a little lower, so that its title and its buttons stay in sight. While you hold Super the window stays, and the pill stands above it.
- The pill that opens by itself on your very first window goes as soon as you type. It lay over the search field of System Settings until a click.
- A window can float, stay in view while the others scroll, fill the screen, or wait in the dock.
- All windows are seen at once with a key, a corner of the screen or four fingers. Another corner shows the desktop.
- A finger does all that a mouse does: three fingers go along the row and to the workspaces, four show all windows. The keyboard on the screen opens when a finger goes into a field for text, in the layout in use.
- Super with a letter works in apps as Control does: Super and C copies, also in a terminal. Numbers and brackets are known by their place, so they work on French and German keyboards. An accent and a letter write one sign in every app.
- What you type while the launcher opens goes to the launcher.
- A key, a click or a finger that lights dark screens does nothing else, and for half a second nothing that you press reaches an app: nobody could see yet what it would do. On the lock screen a password may begin in the dark.
- A locked screen stays locked when the program that locked it stops.
- A screen or one window can be shared or recorded. Windows that a rule names, such as the one for passwords, are missing there, and leave no shadow.
- Programs outside a sandbox can take pictures of a screen, unless `pictures-by` names the only ones that may.
- An agent, a program that works for a person, can ask to see the desktop, to click and to type. It is off until the settings say `agents "ask"`. The person is asked each time, and a yes counts only for a press that began a second after the question came. System Settings, the shell and private windows stay closed to it, and each terminal needs a yes of its own. Any key or touch pauses it, and Super+Alt+Escape ends it.
- A person can read later what agents did: when, in which apps, and how many pictures, clicks and texts.
- An agent can also ask to use a tool, for a guard that stands between them. After three noes within a minute, no other one is asked for a minute.
- Size, rate, scale, turn and place of each screen can be chosen. A screen that is unplugged returns to its place.
- The night light works, and a film that is seen keeps the screen on.
- What lies behind a bar or a menu is soft where its program asks for it.
- The pointer comes from the chosen theme, and goes away when a finger touches the screen.
- `make linux` and `sudo make install-linux` put Makiniri on a computer without Beonux, and `sudo make uninstall-linux` takes it away again. Your own settings are read from `~/.config/makiniri/config.kdl`, and from niri's place when that file is not there.
- `makiniri validate` names each line that does nothing, and there is a manual page.
- Missing: input methods such as those for Chinese and Japanese, X11 programs, and more than one graphics card.

### Mac

- The app for macOS is tested and not released yet. [Its guide](docs/MAC.md) says what it does.

### How it is made

- The layout is one set of crates in Rust. No crate has unsafe code, except three files of the Linux part that start the graphics card.
- `makiniri-rules` and `makiniri-ipc` build with `#![no_std]` (with `alloc` for IPC) on embedded ARM targets (`thumbv7em-none-eabihf`, with zero undefined symbols in `makiniri-rules`), and `makiniri-desk` compiles for WebAssembly, Linux, and macOS.
- Single-window columns store their window inline without a heap allocation, `makiniri-ipc` serializes `WindowsChanged` into a single reusable buffer with chunked UTF-8 escaping and 64 KB floor capacity hysteresis, frosted glass blur uses a 13-tap precomputed bilinear shader with empty-damage gating, frame rendering and macOS strip reading avoid per-frame allocations, and release builds use thin LTO with stripped symbols.
- Every tracked source file passes the complexity limits with zero baseline exceptions, alongside 100% coverage in the shared crates.
- Lean and Anneal prove, for the rules and the compiled Rust code, that no window is lost on the way, that a window on its way never goes past the goals it had, and that an agent has nothing of a terminal without a yes to this very window.
- Tests measure speed (including `linux/tests/speed.py` from key to picture, plan P1.21), memory (`scripts/profile-rss.sh` for hardware GLES `RssAnon`/`PSS` breakdown), and movement, and CI gates both x86_64 and ARM64 Linux.
- The third-party packages of the Linux part are listed, and the gate fails when one is added.
- [What differs from niri](docs/COMPARISON.md) has a page of its own.

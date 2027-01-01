<!-- SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Makiniri on the Mac

The Mac app has the layout of Beonux. This page says how to install it, use
it and set it up.

## Install

You need a Mac with Apple silicon, the full Xcode 27.3 and Rust 1.85 or
later. The command line tools alone are not enough, because they cannot
make the app's icon. Build the app from source:

```sh
git clone https://github.com/beonux/beonux-makiniri && cd beonux-makiniri
SIGN=- make bundle   # builds build/Makiniri.app, signed for your Mac alone
SIGN=- make install  # bundles, then copies Makiniri.app into ~/Applications
```

`make install` needs no administrator rights; set `PREFIX=/Applications`
to install for every account. Quit Makiniri first: nothing is replaced
while it runs. `make uninstall` removes the app, its state folder, its
settings and its Accessibility grant. It stops, changing nothing, while
a recovery journal holds windows not yet put back: choose Rescue Windows
first.

Without `SIGN=-`, `scripts/bundle.sh` signs with the maintainer's Developer
ID, which nobody else has, and stops. The first public release will be
0.0.1, with a signed installer (plan D23). An earlier 0.0.1 pre-release of
2026-12-18 was source only and is withdrawn.

## Use it

Makiniri puts the standard windows on your main display in niri's
scrolling strip: one column per window, side by side, scrolling to keep
the focused one in view.

```sh
SIGN=- make bundle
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
changes nothing. [CONFIG.md](CONFIG.md) lists what is read.
`Makiniri --tile` also takes `--exclude BUNDLE-ID` and `--pid PID`.

## Limits

- If you need workspaces kept when a display comes or goes: Makiniri
  forgets them and starts again on the displays there are. An app that
  hangs can delay it by up to a quarter of a second each time it looks.
- If you need native Spaces control, sticky windows across Spaces or
  window animation by the window server: those need SIP off, and
  Makiniri keeps SIP on.
- On Intel Macs or macOS before 26.

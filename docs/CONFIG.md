<!-- SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Config file

Everyday options are set in **Settings > Layout**: scrolling, a new
window's width, the gaps, animations, focus and the overview's hot
corner. The file is optional, for those who keep a niri config:

Makiniri reads `~/.config/makiniri/config.kdl` (or `config.kdl` in the
folder `MAKINIRI_CONFIG` names), written in niri's own format, and reads
it again within a second of a save. On Linux it reads
`~/.config/niri/config.kdl` when there is no file of its own, and the
settings of Beonux when there is neither. A file with an error changes
nothing: the last good one stands, and the menu shows the error and its
line. A setting the file does not name keeps the choice made in
Settings.

```kdl
layout {
    gaps 12
    center-focused-column "on-overflow"   // never, always, on-overflow
    always-center-single-column
    preset-column-widths {
        proportion 0.33333
        proportion 0.5
        proportion 0.66667
    }
    default-column-width { proportion 0.5; }
}

input {
    focus-follows-mouse
    warp-mouse-to-focus
}

window-rule {
    match app-id="com.apple.Safari"        // a bundle ID
    default-column-width { proportion 0.66667; }
}
```

## Keys

```kdl
binds {
    Mod+H { focus-column-left; }
    Mod+L { focus-column-right; }
    Mod+Ctrl+M { focus-workspace "mail"; }
}
```

niri's `binds` add global shortcuts beside Makiniri's own. `Mod` is
Option-Command; `Ctrl`, `Alt`, `Shift` and `Super` (Command) work too.
The key is a letter, a digit, an arrow, F1 to F12 or a named key such
as `Page_Up`. Each action is niri's name for it, as the report shows.
A bind on one of Makiniri's own chords is left out, so that chord keeps
its meaning, and binds hold only while tiling runs, as Makiniri's keys
do. `spawn` and `close-window` are refused: Makiniri runs no programs
and closes no windows.

## Hot corners

```kdl
gestures {
    hot-corners {
        top-right
    }
}
```

As in niri, the pointer reaching a display's top-left corner opens the
overview. `hot-corners` names other corners (`top-left`, `top-right`,
`bottom-left`, `bottom-right`), or `off` turns them off. Only the corner
point itself counts, so the Apple menu beside the top-left corner is
still the menu's, and the overview opens once until the pointer leaves.

On Linux a corner can say what it does, and does it after the pointer
rested there for 144 ms: `"windows"` (the overview, as without a word),
`"app"` (only the windows of the app in use) or `"desktop"` (the windows
move aside). A corner that is not named does nothing. The keys can do the
same with `toggle-overview`, `show-app-windows` and `show-desktop`.

Four fingers on a touchpad or on the screen go up to all windows and down
to the desktop, one step for each stretch of the way.

Without a settings file these keys hold on Linux: Super+Return opens a
terminal, Super+Q closes the window, Super+M puts it away, Super+Tab shows
all windows, Super+Alt with an arrow goes to the next window, and
Ctrl+Alt+Delete leaves. The whole list is `linux/src/default.kdl`.

```kdl
gestures {
    hot-corners {
        bottom-left "windows"
        bottom-right "app"
        top-right "desktop"
    }
}
```

## Window rules

```kdl
window-rule {
    match app-id="com.apple.mail"
    open-on-workspace "mail"
    open-maximized true
}
window-rule {
    match app-id="com.apple.calculator"
    open-floating true
}
```

A rule matches one app by its bundle ID (a niri `app-id` regex that is
a plain ID, such as `^com\.apple\.mail$`, counts too; titles are not
matched). `open-maximized` opens the app's new windows at full width,
`open-on-workspace` on that named workspace (which then shows, as the
window is focused), and `open-floating` keeps the app's windows out of
the strip, as the menu's Always Float does. A rule naming a workspace
the file does not name is left out. Rules take effect for windows that
open from then on; an app made to float leaves the strip at once.

## Named workspaces

```kdl
workspace "mail"
workspace "code"
```

As in niri, each `workspace` line names a workspace at the top of the
first display, in order, and a named workspace stays even while empty.
`Makiniri msg action workspace mail` shows it from any display,
`move-to-workspace mail` sends the focused column there, and a number
still counts from the top of the focused display. The menu bar says
"mail (1 of 3)", and `Makiniri msg workspaces` gives the name after the
place. Up to nine names, none a number.

## Bringing a niri config

A niri `config.kdl` can be copied to `~/.config/makiniri/config.kdl` as
it is. Each setting Makiniri has is applied; everything else is reported
and left, so nothing in the file stops it from loading. Check it first:

## Checking a file, or a niri config

```sh
Makiniri --check-config                          # your config
Makiniri --check-config ~/.config/niri/config.kdl
```

(on Linux `makiniri validate -c FILE`) prints each node with its line, `applied` or `ignored` and why (for
example, `ignored output: macOS sets each display's mode and scale`),
and changes nothing. Window rules match by bundle ID: niri's
`app-id` regular expression is taken when it names one app exactly
(`^com\.apple\.Safari$`), and window titles are never matched.

## What is read

| Section | Settings |
| :--- | :--- |
| `layout` | `gaps`, `center-focused-column`, `always-center-single-column`, `preset-column-widths` (proportions), `preset-window-heights` (proportions), `default-column-width` (a proportion), `default-column-display` (`"normal"` or `"tabbed"`) |
| `layout` (Linux) | `row-across-screens`: one row of windows runs through screens that stand side by side, so that a window which the edge cuts goes on at the next screen. It is on without this line; `row-across-screens false` gives each screen a row of its own |
| `layout` (Linux) | `background-color "#2f3454"`: the colour under everything, seen until the wallpaper is there. It is black without this line |
| `input` | `focus-follows-mouse`, `warp-mouse-to-focus`, `workspace-auto-back-and-forth` |
| `window-rule` | `match app-id=…`, `default-column-width`, `open-floating`, `open-maximized`, `open-on-workspace` |
| `window-rule`, `layer-rule` (Linux) | `match app-id=…` or `match namespace=…` with one plain name each, `match app-id=… title=…` for one window of an app, and `block-out-from "screencast"`: left out of a shared screen, or `"screen-capture"`: left out of pictures too. With `open-floating true` the window floats from the start, at the size it chooses, and follows another one that it chooses later. The last rule that names a window wins, so a second one with `open-floating false` can take one title out of the first. A rule counts again when the title changes: a window leaves the row, or comes back into it. `default-column-width { fixed 377; }` or `{ proportion 0.25; }` says how wide the window opens in the row |
| `workspace` | a name |
| `agents` (Linux) | `"ask"`: a program that works for you may ask to see the desktop, or to click and type there too, and you answer each time. Without this line it is refused |
| `first-pill` (Linux) | the first window that a person opens shows its pill by itself, once, so that they see what can be done with a window. A file named `pill-shown` in `~/.local/state/beonux` says that it was. Windows that float do not count |
| `pictures-by` (Linux) | the files of the programs that may take pictures of the screen without a question, such as `"/usr/bin/grim"`. One that a program outside the list has started may not. Only they may draw a surface whose name begins with `beonux:`, such as the pill, where a click counts as the word of a person. The same holds for the picture of one window over the socket (`ScreenshotWindow`). It counts from the moment a program starts, and over the socket at each request. Without this line each program outside a sandbox may; other programs ask through the portal. It is no wall against a program that lets systemd start a named one |
| `binds` | `Mod`, `Ctrl`, `Alt`, `Shift`, `Super` and a key; `Mod` is Option-Command |
| `gestures` | `hot-corners`: `off`, or `top-left`, `top-right`, `bottom-left`, `bottom-right` |
| `animations` | `off`, or on the Mac also `slowdown` (0.1 to 10); Makiniri has one movement, so niri's settings for each animation are reported and left |

The reader is Makiniri's own (`crates/makiniri-layout/src/kdl.rs`),
fuzzed by `fuzz/fuzz_targets/config_kdl.rs`; a file over 1 MiB or nested
more than 32 blocks deep is refused.

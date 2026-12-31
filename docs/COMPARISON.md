<!-- SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# What differs from niri

Makiniri follows [niri](https://github.com/niri-wm/niri): its row of windows, its settings file and its messages. It is written anew and holds none of niri's code. niri is older, more people use it, and it does more. This page says where the two differ, so that you can choose. It was read against niri's own description at v26.12, on 31 December 2026. No speed is compared, because none was measured.

## Take niri when

- You need programs that only speak X11. niri starts xwayland-satellite for them, and Makiniri runs none.
- You want your own animations and shaders, gradient borders, or tabs drawn as you like. Makiniri has one motion and one look.
- You want pictures of the screen built in. Makiniri leaves them to a program such as `grim`.
- You want a window manager that many people use every day on many systems. Makiniri was made for Beonux and tested there.

## Take Makiniri when

- You use Beonux: it is part of it.
- You want one row of windows to go on from one screen to the next. In niri each screen has a row of its own, and Makiniri can do that too.
- You use a Mac as well and want the same layout there.
- You want to put a window away, see only the windows of one app, or move everything aside to see the desktop.
- You want touch: four fingers on the screen do what they do on the touchpad.
- You let a program work for you, and want to be asked before it sees the screen or types. Makiniri asks each time, and pauses it when you touch the pointer or a key.

## The same in both

- A new window never makes another one smaller.
- The settings file, read again when you save it.
- The messages: `niri msg` and `makiniri msg` take the same requests, so bars and docks made for niri work.
- Windows left out of a screen that you share.
- Workspaces above and below each other, with an empty one at the end.

[Parity with niri](PARITY.md) goes through the commands of the layout one by one. `makiniri validate -c FILE` goes through your own settings file.

<!-- SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# ADR 0003: Smithay for the Linux window manager

- **Status:** Accepted
- **Date:** 2026-12-27
- **Decided by:** Sebastien Rousseau: "Yes only if it is absolutely
  necessary and the best".

## Context

The Beonux window manager (plan D35) has to speak Wayland to programs and
drive screens, graphics cards and input devices. The workspace standard
allows no new dependency without the owner's approval by name, and asks
what building it ourselves would cost.

## Is it necessary?

Packages counted on 2026-12-27 with `cargo generate-lockfile`, without our
own package, for Smithay at commit `907cdaa774f9`:

| Way | Packages in the lockfile |
| :--- | :--- |
| Smithay, with the features we use | 111 |
| No Smithay: only thin bindings to Wayland, DRM, GBM, EGL, libinput, udev, libseat and xkbcommon | 77 |

Without it we would still have most of the packages, and would write
ourselves the protocol state machines, the screen locking protocol, the
handling of buffers and of cards that come and go. The workspace standard
(section 11.3) keeps protocol stacks with a security history and operating
system interfaces as dependencies. Not strictly impossible to do without,
but not in reach for the first release, and less safe.

## Is it the best?

- `wlroots` is the other widely used base. It is written in C, and its
  Rust bindings (`swaywm/wlroots-rs`) are archived, last changed in 2020.
- Smithay is written in Rust, MIT licensed, and was last changed on
  2026-12-22. niri and COSMIC are built on it.
- `cargo deny` finds no advisory, no licence outside our list and no
  unknown source at the commit above. The commit niri 26.04 uses
  (`ff5fa7df`) does not pass: it brings `cgmath`, which is unmaintained
  (RUSTSEC-2026-0196) and has an unsound function (RUSTSEC-2026-0197).

No other Rust library for this was found in a short search; that is not
proof that there is none.

## Decision

Smithay is used, pinned to a full commit at or after `907cdaa774f9`, with
default features off and only the features in use turned on.

- It is confined to the Linux window manager, in its own workspace with
  its own lockfile and baseline. The Mac app, the layout core, the rules
  and the messages keep an empty dependency baseline (D13).
- That workspace needs Rust 1.88, Smithay's own minimum. The others stay
  at 1.85.
- `cargo audit` and `cargo deny` run on its lockfile in CI.
- Moving to another commit is a reviewed change that states which packages
  came and went.

## Not covered

Smithay's own code has not been audited by us, and our proofs do not reach
into it.

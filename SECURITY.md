<!-- SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Security Policy

On the Mac, Makiniri asks for Accessibility access, which lets it read
and move the windows of other apps. On Linux it is the window manager:
every key, every press and every picture of a window goes through it, and
it holds the screen while it is locked. A flaw in it can send input to
the wrong window, hide a window from its owner or expose what is on
screen. This policy covers the `Makiniri` app, the window manager for
Linux, the fixture apps and every script in this repository. What each
threat is and what stops it stands in
[docs/THREAT_MODEL.md](docs/THREAT_MODEL.md).

## Supported versions

There is no release yet. Each release is supported until the next one
ships.

## Reporting a vulnerability

Report security issues through GitHub's private vulnerability reporting
on the repository (Security, then "Report a vulnerability"). Do not open a
public issue.

You will get an answer within **14 days**. The advisory names you unless
you ask otherwise.

## What counts

- Input delivered to a window other than the one Makiniri shows as focused.
- A window Makiniri moved that cannot be found or brought back.
- Window titles, contents or screenshots leaving the machine, or stored
  where the plan says they are not (plan F33, P1.17).
- A way for another local process to make Makiniri act without the
  person's request (plan P1.9). On Linux: a lock that opens, or a question
  of the desktop that is answered, without the person.
- A signed artifact that does not match its published source.

## Posture

- The Mac app has no third-party runtime code; its Swift package uses
  only the macOS SDK. The window manager for Linux stands on Smithay and
  the packages in `linux/Cargo.lock`, each at a pinned version.
- No private symbol is called; every build has a public-API baseline.
- The Mac app looks for a new version of itself on GitHub when it starts
  and once a day, unless the person turns that off in its settings. It
  uses the network for nothing else. The
  window manager for Linux never uses the network.
- The Mac app is signed with a Developer ID and the hardened runtime.

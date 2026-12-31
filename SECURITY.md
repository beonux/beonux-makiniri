<!-- SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Security Policy

Makiniri asks for Accessibility access, which lets it read and, in later
releases, move the windows of other apps. A flaw in it can send input to
the wrong window, hide a window from its owner or expose what is on
screen. This policy covers the `Makiniri` app, the fixture apps and every
script in this repository.

## Supported versions

There is no release yet. Each release is supported until the next one
ships.

## Reporting a vulnerability

Report security issues through GitHub's private vulnerability reporting
on the repository (Security, then "Report a vulnerability"). Do not open a
public issue.

You will receive an acknowledgement within **72 hours**. A confirmed
vulnerability is fixed and released within **90 days**, or sooner when
the fix is straightforward; if that cannot be met you are told why and
given a revised date.

## What counts

- Input delivered to a window other than the one Makiniri shows as focused.
- A window Makiniri moved that cannot be found or brought back.
- Window titles, contents or screenshots leaving the machine, or stored
  where the plan says they are not (plan F33, P1.17).
- A way for another local process to make Makiniri act without the
  person's request (plan P1.9).
- A signed artifact that does not match its published source.

## Posture

- The Mac app has no third-party runtime code; its Swift package uses
  only the macOS SDK. The window manager for Linux stands on Smithay and
  the packages in `linux/Cargo.lock`, each at a pinned version.
- No private symbol is called; every build has a public-API baseline.
- No network access.
- Signed with a Developer ID and the hardened runtime.

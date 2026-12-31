<!-- SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Third-party notices

The Mac app contains no code of others. It links only Apple's macOS SDK
frameworks, which are part of the operating system. The Rust gate uses
only the Rust standard library.

The window manager for Linux contains Smithay (MIT) and the crates that
Smithay needs. `linux/Cargo.lock` names each with its version, and
`linux/deny.toml` the licences that they may have. Each package has
their texts in `share/licenses/makiniri/crates.txt`, which
`scripts/crate_licences.py` writes.

| Material | Licence | Where |
| :--- | :--- | :--- |
| Contributor Covenant 2.1 | CC-BY-4.0 | `CODE_OF_CONDUCT.md` |

Any third-party material added later is listed here and in
`docs/legal/PROVENANCE.md` in the same change.

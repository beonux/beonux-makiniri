<!-- SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Packaging Makiniri for Linux

For people who make a package for a distribution. Nothing is released yet; the addresses below are those that a release will have. [`pkg/`](../pkg/) has recipes for Arch Linux, Fedora, and Debian and Ubuntu. Before each release, CI builds the package on Ubuntu, Fedora and Arch Linux, installs it, asks the program for its version and takes it away. The Mac app has a page of its own, [MAC.md](MAC.md).

## What you take

A release has these files, and `SHA256SUMS` over all of them:

| File | What it is |
| :--- | :--- |
| `beonux-makiniri-VERSION.tar.gz` | The source, as Git has it at the tag, for Linux and the Mac |
| `beonux-makiniri-VERSION-crates.tar.gz` | Every crate that the program for Linux needs. Unpack it after the source, over it. Then nothing is fetched |
| `beonux-makiniri-VERSION-x86_64-linux.tar.gz`, `-aarch64-linux.tar.gz` | The built files, laid out as below |
| `beonux-makiniri-VERSION.spdx.json`, `beonux-makiniri-VERSION.cdx.json` | The list of parts of the program for Linux, with licences and checksums, as SPDX and as CycloneDX |
| `PKGBUILD` | The recipe for Arch, with the checksums of this release |
| `Makiniri-VERSION.zip`, `makiniri-VERSION.spdx.json` | The Mac app and its list of parts |

[VERIFYING.md](VERIFYING.md) says how to check the tag, the checksums and who built the files.

## Licence

`GPL-3.0-or-later`, in `LICENSE`. The program contains [Smithay](https://github.com/Smithay/smithay) and the crates that it needs, under MIT, Apache-2.0, ISC, Zlib and Unicode-3.0. Those licences ask that their text goes along with the program, so the recipes write it into the package:

```sh
python3 -I scripts/crate_licences.py --manifest-path linux/Cargo.toml > crates.txt
```

[`linux/deny.toml`](../linux/deny.toml) holds the list of licences that a crate may have, and CI fails on any other.

## What it needs

| To build | To run |
| :--- | :--- |
| Rust 1.88 or later, make, pkg-config, Python 3 | A graphics driver that offers GBM, such as those of Mesa |
| EGL, GBM and GLES, with their headers | EGL and GLES, which the program loads when it starts |
| libinput, libseat, libudev, wayland-server and xkbcommon, with their headers | The same libraries, and systemd with logind |
| | The compose tables of libX11, for letters with an accent |

- `xdg-desktop-portal-gtk` lets a person choose files in sandboxed programs, `xdg-desktop-portal-wlr` shares the screen, and `gnome-keyring` keeps passwords. `beonux-portals.conf` names all three.
- Super + Return opens the first terminal that it finds, from Beonux Terminal to xterm.
- Smithay comes from a fixed commit and not from crates.io ([ADR 0003](adr/0003-smithay.md)). The commit is in `linux/Cargo.lock`, and the archive of the crates has the code.
- Debian Stable has Rust 1.85, so its own compiler does not build this program. The oldest Rust goes up only when a release says so in the changelog.

## Build without a network

```sh
tar xf beonux-makiniri-0.0.1.tar.gz
tar xf beonux-makiniri-0.0.1-crates.tar.gz
cd beonux-makiniri-0.0.1
CARGO_NET_OFFLINE=true make linux
make install-linux PREFIX=/usr DESTDIR=/the/folder/of/your/package
```

Please keep `linux/Cargo.lock`. The build uses `--locked`, and only these versions are tested.

## Where the files go

| File | Why there |
| :--- | :--- |
| `/usr/bin/makiniri` | The window manager, and `makiniri msg` to speak to it |
| `/usr/bin/makiniri-session` | What the login screen starts. It runs the session as a service of the person |
| `/usr/lib/systemd/user/makiniri.service` | That service. It names the program with your `PREFIX` |
| `/usr/share/wayland-sessions/beonux.desktop` | The entry "Beonux" at the login screen |
| `/usr/share/xdg-desktop-portal/beonux-portals.conf` | Which portal answers in this session |
| `/usr/share/man/man1/makiniri.1` | The manual page |
| `/usr/share/bash-completion/completions/`, `/usr/share/fish/vendor_completions.d/`, `/usr/share/zsh/site-functions/` | What each shell offers on Tab |
| `/usr/share/licenses/makiniri/` | The licence, and those of the crates |

`python3 scripts/test_install_linux.py` checks that all of it goes away again.

The settings of a person are in `~/.config/makiniri/config.kdl`. When there are none, Makiniri reads those of niri, then the ones that an image of Beonux brings, and then its own.

`NIRI_NAME=1` adds a program called `niri` that starts Makiniri. It is for the image of Beonux, which has no niri. Please leave it out of a package: the name belongs to [niri](https://github.com/niri-wm/niri).

## Tests

- `cargo test --frozen --manifest-path linux/Cargo.toml` needs no screen and no graphics card, but the compose tables of libX11.
- `linux/tests/` starts the program on simulated screens. It needs root and two kernel modules, and is meant for our CI.

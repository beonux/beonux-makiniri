<!-- SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# What Makiniri takes from others, and why

`make source` compares the last two tables with the files of the repository: a new dependency without a reason fails, and so does a line about one that is gone. A new one also needs the owner's yes, by name.

## In the programs

The Mac app takes nothing: it uses the frameworks of macOS and the Rust standard library.

| Name | Version | Why |
| :--- | :--- | :--- |
| `smithay` | by commit | The Wayland protocols, the graphics card and the input devices of the window manager for Linux. Writing them again would mean years of work on code where a fault opens a hole ([ADR 0003](adr/0003-smithay.md)) |

`linux/Cargo.lock` lists the crates that Smithay brings, and `cargo deny` holds their sources and licences in CI. The program also links these libraries of the system: EGL, GBM, GLES, libinput, libseat, libudev, Wayland and xkbcommon.

## For tests

| Name | Version | Why |
| :--- | :--- | :--- |
| `cargo-anneal` | 0.2.0-alpha.19 | Proves parts of the Rust code itself |
| `leanprover/lean-action` | by commit | Checks the proofs about the rules |
| `rust-code-analysis-cli` | 0.0.25 | Measures how hard a function is to read |
| `libfuzzer-sys` | 0.4 | Runs the fuzz targets |
| `gcr.io/oss-fuzz-base/base-builder-rust` | by digest | Builds the fuzz targets for ClusterFuzzLite |
| `google/clusterfuzzlite` | by commit | Runs the fuzz targets on each pull request |
| `ubuntu` | 26.04, by digest | The development container, and a trial of the package |
| `fedora` | 44, by digest | A trial of the package, on GitHub only |
| `archlinux` | by digest | A trial of the package, on GitHub only |

SwiftLint, on the Mac that builds the app, holds the limits for Swift code. `ruff`, in `.github/ruff.txt` with its checksum, checks our Python.

## For CI and releases

| Name | Version | Why |
| :--- | :--- | :--- |
| `actions/checkout` | by commit | Fetches the source |
| `dtolnay/rust-toolchain` | by commit | Installs the Rust version that a job asks for |
| `Swatinem/rust-cache` | by commit | Keeps built crates between two runs |
| `taiki-e/install-action` | by commit | Installs cargo-deny as a finished program |
| `actions/upload-artifact` | by commit | Hands files from one job of a release to the next |
| `actions/download-artifact` | by commit | Takes them there |
| `actions/attest-build-provenance` | by commit | Signs who built the files of a release |
| `github/codeql-action` | by commit | Looks for weaknesses, and takes the reports of the other scanners |
| `ossf/scorecard-action` | by commit | Measures how this repository is kept |

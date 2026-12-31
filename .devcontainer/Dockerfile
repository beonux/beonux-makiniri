# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
FROM ubuntu:26.04@sha256:a8417def3fc37c2d8cf513fe69ef871d415a45a27847779fae461c5047710edd
RUN apt-get update -qq \
    && apt-get install -y --no-install-recommends \
        build-essential ca-certificates git libegl-dev libgbm-dev libgl1-mesa-dri libgles-dev \
        libinput-dev libseat-dev libudev-dev libwayland-dev libxkbcommon-dev make pkg-config python3 rustup
USER ubuntu
ENV PATH=/home/ubuntu/.cargo/bin:$PATH
RUN rustup toolchain install stable --profile minimal --component clippy,llvm-tools,rustfmt \
    && cargo install --locked rust-code-analysis-cli --version =0.0.25

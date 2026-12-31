#!/bin/sh
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
# Put the window manager for Linux on a computer, or take it away again.
#
#   scripts/install-linux.sh install      after `make linux`
#   scripts/install-linux.sh uninstall    removes these files and nothing else
#
# PREFIX is /usr unless you say otherwise, and DESTDIR goes before it, for those who make packages.
# The name `niri`, for programs that look for that one, comes only with NIRI_NAME=1: it would
# take the place of the real one.
set -eu
cd "$(dirname "$0")/.."
prefix=${PREFIX:-/usr}
target=${DESTDIR:-}$prefix

files="bin/makiniri bin/makiniri-session lib/systemd/user/makiniri.service
share/wayland-sessions/beonux.desktop share/xdg-desktop-portal/beonux-portals.conf
share/licenses/makiniri/LICENSE share/man/man1/makiniri.1
share/bash-completion/completions/makiniri share/fish/vendor_completions.d/makiniri.fish
share/zsh/site-functions/_makiniri"

put() { # MODE FILE PLACE: with the prefix where the file names our program
    sed "s|/usr/bin/makiniri|$prefix/bin/makiniri|" "$2" > "$changed"
    install -Dm"$1" "$changed" "$target/$3"
}

case ${1:-} in
install)
    changed=$(mktemp)
    trap 'rm -f "$changed"' EXIT
    install -Dm755 linux/target/release/makiniri "$target/bin/makiniri"
    put 755 linux/session/makiniri-session bin/makiniri-session
    put 644 linux/session/makiniri.service lib/systemd/user/makiniri.service
    put 644 linux/session/beonux.desktop share/wayland-sessions/beonux.desktop
    put 644 linux/session/beonux-portals.conf share/xdg-desktop-portal/beonux-portals.conf
    put 644 LICENSE share/licenses/makiniri/LICENSE
    put 644 linux/man/makiniri.1 share/man/man1/makiniri.1
    put 644 completions/makiniri.bash share/bash-completion/completions/makiniri
    put 644 completions/makiniri.fish share/fish/vendor_completions.d/makiniri.fish
    put 644 completions/_makiniri share/zsh/site-functions/_makiniri
    [ -z "${NIRI_NAME:-}" ] || put 755 linux/session/niri bin/niri
    ;;
uninstall)
    # `niri` goes only when it is ours, which starts makiniri.
    if grep -qs "^exec $prefix/bin/makiniri " "$target/bin/niri"; then files="$files bin/niri"; fi
    for file in $files; do
        rm -f "${target:?}/$file"
    done
    ;;
*)
    echo "install-linux.sh: say install or uninstall" >&2
    exit 2
    ;;
esac

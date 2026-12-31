# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
# Cargo strips the program, so there is nothing for a package of symbols.
%global debug_package %{nil}
%global archive beonux-makiniri-%{version}

Name:           makiniri
Version:        0.0.1
Release:        1%{?dist}
Summary:        Window manager that shows windows side by side in rows
License:        GPL-3.0-or-later AND MIT AND Apache-2.0 AND Apache-2.0 WITH LLVM-exception AND ISC AND Unicode-3.0 AND Zlib
URL:            https://github.com/beonux/beonux-makiniri
Source0:        %{url}/releases/download/v%{version}/%{archive}.tar.gz
Source1:        %{url}/releases/download/v%{version}/%{archive}-crates.tar.gz
ExclusiveArch:  x86_64 aarch64

BuildRequires:  cargo >= 1.88
BuildRequires:  libX11-common
BuildRequires:  gcc
BuildRequires:  make
BuildRequires:  python3
BuildRequires:  pkgconfig(egl)
BuildRequires:  pkgconfig(gbm)
BuildRequires:  pkgconfig(glesv2)
BuildRequires:  pkgconfig(libinput)
BuildRequires:  pkgconfig(libseat)
BuildRequires:  pkgconfig(libudev)
BuildRequires:  pkgconfig(wayland-server)
BuildRequires:  pkgconfig(xkbcommon)
# The program loads these when it runs, so rpm cannot see them. libX11-common has the tables of accents.
Requires:       libX11-common
Requires:       libglvnd-egl
Requires:       mesa-dri-drivers
Requires:       systemd
Recommends:     gnome-keyring
Recommends:     xdg-desktop-portal-gtk
Recommends:     xdg-desktop-portal-wlr

%description
Makiniri is the window manager of Beonux. It shows windows side by side in
rows, by keyboard, mouse and touch, on Wayland. The login screen offers it as
the session Beonux.

%prep
%setup -q -n %{archive}
# The crates come after the source, because both bring a .cargo/config.toml.
tar -C .. -xf %{SOURCE1}

%build
export CARGO_NET_OFFLINE=true RUSTFLAGS="--remap-path-prefix=$PWD=/usr/src/%{name}"
make linux

%check
export CARGO_NET_OFFLINE=true RUSTFLAGS="--remap-path-prefix=$PWD=/usr/src/%{name}"
cargo test --release --frozen --manifest-path linux/Cargo.toml

%install
export CARGO_NET_OFFLINE=true
make install-linux PREFIX=%{_prefix} DESTDIR=%{buildroot}
# Most crates ask that their licence goes along with the program.
python3 -I scripts/crate_licences.py --manifest-path linux/Cargo.toml > %{buildroot}%{_datadir}/licenses/%{name}/crates.txt

%files
%license %{_datadir}/licenses/%{name}
%{_bindir}/makiniri
%{_bindir}/makiniri-session
%{_prefix}/lib/systemd/user/makiniri.service
%{_datadir}/bash-completion/completions/makiniri
%{_datadir}/fish/vendor_completions.d/makiniri.fish
%{_datadir}/wayland-sessions/beonux.desktop
%{_datadir}/xdg-desktop-portal/beonux-portals.conf
%{_datadir}/zsh/site-functions/_makiniri
%{_mandir}/man1/makiniri.1*

%changelog
* Thu Dec 31 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com> - 0.0.1-1
- First package. It is not released yet.

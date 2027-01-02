# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Developer tasks. `make check` is the single gate: it runs
# `cargo xtask ci`, which is every check CI runs.

.PHONY: help quick check oldest shared coverage bench anneal lean pages source swift standards bundle baseline install uninstall linux install-linux uninstall-linux sbom soak perf demo clean complexity

# The built window manager, and the picture behind its windows.
DEMO_PROGRAM ?= linux/target/debug/makiniri
DEMO_WALLPAPER ?= ../beonux-wallpapers/wallpapers/bay-dark.png

help: ## List the tasks
	@grep -hE '^[a-z-]+:.*## ' $(MAKEFILE_LIST) | awk -F':.*## ' '{printf "  %-15s %s\n", $$1, $$2}'

quick: ## Fast pre-commit checks: format, names, links, form, versions, source rules
	cargo fmt --all --check
	python3 scripts/check_names.py
	python3 -I scripts/check_links.py
	python3 -I scripts/check_form.py
	python3 -I scripts/check_versions.py
	cargo xtask source

check: oldest ## Run every gate CI runs (Rust, sources, Swift, licences)
	cargo xtask ci

oldest: ## Every crate of the workspace compiles with the oldest Rust that we promise (1.85, from rustup)
	cargo +1.85 check --workspace --all-targets --locked --target-dir target/oldest

shared: ## Every gate that needs no Mac
	cargo xtask shared

coverage: ## Rust tests; every line of the shared crates must run
	cargo xtask coverage

bench: ## Time the layout; fails above the budget
	cargo xtask bench

anneal: ## What is proved about the Rust code itself (needs cargo-anneal 0.2.0-alpha.19)
	set -e; for unit in crates/makiniri-rules/proofs/anneal/*.json; do \
	  echo "$$unit"; cargo anneal verify --request "$$unit"; done

lean: ## What is proved about the rules that Anneal cannot read (needs Lean)
	@! grep -rnwE "sorry|admit|axiom|native_decide" crates/makiniri-desk/proofs --include="*.lean" --exclude-dir=.lake
	@PATH="$$HOME/.elan/bin:$$PATH" bash -c "cd crates/makiniri-desk/proofs && lake build"

pages: ## Links, form, versions and the list of names on the pages
	python3 -I scripts/check_links.py
	python3 -I scripts/check_form.py
	python3 -I scripts/check_versions.py
	python3 -I scripts/check_inventory.py

source: pages ## Source checks only: SPDX, em dash, observation-only, dependency baseline
	cargo xtask source
	python3 scripts/check_names.py
	python3 scripts/check_unsafe.py linux/src/card.rs linux/src/copy.rs linux/src/wm.rs

swift: ## Build, test and lint the Swift package, with and without private symbols
	cargo xtask swift

standards: ## Fail when a newer sebastienrousseau/standards release exists (network)
	cargo xtask standards

bundle: ## Build and sign Makiniri.app and the two fixture apps into build/
	scripts/bundle.sh

baseline: bundle ## Record the capability report of the signed app, launched as itself
	scripts/baseline.sh

sbom: ## Write the SPDX bill of materials for this commit to target/sbom/
	cargo xtask sbom

soak: ## Long run on fixture windows (SOAK=3600 seconds by default); takes the keyboard, so on an unused Mac
	MAKINIRI_SOAK_SECONDS=$(or $(SOAK),3600) swift test --package-path app --filter 'tilingStaysRightForAsLongAsTheSoakRuns|SoakCounts'

perf: bundle ## Real apps against .perf-budgets, on this Mac only (moves your windows and puts them back)
	cargo xtask perf

# The same word on both systems: the window manager on Linux, the app on a Mac.
ifeq ($(shell uname -s),Linux)
install: install-linux
uninstall: uninstall-linux
else
install: bundle ## Install Makiniri.app into ~/Applications (PREFIX=... for another folder); on Linux install-linux
	scripts/install.sh install

uninstall: ## Remove Makiniri.app, its state, settings and Accessibility grant; on Linux uninstall-linux
	scripts/install.sh uninstall
endif

linux: ## Build the window manager for Linux
	cargo build --release --locked --manifest-path linux/Cargo.toml

install-linux: ## Put it under /usr, after `make linux` (PREFIX=... and DESTDIR=... for another place)
	@DESTDIR="$(DESTDIR)" PREFIX="$(PREFIX)" sh scripts/install-linux.sh install

uninstall-linux: ## Remove what install-linux put there
	@DESTDIR="$(DESTDIR)" PREFIX="$(PREFIX)" sh scripts/install-linux.sh uninstall

demo: ## Film the demo of the README (a Linux test machine only)
	sudo python3 linux/demo/make.py $(DEMO_PROGRAM) $(DEMO_WALLPAPER) .github/demo.gif

clean: ## Remove build output
	cargo clean
	rm -rf app/.build build

# It needs rust-code-analysis-cli 0.0.25.
complexity: ## No function gets harder to read
	@python3 -I scripts/complexity_check.py

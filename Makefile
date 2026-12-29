# Every check of this repository is a target here, run in a pinned container.
# CI runs the same targets (.github/workflows/ci.yml). `make help` lists them.
#
#   make verify    everything CI checks
#   make <gate>    one of them: lint, test, coverage, wasm, deny, package,
#                  fuzzcheck, msrv
#   make mutants   the changed lines, rewritten one at a time (not in verify)
#   make fuzz      libFuzzer over the reads, the checks and the writer (not in verify)
#   make publish   what the Publish workflow runs; not for use by hand
#
# A gate prints one PASS or FAIL line and exits with its own code; the whole
# output is in .make-logs/, a failure's in .make-logs/last-error.log. V=1
# streams the output instead.

SHELL := /bin/sh
.DEFAULT_GOAL := help

# The Rust toolchain with cargo-llvm-cov, cargo-deny and the wasm target,
# built by kengos/shojiku (docker/toolchain.Dockerfile there): Rust 1.100.1.
RUST_IMAGE := ghcr.io/kengos/shojiku-toolchain@sha256:6754a1087de3187c463cfb95ed9ff8ae665d06228bd3f53ef5cc962018a9d55d

# Neither is in the image, and neither is part of `verify`.
CARGO_MUTANTS_VERSION := 27.1.0
CARGO_FUZZ_VERSION := 0.13.2

# The ref `make mutants` compares the working tree with.
MUTANTS_BASE ?= origin/main
FUZZ_SECS ?= 60
FUZZ_TARGET ?= definitions params check yaml

# Everything cargo downloads and installs stays in one volume.
CARGO_VOLUME ?= docdefs-cargo
DOCKER_RUN := docker run --rm -v "$(CURDIR):/repo" -w /repo \
	-v $(CARGO_VOLUME):/cargo-cache -e CARGO_HOME=/cargo-cache \
	-e CARGO_TERM_COLOR=never $(RUST_IMAGE) sh -euc
# The image has no C++ compiler, which libFuzzer's build needs.
INSTALL_GXX := command -v g++ >/dev/null 2>&1 || { apt-get update -qq; apt-get install -y -qq g++; }
GATE = MAKE="$(MAKE)" V="$(V)" sh scripts/gate.sh

.PHONY: help verify lint test coverage wasm deny package fuzzcheck msrv publish mutants fuzz format lock \
	_lint _test _coverage _wasm _deny _package _fuzzcheck _msrv _mutants _fuzz

help: ## List the targets
	@grep -hE '^[a-z]+:.*## ' $(MAKEFILE_LIST) | sed 's/:.*## /\t/' | expand -t 12

verify: lint coverage wasm deny package fuzzcheck msrv ## Every gate CI runs

lint: ## Line budget, rustfmt, clippy and rustdoc, warnings as errors
	@$(GATE) lint _lint
_lint:
	@sh scripts/check-line-budget.sh
	@$(DOCKER_RUN) 'cargo fmt --check; \
		cargo clippy --all-targets --locked -- -D warnings; \
		cargo clippy --all-targets --all-features --locked -- -D warnings; \
		RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --all-features --locked'

test: ## The tests, with and without the `schema` feature (F=<filter>)
	@$(GATE) test _test $(if $(F),'F=$(F)')
_test:
	@$(DOCKER_RUN) 'cargo test --locked $(F); cargo test --all-features --locked $(F)'

coverage: ## The tests at 100% line coverage, and the doctests
	@$(GATE) coverage _coverage
_coverage:
	@$(DOCKER_RUN) 'cargo test --locked; \
		cargo llvm-cov --all-features --locked --fail-under-lines 100 --show-missing-lines; \
		cargo test --doc --all-features --locked'

wasm: ## A build for wasm32-unknown-unknown
	@$(GATE) wasm _wasm
_wasm:
	@$(DOCKER_RUN) 'cargo build --lib --target wasm32-unknown-unknown --all-features --locked'

deny: ## Licenses, advisories, sources and duplicate versions of the dependencies
	@$(GATE) deny _deny
_deny:
	@$(DOCKER_RUN) 'cargo deny --all-features --locked check'

# --allow-dirty: the check is of the files as they are, committed or not.
package: ## The crate as crates.io would get it, built from its tarball
	@$(GATE) package _package
_package:
	@$(DOCKER_RUN) 'cargo package --list --locked --allow-dirty; \
		cargo publish --dry-run --locked --allow-dirty'

# The toolchain of the image, not the nightly one that `make fuzz` runs with, so
# only a change in this repository can break it.
# The parser must be the version the crate itself is tested with.
fuzzcheck: ## The fuzz targets compile, with the versions fuzz/Cargo.lock holds
	@$(GATE) fuzzcheck _fuzzcheck
_fuzzcheck:
	@for crate in serde-saphyr granit-parser; do \
		[ "$$(grep -A1 "^name = \"$$crate\"$$" Cargo.lock)" = "$$(grep -A1 "^name = \"$$crate\"$$" fuzz/Cargo.lock)" ] \
			|| { echo "fuzzcheck: Cargo.lock and fuzz/Cargo.lock hold different versions of $$crate; run make lock" >&2; exit 1; }; \
	done
	@$(DOCKER_RUN) '$(INSTALL_GXX); \
		cargo check --manifest-path fuzz/Cargo.toml --locked'

# The library alone: its tests are for the toolchain of the image.
msrv: ## The library compiles with the `rust-version` of Cargo.toml
	@$(GATE) msrv _msrv
_msrv:
	@$(DOCKER_RUN) 'rust=$$(sed -n "s/^rust-version = \"\(.*\)\"$$/\1/p" Cargo.toml); \
		CARGO_HOME=/usr/local/cargo rustup toolchain install "$$rust" --profile minimal; \
		cargo "+$$rust" check --lib --all-features --locked'

# --no-verify: cargo builds nothing, so no code of a dependency runs next to
# the token. The Publish workflow first runs `make package` on the same commit,
# in a job of its own with no token (.github/workflows/publish.yml).
publish: ## Upload the crate (only the Publish workflow runs this)
	@test -n "$$CARGO_REGISTRY_TOKEN" || { echo "publish: no CARGO_REGISTRY_TOKEN" >&2; exit 1; }
	@docker run --rm -v "$(CURDIR):/repo" -w /repo -e CARGO_REGISTRY_TOKEN \
		-e CARGO_TERM_COLOR=never $(RUST_IMAGE) cargo publish --locked --no-verify

# Each mutant is one rewrite of a changed line; one that no test detects is
# MISSED and fails the gate. It runs on a copy, so a stopped run leaves no
# mutant in the working tree. MUTANTS_BASE= (empty) mutates every line, and
# MUTANTS_RE=<regex> narrows a run to the mutants whose description matches.
mutants: ## cargo-mutants over the changes since MUTANTS_BASE (origin/main)
	@$(GATE) mutants _mutants 'MUTANTS_BASE=$(MUTANTS_BASE)' $(if $(MUTANTS_RE),'MUTANTS_RE=$(MUTANTS_RE)')
_mutants:
	@mkdir -p .make-logs
	@if [ -n "$(MUTANTS_BASE)" ]; then \
		new=$$(git ls-files -o --exclude-standard -- '*.rs'); \
		if [ -n "$$new" ]; then \
			echo "mutants: git does not track these, so the diff misses them; git add -N them:" >&2; \
			echo "$$new" >&2; exit 1; \
		fi; \
		base=$$(git merge-base "$(MUTANTS_BASE)" HEAD); \
		git diff --no-color --no-ext-diff --src-prefix=a/ --dst-prefix=b/ \
			"$$base" -- "*.rs" > .make-logs/mutants.diff; \
		[ -s .make-logs/mutants.diff ] || echo "mutants: no .rs change since $(MUTANTS_BASE)"; \
	fi
	@$(DOCKER_RUN) 'export PATH="$$PATH:$$CARGO_HOME/bin"; \
		[ "$$(cargo mutants --version 2>/dev/null)" = "cargo-mutants $(CARGO_MUTANTS_VERSION)" ] \
			|| cargo install cargo-mutants --version $(CARGO_MUTANTS_VERSION) --locked; \
		cargo mutants --all-features --output .make-logs \
			$(if $(MUTANTS_BASE),--in-diff .make-logs/mutants.diff) \
			$(if $(MUTANTS_RE),--re "$(MUTANTS_RE)") $(if $(JOBS),--jobs $(JOBS)) -- --locked'

# A crash lands in fuzz/artifacts/<target>/. Copy the input into
# fuzz/corpus/<target>/, which tests/fuzz_corpus replays in every test run.
# What libFuzzer finds goes to the volume, not into the repository.
fuzz: ## libFuzzer over each target (FUZZ_SECS=60 FUZZ_TARGET=<name>)
	@$(GATE) fuzz _fuzz 'FUZZ_TARGET=$(FUZZ_TARGET)' 'FUZZ_SECS=$(FUZZ_SECS)'
_fuzz:
	@$(DOCKER_RUN) 'export PATH="$$PATH:$$CARGO_HOME/bin"; \
		$(INSTALL_GXX); \
		CARGO_HOME=/usr/local/cargo rustup toolchain install nightly --profile minimal; \
		[ "$$(cargo fuzz --version 2>/dev/null)" = "cargo-fuzz $(CARGO_FUZZ_VERSION)" ] \
			|| cargo install cargo-fuzz --version $(CARGO_FUZZ_VERSION) --locked; \
		for target in $(FUZZ_TARGET); do \
			found=/cargo-cache/docdefs-corpus/$$target; mkdir -p "$$found"; \
			cargo +nightly fuzz run "$$target" "$$found" "fuzz/corpus/$$target" \
				-- -max_total_time=$(FUZZ_SECS); \
		done'

format: ## Apply rustfmt
	@$(DOCKER_RUN) 'cargo fmt'

lock: ## Bring both Cargo.lock in line with Cargo.toml (never a version under 7 days old)
	@$(DOCKER_RUN) 'cargo metadata --format-version 1 > /dev/null; \
		cp Cargo.lock fuzz/Cargo.lock; \
		cargo metadata --manifest-path fuzz/Cargo.toml --format-version 1 > /dev/null'

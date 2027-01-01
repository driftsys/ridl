# RIDL — task runner.
#
# Recipe set follows the driftsys house style (git-std, prim). The repo
# holds the specifications, ADRs, roadmap, and the Cargo workspace
# (docs/ROADMAP.md, epic E0). `check` gates the docs, `compile` and
# `test` cover the Rust workspace, and `build` runs the whole gate. The
# mdBook docs are served with `just book`, gated by `just book-check`, and
# rendered for publishing by `just book-build`.
#
# This file is the single definition of every gate command. CI
# (.github/workflows/ci.yml) installs the tools a runner needs and then invokes
# these recipes; it does not restate their commands. ADR-0009 records why:
# every time the two sides held their own copy of a command, the copies drifted
# and a locally clean tree failed CI. `gate-parity` guards the remaining half of
# that — that CI still invokes every recipe `build` depends on.

set shell := ["bash", "-euo", "pipefail", "-c"]

# List recipes (default — hidden from the listing itself).
[private]
default:
    @just --list

# Reformat the connective tissue (Markdown/JSON/YAML/TOML) in place with prim.
fmt:
    prim .

# Lint gate — no writes: prim fmt --check (formatting) + prim lint (content,
# floor tier — the 12 always-on defect rules). See the driftsys/prim
# repository's own decision record 0012 (its "AD-" prefix, not this
# repository's unrelated ADR-0012) for the floor/strict split.
check:
    prim fmt --check .
    prim lint .

# Check that the rustc about to run is the version rust-toolchain.toml pins.
#
# It compares versions, and only versions. It does not detect an override as
# such: `RUSTUP_TOOLCHAIN=stable` passes whenever `stable` is the pinned
# release, which is the right answer — what the gate measures against is the
# compiler version, not which alias selected it. What it does catch is every
# way the version can end up wrong: no rustup at all, in which case this file is
# read by nobody and ignored without a word; a `RUSTUP_TOOLCHAIN` or a
# `rustup override set` naming a different release; or a pin nobody installed.
# Any of those leaves `cargo fmt --all --check` measuring a rustfmt other than
# the one CI applies, and reporting green against it.
toolchain-check:
    #!/usr/bin/env bash
    set -euo pipefail
    if [ ! -f rust-toolchain.toml ]; then
        echo "toolchain-check: rust-toolchain.toml is missing — the pin is the gate." >&2
        exit 1
    fi
    pinned="$(sed -n 's/^channel[[:space:]]*=[[:space:]]*"\([^"]*\)".*/\1/p' rust-toolchain.toml)"
    if [ -z "$pinned" ]; then
        echo "toolchain-check: rust-toolchain.toml names no channel." >&2
        exit 1
    fi
    if ! printf '%s' "$pinned" | grep -qE '^[0-9]+\.[0-9]+(\.[0-9]+)?$'; then
        echo "toolchain-check: rust-toolchain.toml pins the channel '$pinned'." >&2
        echo "toolchain-check: the pin has to be an exact version, not a moving alias —" >&2
        echo "toolchain-check: an alias is the gap the pin exists to close (ADR-0009)." >&2
        exit 1
    fi
    if ! command -v rustc >/dev/null 2>&1; then
        echo "toolchain-check: rustc is required and is not on PATH." >&2
        echo "toolchain-check: install rustup (https://rustup.rs); it applies the pin." >&2
        exit 1
    fi
    running="$(rustc --version | cut -d' ' -f2)"
    if [ "$running" != "$pinned" ]; then
        echo "toolchain-check: rust-toolchain.toml pins $pinned, rustc reports $running." >&2
        echo "toolchain-check: install rustup so the pin is applied, or clear whatever names" >&2
        echo "toolchain-check: another release — a RUSTUP_TOOLCHAIN variable, or a" >&2
        echo "toolchain-check: 'rustup override' set on this directory." >&2
        exit 1
    fi
    echo "toolchain-check: rustc $running matches the pin."

# Compile the Rust workspace (the Cargo.toml guard is a defensive
# fallback for partial checkouts, not a "lands later" gate).
#
# `--locked` refuses to rewrite Cargo.lock. Without it a manifest change that
# leaves the lockfile stale is repaired silently on the contributor's machine
# and rejected on a CI runner, which is the shape of failure ADR-0009 exists to
# remove. Run `cargo build --workspace` (no flag) to update the lockfile on
# purpose, then commit it.
compile:
    #!/usr/bin/env bash
    set -euo pipefail
    if [ -f Cargo.toml ]; then
        cargo build --workspace --locked
    else
        echo "compile: no Rust workspace yet — see docs/ROADMAP.md (epic E0)."
    fi

# Check the frozen surfaces: each committed dump under freeze/ matches the
# regenerated one, and no line of a dump at its baseline ref is missing now
# (freeze/README.md). The baseline refs are read with `git show`, so the
# checkout needs the tags and the history (fetch-depth: 0 in CI). Flags go to
# the check; `--release` also fails on a required surface without a row.
freeze-check *flags: toolchain-check
    cargo run --locked --package xtask -- freeze check {{flags}}

# Run the Rust workspace test suite (same defensive guard as `compile`).
#
# This carries the `ridl test` property runs (E2.11a): a `ridl` integration test
# drives `ridl test` over the reviewed corpus workspace and asserts exit 0, so
# the range self-corpora and the contract sampling run in the local gate rather
# than in a separate recipe. Run `ridl test <path>` directly to see the report
# for a workspace of your own.
#
# The suite is split into four recipes so that CI can run each one in its own
# job, at the same time; `test` runs all four, one after the other. The three
# workspace parts are grouped by package so that their run times are close;
# together they run the packages of `cargo test --workspace --locked`. The
# feature sets differ: `ridl-rt`'s encoding features are not on in
# `test-rest`, and its tests under them run from `test-features`'
# `--all-features` line.
test: test-backend test-cli test-rest test-features

# The tests of `ridl-backend-rust`, the largest part of the workspace suite.
test-backend:
    cargo test --locked -p ridl-backend-rust

# The tests of `ridl-cli` and `ridlc`.
test-cli:
    cargo test --locked -p ridl-cli -p ridlc

# The tests of every other workspace member.
test-rest:
    cargo test --workspace --locked --exclude ridl-backend-rust --exclude ridl-cli --exclude ridlc

# The tests that need a feature set other than the workspace build's, and the
# tests of the docstore server, which is a separate cargo workspace.
test-features:
    #!/usr/bin/env bash
    set -euo pipefail
    if [ -f Cargo.toml ]; then
        # `ridl-descriptor` with its default features off: the tests of the
        # reader half, in the configuration an engine builds. Then with only
        # `dedup` on, so that the builder caches are tested. The thumbv7em checks
        # of `wasm-check` show that they need no `std`.
        cargo test --locked -p ridl-descriptor --no-default-features
        cargo test --locked -p ridl-descriptor --no-default-features --features dedup
        # Run without debug in a separate process: workspace feature unification
        # can otherwise omit the compile-fail tests of the debug identity API.
        cargo test -p ridl-rt --no-default-features --locked
        # The workspace build resolves `ridl-rt` with default features, so the
        # encoding features gate code it never compiles: the helpers a
        # generated codec calls, and their tests. `just compat-check` builds
        # them, but only at the minimum rust-version and only against the packaged
        # crate, so without this line a break in them reaches CI green. The
        # same line is what builds the `task` module under the `std` feature
        # and runs crates/ridl-rt/tests/task.rs.
        cargo test -p ridl-rt --all-features --locked
        cargo test --locked -p ridl-loopback --no-default-features --features node
        cargo test --locked -p ridl-loopback --features debug
        cargo test --locked -p ridl-rt-conformance --features debug
        # The workspace build resolves `ridl-rt-timed` with default features
        # (`std`), so the `tokio` feature and the `no_std` core are otherwise
        # never tested.
        cargo test --locked -p ridl-rt-timed --no-default-features
        cargo test --locked -p ridl-rt-timed --all-features
        # No workspace member turns on the `descriptor` feature of
        # `ridl-transport-ws`, so its test target `descriptor`, which requires
        # the feature, runs only from this line.
        cargo test --locked -p ridl-transport-ws --features descriptor
        # The server is a separate workspace and depends on this generated API
        # and on the catalog descriptor its main.rs embeds.
        cargo run --locked -p ridl-cli -- build examples/docstore --emit rust --emit catalog --out-dir examples/docstore/generated
        cargo test --locked --manifest-path examples/docstore/server/Cargo.toml
    else
        echo "test-features: no Rust workspace yet — see docs/ROADMAP.md (epic E0)."
    fi

# Check the compiler crates build for wasm32-unknown-unknown with fs/fetch
# off (ADR-0007 decision 5) — the E4.4 browser playground guard — and that
# `ridl-descriptor` builds with its `std` feature off for a target with no
# standard library, and with its features on for wasm32. The backend
# crates are included so this recipe actually exercises them: previously it
# checked a fixed non-backend list, so it never built ridl-backend-proto or
# ridl-backend-flatbuffers and could not have caught a change to either.
# `ridl-rt` is included because a package's generated Rust links it and is
# compiled to wasm32 (ADR-0020 decisions 6 and 7).
# Note: `cargo check` alone is not proof that a dev-only dependency (`protox`,
# `planus-translation`) promoted to a normal one would be caught here — both
# type-check cleanly for this target even as a normal dependency, because
# wasm32-unknown-unknown carries `std::fs` as a compiling (if not
# functioning) stub. This recipe covers the crates; it does not by itself
# guarantee catching that specific mistake. The guarantee lives in
# `xtask/tests/oracle_boundary.rs`, which reads the resolved dependency
# graph's edge kind directly (`cargo test -p xtask`, part of `just test`)
# and is what actually enforces that boundary.
#
# GENERATED CODE IS NOT ON THE `-p` LIST, AND CANNOT BE. ADR-0020 decision 2
# makes the generated Rust compiled to wasm32 the codec a TypeScript consumer
# loads, so the obligation reaches what the backend emits and not only the
# crates that emit it — but a generated package is text with no manifest, and
# `cargo check -p` takes packages. The chosen shape is the other one:
# `the_generated_codec_checks_for_wasm32` in
# `crates/ridl-backend-rust/tests/flatbuffers_conformance.rs` runs the same
# check (`rustc --target wasm32-unknown-unknown --emit=metadata`, which is
# the unit of work `cargo check` performs) over the emitted source, through
# the bare-`rustc` proof mechanism. It runs under `just test`. The
# alternative, an example crate under `crates/` holding a checked-in
# generated fixture so it could join the `-p` list, was rejected: it would
# add a workspace member and a second copy of the fixture to keep in step,
# for a check the test already performs over the emitter's live output.
wasm-check:
    #!/usr/bin/env bash
    set -euo pipefail
    if [ -f Cargo.toml ]; then
        if ! command -v rustup >/dev/null 2>&1; then
            echo "wasm-check: rustup is required to add the wasm32 and thumbv7em targets." >&2
            echo "wasm-check: install it, or install the target another way." >&2
            exit 1
        fi
        rustup target add wasm32-unknown-unknown
        cargo check --target wasm32-unknown-unknown \
            -p ridl-syntax -p ridl-core -p ridl-sem -p ridl-ir -p ridl-descriptor \
            -p ridl-backend-proto -p ridl-backend-flatbuffers -p ridl-backend-podbuf \
            -p ridl-backend-rust -p ridl-backend-ts \
            -p ridl-rt -p ridl-fmt \
            --no-default-features
        # wasm32-unknown-unknown has a standard library, so the check above
        # cannot show that a crate builds without one. `ridl-descriptor` with
        # its default features off is the reader an engine links, and a target
        # with no standard library is the proof that it links no standard
        # library. The second line adds the `dedup` feature, so that the
        # caches keep their proof of needing none either. That no hashing
        # crate is linked without `dedup` is checked by
        # `xtask/tests/oracle_boundary.rs`.
        rustup target add thumbv7em-none-eabihf
        cargo check -p ridl-rt --no-default-features --features debug --target thumbv7em-none-eabihf
        cargo check --target thumbv7em-none-eabihf -p ridl-descriptor --no-default-features
        cargo check --target thumbv7em-none-eabihf -p ridl-descriptor --no-default-features --features dedup
        # `ridl-descriptor` with its `std` feature on, so that the half of it
        # that builds a descriptor (`lower`, `describe`) is still checked for
        # the browser target, which the first check no longer does now that
        # `std` is a default feature of that crate.
        cargo check --target wasm32-unknown-unknown -p ridl-descriptor --all-features
        # And once more with the encoding features on. ADR-0020 decision 2
        # makes the generated Rust compiled to wasm32 the codec a TypeScript
        # consumer loads, so the helpers that codec calls must build for
        # wasm32 too — which the line above, with the features off, does not
        # show. The `std` feature is on here as well, so the `task` module
        # must build for wasm32 too, although `block_on` cannot run there.
        cargo check --target wasm32-unknown-unknown -p ridl-rt --all-features
        # `ridl-transport-ws` with its `server` feature off is the frame codec
        # alone. Both targets check it, and the target with no standard library
        # is the proof that the codec needs no standard library, the `std` half
        # of the transport design's decision D-1 (`core` only, with no `alloc`);
        # the `alloc` half is the crate's own tests/constraints.rs.
        cargo check --target wasm32-unknown-unknown -p ridl-transport-ws --no-default-features
        cargo check --target thumbv7em-none-eabihf -p ridl-transport-ws --no-default-features
        # `ridl-rt-timed` with `std` off is the core of the timing wrapper, which
        # compiles with `no_std` and `alloc`; the target with no standard
        # library is the proof.
        cargo check -p ridl-rt-timed --no-default-features --target thumbv7em-none-eabihf
    else
        echo "wasm-check: no Rust workspace yet — see docs/ROADMAP.md (epic E0)."
    fi

# Build and test the crate `cargo publish -p ridl-rt` would upload, as both
# editions it supports, at the toolchains that do not already exercise it
# (ADR-0021 decision 10). Edition 2021 with the rust-toolchain.toml pin is
# `just test`; this recipe covers what that does not: the packaged manifest
# as edition 2021 with the minimum supported Rust version, and the packaged
# manifest edited to edition 2024 with the pin.
#
# It tests the package, not a hand-copied crate: `cargo package` normalizes
# the manifest the way crates.io would receive it — `license.workspace = true`
# resolved to a literal string, and (until root Cargo.toml's `resolver = "2"`)
# this workspace's resolver written into `[package] resolver` — so this catches
# a packaging mistake a hand copy cannot, such as a resolver value the minimum
# toolchain cannot parse.
#
# target/compat-check is removed at the start of the recipe, so both the
# extracted package (target/compat-check/pkg) and the build it feeds
# (CARGO_TARGET_DIR=target/compat-check/build) start clean every run. This
# gate exists to build the packaged crate from scratch under a different
# toolchain, so it must reuse no cache: a fixed build directory kept across
# runs let cargo's fingerprints for that path outlive the source they once
# described, so a passing tree could read as failing or the reverse (issue
# #442). ridl-rt has no dependency of its own in any feature combination
# (ADR-0021 decision 8), so the rebuild this costs is small.
#
# `toolchain-check` is a dependency, and has already proven the running
# toolchain matches the rust-toolchain.toml pin, so this recipe reads the pin
# straight from `rustc --version` rather than re-parsing and re-validating the
# channel line itself. The minimum lives in crates/ridl-rt/Cargo.toml's
# rust-version line, which this recipe still reads and validates on its own.
#
# The crate `ridl build --emit rust` writes for examples/cabin is checked
# here too, as edition 2021 with the minimum toolchain, against the packaged
# ridl-rt built the same way: the first of the three cells ADR-0021 decision
# 10 sets for generated code (edition 2021 at the minimum, edition 2021 at the
# pin, edition 2024 at the pin — the other two follow from the first, and
# `just demo` and `crates/ridlc/tests/cabin_example.rs` build the crate at the
# pin). A bare `rustc` with `--emit=metadata`, the way the compile proofs in
# crates/ridl-backend-rust build generated code, because the emitted crate has
# a manifest that names a registry version of ridl-rt and this check must
# link the packaged source instead.
#
# Fails on: a missing or malformed rust-version line; rustup missing; a
# packaged manifest the minimum toolchain cannot read (for instance, a
# workspace resolver it cannot parse); a packaged LICENSE that differs from
# the root LICENSE (crates/ridl-rt/LICENSE is a symlink to it — this catches a
# checkout where the symlink became a text file); the emitted cabin crate
# failing to check as edition 2021 with the minimum toolchain; or ridl-rt's
# library, tests, doctests, or examples failing to build or pass as edition
# 2021 with the minimum toolchain, or as edition 2024 with the pin.
#
# ridl-rt-conformance is packaged together with ridl-rt and held to the same
# terms, against the packaged ridl-rt. The recipe also fails on: a manifest of
# it that does not set the same rust-version as ridl-rt and edition 2021; a
# packaged copy without its README.md or without `readme = "README.md"`; a
# packaged LICENSE of either crate that differs from the root LICENSE; its
# tests failing to pass as edition 2021 with the minimum toolchain or as
# edition 2024 with the pin; or `suite!`, expanded with every extension flag
# over the packaged ridl-loopback (tests/conformance.rs, which the package
# excludes and the recipe copies in), failing to compile with the minimum
# toolchain. The last one is needed because the crate's own tests never expand
# the macro.
#
# ridl-loopback is held to the same terms: its manifest must set the same
# rust-version as ridl-rt and edition 2021, and the packaged crate, unchanged
# apart from the appended tables, must build with the minimum toolchain, with
# the `suite!` test compiled.
#
# ridl-transport-ws is held to the same terms: its manifest must set the same
# rust-version as ridl-rt and edition 2021, and the packaged crate, with its
# tungstenite dev-dependency table removed and the tables appended, must build
# with the minimum toolchain with its default features, with none, and with
# the `descriptor` feature. The packaged ridl-descriptor and ridl-ir are
# patched in, and the lockfile is resolved and the sources fetched the way the
# ridl-descriptor cell does it.
#
# The crate emitted for the veh-cluster corpus is built with cargo, not with
# rustc as the cabin crate is, with every cargo feature on and with default
# features off. The crate emitted for the nested-face corpus, whose
# interfaces nest interface members, is built the same way, in a cell with its
# own CARGO_HOME. The recipe reads the edition from the emitted veh-cluster and
# nested-face manifests and fails when one is not 2021 (the cabin cell compiles
# with rustc and does not read its manifest), and when one does not declare the
# same rust-version as ridl-rt: `ridl build` writes both, so a user on the
# minimum builds the emitted crate without editing its manifest (ADR-0029
# decision 5).
#
# ADR-0029 owns the policy; the minimum is frozen by its decisions 1 and 5.
#
# ridl-descriptor is held to the same minimum, and to edition 2024 (1.88 is
# also the minimum of planus 1.3.0, which it pins). It is packaged together
# with ridl-ir, the only workspace crate it depends on, and the packaged
# manifest is built
# unchanged apart from the appended tables, in three feature sets: the
# defaults, none, and only `dedup`. The unit tests and the integration tests
# acceptance, deployment_lower, deployment_lower_content, deployment_round_trip,
# deployment_verify, lower, round_trip and verify run with the defaults
# (deployment_common, the helper the deployment tests include, is listed too,
# because cargo builds it as a target of its own);
# codec_agreement (it
# needs a dev-dependency the package drops, and it reads a corpus snapshot
# under crates/ridl/, outside the package), golden_hash (it reads a file
# outside the package) and the doctests do not run at the minimum, and the
# pin runs all of them in the workspace.
#
# ridl-rt-timed is held to the same minimum and to edition 2021, and the recipe
# fails when its manifest sets other values. The packaged manifest is built
# with its dev-dependency tables removed and ridl-rt resolved to the packaged
# crate, in three feature sets: the defaults, none, and all. Its tests do not
# run at the minimum, and `just test` runs them in the workspace.
#
# The lockfiles of ridl-descriptor, of ridl-transport-ws, of the veh-cluster
# crate and of the nested-face crate are resolved with the pin's cargo and CARGO_RESOLVER_INCOMPATIBLE_RUST_VERSIONS=fallback,
# so that a dependency release with a higher minimum is not selected, and the
# recipe fails unless cargo reports that it resolved for the crate's minimum; the
# sources are fetched with the cargo of the crate's minimum, and the build is
# offline and locked. The ridl-descriptor and ridl-transport-ws cells share
# one empty CARGO_HOME, and the veh-cluster and the nested-face cells have one
# each, under
# target/compat-check, so that a warm cache (the CI cache of ~/.cargo) cannot
# hide a missing fetch.
#
# The recipe also fails on: a ridl-rt rust-version newer than the pin; a
# ridl-descriptor manifest that does not set the same rust-version as ridl-rt
# and edition 2024; a workspace
# dependency, other than a dev-dependency, of ridl-rt, ridl-rt-conformance,
# ridl-loopback, ridl-transport-ws, ridl-rt-timed, ridl-ir or ridl-descriptor
# outside those seven; a packaged ridl-descriptor that names
# ridl-backend-rust; or a
# packaged ridl-descriptor test list that differs from the one the recipe
# expects.
compat-check: toolchain-check
    #!/usr/bin/env bash
    set -euo pipefail
    rm -rf "$PWD/target/compat-check"
    # Reads and validates the rust-version line of a manifest.
    read_minimum() {
        local value
        value="$(sed -n 's/^rust-version[[:space:]]*=[[:space:]]*"\([^"]*\)".*/\1/p' "$1")"
        if [ -z "$value" ]; then
            echo "compat-check: $1 names no rust-version." >&2
            return 1
        fi
        if ! printf '%s' "$value" | grep -qE '^[0-9]+\.[0-9]+(\.[0-9]+)?$'; then
            echo "compat-check: $1 sets rust-version = \"$value\", which is not a" >&2
            echo "compat-check: MAJOR.MINOR or MAJOR.MINOR.PATCH version." >&2
            return 1
        fi
        printf '%s' "$value"
    }
    # Installs a toolchain when rustup does not have it.
    ensure_toolchain() {
        if ! rustup run "$1" rustc --version >/dev/null 2>&1; then
            echo "compat-check: installing the $1 toolchain (not found locally)." >&2
            rustup toolchain install "$1" --profile minimal
        fi
    }
    manifest="crates/ridl-rt/Cargo.toml"
    minimum="$(read_minimum "$manifest")" || exit 1
    pin="$(rustc --version | cut -d' ' -f2)"
    # The toolchain that resolves the lockfiles and runs the other checks is
    # the pin, so a minimum above it cannot be a minimum. This guard runs
    # before the toolchain is installed, so that its message is printed
    # instead of a rustup error for a version that does not exist yet.
    if [ "$(printf '%s\n%s\n' "$minimum" "$pin" | sort -V | tail -n 1)" != "$pin" ]; then
        echo "compat-check: $manifest sets rust-version = \"$minimum\", which is" >&2
        echo "compat-check: newer than the pinned toolchain $pin." >&2
        exit 1
    fi

    if ! command -v rustup >/dev/null 2>&1; then
        echo "compat-check: rustup is required to install the $minimum toolchain." >&2
        echo "compat-check: install it from https://rustup.rs." >&2
        exit 1
    fi
    ensure_toolchain "$minimum"

    # Not a `sed` read of `$manifest`: `ridl-rt` shares the workspace version
    # (ADR-0007 decision 14's 2026-09-21 amendment) via `version.workspace =
    # true`, so the manifest itself names no literal to extract. `cargo pkgid`
    # resolves the inheritance the same way `cargo package` below does.
    pkgid="$(cargo pkgid -p ridl-rt)"
    version="${pkgid##*#}"
    if [ -z "$version" ]; then
        echo "compat-check: could not read ridl-rt's version from 'cargo pkgid'." >&2
        exit 1
    fi

    # ridl-rt-conformance is held to the same minimum: a port author on
    # ridl-rt's minimum must be able to build the suite.
    conformance_manifest="crates/ridl-rt-conformance/Cargo.toml"
    if ! grep -qxF "rust-version = \"$minimum\"" "$conformance_manifest" \
        || ! grep -qxF 'edition = "2021"' "$conformance_manifest"; then
        echo "compat-check: $conformance_manifest must set edition = \"2021\" and" >&2
        echo "compat-check: rust-version = \"$minimum\", the same as $manifest." >&2
        exit 1
    fi

    # ridl-loopback is held to the same minimum and edition.
    loopback_manifest="crates/ridl-loopback/Cargo.toml"
    if ! grep -qxF "rust-version = \"$minimum\"" "$loopback_manifest" \
        || ! grep -qxF 'edition = "2021"' "$loopback_manifest"; then
        echo "compat-check: $loopback_manifest must set edition = \"2021\" and" >&2
        echo "compat-check: rust-version = \"$minimum\", the same as $manifest." >&2
        exit 1
    fi

    # ridl-transport-ws is held to the same minimum and edition.
    transport_manifest="crates/ridl-transport-ws/Cargo.toml"
    if ! grep -qxF "rust-version = \"$minimum\"" "$transport_manifest" \
        || ! grep -qxF 'edition = "2021"' "$transport_manifest"; then
        echo "compat-check: $transport_manifest must set edition = \"2021\" and" >&2
        echo "compat-check: rust-version = \"$minimum\", the same as $manifest." >&2
        exit 1
    fi

    # ridl-rt-timed is held to the same minimum and edition.
    timed_manifest="crates/ridl-rt-timed/Cargo.toml"
    if ! grep -qxF "rust-version = \"$minimum\"" "$timed_manifest" \
        || ! grep -qxF 'edition = "2021"' "$timed_manifest"; then
        echo "compat-check: $timed_manifest must set edition = \"2021\" and" >&2
        echo "compat-check: rust-version = \"$minimum\", the same as $manifest." >&2
        exit 1
    fi

    # ridl-descriptor is held to the same minimum, and states its edition,
    # 2024, as a literal, so that a change to the workspace edition does not
    # change it.
    descriptor_manifest="crates/ridl-descriptor/Cargo.toml"
    if ! grep -qxF "rust-version = \"$minimum\"" "$descriptor_manifest" \
        || ! grep -qxF 'edition = "2024"' "$descriptor_manifest"; then
        echo "compat-check: $descriptor_manifest must set edition = \"2024\" and" >&2
        echo "compat-check: rust-version = \"$minimum\", the same as $manifest." >&2
        exit 1
    fi

    # Prints each workspace dependency of the crates named in $1 (a
    # space-separated list) that is not itself in $1, one per line. The list
    # below is the set of crates that are packaged and patched in together
    # (ridl-transport-ws depends on ridl-descriptor, optionally, and
    # `cargo metadata` lists an optional dependency as a normal one), so
    # a dependency outside it would be looked up on the registry, where this
    # version is not published yet. `cargo metadata` reads the dependency
    # tables in every form (`ridl-x.workspace = true`, `[dependencies.ridl-x]`,
    # a target table); a workspace crate is one with a `path`. No
    # dev-dependency is counted, versioned or not: a dev-dependency does not
    # reach a user of the published crate, so its absence from the packaged set
    # does not break the build this recipe runs. A dev-dependency that a
    # packaged test needs is handled where that test is set up.
    unpackaged_deps() {
        cargo metadata --no-deps --format-version 1 \
            | jq -r --arg set "$1" '
                ($set | split(" ")) as $crates
                | .packages[]
                | select(.name as $name | $crates | any(. == $name))
                | .name as $from
                | .dependencies[]
                | select(.kind != "dev" and .path != null)
                | select(.name as $name | $crates | any(. == $name) | not)
                | "\($from) -> \(.name)"'
    }
    for set in "ridl-rt ridl-rt-conformance ridl-loopback ridl-transport-ws ridl-rt-timed ridl-ir ridl-descriptor"; do
        extra="$(unpackaged_deps "$set")"
        if [ -n "$extra" ]; then
            echo "compat-check: one of $set now depends on another workspace crate;" >&2
            echo "compat-check: package it and patch it in with them:" >&2
            echo "$extra" >&2
            exit 1
        fi
    done

    # All seven crates in one command: the packaged ridl-rt-conformance,
    # ridl-loopback, ridl-transport-ws and ridl-rt-timed depend on ridl-rt, and
    # ridl-descriptor on ridl-ir, at this version, which is not on the
    # registry until the release publishes it, so the single-crate form fails
    # while the version is unpublished.
    echo "compat-check: packaging ridl-rt, ridl-rt-conformance, ridl-loopback, ridl-transport-ws, ridl-rt-timed, ridl-ir and ridl-descriptor $version"
    cargo package -p ridl-rt -p ridl-rt-conformance -p ridl-loopback -p ridl-transport-ws -p ridl-rt-timed -p ridl-ir -p ridl-descriptor \
        --no-verify --allow-dirty

    package_dir="${CARGO_TARGET_DIR:-target}/package"
    # Extracts the packaged crate $1 into the directory $2.
    extract() {
        mkdir -p "$2"
        tar -xzf "$package_dir/$1-$version.crate" -C "$2" --strip-components=1
    }
    # Appends an empty [workspace] table to the manifest $1, and a
    # [patch.crates-io] table with one `NAME = { path = "PATH" }` entry for
    # each further NAME=PATH argument. An extracted manifest has no
    # [workspace] table of its own, but it sits under this repository's root
    # workspace (target/ is inside it), so without the table cargo reports
    # that it believes the package is part of that workspace and refuses to
    # build it standalone. The patch entries make a packaged crate take the
    # other packaged crates instead of registry copies, which may not exist at
    # this version yet.
    append_tables() {
        local manifest="$1" entry
        shift
        printf '\n[workspace]\n' >> "$manifest"
        if [ "$#" -gt 0 ]; then
            printf '\n[patch.crates-io]\n' >> "$manifest"
            for entry in "$@"; do
                printf '%s = { path = "%s" }\n' "${entry%%=*}" "${entry#*=}" >> "$manifest"
            done
        fi
    }

    pkg="$PWD/target/compat-check/pkg"
    pkg_conformance="$PWD/target/compat-check/pkg-conformance"
    pkg_loopback="$PWD/target/compat-check/pkg-loopback"
    pkg_transport="$PWD/target/compat-check/pkg-transport"
    pkg_timed="$PWD/target/compat-check/pkg-timed"
    pkg_ir="$PWD/target/compat-check/pkg-ir"
    pkg_descriptor="$PWD/target/compat-check/pkg-descriptor"
    extract ridl-rt "$pkg"
    extract ridl-rt-conformance "$pkg_conformance"
    extract ridl-loopback "$pkg_loopback"
    extract ridl-transport-ws "$pkg_transport"
    extract ridl-rt-timed "$pkg_timed"
    extract ridl-ir "$pkg_ir"
    extract ridl-descriptor "$pkg_descriptor"

    for dir in "$pkg" "$pkg_conformance"; do
        if ! cmp -s "$dir/LICENSE" LICENSE; then
            echo "compat-check: $dir/LICENSE differs from the root LICENSE." >&2
            echo "compat-check: the crate's LICENSE is meant to be a symlink to it —" >&2
            echo "compat-check: check whether the checkout turned the symlink into a text file." >&2
            exit 1
        fi
    done
    if [ ! -f "$pkg_conformance/README.md" ] || ! grep -qxF 'readme = "README.md"' "$pkg_conformance/Cargo.toml"; then
        echo "compat-check: the packaged ridl-rt-conformance has no README.md or does not" >&2
        echo "compat-check: name it with readme = \"README.md\"." >&2
        exit 1
    fi

    append_tables "$pkg/Cargo.toml"
    append_tables "$pkg_conformance/Cargo.toml" "ridl-rt=$pkg"

    # The emitted cabin crate as edition 2021 at the minimum. The CLI is
    # built with the pin, in the workspace's own target directory, before
    # CARGO_TARGET_DIR is pointed at the compat build below.
    cargo build --locked -p ridl-cli
    # The CLI path is captured here, as an absolute path, because
    # CARGO_TARGET_DIR is exported below and the same expression would then
    # name another directory.
    ridl_bin="$(cd "${CARGO_TARGET_DIR:-target}" && pwd)/debug/ridl"
    cabin="$PWD/target/compat-check/cabin"
    mkdir -p "$cabin"
    "$ridl_bin" build examples/cabin --emit rust --out-dir "$cabin/generated"
    echo "compat-check: $minimum, edition 2021 (the emitted cabin crate)"
    # `std` is on for both: the emitted crate's `blocking` module is under its
    # `std` feature and names `ridl_rt::task::block_on`, which `ridl-rt`'s
    # `std` feature gates, so the cell covers that module too. `ridl-rt`'s
    # `flatbuffers`, `proto3` and `podbuf` features are the three codecs
    # cabin's manifest names; the emitted manifest turns all three on for
    # `ridl-rt`. The crate has no feature of those names, and its code
    # carries no `cfg` on any codec.
    rustup run "$minimum" rustc --edition 2021 --crate-type rlib --crate-name ridl_rt \
        --cfg 'feature="flatbuffers"' --cfg 'feature="proto3"' --cfg 'feature="podbuf"' \
        --cfg 'feature="std"' \
        "$pkg/src/lib.rs" -o "$cabin/libridl_rt.rlib"
    rustup run "$minimum" rustc --edition 2021 --crate-type lib --crate-name veh_cabin \
        --emit=metadata -D warnings --cfg 'feature="std"' \
        --extern "ridl_rt=$cabin/libridl_rt.rlib" \
        "$cabin/generated/lib.rs" -o "$cabin/libveh_cabin.rmeta"

    # The integration tests that build standalone run at the minimum; two do
    # not. codec_agreement needs ridl-backend-rust, the
    # dev-dependency the package drops, and it also reads a corpus snapshot
    # under crates/ridl/, outside the package. golden_hash reads a corpus
    # snapshot under crates/ridl/ too. The pin runs both in the workspace.
    # `descriptor_tests` is the list of the others, and the only list:
    # the --test arguments below are derived from it. The packaged manifest
    # names every test target in a [[test]] table; if those names differ from
    # the two skipped tests plus this list, the list is stale.
    descriptor_tests="acceptance deployment_common deployment_lower deployment_lower_content deployment_round_trip deployment_verify lower round_trip verify"
    descriptor_skipped="codec_agreement golden_hash"
    found_tests="$(awk '
        /^\[\[test\]\]$/ { in_test = 1; next }
        /^\[/ { in_test = 0 }
        in_test && /^name = / { gsub(/^name = "|"$/, ""); print }
    ' "$pkg_descriptor/Cargo.toml" | sort | tr '\n' ' ' | sed 's/ $//')"
    expected_tests="$(printf '%s\n' $descriptor_skipped $descriptor_tests | sort | tr '\n' ' ' | sed 's/ $//')"
    if [ "$found_tests" != "$expected_tests" ]; then
        echo "compat-check: the packaged ridl-descriptor test targets are \"$found_tests\", not" >&2
        echo "compat-check: \"$expected_tests\"; update the tests this recipe runs." >&2
        exit 1
    fi
    if grep -q 'ridl-backend-rust' "$pkg_descriptor/Cargo.toml"; then
        echo "compat-check: the packaged ridl-descriptor now names ridl-backend-rust, which" >&2
        echo "compat-check: codec_agreement needs; it also reads a corpus snapshot under" >&2
        echo "compat-check: crates/ridl/, outside the package, so it cannot run standalone" >&2
        echo "compat-check: until that file is packaged as well." >&2
        exit 1
    fi
    test_args=""
    for t in $descriptor_tests; do test_args="$test_args --test $t"; done
    append_tables "$pkg_descriptor/Cargo.toml" "ridl-ir=$pkg_ir"
    # The lockfile is resolved with the pin's cargo, which knows the
    # rust-version-aware fallback, so that a dependency release with a higher
    # minimum is not selected. The sources are downloaded with the minimum's
    # cargo, the cargo that runs the offline build below. Resolving the
    # lockfile (which reads the index) and fetching are the two network uses
    # of this cell; the build is offline and locked.
    #
    # The cell has its own CARGO_HOME, emptied with the rest of
    # target/compat-check, so that it always runs cold. With a shared, warm
    # CARGO_HOME a missing fetch would be hidden by sources downloaded earlier,
    # and the mistake would show only on a machine with a cold cache. Toolchains come from RUSTUP_HOME, not CARGO_HOME, and the rustup
    # proxies on PATH are unchanged, so `cargo +version` still resolves.
    #
    # resolve_for <cargo home> <manifest> <rust version> <label> resolves the
    # lockfile with the pin's cargo and the fallback resolver, and fails
    # unless cargo reports that it resolved for <rust version>: a lost
    # rust-version line or a lost fallback setting makes cargo name the pin or
    # no version. cargo's output is printed in both cases, its error included.
    resolve_for() {
        local report
        if ! report="$(CARGO_HOME="$1" CARGO_RESOLVER_INCOMPATIBLE_RUST_VERSIONS=fallback \
            cargo "+$pin" generate-lockfile --manifest-path "$2" 2>&1)"; then
            printf '%s\n' "$report" >&2
            echo "compat-check: could not resolve the $4 lockfile." >&2
            exit 1
        fi
        printf '%s\n' "$report"
        if ! grep -qF "latest Rust $3 compatible version" <<<"$report"; then
            echo "compat-check: the $4 lockfile was not resolved for Rust $3." >&2
            exit 1
        fi
    }
    descriptor_home="$PWD/target/compat-check/cargo-home-descriptor"
    resolve_for "$descriptor_home" "$pkg_descriptor/Cargo.toml" "$minimum" ridl-descriptor
    CARGO_HOME="$descriptor_home" \
        cargo "+$minimum" fetch --locked --manifest-path "$pkg_descriptor/Cargo.toml"

    export CARGO_TARGET_DIR="$PWD/target/compat-check/build"

    echo "compat-check: $minimum, edition 2021 (packaged)"
    cargo "+$minimum" test --all-features --offline --manifest-path "$pkg/Cargo.toml"

    echo "compat-check: $minimum, edition 2021 (packaged ridl-rt-conformance)"
    cargo "+$minimum" test --all-features --offline --manifest-path "$pkg_conformance/Cargo.toml"

    # The crate's own tests never expand `suite!`, so the macro is compiled
    # here over the packaged ridl-loopback, which builds as published: only the
    # tables below are appended. The package excludes tests/conformance.rs (its
    # dev-dependency has no version, so packaging drops it), so the test is
    # copied in from the source tree and the packaged ridl-rt-conformance is
    # added as a path dev-dependency, with a test target for the copy. The test
    # expands `suite!` with every extension flag. Optional descriptor
    # dependencies are patched, resolved and fetched as in the transport cell.
    # Compile only: the pin runs this test in the workspace.
    #
    # `cargo package` leaves an empty [dev-dependencies] table as the last
    # table of the manifest, where the dropped dependency was. The dependency
    # line goes under it. The manifest sets autotests = false, so the copied
    # test also needs its own [[test]] target.
    if [ "$(grep -c '^\[dev-dependencies\]' "$pkg_loopback/Cargo.toml")" != 1 ] \
        || [ "$(tail -n 1 "$pkg_loopback/Cargo.toml")" != "[dev-dependencies]" ]; then
        echo "compat-check: the packaged ridl-loopback manifest no longer ends with an" >&2
        echo "compat-check: empty [dev-dependencies] table, which this recipe appends to." >&2
        exit 1
    fi
    mkdir -p "$pkg_loopback/tests"
    cp crates/ridl-loopback/tests/conformance.rs "$pkg_loopback/tests/conformance.rs"
    printf 'ridl-rt-conformance = { path = "%s", features = ["debug"] }\n' "$pkg_conformance" >> "$pkg_loopback/Cargo.toml"
    printf '\n[[test]]\nname = "conformance"\npath = "tests/conformance.rs"\n' >> "$pkg_loopback/Cargo.toml"
    append_tables "$pkg_loopback/Cargo.toml" "ridl-rt=$pkg" "ridl-descriptor=$pkg_descriptor" "ridl-ir=$pkg_ir"
    resolve_for "$descriptor_home" "$pkg_loopback/Cargo.toml" "$minimum" ridl-loopback
    CARGO_HOME="$descriptor_home" \
        cargo "+$minimum" fetch --locked --manifest-path "$pkg_loopback/Cargo.toml"
    echo "compat-check: $minimum, edition 2021 (packaged ridl-loopback, suite! expanded)"
    CARGO_HOME="$descriptor_home" cargo "+$minimum" test --no-run --offline --locked --all-features --manifest-path "$pkg_loopback/Cargo.toml"

    # ridl-transport-ws as published, except that its tungstenite
    # dev-dependency table is removed and the tables below are appended. Its
    # tests are not run here (the package excludes them, and the pin runs
    # them in the workspace). Its WebSocket client, tungstenite, is a
    # dev-dependency, so building the package does not compile it, but cargo
    # still resolves it, and the offline build cannot: the recipe removes its
    # table first, and fails when the manifest has any other dev-dependency
    # table. Built at the minimum with the default features, with none (the
    # codec alone, with no `std`), and with the `descriptor` feature.
    #
    # The packaged ridl-descriptor and ridl-ir are patched in. A lockfile
    # lists every optional dependency whatever the features, so the graph
    # holds planus and serde in every cell and cannot build offline against
    # the default CARGO_HOME: the lockfile is resolved and the sources are
    # fetched as for ridl-descriptor, in ridl-descriptor's CARGO_HOME.
    if [ "$(grep -c '^\[dev-dependencies' "$pkg_transport/Cargo.toml")" != 1 ] \
        || ! grep -qxF '[dev-dependencies.tungstenite]' "$pkg_transport/Cargo.toml"; then
        echo "compat-check: the packaged ridl-transport-ws manifest no longer has" >&2
        echo "compat-check: tungstenite as its only dev-dependency table." >&2
        exit 1
    fi
    sed -i.bak '/^\[dev-dependencies\.tungstenite\]$/,/^$/d' "$pkg_transport/Cargo.toml"
    rm -f "$pkg_transport/Cargo.toml.bak"
    append_tables "$pkg_transport/Cargo.toml" "ridl-rt=$pkg" "ridl-descriptor=$pkg_descriptor" "ridl-ir=$pkg_ir"
    # The fallback resolver resolves for the crate's own rust-version, the
    # minimum; planus stays at the 1.3.0 that ridl-descriptor pins.
    resolve_for "$descriptor_home" "$pkg_transport/Cargo.toml" "$minimum" ridl-transport-ws
    CARGO_HOME="$descriptor_home" \
        cargo "+$minimum" fetch --locked --manifest-path "$pkg_transport/Cargo.toml"
    echo "compat-check: $minimum, edition 2021 (packaged ridl-transport-ws, default features)"
    CARGO_HOME="$descriptor_home" cargo "+$minimum" build --offline --locked --manifest-path "$pkg_transport/Cargo.toml"
    echo "compat-check: $minimum, edition 2021 (packaged ridl-transport-ws, no default features)"
    CARGO_HOME="$descriptor_home" cargo "+$minimum" build --offline --locked --no-default-features --manifest-path "$pkg_transport/Cargo.toml"
    echo "compat-check: $minimum, edition 2021 (packaged ridl-transport-ws, descriptor feature)"
    CARGO_HOME="$descriptor_home" cargo "+$minimum" build --offline --locked --features descriptor --manifest-path "$pkg_transport/Cargo.toml"

    # ridl-rt-timed as published, except that its dev-dependency tables are
    # removed: the tests are not run here (the pin runs them in the workspace),
    # and the dev-dependencies are tokio with its test features, futures and
    # ridl-loopback, which would need their own patches. The recipe fails when
    # a dev-dependency table remains. Built at the minimum with the default
    # features, with none (the core, with no `std`) and with every feature
    # (the tokio timer). The lockfile is resolved and the sources are fetched
    # as for ridl-descriptor, in ridl-descriptor's CARGO_HOME.
    sed -i.bak '/^\[dev-dependencies\./,/^$/d' "$pkg_timed/Cargo.toml"
    rm -f "$pkg_timed/Cargo.toml.bak"
    if grep -q '^\[dev-dependencies' "$pkg_timed/Cargo.toml"; then
        echo "compat-check: the packaged ridl-rt-timed manifest has a dev-dependency table" >&2
        echo "compat-check: in a form this recipe does not remove." >&2
        exit 1
    fi
    append_tables "$pkg_timed/Cargo.toml" "ridl-rt=$pkg"
    resolve_for "$descriptor_home" "$pkg_timed/Cargo.toml" "$minimum" ridl-rt-timed
    CARGO_HOME="$descriptor_home" \
        cargo "+$minimum" fetch --locked --manifest-path "$pkg_timed/Cargo.toml"
    echo "compat-check: $minimum, edition 2021 (packaged ridl-rt-timed, default features)"
    CARGO_HOME="$descriptor_home" cargo "+$minimum" build --offline --locked --manifest-path "$pkg_timed/Cargo.toml"
    echo "compat-check: $minimum, edition 2021 (packaged ridl-rt-timed, no default features)"
    CARGO_HOME="$descriptor_home" cargo "+$minimum" build --offline --locked --no-default-features --manifest-path "$pkg_timed/Cargo.toml"
    echo "compat-check: $minimum, edition 2021 (packaged ridl-rt-timed, all features)"
    CARGO_HOME="$descriptor_home" cargo "+$minimum" build --offline --locked --all-features --manifest-path "$pkg_timed/Cargo.toml"

    # The crate `ridl build` emits for the veh-cluster corpus, as edition 2021
    # at the minimum with every feature on, so the regex dependency of
    # `validate-pattern` is built too. The emitted manifest sets edition 2021
    # and the minimum as its rust-version; both are checked, not rewritten,
    # and the rust-version makes the fallback resolver below resolve for the
    # minimum. ridl-rt is the packaged copy. The lockfile is resolved and the
    # sources are fetched as for ridl-descriptor: resolved with the pin's
    # cargo and the fallback resolver, fetched with the minimum's cargo, then
    # built offline and locked, then built again without default features to
    # check no_std.
    # The cell has its own CARGO_HOME for the reason given for ridl-descriptor
    # above.
    corpus_home="$PWD/target/compat-check/cargo-home-corpus"
    corpus="$PWD/target/compat-check/veh-cluster"
    mkdir -p "$corpus"
    "$ridl_bin" build crates/ridlc/tests/corpus/veh-cluster --emit rust --out-dir "$corpus/generated"
    if ! grep -qxF 'edition = "2021"' "$corpus/generated/Cargo.toml"; then
        echo "compat-check: the emitted veh-cluster manifest must set edition = \"2021\"" >&2
        echo "compat-check: (ADR-0029 decision 5); the manifest ridl build wrote does not." >&2
        exit 1
    fi
    if ! grep -qxF "rust-version = \"$minimum\"" "$corpus/generated/Cargo.toml"; then
        echo "compat-check: the emitted veh-cluster manifest must set rust-version = \"$minimum\"," >&2
        echo "compat-check: the same as $manifest (ADR-0029 decision 5); the manifest ridl build wrote does not." >&2
        exit 1
    fi
    append_tables "$corpus/generated/Cargo.toml" "ridl-rt=$pkg"
    resolve_for "$corpus_home" "$corpus/generated/Cargo.toml" "$minimum" veh-cluster
    CARGO_HOME="$corpus_home" \
        cargo "+$minimum" fetch --locked --manifest-path "$corpus/generated/Cargo.toml"
    echo "compat-check: $minimum, edition 2021 (the emitted veh-cluster crate, all features)"
    CARGO_HOME="$corpus_home" cargo "+$minimum" build --all-features --offline --locked --manifest-path "$corpus/generated/Cargo.toml"
    echo "compat-check: $minimum, edition 2021 (the emitted veh-cluster crate, no default features)"
    CARGO_HOME="$corpus_home" cargo "+$minimum" build --no-default-features --offline --locked --manifest-path "$corpus/generated/Cargo.toml"

    # The crate `ridl build` emits for the nested-face corpus, held to the
    # same terms as the veh-cluster crate above, in a cell with its own
    # CARGO_HOME.
    nested_home="$PWD/target/compat-check/cargo-home-nested"
    nested="$PWD/target/compat-check/nested-face"
    mkdir -p "$nested"
    "$ridl_bin" build crates/ridlc/tests/corpus/nested-face --emit rust --out-dir "$nested/generated"
    if ! grep -qxF 'edition = "2021"' "$nested/generated/Cargo.toml"; then
        echo "compat-check: the emitted nested-face manifest must set edition = \"2021\"" >&2
        echo "compat-check: (ADR-0029 decision 5); the manifest ridl build wrote does not." >&2
        exit 1
    fi
    if ! grep -qxF "rust-version = \"$minimum\"" "$nested/generated/Cargo.toml"; then
        echo "compat-check: the emitted nested-face manifest must set rust-version = \"$minimum\"," >&2
        echo "compat-check: the same as $manifest (ADR-0029 decision 5); the manifest ridl build wrote does not." >&2
        exit 1
    fi
    append_tables "$nested/generated/Cargo.toml" "ridl-rt=$pkg"
    resolve_for "$nested_home" "$nested/generated/Cargo.toml" "$minimum" nested-face
    CARGO_HOME="$nested_home" \
        cargo "+$minimum" fetch --locked --manifest-path "$nested/generated/Cargo.toml"
    echo "compat-check: $minimum, edition 2021 (the emitted nested-face crate, all features)"
    CARGO_HOME="$nested_home" cargo "+$minimum" build --all-features --offline --locked --manifest-path "$nested/generated/Cargo.toml"
    echo "compat-check: $minimum, edition 2021 (the emitted nested-face crate, no default features)"
    CARGO_HOME="$nested_home" cargo "+$minimum" build --no-default-features --offline --locked --manifest-path "$nested/generated/Cargo.toml"

    # This run is at the pin, so its rust-version becomes the pin rather than
    # the minimum.
    for dir in "$pkg" "$pkg_conformance"; do
        sed -i.bak \
            -e 's/^edition = "2021"$/edition = "2024"/' \
            -e "s/^rust-version = \"$minimum\"\$/rust-version = \"$pin\"/" \
            "$dir/Cargo.toml"
        rm -f "$dir/Cargo.toml.bak"
        if ! grep -qxF 'edition = "2024"' "$dir/Cargo.toml" || ! grep -qxF "rust-version = \"$pin\"" "$dir/Cargo.toml"; then
            echo "compat-check: could not set edition 2024 and rust-version $pin in $dir/Cargo.toml;" >&2
            echo "compat-check: its edition or rust-version line no longer has the form this recipe edits." >&2
            exit 1
        fi
    done

    echo "compat-check: $pin, edition 2024 (packaged)"
    cargo "+$pin" test --all-features --offline --manifest-path "$pkg/Cargo.toml"

    echo "compat-check: $pin, edition 2024 (packaged ridl-rt-conformance)"
    cargo "+$pin" test --all-features --offline --manifest-path "$pkg_conformance/Cargo.toml"

    # ridl-descriptor at the minimum, as published: only the tables above
    # were appended. The unit tests and the integration tests that build
    # standalone (see the list above) run with the defaults; the doctests do
    # not run at this version.
    echo "compat-check: $minimum (packaged ridl-descriptor, default features)"
    # shellcheck disable=SC2086 # test_args is a list of words
    CARGO_HOME="$descriptor_home" cargo "+$minimum" test --offline --locked --lib \
        $test_args --manifest-path "$pkg_descriptor/Cargo.toml"
    echo "compat-check: $minimum (packaged ridl-descriptor, no default features)"
    CARGO_HOME="$descriptor_home" cargo "+$minimum" build --offline --locked --no-default-features --manifest-path "$pkg_descriptor/Cargo.toml"
    echo "compat-check: $minimum (packaged ridl-descriptor, dedup only)"
    CARGO_HOME="$descriptor_home" cargo "+$minimum" build --offline --locked --no-default-features --features dedup --manifest-path "$pkg_descriptor/Cargo.toml"

# The generation both `demo` and `cabin-ws-demo` start with: the CLI, then the
# four generated crates of the examples/cabin workspace, which does not resolve
# without all four.
[private]
_cabin-generate:
    #!/usr/bin/env bash
    set -euo pipefail
    target="${CARGO_TARGET_DIR:-target}"
    cargo build --locked -p ridl-cli
    # Cleared first: `--out-dir` writes over what it writes and leaves
    # everything else, so a file the emitter stops writing would survive here
    # and keep this green while a fresh clone failed.
    rm -rf examples/cabin/generated examples/cabin/generated-corpus examples/cabin/generated-shapes \
        examples/cabin/generated-nested
    "$target/debug/ridl" build examples/cabin --emit rust --emit catalog \
        --out-dir examples/cabin/generated
    # For the `no_std` check and the clippy run in `demo`: cabin's schema has no
    # string, bytes, array, map or pattern, and this workspace has each of them.
    "$target/debug/ridl" build crates/ridlc/tests/corpus/veh-cluster --emit rust \
        --out-dir examples/cabin/generated-corpus
    # For the clippy, format and doc runs in `demo`: one package that holds
    # every declaration and interaction shape the Rust backend emits, with
    # every encoding, `transcode = true` and `wasm = true`, which neither crate
    # above has together.
    "$target/debug/ridl" build crates/ridlc/tests/corpus/rust-shapes --emit rust \
        --out-dir examples/cabin/generated-shapes
    # For the same runs as `generated-shapes`: one package whose interfaces
    # and inline service nest interface members, and a system whose
    # components provide and require them, so that the faces, the views and
    # the attach tables of nested instances are linted.
    "$target/debug/ridl" build crates/ridlc/tests/corpus/nested-face --emit rust \
        --out-dir examples/cabin/generated-nested

# Generate the cabin example's crate and run the program that links it.
#
# This is the one place the whole chain runs as a person runs it: `ridl build`
# writes a crate from `examples/cabin/cabin.ridl`, and `cargo` builds a program
# against it and executes it. The program prints one line per round trip — a
# signal, an event, a command and a query, the command and the query again
# through the blocking client, one value through the podbuf codec, and one
# value through a face bound with the component markers — and
# exits non-zero if any of them does not hold, so a green run is the demo
# working rather than merely compiling. A second program,
# `examples/cabin/timed`, then prints `timed bind round trip: 47` after it sends
# two temperatures through a face bound over a timed port.
#
# `examples/cabin` is its own cargo workspace, outside this repository's. Its
# `generated/`, `generated-corpus/`, `generated-shapes/` and `generated-nested/`
# members are written
# here and are not in git, so nothing in the repository's own workspace depends on a build output.
# `--locked` holds the committed `examples/cabin/Cargo.lock`; a dependency
# change that the lock does not carry fails rather than silently resolving.
#
# The format and lint checks are here rather than in `fmt-check` and `lint`,
# which run `--all` over this repository's workspace and so cannot see a crate
# outside it. The consumer and the timed bind program are linted with
# `--no-deps`, whose absence would lint a path dependency built from source.
#
# Every generated crate is checked with `cargo fmt --check`. The emitted
# `lib.rs` puts `#[rustfmt::skip]` on every module loaded from a generated
# file, because prettyplease's layout is not rustfmt's; the check fails when
# `lib.rs` itself is not formatted, or when a module loses the attribute and
# rustfmt reaches a generated file.
#
# The generated crate is linted as well, under `-D warnings` with no
# allowance at the crate root or on the command line. The emitter puts each
# allow it needs on the item that needs it: `clippy::derivable_impls` on a
# `Default` it writes out rather than derives, `clippy::module_inception` on
# the face module (`veh::cabin::cabin` for a package `veh.cabin` and an
# interface `Cabin`), `clippy::collapsible_if` on the functions that walk
# a proto3 message, and `clippy::large_enum_variant` on the enum of a union,
# whose arms hold their payloads by value. Any warning is a defect in the
# emitter.
#
# Every generated crate is linted as the edition its emitted manifest
# declares, 2021, and again as edition 2024, which a user reaches by copying
# the emitted source into an edition 2024 crate. The edition 2024 run edits
# every emitted manifest, and a trap restores them on exit. The `lint_shapes`
# crate is linted as edition 2024 in each of its four configurations.
#
# The crate emitted for the veh-cluster corpus is linted too, with its default
# features and with them off, under `-D warnings` with no command-line
# allowance. No diagnostic passes, `dead_code` included: the emitter marks the
# items it writes for an `internal` declaration with `#[allow(dead_code)]`.
#
# A third crate, `lint_shapes`, is emitted from
# `crates/ridlc/tests/corpus/rust-shapes`, a package that holds every
# declaration and interaction shape the Rust backend emits, with the three
# encodings, `transcode = true` and `wasm = true`. Nothing links it. It is
# linted the same way as the corpus crate, and also with only
# `validate-pattern` on, and with `wasm-exports` for `wasm32-unknown-unknown`;
# it is linted as edition 2021 and 2024, formatted, documented and checked for the
# 32-bit and the 64-bit target like the other two. A shape that only it holds
# and that draws a lint is a defect in the emitter.
#
# A fourth crate, `lint_nested`, is emitted from
# `crates/ridlc/tests/corpus/nested-face`, a package whose interfaces and inline
# service nest interface members, with the three encodings, and a system whose
# components provide and require them. Nothing links it. It is linted with its
# default features and with them off for `thumbv7em-none-eabihf`, as edition
# 2021 and 2024, and it is formatted, documented and checked for the 32-bit and
# the 64-bit target like the other three.
#
# The binary is reached through `CARGO_TARGET_DIR` where it is set, the way
# `compat-check` reads it, rather than through a hardcoded `./target`: a
# contributor who exports that variable would otherwise get a missing-file
# failure from a member of `just build` rather than from this recipe's own
# work — or, worse, run a stale binary left at the default path. The variable
# is the only spelling handled: `build.target-dir` in a cargo config, and a
# `--target` triple, both move the binary somewhere this does not look, which
# `compat-check` shares and neither closes.
#
# Fails on: the build drawing an error; the emitted crate or the consumer
# failing to compile; the emitted crate failing to check with its default
# features off for `thumbv7em-none-eabihf`; the crate emitted for the
# veh-cluster corpus failing to check the same way, or with only
# `validate-pattern` on; any generated crate failing to check for
# `i686-unknown-linux-gnu` or `aarch64-unknown-linux-gnu`, which evaluates its
# podbuf layout assertions for those targets; the program exiting non-zero or
# not reporting all eight round trips, the last being
# `component bind round trip: 33`; the timed bind program exiting non-zero or
# not reporting `timed bind round trip: 47`;
# the lock being out of date; the consumer, the timed bind program or any
# generated crate being unformatted; the consumer or the timed bind program
# drawing a clippy warning; the generated crate
# drawing a clippy warning; the crate emitted for the veh-cluster corpus
# drawing a clippy diagnostic, with default features or without them, or
# cargo finishing no build there; the `lint_shapes` crate drawing a clippy
# diagnostic in any of its four configurations, or cargo finishing no build
# there; the `lint_nested` crate drawing a clippy diagnostic in either of its
# two configurations, as edition 2021 or 2024, or cargo finishing no build
# there; the emitter refusing the face of `Station` in the shapes fixture;
# any generated crate drawing a clippy
# warning as edition 2024, or `lint_shapes` drawing a clippy diagnostic as
# edition 2024 in any of its four configurations, or an emitted manifest with no
# `edition = "2021"` line to rewrite; `cargo doc` on any generated crate drawing
# a broken or private intra-doc link; a planus or a prost crate in the
# resolved graph of `examples/cabin`; the planus and prost checks running other
# than exactly two tests, which is what a renamed test or a changed filter
# does.
#
# The generated rustdoc of every generated crate is built with `cargo doc` and the flags
# denying broken intra-doc links, private intra-doc links and redundant
# explicit links. An unresolved link, a private target or an explicit target
# already resolved by its text fails the run.
#
# The planus and prost checks are `xtask/tests/oracle_boundary.rs`'s
# `the_generated_crate_reaches_no_planus_crate` and
# `the_generated_crate_reaches_no_prost_crate`, which are ignored for a plain
# `cargo test` because they need the generated crates this recipe writes. A
# generated package must not depend on planus (ADR-0014 decision 15) or on
# prost (ADR-0021 decision 8); every generated crate carries the FlatBuffers
# and the proto3 codecs.
#
# The lock pins `ridl-rt`, whose version this recipe does not own, and the
# generated crate, whose dependencies come from the emitter. A version bump or
# a schema change that moves either one fails here with cargo's own `--locked`
# message, which does not name its remedy: rerun without `--locked` once and
# commit the new `examples/cabin/Cargo.lock`.
demo: _cabin-generate
    #!/usr/bin/env bash
    set -euo pipefail
    # This line is the only one that runs the generated crate's planus and
    # prost checks, which are ignored for a plain `cargo test`. A filter that
    # matches no test exits 0, so a renamed test would pass here unseen: the
    # result line must say that exactly two tests ran and passed.
    if ! oracle_check="$(cargo test --locked -p xtask --test oracle_boundary -- --ignored --exact the_generated_crate_reaches_no_planus_crate the_generated_crate_reaches_no_prost_crate 2>&1)"; then
        printf '%s\n' "$oracle_check"
        exit 1
    fi
    printf '%s\n' "$oracle_check"
    if ! grep -q '^test result: ok\. 2 passed; 0 failed' <<<"$oracle_check"; then
        echo "demo: the generated crate's planus and prost checks did not run exactly two tests" >&2
        exit 1
    fi
    cargo clippy --manifest-path examples/cabin/Cargo.toml -p veh_cabin --locked --no-deps -- -D warnings
    # The rustdoc of every generated crate, with a broken or private intra-doc
    # link denied: the backend renders a doc link as a rustdoc path, and only
    # rustdoc can say whether that path resolves.
    for crate in veh_cabin ridl_generated lint_shapes lint_nested; do
        RUSTDOCFLAGS="-D rustdoc::broken_intra_doc_links -D rustdoc::private_intra_doc_links -D rustdoc::redundant_explicit_links" \
            cargo doc --locked --no-deps --manifest-path examples/cabin/Cargo.toml -p "$crate"
    done
    # The generated crate with its default features off, for a target that
    # has no standard library, which is the proof that it links none: a target
    # that has one, `wasm32-unknown-unknown` included, builds a crate that is
    # missing `no_std` without an error. Through cargo and the emitted
    # manifest rather than a bare `rustc`, so that what the features forward
    # to `ridl-rt` is checked as well. The target comes from
    # rust-toolchain.toml.
    cargo check --manifest-path examples/cabin/Cargo.toml -p veh_cabin --locked \
        --no-default-features --target thumbv7em-none-eabihf
    # The same check over the crate for the veh-cluster corpus, whose string,
    # bytes, array and map types reach `String` and `Vec` through the
    # `alloc` that `lib.rs` links as `std`; then on this machine with only
    # `validate-pattern` on, for the `ridl.std` pattern checks, under which
    # the crate links the standard library while `std` stays off.
    cargo check --manifest-path examples/cabin/Cargo.toml -p ridl_generated --locked \
        --no-default-features --target thumbv7em-none-eabihf
    # The same two crates for a 32-bit and a 64-bit Arm or x86 target: the
    # podbuf layout assertions (`size_of`, `offset_of!`) are `const` items, so
    # checking evaluates them for each target without a linker.
    for target in i686-unknown-linux-gnu aarch64-unknown-linux-gnu; do
        for crate in veh_cabin ridl_generated lint_shapes lint_nested; do
            cargo check --manifest-path examples/cabin/Cargo.toml -p "$crate" --locked \
                --target "$target"
        done
    done
    cargo check --manifest-path examples/cabin/Cargo.toml -p ridl_generated --locked \
        --no-default-features --features validate-pattern
    # The corpus crate is linted as well, with its default features and with
    # them off for the target that has no standard library, so the code that
    # compiles only in the second case is linted too. One clippy run per
    # configuration reports every diagnostic as JSON under `-D warnings`, and
    # the run fails on every error or warning, `dead_code` included: the
    # emitter marks the items it writes for an `internal` declaration with a
    # targeted `#[allow(dead_code)]`, so none is left to filter. The run also
    # fails when cargo reports no `build-finished` line, so a cargo failure
    # that prints no diagnostic cannot pass as an empty list.
    # The first argument names the crate.
    corpus_lint() {
        crate="$1"
        shift
        report="$(cargo clippy --manifest-path examples/cabin/Cargo.toml -p "$crate" --locked --no-deps \
            --message-format=json "$@" -- -D warnings || true)"
        if ! grep -q '"reason":"build-finished"' <<<"$report"; then
            echo "demo: cargo clippy on $crate did not finish a build" >&2
            exit 1
        fi
        stray="$(printf '%s\n' "$report" | jq -r '
            select(.reason == "compiler-message" and (.message.level | IN("error", "warning")))
            | .message.rendered')"
        if [ -n "$stray" ]; then
            printf '%s\n' "$stray" >&2
            echo "demo: $crate draws a diagnostic" >&2
            exit 1
        fi
    }
    # `Station` in the shapes fixture holds every interaction kind in a form
    # the interaction face accepts. When the emitter refuses its face, it
    # writes this marker instead, and the face and descriptor code of those
    # interactions is no longer linted.
    if grep -q '__RIDL_NO_FACE_Station\b' examples/cabin/generated-shapes/lint.shapes.rs; then
        echo "demo: the emitter refused the face of Station in the shapes fixture" >&2
        exit 1
    fi
    for crate in ridl_generated lint_shapes lint_nested; do
        corpus_lint "$crate"
        corpus_lint "$crate" --no-default-features --target thumbv7em-none-eabihf
    done
    corpus_lint lint_shapes --no-default-features --features validate-pattern
    corpus_lint lint_shapes --features wasm-exports --target wasm32-unknown-unknown
    # Every generated crate is linted as edition 2024 too, which a user
    # reaches by copying the emitted source into an edition 2024 crate: the
    # emitted manifests say 2021, and the trap restores them on any exit.
    trap 'for c in generated generated-corpus generated-shapes generated-nested; do if [ -f "examples/cabin/$c/Cargo.toml.bak" ]; then mv "examples/cabin/$c/Cargo.toml.bak" "examples/cabin/$c/Cargo.toml"; fi; done' EXIT
    for c in generated generated-corpus generated-shapes generated-nested; do
        sed -i.bak 's/^edition = "2021"$/edition = "2024"/' "examples/cabin/$c/Cargo.toml"
        if ! grep -q '^edition = "2024"$' "examples/cabin/$c/Cargo.toml"; then
            echo "demo: examples/cabin/$c/Cargo.toml has no edition = \"2021\" line to rewrite" >&2
            exit 1
        fi
    done
    cargo clippy --manifest-path examples/cabin/Cargo.toml -p veh_cabin -p ridl_generated -p lint_shapes -p lint_nested --locked --no-deps -- -D warnings
    # The four configurations of `lint_shapes` and the second of `lint_nested`
    # under edition 2024: the default features were linted by the run above. A
    # failure exits, and the EXIT trap restores the manifests.
    corpus_lint lint_shapes --no-default-features --target thumbv7em-none-eabihf
    corpus_lint lint_shapes --no-default-features --features validate-pattern
    corpus_lint lint_shapes --features wasm-exports --target wasm32-unknown-unknown
    corpus_lint lint_nested --no-default-features --target thumbv7em-none-eabihf
    for c in generated generated-corpus generated-shapes generated-nested; do
        mv "examples/cabin/$c/Cargo.toml.bak" "examples/cabin/$c/Cargo.toml"
    done
    trap - EXIT
    cargo fmt --manifest-path examples/cabin/consumer/Cargo.toml --check
    cargo fmt --manifest-path examples/cabin/timed/Cargo.toml --check
    cargo fmt --manifest-path examples/cabin/generated/Cargo.toml --check
    cargo fmt --manifest-path examples/cabin/generated-corpus/Cargo.toml --check
    cargo fmt --manifest-path examples/cabin/generated-shapes/Cargo.toml --check
    cargo fmt --manifest-path examples/cabin/generated-nested/Cargo.toml --check
    cargo clippy --manifest-path examples/cabin/Cargo.toml -p consumer --locked --all-targets --no-deps -- -D warnings
    cargo clippy --manifest-path examples/cabin/Cargo.toml -p timed --locked --all-targets --no-deps -- -D warnings
    # The output is checked, not just the status, and each line carries the
    # value its round trip carried rather than the bare word `ok`. So the
    # match is on what travelled: a codec or a face returning a wrong value
    # fails here even if the consumer's own `assert` were weakened, and a
    # round trip that aborts part-way takes its line with it. Checking the
    # status alone caught neither, and `cabin_example` reads this same source,
    # so nothing else in the tree would have noticed.
    #
    # What it does not catch, because nothing can: a round trip deleted and
    # its line replaced by the literal this loop looks for. That is editing
    # the proof rather than the code, the same as deleting a test.
    # Captured rather than streamed so the lines can be matched, and printed
    # on both paths: a panic part-way through would otherwise take the round
    # trips that did complete with it, which is what tells a reader how far
    # the demo got.
    if ! output="$(cargo run --manifest-path examples/cabin/Cargo.toml -p consumer --locked)"; then
        printf '%s\n' "$output"
        echo "demo: the consumer did not run to completion" >&2
        exit 1
    fi
    printf '%s\n' "$output"
    for round_trip in "signal ok 21" "event ok 5" "command ok 42" "query ok 7" \
            "blocking command ok 43" "blocking query ok 9" \
            "podbuf round trip: 21.5" "component bind round trip: 33"; do
        if ! grep -qxF "$round_trip" <<<"$output"; then
            echo "demo: the consumer did not report \"$round_trip\"" >&2
            exit 1
        fi
    done
    # The timed bind: the generated `Publisher` bound over a timed port with
    # `ridl-rt-timed`, the timer on a thread of its own. The program ends itself
    # with a non-zero status after 60 s, so a timer thread that never joins
    # fails the recipe; the line carries the value that travelled, as above.
    if ! timed_output="$(cargo run --manifest-path examples/cabin/Cargo.toml -p timed --locked)"; then
        printf '%s\n' "$timed_output"
        echo "demo: the timed bind program did not run to completion" >&2
        exit 1
    fi
    printf '%s\n' "$timed_output"
    if ! grep -qxF "timed bind round trip: 47" <<<"$timed_output"; then
        echo "demo: the timed bind program did not report \"timed bind round trip: 47\"" >&2
        exit 1
    fi

# Check Rust formatting without writing. Separate from `just fmt`, which owns
# the connective tissue (prim) and does not touch Rust.
# ADR-0008 decision 11 names `cargo fmt --all --check` in the merge gate; until
# issue #182 it sat in no recipe, so the gate a contributor runs did not enforce
# it. Run `cargo fmt --all` to repair what this reports.
fmt-check:
    #!/usr/bin/env bash
    set -euo pipefail
    if [ -f Cargo.toml ]; then
        cargo fmt --all --check
    else
        echo "fmt-check: no Rust workspace yet — see docs/ROADMAP.md (epic E0)."
    fi

# Lint the Rust workspace the way CI does (.github/workflows/ci.yml).
#
# Part of the local gate rather than CI's alone: some guards are enforced by a
# clippy lint and by nothing else. `crates/ridl-diff` denies
# `clippy::match_wildcard_for_single_variants` on the three matches over
# `Category`, because a new variant swept into a wildcard arm — the arm rustc's
# own `help:` text proposes — compiles and passes the whole test suite
# (ADR-0008 decision 21). A gate that runs `cargo test` and not `cargo clippy`
# does not enforce that guard at all.
lint:
    #!/usr/bin/env bash
    set -euo pipefail
    if [ -f Cargo.toml ]; then
        cargo clippy --workspace --all-targets -- -D warnings
        # As in `just test`: the workspace resolves `ridl-rt` with default
        # features, so its feature-gated modules are otherwise never linted.
        cargo clippy -p ridl-rt --all-features --all-targets -- -D warnings
        # Build only the library: dev-dependencies otherwise unify ridl-rt/debug.
        cargo clippy --locked -p ridl-loopback --no-default-features --features node --lib -- -D warnings
        cargo clippy -p ridl-loopback --no-default-features --features node --all-targets -- -D warnings
        cargo clippy -p ridl-loopback --features debug --all-targets -- -D warnings
        cargo clippy -p ridl-rt-conformance --features debug --all-targets -- -D warnings
        # As in `just test`: the workspace build leaves the `tokio` feature of
        # `ridl-rt-timed` off, and the `no_std` core is linted on its own.
        cargo clippy -p ridl-rt-timed --no-default-features --all-targets -- -D warnings
        cargo clippy -p ridl-rt-timed --all-features --all-targets -- -D warnings
        # As in `just test`: no workspace member turns on the `descriptor`
        # feature of `ridl-transport-ws`.
        cargo clippy -p ridl-transport-ws --features descriptor --all-targets -- -D warnings
    else
        echo "lint: no Rust workspace yet — see docs/ROADMAP.md (epic E0)."
    fi

# Build the mdBook docs as a gate member. `just book` serves the book and is for
# reading it; this recipe builds it and is for failing on it. Until this recipe
# existed the only place that check ran was CI, so it could not be run before
# pushing.
#
# What it catches is less than "the book compiles", and the difference matters.
# Measured against mdBook 0.4.52 on this book, `mdbook build` exits non-zero on
# a SUMMARY.md mdBook cannot parse (a suffix chapter followed by a list, for
# one) and on a missing SUMMARY.md. It exits 0 on a chapter file that does not
# exist, on a broken `{{#include}}` (an ERROR line, then exit 0), on a
# SUMMARY.md holding no list items, on one that is not a summary at all, and on
# bad nesting. This recipe adds checks for the first two of those, and a third
# for an include by anchor that does not resolve, described below. So it is a
# SUMMARY.md parse check plus those three checks, not a proof that the
# rendered book is whole.
#
# It builds a copy, because `mdbook build` writes into its own source: a
# SUMMARY.md naming a chapter file that does not exist makes mdBook **create
# that file** in `docs/book/` and exit 0. A check that mutates the tree it is
# checking is not a check. Copying into a temporary directory keeps the
# repository read-only for the duration. `just book` still writes ./book, which
# is gitignored. The recipe detects the created file by comparing the copy's
# file list taken right after the copy, before the build runs, against the
# copy's file list taken after the build: a file present only in the second
# list is one mdBook created. It reads the tree's `docs/`, and the `.rs` and
# `.ridl` sources under `examples/`, once, to make the copy, and never again, so
# a change to the tree while the build runs cannot affect the result.
#
# The whole of `docs/` is copied, not `docs/book` alone. The eight "Language
# reference" chapters are thin wrappers that `{{#include}}` a normative document
# from `docs/specification/`, so a copy holding only `docs/book` would break
# every one of those includes and check a book no reader ever sees. `docs/` is
# about a megabyte; copying it is cheaper than maintaining a list of the
# directories includes are allowed to reach. A chapter may also include a
# source from `examples/` by anchor, so that the code it shows is the code
# `just demo` builds; the recipe copies every `.rs` and `.ridl` file under
# `examples/`, and nothing under a `target/`, a `generated/`, a
# `generated-corpus/`, a `generated-shapes/` or a `generated-nested/`
# directory, which hold build output and the generated crates.
#
# **mdBook exits 0 on a broken `{{#include}}`.** It logs `ERROR Error updating
# ...`, leaves the directive in the page as literal text, renders the rest, and
# reports success. `mdbook build` alone therefore cannot see that failure, so
# checks 1 and 2 below run to catch it. Check 3 catches the other failure this
# recipe exists for: the chapter file mdBook creates when SUMMARY.md names one
# that does not exist, described above. **mdBook also exits 0, and logs
# nothing, on an include by anchor that does not resolve**: an anchor the file
# does not have renders an empty block, and an anchor with no `ANCHOR_END`
# renders the rest of the file. Check 4 catches that. Any one of the four
# checks that fails fails the recipe:
#
# 1. mdBook's stderr carries no `ERROR`. This catches every preprocessor
#    failure, not only a missing include, and it is not anchored to the start of
#    a line so a change to the log prefix does not silently disarm it.
# 2. No mdBook directive (`{{#...}}`) survives into the rendered output. This one
#    depends on no log format at all — it inspects the artifact — which matters
#    because the mdBook version is not pinned (issue #191). A page that ever
#    needs to show this syntax literally will trip it; that is a deliberate
#    change, and the author can escape the directive as `\{{#...}}` and adjust
#    this check with it.
# 3. Every file in the copy after the build was already there before it. It
#    compares every file, not only `.md` files, so it also catches anything
#    else a future mdBook version creates there, not only a missing chapter.
# 4. Every `{{#include <path>:<anchor>}}` in `docs/book` names a file that
#    holds both `ANCHOR: <anchor>` and `ANCHOR_END: <anchor>`. An include by
#    line numbers (`:10`, `:10:20`) is not an anchor and is not checked here.
#
# The fixture below verifies all four checks independently: a chapter that
# includes a file that does not exist, for check 1; a chapter carrying a
# directive mdBook does not recognise, for check 2 (mdBook logs no `ERROR` for
# this one, so check 1 cannot also catch it); a chapter SUMMARY.md names
# but that has no file, both at the top level and nested in a subdirectory,
# for check 3; and an include naming an anchor the file does not have, and one
# naming an anchor with no `ANCHOR_END`, for check 4.
#
# The mdBook guard is deliberate. Making this a `build` dependency makes mdBook
# a hard requirement for every local build, and a missing binary would otherwise
# fail with exit 127 and no explanation (the reasoning that put a
# `command -v rustup` guard on `wasm-check`). The build is a small fraction of a
# second on this book, and `./bootstrap` names mdBook among the tools the gate
# requires.
#
# Given no argument, the recipe runs its fixture first, then the gate over
# this repository. Given a directory, it runs the gate alone, over the book
# at that path. That second form is what the fixture invokes as a child
# process, and it is what stops the fixture from running itself again.
book-check root="":
    #!/usr/bin/env bash
    set -euo pipefail
    if ! command -v mdbook >/dev/null 2>&1; then
        echo "book-check: mdbook is required to build the docs book." >&2
        echo "book-check: install it with 'cargo install mdbook --locked'," >&2
        echo "book-check: or from https://github.com/rust-lang/mdBook/releases." >&2
        exit 1
    fi
    # The gate over the book whose book.toml and docs/ sit in $1. A subshell,
    # so its trap removes its own scratch tree when it returns.
    run_gate() (
        scratch="$(mktemp -d)"
        trap 'rm -rf "$scratch"' EXIT
        cp "$1/book.toml" "$scratch/"
        cp -R "$1/docs" "$scratch/docs"
        # A chapter may include a source from examples/ by anchor, so the
        # code it shows is the code `just demo` builds. Copy the `.rs` and
        # `.ridl` sources too, and nothing else from examples/: no build
        # output, no generated crates.
        if [ -d "$1/examples" ]; then
            (cd "$1" && find examples \( -name '*.rs' -o -name '*.ridl' \) -not -path '*/target/*' -not -path '*/generated/*' -not -path '*/generated-corpus/*' -not -path '*/generated-shapes/*' -not -path '*/generated-nested/*') |
                while IFS= read -r source; do
                    mkdir -p "$scratch/$(dirname "$source")"
                    cp "$1/$source" "$scratch/$source"
                done
        fi
        root_docs="$scratch/root-docs.txt"
        (cd "$scratch/docs" && find . -type f | LC_ALL=C sort) >"$root_docs"
        if ! mdbook build "$scratch" 2>"$scratch/mdbook.err"; then
            cat "$scratch/mdbook.err" >&2
            exit 1
        fi
        cat "$scratch/mdbook.err" >&2
        if grep -q 'ERROR' "$scratch/mdbook.err"; then
            echo "book-check: mdBook reported the error above and still exited 0." >&2
            exit 1
        fi
        if grep -rq '{{{{#' "$scratch/book"; then
            echo "book-check: an mdBook directive survived into the rendered output," >&2
            echo "book-check: which means it was not resolved:" >&2
            grep -rho '{{{{#[^}]*}}' "$scratch/book" | sort -u >&2
            exit 1
        fi
        scratch_docs="$scratch/scratch-docs.txt"
        (cd "$scratch/docs" && find . -type f | LC_ALL=C sort) >"$scratch_docs"
        created="$scratch/created-docs.txt"
        comm -13 "$root_docs" "$scratch_docs" >"$created"
        if [ -s "$created" ]; then
            echo "book-check: mdBook created a file SUMMARY.md names but the tree does not have:" >&2
            sed 's#^\./#docs/#' "$created" >&2
            exit 1
        fi
        # Check 4: an include by anchor resolves to a whole anchor pair.
        # mdBook renders an empty block, or the rest of the file, and logs
        # nothing, so checks 1 to 3 cannot see it.
        unanchored="$scratch/unanchored.txt"
        : >"$unanchored"
        { grep -roE '[{][{]#include [^}]+[}][}]' "$scratch/docs/book" || true; } |
            while IFS= read -r hit; do
                chapter="${hit%%:*}"
                argument="$(printf '%s\n' "${hit#*:}" | sed -E 's/^[{][{]#include +//; s/ *[}][}]$//')"
                case "$argument" in
                    *:*) ;;
                    *) continue ;;
                esac
                path="${argument%%:*}"
                anchor="${argument#*:}"
                # A line range (`:10`, `:10:20`, `::20`) is not an anchor.
                if printf '%s\n' "$anchor" | grep -qE '^[0-9]*(:[0-9]*)?$'; then
                    continue
                fi
                source="$(dirname "$chapter")/$path"
                # A file that does not exist is check 1's to report.
                [ -f "$source" ] || continue
                if ! grep -qE "ANCHOR:[[:space:]]*${anchor}([^A-Za-z0-9_-]|$)" "$source" ||
                    ! grep -qE "ANCHOR_END:[[:space:]]*${anchor}([^A-Za-z0-9_-]|$)" "$source"; then
                    printf '%s: %s: anchor %s\n' "${chapter#"$scratch"/}" "$path" "$anchor" >>"$unanchored"
                fi
            done
        if [ -s "$unanchored" ]; then
            echo "book-check: an include names an anchor its file does not open with ANCHOR and close with ANCHOR_END:" >&2
            cat "$unanchored" >&2
            exit 1
        fi
    )
    # The fixture. It builds books of its own and runs this recipe over each
    # as a child process, given a root, which is the form that runs the gate
    # and nothing else. It runs no git command, so the git environment a hook
    # exports does not reach it. Fifteen cases:
    #
    # 1. A whole book, whose chapters all exist. The gate has to pass.
    # 2. A chapter that includes a file that does not exist. mdBook logs an
    #    `ERROR` line and leaves the directive as literal text; the gate has
    #    to fail and report the logged error (check 1).
    # 3. A chapter carrying a directive mdBook does not recognise. mdBook
    #    leaves it as literal text too, but logs no `ERROR`, so this pins
    #    check 2 on its own: the gate has to fail and report the surviving
    #    directive.
    # 4. The book from case 1, with a SUMMARY.md that also names a chapter
    #    file that does not exist, once at the top level and once nested in a
    #    subdirectory. The gate has to fail, name both files, and leave the
    #    tree unchanged (check 3).
    # 5. The book from case 1 again, built with a stand-in `mdbook` that
    #    deletes a tree file and then runs the real mdbook. The gate has to
    #    pass, because the pre-build file list check 3 compares against comes
    #    from the copy, not from reading the tree again after the build.
    # 6. A chapter that includes a Rust source from examples/ by anchor. The
    #    gate has to pass, because it copies the examples/ sources beside
    #    docs/.
    # 7. The book from case 6, with a chapter that includes an anchor the
    #    source does not have. mdBook renders an empty block and logs nothing;
    #    the gate has to fail and name the chapter, the path and the anchor
    #    (check 4).
    # 8. The book from case 6, with a source whose anchor has no
    #    `ANCHOR_END`. mdBook renders the rest of the file and logs nothing;
    #    the gate has to fail and name the anchor (check 4).
    # 9. The book from case 6, with a `.rs` under examples/'s `target/`, one
    #    under its `generated/`, one under its `generated-corpus/` and one
    #    under its `generated-shapes/`, each a symbolic link to a file that
    #    does not exist. Copying any one fails, so the gate has to pass, which
    #    pins that the copy leaves the four directories out.
    # 10. The book from case 6, with a source that closes the anchor with
    #     `ANCHOR_END` but never opens it with `ANCHOR`. The gate has to fail
    #     and name the anchor (check 4).
    # 11. The book from case 6, with a source whose only anchor is `part-x`
    #     while the chapter includes `part`. `part` is a prefix of `part-x`,
    #     not the same name, so the gate has to fail and name the anchor
    #     (check 4).
    # 12. The book from case 6, with a chapter that includes a line range of
    #     the Rust source (`:1:2`), the whole Rust source, and an anchor of a
    #     `.ridl` source under examples/. The gate has to pass: a line range
    #     and a whole-file include name no anchor, and the copy carries the
    #     `.ridl` source.
    # 13. The book from case 1, built with a stand-in `mdbook` that creates a
    #     file that is not Markdown under the copy's docs/ and then runs the
    #     real mdbook. The gate has to fail and name the file, which pins that
    #     check 3 compares every file and not only `.md` files.
    # 14. Cases 2 and 3 again, with their detail lines asserted: the gate has
    #     to print mdBook's own log of the broken include, and the text of the
    #     surviving directive, and not only its fixed summary line.
    # 15. The book from case 1, built with a stand-in `mdbook` that logs an
    #     `ERROR` line other than the include-update one and exits 0. The gate
    #     has to fail, which pins that check 1 reads every `ERROR` line.
    fixtures() (
        work="$(mktemp -d)"
        trap 'rm -rf "$work"' EXIT
        run="$work/run"

        # Case 1: a whole book.
        book="$work/fixture"
        mkdir -p "$book/docs/book"
        printf '%s\n' '[book]' 'title = "fixture"' 'src = "docs/book"' > "$book/book.toml"
        printf '%s\n' '# Summary' '' '- [Present](present.md)' > "$book/docs/book/SUMMARY.md"
        printf '%s\n' '# Present' > "$book/docs/book/present.md"
        if ! "{{just_executable()}}" book-check "$book" >"$run" 2>&1; then
            echo "book-check: the gate did not pass over a fixture book whose chapters all exist:" >&2
            cat "$run" >&2
            exit 1
        fi

        # Case 2: a chapter that includes a file that does not exist.
        broken="$work/broken"
        mkdir -p "$broken/docs/book"
        printf '%s\n' '[book]' 'title = "broken"' 'src = "docs/book"' > "$broken/book.toml"
        printf '%s\n' '# Summary' '' '- [Broken](broken.md)' > "$broken/docs/book/SUMMARY.md"
        printf '%s\n' '# Broken' '' '{{{{#include missing-target.md}}' > "$broken/docs/book/broken.md"
        if "{{just_executable()}}" book-check "$broken" >"$run" 2>&1; then
            echo "book-check: the gate returned 0 over a fixture whose chapter includes a file that does not exist:" >&2
            cat "$run" >&2
            exit 1
        fi
        if ! grep -q 'mdBook reported the error above' "$run"; then
            echo "book-check: the gate did not report the broken include's logged error:" >&2
            cat "$run" >&2
            exit 1
        fi
        # Case 14, first half: the log itself is printed, not only the summary.
        if ! grep -q 'missing-target.md' "$run"; then
            echo "book-check: the gate did not print mdBook's log of the broken include:" >&2
            cat "$run" >&2
            exit 1
        fi

        # Case 3: a chapter carrying a directive mdBook does not recognise.
        # mdBook logs no `ERROR` for this one, so it pins check 2 on its own.
        unresolved="$work/unresolved"
        mkdir -p "$unresolved/docs/book"
        printf '%s\n' '[book]' 'title = "unresolved"' 'src = "docs/book"' > "$unresolved/book.toml"
        printf '%s\n' '# Summary' '' '- [Unresolved](unresolved.md)' > "$unresolved/docs/book/SUMMARY.md"
        printf '%s\n' '# Unresolved' '' '{{{{#nosuchdirective foo}}' > "$unresolved/docs/book/unresolved.md"
        if "{{just_executable()}}" book-check "$unresolved" >"$run" 2>&1; then
            echo "book-check: the gate returned 0 over a fixture whose chapter carries a directive mdBook does not recognise:" >&2
            cat "$run" >&2
            exit 1
        fi
        if grep -q 'mdBook reported the error above' "$run"; then
            echo "book-check: the gate reported a logged error where mdBook logged none, so this case no longer pins check 2 on its own:" >&2
            cat "$run" >&2
            exit 1
        fi
        if ! grep -q 'directive survived into the rendered output' "$run"; then
            echo "book-check: the gate did not report the surviving directive:" >&2
            cat "$run" >&2
            exit 1
        fi
        # Case 14, second half: the directive's own text is listed.
        if ! grep -q 'nosuchdirective foo' "$run"; then
            echo "book-check: the gate did not list the text of the surviving directive:" >&2
            cat "$run" >&2
            exit 1
        fi

        # Case 4: SUMMARY.md names chapter files that do not exist, one at
        # the top level and one nested in a subdirectory.
        printf '%s\n' '- [Ghost](ghost.md)' '- [Nested ghost](sub/nested.md)' >> "$book/docs/book/SUMMARY.md"
        if "{{just_executable()}}" book-check "$book" >"$run" 2>&1; then
            echo "book-check: the gate returned 0 over a fixture whose SUMMARY.md names chapter files that do not exist:" >&2
            cat "$run" >&2
            exit 1
        fi
        # Built from $d rather than written out, because this file is itself
        # scanned by doc-path-check: a literal docs/… string that resolves
        # nowhere would be reported against this recipe's own line.
        d=docs
        if ! grep -qx "$d/book/ghost.md" "$run"; then
            echo "book-check: the gate did not name the top-level chapter file its fixture is missing:" >&2
            cat "$run" >&2
            exit 1
        fi
        if ! grep -qx "$d/book/sub/nested.md" "$run"; then
            echo "book-check: the gate did not name the nested chapter file its fixture is missing:" >&2
            cat "$run" >&2
            exit 1
        fi
        if [ -e "$book/docs/book/ghost.md" ] || [ -e "$book/docs/book/sub/nested.md" ]; then
            echo "book-check: the gate wrote into the tree it was checking." >&2
            exit 1
        fi

        # Case 5: the tree loses a file while the build runs, after the copy
        # is made. This pins the fix that takes the pre-build file list from
        # the copy instead of re-reading the tree: reading the tree again
        # after the build would see the file gone and wrongly report it as
        # one mdBook created. A stand-in `mdbook`, placed first on PATH,
        # removes the file from the tree and then runs the real mdbook.
        race="$work/race"
        mkdir -p "$race/docs/book"
        printf '%s\n' '[book]' 'title = "race"' 'src = "docs/book"' > "$race/book.toml"
        printf '%s\n' '# Summary' '' '- [Present](present.md)' > "$race/docs/book/SUMMARY.md"
        printf '%s\n' '# Present' > "$race/docs/book/present.md"
        real_mdbook="$(command -v mdbook)"
        stand_in="$work/bin"
        mkdir -p "$stand_in"
        printf '%s\n' \
            '#!/usr/bin/env bash' \
            "rm -f '$race/docs/book/present.md'" \
            "exec '$real_mdbook' \"\$@\"" \
            > "$stand_in/mdbook"
        chmod +x "$stand_in/mdbook"
        if ! PATH="$stand_in:$PATH" "{{just_executable()}}" book-check "$race" >"$run" 2>&1; then
            echo "book-check: the gate reported a file the tree lost during the build as one mdBook created, so it read the tree again after the build instead of using the pre-build copy:" >&2
            cat "$run" >&2
            exit 1
        fi

        # Case 6: a chapter that includes a Rust source from examples/ by
        # anchor. The gate copies only docs/ and the examples/ sources, so this
        # pins the second copy: without it mdBook logs an `ERROR` for the
        # missing file, and the gate fails.
        example="$work/example"
        mkdir -p "$example/docs/book" "$example/examples/demo/src"
        printf '%s\n' '[book]' 'title = "example"' 'src = "docs/book"' > "$example/book.toml"
        printf '%s\n' '# Summary' '' '- [Example](example.md)' > "$example/docs/book/SUMMARY.md"
        printf '%s\n' '# Example' '' '```rust' '{{{{#include ../../examples/demo/src/main.rs:part}}' '```' > "$example/docs/book/example.md"
        printf '%s\n' 'fn main() {' '    // ANCHOR: part' '    let shown = 1;' '    // ANCHOR_END: part' '}' > "$example/examples/demo/src/main.rs"
        if ! "{{just_executable()}}" book-check "$example" >"$run" 2>&1; then
            echo "book-check: the gate did not pass over a fixture whose chapter includes a source from examples/:" >&2
            cat "$run" >&2
            exit 1
        fi

        # Case 7: an include naming an anchor the source does not have.
        printf '%s\n' '# Example' '' '```rust' '{{{{#include ../../examples/demo/src/main.rs:absent}}' '```' > "$example/docs/book/example.md"
        if "{{just_executable()}}" book-check "$example" >"$run" 2>&1; then
            echo "book-check: the gate returned 0 over a fixture whose chapter includes an anchor its source does not have:" >&2
            cat "$run" >&2
            exit 1
        fi
        if ! grep -q 'example.md: ../../examples/demo/src/main.rs: anchor absent$' "$run"; then
            echo "book-check: the gate did not name the chapter, the path and the anchor that does not resolve:" >&2
            cat "$run" >&2
            exit 1
        fi

        # Case 8: an anchor with no ANCHOR_END.
        printf '%s\n' '# Example' '' '```rust' '{{{{#include ../../examples/demo/src/main.rs:part}}' '```' > "$example/docs/book/example.md"
        printf '%s\n' 'fn main() {' '    // ANCHOR: part' '    let shown = 1;' '}' > "$example/examples/demo/src/main.rs"
        if "{{just_executable()}}" book-check "$example" >"$run" 2>&1; then
            echo "book-check: the gate returned 0 over a fixture whose source opens an anchor and never closes it:" >&2
            cat "$run" >&2
            exit 1
        fi
        if ! grep -q 'anchor part$' "$run"; then
            echo "book-check: the gate did not name the anchor that has no ANCHOR_END:" >&2
            cat "$run" >&2
            exit 1
        fi

        # Case 9: the copy leaves target/, generated/, generated-corpus/,
        # generated-shapes/ and generated-nested/ out. A symbolic link to a file that does not exist cannot be copied,
        # so the gate fails if the copy reaches any one of them.
        printf '%s\n' 'fn main() {' '    // ANCHOR: part' '    let shown = 1;' '    // ANCHOR_END: part' '}' > "$example/examples/demo/src/main.rs"
        mkdir -p "$example/examples/demo/target/debug" "$example/examples/demo/generated" \
            "$example/examples/demo/generated-corpus" "$example/examples/demo/generated-shapes" \
            "$example/examples/demo/generated-nested"
        ln -s "$work/nowhere.rs" "$example/examples/demo/target/debug/build.rs"
        ln -s "$work/nowhere.rs" "$example/examples/demo/generated/lib.rs"
        ln -s "$work/nowhere.rs" "$example/examples/demo/generated-corpus/lib.rs"
        ln -s "$work/nowhere.rs" "$example/examples/demo/generated-shapes/lib.rs"
        ln -s "$work/nowhere.rs" "$example/examples/demo/generated-nested/lib.rs"
        if ! "{{just_executable()}}" book-check "$example" >"$run" 2>&1; then
            echo "book-check: the gate did not pass over a fixture whose examples/ holds a target/, a generated/, a generated-corpus/, a generated-shapes/ and a generated-nested/ directory, so it copied one of them:" >&2
            cat "$run" >&2
            exit 1
        fi

        # Case 10: an anchor closed with ANCHOR_END and never opened.
        printf '%s\n' 'fn main() {' '    let shown = 1;' '    // ANCHOR_END: part' '}' > "$example/examples/demo/src/main.rs"
        if "{{just_executable()}}" book-check "$example" >"$run" 2>&1; then
            echo "book-check: the gate returned 0 over a fixture whose source closes an anchor it never opens:" >&2
            cat "$run" >&2
            exit 1
        fi
        if ! grep -q 'anchor part$' "$run"; then
            echo "book-check: the gate did not name the anchor that has no ANCHOR:" >&2
            cat "$run" >&2
            exit 1
        fi

        # Case 11: the source has only an anchor whose name starts with the
        # included name.
        printf '%s\n' 'fn main() {' '    // ANCHOR: part-x' '    let shown = 1;' '    // ANCHOR_END: part-x' '}' > "$example/examples/demo/src/main.rs"
        if "{{just_executable()}}" book-check "$example" >"$run" 2>&1; then
            echo "book-check: the gate returned 0 over a fixture whose chapter includes an anchor that only prefixes the source's anchor:" >&2
            cat "$run" >&2
            exit 1
        fi
        if ! grep -q 'anchor part$' "$run"; then
            echo "book-check: the gate did not name the anchor that only prefixes the source's anchor:" >&2
            cat "$run" >&2
            exit 1
        fi

        # Case 12: a line range, a whole file, and a `.ridl` anchor.
        printf '%s\n' 'fn main() {' '    // ANCHOR: part' '    let shown = 1;' '    // ANCHOR_END: part' '}' > "$example/examples/demo/src/main.rs"
        printf '%s\n' '// ANCHOR: schema' 'package demo' '// ANCHOR_END: schema' > "$example/examples/demo/demo.ridl"
        printf '%s\n' '# Example' '' \
            '```rust' '{{{{#include ../../examples/demo/src/main.rs:1:2}}' '```' '' \
            '```rust' '{{{{#include ../../examples/demo/src/main.rs}}' '```' '' \
            '```text' '{{{{#include ../../examples/demo/demo.ridl:schema}}' '```' \
            > "$example/docs/book/example.md"
        if ! "{{just_executable()}}" book-check "$example" >"$run" 2>&1; then
            echo "book-check: the gate did not pass over a fixture whose chapter includes a line range, a whole file and a .ridl anchor:" >&2
            cat "$run" >&2
            exit 1
        fi

        # Cases 13 and 15: a stand-in `mdbook`, placed first on PATH, adds to
        # the build and then runs the real mdbook. $2 is the directory given
        # to `mdbook build`, which is the gate's copy of the book.
        for variant in file error; do
            standin_book="$work/standin-$variant"
            mkdir -p "$standin_book/docs/book"
            printf '%s\n' '[book]' 'title = "standin"' 'src = "docs/book"' > "$standin_book/book.toml"
            printf '%s\n' '# Summary' '' '- [Present](present.md)' > "$standin_book/docs/book/SUMMARY.md"
            printf '%s\n' '# Present' > "$standin_book/docs/book/present.md"
            standin_bin="$work/bin-$variant"
            mkdir -p "$standin_bin"
            if [ "$variant" = file ]; then
                action='touch "$2/docs/created-by-mdbook.txt"'
            else
                action='echo "ERROR a failure that is not an include update" >&2'
            fi
            printf '%s\n' \
                '#!/usr/bin/env bash' \
                "$action" \
                "exec '$real_mdbook' \"\$@\"" \
                > "$standin_bin/mdbook"
            chmod +x "$standin_bin/mdbook"
            if PATH="$standin_bin:$PATH" "{{just_executable()}}" book-check "$standin_book" >"$run" 2>&1; then
                echo "book-check: the gate returned 0 over a build that added a $variant case:" >&2
                cat "$run" >&2
                exit 1
            fi
            if [ "$variant" = file ]; then
                expected_report="$d/created-by-mdbook.txt"
            else
                expected_report="mdBook reported the error above"
            fi
            if ! grep -q -- "$expected_report" "$run"; then
                echo "book-check: the gate did not report the $variant case with '$expected_report':" >&2
                cat "$run" >&2
                exit 1
            fi
        done
    )
    # One call site, so the fixture above and the real run take the same line.
    root=.
    if [ -n "{{root}}" ]; then
        root="{{root}}"
    else
        fixtures
    fi
    run_gate "$root"

# Check that every relative Markdown link resolves.
#
# `book-check` cannot do this. mdBook exits 0 on an unresolved relative link, so
# two links to a reference that had been renamed survived in the book until they
# were found by hand. This resolves each link against the directory of the file
# that writes it, over every tracked `.md` — the book, the specifications, the
# ADRs, and the repository's own front matter alike.
#
# Fenced blocks and inline code spans are stripped first. A fence opens at three
# or more backticks or tildes, indented by at most three spaces, and closes only
# at a fence of the same character that is at least as long and has no info
# string, as in CommonMark. So a four-backtick fence can quote a Markdown file
# that holds three-backtick fences. A trailing carriage return is ignored. Not
# every CommonMark case is followed; among those that are not, a fence inside a
# block quote or on a list item's own line is read as text. A code span
# such as `element[](min..max)` is documentation of another language's syntax,
# not a link. External schemes and bare anchors are skipped; an anchor on a real
# path is trimmed, so the file is checked and the fragment is not.
#
# Before the scan, the recipe runs the extraction over a built-in sample that
# exercises each rule above (nesting, a longer closer, an info string, the other
# fence character, zero to four spaces of indentation, fewer than three
# backticks, trailing blanks and a carriage return) and fails unless exactly the
# expected links come out.
#
# Given no argument, the gate runs over the repository this justfile is in, and
# runs its own fixtures first, because a gate that cannot be shown to fail is
# not a gate. Given a directory, it runs over the repository there and runs no
# fixture: that is the form the fixtures invoke as a child process, and it is
# what stops the recursion.
link-check root="":
    #!/usr/bin/env bash
    set -euo pipefail
    # Read the file first and separately from parsing it for links, so a read
    # failure (permission denied, or the file no longer exists) cannot look
    # like "this file cites no links." `-e ''` matches every line of a
    # readable file; `-I` treats a binary file the same as no match, so only a
    # genuine read error exits above 1.
    extract_links() {
        local rq_status=0
        grep -Iq -e '' "$1" >/dev/null 2>&1 || rq_status=$?
        if [ "$rq_status" -gt 1 ]; then
            return 1
        fi
        awk '{
                line = $0; sub(/\r$/, "", line); sub(/^(   |  | )/, "", line)
                if (line !~ /^(```|~~~)/) { if (!f) print; next }
                c = substr(line, 1, 1); n = 0
                while (substr(line, n + 1, 1) == c) n++
                if (!f) { f = 1; fc = c; fn = n; next }
                if (c == fc && n >= fn && substr(line, n + 1) ~ /^[ \t]*$/) f = 0
            }' "$1" \
            | sed -E 's/`[^`]*`//g' \
            | grep -oE '\]\([^)]+\)' \
            | sed -E 's/^\]\(//; s/\)$//' \
            | grep -vE '^(https?:|mailto:|#)' \
            | sed -E 's/#.*$//' \
            | grep -v '^$' || true
    }
    # Report every extracted link that does not resolve under $1, over the
    # file list on stdin. Returns 1 when any did not resolve, or when a file
    # could not be read, and 0 only when every link resolved.
    scan_links() {
        local root="$1" broken=0 file dir target targets
        while IFS= read -r file; do
            if ! targets="$(extract_links "$root/$file")"; then
                echo "link-check: cannot read '$file'." >&2
                return 1
            fi
            dir="$(dirname "$file")"
            if [ -n "$targets" ]; then
                while IFS= read -r target; do
                    [ -e "$root/$dir/$target" ] && continue
                    echo "link-check: $file -> $target" >&2
                    broken=$((broken + 1))
                done <<<"$targets"
            fi
        done
        if [ "$broken" -ne 0 ]; then
            echo "link-check: $broken link(s) above do not resolve." >&2
            return 1
        fi
        return 0
    }
    # A git call that ignores an inherited git environment.
    #
    # This recipe runs from inside a git hook: the pre-push hook invokes `just
    # pre-push`, and a hook exports GIT_DIR. Under that environment `git -C <dir>`
    # changes directory but still reads and writes the repository GIT_DIR names,
    # so the fixture below would build its repository in this one's index rather
    # than its own. Clearing the inherited variables makes every call here act
    # on the directory it is given.
    git_at() {
        env -u GIT_DIR -u GIT_INDEX_FILE -u GIT_WORK_TREE -u GIT_OBJECT_DIRECTORY \
            -u GIT_COMMON_DIR -u GIT_NAMESPACE -u GIT_ALTERNATE_OBJECT_DIRECTORIES \
            git -C "$@"
    }
    # `core.quotePath` is on by default, and it spells a path holding a byte
    # outside ASCII as e.g. "na\303\257ve.md" rather than the bytes as they
    # are on disk. Under that default the pathspec-filtered listing below and
    # the whole-listing-plus-suffix-match expectation would disagree on any
    # such file, and the gate would fail on a file with no broken link at
    # all.
    list_files() {
        git_at "$1" -c core.quotePath=false ls-files "${@:2}"
    }
    # The gate itself, over the repository at $1: every tracked `.md` file has
    # to resolve every relative link it writes.
    run_gate() (
        cd "$1"
        if ! files="$(list_files . '*.md')"; then
            echo "link-check: git ls-files failed; the file list cannot be trusted." >&2
            exit 1
        fi
        # The scanned list has to be exactly the tracked `.md` files. The
        # expectation is derived from the whole listing and a suffix match
        # done in this shell, rather than trusted from the pathspec the call
        # above used, so a `git ls-files` that silently returns less — an
        # empty listing, or an invalid flag accepted without error — cannot
        # pass having checked nothing.
        if ! all_files="$(list_files .)"; then
            echo "link-check: git ls-files failed; the file list cannot be trusted." >&2
            exit 1
        fi
        expected="$(printf '%s\n' "$all_files" | grep -E '\.md$' || true)"
        if [ -z "$expected" ]; then
            echo "link-check: no tracked Markdown files were found; the file list cannot be trusted." >&2
            exit 1
        fi
        if [ "$files" != "$expected" ]; then
            echo "link-check: the file list is not every tracked '*.md' file." >&2
            echo "link-check: '<' would be scanned and should not be; '>' should be and would not:" >&2
            diff <(printf '%s\n' "$files") <(printf '%s\n' "$expected") >&2 || true
            exit 1
        fi
        tracked="$(printf '%s\n' "$files" | grep -c . || true)"
        printf '%s\n' "$files" | scan_links .
        echo "link-check: every relative Markdown link resolves, over $tracked tracked file(s)."
    )
    # The fixtures. Each one builds a case the gate has to pass or fail and
    # fails this recipe when the gate does not. They run in a subshell, so the
    # temporary tree and the git environment set below go no further.
    fixtures() (
        work="$(mktemp -d)"
        trap 'rm -rf "$work"' EXIT
        # The extraction half, unchanged from before this fix: the fence
        # rules the awk script implements.
        sample="$work/sample"
        printf '%s\n' '[a](before.md)' '````markdown' '```rsdl' '[b](nested.md)' '```' '````' \
            ' ```text' '[c](one-space.md)' ' ```' '   ```text' '[d](three-spaces.md)' '   ```' \
            '    ```' '[e](four-spaces.md)' \
            '~~~' '[f](tilde.md)' '```' '[g](tilde-still.md)' '~~~' \
            '````' '```' '[h](short-closer.md)' '`````' '[i](long-closer.md)' \
            $'```crlf\r' $'[j](crlf.md)\r' $'```\r' \
            '```' '[k](info.md)' '```text' '[l](info-still.md)' $'```  \t' '[m](trailing.md)' \
            '``' '[n](two-backticks.md)' \
            '[z](after.md)' > "$sample"
        expected="before.md four-spaces.md long-closer.md trailing.md two-backticks.md after.md "
        if [ "$(extract_links "$sample" | tr '\n' ' ')" != "$expected" ]; then
            echo "link-check: the fence rules no longer give the expected links on the built-in sample:" >&2
            extract_links "$sample" >&2
            exit 1
        fi
        # A file the list names but cannot be read fails the scan rather than
        # being treated as "no links": a read failure and an empty result must
        # not look the same.
        report="$work/report"
        if printf '%s\n' missing.md | scan_links "$work" 2>"$report" \
            || ! grep -q -- "cannot read 'missing.md'" "$report"; then
            echo "link-check: the scan no longer fails on a file it cannot read:" >&2
            cat "$report" >&2
            exit 1
        fi
        # From here on the fixtures use git, and they run under a git
        # environment that names a repository of their own. That is what the
        # clearing in git_at is for, and it is pinned here: without it every
        # call below acts on the decoy rather than on the directory it is
        # given, the listings come back empty and the assertions below fail.
        # It also keeps a call that escapes the clearing away from this
        # repository, which is the accident that has to be made impossible —
        # `just pre-push` runs from the pre-push hook, so an inherited
        # GIT_DIR here is this repository's own.
        decoy="$work/decoy"
        mkdir -p "$decoy"
        # The environment is set before the decoy repository is created, not
        # after, so that the call creating it is covered as well: without the
        # clearing that call reads GIT_DIR, and GIT_DIR has to name the decoy
        # by then rather than this repository.
        export GIT_DIR="$decoy/.git" GIT_WORK_TREE="$decoy"
        git_at "$decoy" -c init.defaultBranch=main -c init.templateDir= init -q
        # A tracked file holding a byte outside ASCII must come back from
        # `list_files` in the spelling it has on disk, not `core.quotePath`'s
        # escaped form — otherwise the pathspec-filtered listing and the
        # whole-listing-plus-suffix-match expectation in `run_gate` disagree
        # on that file and the gate fails it having found no broken link. The
        # repository needs no commit, because git lists the index. Run under
        # the hostile GIT_DIR set above, so a clearing that regresses fails
        # this assertion rather than passing it against the decoy.
        quoting="$work/quoting"
        mkdir -p "$quoting"
        git_at "$quoting" -c init.defaultBranch=main -c init.templateDir= init -q
        name="na$(printf '\303\257')ve.md"
        printf 'no link is cited here\n' > "$quoting/$name"
        git_at "$quoting" -c core.excludesFile=/dev/null add -A
        listed="$(list_files "$quoting")"
        if [ "$listed" != "$name" ]; then
            echo "link-check: the listing did not give the fixture's name as it is spelled on disk:" >&2
            printf '%s\n' "$listed" >&2
            exit 1
        fi
        # The enforcement half. Driven as a child process — this recipe,
        # given a root, which is the form that runs the gate and nothing else
        # — over a repository built for it: first with its one link
        # resolving, then with a second file added whose link does not.
        # The directory is named "sub" rather than the name of this
        # repository's own documentation tree: this justfile is itself
        # scanned by `doc-path-check`, and a literal citation of a path under
        # that name in a grep pattern below would be reported as a broken
        # citation against this recipe's own line.
        #
        # The tracked file with a byte outside ASCII in its name goes into
        # this repository rather than only the isolated `list_files` check
        # above: the bug the quoting fix corrects is in `run_gate`'s file-list
        # comparison, not in `list_files` alone, so only running the whole
        # recipe against such a filename proves that comparison still agrees.
        gate="$work/gate"
        mkdir -p "$gate/sub"
        printf '%s\n' '[present](present.md)' > "$gate/sub/a.md"
        : > "$gate/sub/present.md"
        : > "$gate/sub/na$(printf '\303\257')ve.md"
        git_at "$gate" -c init.defaultBranch=main -c init.templateDir= init -q
        git_at "$gate" -c core.excludesFile=/dev/null add -A
        run="$work/run"
        if ! "{{just_executable()}}" link-check "$gate" >"$run" 2>&1; then
            echo "link-check: the gate did not pass over a fixture whose link resolves:" >&2
            cat "$run" >&2
            exit 1
        fi
        printf '%s\n' '[gone](gone.md)' > "$gate/sub/b.md"
        git_at "$gate" -c core.excludesFile=/dev/null add -A
        if "{{just_executable()}}" link-check "$gate" >"$run" 2>&1; then
            echo "link-check: the gate returned 0 over a fixture citing a link that does not resolve:" >&2
            cat "$run" >&2
            exit 1
        fi
        if ! grep -q -- "sub/b.md -> gone.md" "$run"; then
            echo "link-check: the gate did not report the broken link in its fixture:" >&2
            cat "$run" >&2
            exit 1
        fi
    )
    # One call site, so the fixture above and the real run take the same
    # line: a root argument here skips fixtures for both the top-level call
    # and the recursive call the fixture above makes, which is how that
    # recursive call avoids running fixtures again.
    root=.
    if [ -n "{{root}}" ]; then
        root="{{root}}"
    else
        fixtures
    fi
    run_gate "$root"

# Check that every `docs/…` file path, every `docs/…` directory path that ends
# with `/`, and every `docs/…` path with neither an extension nor a trailing
# slash, named in a tracked file resolves.
#
# `link-check` covers Markdown links. This covers the other way a document gets
# cited: a bare repository-relative path, written in prose, in an inline code
# span, or in a source comment. `link-check` sees none of those — it reads
# `.md` files only, and it strips inline code spans before it looks for links.
#
# Gardening is what makes this necessary. Moving a spec from `docs/wip/` to
# `docs/archive/` leaves every `//!` header comment that cited it pointing at a
# path that no longer exists, and nothing reported it: six such paths broke that
# way in driftsys/ridl#419, in `.rs`, `.ridl` and `.md` files, and every gate
# passed.
#
# Two forms are checked. A file path ends with a filename extension, such as
# `docs/ROADMAP.md`, and has to name something that exists. A directory path
# ends with `/`, such as `docs/decisions/`, and has to name a directory. One to
# three dots right after that slash (`docs/decisions/.`, `/..`, `/...`) are read
# as the end of a sentence or an ellipsis, and the directory is checked. A
# `...` segment followed by more path (`docs/decisions/.../x.md`) is an omitted
# segment: the citation is cut there and `docs/decisions/` is checked. A
# path whose last segment has no extension and no trailing slash, such as
# `docs/book`, is checked as a path that must exist, so it resolves when a file
# or a directory of that name exists, and is reported when neither does. One to
# three dots after it are read as the end of a sentence. The bare `docs/` is not
# checked. A file cited with a trailing slash (`docs/<file>.md/`) is a
# directory citation, and is reported, because the file is not a directory.
#
# Two trees and one file are skipped, for the same reason in all three: a
# `docs/…` path in them records what was true when it was written, not a claim
# about the tree now.
#   docs/archive/ — an archived plan says "Move: the plan from docs/wip/ to docs/archive/".
#                   Rewriting that would falsify the record it is kept for.
#   docs/wip/     — a live plan lists the files it is going to create, which do
#                   not exist yet by definition.
#   CHANGELOG.md  — generated from the commit history at release time; a path
#                   it copies from a commit message can only be corrected by
#                   rewriting that history.
#
# One known false positive, with no mechanism to suppress it because it has not
# happened yet: another repository's `docs/…` path, written as a bare path
# rather than inside a URL, is reported as broken. Write it as a URL and this
# recipe leaves it alone, because a URL puts a `/` in front of it.
#
# Given no argument, the gate runs over the repository this justfile is in, and
# runs its own fixtures first, because a gate that cannot be shown to fail is
# not a gate. Given a directory, it runs over the repository there and runs no
# fixture: that is the form the fixtures invoke as a child process, and it is
# what stops the recursion.
doc-path-check root="":
    #!/usr/bin/env bash
    set -euo pipefail
    # C collation, so the order `sort -u` gives is the same on every machine the
    # sample's expected string is compared against. Under a UTF-8 locale an
    # uppercase segment sorts among the lowercase ones instead of before them,
    # and the sample below would fail on a machine that has one.
    export LC_ALL=C
    # Every `docs/…` string below is assembled from $d rather than written out,
    # because this file is itself scanned: a literal one that resolves nowhere
    # would be reported against this recipe's own line.
    d=docs
    skip_archive="$d/archive/"
    skip_wip="$d/wip/"
    skip_changelog=CHANGELOG.md
    # A path must start at the beginning of a line or after a character that no
    # path segment can contain. `/` is one of those characters, which is what
    # keeps a `docs/…` inside a URL from matching — the URL's own separator sits
    # in front of it, and no URL stripping is needed. A relative citation
    # written with a leading `../` is excluded by that same rule and is
    # therefore never checked. The sample below pins both.
    #
    # The grep below takes the whole token after that boundary: the longest run
    # of path characters that starts with `docs/`. One sed then classifies each
    # token, in four steps:
    #   1. strip the boundary character in front of `docs/`;
    #   2. cut at the first `/.../` segment, an omitted segment, keeping the
    #      slash in front of it;
    #   3. a token made of segments that each end with `/`, followed by zero to
    #      three dots, is a directory path: the dots are dropped and the path is
    #      kept with its trailing slash. It needs at least one segment, so the
    #      bare `docs/` is left out. The `d` ends the cycle, so a directory
    #      token is never also read as a file path;
    #   4. a token whose last segment holds no dot is a path without an
    #      extension or a trailing slash: zero to three trailing dots are
    #      dropped and the path is kept as it is. It needs a last segment with
    #      at least one character, so four dots after a directory give nothing;
    #   5. any other token gives the file form when what follows the file form
    #      holds no `/`, which is what keeps a path through a dotted directory from giving the
    #      file `v1.2` in docs/. The file form needs an extension to know where a
    #      path ends, and what follows the extension (`docs/<file>.md.`,
    #      `docs/<file>.md-old`) is cut.
    token_re="(^|[^A-Za-z0-9._/-])$d/[A-Za-z0-9._/-]*"
    dir_form="$d/([A-Za-z0-9._-]+/)+"
    bare_form="$d/([A-Za-z0-9._-]+/)*[A-Za-z0-9_-]+"
    file_form="$d/[A-Za-z0-9._-]+(/[A-Za-z0-9._-]+)*\.[A-Za-z0-9]+"
    # `-I` states that a file holding a NUL byte is skipped rather than leaving
    # that to whichever grep is installed. One tracked file is binary today,
    # editors/vscode/images/icon.png, and the scan names it as not text. The
    # greps this was run against announce a match in a binary file
    # differently: BSD grep and ugrep 7.8.4 (the `/usr/bin/grep` of recent
    # macOS releases) print `Binary file <name> matches` on stdout, and GNU
    # grep 3.12 writes `grep: <name>: binary file matches` on stderr. The
    # fixture below asserts the whole report, so it catches a dropped `-I`
    # under GNU grep, which CI runs. Under BSD grep and ugrep it does not: the
    # sed discards the stdout line, as it is not a path, and the scan then
    # names the file as not text, which is the expected report. The extension is unbounded: capping its length would
    # truncate a long one rather than skip it, and report a string that is in
    # no file.
    extract_paths() {
        local matches status=0
        matches="$(grep -IoE "$token_re" "$1")" || status=$?
        # grep exits 1 when nothing matched and 2 when it could not read the
        # file. Only the first of those is not an error.
        if [ "$status" -gt 1 ]; then
            return 1
        fi
        if [ -n "$matches" ]; then
            printf '%s\n' "$matches" \
                | sed -nE -e 's#^[^d]*##' -e 's#/\.\.\./.*#/#' \
                    -e "\\#^$dir_form\\.{0,3}\$#{s#\\.+\$##;p;d;}" \
                    -e "\\#^$bare_form\\.{0,3}\$#{s#\\.+\$##;p;d;}" \
                    -e "s#^($file_form)[^/]*\$#\\1#p" \
                | sort -u
        fi
    }
    # Report every extracted path that does not resolve under $1, over the file
    # list on stdin. Returns 1 when any did not resolve, or when a file could
    # not be read, and 0 only when every path resolved.
    #
    # A file that is not text is named instead of being passed over in silence:
    # it is not read for paths, so whatever it cites goes unchecked, and a gate
    # that loses coverage has to say where.
    scan_paths() {
        local root="$1" broken=0 file target targets tracked_files tracked_dirs
        # A path resolves when a tracked file or a directory holding a tracked
        # file has that name, not when it exists on disk: CI checks out only
        # tracked files, and an ignored file left in a removed directory would
        # keep a dead citation passing on a contributor's machine. The
        # listing has to succeed, so a root that is not a repository fails
        # instead of reporting every path as broken.
        tracked_files="$(mktemp)"
        tracked_dirs="$(mktemp)"
        trap 'rm -f "$tracked_files" "$tracked_dirs"' EXIT INT TERM
        if ! list_files "$root" >"$tracked_files"; then
            rm -f "$tracked_files" "$tracked_dirs"
            echo "doc-path-check: git ls-files failed in '$root'; the tracked tree cannot be read." >&2
            return 1
        fi
        # Every directory above a tracked file, spelled with a trailing slash.
        awk '{ n = split($0, seg, "/"); path = ""; for (i = 1; i < n; i++) { path = path seg[i] "/"; print path } }' \
            "$tracked_files" | sort -u >"$tracked_dirs"
        while IFS= read -r file; do
            if ! targets="$(extract_paths "$root/$file")"; then
                echo "doc-path-check: cannot read '$file'." >&2
                rm -f "$tracked_files" "$tracked_dirs"
                return 1
            fi
            if [ -n "$targets" ]; then
                while IFS= read -r target; do
                    # A directory path has to name a tracked directory; a file
                    # path has to name a tracked file or a tracked directory.
                    # A directory is matched only through the form with a
                    # trailing slash, so the rule does not rest on how the
                    # system resolves `file/`.
                    if [ "${target%/}" != "$target" ]; then
                        grep -qxF -- "$target" "$tracked_dirs" && continue
                    else
                        grep -qxF -- "$target" "$tracked_files" && continue
                        grep -qxF -- "$target/" "$tracked_dirs" && continue
                    fi
                    echo "doc-path-check: $file -> $target" >&2
                    broken=$((broken + 1))
                done <<<"$targets"
            elif [ -s "$root/$file" ] && ! grep -Iq -e '' "$root/$file"; then
                # Nothing came back from a file that is not empty. `-e ''`
                # matches every line of a text file, so only `-I` can hold the
                # match back: grep skipped the file rather than reading it.
                # One line per file, like the report above it, so a name
                # holding a space stays readable.
                echo "doc-path-check: not text, so not scanned: $file" >&2
            fi
        done
        rm -f "$tracked_files" "$tracked_dirs"
        if [ "$broken" -ne 0 ]; then
            echo "doc-path-check: $broken docs/ path(s) above do not resolve." >&2
            echo "doc-path-check: a path with an extension has to be a tracked file; a path ending with '/' has to be a directory." >&2
            echo "doc-path-check: a path with no extension and no trailing slash has to be a file or a directory." >&2
            echo "doc-path-check: $skip_archive, $skip_wip and $skip_changelog are not scanned; a path" >&2
            echo "doc-path-check: belonging to another repository should be written as a URL." >&2
            return 1
        fi
        return 0
    }
    # A git call that ignores an inherited git environment.
    #
    # This recipe runs from inside a git hook: the pre-push hook invokes `just
    # pre-push`, and a hook exports GIT_DIR. Under that environment `git -C <dir>`
    # changes directory but still reads and writes the repository GIT_DIR names,
    # so the fixture below would build its repository in this one's index rather
    # than its own. Clearing the inherited variables makes every call here act
    # on the directory it is given.
    git_at() {
        env -u GIT_DIR -u GIT_INDEX_FILE -u GIT_WORK_TREE -u GIT_OBJECT_DIRECTORY \
            -u GIT_COMMON_DIR -u GIT_NAMESPACE -u GIT_ALTERNATE_OBJECT_DIRECTORIES \
            git -C "$@"
    }
    # The tracked files of the repository at $1, under the pathspecs after it.
    #
    # core.quotePath is on by default, and it spells a path holding a byte
    # outside ASCII as "na\303\257ve.md" — a name that opens no file, which the
    # read check in extract_paths would turn into a gate failure over a file
    # that exists. One definition, so the fixture below drives the same call
    # the real scan does and dropping the setting fails here.
    list_files() {
        git_at "$1" -c core.quotePath=false ls-files "${@:2}"
    }
    # The gate itself, over the repository at $1: every docs/ file path,
    # every docs/ directory path ending with `/` and every docs/ path with no
    # extension, named in a tracked file outside the two skipped trees and the changelog has to resolve.
    run_gate() (
        cd "$1"
        # Each skipped pathspec has to match tracked files, so a typo that
        # makes one of them inert fails here rather than widening the scan
        # without reporting it.
        for skipped in "$skip_archive" "$skip_wip" "$skip_changelog"; do
            if [ -z "$(git_at . ls-files "$skipped")" ]; then
                echo "doc-path-check: the skipped path '$skipped' matches no tracked file; correct the pathspec, or drop the exclusion if that path is gone." >&2
                exit 1
            fi
        done
        if ! files="$(list_files . ":!$skip_archive" ":!$skip_wip" ":!$skip_changelog")" \
            || ! all_files="$(list_files .)"; then
            echo "doc-path-check: git ls-files failed; the file list cannot be trusted." >&2
            exit 1
        fi
        # The scanned list has to be exactly the tracked files outside the two
        # skipped trees and the changelog. The expectation is rebuilt from the
        # whole listing with the three names spelled out, rather than taken from the pathspecs
        # the call above used, so a pathspec that drops more than its own tree
        # parts the two lists and fails here. A size check did not: the scan
        # passed with `$d/` skipped in place of `$d/wip/`, and passed again
        # with every .rs file dropped, which is the file type this gate exists
        # for.
        expected="$(printf '%s\n' "$all_files" | grep -Ev "^($d/(archive|wip)/|CHANGELOG\.md\$)" || true)"
        if [ -z "$expected" ]; then
            echo "doc-path-check: every tracked file is inside $skip_archive or $skip_wip, or is $skip_changelog; there is nothing left to scan." >&2
            exit 1
        fi
        if [ "$files" != "$expected" ]; then
            echo "doc-path-check: the file list is not the tracked tree minus $skip_archive, $skip_wip and $skip_changelog." >&2
            echo "doc-path-check: '<' would be scanned and should not be; '>' should be and would not:" >&2
            diff <(printf '%s\n' "$files") <(printf '%s\n' "$expected") >&2 || true
            exit 1
        fi
        tracked="$(printf '%s\n' "$files" | grep -c . || true)"
        printf '%s\n' "$files" | scan_paths .
        echo "doc-path-check: every docs/ file path, directory path ending with '/' and path with no extension, named outside $skip_archive, $skip_wip and $skip_changelog resolves, over $tracked tracked files."
    )
    # The fixtures. Each one builds a case the gate has to pass or fail and
    # fails this recipe when the gate does not. They run in a subshell, so the
    # temporary tree and the git environment set below go no further.
    fixtures() (
        work="$(mktemp -d)"
        trap 'rm -rf "$work"' EXIT
        # The extraction half. Each line pins one rule: a path in prose, in an
        # inline code span, in a source comment, followed by line references,
        # inside a URL, inside a Markdown link, mid-word, nested, an uppercase
        # segment, a segment carrying digits and an underscore, a filename with
        # more than one dot and an extension that is neither two letters nor short,
        # a relative citation, a repeat of an earlier path for `sort -u`, and
        # two file paths followed by more path characters (`.` and `-draft`),
        # which are cut after the extension. Then the directory form: a
        # directory in prose, in an inline code span and at the end of a
        # sentence, which keep their trailing slash, one followed by two dots
        # and one by three, a directory with an omitted `...` segment and a
        # file after it, which give the directory in front of the `...`, two
        # such segments, which are cut at the first, a segment that ends with
        # `...` but does not follow a slash, which is not cut, a
        # nested directory with an uppercase letter and an underscore, a file
        # cited with a trailing slash, which is a directory citation, and one
        # whose name has a dot, which must not also give a file path. Then
        # the paths without an extension or a trailing slash: one in prose,
        # one at the end of a sentence, one in a code span, and one that
        # continues past a dotted directory. Then the forms that give nothing
        # — four dots after a directory, the bare `docs/`, `docs/` followed
        # by an ellipsis, and a relative or URL directory citation.
        sample="$work/sample"
        printf '%s\n' \
            "$d/plain.md named in prose" \
            "an inline code span \`$d/span.md\` link-check would strip" \
            "//! $d/comment.md §6)." \
            "with line references $d/lines.md:77,285" \
            "a foreign URL https://example.com/$d/url.md is not ours" \
            "a Markdown link [a]($d/link.md)" \
            "not a word boundary: x$d/notaword.md" \
            "nested $d/sub/dir/nested.md" \
            "$d/ROADMAP.md, an uppercase segment" \
            "a digit and an underscore in $d/decisions/ADR-0012-boundary_model.md" \
            "two dots and a five-letter extension in $d/ir/cruise.system.txtpb" \
            "an eight-letter extension in $d/typl-language-reference.markdown" \
            "a relative citation ../$d/design/relative.md" \
            "$d/plain.md a second time" \
            "followed by more path characters, $d/cut.md. and $d/cut-draft.md-draft" \
            "$d/design/ a directory in prose" \
            "a directory in a code span \`$d/decisions/\`" \
            "a directory at the end of a sentence, $d/technotes/." \
            "two and three dots after a directory, $d/two/.. and $d/three/..." \
            "an omitted segment, $d/omitted/.../more.md" \
            "two omitted segments, cut at the first, $d/first/.../mid/.../last.md" \
            "a segment ending with three dots is not omitted, $d/keep.../kept.md" \
            "a nested directory, $d/Multi_Seg/two-2/, with an uppercase letter and an underscore" \
            "a file cited as a directory, $d/ROADMAP.md/" \
            "a directory whose name has a dot, $d/v1.2/, is not also a file" \
            "a path without an extension or a slash, $d/book, is checked" \
            "one at the end of a sentence, $d/sentence. and in a code span \`$d/Tools/run\`" \
            "past a dotted directory, $d/v1.2/notes, is checked; four dots, $d/four/...., and a name followed by four dots, $d/name...., give nothing" \
            "the bare $d/ and $d/... give nothing" \
            "a relative directory ../$d/rel/ and a URL https://example.com/$d/web/" > "$sample"
        expected="$d/Multi_Seg/two-2/ $d/ROADMAP.md $d/ROADMAP.md/ $d/Tools/run $d/book $d/comment.md $d/cut-draft.md $d/cut.md $d/decisions/"
        expected="$expected $d/decisions/ADR-0012-boundary_model.md $d/design/ $d/first/"
        expected="$expected $d/ir/cruise.system.txtpb $d/keep.../kept.md $d/lines.md $d/link.md"
        expected="$expected $d/omitted/ $d/plain.md $d/sentence"
        expected="$expected $d/span.md $d/sub/dir/nested.md $d/technotes/ $d/three/ $d/two/"
        expected="$expected $d/typl-language-reference.markdown $d/v1.2/ $d/v1.2/notes "
        if [ "$(extract_paths "$sample" | tr '\n' ' ')" != "$expected" ]; then
            echo "doc-path-check: the extractor no longer gives the expected paths on the built-in sample:" >&2
            extract_paths "$sample" >&2
            exit 1
        fi
        # The enforcement half. A scan that prints its findings and still returns 0
        # is the shape this fixture exists to catch, so the status, every report
        # line and the count in the summary are all asserted. One of the two files
        # cites two paths that do not exist, behind one that does, so a scan that
        # stops at the first breakage in a file fails here as well. The other
        # cites a file that does not exist and four directory paths: one that
        # exists, one that does not, and two files cited as directories, one
        # without an extension and one with, which have to fail because
        # neither is a directory.
        root="$work/fixture"
        mkdir -p "$root/$d/design" "$root/src"
        : > "$root/$d/design/aa-present.md"
        : > "$root/$d/design/ee-file"
        printf '%s\n' "//! $d/design/aa-present.md" "//! $d/design/bb-gone.md" \
            "//! $d/design/cc-gone.md" > "$root/src/a.rs"
        printf '%s\n' "// $d/design/dd-gone.md" "// $d/design/" "// $d/design/ff-gone/" \
            "// $d/design/ee-file/" "// $d/design/aa-present.md/" > "$root/src/b.ridl"
        # The scan resolves paths against the tracked tree, so each fixture
        # root is a repository holding its files.
        track() {
            git_at "$1" -c init.defaultBranch=main -c init.templateDir= init -q
            git_at "$1" -c core.excludesFile=/dev/null add -A
        }
        track "$root"
        report="$work/report"
        if printf '%s\n' src/a.rs src/b.ridl | scan_paths "$root" 2>"$report"; then
            echo "doc-path-check: the scan returned 0 over a fixture citing six paths that do not resolve:" >&2
            cat "$report" >&2
            exit 1
        fi
        if [ "$(grep -c -- '->' "$report" || true)" -ne 6 ] \
            || ! grep -q -- "src/a.rs -> $d/design/bb-gone.md" "$report" \
            || ! grep -q -- "src/a.rs -> $d/design/cc-gone.md" "$report" \
            || ! grep -q -- "src/b.ridl -> $d/design/dd-gone.md" "$report" \
            || ! grep -q -- "src/b.ridl -> $d/design/ff-gone/" "$report" \
            || ! grep -q -- "src/b.ridl -> $d/design/ee-file/" "$report" \
            || ! grep -q -- "src/b.ridl -> $d/design/aa-present.md/" "$report" \
            || ! grep -q -- '^doc-path-check: 6 docs/ path' "$report"; then
            echo "doc-path-check: the scan no longer reports exactly the six broken paths in its fixture:" >&2
            cat "$report" >&2
            exit 1
        fi
        # A path without an extension or a trailing slash is checked with
        # `-e`: it resolves when a directory or a file of that name exists, and
        # it is reported when neither does. A sentence dot after it is dropped.
        slashless="$work/slashless"
        mkdir -p "$slashless/$d/design" "$slashless/src"
        : > "$slashless/$d/design/ee-file"
        printf '%s\n' "// $d/design" "// $d/design." "// $d/design/ee-file" \
            "// $d/design/ee-file." "// $d/design/gone-dir" "// $d/design/gone-dir." > "$slashless/src/c.rs"
        track "$slashless"
        if printf '%s\n' src/c.rs | scan_paths "$slashless" 2>"$report"; then
            echo "doc-path-check: the scan returned 0 over a fixture citing a missing path with no extension:" >&2
            cat "$report" >&2
            exit 1
        fi
        if [ "$(grep -c -- '->' "$report" || true)" -ne 1 ] \
            || ! grep -q -- "src/c.rs -> $d/design/gone-dir\$" "$report" \
            || ! grep -q -- '^doc-path-check: 1 docs/ path' "$report"; then
            echo "doc-path-check: the scan no longer reports only the missing path with no extension:" >&2
            cat "$report" >&2
            exit 1
        fi
        # A file the list names but grep cannot open fails the scan rather than
        # being skipped: grep's exit 2 is an error, not an empty result.
        if printf '%s\n' src/not-there.rs | scan_paths "$root" 2>"$report" \
            || ! grep -q -- "cannot read 'src/not-there.rs'" "$report"; then
            echo "doc-path-check: the scan no longer fails on a file it cannot read:" >&2
            cat "$report" >&2
            exit 1
        fi
        # A file holding a NUL byte is skipped and named, and nothing else is
        # said about it. The path it cites does not exist, so a grep that reads
        # the file anyway reports a breakage and returns 1; the report is
        # compared whole, so a grep that writes a notice about the binary file
        # instead of a match fails here too.
        printf '//! %s\000\n' "$d/design/ee-gone.md" > "$root/src/blob.bin"
        if ! printf '%s\n' src/blob.bin | scan_paths "$root" 2>"$report" \
            || [ "$(cat "$report")" != "doc-path-check: not text, so not scanned: src/blob.bin" ]; then
            echo "doc-path-check: the scan no longer skips a file that is not text and names it:" >&2
            cat "$report" >&2
            exit 1
        fi
        # From here on the fixtures use git, and they run under a git
        # environment that names a repository of their own. That is what the
        # clearing in git_at is for, and it is pinned here: without it every
        # call below acts on the decoy rather than on the directory it is
        # given, the listings come back empty and the assertions fail. It also
        # keeps a call that escapes the clearing away from this repository,
        # which is the accident that has to be made impossible — `just pre-push`
        # runs from the pre-push hook, so an inherited GIT_DIR here is this
        # repository's own.
        decoy="$work/decoy"
        mkdir -p "$decoy"
        # The environment is set before the decoy repository is created, not
        # after, so that the call creating it is covered as well: without the
        # clearing that call reads GIT_DIR, and GIT_DIR has to name the decoy
        # by then rather than this repository.
        export GIT_DIR="$decoy/.git" GIT_WORK_TREE="$decoy"
        git_at "$decoy" -c init.defaultBranch=main -c init.templateDir= init -q
        # A tracked path holding a byte outside ASCII must come back in a spelling
        # that opens. The name is built from its two bytes so that this file stays
        # ASCII, and the repository needs no commit, because git lists the index.
        quoting="$work/quoting"
        mkdir -p "$quoting"
        git_at "$quoting" -c init.defaultBranch=main -c init.templateDir= init -q
        name="na$(printf '\303\257')ve.md"
        printf 'no path is cited here\n' > "$quoting/$name"
        # An ignore rule reaching this repository from the machine's own git config
        # would drop the file from the listing, and a scan over an empty listing
        # returns 0 — the assertion would pass having tested nothing. The rule is
        # neutralised, and the listing is compared against the name rather than
        # only being fed to the scan, so the check cannot succeed vacuously.
        git_at "$quoting" -c core.excludesFile=/dev/null add -A
        listed="$(list_files "$quoting")"
        if [ "$listed" != "$name" ]; then
            echo "doc-path-check: the listing did not give the fixture's name as it is spelled on disk:" >&2
            printf '%s\n' "$listed" >&2
            exit 1
        fi
        if ! printf '%s\n' "$listed" | scan_paths "$quoting" 2>"$report"; then
            echo "doc-path-check: the scan could not read a tracked path holding a byte outside ASCII:" >&2
            cat "$report" >&2
            exit 1
        fi
        # The status this recipe exits with, pinned from outside it. From in
        # here it cannot be observed: a `|| true` on the one call to run_gate
        # would print every breakage line and still exit 0, and no assertion
        # above would notice. So the gate is run as a child process — this
        # recipe, given a root, which is the form that runs the gate and
        # nothing else — over a repository built for it: first with every
        # scanned citation resolving, then with one that does not.
        #
        # That repository also cites a path that does not exist from inside
        # each of the two skipped trees and from its changelog, so a run that
        # stops skipping any of the three fails the first of the two
        # invocations.
        gate="$work/gate"
        mkdir -p "$gate/$d/design" "$gate/$d/archive" "$gate/$d/wip" "$gate/src"
        : > "$gate/$d/design/present.md"
        printf '%s\n' "moved to $d/archive/ff-gone.md" > "$gate/$d/archive/old.md"
        printf '%s\n' "will write $d/design/gg-gone.md" > "$gate/$d/wip/plan.md"
        printf '%s\n' "moved $d/gone-dir/ and $d/design/ii-gone.md" > "$gate/CHANGELOG.md"
        printf '%s\n' "//! $d/design/present.md" > "$gate/src/a.rs"
        git_at "$gate" -c init.defaultBranch=main -c init.templateDir= init -q
        git_at "$gate" -c core.excludesFile=/dev/null add -A
        run="$work/run"
        if ! "{{just_executable()}}" doc-path-check "$gate" >"$run" 2>&1 \
            || ! grep -q -- "named outside $skip_archive, $skip_wip and $skip_changelog resolves" "$run"; then
            echo "doc-path-check: the gate did not pass over a fixture whose scanned citations all resolve:" >&2
            cat "$run" >&2
            exit 1
        fi
        # Each skipped path has to match a tracked file. Each one in turn is
        # dropped from the index, and the gate has to fail and name it; the
        # citations it holds are broken, so the failure can only come from the
        # guard if the scan still skips it, and the message is asserted too.
        for skipped in "$d/archive/old.md:$skip_archive" "$d/wip/plan.md:$skip_wip" \
            "CHANGELOG.md:$skip_changelog"; do
            git_at "$gate" rm -q --cached "${skipped%%:*}"
            if "{{just_executable()}}" doc-path-check "$gate" >"$run" 2>&1 \
                || ! grep -q -- "the skipped path '${skipped#*:}' matches no tracked file" "$run"; then
                echo "doc-path-check: the gate no longer fails when '${skipped#*:}' matches no tracked file:" >&2
                cat "$run" >&2
                exit 1
            fi
            git_at "$gate" -c core.excludesFile=/dev/null add -A
        done
        # Only the changelog at the root is skipped: one in a subdirectory is
        # scanned like any other file.
        printf '%s\n' "//! $d/design/hh-gone.md" "//! $d/gone/" > "$gate/src/broken.rs"
        printf '%s\n' "moved $d/design/jj-gone.md" > "$gate/src/CHANGELOG.md"
        git_at "$gate" -c core.excludesFile=/dev/null add -A
        if "{{just_executable()}}" doc-path-check "$gate" >"$run" 2>&1; then
            echo "doc-path-check: the gate returned 0 over a fixture citing paths that do not exist:" >&2
            cat "$run" >&2
            exit 1
        fi
        if ! grep -q -- "src/broken.rs -> $d/design/hh-gone.md" "$run" \
            || ! grep -q -- "src/broken.rs -> $d/gone/" "$run" \
            || ! grep -q -- "src/CHANGELOG.md -> $d/design/jj-gone.md" "$run" \
            || ! grep -q -- "^doc-path-check: $skip_archive, $skip_wip and $skip_changelog are not scanned" "$run"; then
            echo "doc-path-check: the gate did not report the broken paths in its fixture:" >&2
            cat "$run" >&2
            exit 1
        fi
        # A path counts only when it is tracked. A directory and a file that
        # exist on disk but are not tracked, which is what an ignored file
        # left in a removed directory looks like, are cited from a tracked
        # file, and the gate has to report both.
        rm "$gate/src/broken.rs" "$gate/src/CHANGELOG.md"
        git_at "$gate" -c core.excludesFile=/dev/null add -A
        mkdir -p "$gate/$d/ghost"
        : > "$gate/$d/ghost/leftover.md"
        : > "$gate/$d/design/untracked.md"
        printf '%s\n' "//! $d/ghost/ and $d/design/untracked.md" > "$gate/src/ghost.rs"
        git_at "$gate" -c core.excludesFile=/dev/null add src/ghost.rs
        if "{{just_executable()}}" doc-path-check "$gate" >"$run" 2>&1; then
            echo "doc-path-check: the gate returned 0 over citations of paths that are on disk but not tracked:" >&2
            cat "$run" >&2
            exit 1
        fi
        if ! grep -q -- "src/ghost.rs -> $d/ghost/\$" "$run" \
            || ! grep -q -- "src/ghost.rs -> $d/design/untracked.md" "$run" \
            || ! grep -q -- "^doc-path-check: 2 docs/ path" "$run"; then
            echo "doc-path-check: the gate did not report the untracked paths in its fixture:" >&2
            cat "$run" >&2
            exit 1
        fi
    )
    # One call site, so the fixture above and the real run take the same line:
    # a clause appended here disarms both, and the child process notices.
    root=.
    if [ -n "{{root}}" ]; then
        root="{{root}}"
    else
        fixtures
    fi
    run_gate "$root"

# Check that no story id or plan name is named in shipped text.
#
# Shipped text describes the system as built. A story id such as `E16.5` in a
# rustdoc comment, a book chapter or a design record is a reference to status,
# and status lives in docs/ROADMAP.md and the issue tracker. The reference goes
# stale when the story lands, and nothing else reads it. State the fact, or
# link the tracking issue (`driftsys/ridl#N`) when a gap is real.
#
# Two patterns, each with no letter, digit or underscore directly before or
# after the match, so a number such as `1E5.0` and a name such as `TYPE1.2` do
# not match:
#
# - A story id: an `E`, one or more digits, a dot, one or more digits and an
#   optional lowercase letter (`E2.8b`).
# - A plan name: the word `epic` followed by an epic (`epic E11`, `Epic 10`),
#   the word `stage` followed by a letter, digits and an optional lowercase
#   letter (`stage K3`, `stage K9b`), the word `lane` followed by one capital
#   letter (`lane M`), or an epic id, the word `task` and a task number with an
#   optional lowercase letter (`E2 task 9`, `E2 task 11b`). The word and the
#   letter or number are separated by one space. The word matches in any case;
#   the letter does not, nor does the `E` of an epic id in the last form, so
#   prose such as "a lane a vehicle takes" is not a plan name. A plural such as
#   "E2 tasks 9" is not matched.
#
# The check is a plain text match: it does not read the context, so a match
# that is not a story id or a plan name is reworded rather than exempted. It
# reads one line at a time, so a name wrapped across two lines is not caught;
# keep a name on one line when it is written, and reword one found in a wrapped
# comment.
#
# Scanned, as tracked files: crates/, xtask/, examples/, editors/vscode/src/,
# packages/, the docs/book/, docs/design/ and docs/technotes/ trees, and each
# file of docs/specification/ that a docs/book/ file names in an
# `{{#include}}`, because the book renders it. Not scanned, because an id
# there is the record's own subject: docs/ROADMAP.md, docs/BACKLOG.md,
# docs/decisions/ (a decision traces to the story it serves), the rest of
# docs/specification/ (its overview is the ledger of the plan), docs/archive/,
# docs/wip/, CHANGELOG.md and AGENTS.md.
# Files at the repository root, such as Cargo.toml, are outside the scanned
# trees on purpose.
#
# Given no argument, the gate runs over the repository this justfile is in, and
# runs its own fixtures first, because a gate that cannot be shown to fail is
# not a gate. Given a directory, it runs over the repository there and runs no
# fixture: that is the form the fixtures invoke as a child process, and it is
# what stops the recursion.
story-id-check root="":
    #!/usr/bin/env bash
    set -euo pipefail
    export LC_ALL=C
    # The scanned trees. Each must match a tracked file, so a renamed tree
    # fails the gate instead of leaving it scanning nothing.
    scanned=(crates xtask examples editors/vscode/src packages docs/book docs/design docs/technotes)
    # Printed by the fixtures when every case passed. The no-argument form
    # fails unless it saw this line, so removing or skipping the fixtures call
    # fails the recipe instead of passing unnoticed.
    fixtures_marker="story-id-check: fixtures passed."
    id_re='(^|[^A-Za-z0-9_])E[0-9]+\.[0-9]+[a-z]?([^A-Za-z0-9_]|$)'
    # A bare epic name: E followed by one or two digits, as a whole word, with
    # no dotted suffix (that is id_re's). The two alternatives let a token that
    # is not an epic name through: a hexadecimal group or a code point has
    # three or more digits, a hex literal or `U+E000` has a word character or
    # a plus sign before the E, and a string literal that holds only the token
    # (`"E0"`) is test data. An epic name that opens a quoted phrase is still
    # caught, because the second alternative only accepts a quote on the
    # left of the E and not on its right.
    bare_re='(^|[^A-Za-z0-9_"+])E[0-9]{1,2}([^A-Za-z0-9_."]|[.]([^0-9]|$)|"|$)|"E[0-9]{1,2}([^A-Za-z0-9_."]|[.]([^0-9]|$)|$)'
    plan_re='(^|[^A-Za-z0-9_])([Ee][Pp][Ii][Cc] E?[0-9]+|[Ss][Tt][Aa][Gg][Ee] [A-Z][0-9]+[a-z]?|[Ll][Aa][Nn][Ee] [A-Z]|E[0-9]+ [Tt][Aa][Ss][Kk] [0-9]+[a-z]?)([^A-Za-z0-9_]|$)'
    # A git call that ignores an inherited git environment. A hook exports
    # GIT_DIR, which `git -C` does not override; see doc-path-check.
    git_at() {
        env -u GIT_DIR -u GIT_INDEX_FILE -u GIT_WORK_TREE -u GIT_OBJECT_DIRECTORY \
            -u GIT_COMMON_DIR -u GIT_NAMESPACE -u GIT_ALTERNATE_OBJECT_DIRECTORIES \
            git -C "$@"
    }
    # Reads a NUL-separated file list on standard input and prints each match as
    # file:line:text. -H keeps the file name when the list holds one file.
    scan() {
        xargs -0 grep -HInE -e "$id_re" -e "$plan_re" -e "$bare_re" || true
    }
    # The files of docs/specification/ that a docs/book/ file includes.
    included_specs() {
        git_at . -c core.quotePath=off ls-files -z -- docs/book \
            | { xargs -0 grep -hoE '[{][{]#include [^}]*specification/[^} ]*[}][}]' || true; } \
            | sed -n 's#.*specification/\([^} ]*\)[}][}]#docs/specification/\1#p' \
            | sort -u
    }
    run_gate() (
        root="$1"
        cd "$root"
        for tree in "${scanned[@]}"; do
            if [ -z "$(git_at . -c core.quotePath=off ls-files -- "$tree")" ]; then
                echo "story-id-check: the scanned tree '$tree' matches no tracked file; correct the list, or drop the tree if it is gone." >&2
                exit 1
            fi
        done
        while IFS= read -r spec; do
            if [ -z "$(git_at . -c core.quotePath=off ls-files -- "$spec")" ]; then
                echo "story-id-check: a book file includes '$spec', which is not a tracked file; correct the include." >&2
                exit 1
            fi
        done < <(included_specs)
        found="$({ git_at . -c core.quotePath=off ls-files -z -- "${scanned[@]}"
                included_specs | tr '\n' '\0'; } | scan)"
        if [ -n "$found" ]; then
            printf '%s\n' "$found" | sed 's/^\([^:]*:[0-9]*\):/story-id-check: \1: /' >&2
            count="$(printf '%s\n' "$found" | grep -c . || true)"
            echo "story-id-check: $count line(s) above name a story id, a plan name or an epic name. Delete it, or link the tracking issue as driftsys/ridl#N." >&2
            exit 1
        fi
        echo "story-id-check: no story id in the scanned trees."
    )
    fixtures() (
        work="$(mktemp -d)"
        trap 'rm -rf "$work"' EXIT
        # Ids are assembled with printf so the fixture text does not depend on
        # a literal one.
        # The scanned list is stated again here, so removing a tree from it
        # fails this recipe: the cases below build their trees from the list.
        if [ "${scanned[*]}" != "crates xtask examples editors/vscode/src packages docs/book docs/design docs/technotes" ]; then
            echo "story-id-check: the scanned trees changed; update the expectation in the fixtures with the list." >&2
            exit 1
        fi
        id="$(printf 'E%s.%s' 16 5)"
        lettered="$(printf 'E%s.%sb' 2 8)"
        # Built from $d: this file is itself scanned by doc-path-check, and a
        # literal docs/… path that resolves nowhere would be reported here.
        d=docs
        # Phrases that read like a plan name and are not one: no match for the
        # letter or digit class, a lowercase letter (including the `e` of an
        # epic id), a bare number, a letter directly before the word or after
        # the name, and the `E<n> task` form with no space, a missing or
        # non-digit number, a missing epic number, a plural word, or a letter
        # glued to the epic id or to the task number, a missing `E`, a doubled space
        # on either side of the word, or an upper-case suffix letter.
        plan_clean="a lane a vehicle takes, lane m, stage 2, stage K, stage k3, stage K3xy, lane  M, epic poem, epic e1, upstage K3, plane M, lane Mx, task 9, E2 task, e2 task 9, E2 task x, xE2 task 9, E2 tasks 9, E2 task9, E task 9, 2 task 9, E2 task 9bc, E2task 9, E2  task 9, E2 task  9, E2 task 9B"
        # The plan_clean phrases are checked against plan_re alone: those that
        # hold a bare epic name (`E2 task`) are positives of bare_re, so they
        # cannot sit in the clean tree. The tree keeps the rest.
        plan_clean_tree=""
        while IFS= read -r phrase; do
            phrase="${phrase# }"
            if printf '%s\n' "$phrase" | grep -qE -e "$plan_re"; then
                echo "story-id-check: the plan-name pattern matches '$phrase', which is not a plan name." >&2
                exit 1
            fi
            if ! printf '%s\n' "$phrase" | grep -qE -e "$bare_re"; then
                plan_clean_tree="${plan_clean_tree:+$plan_clean_tree, }$phrase"
            fi
        done < <(printf '%s\n' "$plan_clean" | tr ',' '\n')
        # Tokens that read like an epic name and are not one: a hexadecimal
        # group of three digits, a code point, a hex literal, a word character
        # on either side, and a string literal that holds only the token.
        bare_clean='258EAFA5-E914-47DA, U+E000, 0xE0, E123, xE2 plan, E2x, E_2, E2_x, CE2 plan, Some("E0".to_owned()), "E1"'
        # Epic names the pattern states: at the start and end of a line, in
        # parentheses, before a slash, an apostrophe, a dot or a hyphen, after
        # a hyphen, after a word such as lane, and at the start of a quoted
        # phrase.
        bare_names=("the E2 plan" "E1 v0→v1" "E2 close-out" "the E0 fixture" "E2 (earmarked 3–15)" "(E5)" "E5/E7" "E5's oracle" "until E2." "E2" "lane E16" "pre-E2 code" "E1-only" "\"E2 plan\" says" "U+E000 and E3")
        # Phrases that are a plan name, in the cases the pattern states.
        plan_names=("epic E11" "Epic 10" "EPIC E1" "stage K3" "stage K3x" "stage K9b" "Stage P4" "STAGE M3" "lane M" "Lane P" "(lane Q's" "E2 task 9" "E2 task 11b" "(E2 task 9)" "E16 task 3" "E2 Task 9" "E2 TASK 9")
        root="$work/fixture"
        report="$work/report"
        clean_tree() {
            for tree in "${scanned[@]}"; do
                mkdir -p "$root/$tree"
                printf '%s\n' "// driftsys/ridl#12, 1E5.0, TYPE1.2, $(printf 'E%s.%s' 2 8)bc, $(printf 'E%s.%s' 2 8)B, $(printf 'E%s.%s' 2 8)_1 and _$(printf 'E%s.%s' 1 2) are not story ids; nor are $plan_clean_tree, $bare_clean" > "$root/$tree/clean.txt"
            done
            git_at "$root" -c core.excludesFile=/dev/null add -A
        }
        mkdir -p "$root"
        git_at "$root" -c init.defaultBranch=main -c init.templateDir= init -q
        clean_tree
        # An id in a tree that is allowed to hold one.
        mkdir -p "$root/$d/decisions"
        printf '%s\n' "traces to $id" > "$root/$d/decisions/adr.md"
        # A file at the repository root is outside the scanned trees.
        printf '%s\n' "traces to $id, ${plan_names[0]}" > "$root/notes.txt"
        # A specification file that no book file includes is outside them too.
        mkdir -p "$root/$d/specification"
        printf '%s\n' "traces to $id, ${plan_names[3]}" > "$root/$d/specification/other.md"
        git_at "$root" -c core.excludesFile=/dev/null add -A
        if ! "{{just_executable()}}" story-id-check "$root" >"$report" 2>&1; then
            echo "story-id-check: the gate did not pass over a fixture with no id in a scanned tree:" >&2
            cat "$report" >&2
            exit 1
        fi
        # One id in every scanned tree, each reported with its own file and line.
        for tree in "${scanned[@]}"; do
            printf '%s\n' "ok" "// lands with $id, until $lettered" > "$root/$tree/clean.txt"
        done
        git_at "$root" -c core.excludesFile=/dev/null add -A
        if "{{just_executable()}}" story-id-check "$root" >"$report" 2>&1; then
            echo "story-id-check: the gate returned 0 over a fixture naming story ids:" >&2
            cat "$report" >&2
            exit 1
        fi
        for tree in "${scanned[@]}"; do
            if ! grep -q -- "^story-id-check: $tree/clean.txt:2: .*$lettered" "$report"; then
                echo "story-id-check: the gate no longer names file:line, with a lettered id, for $tree:" >&2
                cat "$report" >&2
                exit 1
            fi
        done
        if ! grep -q -- "^story-id-check: ${#scanned[@]} line(s) above" "$report"; then
            echo "story-id-check: the gate no longer counts one line per scanned tree:" >&2
            cat "$report" >&2
            exit 1
        fi
        # A lettered id alone is enough to fail the gate.
        clean_tree
        printf '%s\n' "// see $lettered" > "$root/crates/clean.txt"
        git_at "$root" -c core.excludesFile=/dev/null add -A
        if "{{just_executable()}}" story-id-check "$root" >"$report" 2>&1; then
            echo "story-id-check: the gate returned 0 over a fixture naming only a lettered id:" >&2
            cat "$report" >&2
            exit 1
        fi
        # Each plan name and each bare epic name alone is enough to fail the gate.
        for phrase in "${plan_names[@]}" "${bare_names[@]}"; do
            clean_tree
            printf '%s\n' "// see $phrase" > "$root/crates/clean.txt"
            git_at "$root" -c core.excludesFile=/dev/null add -A
            if "{{just_executable()}}" story-id-check "$root" >"$report" 2>&1 \
                || ! grep -q -- "^story-id-check: crates/clean.txt:1: // see $phrase" "$report"; then
                echo "story-id-check: the gate no longer names the plan name '$phrase':" >&2
                cat "$report" >&2
                exit 1
            fi
        done
        # A specification file that a book file includes is scanned, and one
        # that no book file includes is not.
        clean_tree
        open='{'
        printf '%s\n' "$open$open#include ../specification/inc.md}}" > "$root/$d/book/inc.md"
        printf '%s\n' "traces to $id" > "$root/$d/specification/inc.md"
        git_at "$root" -c core.excludesFile=/dev/null add -A
        if "{{just_executable()}}" story-id-check "$root" >"$report" 2>&1 \
            || ! grep -q -- "^story-id-check: $d/specification/inc.md:1: traces to $id" "$report"; then
            echo "story-id-check: the gate no longer scans a specification file that the book includes:" >&2
            cat "$report" >&2
            exit 1
        fi
        # A book include that names no tracked file fails the gate.
        printf '%s\n' "$open$open#include ../specification/gone.md}}" > "$root/$d/book/gone.md"
        git_at "$root" -c core.excludesFile=/dev/null add -A
        if "{{just_executable()}}" story-id-check "$root" >"$report" 2>&1 \
            || ! grep -q -- "includes '$d/specification/gone.md', which is not a tracked file" "$report"; then
            echo "story-id-check: the gate no longer fails on a book include that resolves to no file:" >&2
            cat "$report" >&2
            exit 1
        fi
        rm "$root/$d/book/inc.md" "$root/$d/specification/inc.md" "$root/$d/book/gone.md"
        # With one file in the list, the match still names the file.
        single="$work/single"
        mkdir -p "$single"
        printf '%s\n' "// $id" > "$single/one.txt"
        if [ "$(cd "$single" && printf 'one.txt\0' | scan)" != "one.txt:1:// $id" ]; then
            echo "story-id-check: a match over a single file no longer names the file." >&2
            exit 1
        fi
        # The no-argument form scans the repository it runs in. The recipe is
        # copied into a fixture repository that holds an id, and run there with
        # no argument and with the nested-run variable set, which skips this
        # function; the scan alone must then fail.
        selfroot="$work/self"
        root="$selfroot"
        mkdir -p "$selfroot"
        git_at "$selfroot" -c init.defaultBranch=main -c init.templateDir= init -q
        clean_tree
        printf '%s\n' "// $id" > "$selfroot/crates/clean.txt"
        cp "{{justfile()}}" "$selfroot/justfile"
        git_at "$selfroot" -c core.excludesFile=/dev/null add -A
        if RIDL_STORY_ID_NESTED=1 "{{just_executable()}}" --justfile "$selfroot/justfile" \
            --working-directory "$selfroot" story-id-check >"$report" 2>&1 \
            || ! grep -q -- "^story-id-check: crates/clean.txt:1: " "$report"; then
            echo "story-id-check: the no-argument form no longer scans the repository it runs in:" >&2
            cat "$report" >&2
            exit 1
        fi
        root="$work/fixture"
        # A scanned tree that has no tracked file fails the gate, with the ids
        # gone so that the status can only come from the missing tree.
        clean_tree
        git_at "$root" rm -q -r -f --cached "$d/technotes"
        if "{{just_executable()}}" story-id-check "$root" >"$report" 2>&1 \
            || ! grep -q -- "the scanned tree '$d/technotes' matches no tracked file" "$report"; then
            echo "story-id-check: the gate no longer fails when a scanned tree has no tracked file:" >&2
            cat "$report" >&2
            exit 1
        fi
        echo "$fixtures_marker"
    )
    if [ -n "{{root}}" ]; then
        run_gate "{{root}}"
    else
        seen=""
        if [ -z "${RIDL_STORY_ID_NESTED:-}" ]; then
            seen="$(fixtures)"
        fi
        if [ -z "${RIDL_STORY_ID_NESTED:-}" ] && [ "$seen" != "$fixtures_marker" ]; then
            echo "story-id-check: the fixtures did not run to the end." >&2
            exit 1
        fi
        run_gate .
    fi

# The Deno checksum pin covers the pinned version: .deno-sha256 names the
# version in .deno-version, and holds a SHA-256 for every target that
# ./bootstrap downloads and for the one CI downloads.
deno-pin-check:
    #!/usr/bin/env bash
    set -euo pipefail
    version="$(tr -d '[:space:]' < .deno-version)"
    pinned="$(sed -n 's/^# version[[:space:]]*//p' .deno-sha256 | tr -d '[:space:]')"
    if [ "$pinned" != "$version" ]; then
        echo "deno-pin-check: .deno-sha256 is for deno '$pinned', and .deno-version pins '$version'." >&2
        exit 1
    fi
    targets="$(sed -n 's/.*deno_target=\([a-z0-9_-]*\) ;;.*/\1/p' bootstrap)"
    targets="$(printf '%s\n' $targets x86_64-unknown-linux-gnu | sort -u)"
    if [ "$(printf '%s\n' $targets | wc -l | tr -d ' ')" -ne 4 ]; then
        echo "deno-pin-check: could not read the four targets from ./bootstrap." >&2
        exit 1
    fi
    for target in $targets; do
        if ! grep -Eq "^[0-9a-f]{64}  deno-${target}\.zip\$" .deno-sha256; then
            echo "deno-pin-check: .deno-sha256 has no SHA-256 for deno-${target}.zip." >&2
            exit 1
        fi
    done
    echo "deno-pin-check: .deno-sha256 covers deno $version for $(printf '%s\n' $targets | wc -l | tr -d ' ') targets"

# Check that CI still invokes every recipe the local gate is made of.
#
# The other half of gate parity. CI runs these recipes rather than its own copy
# of their commands, so the commands cannot drift — but a member can still be
# dropped from CI, or added to `build` and never wired into CI, which is how
# `mdbook build` came to run in CI and nowhere else. This compares the two
# lists: every dependency of `build` must appear in .github/workflows/ci.yml as
# a `run:` step invoking `just <recipe>`. It also checks the members of `build`
# against the `expected` list in this recipe, so a member added to or removed
# from `build` without a matching edit here fails.
#
# What it checks is narrow, and the narrowness is the point of this paragraph.
# It checks that the text of a `run: just <member>` step is present in the
# workflow file. It does not check that the step is reached: dropping a job from
# the `ci` aggregate's `needs:`, narrowing `on:`, or adding an `if:` that never
# holds all leave this green while the two gates genuinely diverge. It also says
# nothing about `verify`, `lint-commits`, and `pre-push`, none of which are
# dependencies of `build`.
#
# Whole-line YAML comments are excluded, so a recipe named only in a comment —
# this workflow's own header names several — does not satisfy the check. A
# trailing comment on a real step does not break it, and neither does a `name:`
# on the step, because the pattern is not anchored to the start of the line:
# five steps in that workflow already use the `name:` + `run:` form, so
# requiring gate steps to stay unnamed would have been a rule nothing announced,
# enforced by a check whose remedy degrades the Actions UI.
#
# What does make it go red while CI genuinely runs the member: a block scalar
# (`run: |`), a folded scalar (`run: >-`), a quoted `"just check"`, `just
# $RECIPE` with the name in `env:`, a trailing argument (`just check --quiet`),
# and a backslash continuation. All seven fail closed, so none can hide a
# divergence — but five install steps in that workflow already use `run: |`, so
# wrapping a gate step is a plausible edit, and the message will name the member
# rather than the form that defeated the pattern.
gate-parity:
    #!/usr/bin/env bash
    set -euo pipefail
    workflow=.github/workflows/ci.yml
    if [ ! -f "$workflow" ]; then
        echo "gate-parity: $workflow is missing." >&2
        exit 1
    fi
    members="$(just --dump | sed -n 's/^build:[[:space:]]*//p')"
    if [ -z "$members" ]; then
        echo "gate-parity: could not read the dependencies of 'build' from the justfile." >&2
        exit 1
    fi
    # The members `build` is expected to have. A member is stated here and on
    # the `build:` line, so removing or adding one has to be done twice. Without
    # this list the check would read its expectation from the line under test,
    # and a member removed from that line would only shrink what is checked.
    expected="toolchain-check gate-parity deno-pin-check install-check fmt-check book-check link-check doc-path-check story-id-check ts-check ts-npm-check freeze-check compile test-backend test-cli test-rest test-features lint wasm-check compat-check demo ts-e2e cabin-ws-demo check"
    removed="$(comm -23 <(printf '%s\n' $expected | sort) <(printf '%s\n' $members | sort) | paste -sd' ' -)"
    added="$(comm -13 <(printf '%s\n' $expected | sort) <(printf '%s\n' $members | sort -u) | paste -sd' ' -)"
    duplicated="$(printf '%s\n' $members | sort | uniq -d | paste -sd' ' -)"
    if [ -n "$removed" ] || [ -n "$added" ] || [ -n "$duplicated" ]; then
        [ -z "$removed" ] || echo "gate-parity: removed from 'build': $removed" >&2
        [ -z "$added" ] || echo "gate-parity: added to 'build': $added" >&2
        [ -z "$duplicated" ] || echo "gate-parity: listed twice in 'build': $duplicated" >&2
        echo "gate-parity: update the expected list in the gate-parity recipe to match 'build'." >&2
        exit 1
    fi
    steps="$(grep -vE '^[[:space:]]*#' "$workflow")"
    missing=""
    for member in $members; do
        # A here-string, not a pipe: under `pipefail`, `grep -q` ends at its
        # first match, and a `printf` still writing into the pipe is then
        # ended by SIGPIPE, which counts the member as missing.
        if ! grep -qE "run:[[:space:]]+just $member[[:space:]]*(#.*)?\$" <<<"$steps"; then
            missing="$missing $member"
        fi
    done
    if [ -n "$missing" ]; then
        echo "gate-parity: $workflow does not invoke:$missing" >&2
        echo "gate-parity: every member of 'just build' has to run in CI too." >&2
        exit 1
    fi
    echo "gate-parity: ci.yml invokes all $(echo $members | wc -w | tr -d ' ') members of 'just build'."

# Run the ignored toolchain HTTP test first (requires a local TCP listener),
# then fixture-release checks of both installers and the Deno ZIP verifier.
# Bash uses file://; the optional PowerShell branch needs pwsh and uses a local
# Python HTTP server to exercise HTTP downloads through Net.WebRequest.
install-check:
    #!/usr/bin/env bash
    set -euo pipefail
    cargo test --locked -p ridl-cli --test toolchain_http -- --ignored
    scratch="$(mktemp -d)"
    http_pid=""
    trap 'rm -rf "$scratch"; [ -n "$http_pid" ] && kill "$http_pid" 2>/dev/null; true' EXIT
    repo="$PWD"
    mkdir -p "$scratch/tmp"
    export TMPDIR="$scratch/tmp" TMP="$scratch/tmp" TEMP="$scratch/tmp"
    export HOME="$scratch/home" XDG_DATA_HOME="$scratch/xdg data" LOCALAPPDATA="$scratch/local data"
    export RIDL_TOOLCHAIN_DIR="$scratch/toolchain root" RIDL_INSTALL_DIR="$scratch/path dir"
    export RIDL_INSTALL_BASE_URL="file://$scratch/release"
    unset RIDL_INSTALL_DRY_RUN RIDL_INSTALL_BINARY
    version="editor-v0.23.0"
    export RIDL_VERSION="$version"
    url="$(RIDL_INSTALL_DRY_RUN=1 bash install.sh)"
    tarball="$(basename "$url")"
    reldir="$scratch/release/$version"
    mkdir -p "$reldir" "$HOME"
    printf '#!/bin/sh\necho "ridl 0.23.0"\n' > "$reldir/ridl"
    printf '#!/bin/sh\necho "ridlc 0.23.0"\n' > "$reldir/ridlc"
    printf 'ridl 0.23.0\n' > "$reldir/ridl.exe"
    printf 'ridlc 0.23.0\n' > "$reldir/ridlc.exe"
    printf 'fixture license\n' > "$reldir/LICENSE"
    printf 'fixture notices\n' > "$reldir/THIRD-PARTY-NOTICES.txt"
    checksum() {
        if command -v sha256sum >/dev/null 2>&1; then sha256sum "$1"; else shasum -a 256 "$1"; fi
    }
    pack() {
        (cd "$reldir" && tar czf "$1" "$2" LICENSE THIRD-PARTY-NOTICES.txt && checksum "$1" > "$1.sha256")
    }
    pack "$tarball" ridl
    pack "${tarball/ridl-/ridlc-}" ridlc
    pack ridl-x86_64-pc-windows-msvc.tar.gz ridl.exe
    pack ridlc-x86_64-pc-windows-msvc.tar.gz ridlc.exe
    cp "$reldir/$tarball" "$scratch/good.tar.gz"
    cp "$reldir/$tarball.sha256" "$scratch/good.sha256"
    assert_layout() {
        test -f "$RIDL_TOOLCHAIN_DIR/versions/0.23.0/.complete"
        test ! -s "$RIDL_TOOLCHAIN_DIR/versions/0.23.0/.complete"
        test -f "$RIDL_TOOLCHAIN_DIR/versions/0.23.0/ridl"
        cmp "$RIDL_TOOLCHAIN_DIR/versions/0.23.0/ridl" "$RIDL_INSTALL_DIR/ridl"
        test ! -L "$RIDL_INSTALL_DIR/ridl"
        cmp "$reldir/LICENSE" "$RIDL_TOOLCHAIN_DIR/versions/0.23.0/LICENSE"
        cmp "$reldir/THIRD-PARTY-NOTICES.txt" "$RIDL_TOOLCHAIN_DIR/versions/0.23.0/THIRD-PARTY-NOTICES.txt"
        test "$(find "$RIDL_TOOLCHAIN_DIR/versions/0.23.0" -type f | wc -l | tr -d ' ')" = 4
        test "$("$RIDL_INSTALL_DIR/ridl" --version)" = 'ridl 0.23.0'
        test -z "$(find "$RIDL_TOOLCHAIN_DIR/versions" -name '.tmp-*')"
        test -z "$(find "$RIDL_INSTALL_DIR" -name '.ridl.*')"
    }
    install_bare_and_tag_versions_share_layout() {
        test "$(RIDL_VERSION=0.23.0 RIDL_INSTALL_DRY_RUN=1 bash install.sh)" = "$url"
        test ! -e "$RIDL_TOOLCHAIN_DIR"
        test ! -e "$RIDL_INSTALL_DIR"
        RIDL_VERSION=0.23.0 bash install.sh
        assert_layout
        RIDL_VERSION=editor-v00.023.000 bash install.sh
        assert_layout
        for invalid in 0.23 0.23.0-rc1 editor-veditor-v0.23.0 ' 0.23.0' 4294967296.23.0; do
            if (source <(sed '$d' install.sh); normalise_version "$invalid"); then return 1; fi
        done
    }
    install_reuses_complete_release_without_download() {
        mv "$scratch/release" "$scratch/unavailable"
        rm "$RIDL_INSTALL_DIR/ridl"
        bash install.sh
        test -x "$RIDL_TOOLCHAIN_DIR/versions/0.23.0/ridl"
        test -f "$RIDL_TOOLCHAIN_DIR/versions/0.23.0/ridl"
        cmp "$RIDL_TOOLCHAIN_DIR/versions/0.23.0/ridl" "$RIDL_INSTALL_DIR/ridl"
        bash install.sh
        test -z "$(find "$RIDL_INSTALL_DIR" -name '.ridl.*')"
        mv "$scratch/unavailable" "$scratch/release"
    }
    install_preserves_damaged_version() {
        local root="$scratch/damaged root" variant
        for variant in missing marker-directory marker-nonempty missing-binary; do
            local dir="$root/$variant/versions/0.23.0"
            mkdir -p "$dir"
            printf 'preserve\n' > "$dir/sentinel"
            cp "$reldir/ridl" "$dir/ridl"
            case "$variant" in
                marker-directory) mkdir "$dir/.complete" ;;
                marker-nonempty) printf damaged > "$dir/.complete" ;;
                missing-binary) touch "$dir/.complete"; rm "$dir/ridl" ;;
            esac
            cp -R "$dir" "$scratch/before-$variant"
            if RIDL_TOOLCHAIN_DIR="$root/$variant" bash install.sh 2>"$scratch/damage.err"; then return 1; fi
            grep -qF "$dir" "$scratch/damage.err"
            diff -r "$scratch/before-$variant" "$dir"
        done
    }
    install_tamper_leaves_no_version_or_path_copy() {
        local root="$scratch/tamper root" dest="$scratch/tamper path"
        printf '#!/bin/sh\necho tampered\n' > "$reldir/ridl"
        (cd "$reldir" && tar czf "$tarball" ridl LICENSE THIRD-PARTY-NOTICES.txt)
        if RIDL_TOOLCHAIN_DIR="$root" RIDL_INSTALL_DIR="$dest" bash install.sh 2>"$scratch/tamper.err"; then return 1; fi
        grep -qi checksum "$scratch/tamper.err"
        test ! -e "$root/versions/0.23.0"
        test ! -e "$dest/ridl"
        test -z "$(find "$root/versions" -name '.tmp-*')"
        cp "$scratch/good.tar.gz" "$reldir/$tarball"
        cp "$scratch/good.sha256" "$reldir/$tarball.sha256"
        printf '#!/bin/sh\necho "ridl 0.23.0"\n' > "$reldir/ridl"
    }
    install_ridlc_remains_flat() {
        local root="$scratch/ridlc root" dest="$scratch/ridlc path"
        RIDL_TOOLCHAIN_DIR="$root" RIDL_INSTALL_DIR="$dest" RIDL_INSTALL_BINARY=ridlc bash install.sh
        test "$("$dest/ridlc")" = 'ridlc 0.23.0'
        test ! -e "$root"
        test ! -L "$dest/ridlc"
    }
    install_older_release_remains_flat() {
        cp -R "$reldir" "$scratch/release/editor-v0.22.9"
        RIDL_TOOLCHAIN_DIR="$scratch/old root" RIDL_INSTALL_DIR="$scratch/old path" RIDL_VERSION=editor-v0.22.9 bash install.sh
        test -x "$scratch/old path/ridl"
        test ! -e "$scratch/old root"
        # Historical tags remain usable without a toolchain directory.
        for tag in editor-vold-fixture editor-v0.23.0-rc1 custom-tag; do
            cp -R "$reldir" "$scratch/release/$tag"
            RIDL_TOOLCHAIN_DIR="$scratch/old root" RIDL_INSTALL_DIR="$scratch/old path" RIDL_VERSION="$tag" bash install.sh
            test ! -e "$scratch/old root"
        done
    }
    install_platform_roots_and_spaces() {
        mkdir -p "$scratch/uname"
        printf '#!/bin/sh\ncase "$1" in -s) echo "$TEST_OS";; -m) echo x86_64;; esac\n' > "$scratch/uname/uname"
        chmod +x "$scratch/uname/uname"
        local os root target
        for os in Linux Darwin; do
            if [ "$os" = Linux ]; then
                root="$XDG_DATA_HOME/ridl"; target=x86_64-unknown-linux-gnu
            else
                root="$HOME/Library/Application Support/ridl"; target=x86_64-apple-darwin
            fi
            pack "ridl-$target.tar.gz" ridl
            env -u RIDL_TOOLCHAIN_DIR TEST_OS="$os" PATH="$scratch/uname:$PATH" bash install.sh
            test -f "$root/versions/0.23.0/.complete"
            cmp "$root/versions/0.23.0/ridl" "$RIDL_INSTALL_DIR/ridl"
        done
        env -u RIDL_TOOLCHAIN_DIR -u XDG_DATA_HOME TEST_OS=Linux PATH="$scratch/uname:$PATH" bash install.sh
        test -f "$HOME/.local/share/ridl/versions/0.23.0/.complete"
    }
    install_refuses_a_relative_toolchain_dir() {
        local status=0
        (cd "$scratch" && RIDL_TOOLCHAIN_DIR="relative root" bash "$repo/install.sh") 2>"$scratch/relative.err" || status=$?
        test "$status" = 1
        grep -qF "RIDL_TOOLCHAIN_DIR must be an absolute path" "$scratch/relative.err"
        test ! -e "$scratch/relative root"
    }
    install_rejects_invalid_archives() {
        local kind root dest
        for kind in missing-file duplicate symlink unexpected-file invalid-gzip wrong-checksum-name extra-checksum-line oversize-checksum oversize-archive; do
            root="$scratch/unsafe-$kind"; dest="$scratch/unsafe-path-$kind"
            cp "$scratch/good.tar.gz" "$reldir/$tarball"
            cp "$scratch/good.sha256" "$reldir/$tarball.sha256"
            case "$kind" in
                missing-file) (cd "$reldir" && tar czf "$tarball" ridl LICENSE) ;;
                duplicate) (cd "$reldir" && tar czf "$tarball" ridl LICENSE THIRD-PARTY-NOTICES.txt ridl) ;;
                symlink)
                    mv "$reldir/ridl" "$scratch/saved-binary"
                    ln -s "$scratch/saved-binary" "$reldir/ridl"
                    (cd "$reldir" && tar czf "$tarball" ridl LICENSE THIRD-PARTY-NOTICES.txt)
                    rm "$reldir/ridl"; mv "$scratch/saved-binary" "$reldir/ridl" ;;
                unexpected-file) (cd "$reldir" && tar czf "$tarball" ridl LICENSE THIRD-PARTY-NOTICES.txt ridlc) ;;
                invalid-gzip) printf 'not gzip\n' > "$reldir/$tarball" ;;
                wrong-checksum-name) sed "s/$tarball/not-the-archive.tar.gz/" "$scratch/good.sha256" > "$reldir/$tarball.sha256" ;;
                extra-checksum-line) printf '\n' >> "$reldir/$tarball.sha256" ;;
                oversize-archive) dd if=/dev/zero of="$reldir/$tarball" bs=1 count=1 seek=268435456 2>/dev/null ;;
                oversize-checksum) dd if=/dev/zero of="$reldir/$tarball.sha256" bs=4097 count=1 2>/dev/null ;;
            esac
            case "$kind" in wrong-checksum-name | extra-checksum-line | oversize-checksum | oversize-archive) ;; *) (cd "$reldir" && checksum "$tarball" > "$tarball.sha256") ;; esac
            if RIDL_TOOLCHAIN_DIR="$root" RIDL_INSTALL_DIR="$dest" bash install.sh 2>"$scratch/unsafe.err"; then echo "accepted $kind" >&2; return 1; fi
            case "$kind" in oversize-*) grep -qi exceed "$scratch/unsafe.err" ;; esac
            test ! -e "$root/versions/0.23.0"
            test ! -e "$dest/ridl"
            test -z "$(find "$root/versions" -name '.tmp-*')"
        done
        cp "$scratch/good.tar.gz" "$reldir/$tarball"
        cp "$scratch/good.sha256" "$reldir/$tarball.sha256"
    }
    install_preserves_directory_appearing_before_publish() {
        local root="$scratch/appearing root" dest="$scratch/appearing path"
        mkdir -p "$scratch/mv"
        cat > "$scratch/mv/mv" <<'MV'
    #!/bin/sh
    for arg in "$@"; do
        if [ "$arg" = "$TEST_APPEAR" ] || [ "$arg" = "${TEST_APPEAR%/*}/" ]; then
            mkdir -p "$TEST_APPEAR"
            printf 'preserve\n' > "$TEST_APPEAR/sentinel"
            break
        fi
    done
    exec /bin/mv "$@"
    MV
        chmod +x "$scratch/mv/mv"
        if TEST_APPEAR="$root/versions/0.23.0" PATH="$scratch/mv:$PATH" RIDL_TOOLCHAIN_DIR="$root" RIDL_INSTALL_DIR="$dest" bash install.sh 2>"$scratch/appearing.err"; then return 1; fi
        test "$(cat "$root/versions/0.23.0/sentinel")" = preserve
        test "$(find "$root/versions/0.23.0" -mindepth 1 | wc -l | tr -d ' ')" = 1
        grep -Fq "$root/versions/0.23.0" "$scratch/appearing.err"
        test ! -e "$dest/ridl"
        test -z "$(find "$root/versions" -name '.tmp-*')"
    }
    install_removes_only_its_own_stale_script_stage() {
        local root="$scratch/stale script root" dest="$scratch/stale script path"
        RIDL_TOOLCHAIN_DIR="$root" RIDL_INSTALL_DIR="$dest" bash -c '
            set -euo pipefail
            versions="$RIDL_TOOLCHAIN_DIR/versions"
            mkdir -p "$versions/.tmp-script-0.23.0-$$"
            printf "stale bytes\n" > "$versions/.tmp-script-0.23.0-$$/leftover"
            mkdir "$versions/.tmp-script-0.23.0-0"
            printf "preserve\n" > "$versions/.tmp-script-0.23.0-0/sentinel"
            exec bash install.sh
        '
        test "$(cat "$root/versions/.tmp-script-0.23.0-0/sentinel")" = preserve
        test "$(find "$root/versions" -name '.tmp-*' | wc -l | tr -d ' ')" = 1 || {
            echo 'install-check: own stale script stage remains or an unexpected stage was created' >&2
            return 1
        }
        test -f "$root/versions/0.23.0/.complete"
        cmp "$root/versions/0.23.0/ridl" "$dest/ridl"
    }
    install_removes_old_script_stages_of_its_version() {
        local root="$scratch/old stages root" dest="$scratch/old stages path" versions name
        versions="$root/versions"
        mkdir -p "$versions/.tmp-script-0.23.0-111" "$versions/.tmp-script-0.23.0-222" \
            "$versions/.tmp-script-0.22.9-333" "$versions/.tmp-script-0.23.0-4x4" \
            "$versions/.tmp-0.23.0-555" "$versions/.tmp-script-0.23.0-777"
        : > "$versions/.tmp-script-0.23.0-666"
        for name in .tmp-script-0.23.0-111 .tmp-script-0.22.9-333 .tmp-script-0.23.0-4x4 .tmp-0.23.0-555 .tmp-script-0.23.0-666; do
            python3 -c 'import os,sys,time; t=time.time()-24.1*3600; os.utime(sys.argv[1],(t,t))' "$versions/$name"
        done
        python3 -c 'import os,sys,time; t=time.time()-23.9*3600; os.utime(sys.argv[1],(t,t))' "$versions/.tmp-script-0.23.0-777"
        RIDL_TOOLCHAIN_DIR="$root" RIDL_INSTALL_DIR="$dest" bash install.sh
        test ! -e "$versions/.tmp-script-0.23.0-111"
        for name in .tmp-script-0.23.0-222 .tmp-script-0.23.0-777 .tmp-script-0.22.9-333 .tmp-script-0.23.0-4x4 .tmp-0.23.0-555 .tmp-script-0.23.0-666; do
            test -e "$versions/$name" || {
                echo "install-check: $name was removed" >&2
                return 1
            }
        done
        test -f "$versions/0.23.0/.complete"
    }
    install_keeps_a_stage_whose_name_has_a_newline() {
        local root="$scratch/newline root" dest="$scratch/newline path" versions work="$scratch/newline work"
        versions="$root/versions"
        mkdir -p "$work" "$versions/.tmp-script-0.23.0-1"$'\n'"222" "$versions/.tmp-script-0.23.0-333" "$versions/sibling"
        : > "$work/222"
        python3 -c 'import os,sys,time; t=time.time()-24.1*3600; [os.utime(p,(t,t)) for p in sys.argv[1:]]' "$versions/.tmp-script-0.23.0-1"$'\n'"222" "$versions/.tmp-script-0.23.0-333" "$work/222"
        (cd "$work" && RIDL_TOOLCHAIN_DIR="$root" RIDL_INSTALL_DIR="$dest" bash "$repo/install.sh")
        # The loop ran: the old digit-suffixed stage is gone. The name with a
        # newline is not a digit suffix, so it stays whole and is not split into
        # words, one of which names a file in the working directory.
        test ! -e "$versions/.tmp-script-0.23.0-333"
        test -d "$versions/.tmp-script-0.23.0-1"$'\n'"222"
        test -d "$versions/sibling"
        test -f "$work/222"
        test -f "$versions/0.23.0/.complete"
    }
    install_keeps_an_aged_symlinked_stage_and_its_target() {
        local root="$scratch/symlink stage root" dest="$scratch/symlink stage path" versions target="$scratch/symlink stage target"
        versions="$root/versions"
        mkdir -p "$versions" "$target"
        printf 'keep\n' > "$target/sentinel"
        ln -s "$target" "$versions/.tmp-script-0.23.0-888"
        python3 -c 'import os,sys,time; t=time.time()-24.1*3600; os.utime(sys.argv[1],(t,t),follow_symlinks=False)' "$versions/.tmp-script-0.23.0-888"
        RIDL_TOOLCHAIN_DIR="$root" RIDL_INSTALL_DIR="$dest" bash install.sh
        test -L "$versions/.tmp-script-0.23.0-888"
        test "$(cat "$target/sentinel")" = keep
        test -f "$versions/0.23.0/.complete"
    }
    install_continues_when_an_old_stage_cannot_be_removed() {
        local root="$scratch/stuck stage root" dest="$scratch/stuck stage path" versions stage
        versions="$root/versions"; stage="$versions/.tmp-script-0.23.0-999"
        mkdir -p "$stage/locked"
        : > "$stage/locked/file"
        chmod 555 "$stage/locked"
        python3 -c 'import os,sys,time; t=time.time()-24.1*3600; os.utime(sys.argv[1],(t,t))' "$stage"
        if [ "$(id -u)" = 0 ]; then
            echo "install-check: skipped install_continues_when_an_old_stage_cannot_be_removed (root ignores directory permissions)" >&2
            chmod -R u+w "$stage"
            return 0
        fi
        RIDL_TOOLCHAIN_DIR="$root" RIDL_INSTALL_DIR="$dest" bash install.sh 2>"$scratch/stuck.err"
        grep -qF "could not remove the old stage" "$scratch/stuck.err"
        test -f "$versions/0.23.0/.complete"
        cmp "$versions/0.23.0/ridl" "$dest/ridl"
        chmod -R u+w "$stage"
    }
    install_reports_a_failed_mv() {
        local root="$scratch/failed mv root" dest="$scratch/failed mv path"
        mkdir -p "$scratch/fail-mv"
        printf '#!/bin/sh\n[ "$1" = -n ] && exit 1\nexec /bin/mv "$@"\n' > "$scratch/fail-mv/mv"
        chmod +x "$scratch/fail-mv/mv"
        if PATH="$scratch/fail-mv:$PATH" RIDL_TOOLCHAIN_DIR="$root" RIDL_INSTALL_DIR="$dest" bash install.sh 2>"$scratch/mv.err"; then return 1; fi
        grep -qF "could not move the staged release" "$scratch/mv.err"
        ! grep -qF "appeared" "$scratch/mv.err"
        test ! -e "$root/versions/0.23.0"; test ! -e "$dest/ridl"
        test -z "$(find "$root/versions" -name '.tmp-*')"
    }
    install_reuses_complete_directory_appearing_at_rename() {
        local status root dest
        mkdir -p "$scratch/race-mv"
        cat > "$scratch/race-mv/mv" <<'MV'
    #!/bin/sh
    if [ "$1" = -n ]; then
        mkdir -p "$TEST_APPEAR"
        printf '#!/bin/sh\necho "concurrent release"\n' > "$TEST_APPEAR/ridl"
        chmod +x "$TEST_APPEAR/ridl"
        printf 'concurrent license\n' > "$TEST_APPEAR/LICENSE"
        printf 'concurrent notices\n' > "$TEST_APPEAR/THIRD-PARTY-NOTICES.txt"
        : > "$TEST_APPEAR/.complete"
        # Model both BSD and GNU skipped-rename exit statuses, leaving source intact.
        exit "$TEST_MV_STATUS"
    fi
    exec /bin/mv "$@"
    MV
        chmod +x "$scratch/race-mv/mv"
        for status in 0 1; do
            root="$scratch/complete race root $status"; dest="$scratch/complete race path $status"
            TEST_APPEAR="$root/versions/0.23.0" TEST_MV_STATUS="$status" PATH="$scratch/race-mv:$PATH" \
                RIDL_TOOLCHAIN_DIR="$root" RIDL_INSTALL_DIR="$dest" bash install.sh || {
                    echo "install-check: complete concurrent directory was not reused after mv status $status" >&2
                    return 1
                }
            test "$("$dest/ridl")" = 'concurrent release'
            cmp "$root/versions/0.23.0/ridl" "$dest/ridl"
            test "$(cat "$root/versions/0.23.0/LICENSE")" = 'concurrent license'
            test "$(cat "$root/versions/0.23.0/THIRD-PARTY-NOTICES.txt")" = 'concurrent notices'
            test -f "$root/versions/0.23.0/.complete"
            test ! -s "$root/versions/0.23.0/.complete"
            test "$(find "$root/versions/0.23.0" -mindepth 1 | wc -l | tr -d ' ')" = 4
            test -z "$(find "$root/versions" -name '.tmp-*')"
        done
    }
    # Cases are functions so failures identify the behavior under test.
    for case in install_bare_and_tag_versions_share_layout install_reuses_complete_release_without_download install_preserves_damaged_version install_tamper_leaves_no_version_or_path_copy install_ridlc_remains_flat install_older_release_remains_flat install_platform_roots_and_spaces install_refuses_a_relative_toolchain_dir install_rejects_invalid_archives install_preserves_directory_appearing_before_publish install_removes_only_its_own_stale_script_stage install_removes_old_script_stages_of_its_version install_keeps_a_stage_whose_name_has_a_newline install_keeps_an_aged_symlinked_stage_and_its_target install_continues_when_an_old_stage_cannot_be_removed install_reports_a_failed_mv install_reuses_complete_directory_appearing_at_rename; do
        echo "install-check: $case"
        "$case"
    done
    if RIDL_INSTALL_BINARY=bogus bash install.sh 2>"$scratch/bad-binary.err"; then exit 1; fi
    grep -q "RIDL_INSTALL_BINARY must be 'ridl' or 'ridlc'" "$scratch/bad-binary.err"

    if command -v pwsh >/dev/null 2>&1; then
        # Use the same isolated fixtures, with a Windows binary and HTTP origin.
        http_port="$(python3 -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1]); s.close()')"
        python3 -m http.server "$http_port" --bind 127.0.0.1 --directory "$scratch/release" >"$scratch/http.log" 2>&1 &
        http_pid=$!
        for _ in $(seq 1 50); do
            curl -fsS "http://127.0.0.1:$http_port/" >/dev/null 2>&1 && break
            sleep 0.1
        done
        RIDL_INSTALL_BASE_URL="http://127.0.0.1:$http_port" RIDL_TOOLCHAIN_DIR="$scratch/ps root" RIDL_INSTALL_DIR="$scratch/ps path" \
            pwsh -NoProfile -Command '
                function Assert($Condition, $Message) { if (-not $Condition) { throw $Message } }
                $root = $env:RIDL_TOOLCHAIN_DIR; $dest = $env:RIDL_INSTALL_DIR
                $savedError = $ErrorActionPreference; $savedProgress = $ProgressPreference
                $savedTls = [Net.ServicePointManager]::SecurityProtocol
                $env:RIDL_VERSION = "0.23.0"; $env:RIDL_INSTALL_DRY_RUN = "1"
                $url = ./install.ps1
                Assert ($url -eq "$env:RIDL_INSTALL_BASE_URL/editor-v0.23.0/ridl-x86_64-pc-windows-msvc.tar.gz") "dry-run URL"
                Assert (-not (Test-Path -LiteralPath $root)) "dry-run created root"
                Remove-Item Env:RIDL_INSTALL_DRY_RUN
                Write-Host "install-check: PowerShell install_bare_and_tag_versions_share_layout"
                ./install.ps1
                $release = Join-Path $root "versions/0.23.0"
                $marker = Join-Path $release ".complete"
                Assert ((Test-Path -LiteralPath $marker -PathType Leaf) -and (Get-Item -LiteralPath $marker -Force).Length -eq 0) "marker"
                Assert ((Get-FileHash (Join-Path $release "ridl.exe")).Hash -eq (Get-FileHash (Join-Path $dest "ridl.exe")).Hash) "PATH copy"
                Assert ((Get-Content (Join-Path $dest "ridl.exe") -Raw).Trim() -eq "ridl 0.23.0") "binary content"
                Assert (-not (Get-Item (Join-Path $dest "ridl.exe")).LinkType) "PATH symlink"
                Assert ((Get-Content (Join-Path $release "LICENSE") -Raw).Trim() -eq "fixture license") "license"
                Assert ((Get-Content (Join-Path $release "THIRD-PARTY-NOTICES.txt") -Raw).Trim() -eq "fixture notices") "notices"
                Assert (@(Get-ChildItem -LiteralPath $release -Force).Count -eq 4) "release contents"
                Write-Host "install-check: PowerShell install_reuses_complete_release_without_download"
                $env:RIDL_VERSION = "editor-v0.23.0"; $source = $env:RIDL_INSTALL_BASE_URL
                $env:RIDL_INSTALL_BASE_URL = "$source/unavailable"
                Remove-Item (Join-Path $dest "ridl.exe")
                ./install.ps1
                Assert (Test-Path (Join-Path $release "ridl.exe")) "moved versioned binary"
                Assert (Test-Path (Join-Path $dest "ridl.exe")) "offline reuse"
                Assert ((Get-FileHash (Join-Path $release "ridl.exe")).Hash -eq (Get-FileHash (Join-Path $dest "ridl.exe")).Hash) "offline copy content"
                Assert ($ErrorActionPreference -eq $savedError -and $ProgressPreference -eq $savedProgress -and [Net.ServicePointManager]::SecurityProtocol -eq $savedTls) "preference restoration"
                $env:RIDL_INSTALL_BASE_URL = $source
                Write-Host "install-check: PowerShell install_preserves_damaged_version"
                Remove-Item -LiteralPath $marker -Force
                Assert (-not (Test-Path -LiteralPath $marker)) "damage fixture still has marker"
                $before = (Get-FileHash (Join-Path $release "ridl.exe")).Hash
                try { ./install.ps1; throw "accepted damage" } catch { Assert ($_.ToString().Contains($release)) "damage must name directory" }
                Assert ((Get-FileHash (Join-Path $release "ridl.exe")).Hash -eq $before) "modified damage"
                Write-Host "install-check: PowerShell install_ridlc_remains_flat"
                $env:RIDL_TOOLCHAIN_DIR = "$root-ridlc"; $env:RIDL_INSTALL_BINARY = "ridlc"
                ./install.ps1
                Assert (-not (Test-Path $env:RIDL_TOOLCHAIN_DIR)) "ridlc used versions"
                Assert ((Get-Content (Join-Path $dest "ridlc.exe") -Raw).Trim() -eq "ridlc 0.23.0") "ridlc content"
                Remove-Item Env:RIDL_INSTALL_BINARY
                $env:RIDL_VERSION = "editor-v0.22.9"; ./install.ps1
                Assert (-not (Test-Path $env:RIDL_TOOLCHAIN_DIR)) "old release used versions"
                $env:RIDL_VERSION = "0.23.0"
                Write-Host "install-check: PowerShell install_refuses_a_relative_toolchain_dir"
                $env:RIDL_TOOLCHAIN_DIR = "relative root"
                $failure = $null
                try { ./install.ps1 } catch { $failure = $_ }
                Assert ($null -ne $failure -and $failure.ToString().Contains("RIDL_TOOLCHAIN_DIR must be an absolute path")) "relative root accepted"
                Assert (-not (Test-Path -LiteralPath "relative root")) "relative root created"
                Write-Host "install-check: PowerShell install_platform_roots_and_spaces"
                Remove-Item Env:RIDL_TOOLCHAIN_DIR; Remove-Item Env:RIDL_INSTALL_DIR
                ./install.ps1
                Assert (Test-Path (Join-Path $env:LOCALAPPDATA "ridl/versions/0.23.0/.complete")) "Windows root"
                Assert (Test-Path (Join-Path $env:LOCALAPPDATA "Programs/ridl/ridl.exe")) "Windows PATH directory"
            '
        RIDL_INSTALL_BASE_URL="http://127.0.0.1:$http_port" RIDL_TOOLCHAIN_DIR="$scratch/ps stage root" RIDL_INSTALL_DIR="$scratch/ps stage path" \
            pwsh -NoProfile -Command '
                function Assert($Condition, $Message) { if (-not $Condition) { throw $Message } }
                $env:RIDL_VERSION = "0.23.0"; $env:RIDL_INSTALL_DRY_RUN = "1"
                . ./install.ps1 | Out-Null
                Remove-Item Env:RIDL_INSTALL_DRY_RUN
                $ErrorActionPreference = "Stop"
                Write-Host "install-check: PowerShell install_removes_only_its_own_stale_script_stage"
                $root = $env:RIDL_TOOLCHAIN_DIR; $dest = $InstallDir
                $versions = Join-Path $root "versions"
                $own = Join-Path $versions ".tmp-script-0.23.0-$PID"
                $other = Join-Path $versions ".tmp-script-0.23.0-0"
                New-Item -ItemType Directory -Path $own -Force | Out-Null
                New-Item -ItemType Directory -Path $other | Out-Null
                Set-Content (Join-Path $own "leftover") "stale bytes"
                Set-Content (Join-Path $other "sentinel") "preserve"
                Main
                Assert (-not (Test-Path -LiteralPath $own)) "own stale stage remains"
                Assert ((Get-Content (Join-Path $other "sentinel") -Raw).Trim() -eq "preserve") "modified unrelated stage"
                Assert (@(Get-ChildItem -LiteralPath $versions -Force -Filter ".tmp-*").Count -eq 1) "unexpected stage"
                Assert (Test-Path (Join-Path $versions "0.23.0/.complete")) "missing release"
                Assert ((Get-FileHash (Join-Path $versions "0.23.0/ridl.exe")).Hash -eq (Get-FileHash (Join-Path $dest "ridl.exe")).Hash) "PATH copy"

                Write-Host "install-check: PowerShell install_removes_old_script_stages_of_its_version"
                $oldRoot = "$root-old stages"; $env:RIDL_TOOLCHAIN_DIR = $oldRoot; $InstallDir = "$dest-old stages"
                $oldVersions = Join-Path $oldRoot "versions"
                New-Item -ItemType Directory -Path $oldVersions -Force | Out-Null
                $aged = @(".tmp-script-0.23.0-111", ".tmp-script-0.22.9-333", ".tmp-script-0.23.0-4x4", ".tmp-0.23.0-555")
                foreach ($name in $aged + @(".tmp-script-0.23.0-222")) {
                    New-Item -ItemType Directory -Path (Join-Path $oldVersions $name) | Out-Null
                }
                New-Item -ItemType File -Path (Join-Path $oldVersions ".tmp-script-0.23.0-666") | Out-Null
                New-Item -ItemType Directory -Path (Join-Path $oldVersions ".tmp-script-0.23.0-777") | Out-Null
                (Get-Item -LiteralPath (Join-Path $oldVersions ".tmp-script-0.23.0-777") -Force).LastWriteTimeUtc = (Get-Date).ToUniversalTime().AddHours(-23.9)
                foreach ($name in $aged + @(".tmp-script-0.23.0-666")) {
                    (Get-Item -LiteralPath (Join-Path $oldVersions $name) -Force).LastWriteTimeUtc = (Get-Date).ToUniversalTime().AddHours(-24.1)
                }
                Main
                Assert (-not (Test-Path -LiteralPath (Join-Path $oldVersions ".tmp-script-0.23.0-111"))) "old stage remains"
                foreach ($name in @(".tmp-script-0.23.0-222", ".tmp-script-0.23.0-777", ".tmp-script-0.22.9-333", ".tmp-script-0.23.0-4x4", ".tmp-0.23.0-555", ".tmp-script-0.23.0-666")) {
                    Assert (Test-Path -LiteralPath (Join-Path $oldVersions $name)) "$name was removed"
                }
                Assert (Test-Path (Join-Path $oldVersions "0.23.0/.complete")) "missing release"

                $env:RIDL_TOOLCHAIN_DIR = $root; $InstallDir = $dest
                $savedComplete = ${function:Test-CompleteRelease}
                foreach ($kind in @("complete", "damaged")) {
                    Write-Host "install-check: PowerShell install_directory_appearing_at_rename $kind"
                    $env:RIDL_TOOLCHAIN_DIR = "$root-$kind"; $InstallDir = "$dest-$kind"
                    $script:raceChecks = 0; $script:raceKind = $kind
                    function Test-CompleteRelease([string]$Directory) {
                        $script:raceChecks++
                        if ($script:raceChecks -eq 2) {
                            # Publish after the last check but before Directory.Move.
                            New-Item -ItemType Directory -Path $Directory | Out-Null
                            Set-Content (Join-Path $Directory "ridl.exe") "concurrent release"
                            if ($script:raceKind -eq "complete") {
                                Set-Content (Join-Path $Directory "LICENSE") "concurrent license"
                                Set-Content (Join-Path $Directory "THIRD-PARTY-NOTICES.txt") "concurrent notices"
                                [IO.File]::WriteAllBytes((Join-Path $Directory ".complete"), [byte[]]@())
                            }
                            return $false
                        }
                        & $savedComplete $Directory
                    }
                    try {
                        $release = Join-Path $env:RIDL_TOOLCHAIN_DIR "versions/0.23.0"
                        if ($kind -eq "complete") {
                            Main
                            Assert ((Get-Content (Join-Path $InstallDir "ridl.exe") -Raw).Trim() -eq "concurrent release") "did not reuse concurrent release"
                            Assert ((Get-Content (Join-Path $release "LICENSE") -Raw).Trim() -eq "concurrent license") "modified concurrent license"
                            Assert ((Get-Content (Join-Path $release "THIRD-PARTY-NOTICES.txt") -Raw).Trim() -eq "concurrent notices") "modified concurrent notices"
                            Assert (@(Get-ChildItem -LiteralPath $release -Force).Count -eq 4) "modified concurrent release"
                        } else {
                            $failure = $null
                            try { Main } catch { $failure = $_ }
                            Assert ($null -ne $failure -and $failure.ToString().Contains($release)) "damage refusal must name directory"
                            Assert (-not (Test-Path (Join-Path $InstallDir "ridl.exe"))) "published damaged release"
                            Assert (@(Get-ChildItem -LiteralPath $release -Force).Count -eq 1) "modified damaged directory"
                        }
                        Assert ((Get-Content (Join-Path $release "ridl.exe") -Raw).Trim() -eq "concurrent release") "modified concurrent binary"
                        Assert (@(Get-ChildItem -LiteralPath (Split-Path $release) -Force -Filter ".tmp-*").Count -eq 0) "stage remains after race"
                    } finally {
                        ${function:Test-CompleteRelease} = $savedComplete
                    }
                }
            '
        # Fresh root prevents the complete-release fast path masking corruption.
        printf 'tampered\n' > "$reldir/ridl.exe"
        (cd "$reldir" && tar czf ridl-x86_64-pc-windows-msvc.tar.gz ridl.exe LICENSE THIRD-PARTY-NOTICES.txt)
        if RIDL_INSTALL_BASE_URL="http://127.0.0.1:$http_port" RIDL_TOOLCHAIN_DIR="$scratch/ps tamper root" RIDL_INSTALL_DIR="$scratch/ps tamper path" pwsh -NoProfile -File ./install.ps1 2>"$scratch/ps-tamper.err"; then exit 1; fi
        grep -qi checksum "$scratch/ps-tamper.err"
        test ! -e "$scratch/ps tamper root/versions/0.23.0"
        test ! -e "$scratch/ps tamper path/ridl.exe"
        printf 'not gzip\n' > "$reldir/ridl-x86_64-pc-windows-msvc.tar.gz"
        (cd "$reldir" && checksum ridl-x86_64-pc-windows-msvc.tar.gz > ridl-x86_64-pc-windows-msvc.tar.gz.sha256)
        if RIDL_INSTALL_BASE_URL="http://127.0.0.1:$http_port" RIDL_TOOLCHAIN_DIR="$scratch/ps extraction root" RIDL_INSTALL_DIR="$scratch/ps extraction path" pwsh -NoProfile -File ./install.ps1 2>"$scratch/ps-extraction.err"; then exit 1; fi
        grep -qi 'tar extraction failed' "$scratch/ps-extraction.err"
        test ! -e "$scratch/ps extraction root/versions/0.23.0"
        test ! -e "$scratch/ps extraction path/ridl.exe"
        if RIDL_INSTALL_BINARY=bogus pwsh -NoProfile -File ./install.ps1 2>"$scratch/ps-bad.err"; then exit 1; fi
        grep -q "RIDL_INSTALL_BINARY must be 'ridl' or 'ridlc'" "$scratch/ps-bad.err"
        kill "$http_pid" 2>/dev/null || true
        http_pid=""
    else
        echo "install-check: pwsh not installed; PowerShell cases skipped"
    fi

    # scripts/verify-deno-zip.sh: a matching zip passes, and a different zip,
    # a target with no entry and a pin that is not 64 hexadecimal digits each
    # fail. The pin file is a temporary one, so the real pins are not read.
    verify="scripts/verify-deno-zip.sh"
    zip="$scratch/deno-fixture.zip"
    other="$scratch/deno-other.zip"
    printf 'fixture zip\n' > "$zip"
    printf 'another zip\n' > "$other"
    if command -v sha256sum >/dev/null 2>&1; then
        good_sum="$(sha256sum "$zip" | cut -d' ' -f1)"
    else
        good_sum="$(shasum -a 256 "$zip" | cut -d' ' -f1)"
    fi
    pins="$scratch/deno-pins"
    printf '%s  deno-fixture-target.zip\n' "$good_sum" > "$pins"
    bash "$verify" "$zip" fixture-target "$pins" >/dev/null
    if bash "$verify" "$other" fixture-target "$pins" 2>"$scratch/zip-mismatch.err"; then
        echo "install-check: verify-deno-zip.sh accepted a zip that differs from the pin" >&2
        exit 1
    fi
    grep -q "does not match the pinned SHA-256" "$scratch/zip-mismatch.err"
    if bash "$verify" "$zip" absent-target "$pins" 2>"$scratch/zip-absent.err"; then
        echo "install-check: verify-deno-zip.sh accepted a target that the pin file lacks" >&2
        exit 1
    fi
    grep -q "no valid SHA-256" "$scratch/zip-absent.err"
    printf '%s  deno-fixture-target.zip\n' "${good_sum:0:63}" > "$pins"
    if bash "$verify" "$zip" fixture-target "$pins" 2>"$scratch/zip-short.err"; then
        echo "install-check: verify-deno-zip.sh accepted a pin of 63 digits" >&2
        exit 1
    fi
    grep -q "no valid SHA-256" "$scratch/zip-short.err"
    echo "install-check: verify-deno-zip.sh passes a matching zip and rejects a mismatch, an absent target and a malformed pin"

# Check the TypeScript packages packages/ridl-runtime and
# packages/ridl-transport-ws with Deno: formatting and lint of their .ts files,
# a type check for Deno and a second one against the
# browser's DOM library (browser.deno.json), the unit tests under tests/, and a
# dry run of the publish. The unit tests are named by their directory, because
# a bare `deno test` also runs the end-to-end tests under e2e/, which need the
# server that `ts-e2e` builds. Needs no compilation, so `pre-push` runs it.
#
# Deno is guarded as ADR-0009 decision 10 requires: a missing `deno` fails with
# the command that installs it, never a skip. The pinned version is in
# .deno-version; CI installs that one, and `./bootstrap` installs it when no
# `deno` is on PATH. A different local version is not refused, for the reason
# ADR-0009 decision 8 gives for `just` and mdBook.
ts-check:
    #!/usr/bin/env bash
    set -euo pipefail
    if ! command -v deno >/dev/null 2>&1; then
        echo "ts-check: deno is required and is not on PATH." >&2
        echo "ts-check: run ./bootstrap, which installs the version in .deno-version, or see https://docs.deno.com/runtime/getting_started/installation/" >&2
        exit 1
    fi
    # The tests of ridl-runtime start a local HTTP server and read the test
    # assembler from the npm cache.
    (
        cd packages/ridl-runtime
        deno fmt --check
        deno lint
        deno check mod.ts
        deno check --config browser.deno.json mod.ts
        deno test --allow-read --allow-write --allow-net --allow-env tests/
        deno publish --dry-run --allow-dirty
    )
    cd packages/ridl-transport-ws
    deno fmt --check
    deno lint
    deno check mod.ts
    deno check --config browser.deno.json mod.ts
    deno test --allow-read tests/
    deno publish --dry-run --allow-dirty

# Build the npm packages of packages/ridl-runtime and packages/ridl-transport-ws
# into their npm/ directories and check each as a consumer would receive it:
# the built manifest, the files `npm pack` would publish, and an import by name from Node after installing the
# packed tarball. This is the artifact the `npm-release` workflow publishes, so
# a build that breaks it fails here and not at the tag. It needs network access,
# for dnt and the install.
ts-npm-check:
    #!/usr/bin/env bash
    set -euo pipefail
    for tool in deno node npm; do
        if ! command -v "$tool" >/dev/null 2>&1; then
            echo "ts-npm-check: $tool is required and is not on PATH." >&2
            exit 1
        fi
    done
    for package in ridl-runtime ridl-transport-ws; do
        (cd "packages/$package" && deno run -A scripts/verify_npm.ts)
    done

# Build `ridl-transport-ws` examples loopback_server and debug_gateway_fixture
# (the latter with descriptor), then run the package's Deno e2e/deno_test.ts
# and e2e/provide_test.ts against them. Tests start the executables from
# RIDL_TRANSPORT_WS_SERVER and RIDL_DEBUG_GATEWAY_FIXTURE respectively.
# Resolve both through `CARGO_TARGET_DIR` where set and pass absolute paths
# because the tests run from the package directory. The generated docstore
# program then checks bytes, named chunks and duplex echoes against its server.
ts-e2e:
    #!/usr/bin/env bash
    set -euo pipefail
    if ! command -v deno >/dev/null 2>&1; then
        echo "ts-e2e: deno is required and is not on PATH." >&2
        echo "ts-e2e: run ./bootstrap, which installs the version in .deno-version, or see https://docs.deno.com/runtime/getting_started/installation/" >&2
        exit 1
    fi
    cargo build --locked -p ridl-transport-ws --example loopback_server
    cargo build --locked -p ridl-transport-ws --features descriptor --example debug_gateway_fixture
    fixture="$(cd "${CARGO_TARGET_DIR:-target}" && pwd)/debug/examples/debug_gateway_fixture"
    server="$(cd "${CARGO_TARGET_DIR:-target}" && pwd)/debug/examples/loopback_server"
    (cd packages/ridl-transport-ws && RIDL_TRANSPORT_WS_SERVER="$server" deno test --allow-all e2e/deno_test.ts)
    (cd packages/ridl-transport-ws && RIDL_DEBUG_GATEWAY_FIXTURE="$fixture" deno test --allow-read --allow-net --allow-run --allow-env=RIDL_DEBUG_GATEWAY_FIXTURE e2e/provide_test.ts)
    "{{just_executable()}}" _docstore-web-generate
    docstore_server="$(cd "${CARGO_TARGET_DIR:-examples/docstore/server/target}" && pwd)/debug/docstore-server"
    (cd examples/docstore/web && deno run --cached-only -A main.ts "$docstore_server")

# Generate and check the document store's real codecs and both consumers.
# This helper needs no socket; ts-e2e runs the program after it builds.
[private]
_docstore-web-generate:
    #!/usr/bin/env bash
    set -euo pipefail
    flatc_version="$(tr -d '[:space:]' < .flatc-version)"
    if ! command -v flatc >/dev/null 2>&1 || [ "$(flatc --version)" != "flatc version $flatc_version" ]; then
        echo "_docstore-web-generate: flatc version $flatc_version is required." >&2
        exit 1
    fi
    if ! command -v deno >/dev/null 2>&1; then
        echo "_docstore-web-generate: deno is required; run ./bootstrap." >&2
        exit 1
    fi
    if [ ! -d "$(rustc --print sysroot)/lib/rustlib/wasm32-unknown-unknown" ]; then
        echo "_docstore-web-generate: run 'rustup target add wasm32-unknown-unknown'." >&2
        exit 1
    fi
    cargo build --locked -p ridl-cli
    cli="${CARGO_TARGET_DIR:-target}/debug/ridl"
    "$cli" build examples/docstore --emit rust --emit catalog --out-dir examples/docstore/generated
    "$cli" build examples/docstore --emit typescript --emit flatbuffers --out-dir examples/docstore/web/generated
    flatc --ts --gen-object-api -I examples/docstore/web/generated -o examples/docstore/web/generated examples/docstore/web/generated/docstore.api.fbs
    cargo fmt --manifest-path examples/docstore/server/Cargo.toml --check
    cargo fmt --manifest-path examples/docstore/consumer/Cargo.toml --check
    cargo clippy --manifest-path examples/docstore/server/Cargo.toml --locked --all-targets --no-deps -- -D warnings
    cargo build --manifest-path examples/docstore/server/Cargo.toml --locked
    cargo clippy --manifest-path examples/docstore/consumer/Cargo.toml --locked --no-deps -- -D warnings
    # The server and consumer are separate workspaces. Give the generated crate
    # its own temporary workspace for Cargo's package feature selection.
    cat >> examples/docstore/generated/Cargo.toml <<'TOML'
    [workspace]
    [patch.crates-io]
    ridl-rt = { path = "../../../crates/ridl-rt" }
    TOML
    cargo generate-lockfile --offline --manifest-path examples/docstore/generated/Cargo.toml
    wasm_target="${CARGO_TARGET_DIR:-examples/docstore/generated/target}"
    CARGO_PROFILE_RELEASE_OPT_LEVEL=z CARGO_PROFILE_RELEASE_LTO=true CARGO_PROFILE_RELEASE_PANIC=abort \
        cargo rustc --manifest-path examples/docstore/generated/Cargo.toml --locked --release \
        --target wasm32-unknown-unknown --crate-type cdylib --no-default-features --features wasm-exports
    cp "$wasm_target/wasm32-unknown-unknown/release/docstore_api.wasm" examples/docstore/web/generated/docstore_api.wasm
    (cd examples/docstore/web && deno fmt --check && deno lint && deno check main.ts check_test.ts && deno test check_test.ts)

# The steps `cabin-ws-demo` and `cabin-browser-demo` share: the `flatc` and
# `deno` checks, the TypeScript types, codec module and `.fbs` schema that
# `ridl build --emit typescript --emit flatbuffers` writes
# (examples/cabin/ridl.toml sets `[backend.typescript] codec = true`), the
# `flatc` object API that the codec module imports, then the server's format,
# lint and build, then the wasm codec (`_cabin-wasm`). `name` is the recipe
# named in each failure message.
_cabin-web-generate name:
    #!/usr/bin/env bash
    set -euo pipefail
    flatc_version="$(tr -d '[:space:]' < .flatc-version)"
    if ! command -v flatc >/dev/null 2>&1; then
        echo "{{name}}: flatc is required and is not on PATH." >&2
        echo "{{name}}: install version $flatc_version from https://github.com/google/flatbuffers/releases" >&2
        exit 1
    fi
    if [ "$(flatc --version)" != "flatc version $flatc_version" ]; then
        echo "{{name}}: flatc is '$(flatc --version)', and this recipe needs 'flatc version $flatc_version'." >&2
        exit 1
    fi
    if ! command -v deno >/dev/null 2>&1; then
        echo "{{name}}: deno is required and is not on PATH." >&2
        echo "{{name}}: run ./bootstrap, which installs the version in .deno-version, or see https://docs.deno.com/runtime/getting_started/installation/" >&2
        exit 1
    fi
    target="${CARGO_TARGET_DIR:-target}"
    # Cleared first, as `_cabin-generate` does for the crates.
    rm -rf examples/cabin/web/generated
    "$target/debug/ridl" build examples/cabin --emit typescript --emit flatbuffers --out-dir examples/cabin/web/generated
    flatc --ts --gen-object-api -I examples/cabin/web/generated -o examples/cabin/web/generated examples/cabin/web/generated/veh.cabin.fbs
    cargo fmt --manifest-path examples/cabin/server/Cargo.toml --check
    cargo clippy --manifest-path examples/cabin/Cargo.toml -p server --locked --all-targets --no-deps -- -D warnings
    cargo build --manifest-path examples/cabin/Cargo.toml -p server --locked
    "{{just_executable()}}" _cabin-wasm

# The lint, the type check and the round trip of the codec module over the
# kinds cabin does not exercise: the fixture
# crates/ridl-backend-ts/tests/fixtures/codec (the veh-cluster corpus's
# `common` package plus an interface) is built with `ridl build --emit
# typescript --emit flatbuffers` into a directory under the target directory,
# `flatc` writes the object API of both schemas (the fixture names
# `ridl.std.Name` as a payload, whose codec is `ridl.std.codec.ts`), the
# fixture's deno.json and roundtrip_test.ts are copied beside the generated
# files with the path of packages/ridl-runtime made absolute, then `deno lint`
# reads the two codec modules, `deno check` type-checks them and `deno test`
# runs the round trips: a union, a tuple, an array, a map, an optional field,
# an induced tuple, an enum with no zero member, a bytes field, arrays of
# structs and enums, a 64-bit integer, optional vectors, boxed union arms and
# keyword field names, each `decode(encode(v))` deep-equal to `v`. The same
# for the fixture crates/ridl-backend-ts/tests/fixtures/codec-foreign-only,
# a package whose only payload root is `ridl.std.Name`, so its module holds
# an interface table over `ridl.std.codec.ts` and imports no barrel of its
# own. The same for crates/ridl-backend-ts/tests/fixtures/codec-open, whose
# open enums and open enum sets keep a value the declaration does not name, and
# crates/ridl-backend-ts/tests/fixtures/codec-strict, whose strict enums and
# strict enum sets refuse one with the `variant` rule. The fixture
# crates/ridl-backend-ts/tests/fixtures/codec-keyword-names declares an enum, a
# struct and a union named like FlatBuffers scalar types. `cabin-ws-demo` runs it
# once, after `_cabin-web-generate` has checked the `flatc` and `deno` versions.
# The codec-streams fixture checks reply streams, uploads and duplex calls, named element
# verification, raw bytes, UTF-8 text, typed replies of upload queries, request
# verification for every form, and table-name collisions with stream locals.
# FakeSocket tests check upload credit and refusal behavior, and for duplex
# calls the separate reply credit, upload close and cancel, abort and refusal. The separate
# generated-only.deno.json check excludes transport imports. Its raw-only module
# checks an induced request without a domain namespace import.
# The codec fixture's tests also run `signalChecks` over a fake codec: one
# `typeId` call per signal at registration, and the mapping of each verify
# result to a detection. `cabin-ws-demo` runs the same function against the real
# wasm codec in examples/cabin/web/check_test.ts.
# The codec fixture's feed_test.ts runs the signal and event methods of its
# client class over the fake port: samples under every provenance, the held
# value, `readX`, `watchX`, the checks that `bind` registers, and the event
# union with a refused occurrence. The codec-bare-signal fixture binds its
# signal-only client over a port that implements only `SignalReader`.
# The codec-single and codec-names fixtures keep flatc output under flatc_out/
# so its barrel does not overwrite the domain module of a single-component
# package. The codec-names fixture declares names that the runtime package
# exports. The codec-nested fixture's nested_test.ts runs the views of nested
# interface members over the fake port: the instance numbers of its lock, which
# are not in index order, the accessor edges, the checks that `bind` registers
# for each instance, `signalChecks`, the events of each view, the stream calls
# and uploads of two instances at once, and the `StreamCaller` port that `bind`
# asks for. The codec-nested-foreign fixture's foreign_test.ts covers nested
# interfaces of other packages, one of them with a stream member only: the
# instance numbers, `signalChecks`, the events on the outer client, the stream
# calls and uploads of two instances at once, and the `StreamCaller` port. It
# also runs the client of a service with an inline body, in the package
# `demo.rack`.
[private]
_codec-ts-check:
    #!/usr/bin/env bash
    set -euo pipefail
    target="${CARGO_TARGET_DIR:-target}"
    cargo build -p ridl-cli --locked
    tmp="$target/codec-ts-check"
    rm -rf "$tmp"
    mkdir -p "$tmp"
    # Instance constants are emitted without the optional codec module.
    instances="$tmp/instances"
    mkdir -p "$instances"
    "$target/debug/ridl" build crates/ridlc/tests/corpus/instance-numbers --emit typescript --out-dir "$instances"
    cp crates/ridl-backend-ts/tests/fixtures/instances/instances_test.ts "$instances/instances_test.ts"
    deno lint --no-config "$instances/__ridl_instances.ts" "$instances/instances_test.ts"
    deno check --no-config "$instances/__ridl_instances.ts" "$instances/instances_test.ts"
    deno test --no-config "$instances/instances_test.ts"
    "$target/debug/ridl" build crates/ridl-backend-ts/tests/fixtures/codec --emit typescript --emit flatbuffers --out-dir "$tmp"
    flatc --ts --gen-object-api -I "$tmp" -o "$tmp" "$tmp/veh.common.fbs" "$tmp/ridl.std.fbs"
    sed "s#\.\./\.\./\.\./\.\./\.\./packages/ridl-runtime/#$PWD/packages/ridl-runtime/#" crates/ridl-backend-ts/tests/fixtures/codec/deno.json > "$tmp/deno.json"
    cp crates/ridl-backend-ts/tests/fixtures/codec/roundtrip_test.ts "$tmp/roundtrip_test.ts"
    cp crates/ridl-backend-ts/tests/fixtures/codec/client_test.ts "$tmp/client_test.ts"
    cp crates/ridl-backend-ts/tests/fixtures/codec/feed_test.ts "$tmp/feed_test.ts"
    deno lint --config "$tmp/deno.json" "$tmp/veh.common.codec.ts" "$tmp/ridl.std.codec.ts" "$tmp/client_test.ts" "$tmp/feed_test.ts"
    deno check --config "$tmp/deno.json" "$tmp/veh.common.codec.ts" "$tmp/ridl.std.codec.ts"
    deno test --config "$tmp/deno.json" "$tmp/roundtrip_test.ts" "$tmp/client_test.ts" "$tmp/feed_test.ts"
    # The second fixture: a package whose only payload root is a `ridl.std`
    # scalar, so its module imports `ridl.std.codec.ts` and no barrel of its
    # own (`flatc` runs on `ridl.std.fbs` alone: the package has no table).
    foreign="$tmp/foreign-only"
    mkdir -p "$foreign"
    "$target/debug/ridl" build crates/ridl-backend-ts/tests/fixtures/codec-foreign-only --emit typescript --emit flatbuffers --out-dir "$foreign"
    flatc --ts --gen-object-api -I "$foreign" -o "$foreign" "$foreign/ridl.std.fbs"
    sed "s#\.\./\.\./\.\./\.\./\.\./packages/ridl-runtime/mod.ts#$PWD/packages/ridl-runtime/mod.ts#" crates/ridl-backend-ts/tests/fixtures/codec-foreign-only/deno.json > "$foreign/deno.json"
    cp crates/ridl-backend-ts/tests/fixtures/codec-foreign-only/check_test.ts "$foreign/check_test.ts"
    deno lint --config "$foreign/deno.json" "$foreign/veh.names.codec.ts" "$foreign/ridl.std.codec.ts"
    deno check --config "$foreign/deno.json" "$foreign/veh.names.codec.ts" "$foreign/ridl.std.codec.ts"
    deno test --config "$foreign/deno.json" "$foreign/check_test.ts"
    # The third fixture: open enums and open enum sets, which the codec keeps
    # a value of that the declaration does not name.
    open="$tmp/open"
    mkdir -p "$open"
    "$target/debug/ridl" build crates/ridl-backend-ts/tests/fixtures/codec-open --emit typescript --emit flatbuffers --out-dir "$open"
    flatc --ts --gen-object-api -I "$open" -o "$open" "$open/open.demo.fbs"
    sed "s#\.\./\.\./\.\./\.\./\.\./packages/ridl-runtime/mod.ts#$PWD/packages/ridl-runtime/mod.ts#" crates/ridl-backend-ts/tests/fixtures/codec-open/deno.json > "$open/deno.json"
    cp crates/ridl-backend-ts/tests/fixtures/codec-open/open_test.ts "$open/open_test.ts"
    deno lint --config "$open/deno.json" "$open/open.demo.codec.ts"
    deno check --config "$open/deno.json" "$open/open.demo.codec.ts" "$open/open.demo.ts"
    deno test --config "$open/deno.json" "$open/open_test.ts"
    # The fourth fixture: strict enums and strict enum sets, which the codec
    # refuses a value of that the declaration does not name.
    strict="$tmp/strict"
    mkdir -p "$strict"
    "$target/debug/ridl" build crates/ridl-backend-ts/tests/fixtures/codec-strict --emit typescript --emit flatbuffers --out-dir "$strict"
    flatc --ts --gen-object-api -I "$strict" -o "$strict" "$strict/strict.demo.fbs"
    sed "s#\.\./\.\./\.\./\.\./\.\./packages/ridl-runtime/mod.ts#$PWD/packages/ridl-runtime/mod.ts#" crates/ridl-backend-ts/tests/fixtures/codec-strict/deno.json > "$strict/deno.json"
    cp crates/ridl-backend-ts/tests/fixtures/codec-strict/strict_test.ts "$strict/strict_test.ts"
    deno lint --config "$strict/deno.json" "$strict/strict.demo.codec.ts"
    deno check --config "$strict/deno.json" "$strict/strict.demo.codec.ts" "$strict/strict.demo.ts"
    deno test --config "$strict/deno.json" "$strict/strict_test.ts"
    # Types named like FlatBuffers scalar types, which the schema references by
    # their qualified names.
    keys="$tmp/keyword-names"
    mkdir -p "$keys"
    "$target/debug/ridl" build crates/ridl-backend-ts/tests/fixtures/codec-keyword-names --emit typescript --emit flatbuffers --out-dir "$keys"
    flatc --ts --gen-object-api -I "$keys" -o "$keys" "$keys/keys.demo.fbs"
    sed "s#\.\./\.\./\.\./\.\./\.\./packages/ridl-runtime/mod.ts#$PWD/packages/ridl-runtime/mod.ts#" crates/ridl-backend-ts/tests/fixtures/codec-keyword-names/deno.json > "$keys/deno.json"
    cp crates/ridl-backend-ts/tests/fixtures/codec-keyword-names/keyword_test.ts "$keys/keyword_test.ts"
    deno lint --config "$keys/deno.json" "$keys/keys.demo.codec.ts"
    deno check --config "$keys/deno.json" "$keys/keys.demo.codec.ts" "$keys/keys.demo.ts"
    deno test --config "$keys/deno.json" "$keys/keyword_test.ts"
    # The fifth fixture: verified named elements, raw bytes and UTF-8 text for
    # replies and uploads, typed upload-query replies, and FakeSocket credit
    # and refusal tests. Check generated-only.deno.json separately.
    streams="$tmp/streams"
    mkdir -p "$streams"
    "$target/debug/ridl" build crates/ridl-backend-ts/tests/fixtures/codec-streams --emit typescript --emit flatbuffers --out-dir "$streams"
    flatc --ts --gen-object-api -I "$streams" -o "$streams" "$streams/streams.demo.fbs"
    for config in deno.json generated-only.deno.json browser.deno.json; do
        sed -e "s#\.\./\.\./\.\./\.\./\.\./packages/ridl-runtime/mod.ts#$PWD/packages/ridl-runtime/mod.ts#" -e "s#\.\./\.\./\.\./\.\./\.\./packages/ridl-transport-ws/#$PWD/packages/ridl-transport-ws/#" crates/ridl-backend-ts/tests/fixtures/codec-streams/"$config" > "$streams/$config"
    done
    cp crates/ridl-backend-ts/tests/fixtures/codec-streams/streams_test.ts "$streams/"
    # The same module with no response bound on its members, for the type test
    # that a stream method without a declared maximum requires `opts.bound`.
    cargo run --locked -p ridl-backend-ts --example untimed_fixture -- "$streams/streams.demo.untimed.codec.ts" codec-streams streams.demo streams.demo
    deno lint --config "$streams/deno.json" "$streams/streams.demo.codec.ts" "$streams/streams.demo.untimed.codec.ts" "$streams/streams_test.ts"
    deno check --config "$streams/deno.json" "$streams/streams.demo.codec.ts" "$streams/streams.demo.untimed.codec.ts" "$streams/streams_test.ts"
    deno check --config "$streams/generated-only.deno.json" "$streams/streams.demo.codec.ts"
    deno check --config "$streams/browser.deno.json" "$streams/streams.demo.codec.ts"
    deno test --config "$streams/deno.json" "$streams/streams_test.ts"
    # An induced-request-only module imports no unused domain namespace.
    raw="$streams/raw-only"
    mkdir -p "$raw/source" "$raw/generated"
    printf 'package raw.only\n/// Raw bytes.\ninterface Raw {\n  /// Reads bytes.\n  query fetch(): <bytes> @[..50ms]\n}\n' > "$raw/source/raw.ridl"
    printf '[package]\nname = "raw.only"\nversion = "1.0.0"\n[backend.rust]\nencodings = ["flatbuffers"]\n[backend.typescript]\ncodec = true\n' > "$raw/source/ridl.toml"
    "$target/debug/ridl" build "$raw/source" --emit typescript --emit flatbuffers --out-dir "$raw/generated"
    flatc --ts --gen-object-api -I "$raw/generated" -o "$raw/generated" "$raw/generated/raw.only.fbs"
    cp "$streams/deno.json" "$raw/generated/deno.json"
    deno lint --config "$raw/generated/deno.json" "$raw/generated/raw.only.codec.ts"
    deno check --config "$raw/generated/deno.json" "$raw/generated/raw.only.codec.ts"
    # The sixth fixture: a single-component package, with flatc output in a
    # separate directory so its domain module stays available to the codec.
    single="$tmp/single"
    mkdir -p "$single"
    "$target/debug/ridl" build crates/ridl-backend-ts/tests/fixtures/codec-single --emit typescript --emit flatbuffers --out-dir "$single"
    mkdir -p "$single/flatc_out"
    flatc --ts --gen-object-api -I "$single" -o "$single/flatc_out" "$single/single.fbs"
    sed "s#\.\./\.\./\.\./\.\./\.\./packages/ridl-runtime/#$PWD/packages/ridl-runtime/#" crates/ridl-backend-ts/tests/fixtures/codec-single/deno.json > "$single/deno.json"
    # The same module with no response bound on its members, for the type test
    # that a call without a declared maximum requires `opts.bound`.
    cargo run --locked -p ridl-backend-ts --example untimed_fixture -- "$single/single_untimed.codec.ts"
    cp crates/ridl-backend-ts/tests/fixtures/codec-single/single_test.ts "$single/single_test.ts"
    deno lint --config "$single/deno.json" "$single/single.codec.ts" "$single/single_untimed.codec.ts" "$single/single_test.ts"
    deno check --config "$single/deno.json" "$single/single.codec.ts" "$single/single.ts"
    deno test --config "$single/deno.json" "$single/single_test.ts"
    # The seventh fixture: nested interface members, whose views address the
    # instance numbers of the fixture's lock, which are not in index order.
    nested="$tmp/nested"
    mkdir -p "$nested"
    "$target/debug/ridl" build crates/ridl-backend-ts/tests/fixtures/codec-nested --emit typescript --emit flatbuffers --out-dir "$nested"
    flatc --ts --gen-object-api -I "$nested" -o "$nested" "$nested/nested.demo.fbs"
    sed "s#\.\./\.\./\.\./\.\./\.\./packages/#$PWD/packages/#" crates/ridl-backend-ts/tests/fixtures/codec-nested/deno.json > "$nested/deno.json"
    cp crates/ridl-backend-ts/tests/fixtures/codec-nested/nested_test.ts "$nested/nested_test.ts"
    deno lint --config "$nested/deno.json" "$nested/nested.demo.codec.ts" "$nested/nested_test.ts"
    deno check --config "$nested/deno.json" "$nested/nested.demo.codec.ts" "$nested/nested.demo.ts" "$nested/nested_test.ts"
    deno test --config "$nested/deno.json" "$nested/nested_test.ts"
    # An `internal` outer interface has a table that names the table it nests.
    hidden="$tmp/nested-internal"
    mkdir -p "$hidden"
    "$target/debug/ridl" build crates/ridl-backend-ts/tests/fixtures/codec-nested-internal --emit typescript --emit flatbuffers --out-dir "$hidden"
    flatc --ts --gen-object-api -I "$hidden" -o "$hidden" "$hidden/nested.hidden.fbs"
    sed "s#\.\./\.\./\.\./\.\./\.\./packages/#$PWD/packages/#" crates/ridl-backend-ts/tests/fixtures/codec-nested-internal/deno.json > "$hidden/deno.json"
    cp crates/ridl-backend-ts/tests/fixtures/codec-nested-internal/internal_test.ts "$hidden/internal_test.ts"
    deno lint --config "$hidden/deno.json" "$hidden/nested.hidden.codec.ts" "$hidden/internal_test.ts"
    deno check --config "$hidden/deno.json" "$hidden/nested.hidden.codec.ts" "$hidden/internal_test.ts"
    deno test --config "$hidden/deno.json" "$hidden/internal_test.ts"
    # Nested members whose interfaces other packages of the unit declare: the
    # module of `demo` imports the codec modules of `demo.parts` and
    # `demo.pipes`.
    foreign="$tmp/nested-foreign"
    mkdir -p "$foreign"
    "$target/debug/ridl" build crates/ridl-backend-ts/tests/fixtures/codec-nested-foreign --emit typescript --emit flatbuffers --out-dir "$foreign"
    flatc --ts --gen-object-api -I "$foreign" -o "$foreign" "$foreign/demo.fbs" "$foreign/demo.parts.fbs" "$foreign/demo.pipes.fbs" "$foreign/demo.rack.fbs"
    sed "s#\.\./\.\./\.\./\.\./\.\./packages/#$PWD/packages/#" crates/ridl-backend-ts/tests/fixtures/codec-nested-foreign/deno.json > "$foreign/deno.json"
    cp crates/ridl-backend-ts/tests/fixtures/codec-nested-foreign/foreign_test.ts "$foreign/foreign_test.ts"
    deno lint --config "$foreign/deno.json" "$foreign/demo.codec.ts" "$foreign/demo.parts.codec.ts" "$foreign/demo.pipes.codec.ts" "$foreign/demo.rack.codec.ts" "$foreign/foreign_test.ts"
    deno check --config "$foreign/deno.json" "$foreign/demo.codec.ts" "$foreign/demo.parts.codec.ts" "$foreign/demo.pipes.codec.ts" "$foreign/demo.rack.codec.ts" "$foreign/demo.ts" "$foreign/demo.parts.ts" "$foreign/demo.rack.ts" "$foreign/foreign_test.ts"
    deno test --config "$foreign/deno.json" "$foreign/foreign_test.ts"

    # A package whose declarations take the names the runtime package exports.
    names="$tmp/names"
    mkdir -p "$names"
    "$target/debug/ridl" build crates/ridl-backend-ts/tests/fixtures/codec-names --emit typescript --emit flatbuffers --out-dir "$names"
    mkdir -p "$names/flatc_out"
    flatc --ts --gen-object-api -I "$names" -o "$names/flatc_out" "$names/names.fbs"
    sed "s#\.\./\.\./\.\./\.\./\.\./packages/ridl-runtime/#$PWD/packages/ridl-runtime/#" crates/ridl-backend-ts/tests/fixtures/codec-names/deno.json > "$names/deno.json"
    cp crates/ridl-backend-ts/tests/fixtures/codec-names/names_test.ts "$names/names_test.ts"
    deno lint --config "$names/deno.json" "$names/names.codec.ts" "$names/names.ts" "$names/names_test.ts"
    deno check --config "$names/deno.json" "$names/names.codec.ts" "$names/names.ts" "$names/names_test.ts"
    deno test --config "$names/deno.json" "$names/names_test.ts"

    # Interfaces named like a parameter or a local of the generated client code.
    shadow="$tmp/shadow"
    mkdir -p "$shadow"
    "$target/debug/ridl" build crates/ridl-backend-ts/tests/fixtures/codec-shadow --emit typescript --emit flatbuffers --out-dir "$shadow"
    mkdir -p "$shadow/flatc_out"
    flatc --ts --gen-object-api -I "$shadow" -o "$shadow/flatc_out" "$shadow/shadow.fbs"
    sed "s#\.\./\.\./\.\./\.\./\.\./packages/ridl-runtime/#$PWD/packages/ridl-runtime/#" crates/ridl-backend-ts/tests/fixtures/codec-shadow/deno.json > "$shadow/deno.json"
    cp crates/ridl-backend-ts/tests/fixtures/codec-shadow/shadow_test.ts "$shadow/shadow_test.ts"
    deno lint --config "$shadow/deno.json" "$shadow/shadow.codec.ts" "$shadow/shadow.ts" "$shadow/shadow_test.ts"
    deno check --config "$shadow/deno.json" "$shadow/shadow.codec.ts" "$shadow/shadow.ts" "$shadow/shadow_test.ts"
    deno test --config "$shadow/deno.json" "$shadow/shadow_test.ts"

    # Declarations that `flatc` renames with a trailing `_`: enum values and
    # union arms named after a keyword, and a struct, an enum and a union named
    # `Object` (one package each, because the three share the name). The first
    # package also has field names that end in `_` or hold `__`.
    # The one-component package `solo` keeps `flatc` output under flatc_out/.
    for kind in "" -enum -union -single; do
        flatc_dir=.
        case "$kind" in
            "") pkg=escape.demo ;;
            -enum) pkg=escape.enums ;;
            -union) pkg=escape.unions ;;
            -single) pkg=solo; flatc_dir=flatc_out ;;
        esac
        escape="$tmp/escape$kind"
        mkdir -p "$escape"
        "$target/debug/ridl" build crates/ridl-backend-ts/tests/fixtures/codec-escape$kind --emit typescript --emit flatbuffers --out-dir "$escape"
        mkdir -p "$escape/$flatc_dir"
        flatc --ts --gen-object-api -I "$escape" -o "$escape/$flatc_dir" "$escape/$pkg.fbs"
        sed "s#\.\./\.\./\.\./\.\./\.\./packages/ridl-runtime/mod.ts#$PWD/packages/ridl-runtime/mod.ts#" crates/ridl-backend-ts/tests/fixtures/codec-escape$kind/deno.json > "$escape/deno.json"
        cp crates/ridl-backend-ts/tests/fixtures/codec-escape$kind/escape_test.ts "$escape/escape_test.ts"
        deno lint --config "$escape/deno.json" "$escape/$pkg.codec.ts" "$escape/escape_test.ts"
        deno check --config "$escape/deno.json" "$escape/$pkg.codec.ts" "$escape/$pkg.ts" "$escape/escape_test.ts"
        deno test --config "$escape/deno.json" "$escape/escape_test.ts"
    done

    # Declarations close to the ones the codec refuses beside another name:
    # the code `flatc` writes for them type-checks.
    neighbours="$tmp/neighbours"
    mkdir -p "$neighbours"
    "$target/debug/ridl" build crates/ridl-backend-ts/tests/fixtures/codec-neighbours --emit typescript --emit flatbuffers --out-dir "$neighbours"
    flatc --ts --gen-object-api -I "$neighbours" -o "$neighbours" "$neighbours/neighbours.demo.fbs"
    sed "s#\.\./\.\./\.\./\.\./\.\./packages/ridl-runtime/mod.ts#$PWD/packages/ridl-runtime/mod.ts#" crates/ridl-backend-ts/tests/fixtures/codec-neighbours/deno.json > "$neighbours/deno.json"
    deno check --config "$neighbours/deno.json" "$neighbours/neighbours.demo.codec.ts" "$neighbours/neighbours.demo.ts"

    # Declarations named like the JavaScript globals that generated code uses:
    # interfaces and an inline service in the codec module, and types and
    # constants in the types module. Generated code writes each global as
    # `globalThis.<Name>`. `deno lint` reports the name `undefined` itself, so
    # both configurations turn that rule off.
    globals="$tmp/globals"
    mkdir -p "$globals"
    "$target/debug/ridl" build crates/ridl-backend-ts/tests/fixtures/codec-globals --emit typescript --emit flatbuffers --out-dir "$globals"
    mkdir -p "$globals/flatc_out"
    flatc --ts --gen-object-api -I "$globals" -o "$globals/flatc_out" "$globals/globals.fbs"
    sed "s#\.\./\.\./\.\./\.\./\.\./packages/ridl-runtime/#$PWD/packages/ridl-runtime/#" crates/ridl-backend-ts/tests/fixtures/codec-globals/deno.json > "$globals/deno.json"
    deno lint --config "$globals/deno.json" "$globals/globals.codec.ts" "$globals/globals.ts"
    deno check --config "$globals/deno.json" "$globals/globals.codec.ts" "$globals/globals.ts"
    # The types module alone: `flatc`'s output does not type-check for a table
    # named like a global that it uses itself.
    types="$tmp/global-types"
    mkdir -p "$types"
    "$target/debug/ridl" build crates/ridl-backend-ts/tests/fixtures/codec-global-types --emit typescript --out-dir "$types"
    cp crates/ridl-backend-ts/tests/fixtures/codec-global-types/deno.json "$types/deno.json"
    deno lint --config "$types/deno.json" "$types/global.types.ts"
    deno check --config "$types/deno.json" "$types/global.types.ts"

    # A signal whose payload type has no init function in the types module:
    # the codec module must not reference one.
    noinit="$tmp/no-init"
    mkdir -p "$noinit"
    "$target/debug/ridl" build crates/ridl-backend-ts/tests/fixtures/codec-no-init --emit typescript --emit flatbuffers --out-dir "$noinit"
    flatc --ts --gen-object-api -I "$noinit" -o "$noinit" "$noinit/probe.gauge.fbs" "$noinit/ridl.std.fbs"
    sed "s#\.\./\.\./\.\./\.\./\.\./packages/ridl-runtime/#$PWD/packages/ridl-runtime/#" crates/ridl-backend-ts/tests/fixtures/codec-no-init/deno.json > "$noinit/deno.json"
    deno lint --config "$noinit/deno.json" "$noinit/probe.gauge.codec.ts"
    deno check --config "$noinit/deno.json" "$noinit/probe.gauge.codec.ts"

    # Packages with a signal or a stream and no string field, whose module still
    # uses a runtime value, one of them with interfaces named like runtime types.
    for kind in signal stream; do
        if [ "$kind" = signal ]; then pkg=gauge; else pkg=feed; fi
        bare="$tmp/bare-$kind"
        mkdir -p "$bare"
        "$target/debug/ridl" build crates/ridl-backend-ts/tests/fixtures/codec-bare-$kind --emit typescript --emit flatbuffers --out-dir "$bare"
        flatc --ts --gen-object-api -I "$bare" -o "$bare" "$bare/bare.$pkg.fbs"
        sed "s#\.\./\.\./\.\./\.\./\.\./packages/ridl-runtime/mod.ts#$PWD/packages/ridl-runtime/mod.ts#" crates/ridl-backend-ts/tests/fixtures/codec-bare-$kind/deno.json > "$bare/deno.json"
        cp crates/ridl-backend-ts/tests/fixtures/codec-bare-$kind/${kind}_test.ts "$bare/${kind}_test.ts"
        deno lint --config "$bare/deno.json" "$bare/bare.$pkg.codec.ts" "$bare/${kind}_test.ts"
        deno check --config "$bare/deno.json" "$bare/bare.$pkg.codec.ts" "$bare/${kind}_test.ts"
        deno test --config "$bare/deno.json" "$bare/${kind}_test.ts"
    done

    # Numeric constructors run without a loaded wasm codec.
    ctor="$tmp/ctor"
    mkdir -p "$ctor"
    "$target/debug/ridl" build crates/ridl-backend-ts/tests/fixtures/ctor --emit typescript --out-dir "$ctor"
    sed "s#\.\./\.\./\.\./\.\./\.\./packages/ridl-runtime/mod.ts#$PWD/packages/ridl-runtime/mod.ts#" crates/ridl-backend-ts/tests/fixtures/ctor/deno.json > "$ctor/deno.json"
    # An unconstrained integer in RIDL source always has I64 width. Generate
    # the number-backed case from IR to isolate the safe-integer predicate.
    cargo run --locked -p ridl-backend-ts --example constructor_fixture -- "$ctor/number.ts"
    cp crates/ridl-backend-ts/tests/fixtures/ctor/ctor_test.ts "$ctor/ctor_test.ts"
    deno lint --config "$ctor/deno.json" "$ctor/ctor.ts" "$ctor/number.ts" "$ctor/ctor_test.ts"
    deno check --config "$ctor/deno.json" "$ctor/ctor.ts" "$ctor/number.ts" "$ctor/ctor_test.ts"
    deno test --config "$ctor/deno.json" "$ctor/ctor_test.ts"

# The wasm codec of the cabin demos: the generated cabin crate, which
# `_cabin-generate` writes with the `wasm` module because
# examples/cabin/ridl.toml sets `[backend.rust] wasm = true`, compiled as a
# `cdylib` for `wasm32-unknown-unknown` with the feature `wasm-exports`. The
# size settings (opt-level z, LTO on, panic abort) come from the environment,
# not from the generated Cargo.toml, as docs/book/generated-code.md states.
# The module is copied to examples/cabin/web/generated/veh_cabin.wasm, which
# main.ts reads and browser.ts serves to the page. It is a build output, not
# in git. The recipe fails, naming the rustup command, when the wasm32 target
# is not installed.
[private]
_cabin-wasm:
    #!/usr/bin/env bash
    set -euo pipefail
    wasm_target="${CARGO_TARGET_DIR:-examples/cabin/target}"
    if ! rustc --print sysroot >/dev/null || [ ! -d "$(rustc --print sysroot)/lib/rustlib/wasm32-unknown-unknown" ]; then
        echo "_cabin-wasm: the wasm32-unknown-unknown target is not installed; run 'rustup target add wasm32-unknown-unknown'" >&2
        exit 1
    fi
    CARGO_PROFILE_RELEASE_OPT_LEVEL=z CARGO_PROFILE_RELEASE_LTO=true CARGO_PROFILE_RELEASE_PANIC=abort \
        cargo rustc --manifest-path examples/cabin/Cargo.toml -p veh_cabin --locked --release \
        --target wasm32-unknown-unknown --crate-type cdylib --features wasm-exports
    mkdir -p examples/cabin/web/generated
    cp "$wasm_target/wasm32-unknown-unknown/release/veh_cabin.wasm" examples/cabin/web/generated/veh_cabin.wasm

# Prove a Deno program can use the typed client that `ridl build` generates
# against a Rust server. The server is examples/cabin/server, which publishes
# cabin's `temperature` signal, serves its `setLevel` command and its `average`
# query over `ridl-transport-ws`, with the member table read from the catalog
# descriptor that `_cabin-generate` writes. The program is
# examples/cabin/web/main.ts. It fails when the catalog hash the server
# announces is not the generated one, attaches with the encoding `flatbuffers`
# through a session with a bound of 10 s on connect and subscribe, and binds the
# generated `CabinClient` to the session and the wasm codec. `bind` registers
# the signal checks and the client verifies and decodes each payload; the
# program neither encodes, decodes nor addresses a member by number. Through the
# client the program sends `setLevel` with 30 and with 51, calls `average` and
# fails unless the reply is 40 (the server answers with the mean of the levels
# it received, rounded down), then subscribes to `temperature`, fails when the
# client marks a payload invalid, and fails unless every
# value is inside [-40..85], every received value is 1 to 63 steps ahead of
# the previous one on the ring of the 126 values (85 is followed by -40; a
# repeated value is ignored), 85 is reached by such a step, and -40 is seen
# after 85 (the first sample counts for neither bound). One 30 s deadline
# covers the whole run, and a server that exits early fails the run at once.
# It prints the number of samples, the number of wraps, whether 85 was seen,
# and whether -40 was seen after 85. Before it connects,
# it loads the codec, examples/cabin/web/generated/veh_cabin.wasm, with the
# generated catalog hash, payload type names and rule texts, and runs a
# self-test: the codec must accept 20 and reject -41 and 86 with the range
# rule.
#
# Written in order: the CLI and the generated crates (both members of the
# examples/cabin workspace, written by the private recipe `_cabin-generate`
# that `demo` shares, because the workspace does not resolve without both); the
# TypeScript types, codec module and `.fbs` schema; the `flatc` TypeScript;
# then the server's format, lint and build, because no other gate reaches the
# server; then the wasm codec (`_cabin-wasm`, which needs the
# wasm32-unknown-unknown target); then the lint, type check and round trip of
# the codec module over the fixture of `crates/ridl-backend-ts`
# (`_codec-ts-check`); then the
# type check of the program, the unit tests of the check (`deno test
# --allow-read check_test.ts`, which loads the wasm codec), and the program.
# The program closes the server's standard input to stop it.
#
# `flatc` has to be the version in .flatc-version (the version whose output the
# program's imports were written against; CI and `./bootstrap` read the same
# file); the recipe fails with a message if it is missing or is another
# version. Deno is the version in .deno-version. The `ridl build` and `flatc`
# output and veh_cabin.wasm are build outputs under
# examples/cabin/web/generated/, not in git. Like `demo`, the recipe
# reads `CARGO_TARGET_DIR` for the CLI; the server is built in the cabin
# workspace, so its executable is in examples/cabin/target unless the
# variable is set.
cabin-ws-demo: _cabin-generate (_cabin-web-generate "cabin-ws-demo") _codec-ts-check
    #!/usr/bin/env bash
    set -euo pipefail
    server_target="${CARGO_TARGET_DIR:-examples/cabin/target}"
    server="$(cd "$server_target" && pwd)/debug/server"
    cd examples/cabin/web
    # `deno run` does not type-check, and `ts-check` covers `packages/` only.
    deno fmt --check
    deno lint
    deno check main.ts
    deno test --allow-read check_test.ts
    deno run -A main.ts "$server"

# Prints the path of the browser that `cabin-browser-demo` and
# `ts-browser-e2e` start, in the order e2e/browser.ts of
# packages/ridl-transport-ws uses: RIDL_BROWSER, then google-chrome,
# google-chrome-stable, chromium and chromium-browser on PATH, then the Google
# Chrome application on macOS. When none is found, or RIDL_BROWSER names no
# executable file, it fails with a message that names RIDL_BROWSER. `name` is
# the recipe named in each failure message.
_find-browser name:
    #!/usr/bin/env bash
    set -euo pipefail
    browser=""
    if [ -n "${RIDL_BROWSER:-}" ]; then
        if [ ! -f "$RIDL_BROWSER" ] || [ ! -x "$RIDL_BROWSER" ]; then
            echo "{{name}}: RIDL_BROWSER is '$RIDL_BROWSER', which is not an executable file." >&2
            echo "{{name}}: set RIDL_BROWSER to the path of a Chromium-family browser." >&2
            exit 1
        fi
        browser="$RIDL_BROWSER"
    else
        for name in google-chrome google-chrome-stable chromium chromium-browser; do
            if found="$(command -v "$name" 2>/dev/null)"; then
                browser="$found"
                break
            fi
        done
        mac_chrome="/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
        if [ -z "$browser" ] && [ -f "$mac_chrome" ]; then
            browser="$mac_chrome"
        fi
    fi
    if [ -z "$browser" ]; then
        echo "{{name}}: no browser found." >&2
        echo "{{name}}: set RIDL_BROWSER to the path of a Chromium-family browser, or install Google Chrome (https://www.google.com/chrome/) or Chromium (https://www.chromium.org/getting-involved/download-chromium/)." >&2
        exit 1
    fi
    echo "$browser"

# Run the check of `cabin-ws-demo` in a headless browser: the same server and
# the same check (examples/cabin/web/check.ts), loaded by a page instead of a
# Deno program. examples/cabin/web/browser.ts starts the server, bundles
# page.ts with `deno bundle --platform=browser`, serves the page and the wasm
# codec (generated/veh_cabin.wasm, built by `_cabin-wasm` for the
# wasm32-unknown-unknown target) from 127.0.0.1, and opens it in the browser.
# The page loads the codec with the announced catalog hash, runs the same
# self-test (20 accepted, -41 and 86 rejected with the range rule), attaches
# with the encoding `flatbuffers` (a bound of 10 s on connect and subscribe),
# binds the generated `CabinClient`, sends `setLevel` with 30 and with 51 and
# calls `average`, which has to reply 40, then watches `temperature` through the
# client, which registers the signal checks and verifies and decodes each
# payload (a payload the client marks invalid fails the run with its cause),
# and feeds each value to the check. One 30 s limit
# covers the page's verdict; the server is then stopped and must exit with
# status 0. It prints the number of samples and the number of wraps.
#
# Not a member of `build`, on purpose, for the reason `ts-browser-e2e` gives:
# a contributor's build needs no browser. CI's `typescript` job runs it, so
# `gate-parity` does not cover it and the CI step is checked by reading. The
# browser is looked up by `_find-browser`, as for `ts-browser-e2e`, before
# anything is generated or built, and the one found is passed on in
# RIDL_BROWSER. The generation steps it shares with `cabin-ws-demo` are then
# run from the body rather than as dependencies, because dependencies would run
# before the lookup.
cabin-browser-demo:
    #!/usr/bin/env bash
    set -euo pipefail
    browser="$("{{just_executable()}}" _find-browser cabin-browser-demo)"
    echo "cabin-browser-demo: browser: $browser"
    "{{just_executable()}}" _cabin-generate
    "{{just_executable()}}" _cabin-web-generate cabin-browser-demo
    server_target="${CARGO_TARGET_DIR:-examples/cabin/target}"
    server="$(cd "$server_target" && pwd)/debug/server"
    cd examples/cabin/web
    deno check browser.ts page.ts
    RIDL_BROWSER="$browser" deno run -A browser.ts "$server"

# Build the same loopback server example and run the browser end-to-end test
# of packages/ridl-transport-ws: a headless Chromium-family browser opens a
# page that loads the package and receives a live signal from the server.
#
# Not a member of `build`, on purpose: a contributor's build needs no browser.
# CI's `typescript` job runs it. Because it is outside `build`, `gate-parity`
# does not cover it, so the CI step that runs it is checked by reading, as for
# `vscode-verify`.
#
# The browser is looked up before anything is built, in the order
# e2e/browser.ts uses: RIDL_BROWSER, then google-chrome, google-chrome-stable,
# chromium and chromium-browser on PATH, then the Google Chrome application on
# macOS. When none is found, or RIDL_BROWSER names no executable file, the
# recipe fails and names RIDL_BROWSER. The browser found is passed to the test
# in RIDL_BROWSER, so the test starts the one the recipe checked. On Linux,
# RIDL_BROWSER_NO_SANDBOX=1 starts the browser with --no-sandbox.
ts-browser-e2e:
    #!/usr/bin/env bash
    set -euo pipefail
    if ! command -v deno >/dev/null 2>&1; then
        echo "ts-browser-e2e: deno is required and is not on PATH." >&2
        echo "ts-browser-e2e: run ./bootstrap, which installs the version in .deno-version, or see https://docs.deno.com/runtime/getting_started/installation/" >&2
        exit 1
    fi
    browser="$("{{just_executable()}}" _find-browser ts-browser-e2e)"
    echo "ts-browser-e2e: browser: $browser"
    cargo build --locked -p ridl-transport-ws --example loopback_server
    server="$(cd "${CARGO_TARGET_DIR:-target}" && pwd)/debug/examples/loopback_server"
    cd packages/ridl-transport-ws
    RIDL_BROWSER="$browser" RIDL_TRANSPORT_WS_SERVER="$server" deno test --allow-all e2e/browser_test.ts

# Full local gate: confirm the toolchain and CI wiring, check Rust formatting,
# build the docs book, check the TypeScript package, compile the code, run the
# tests, lint the Rust, check the wasm target builds, run the TypeScript
# package's end-to-end test in Deno, then run the connective-tissue lint checks.
# The package's browser test, `ts-browser-e2e`, is not a member: it needs a
# browser, and CI runs it.
#
# The members cover ADR-0008 decision 11's enumeration and the four CI checks
# ADR-0009 brought back to this side. Two of decision 11's were absent until
# issue #182: `cargo fmt --all --check` was in no recipe at all, and `wasm-check`
# was a recipe that nothing depended on. Anything the gate names has to be
# reachable from here, because a member that is not a dependency of `build` is
# not covered by `gate-parity`'s CI-parity check.
#
# The twelve members before `compile` do not compile the workspace (freeze-check
# compiles only xtask), so they run first: a wrong toolchain, an unwired CI job,
# a formatting regression, an unparseable SUMMARY.md, a broken link or a failing
# TypeScript check all report before the workspace compiles rather than after a
# full compile and test run.
build: toolchain-check gate-parity deno-pin-check install-check fmt-check book-check link-check doc-path-check story-id-check ts-check ts-npm-check freeze-check compile test-backend test-cli test-rest test-features lint wasm-check compat-check demo ts-e2e cabin-ws-demo check

# Serve the mdBook docs locally with live reload (build output: ./book).
book:
    mdbook serve

# Render the book to ./book. CI's Pages job runs this to produce what it
# publishes; locally it renders the same output `just book` serves.
#
# Not a member of `build`, and not a gate. `book-check` is the gate, and it
# builds a copy so that checking never writes into the tree — this one does
# write, both ./book (gitignored) and, for a SUMMARY.md that names a file which
# does not exist, that file in docs/book/. In CI the checkout is discarded after
# the run, and `book-check` has already failed the gate before this job starts.
book-build:
    mdbook build

# Commit-message lint over the commits this branch adds on top of a base.
#
# The range is taken against the remote-tracking ref because a local branch goes
# stale relative to the remote; an empty range is benign and handled rather than
# failed. The base is a parameter so that CI's commit-lint job, which lints
# against whatever branch a PR targets, and `verify`, which lints against
# `main`, run this one definition rather than each holding its own `git std
# lint` line. They held two before, and the two already differed: the
# workflow's read `origin/$base_ref..HEAD` and the recipe's read
# `origin/main..HEAD`, so they agreed only for PRs based on `main`.
#
# This is the one gate command `gate-parity` cannot watch, because `verify` is
# not a dependency of `build` — which is exactly why the two copies drifted
# unnoticed. One definition is the fix; the guard is not available here.
lint-commits base="main":
    #!/usr/bin/env bash
    set -euo pipefail
    ref="origin/{{ base }}"
    if ! git rev-parse --verify --quiet "$ref" >/dev/null; then
        echo "lint-commits: $ref is missing — run 'git fetch origin'." >&2
        echo "lint-commits: refusing to skip the commit-message lint." >&2
        exit 1
    fi
    if [ -z "$(git rev-list -n 1 "$ref"..HEAD)" ]; then
        echo "lint-commits: no commits in $ref..HEAD — nothing to lint"
    else
        git std lint --range "$ref"..HEAD
    fi

# Fast gate before pushing: the commit messages, the toolchain pin, the gate
# parity, `prim lint` and `ts-check`. It skips every other member of `build`.
# Rust formatting is not checked here, because the pre-commit hook
# (.githooks/pre-commit.hooks) formats Rust, TypeScript and the connective
# tissue before each commit; `check` and `ts-check` still verify the connective
# tissue and the TypeScript. Wired as the pre-push hook
# (.githooks/pre-push.hooks). CI (ci.yml) still runs the full `just build` gate
# on the PR, `fmt-check` and the documentation checks included; `just verify`
# runs that same gate locally before opening one.
pre-push: lint-commits toolchain-check gate-parity check ts-check

# Commit-message lint over commits not yet on origin/main, then build.
# Run before opening a PR.
verify: lint-commits build

# Cut a release commit and its two tags, locally; `just release-push` publishes
# them. Pass the version: `just release --release-as 0.15.0` (before 1.0,
# git-std picks a patch release unless it is told otherwise). The order is
# described in docs/technotes/toolchain-distribution.md, "Cutting a release".
#
# It refuses to start unless this is a clean `main` equal to `origin/main`
# whose `ci` run passed, runs the release check of the freeze gate, lets
# `git std bump --no-commit` write the version, the `version_files` pins and
# the changelog, runs `release-sync` for the pins git-std cannot write, and
# checks that the lockfiles agree with their manifests and that the pins
# `release-sync` wrote follow the version, and runs `_release-locked-check`,
# before it commits and tags. The
# `version_files` pins and the build gate are left to the `ci` run on the
# release commit, which `release-push` waits for.
release *ARGS: toolchain-check
    #!/usr/bin/env bash
    set -euo pipefail
    if [ "$(git rev-parse --abbrev-ref HEAD)" != main ]; then
        echo "release: check out main first" >&2
        exit 1
    fi
    if [ -n "$(git status --porcelain)" ]; then
        echo "release: the working tree is not clean" >&2
        exit 1
    fi
    git fetch origin main --quiet
    if [ "$(git rev-parse HEAD)" != "$(git rev-parse origin/main)" ]; then
        echo "release: main is not equal to origin/main; pull or push first" >&2
        exit 1
    fi
    # The tree is taken as sane because ci passed on it; the release does not
    # run the build gate.
    # The newest run of any event, so a manual re-run after an infrastructure
    # failure counts.
    ci="$(gh run list --workflow ci --commit "$(git rev-parse HEAD)" \
        --json status,conclusion --jq '.[0] | if . == null then "no run" elif .status != "completed" then .status else .conclusion end')"
    if [ "$ci" != success ]; then
        echo "release: ci has not passed on HEAD ($ci); wait for it or fix main" >&2
        exit 1
    fi
    echo "release: open pull requests on main (for information):"
    gh pr list --base main --state open || true
    cargo run --locked --package xtask -- freeze check --release
    # The tree was clean and equal to origin/main before the bump, so a reset
    # to origin/main discards a failed release, including a commit already
    # made. The trap is on EXIT, so an explicit `exit 1` reports it too.
    released=false
    trap '[ "$released" = true ] || echo "release: failed; discard the release with: git reset --hard origin/main, and git tag -d for a v or editor-v tag it created" >&2' EXIT
    git std bump --no-commit {{ ARGS }}
    just release-sync
    # Cheap checks of what the bump and the sync wrote: both lockfiles agree
    # with their manifests, and every derived pin follows the new version.
    cargo metadata --locked --format-version 1 >/dev/null
    (cd examples/cabin && cargo metadata --locked --format-version 1 >/dev/null)
    cargo test --locked --package xtask --test release_derived_pins
    just _release-locked-check
    version="$(cargo metadata --no-deps --format-version 1 \
        | jq -r '.packages[] | select(.name == "ridl-core") | .version')"
    if [ -n "$(git ls-files --others --exclude-standard)" ]; then
        echo "release: the release created untracked files; add them to the sync or ignore them:" >&2
        git ls-files --others --exclude-standard >&2
        exit 1
    fi
    for tag in "v$version" "editor-v$version"; do
        if git rev-parse --quiet --verify "refs/tags/$tag" >/dev/null \
            || [ -n "$(git ls-remote --tags origin "refs/tags/$tag")" ]; then
            echo "release: tag $tag already exists" >&2
            exit 1
        fi
    done
    git add -u
    git commit -m "chore(release): $version"
    git tag -a "v$version" -m "v$version"
    git tag -a "editor-v$version" -m "editor-v$version"
    released=true
    echo "release: $version is committed and tagged locally. Review the"
    echo "release: changelog, then run: just release-push"
    echo "release: (not the git push --follow-tags that git std bump printed)"

# Fail a release before it commits when a file that names the version is
# stale. `release-sync` has to know every such file, so a new example or
# fixture it does not know about is caught here instead of in the `ci` run on
# the release commit. Every tracked `Cargo.lock` outside the root must agree
# with its manifest (`cargo metadata --locked` fails on a lockfile that names
# an old version of a workspace crate), and the identity fixture must match
# the compiler version. Run after `release-sync`, which generates the crates
# that the nested workspaces depend on. Not a member of `build`.
_release-locked-check:
    #!/usr/bin/env bash
    set -euo pipefail
    git ls-files '*Cargo.lock' | while read -r lock; do
        [ "$lock" = Cargo.lock ] && continue
        dir="$(dirname "$lock")"
        if ! cargo metadata --locked --offline --format-version 1 \
            --manifest-path "$dir/Cargo.toml" >/dev/null; then
            echo "release: $lock is stale; update it in release-sync" >&2
            exit 1
        fi
    done
    if ! cargo test --locked --package ridl-cli --test identity_fixture; then
        echo "release: the identity fixture is stale; regenerate it in release-sync" >&2
        exit 1
    fi

# Update the version pins that `git std bump` cannot write, after the bump:
# the `ridl-rt` requirement that `ridl build` emits (`<major>.<minor>`, not the
# full version, except for a pre-release, which only a requirement that names
# the same pre-release matches), the cabin example's manifests, lockfiles and
# `deno.lock`, the encoding bench's manifests and lockfile, the editor manifest
# (an `editor-v` tag must equal it), the root
# `Cargo.lock` (one entry per crate, and a `version_files` entry rewrites only
# the first match), the frozen generated manifests and the identity fixture of
# ridl-rt-conformance, which embeds the compiler version.
# xtask/tests/release_derived_pins.rs fails when one of them does not follow
# the workspace version.
release-sync:
    #!/usr/bin/env bash
    set -euo pipefail
    export VERSION MM
    VERSION="$(cargo metadata --no-deps --format-version 1 \
        | jq -r '.packages[] | select(.name == "ridl-core") | .version')"
    case "$VERSION" in
        *-*) MM="$VERSION" ;;
        *) MM="$(echo "$VERSION" | cut -d. -f1-2)" ;;
    esac
    echo "release-sync: workspace version $VERSION, ridl-rt requirement $MM"
    perl -pi -e 's/(const RIDL_RT_REQUIREMENT: &str = ")[^"]+/${1}$ENV{MM}/; s/(The `ridl-rt = ")[^"]+/${1}$ENV{MM}/' \
        crates/ridlc/src/lib.rs
    perl -pi -e 's/(ridl-rt = \{ version = ")[^"]+/${1}$ENV{MM}/' \
        examples/cabin/consumer/Cargo.toml examples/cabin/server/Cargo.toml examples/cabin/timed/Cargo.toml
    perl -pi -e 's/(ridl-rt = \{ version = ")[^"]+/${1}$ENV{MM}/' bench/encodings/harness/Cargo.toml
    perl -pi -e 's/(requires `ridl-rt = ")[^"]+/${1}$ENV{MM}/' examples/cabin/Cargo.toml bench/encodings/Cargo.toml
    perl -pi -e 's/(jsr:\@driftsys\/ridl-runtime\@)[^"]+/${1}$ENV{VERSION}/' examples/cabin/web/deno.lock
    (cd editors/vscode && npm version "$VERSION" --no-git-tag-version --allow-same-version)
    cargo update --workspace --offline
    # The generated crate's manifest must carry the new requirement before
    # the cabin lockfile is updated, or cargo looks for the old ridl-rt on
    # crates.io.
    just _cabin-generate
    (cd examples/cabin && cargo update --workspace --offline)
    # The docstore lockfiles name the workspace crates by version. Their
    # manifests depend on the generated crate, so it is generated first.
    cargo run --locked -p ridl-cli -- build examples/docstore --emit rust --emit catalog --out-dir examples/docstore/generated
    (cd examples/docstore/server && cargo update --workspace --offline)
    (cd examples/docstore/consumer && cargo update --workspace --offline)
    # The bench lockfile names ridl-rt by version, and its workspace members
    # include crates that are not in git, so they are generated first.
    cargo run --locked --package xtask -- bench gen
    (cd bench/encodings && cargo update --workspace --offline)
    # The fuzz lockfile names the workspace crates by version. The command
    # runs from the root with --manifest-path, so it uses the stable toolchain
    # and not the nightly that fuzz/rust-toolchain.toml pins.
    cargo update --workspace --offline --manifest-path fuzz/Cargo.toml
    cargo run --locked --package xtask -- freeze update
    # The identity fixture embeds the compiler version. The procedure is the
    # one in crates/ridl-rt-conformance/fixtures/identity/README.md.
    identity_output="$(mktemp -d)"
    trap 'rm -rf "$identity_output"' EXIT
    cargo run --locked -p ridl-cli -- build crates/ridl-rt-conformance/fixtures/identity --emit deployment --out-dir "$identity_output"
    cp "$identity_output/alpha.bench.deployment.binfb" crates/ridl-rt-conformance/fixtures/identity/identity.deployment.binfb

# Push the release commit that `just release` made, wait for the `ci` run on it
# to pass, then push its two tags, which start the crates.io, npm and editor
# release workflows. A tag is pushed only after CI passed on its commit, so a
# failure is fixed on main before any publish workflow starts. It can be run
# again: a release commit already on origin/main is not pushed again, and the
# newest ci run of any event on it is the one that counts.
release-push:
    #!/usr/bin/env bash
    set -euo pipefail
    if [ "$(git rev-parse --abbrev-ref HEAD)" != main ]; then
        echo "release-push: check out main first" >&2
        exit 1
    fi
    subject="$(git log -1 --format=%s)"
    version="${subject#chore(release): }"
    if [ "$version" = "$subject" ]; then
        echo "release-push: HEAD is not a release commit ($subject)" >&2
        exit 1
    fi
    sha="$(git rev-parse HEAD)"
    for tag in "v$version" "editor-v$version"; do
        if [ "$(git rev-parse --quiet --verify "$tag^{commit}" || true)" != "$sha" ]; then
            echo "release-push: tag $tag is missing or does not point at HEAD" >&2
            exit 1
        fi
    done
    git fetch origin main --quiet
    if git merge-base --is-ancestor "$sha" origin/main; then
        echo "release-push: $sha is already on origin/main"
    else
        git push origin HEAD:main
    fi
    run_id=""
    for _ in $(seq 30); do
        run_id="$(gh run list --workflow ci --commit "$sha" --json databaseId --jq '.[0].databaseId // empty')"
        [ -n "$run_id" ] && break
        sleep 10
    done
    if [ -z "$run_id" ]; then
        echo "release-push: no ci run for $sha after 5 minutes; the tags are not pushed" >&2
        exit 1
    fi
    if ! gh run watch "$run_id" --exit-status; then
        state="$(gh run view "$run_id" --json status,conclusion \
            --jq 'if .status != "completed" then "unfinished" else .conclusion end' || echo unknown)"
        echo "release-push: the ci run on $sha did not pass ($state); the tags are not pushed." >&2
        if [ "$state" = unknown ]; then
            echo "release-push: gh could not read run $run_id; look at it with: gh run view $run_id" >&2
        elif [ "$state" = unfinished ]; then
            echo "release-push: the watch stopped before the run finished; run just release-push again." >&2
        elif [ "$conclusion" = cancelled ]; then
            echo "release-push: a later push to main cancels the run. Re-run it with" >&2
            echo "release-push:   gh run rerun $run_id" >&2
            echo "release-push: then run just release-push again." >&2
        else
            echo "release-push: fix main, then cut the next patch version. Keep the local" >&2
            echo "release-push: tags v$version and editor-v$version, so that git std bump starts" >&2
            echo "release-push: the next changelog section after $version, and never push them." >&2
        fi
        exit 1
    fi
    git push origin "v$version" "editor-v$version"
    echo "release-push: tags pushed. Watch crates-io-release, npm-release and"
    echo "release-push: vscode-release; the Marketplace job waits for approval"
    echo "release-push: in the marketplace environment."

# Set up a clone or worktree: git-std, prim, the git hooks, the Rust toolchain
# rust-toolchain.toml pins, and a report on any of the three tools the gate
# needs (just, rustup, mdbook, jq) that bootstrap cannot find.
install:
    ./bootstrap

# Remove build artifacts.
clean:
    rm -rf book target

# Verify generic and target-specific VSIX archives: compile, unit tests,
# packaged notices, requested output paths, and the target manifest. A
# placeholder bin/ridl is staged just for this check, so a
# .vscodeignore mistake that drops the binary is caught here instead of in a
# release, where it would ship five VSIXs with no binary at all. It also
# checks that every chatSkills and chatInstructions path the manifest
# contributes is in each VSIX, and that `just package-skill` writes the skill
# archive named after the workspace version with only ridl-authoring/ in it.
# Invoked by vscode-verify.yaml on pull requests that touch editors/vscode or
# skills/. Not a member
# of `build`, so gate-parity does not cover it; the workflow is the only
# caller besides a contributor.
vscode-verify:
    #!/usr/bin/env bash
    set -euo pipefail
    cd editors/vscode
    npm ci
    npm test
    bash scripts/publish-vsix.test.sh
    scratch="$(mktemp -d)"
    # A placeholder bin/ridl is staged only when none is present, so a real
    # binary that `just package-vscode` put there is neither overwritten nor
    # deleted. The trap removes the scratch directory, and the placeholder
    # only when this recipe staged it, even when a check below fails.
    staged=""
    trap 'rm -rf "$scratch"; if [ -n "$staged" ]; then rm -f bin/ridl; rmdir bin 2>/dev/null || true; fi' EXIT
    if [ ! -e bin/ridl ]; then
        mkdir -p bin
        printf '#!/bin/sh\necho placeholder\n' > bin/ridl
        chmod +x bin/ridl
        staged=1
    fi
    for vsce_target in "" linux-x64; do
        archive="$scratch/ridl-lang${vsce_target:+-$vsce_target}.vsix"
        just package-vsix "$vsce_target" "$archive"
        if [ ! -f "$archive" ]; then
            echo "vscode-verify: requested archive was not created: $archive" >&2
            exit 1
        fi
        listing="$(unzip -Z1 "$archive")"
        if ! grep -qx 'extension/bin/ridl' <<<"$listing"; then
            echo "vscode-verify: bin/ridl is missing from the VSIX — check .vscodeignore" >&2
            exit 1
        fi
        unzip -p "$archive" extension/bin/THIRD-PARTY-NOTICES.txt > "$scratch/notices.txt"
        if ! cmp -s ../../THIRD-PARTY-NOTICES.txt "$scratch/notices.txt"; then
            echo "vscode-verify: packaged third-party notices differ from the root notices" >&2
            exit 1
        fi
        if [ -n "$vsce_target" ]; then
            unzip -p "$archive" extension.vsixmanifest > "$scratch/manifest.xml"
            if ! grep -q "TargetPlatform=\"$vsce_target\"" "$scratch/manifest.xml"; then
                echo "vscode-verify: incorrect VSIX target platform" >&2
                exit 1
            fi
        fi
        if grep -q '^extension/src/' <<<"$listing"; then
            echo "vscode-verify: src/ would ship in the VSIX — check .vscodeignore" >&2
            exit 1
        fi
        if grep -q '\.test\.js$' <<<"$listing"; then
            echo "vscode-verify: a compiled test file would ship in the VSIX — check .vscodeignore" >&2
            exit 1
        fi
        for f in SKILL.md RULES.md; do
            if ! grep -qx "extension/skills/ridl-authoring/$f" <<<"$listing"; then
                echo "vscode-verify: $archive lacks skills/ridl-authoring/$f" >&2
                exit 1
            fi
        done
        # Every chatSkills and chatInstructions path that package.json
        # contributes must be a file in the archive.
        contributed="$(node -e 'const c = require("./package.json").contributes; for (const e of [...(c.chatSkills || []), ...(c.chatInstructions || [])]) console.log(e.path)')"
        if [ -z "$contributed" ]; then
            echo "vscode-verify: package.json contributes no chatSkills or chatInstructions path" >&2
            exit 1
        fi
        while IFS= read -r path; do
            if ! grep -qx "extension/${path#./}" <<<"$listing"; then
                echo "vscode-verify: $archive lacks $path, which package.json contributes" >&2
                exit 1
            fi
        done <<<"$contributed"
    done
    # The skill archive that the editor release attaches: the ridl-authoring/
    # directory alone, named after the workspace version, which
    # crates/ridlc/tests/prose_version_pins.rs keeps equal to the skill's
    # metadata.version.
    version="$(sed -n 's/^version = "\(.*\)"$/\1/p' ../../Cargo.toml | head -n 1)"
    skill_zip="$scratch/skill/ridl-authoring-$version.zip"
    just package-skill "$scratch/skill" >/dev/null
    if [ ! -f "$skill_zip" ]; then
        echo "vscode-verify: package-skill did not write $skill_zip" >&2
        exit 1
    fi
    skill_listing="$(unzip -Z1 "$skill_zip")"
    if grep -qv '^ridl-authoring/' <<<"$skill_listing"; then
        echo "vscode-verify: $skill_zip holds a path outside ridl-authoring/" >&2
        exit 1
    fi
    for f in SKILL.md RULES.md; do
        if ! grep -qx "ridl-authoring/$f" <<<"$skill_listing"; then
            echo "vscode-verify: $skill_zip lacks ridl-authoring/$f" >&2
            exit 1
        fi
    done
    echo "vscode-verify: packaged ok"

# Package the extension: compile, then `vsce package`. Assumes the caller has
# already populated editors/vscode/bin/ — this recipe does not build ridl
# itself. With no argument, a plain `vsce package`. With a vsce-target (a
# vsce platform identifier, e.g. darwin-arm64), `vsce package --target
# <vsce-target> --out ridl-lang-<vsce-target>.vsix`, which is what the
# release workflow's package-vsix job runs per target after staging that
# target's binary. An optional output path lets verification use the same
# notice staging and packaging. Not a member of `build`.
package-vsix vsce-target="" output="":
    #!/usr/bin/env bash
    set -euo pipefail
    mkdir -p editors/vscode/bin
    cp THIRD-PARTY-NOTICES.txt editors/vscode/bin/
    # The ridl-authoring skill ships in the extension for GitHub Copilot.
    rm -rf editors/vscode/skills
    mkdir -p editors/vscode/skills
    cp -R skills/ridl-authoring editors/vscode/skills/ridl-authoring
    cd editors/vscode
    npm ci
    npm run compile
    set --
    if [ -n "{{ vsce-target }}" ]; then set -- "$@" --target "{{ vsce-target }}"; fi
    if [ -n "{{ output }}" ]; then
        set -- "$@" --out "{{ output }}"
    elif [ -n "{{ vsce-target }}" ]; then
        set -- "$@" --out "ridl-lang-{{ vsce-target }}.vsix"
    fi
    npx vsce package "$@"

# Zip the ridl-authoring skill for a release asset:
# <out>/ridl-authoring-<version>.zip, whose top-level directory is
# ridl-authoring/, with the version SKILL.md's metadata names. Not a member of
# `build`.
package-skill out:
    #!/usr/bin/env bash
    set -euo pipefail
    version="$(sed -n 's/^  version: "\(.*\)"$/\1/p' skills/ridl-authoring/SKILL.md)"
    if [ -z "$version" ]; then
        echo "package-skill: no metadata.version in skills/ridl-authoring/SKILL.md" >&2
        exit 1
    fi
    mkdir -p "{{ out }}"
    out="$(cd "{{ out }}" && pwd)"
    rm -f "$out/ridl-authoring-$version.zip"
    (cd skills && zip -qr "$out/ridl-authoring-$version.zip" ridl-authoring)
    echo "$out/ridl-authoring-$version.zip"

# Build the extension for this machine: a release build of ridl copied into
# editors/vscode/bin/, then `just package-vsix` for the packaging half. Local
# testing only — the release workflow builds ridl per target in its own job
# and then runs `just package-vsix` with that target's vsce-target. Not a
# member of `build`.
package-vscode:
    #!/usr/bin/env bash
    set -euo pipefail
    cargo build --release --locked -p ridl-cli
    bin=target/release/ridl
    if [ -f target/release/ridl.exe ]; then bin=target/release/ridl.exe; fi
    mkdir -p editors/vscode/bin
    cp "$bin" editors/vscode/bin/
    just package-vsix

# Generate the encoding bench's crates, run its host tests, and print the
# size and allocation table. Not a member of
# `build`: the bench is measurement, not a gate (bench/encodings/README.md).
bench-host:
    cargo xtask bench host

# Cross-build the encoding bench's harness, run it on a Pixel 5 over adb pinned
# to an A55 core and to an A76 core, and pull the JSON files to
# bench/encodings/results/ (not in git). Needs adb, zig, cargo-zigbuild and the
# aarch64-unknown-linux-musl rustup target. Not a member of `build`: it needs
# the phone.
bench-pixel:
    cargo xtask bench pixel

# Needs the nightly pinned in fuzz/rust-toolchain.toml and cargo-fuzz
# (fuzz/README.md). Not a member of `build`: the gate uses no nightly
# toolchain, and a fuzz run has no fixed end result. The checked-in seeds are
# fuzz/seeds/<target>; the corpus the run grows is fuzz/corpus/<target>, which
# is not in git. The targets are proto3_verify, flatbuffers_verify,
# podbuf_verify, descriptor_verify and frame_decode.
# Run one cargo-fuzz target for a number of seconds
fuzz target seconds="60":
    cd fuzz && mkdir -p corpus/{{target}} && cargo fuzz run {{target}} corpus/{{target}} seeds/{{target}} -- -max_total_time={{seconds}}

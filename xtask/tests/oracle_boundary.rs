//! The test-time dependency-boundary guard.
//!
//! `ridl-backend-proto` and `ridl-backend-flatbuffers` each carry a schema
//! compiler — `protox`, `planus-translation` — as a test-time validity
//! oracle: it compiles a backend's emitted schema to prove the backend
//! produced something the real target toolchain accepts, and it plays no
//! part in emission itself. Both crates' own `Cargo.toml` files say so in a
//! doc comment above `[dev-dependencies]`. Promoting either oracle to
//! `[dependencies]` would drag a parser generator and its whole dependency
//! tree (`lalrpop`, `sha3`, `term`, and the rest `cargo metadata` resolves
//! under it) into every downstream build — a real cost paid by everything
//! that depends on `ridlc`, for a guarantee those callers never asked for.
//!
//! `just wasm-check` was believed to catch this and does not: it runs
//! `cargo check --target wasm32-unknown-unknown`, and that target compiles
//! `std::fs` as a stub whose calls fail only at runtime, never at compile
//! time. `protox` and `planus-translation` both use ordinary `std`
//! filesystem calls, so moving either into `[dependencies]` still passes
//! `wasm-check` — proven directly: temporarily promoting either one and
//! running the check still succeeds (recorded in the task report, not
//! repeated here as an automated check, because reproducing it would mean
//! shipping the very promotion this guard exists to prevent).
//!
//! This guard also covers the test-time edges of `ridl-backend-rust`.
//! `ridl-backend-rust`'s FlatBuffers conformance test drives planus's
//! runtime and code generator, and emits the `.fbs` it feeds them with
//! `ridl-backend-flatbuffers`; its proto3 conformance test emits the
//! `.proto` with `ridl-backend-proto`, compiles it with `protox` and
//! generates the `prost` oracle with `prost-build`. All seven edges are
//! test-time only, for the same reason and one more: ADR-0020 decision 9
//! makes a backend an executable rather than a library other crates link.
//! `prost` and `prost-reflect` are not [`BOUNDARIES`] rows of
//! `ridl-backend-rust`: `ridl-ir` depends on both normally, for the IR's
//! own messages, so each is in `ridl-backend-rust`'s normal closure by
//! design and a closure rule over either would fail on that legitimate
//! edge. The dev-only rule for them, and for the three rows, is enforced
//! on the backend's **direct** edges instead, by
//! [`the_rust_backend_takes_its_oracles_as_dev_dependencies_only`]. What
//! must stay out of reach of `prost` is `ridl-rt` and a generated package,
//! which [`the_runtime_reaches_no_prost_crate`] covers for `ridl-rt`.
//!
//! **Which record each rule rests on.** The test-time-only rule for
//! `ridl-backend-rust`'s seven edges rests on ADR-0020 decision 9. The FlatBuffers
//! design note's D-12 says that `ridl-rt`'s `flatbuffers` feature takes no
//! external dependency, so the FlatBuffers runtime crate ADR-0020 decision 5
//! permits there is not used and ADR-0020's RA-01 dependency ceiling stays
//! unspent. The planus rule of the next paragraph rests on ADR-0020 decision
//! 5 as amended 2026-10-03, which excludes planus from that permission.
//!
//! The catalog descriptor added a second kind of boundary, a
//! stronger one. The toolchain may now
//! depend on planus: `ridl-descriptor` on its runtime, `xtask` on its schema
//! compiler and code generator, and `ridlc` and `ridl` may depend on it
//! through `ridl-descriptor`. `ridl-rt` and every package `ridl build` generates must
//! not depend on any planus crate at all, as a normal, a build or a dev
//! dependency (ADR-0020 decision 5, as amended 2026-10-03), because `ridl-rt`
//! is the crate a generated package links and the generated package is what
//! a user ships. [`RUNTIME_PACKAGES`] covers `ridl-rt` in this workspace.
//!
//! The generated package is the second half of that rule, and this workspace
//! cannot see it: `ridl build` writes it into `examples/cabin/generated/`,
//! a second crate into `examples/cabin/generated-corpus/`, a third into
//! `examples/cabin/generated-shapes/` and a fourth into
//! `examples/cabin/generated-nested/`, none of which is in git, and `examples/cabin` is its own cargo workspace
//! (`AGENTS.md`). [`the_generated_crate_reaches_no_planus_crate`] and
//! [`the_generated_crate_reaches_no_prost_crate`] read that workspace's
//! resolved graph, so they can run only after the four crates are generated.
//! They are `#[ignore]`d for a plain `cargo test`, and `just demo` runs them
//! right after `ridl build` writes them, so `just build` and CI run them on
//! every change.
//!
//! This guard reads the resolved dependency graph instead, via
//! `cargo metadata --format-version 1`, because that is the one place the
//! *kind* of a dependency edge — normal, dev, or build — is recorded
//! unambiguously. The `Cargo.toml` text is not enough on its own: a
//! workspace-inherited dependency (`protox.workspace = true`) reads the
//! same whether it sits under `[dependencies]` or `[dev-dependencies]`, so a
//! textual scan in the `shape_walk.rs` style cannot tell the two apart —
//! only the resolved graph can.

use std::collections::HashMap;
use std::path::Path;
use std::process::Command;

mod dep_graph;

use dep_graph::{cargo_metadata, edges, member_id, package_names, path_to, reach};

/// One boundary this guard protects: `package` may depend on `oracle` only
/// as a dev-dependency, never as a normal one.
struct Boundary {
    /// The backend crate under the constraint.
    package: &'static str,
    /// The crate `package` may reach only through `[dev-dependencies]`.
    oracle: &'static str,
}

const BOUNDARIES: &[Boundary] = &[
    Boundary {
        package: "ridl-backend-flatbuffers",
        oracle: "planus-translation",
    },
    Boundary {
        package: "ridl-backend-proto",
        oracle: "protox",
    },
    // `ridl-backend-podbuf` emits a C header, which a C compiler checks in its
    // tests, so it has no schema oracle at all. Both schema oracles are named
    // so that a promotion of either into its graph fails here.
    Boundary {
        package: "ridl-backend-podbuf",
        oracle: "planus-translation",
    },
    Boundary {
        package: "ridl-backend-podbuf",
        oracle: "protox",
    },
    // `ridl-backend-rust` uses planus's runtime and code generator for the
    // FlatBuffers codec's conformance test. They
    // are the same kind of oracle: this crate emits the codec rather than
    // linking one, so its own use of planus is test-time only. The toolchain
    // may ship planus through `ridl-descriptor`; what must never reach planus
    // is `ridl-rt` and a generated package (ADR-0020 decision 5 as amended
    // 2026-10-03), which `RUNTIME_PACKAGES` and the generated-crate check
    // below cover.
    Boundary {
        package: "ridl-backend-rust",
        oracle: "planus",
    },
    Boundary {
        package: "ridl-backend-rust",
        oracle: "planus-codegen",
    },
    Boundary {
        package: "ridl-backend-rust",
        oracle: "planus-translation",
    },
    // Not an oracle, the same rule: the conformance test emits the `.fbs`
    // with the schema backend so that the schema and the codec come from one
    // IR. ADR-0020 decision 9 makes a backend an executable rather than a
    // library other crates link, so that edge stays inside the test binary.
    Boundary {
        package: "ridl-backend-rust",
        oracle: "ridl-backend-flatbuffers",
    },
    // The proto3 counterparts: the schema backend that emits the `.proto`
    // the conformance test's oracle is generated from, the compiler that
    // turns it into a descriptor set, and the generator that writes the
    // `prost` oracle. `prost` and `prost-reflect` are not listed; the module
    // documentation says why, and `RUST_BACKEND_DEV_ONLY` covers them.
    Boundary {
        package: "ridl-backend-rust",
        oracle: "ridl-backend-proto",
    },
    Boundary {
        package: "ridl-backend-rust",
        oracle: "protox",
    },
    Boundary {
        package: "ridl-backend-rust",
        oracle: "prost-build",
    },
];

/// The planus crates: the FlatBuffers runtime, the code generator and the
/// schema compiler.
const PLANUS_CRATES: &[&str] = &["planus", "planus-codegen", "planus-translation"];

/// The prost crates: the protobuf runtime and its derive, the code
/// generator, the well-known types, the reflection library, and the `.proto`
/// compiler with its parser.
const PROST_CRATES: &[&str] = &[
    "prost",
    "prost-derive",
    "prost-build",
    "prost-types",
    "prost-reflect",
    "protox",
    "protox-parse",
];

/// The crates `ridl-backend-rust` may name in its own manifest only under
/// `[dev-dependencies]`: its proto3 conformance test's oracle and the crates
/// that produce it. `prost` and `prost-reflect` are here and not in
/// [`BOUNDARIES`] because `ridl-ir` reaches both normally, so only the
/// backend's own direct edge can say which kind the backend uses them as.
/// `prost-reflect` is listed before any test needs it, so that adding it
/// under the wrong table fails on the day it is added.
const RUST_BACKEND_DEV_ONLY: &[&str] = &[
    "prost",
    "prost-build",
    "prost-reflect",
    "protox",
    "ridl-backend-proto",
];

/// The packages under the stronger boundary of the catalog descriptor: none of
/// them may reach any of [`PLANUS_CRATES`] or [`PROST_CRATES`] through any kind
/// of dependency edge, dev included, because a generated package links them.
const RUNTIME_PACKAGES: &[&str] = &["ridl-rt"];

/// Every package reachable from `package` by NORMAL dependency edges only,
/// by package id, each mapped to the id of the package it was first reached
/// from, so a failure can print the
/// path rather than only the endpoint.
///
/// **A normal edge is one whose `dep_kinds[].kind` is JSON null.** `"dev"`
/// and `"build"` are the other two, and an edge can carry several kinds at
/// once — a crate that is both a dependency and a dev-dependency has a node
/// with both, which is why the check is "does any kind read null" rather
/// than "does the first".
///
/// **Reachability, not a direct edge.** Checking only `package`'s own edges
/// would pass a promotion one hop away: `planus` moved into `ridl-ir`'s
/// `[dependencies]` puts it in `ridl-backend-rust`'s shipped graph, and so
/// behind `ridlc` and the `ridl` CLI, while producing no direct
/// `ridl-backend-rust` → `planus` edge at all. The walk starts at
/// `package`'s normal edges, so its own dev-dependencies are excluded at the
/// first step and every step after that is normal by construction.
///
/// **An optional dependency is caught whether or not its feature is on.**
/// `cargo metadata` resolves a node's `deps` with the features of the
/// current invocation, but an optional dependency that no feature activates
/// still appears in `packages[].dependencies` and, once any feature in the
/// resolve activates it, in `resolve.nodes[].deps`. This walk reads the
/// resolved nodes, so it catches an optional normal dependency that is
/// activated in this workspace's own resolve — which is the case that would
/// actually ship — and does **not** catch one that nothing activates. That
/// second case cannot reach a downstream build either, so the gap is not a
/// hole in the property this guard states.
///
/// **A build-dependency is a real gap, named here rather than closed.**
/// `[build-dependencies] planus` in `ridl-ir` would compile planus in every
/// downstream build — which is what the failure text below warns of — while
/// producing no normal edge, so this walk passes it. It does not reach the
/// linked artefact, which is the narrower property the guard actually
/// enforces. Following build edges too was considered and rejected on a
/// measurement rather than on taste: `ridl-ir` already carries `protox` as
/// a build-dependency, for compiling the IR's own `.proto` files, and
/// `ridl-backend-proto` depends on `ridl-ir` normally — so a walk over
/// normal-and-build edges fails the `ridl-backend-proto` / `protox`
/// boundary today, on a legitimate edge that has nothing to do with that
/// backend's test oracle. Separating the two would need the guard to know
/// which use of a crate it is looking at, which is a distinction the
/// resolved graph does not carry.
fn normal_closure<'a>(metadata: &'a serde_json::Value, package: &str) -> HashMap<&'a str, &'a str> {
    let normal = edges(metadata, |kind| kind.is_none());
    reach(&normal, &normal, member_id(metadata, package))
}

/// Every package reachable from `package` by any kind of dependency edge on
/// the first step, then by normal and build edges only, by package id, each
/// mapped to the id of the package it was first reached from.
///
/// The first step takes every kind because [`RUNTIME_PACKAGES`] must not
/// reach a planus crate as a dev-dependency either. The later steps leave out dev edges because
/// cargo never builds a dependency's own dev-dependencies for its dependents,
/// and keep build edges because cargo compiles those for every build of
/// `package`: a planus crate there would be compiled into the build of every
/// generated package.
fn runtime_closure<'a>(
    metadata: &'a serde_json::Value,
    package: &str,
) -> HashMap<&'a str, &'a str> {
    let any = edges(metadata, |_| true);
    let shipped = edges(metadata, |kind| kind != Some("dev"));
    reach(&any, &shipped, member_id(metadata, package))
}

/// Every [`Boundary`] holds: no oracle is reachable from its backend crate
/// through normal dependency edges, at any distance.
#[test]
fn schema_compilers_stay_dev_dependencies() {
    let metadata = cargo_metadata(None, false);
    let names = package_names(&metadata);
    for boundary in BOUNDARIES {
        let reached = normal_closure(&metadata, boundary.package);
        let path = path_to(&names, &reached, boundary.oracle);
        assert!(
            path.is_none(),
            "\n\
             `{oracle}` is in `{package}`'s NORMAL dependency closure: \
             {path}\n\
             \n\
             `{oracle}` is test-time only for `{package}` and plays no part \
             in emission — see `{package}`'s own `Cargo.toml` doc comment. A \
             normal edge anywhere on that chain drags `{oracle}` and its \
             whole dependency tree into every downstream build. Move the \
             offending edge back to `[dev-dependencies]`.\n",
            package = boundary.package,
            oracle = boundary.oracle,
            path = path.unwrap_or_default(),
        );
    }
}

/// Every package in [`RUNTIME_PACKAGES`] holds: no crate of [`PLANUS_CRATES`]
/// is reachable from it through any dependency edge, dev included.
///
/// The graph is resolved with `--all-features`. A user's generated package
/// can turn on any `ridl-rt` feature, so a planus crate behind a feature that
/// nothing in this workspace turns on still reaches a shipped build, and
/// this test must see it.
#[test]
fn the_runtime_reaches_no_planus_crate() {
    let metadata = cargo_metadata(None, true);
    let names = package_names(&metadata);
    for &package in RUNTIME_PACKAGES {
        let reached = runtime_closure(&metadata, package);
        for &forbidden in PLANUS_CRATES {
            let path = path_to(&names, &reached, forbidden);
            assert!(
                path.is_none(),
                "\n\
                 `{forbidden}` is in `{package}`'s dependency closure: {path}\n\
                 \n\
                 `{package}` is the crate every generated package links, so it \
                 must not depend on planus in any way, not even as a \
                 dev-dependency. \
                 The toolchain may reach planus through `ridl-descriptor` instead.\n",
                path = path.unwrap_or_default(),
            );
        }
    }
}

/// Every direct dependency of `ridl-backend-rust` named in
/// [`RUST_BACKEND_DEV_ONLY`] is a dev-dependency and nothing else.
///
/// A closure walk cannot state this for `prost` or `prost-reflect`, because
/// `ridl-ir` brings both normally: `prost` moved into `ridl-backend-rust`'s
/// `[dependencies]` changes no closure at all. `cargo metadata` records the
/// kind of every direct edge in `packages[].dependencies[].kind` — JSON
/// null for a normal dependency, `"dev"`, or `"build"` — and a crate named
/// under two tables appears as two entries, so every entry is checked. The
/// four the conformance test uses today must be present, or the check
/// proves nothing.
#[test]
fn the_rust_backend_takes_its_oracles_as_dev_dependencies_only() {
    let metadata = cargo_metadata(None, false);
    let id = member_id(&metadata, "ridl-backend-rust");
    let package = metadata["packages"]
        .as_array()
        .expect("cargo metadata carries a `packages` array")
        .iter()
        .find(|package| package["id"].as_str() == Some(id))
        .expect("`ridl-backend-rust` is a package of the workspace");
    let mut seen: Vec<&str> = Vec::new();
    for dependency in package["dependencies"]
        .as_array()
        .expect("a package carries a `dependencies` array")
    {
        let name = dependency["name"]
            .as_str()
            .expect("a dependency has a name");
        if !RUST_BACKEND_DEV_ONLY.contains(&name) {
            continue;
        }
        seen.push(name);
        let kind = dependency["kind"].as_str().unwrap_or("normal");
        assert_eq!(
            kind, "dev",
            "\n\
             `{name}` is a {kind} dependency of `ridl-backend-rust`.\n\
             \n\
             `{name}` is test-time only for `ridl-backend-rust`: the proto3 \
             conformance test's oracle, or a crate that produces it. A normal or \
             build edge ships it with the backend (ADR-0020 decision 9 makes a \
             backend an executable, not a library other crates link). Move it \
             back to `[dev-dependencies]`.\n"
        );
    }
    for required in ["prost", "prost-build", "protox", "ridl-backend-proto"] {
        assert!(
            seen.contains(&required),
            "`{required}` is a dev-dependency of `ridl-backend-rust`, or this \
             check has nothing to check: {seen:?}"
        );
    }
}

/// Every package in [`RUNTIME_PACKAGES`] holds: no crate of [`PROST_CRATES`]
/// is reachable from it through any dependency edge, dev included.
///
/// `ridl-rt`'s `proto3` feature takes no external dependency, as its
/// `flatbuffers` feature takes none (ADR-0021 decision 8): the proto3 wire
/// helpers are its own. The graph is resolved with `--all-features`, for
/// the reason [`the_runtime_reaches_no_planus_crate`] gives. The generated
/// package's half of this rule is
/// [`the_generated_crate_reaches_no_prost_crate`], which `just demo` runs
/// over `examples/cabin`.
#[test]
fn the_runtime_reaches_no_prost_crate() {
    let metadata = cargo_metadata(None, true);
    let names = package_names(&metadata);
    for &package in RUNTIME_PACKAGES {
        let reached = runtime_closure(&metadata, package);
        for &forbidden in PROST_CRATES {
            let path = path_to(&names, &reached, forbidden);
            assert!(
                path.is_none(),
                "\n\
                 `{forbidden}` is in `{package}`'s dependency closure: {path}\n\
                 \n\
                 `{package}` is the crate every generated package links, so it \
                 must not depend on a prost crate in any way, not even as a \
                 dev-dependency: its proto3 codec support is its own (ADR-0021 \
                 decision 8). The toolchain reaches prost through `ridl-ir`, and \
                 the proto3 conformance test of `ridl-backend-rust` reaches it \
                 as a dev-dependency only.\n",
                path = path.unwrap_or_default(),
            );
        }
    }
}

/// The member of `examples/cabin` that the planus check leaves out: `server`
/// opts into the `descriptor` feature of `ridl-transport-ws`, which reads the
/// catalog descriptor with planus. An embedder that opts into that feature may
/// reach planus; a generated crate may not.
const PLANUS_EXEMPT_MEMBER: &str = "server";

/// No planus crate is in the dependency closure of any workspace member of
/// `examples/cabin` except [`PLANUS_EXEMPT_MEMBER`]: the generated crates
/// (`veh_cabin`, the veh-cluster corpus crate, `lint_shapes` and `lint_nested`) and their
/// consumer. Every member is checked by default, so a new
/// member is covered without a change here.
///
/// `examples/cabin/generated/`, `examples/cabin/generated-corpus/`,
/// `examples/cabin/generated-shapes/` and `examples/cabin/generated-nested/`
/// are written by `just demo` and are not in
/// git, so `cargo metadata` cannot
/// resolve the workspace before that, and this
/// test is ignored for a plain `cargo test`. `just demo` runs it with
/// `--ignored` right after `ridl build` writes the four crates.
///
/// The graph is resolved with `--all-features`, so a planus crate behind a
/// feature of the generated crate or of the consumer that nothing turns on
/// still fails this test.
#[test]
#[ignore = "needs examples/cabin/generated, generated-corpus, generated-shapes and generated-nested, which `just demo` writes; `just demo` runs it"]
fn the_generated_crate_reaches_no_planus_crate() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/cabin/Cargo.toml");
    let metadata = cargo_metadata(Some(&manifest), true);
    let names = package_names(&metadata);
    assert!(
        names.values().any(|&name| name == "veh_cabin"),
        "the resolved graph of `examples/cabin` has no `veh_cabin` package — \
         did `ridl build` write `examples/cabin/generated/`, \
         `examples/cabin/generated-corpus/`, \
         `examples/cabin/generated-shapes/` and \
         `examples/cabin/generated-nested/`?"
    );
    let members: Vec<&str> = metadata["workspace_members"]
        .as_array()
        .expect("cargo metadata carries `workspace_members`")
        .iter()
        .map(|id| names[id.as_str().expect("a member id is a string")])
        .filter(|&name| name != PLANUS_EXEMPT_MEMBER)
        .collect();
    assert!(
        members.contains(&"veh_cabin") && members.contains(&"ridl_generated"),
        "the members of `examples/cabin` are checked, and they include the \
         generated crates: {members:?}"
    );
    for package in members {
        let reached = runtime_closure(&metadata, package);
        for forbidden in PLANUS_CRATES {
            let path = path_to(&names, &reached, forbidden);
            assert!(
                path.is_none(),
                "\n\
                 `{forbidden}` is in `{package}`'s dependency closure in \
                 `examples/cabin`, the workspace of the crate `ridl build` \
                 generates: {path}\n\
                 \n\
                 A generated package must not depend on planus in any way. \
                 Look for the edge in \
                 the generated manifest, in `ridl-rt`, or in `ridl-loopback`. \
                 `examples/cabin/server` is not checked: it reads the catalog \
                 descriptor through `ridl-transport-ws`'s `descriptor` \
                 feature, which reads it with planus.\n",
                path = path.unwrap_or_default(),
            );
        }
    }
}

/// No prost crate is in the resolved graph of `examples/cabin`, whose
/// generated crates carry the proto3 codec (`examples/cabin/ridl.toml`, the
/// veh-cluster corpus manifest and the rust-shapes manifest name `proto3`): the
/// codec a generated package carries is its own, over `ridl-rt`'s `proto3`
/// module, and links no prost crate (ADR-0021 decision 8).
///
/// Ignored for a plain `cargo test` for the reason
/// [`the_generated_crate_reaches_no_planus_crate`] gives, and run by
/// `just demo` beside it. The graph is resolved with `--all-features`.
#[test]
#[ignore = "needs examples/cabin/generated, generated-corpus, generated-shapes and generated-nested, which `just demo` writes; `just demo` runs it"]
fn the_generated_crate_reaches_no_prost_crate() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/cabin/Cargo.toml");
    let metadata = cargo_metadata(Some(&manifest), true);
    let names = package_names(&metadata);
    assert!(
        names.values().any(|&name| name == "veh_cabin"),
        "the resolved graph of `examples/cabin` has no `veh_cabin` package — \
         did `ridl build` write `examples/cabin/generated/`, \
         `examples/cabin/generated-corpus/`, \
         `examples/cabin/generated-shapes/` and \
         `examples/cabin/generated-nested/`?"
    );
    for forbidden in PROST_CRATES {
        assert!(
            !names.values().any(|name| name == forbidden),
            "\n\
             `{forbidden}` is in the resolved graph of `examples/cabin`, the \
             workspace of the crate `ridl build` generates. A generated \
             package must not depend on prost in any way: its proto3 codec is \
             its own (ADR-0021 decision 8). Look for the edge in the generated \
             manifest, in `ridl-rt`, or in `ridl-loopback`.\n",
        );
    }
}

/// The three manifests `just demo` generates from name `proto3`, so that the
/// crates [`the_generated_crate_reaches_no_prost_crate`] walks carry the
/// proto3 codec: dropping `proto3` from either list would leave that guard
/// checking a crate with no proto3 codec at all.
#[test]
fn the_demo_inputs_name_the_proto3_encoding() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    for manifest in [
        "examples/cabin/ridl.toml",
        "crates/ridlc/tests/corpus/veh-cluster/ridl.toml",
        "crates/ridlc/tests/corpus/rust-shapes/ridl.toml",
    ] {
        let text = std::fs::read_to_string(root.join(manifest))
            .unwrap_or_else(|error| panic!("read {manifest}: {error}"));
        let encodings = text
            .lines()
            .find_map(|line| line.trim().strip_prefix("encodings"))
            .unwrap_or_else(|| panic!("{manifest} has an `encodings` list"));
        assert!(
            encodings.contains("\"proto3\""),
            "{manifest}: `encodings` names `proto3`, got `{encodings}`"
        );
    }
}

/// The `cargo tree` listing of the normal dependency graph of
/// `ridl-descriptor`, with the given extra arguments.
///
/// `cargo metadata` cannot answer this: it takes one feature set for the
/// whole workspace, and other members turn on `ridl-descriptor`'s defaults.
/// `cargo tree -p` resolves the named package with its own feature flags.
fn descriptor_tree(extra: &[&str]) -> String {
    package_tree("ridl-descriptor", extra)
}

fn package_tree(package: &str, extra: &[&str]) -> String {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());
    let output = Command::new(cargo)
        .args(["tree", "--locked", "-p", package, "-e", "normal"])
        .args(["--prefix", "none"])
        .args(extra)
        .output()
        .expect("`cargo tree` must run");
    assert!(
        output.status.success(),
        "`cargo tree` failed:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).expect("`cargo tree` prints UTF-8")
}

/// `ridl-descriptor` with its default features off reaches neither
/// `hashbrown` nor `foldhash`, so a consumer that only reads descriptors
/// links neither (and needs no Zlib licence exception). With the default
/// features on, `hashbrown` is reachable through the `dedup` feature, which
/// shows that the first half of this test can fail.
#[test]
fn the_descriptor_reader_reaches_no_hashing_crate() {
    let reader = descriptor_tree(&["--no-default-features"]);
    for forbidden in ["hashbrown", "foldhash"] {
        assert!(
            !reader.lines().any(|line| line.starts_with(forbidden)),
            "`{forbidden}` is in `ridl-descriptor`'s normal graph with default \
             features off:\n{reader}\n\
             A planus builder cache must stay behind the `dedup` feature."
        );
    }
    let default = descriptor_tree(&[]);
    assert!(
        default.lines().any(|line| line.starts_with("hashbrown")),
        "`hashbrown` is not in `ridl-descriptor`'s graph with default features \
         on, so the check above cannot fail:\n{default}"
    );
    // The caches belong to `dedup`, not to `std`: `dedup` alone brings the
    // hashing crates and `std` alone brings neither.
    let dedup = descriptor_tree(&["--no-default-features", "--features", "dedup"]);
    assert!(
        dedup.lines().any(|line| line.starts_with("foldhash")),
        "`dedup` no longer brings `foldhash`:\n{dedup}"
    );
    let std_only = descriptor_tree(&["--no-default-features", "--features", "std"]);
    assert!(
        !std_only
            .lines()
            .any(|line| line.starts_with("hashbrown") || line.starts_with("foldhash")),
        "`std` brings a hashing crate:\n{std_only}"
    );
}

/// Descriptor access is optional for the in-process runtime.
#[test]
fn the_loopback_without_node_reaches_no_planus() {
    let plain = package_tree("ridl-loopback", &["--no-default-features"]);
    for forbidden in ["ridl-descriptor", "planus", "ridl-ir"] {
        assert!(
            !plain.lines().any(|l| l.starts_with(forbidden)),
            "{forbidden} in plain loopback graph:\n{plain}"
        );
    }
    let node = package_tree(
        "ridl-loopback",
        &["--no-default-features", "--features", "node"],
    );
    assert!(
        node.lines().any(|l| l.starts_with("planus ")),
        "node must exercise the positive control:\n{node}"
    );
    assert!(
        !node.lines().any(|l| l.starts_with("ridl-ir ")),
        "node must use the reader only:\n{node}"
    );
}

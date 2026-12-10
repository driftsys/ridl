//! The full-pipeline corpus (ADR-0007
//! decision 3).
//!
//! Each directory under `corpus/` is a real package (or workspace) with its own
//! `ridl.toml`. This runner compiles every entry end to end — load, parse,
//! resolve, check, lower to IR v2, run the workspace-wide system
//! checks, and generate Rust and TypeScript — and snapshots four artifacts per
//! entry: the rendered diagnostics, the IR v2 JSON, the generated Rust, and the
//! generated TypeScript. `insta::glob!` drives one iteration per entry.
//!
//! The diagnostics are snapshotted for every entry. The IR JSON and generated
//! code are snapshotted only for an entry that compiles without error
//! diagnostics: those are the full-pipeline golden. For an entry crafted to
//! carry errors (a diagnostic showcase), lowering is partial and code
//! generation over broken IR is not meaningful, so all three are reduced to a
//! one-line note and the diagnostics snapshot is that entry's artifact of
//! record.
//!
//! The entries stake out the surface. The typl layer:
//!
//! - `veh-common/` — the typl reference Appendix B example as a real package;
//!   it compiles clean, so its snapshots are the end-to-end golden for a
//!   realistic package (units, constants, enums, a result union, tuples,
//!   collections, reserved fields, an internal type).
//! - `diag-showcase/` — a package crafted so its compile emits one instance of
//!   every typl-layer diagnostic that a single package's source and manifest
//!   can trigger. Its diagnostics snapshot is the de-facto typl diagnostic
//!   index until the error index website. The codes that need more than
//!   one package, a broken or workspace manifest, or the network are listed in
//!   `diag-showcase/NOTES` and are not exercised there.
//! - `workspace-two-members/` — a two-member workspace with a cross-member
//!   import, exercising the resolver's workspace-member resolution path.
//!
//! The ridl interaction layer:
//!
//! - `veh-cluster/` — the ridl reference Appendix A (one bound lowered), plus authored
//!   §14.5 services. The golden `.ridl` package: both service forms, all five
//!   interaction kinds, every timing mode, contracts, streams, tombstones. See
//!   `veh-cluster/NOTES`.
//! - `ridl-diag-showcase/` — the ridl counterpart of `diag-showcase`: a
//!   two-member workspace emitting one instance of every implemented
//!   ridl-profile diagnostic. [`RIDL_PROFILE_CODES`] below is the machine-checked
//!   index; `ridl-diag-showcase/NOTES` is the prose one.
//! - `services-workspace/` — shapes in one member, services in another: the
//!   cross-package service path, including an inline shape whose whole
//!   vocabulary is imported. See `services-workspace/NOTES`.
//!
//! The rsdl system layer:
//!
//! - `rsdl-diag-showcase/` — the rsdl counterpart of `ridl-diag-showcase`: a
//!   package emitting one instance of every implemented rsdl-profile
//!   diagnostic. [`RSDL_PROFILE_CODES`] below is the machine-checked index;
//!   `rsdl-diag-showcase/NOTES` is the prose one.
//! - `rsdl-appendix-a/` — the rsdl reference Appendix A, verbatim, as a
//!   workspace of four packages. It checks with only the warnings the example
//!   lists, and its lowered system is snapshotted as a fifth artifact.
//!
//! The malformed programs live in `tests/malformed/` and are driven by
//! `tests/totality.rs`: they are single files with no manifest, so the corpus
//! glob has nothing to do with them.
//!
//! Paths handed to the loader are relative to the crate directory (the working
//! directory `cargo test` sets), so the file paths that appear in the rendered
//! diagnostics stay portable across machines.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use ridl_core::db::InputFile;
use ridl_core::diag::{
    DiagCode, Diagnostic, FileId, Severity, SourceMap, Span, house_style_message,
    remap_diagnostics, render,
};
use ridl_core::lint::apply_lint_levels;
use ridl_core::package::Package;
use ridl_core::{RidlDatabase, load_workspace, parse_file, std_package};
use ridl_sem::{
    CheckedWorkspace, check_package, check_workspace, resolve_package, unclaimed_backend_keys,
};

mod support;

/// The snapshotted artifacts of one compiled corpus entry.
struct Compiled {
    /// The rendered diagnostics, or a placeholder when the entry compiles
    /// clean.
    diagnostics: String,
    /// The IR v2 JSON of every package in the entry (one section per package),
    /// or a one-line note when the entry has error diagnostics.
    ir_json: String,
    /// The generated Rust of every package in the entry (one section per
    /// package), or a one-line note when the entry has error diagnostics.
    rust: String,
    /// The generated TypeScript of every package in the entry (one section per
    /// package), or a one-line note when the entry has error diagnostics.
    typescript: String,
    /// The lowered codegen model of every package in the entry (one section
    /// per package), or a one-line note when the entry has error diagnostics.
    /// Each package is lowered over the same scope `ridl build` uses, built
    /// by the same function (`ridlc::catalog_scope`): every checked package
    /// of the entry, then `ridl.std` when a package of the entry names it. No
    /// test compares a section with the file the build writes. The build
    /// also passes `ridl.std` only when it generates code, which a
    /// `--emit codegen-model` build always does. In each section the
    /// cross-package references resolve, and the `catalog` of a package in a
    /// multi-package unit carries the unit's hash. The Rust and TypeScript
    /// sections above are generated one package at a time, with no sibling in
    /// hand.
    codegen: String,
    /// The lowered system's IR JSON (rsdl reference §13), for an entry that
    /// declares a `system` and has no error diagnostic; `None` otherwise, and
    /// then no system snapshot is taken.
    system_json: Option<String>,
    /// Every diagnostic as `(code, severity)`, in the same order the rendered
    /// snapshot lists them. The coverage tests read this rather than grepping
    /// the rendered text.
    coded: Vec<(String, Severity)>,
}

/// Compiles the corpus entry rooted at `entry` end to end.
///
/// Every diagnostic the pipeline emits is collected onto one [`SourceMap`]:
/// the loader's manifest and package-law findings, each file's parser errors,
/// and the per-package resolver and checker diagnostics (whose package-relative
/// [`FileId`](ridl_core::diag::FileId)s are remapped onto the shared map). The
/// merged list is sorted into source order — by file, then span — so the
/// rendered output reads top to bottom and the snapshot is stable regardless of
/// pass evaluation order.
fn compile_entry(entry: &Path) -> Compiled {
    let mut db = RidlDatabase::default();
    let std = std_package(&mut db);
    let loaded =
        load_workspace(&mut db, entry, ridlc::running_release()).expect("a corpus entry loads");
    let workspace = loaded.workspace;
    let mut sources: SourceMap = loaded.sources;
    let mut diagnostics: Vec<Diagnostic> = loaded.diagnostics;

    let packages: Vec<Package> = workspace.packages(&db).clone();
    // The checked IR of each package, kept so code generation runs only after
    // the whole entry is known to be error-free.
    let mut checked_irs: Vec<(String, ridl_ir::v2::Package)> = Vec::new();

    for pkg in &packages {
        let name = pkg.name(&db).clone();
        let files: Vec<InputFile> = pkg.files(&db).clone();

        // The render ids for this package's files, in the same order the
        // package-scoped passes stamp their FileIds (pkg.files order), then
        // the package's `interfaces.lock` when it has one: the checker stamps
        // a lock diagnostic (RIDL-409) with the index after the files, so the
        // lock's own id goes last, as `ridlc::load_and_check` pushes it.
        let mut render_ids: Vec<_> = files
            .iter()
            .map(|file| sources.file_id(file.path(&db), file.text(&db)))
            .collect();
        if let Some(lock) = pkg.lock(&db) {
            render_ids.push(sources.file_id(&lock.path, &lock.text));
        }

        // Parser diagnostics: each file's SyntaxErrors carry their own FORM- or
        // TYPL-302 code and a real range; polish the message into the house
        // style exactly as `ridlc::compile` does.
        for (index, file) in files.iter().enumerate() {
            let file_id = render_ids[index];
            for error in parse_file(&db, *file).errors() {
                diagnostics.push(Diagnostic {
                    code: DiagCode(error.code),
                    severity: Severity::Error,
                    message: house_style_message(&error.message),
                    primary: Span {
                        file: file_id,
                        range: error.range,
                    },
                    labels: Vec::new(),
                    fixits: Vec::new(),
                });
            }
        }

        let resolution = resolve_package(&db, workspace, *pkg, std);
        let checked = check_package(&db, workspace, *pkg, std);
        diagnostics.extend(remap_diagnostics(resolution.diagnostics, &render_ids));
        diagnostics.extend(remap_diagnostics(checked.diagnostics, &render_ids));
        checked_irs.push((name, checked.ir));
    }

    // The workspace-wide pass — the rsdl system query — driven through
    // `ridl_sem::check_workspace`, as `ridlc::compile_workspace` drives it:
    // its diagnostics span the whole workspace, so their FileIds index every
    // source file in package-then-file order. That order is rebuilt here and remapped onto the render source
    // map. Without this the runner would compile a workspace the real pipeline
    // rejects and snapshot it as clean.
    //
    // The RSDL-804 warnings come from `ridl_sem::unclaimed_backend_keys` with
    // no namespace claimed, exactly as the command drivers call it.
    let CheckedWorkspace {
        diagnostics: workspace_diagnostics,
        system,
    } = check_workspace(&db, workspace, std);
    if !workspace_diagnostics.is_empty() {
        let mut workspace_render_ids = Vec::new();
        for pkg in &packages {
            for file in pkg.files(&db) {
                workspace_render_ids.push(sources.file_id(file.path(&db), file.text(&db)));
            }
        }
        diagnostics.extend(remap_diagnostics(
            workspace_diagnostics,
            &workspace_render_ids,
        ));
    }
    diagnostics.extend(unclaimed_backend_keys(
        &db,
        &system,
        &BTreeSet::new(),
        &mut sources,
    ));
    // The lint levels apply as `ridlc check` applies them (ADR-0024 decision
    // 6), so a lint that is `allow` by default, such as TYPL-410, is absent
    // from the snapshot as it is from the command's report.
    apply_lint_levels(&mut diagnostics, &sources, &loaded.lints);
    // TYPL-406 (`missing-docs`) is left out: the corpus entries are fixtures
    // for other checks and leave their items undocumented. The lint itself is
    // tested in `ridl_sem::doc_lint` and `crates/ridl/tests/lints.rs`.
    diagnostics.retain(|diagnostic| diagnostic.code.as_str() != "TYPL-406");

    // IR JSON and generated Rust are recorded only for an entry that compiles
    // without errors. For a clean entry these are the full-pipeline golden. For
    // an entry with error diagnostics (the diagnostic showcase), lowering is
    // partial and code generation over broken IR is not meaningful — and the
    // diagnostics snapshot is that entry's artifact of record — so both are
    // reduced to a one-line note. Warnings and info diagnostics do not gate.
    let has_errors = diagnostics
        .iter()
        .any(|diagnostic| diagnostic.severity == Severity::Error);
    // The lowered `ridl.std`, checked once for a clean entry: the codegen
    // scope and the lowered system below both read it.
    let std_ir = (!has_errors).then(|| check_package(&db, workspace, std, std).ir);
    let (ir_json, rust, typescript, codegen) = if has_errors {
        let note = "(entry has error diagnostics; IR and generated code are omitted \
                    — see the diagnostics snapshot)\n"
            .to_string();
        (note.clone(), note.clone(), note.clone(), note)
    } else {
        let ir = checked_irs
            .iter()
            .map(|(name, ir)| {
                format!(
                    "// ===== package {name} =====\n{}",
                    ridl_ir::v2::to_json_pretty(ir)
                        .expect("a clean entry's IR serializes as IR JSON")
                )
            })
            .collect::<Vec<_>>()
            .join("\n\n");
        let rust = checked_irs
            .iter()
            .map(|(name, ir)| {
                let generated = generate_rust(ir).expect("a clean entry's IR generates Rust");
                format!("// ===== package {name} =====\n{}", generated.rust_source)
            })
            .collect::<Vec<_>>()
            .join("\n\n");
        let typescript = checked_irs
            .iter()
            .map(|(name, ir)| {
                let generated =
                    ridl_backend_ts::generate(ir).expect("a clean entry's IR generates TypeScript");
                format!("// ===== package {name} =====\n{}", generated.source)
            })
            .collect::<Vec<_>>()
            .join("\n\n");
        // The scope `ridl build` lowers each package over, from the function
        // the build calls.
        let irs: Vec<&ridl_ir::v2::Package> = checked_irs.iter().map(|(_, ir)| ir).collect();
        let scope = ridlc::catalog_scope(&irs, std_ir.as_ref());
        let codegen = checked_irs
            .iter()
            .map(|(name, ir)| {
                let model = ridl_ir::codegen::lower(ir, &scope);
                format!(
                    "// ===== package {name} =====\n{}",
                    ridl_ir::codegen::to_json_pretty(&model)
                        .expect("a clean entry's model serializes as canonical JSON")
                )
            })
            .collect::<Vec<_>>()
            .join("\n\n");
        (ir, rust, typescript, codegen)
    };
    // The lowered system with its catalog hashes, read from the same package
    // IR the pipeline built (rsdl reference §13, `ridlc::run_build`). An entry
    // with an error diagnostic gets none, for the reason the IR and code
    // artifacts above get none.
    let system_json = std_ir.as_ref().and_then(|std_ir| {
        let irs: Vec<&ridl_ir::v2::Package> = checked_irs.iter().map(|(_, ir)| ir).collect();
        ridlc::lower_workspace_system(
            &system,
            &irs,
            std_ir,
            &ridl_sem::number_instances(
                &system,
                loaded.instance_lock.as_ref().map(|file| &file.lock),
            ),
        )
        .map(|lowered| {
            ridl_ir::v2::system_to_json_pretty(&lowered)
                .expect("a clean entry's system serializes as IR JSON")
        })
    });

    // Source order: by file, then by span start, then end, then code — a stable
    // total order independent of how the passes were evaluated. `FileId` is not
    // `Ord`, so files are ranked by first appearance in the collected list
    // (itself deterministic), which groups each file's diagnostics together.
    let mut file_rank: HashMap<FileId, usize> = HashMap::new();
    for diagnostic in &diagnostics {
        let next = file_rank.len();
        file_rank.entry(diagnostic.primary.file).or_insert(next);
    }
    diagnostics.sort_by(|a, b| {
        let key = |d: &Diagnostic| {
            (
                file_rank[&d.primary.file],
                d.primary.range.start(),
                d.primary.range.end(),
                d.code.as_str(),
            )
        };
        key(a).cmp(&key(b))
    });

    let coded: Vec<(String, Severity)> = diagnostics
        .iter()
        .map(|diagnostic| (diagnostic.code.as_str().to_string(), diagnostic.severity))
        .collect();

    let diagnostics = if diagnostics.is_empty() {
        "(no diagnostics — the entry compiles clean)\n".to_string()
    } else {
        render(&diagnostics, &sources)
    };

    Compiled {
        diagnostics,
        ir_json,
        rust,
        typescript,
        codegen,
        system_json,
        coded,
    }
}

/// The crate-relative path of the corpus entry whose manifest is `manifest`.
/// `insta::glob!` yields an absolute manifest path; the loader is handed the
/// crate-relative directory so the paths baked into the diagnostics stay
/// portable.
fn crate_relative_entry(manifest: &Path) -> (String, PathBuf) {
    let entry_dir = manifest
        .parent()
        .expect("a manifest has a parent directory");
    let name = entry_dir
        .file_name()
        .expect("a corpus entry has a directory name")
        .to_string_lossy()
        .into_owned();
    (name.clone(), Path::new("tests/corpus").join(name))
}

/// Compiles every corpus entry and snapshots its diagnostics, IR JSON,
/// generated Rust and TypeScript, and lowered codegen model. Each entry's
/// snapshots are suffixed with the entry directory name (`@veh-common`,
/// `@diag-showcase`, …).
#[test]
fn corpus_entries_compile_to_reviewed_snapshots() {
    insta::glob!("corpus", "*/ridl.toml", |manifest| {
        let (name, entry) = crate_relative_entry(manifest);
        let compiled = compile_entry(&entry);

        insta::with_settings!({ snapshot_suffix => name.clone() }, {
            insta::assert_snapshot!("diagnostics", compiled.diagnostics);
            insta::assert_snapshot!("ir", compiled.ir_json);
            insta::assert_snapshot!("rust", compiled.rust);
            insta::assert_snapshot!("typescript", compiled.typescript);
            insta::assert_snapshot!("codegen", compiled.codegen);
            // Only an entry that declares a `system` and checks clean has one,
            // so no placeholder snapshot is written for the others.
            if let Some(system) = &compiled.system_json {
                insta::assert_snapshot!("system", system);
            }
        });
    });
}

/// Copies the directory tree at `from` to `to`.
fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("create a copy directory");
    for entry in std::fs::read_dir(from).expect("read a corpus directory") {
        let entry = entry.expect("read a corpus entry");
        let target = to.join(entry.file_name());
        if entry.file_type().expect("read a file type").is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), &target).expect("copy a corpus file");
        }
    }
}

/// Appends the default ceiling of every kind (ADR-0030) to the `[limits.kind]`
/// table of each unit manifest under `root`, so that a bound above a kind's
/// default ceiling is reported whatever the rules for a unit with no table.
fn set_default_ceilings(root: &Path) {
    for entry in std::fs::read_dir(root).expect("read a corpus directory") {
        let path = entry.expect("read a corpus entry").path();
        if path.is_dir() {
            set_default_ceilings(&path);
        } else if path.file_name().is_some_and(|name| name == "ridl.toml") {
            let text = std::fs::read_to_string(&path).expect("read a manifest");
            if text.contains("[package]") {
                std::fs::write(
                    &path,
                    format!(
                        "{text}\n[limits.kind]\nsignal = 3840\nevent = 3840\ncommand = 16128\nquery = 16128\n"
                    ),
                )
                .expect("write a manifest");
            }
        }
    }
}

/// The reply of `getFaultPage` fits the default ceiling of a query in every
/// encoding the entry enables (flatbuffers, proto3 and podbuf), so the entry
/// draws no size error when each unit gives the default ceilings. A manifest
/// error would skip the size pass, so one fails the test too.
#[test]
fn veh_cluster_payloads_fit_the_default_ceilings() {
    let copy = tempfile::tempdir().expect("a temp dir");
    copy_tree(Path::new("tests/corpus/veh-cluster"), copy.path());
    set_default_ceilings(copy.path());
    let diagnostics = ridlc::run_check(copy.path(), ridl_core::Frozen::No)
        .expect("the corpus entry checks")
        .diagnostics;
    let sized: Vec<_> = diagnostics
        .iter()
        .filter(|diagnostic| {
            diagnostic.code.as_str() == "RIDL-151" || diagnostic.code.as_str().starts_with("MANI-")
        })
        .map(|diagnostic| diagnostic.message.clone())
        .collect();
    assert!(sized.is_empty(), "{sized:#?}");
}

/// A service composing two interfaces (ADR-0015 decision 12) compiles clean,
/// lowers each reference canonicalized on its own, and survives both
/// interchange encodings unchanged — the list is package data the encodings
/// must carry, not a lowering-only view. The
/// generation halves of the same claim are the `services-workspace` Rust and
/// TypeScript snapshots, which carry `fleet.vehicle.Cockpit`'s rows.
#[test]
fn a_composed_service_compiles_and_round_trips_through_the_ir() {
    let mut db = RidlDatabase::default();
    let std = std_package(&mut db);
    let loaded = load_workspace(
        &mut db,
        Path::new("tests/corpus/services-workspace"),
        ridlc::running_release(),
    )
    .expect("the services-workspace entry loads");
    let workspace = loaded.workspace;
    let vehicle = workspace
        .packages(&db)
        .iter()
        .copied()
        .find(|pkg| pkg.name(&db) == "fleet.vehicle")
        .expect("the publishing member is in the workspace");

    let checked = check_package(&db, workspace, vehicle, std);
    assert!(
        checked
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.severity != Severity::Error),
        "the composed service compiles clean, got: {:?}",
        checked.diagnostics
    );

    let cockpit = checked
        .ir
        .services
        .iter()
        .find(|service| service.name == "fleet.vehicle.Cockpit")
        .expect("the composed service lowers");
    let references: Vec<String> = cockpit
        .shapes
        .iter()
        .map(|slot| match &slot.kind {
            Some(ridl_ir::v2::service_shape::Kind::InterfaceRef(reference)) => reference.clone(),
            other => panic!("unexpected entry kind: {other:?}"),
        })
        .collect();
    assert_eq!(
        references,
        ["fleet.contracts.DoorControl", "fleet.contracts.Telemetry"],
        "each reference is canonicalized on its own, in source order",
    );

    // Both encodings carry the shape list unchanged (JSON is the canonical
    // encoding and the baseline format, binary the derived compact form —
    // ADR-0014 decisions 5 and 9, the latter amended 2026-09-22).
    let json = ridl_ir::v2::to_json_pretty(&checked.ir).expect("the IR serializes as JSON");
    assert_eq!(
        ridl_ir::v2::from_json(&json).expect("the JSON parses back"),
        checked.ir
    );
    let binary = ridl_ir::v2::to_binary(&checked.ir);
    assert_eq!(
        ridl_ir::v2::from_binary(binary.as_slice()).expect("the binary decodes"),
        checked.ir
    );
}

/// Every code the ridl profile defines (ridl reference §16, plus the shared
/// FORM/MANI/TYPL codes the ridl profile added or folded in), paired with where
/// the corpus provokes it. `Showcase` means the `ridl-diag-showcase` entry
/// emits it; every other variant names the reason it cannot live there and
/// where it does live.
///
/// This table is the machine-checked half of the diagnostic index: a code
/// listed as `Showcase` that stops firing fails
/// [`showcase_provokes_exactly_the_expected_codes`].
///
/// Membership is checked against the catalogue by
/// [`ridl_profile_codes_match_the_catalogue`]: this list holds every `RIDL-`
/// code in `RIDL_CATALOG` and no others. That was not always so. The list is
/// code *strings* with no link to the `DiagCode` constants, so a code minted in
/// `ridl-core` and left out of it compiled and passed the suite — proven by
/// minting `RIDL-150` in `RIDL_CATALOG` with no entry here. The two lists
/// agreed by coincidence rather than by construction until that test was added.
///
/// The remaining gap is the `Provoked` half. ADR-0008 decision 21's declare-once
/// macro covers the catalogue and does not reach this list: the discriminator
/// has no catalogue equivalent, so generating the list from the same declaration
/// was not attempted, and which fixture provokes a code is still written down by
/// hand. That gap is recorded as separate work in issue #172.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Provoked {
    /// Emitted by the diagnostic showcase of the table's profile: the
    /// `ridl-diag-showcase` entry for [`RIDL_PROFILE_CODES`], the
    /// `rsdl-diag-showcase` entry for [`RSDL_PROFILE_CODES`].
    Showcase,
    /// Emitted elsewhere, by a fixture this crate does not compile. The first
    /// field is that fixture's path **from the repository root**, checked to
    /// exist by [`every_ridl_profile_code_has_a_living_example`]; the second is
    /// the reason the code cannot be part of a single compile of the showcase.
    ///
    /// The path is not decoration. Asserting only that the reason string is
    /// non-empty would be unfalsifiable — a `&'static str` literal is never
    /// empty — so the test that presents itself as the coverage index would
    /// pass with the fixture deleted.
    Elsewhere {
        fixture: &'static str,
        reason: &'static str,
    },
}

use Provoked::{Elsewhere, Showcase};

const RIDL_PROFILE_CODES: &[(&str, Provoked)] = &[
    ("RIDL-100", Showcase),
    ("RIDL-101", Showcase),
    ("RIDL-102", Showcase),
    ("RIDL-103", Showcase),
    ("RIDL-104", Showcase),
    ("RIDL-105", Showcase),
    ("RIDL-106", Showcase),
    ("RIDL-107", Showcase),
    ("RIDL-108", Showcase),
    ("RIDL-109", Showcase),
    ("RIDL-110", Showcase),
    ("RIDL-112", Showcase),
    ("RIDL-141", Showcase),
    ("RIDL-142", Showcase),
    ("RIDL-143", Showcase),
    ("RIDL-144", Showcase),
    ("RIDL-145", Showcase),
    ("RIDL-149", Showcase),
    ("RIDL-159", Showcase),
    (
        "RIDL-151",
        Elsewhere {
            fixture: "crates/ridlc/tests/payload_limits.rs",
            reason: "the payload limits come from the `[limits]` table of a unit's manifest and \
                     are checked after lowering, and the corpus runner assembles its own passes, \
                     so the showcase compile never reaches them. Provoked by \
                     `the_declared_limit_boundary_is_exact` and the other tests in \
                     `crates/ridlc/tests/payload_limits.rs`",
        },
    ),
    (
        "RIDL-152",
        Elsewhere {
            fixture: "crates/ridlc/tests/payload_limits.rs",
            reason: "the `[limits]` table is read from a unit's manifest, which the corpus \
                     runner does not load. Provoked by `an_unmatched_name_is_ridl_152` in \
                     `crates/ridlc/tests/payload_limits.rs`",
        },
    ),
    (
        "RIDL-153",
        Elsewhere {
            fixture: "crates/ridlc/tests/podbuf_checks.rs",
            reason: "the podbuf checks run in the shared check pass, over the manifest's \
                     `[backend.<name>]` encodings, and the corpus runner assembles its own \
                     passes, so the showcase compile never reaches them. Provoked by \
                     `a_type_above_u32_max_bytes_is_ridl_153_naming_it` in \
                     `crates/ridlc/tests/podbuf_checks.rs`",
        },
    ),
    (
        "RIDL-154",
        Elsewhere {
            fixture: "crates/ridlc/tests/podbuf_checks.rs",
            reason: "the podbuf checks run in the shared check pass, over the manifest's \
                     `[backend.<name>]` encodings, and the corpus runner assembles its own \
                     passes, so the showcase compile never reaches them. Provoked by \
                     `an_array_past_65535_elements_or_bytes_per_element_is_ridl_154` in \
                     `crates/ridlc/tests/podbuf_checks.rs`",
        },
    ),
    (
        "RIDL-155",
        Elsewhere {
            fixture: "crates/ridlc/tests/podbuf_checks.rs",
            reason: "the podbuf checks run in the shared check pass, over the manifest's \
                     `[backend.<name>]` encodings, and the corpus runner assembles its own \
                     passes, so the showcase compile never reaches them. Provoked by \
                     `a_deprecated_field_with_no_valid_value_is_ridl_155` in \
                     `crates/ridlc/tests/podbuf_checks.rs`",
        },
    ),
    (
        "RIDL-156",
        Elsewhere {
            fixture: "crates/ridl/tests/lints.rs",
            reason: "the lint runs in `ridl check` only, because it reads the published \
                     baseline and `ridlc` does not, so the showcase compile never reaches it. \
                     Provoked by \
                     `a_struct_whose_order_wastes_padding_draws_ridl_156_with_both_sizes_and_the_saving_order` \
                     in `crates/ridl/tests/lints.rs`",
        },
    ),
    (
        "RIDL-157",
        Elsewhere {
            fixture: "crates/ridlc/tests/payload_ceiling.rs",
            reason: "the size pass runs inside the shared check pass, over the codegen model \
                     and the manifest's `[backend.<name>]` encodings, and the corpus runner \
                     assembles its own passes, so the showcase compile never reaches it. \
                     Provoked by `a_signal_above_its_default_ceiling_draws_ridl_157` and the \
                     other tests in `crates/ridlc/tests/payload_ceiling.rs`",
        },
    ),
    (
        "RIDL-160",
        Elsewhere {
            fixture: "crates/ridl-sem/src/check/nested.rs",
            reason: "unreachable at nesting depth 1, because RIDL-159 refuses a nested \
                     interface that has a nested member before any walk could return to \
                     its start. Provoked by a unit test of the checker in \
                     `crates/ridl-sem/src/check/nested.rs`",
        },
    ),
    (
        "RIDL-166",
        Elsewhere {
            fixture: "crates/ridl/tests/nested_refusal.rs",
            reason: "the target of the member is an interface of another unit, so the \
                     showcase, which is one unit, cannot hold it. Provoked by \
                     `ridl_166_cross_unit_nested_member` in \
                     `crates/ridl/tests/nested_refusal.rs`",
        },
    ),
    (
        "RIDL-167",
        Elsewhere {
            fixture: "crates/ridl/tests/nested_refusal.rs",
            reason: "the refusal runs at the build entry point, for an emit that does not \
                     generate nested members or a codegen plugin, and in the rsdl closure \
                     check, and the corpus runner assembles its own passes, so the showcase \
                     compile never reaches it. Provoked by \
                     `build_refuses_each_emit_that_does_not_generate_nested_members` and \
                     `check_refuses_a_system_whose_service_nests` in \
                     `crates/ridl/tests/nested_refusal.rs`",
        },
    ),
    (
        "RIDL-168",
        Elsewhere {
            fixture: "crates/ridl/tests/nested_refusal.rs",
            reason: "the refusal runs at the build entry point, for the Rust emit, and the \
                     corpus runner assembles its own passes, so the showcase compile never \
                     reaches it. Provoked by \
                     `ridl_168_refuses_each_stream_member_of_a_nested_interface` and \
                     `ridl_168_refuses_a_nested_interface_the_rust_emitter_skips` in \
                     `crates/ridl/tests/nested_refusal.rs`",
        },
    ),
    ("RIDL-161", Showcase),
    ("RIDL-162", Showcase),
    ("RIDL-163", Showcase),
    ("RIDL-164", Showcase),
    ("RIDL-165", Showcase),
    ("RIDL-201", Showcase),
    ("RIDL-202", Showcase),
    ("RIDL-301", Showcase),
    ("RIDL-302", Showcase),
    ("RIDL-303", Showcase),
    ("RIDL-304", Showcase),
    ("RIDL-305", Showcase),
    ("RIDL-306", Showcase),
    ("RIDL-307", Showcase),
    ("RIDL-308", Showcase),
    ("RIDL-401", Showcase),
    ("RIDL-402", Showcase),
    ("RIDL-403", Showcase),
    ("RIDL-404", Showcase),
    ("RIDL-405", Showcase),
    ("RIDL-406", Showcase),
    (
        "RIDL-407",
        Elsewhere {
            fixture: "crates/ridl/tests/baseline-corpus/.ridl/baseline/corpus.baseline.ir.json",
            reason: "the baseline-aware desk check reads a workspace-local baseline, which is \
                     outside `ridlc`'s source-to-IR function, so it is never a compile \
                     diagnostic (ADR-0008 decisions 9 and 13). Provoked by the committed \
                     baseline corpus member, driven by \
                     `check_reports_ordinal_drift_against_the_committed_baseline` and \
                     `inline_shape_removal_spans_the_service_name` in \
                     `crates/ridl/tests/baseline_desk.rs`",
        },
    ),
    (
        "RIDL-408",
        Elsewhere {
            fixture: "crates/ridl/tests/baseline_gate.rs",
            reason: "the publication gate reads the baseline directory that `ridl baseline` is \
                     about to replace, which is outside `ridlc`'s source-to-IR function, so it \
                     is never a compile diagnostic (ADR-0008 decisions 9 and 13). Provoked by \
                     `baseline_refuses_to_publish_an_untombstoned_removal` in \
                     `crates/ridl/tests/baseline_gate.rs`",
        },
    ),
    ("RIDL-409", Showcase),
    ("RIDL-410", Showcase),
    (
        "RIDL-411",
        Elsewhere {
            fixture: "crates/ridl/tests/baseline_gate.rs",
            reason: "the publication gate reads the snapshot `ridl baseline` is about to \
                     publish, outside `ridlc`'s source-to-IR function, so it is never a \
                     compile diagnostic (ADR-0008 decisions 9 and 13; lock design section 8). \
                     Provoked by `baseline_refuses_a_provisional_number` in \
                     `crates/ridl/tests/baseline_gate.rs`",
        },
    ),
    (
        "RIDL-412",
        Elsewhere {
            fixture: "crates/ridl/tests/baseline_gate.rs",
            reason: "the publication gate reads the baseline directory that `ridl baseline` is \
                     about to replace, outside `ridlc`'s source-to-IR function, so it is never \
                     a compile diagnostic (ADR-0008 decisions 9 and 13; lock design section 8). \
                     Provoked by `baseline_refuses_a_number_dropped_without_a_retired_entry` in \
                     `crates/ridl/tests/baseline_gate.rs`",
        },
    ),
    ("RIDL-413", Showcase),
    (
        "RIDL-414",
        Elsewhere {
            fixture: "crates/ridlc/tests/design_lints.rs",
            reason: "a workspace design lint; provoked by \
                     `low_cohesion_interface_is_reported_with_its_groups` \
                     in `crates/ridlc/tests/design_lints.rs`",
        },
    ),
    (
        "RIDL-416",
        Elsewhere {
            fixture: "crates/ridl-core/src/workspace.rs",
            reason: "the loader reads the unit's directory tree, outside `ridlc`'s \
                     source-to-IR function, so it is never a compile diagnostic of a \
                     source string. Provoked by `a_lock_in_a_subdirectory_is_not_read` \
                     in `crates/ridl-core/src/workspace.rs`",
        },
    ),
    (
        "RIDL-417",
        Elsewhere {
            fixture: "crates/ridl-core/src/workspace.rs",
            reason: "the loader reads the unit's directory tree, outside `ridlc`'s \
                     source-to-IR function, so it is never a compile diagnostic of a \
                     source string. Provoked by `a_rxdl_file_is_reported_and_not_compiled` \
                     in `crates/ridl-core/src/workspace.rs`",
        },
    ),
    ("RIDL-418", Showcase),
    // The shared codes the ridl profile added or folded in.
    ("TYPL-005", Showcase),
    ("TYPL-106", Showcase),
    ("FORM-106", Showcase),
    ("FORM-107", Showcase),
    ("FORM-108", Showcase),
    ("MANI-009", Showcase),
    ("TYPL-215", Showcase),
    ("TYPL-216", Showcase),
    ("TYPL-217", Showcase),
    ("TYPL-218", Showcase),
    ("TYPL-219", Showcase),
    ("TYPL-220", Showcase),
    ("TYPL-225", Showcase),
    ("TYPL-301", Showcase),
    (
        "TYPL-302",
        Elsewhere {
            fixture: "crates/ridlc/tests/corpus/diag-showcase/profile_boundary.typl",
            reason: "a duration literal or timing annotation in a typl context — already \
                     the artifact of record in the `diag-showcase` entry, and repeating \
                     it here would duplicate the index entry rather than add one",
        },
    ),
    ("TYPL-303", Showcase),
    ("TYPL-304", Showcase),
];

/// The codes the showcase emits that are not ridl-profile codes: parse and
/// vocabulary diagnostics the deliberately broken source drags in. They are
/// listed so the exact-set assertion below stays exact — a new one appearing
/// means the showcase's source changed shape.
const SHOWCASE_INCIDENTAL_CODES: &[&str] = &[
    // The interaction-boundary narrowings (`narrowing.ridl`) report through it:
    // an optional payload, an optional parameter, a map parameter. The stray
    // `struct` in an interface body no longer does — that is RIDL-107, raised
    // by the parser where the declaration is recognised.
    "FORM-102",
    // A rejected return type (`narrowing_returns.ridl`). Both this and
    // FORM-102 are raised from many places, which is why the narrowings have
    // their own message-level assertion — set equality over codes alone would
    // not notice one of them starting to accept.
    "FORM-101",
    // `Serial` and `NestedCode` carry a `match` pattern, so neither has a
    // derivable init — the typl-level statement of the condition RIDL-109
    // escalates for a signal.
    "TYPL-115",
];

#[test]
fn showcase_includes_group_depth_and_reversed_quantifier_refusals() {
    let compiled = compile_entry(Path::new("tests/corpus/ridl-diag-showcase"));
    for message in [
        "groups are nested deeper than 250",
        "has a maximum below its minimum",
    ] {
        assert!(
            compiled.diagnostics.contains(message),
            "missing {message}:\n{}",
            compiled.diagnostics
        );
    }
}

/// The diagnostic showcase emits exactly the expected codes: every ridl-profile
/// code marked [`Showcase`], plus the listed incidental ones, and nothing else.
///
/// Set *equality* is the assertion, not containment. A code that quietly stops
/// firing fails on the missing side; a code that starts firing where it was not
/// meant to fails on the extra side. Containment would only catch the first.
#[test]
fn showcase_provokes_exactly_the_expected_codes() {
    let compiled = compile_entry(Path::new("tests/corpus/ridl-diag-showcase"));

    let actual: std::collections::BTreeSet<&str> = compiled
        .coded
        .iter()
        .map(|(code, _)| code.as_str())
        .collect();
    let expected: std::collections::BTreeSet<&str> = RIDL_PROFILE_CODES
        .iter()
        .filter(|(_, where_)| *where_ == Showcase)
        .map(|(code, _)| *code)
        .chain(SHOWCASE_INCIDENTAL_CODES.iter().copied())
        .collect();

    let missing: Vec<&str> = expected.difference(&actual).copied().collect();
    let unexpected: Vec<&str> = actual.difference(&expected).copied().collect();
    assert!(
        missing.is_empty() && unexpected.is_empty(),
        "the diagnostic showcase drifted.\n  no longer provoked: {missing:?}\n  \
         newly provoked: {unexpected:?}",
    );
}

/// `RIDL_PROFILE_CODES` holds every `RIDL-` code the catalogue declares, and no
/// others.
///
/// Without this, the only thing tying the two together was that someone
/// remembered to edit both: a code minted in `RIDL_CATALOG` and left out of the
/// list is invisible to the whole suite, because every other assertion here
/// iterates the list. The coverage index would then be silently incomplete
/// while still passing.
///
/// Only the `RIDL-` namespace is compared. The list also carries the shared
/// FORM, MANI, and TYPL codes the ridl profile added or folded in, and
/// those catalogues hold many codes the profile does not claim, so equality
/// over them would assert something untrue. Membership is all this checks —
/// where each code is provoked stays hand-written (issue #172).
#[test]
fn ridl_profile_codes_match_the_catalogue() {
    let catalogued: std::collections::BTreeSet<&str> = ridl_core::diag::RIDL_CATALOG
        .iter()
        .map(|entry| entry.code.as_str())
        .collect();
    let listed: std::collections::BTreeSet<&str> = RIDL_PROFILE_CODES
        .iter()
        .map(|(code, _)| *code)
        .filter(|code| code.starts_with("RIDL-"))
        .collect();

    let unlisted: Vec<&str> = catalogued.difference(&listed).copied().collect();
    let uncatalogued: Vec<&str> = listed.difference(&catalogued).copied().collect();
    assert!(
        unlisted.is_empty() && uncatalogued.is_empty(),
        "`RIDL_PROFILE_CODES` and `RIDL_CATALOG` disagree.\n  \
         in the catalogue, absent from this list: {unlisted:?}\n  \
         in this list, absent from the catalogue: {uncatalogued:?}",
    );
}

/// The repository root, reached from this crate's directory (the working
/// directory `cargo test` sets). An [`Elsewhere`] fixture lives in a sibling
/// crate, so its recorded path is root-relative.
fn repository_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .find(|dir| dir.join("Cargo.lock").is_file() && dir.join("justfile").is_file())
        .expect("the repository root is an ancestor of this crate")
        .to_path_buf()
}

/// Every ridl-profile diagnostic has a living example.
///
/// A code recorded as [`Showcase`] must be emitted by the showcase. A code
/// recorded as [`Elsewhere`] must name a fixture that **exists on disk** — not
/// merely carry a reason string. The reason-only version of this assertion was
/// unfalsifiable (`!reason.is_empty()` on a string literal), so the one test
/// whose entire job is to be the coverage index passed with the referenced
/// fixture deleted. Checking the path restores the property the name claims.
///
/// The fixture check is deliberately a file-existence check rather than a
/// re-run of the sibling crate's test: this crate cannot drive `ridl`'s binary,
/// and the named test in `crates/ridl/tests/baseline_desk.rs` is where the
/// diagnostic itself is pinned. What this assertion buys is that the two
/// cannot drift apart silently — deleting the fixture fails here, and the
/// reason string names exactly which test to look at.
#[test]
fn every_ridl_profile_code_has_a_living_example() {
    let showcase: std::collections::BTreeSet<String> =
        compile_entry(Path::new("tests/corpus/ridl-diag-showcase"))
            .coded
            .into_iter()
            .map(|(code, _)| code)
            .collect();
    let root = repository_root();

    for (code, provoked) in RIDL_PROFILE_CODES {
        match provoked {
            Showcase => assert!(
                showcase.contains(*code),
                "{code} is recorded as provoked by the showcase but the showcase does not emit it",
            ),
            Elsewhere { fixture, reason } => {
                assert!(
                    root.join(fixture).exists(),
                    "{code} is not provoked by the showcase, and the fixture recorded as its \
                     living example is gone: {fixture}\n  recorded reason: {reason}",
                );
                assert!(
                    !showcase.contains(*code),
                    "{code} is recorded as provoked elsewhere, but the showcase emits it now — \
                     move it to `Showcase`",
                );
            }
        }
    }
}

/// Every test an [`Elsewhere`] reason cites by name exists in the file the
/// same reason names.
///
/// A reason string is prose, so the compiler checks none of it: when the
/// sibling crate renamed a baseline-desk test, the RIDL-407 reason kept the
/// old name and pointed readers at a test that no longer existed. This reads
/// each backticked snake_case identifier in a reason as a test name and
/// requires a `fn` of that name in one of the `.rs` files the reason cites.
#[test]
fn every_test_cited_in_an_elsewhere_reason_exists() {
    let root = repository_root();
    for (code, provoked) in RIDL_PROFILE_CODES.iter().chain(RSDL_PROFILE_CODES) {
        let Elsewhere { reason, .. } = provoked else {
            continue;
        };
        // Backticked spans are the odd-numbered segments of a backtick split.
        let spans: Vec<&str> = reason.split('`').skip(1).step_by(2).collect();
        let files: Vec<&&str> = spans.iter().filter(|s| s.ends_with(".rs")).collect();
        let test_names = spans.iter().filter(|s| {
            s.contains('_')
                && s.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        });
        for name in test_names {
            let defined = files.iter().any(|file| {
                std::fs::read_to_string(root.join(file))
                    .is_ok_and(|source| source.contains(&format!("fn {name}(")))
            });
            assert!(
                defined,
                "{code}: the reason cites `{name}`, and no `.rs` file the reason names \
                 ({files:?}) defines a function of that name",
            );
        }
    }
}

/// Every code the rsdl profile implements (rsdl reference §16.1, plus the shared
/// FORM codes an `.rsdl` file draws), paired with where the corpus provokes it.
/// `Showcase` means the `rsdl-diag-showcase` entry emits it; `Elsewhere` names
/// the fixture that does and the reason the showcase cannot.
///
/// A code joins this list in the change that first raises it, and
/// [`rsdl_profile_codes_match_the_catalogue`] holds the `RSDL-` rows equal to
/// `RSDL_CATALOG`.
const RSDL_PROFILE_CODES: &[(&str, Provoked)] = &[
    ("RSDL-305", Showcase),
    ("RSDL-306", Showcase),
    ("RSDL-307", Showcase),
    ("RSDL-308", Showcase),
    ("RSDL-309", Showcase),
    ("RSDL-310", Showcase),
    ("RSDL-311", Showcase),
    ("RSDL-312", Showcase),
    ("RSDL-313", Showcase),
    (
        "RSDL-314",
        Elsewhere {
            fixture: "crates/ridl/tests/instance_lock_cli.rs",
            reason: "the finding reads the `instances.lock` beside the root manifest, which a \
                     compile of the showcase directory does not carry. Provoked by \
                     `check_reports_an_orphan_instance_entry_as_rsdl_314` in \
                     `crates/ridl/tests/instance_lock_cli.rs`",
        },
    ),
    (
        "RSDL-315",
        Elsewhere {
            fixture: "crates/ridl/tests/instance_lock_cli.rs",
            reason: "the finding reads the `instances.lock` beside the root manifest, which a \
                     compile of the showcase directory does not carry. Provoked by \
                     `check_reports_a_malformed_instance_lock_as_rsdl_315` in \
                     `crates/ridl/tests/instance_lock_cli.rs`",
        },
    ),
    ("RSDL-403", Showcase),
    ("RSDL-408", Showcase),
    ("RSDL-409", Showcase),
    ("RSDL-502", Showcase),
    ("RSDL-504", Showcase),
    ("RSDL-601", Showcase),
    ("RSDL-602", Showcase),
    ("RSDL-603", Showcase),
    ("RSDL-604", Showcase),
    ("RSDL-701", Showcase),
    ("RSDL-702", Showcase),
    ("RSDL-704", Showcase),
    ("RSDL-705", Showcase),
    ("RSDL-706", Showcase),
    ("RSDL-707", Showcase),
    ("RSDL-708", Showcase),
    ("RSDL-709", Showcase),
    ("RSDL-710", Showcase),
    ("RSDL-711", Showcase),
    ("RSDL-804", Showcase),
    ("RSDL-805", Showcase),
    ("RSDL-806", Showcase),
    (
        "RSDL-807",
        Elsewhere {
            fixture: "crates/ridlc/tests/fixtures/link-encodings/topology.rsdl",
            reason: "the lint compares a link's encoding with the `encodings` list of each \
                     backend a build emits, which only the build driver knows, so it is never a \
                     compile diagnostic and `check` never raises it. Provoked by \
                     `a_link_whose_encoding_is_not_emitted_warns_once` in \
                     `crates/ridlc/tests/cli.rs`",
        },
    ),
    (
        "RSDL-808",
        Elsewhere {
            fixture: "crates/ridlc/tests/rust_crate_emit.rs",
            reason: "the lint needs the backend to skip an interface, which only a build that \
                     emits Rust for a workspace with a system does, so it is never a compile \
                     diagnostic and `check` never raises it. Provoked by \
                     `a_component_with_an_untyped_interface_draws_the_lint_and_still_builds` in \
                     `crates/ridlc/tests/rust_crate_emit.rs`",
        },
    ),
    ("RSDL-901", Showcase),
    ("RSDL-903", Showcase),
    ("RSDL-904", Showcase),
    ("RSDL-905", Showcase),
    ("RSDL-906", Showcase),
    ("RSDL-907", Showcase),
    ("RSDL-908", Showcase),
    // The shared codes the rsdl grammar, the rsdl attribute check and the rsdl
    // name check raise.
    ("FORM-101", Showcase),
    ("FORM-102", Showcase),
    ("FORM-106", Showcase),
    ("FORM-107", Showcase),
    ("FORM-108", Showcase),
    ("TYPL-009", Showcase),
];

/// The rsdl diagnostic showcase emits exactly the codes [`RSDL_PROFILE_CODES`]
/// marks [`Showcase`], and nothing else — set equality, as for the ridl
/// showcase ([`showcase_provokes_exactly_the_expected_codes`]).
#[test]
fn rsdl_showcase_provokes_exactly_the_expected_codes() {
    let compiled = compile_entry(Path::new("tests/corpus/rsdl-diag-showcase"));

    let actual: std::collections::BTreeSet<&str> = compiled
        .coded
        .iter()
        .map(|(code, _)| code.as_str())
        .collect();
    let expected: std::collections::BTreeSet<&str> = RSDL_PROFILE_CODES
        .iter()
        .filter(|(_, where_)| *where_ == Showcase)
        .map(|(code, _)| *code)
        .collect();

    let missing: Vec<&str> = expected.difference(&actual).copied().collect();
    let unexpected: Vec<&str> = actual.difference(&expected).copied().collect();
    assert!(
        missing.is_empty() && unexpected.is_empty(),
        "the rsdl diagnostic showcase drifted.\n  no longer provoked: {missing:?}\n  \
         newly provoked: {unexpected:?}",
    );
}

/// `RSDL_PROFILE_CODES` holds every `RSDL-` code the catalogue declares, and no
/// others — the rsdl counterpart of [`ridl_profile_codes_match_the_catalogue`].
#[test]
fn rsdl_profile_codes_match_the_catalogue() {
    let catalogued: std::collections::BTreeSet<&str> = ridl_core::diag::RSDL_CATALOG
        .iter()
        .map(|entry| entry.code.as_str())
        .collect();
    let listed: std::collections::BTreeSet<&str> = RSDL_PROFILE_CODES
        .iter()
        .map(|(code, _)| *code)
        .filter(|code| code.starts_with("RSDL-"))
        .collect();

    let unlisted: Vec<&str> = catalogued.difference(&listed).copied().collect();
    let uncatalogued: Vec<&str> = listed.difference(&catalogued).copied().collect();
    assert!(
        unlisted.is_empty() && uncatalogued.is_empty(),
        "`RSDL_PROFILE_CODES` and `RSDL_CATALOG` disagree.\n  \
         in the catalogue, absent from this list: {unlisted:?}\n  \
         in this list, absent from the catalogue: {uncatalogued:?}",
    );
}

/// Every rsdl-profile code recorded as [`Elsewhere`] names a fixture that
/// exists on disk and is not emitted by the showcase — the half of
/// [`every_ridl_profile_code_has_a_living_example`] that
/// [`rsdl_showcase_provokes_exactly_the_expected_codes`] does not already
/// cover.
#[test]
fn every_rsdl_profile_code_has_a_living_example() {
    let showcase: std::collections::BTreeSet<String> =
        compile_entry(Path::new("tests/corpus/rsdl-diag-showcase"))
            .coded
            .into_iter()
            .map(|(code, _)| code)
            .collect();
    let root = repository_root();
    for (code, provoked) in RSDL_PROFILE_CODES {
        if let Elsewhere { fixture, reason } = provoked {
            assert!(
                root.join(fixture).exists(),
                "{code}: the fixture recorded as its living example is gone: {fixture}\n  \
                 recorded reason: {reason}",
            );
            assert!(
                !showcase.contains(*code),
                "{code} is recorded as provoked elsewhere, but the rsdl showcase emits it now \
                 — move it to `Showcase`",
            );
        }
    }
}

/// The rsdl codes in force, read from the rsdl reference §16.1 table, each with
/// the severity its row gives.
fn rsdl_reference_codes() -> std::collections::BTreeMap<String, Severity> {
    let path = repository_root().join("docs/specification/rsdl-language-reference.md");
    let reference = std::fs::read_to_string(&path).expect("the rsdl reference is readable");
    let table = reference
        .split("### 16.1 Codes in force")
        .nth(1)
        .and_then(|rest| rest.split("### 16.2").next())
        .expect("the rsdl reference has a §16.1 table");
    table
        .lines()
        .filter_map(|line| {
            let cells: Vec<&str> = line.split('|').map(str::trim).collect();
            let [_, code, _, severity, ..] = cells.as_slice() else {
                return None;
            };
            if !code.starts_with("RSDL-") {
                return None;
            }
            let severity = match *severity {
                "error" => Severity::Error,
                warning if warning.starts_with("warning") => Severity::Warning,
                other => panic!("{code}: the §16.1 table gives the unknown severity `{other}`"),
            };
            Some((code.to_string(), severity))
        })
        .collect()
}

/// `RSDL_PROFILE_CODES` lists exactly the codes of the rsdl reference §16.1
/// table, in both directions, and the catalogue gives each code the severity
/// its row gives. With [`rsdl_profile_codes_match_the_catalogue`], the table,
/// this list and `RSDL_CATALOG` hold one set of codes.
#[test]
fn rsdl_profile_codes_match_the_reference_table() {
    let reference = rsdl_reference_codes();
    let in_table: BTreeSet<&str> = reference.keys().map(String::as_str).collect();
    let listed: BTreeSet<&str> = RSDL_PROFILE_CODES
        .iter()
        .map(|(code, _)| *code)
        .filter(|code| code.starts_with("RSDL-"))
        .collect();

    let unlisted: Vec<&str> = in_table.difference(&listed).copied().collect();
    let untabled: Vec<&str> = listed.difference(&in_table).copied().collect();
    assert!(
        unlisted.is_empty() && untabled.is_empty(),
        "`RSDL_PROFILE_CODES` and the rsdl reference §16.1 table disagree.\n  \
         in the table, absent from this list: {unlisted:?}\n  \
         in this list, absent from the table: {untabled:?}",
    );
    for entry in ridl_core::diag::RSDL_CATALOG {
        let code = entry.code.as_str();
        assert_eq!(
            reference.get(code),
            Some(&entry.severity),
            "{code}: the catalogue severity differs from the rsdl reference §16.1 table",
        );
    }
}

/// The rule of each row of the rsdl reference §16.1 table starts with the
/// summary of the catalogue entry for its code (see [`compare_rule`]), and a
/// row with no catalogue entry is on [`DEFERRED_OR_RETIRED`].
#[test]
fn rsdl_reference_rules_match_the_catalogue_summaries() {
    let rows = rsdl_reference_rows();
    let mut mismatches = Vec::new();
    for entry in ridl_core::diag::RSDL_CATALOG {
        let code = entry.code.as_str();
        match rows.get(code) {
            Some((rule, _)) => mismatches.extend(compare_rule(code, entry.summary, rule)),
            None => mismatches.push(format!("{code}: no row in the rsdl reference §16.1")),
        }
    }
    let row_codes: BTreeSet<&str> = rows.keys().map(String::as_str).collect();
    let catalogue_codes: BTreeSet<&str> = ridl_core::diag::RSDL_CATALOG
        .iter()
        .map(|entry| entry.code.as_str())
        .collect();
    let allowed = deferred_or_retired("RSDL-");
    mismatches.extend(table_only_mismatches(
        &row_codes,
        &catalogue_codes,
        &allowed,
    ));
    assert!(
        mismatches.is_empty(),
        "the rsdl catalogue disagrees with the reference §16.1 table:\n  {}",
        mismatches.join("\n  ")
    );
}

/// The codes a reference table specifies that the catalogue has no entry for,
/// each with the reason: the codes the checker does not emit yet, the codes
/// the lock retired, the retired lint RIDL-150, and the retired errors RIDL-140
/// and RIDL-158.
/// Each code is a prefix and a number, because the guard that finds code
/// literals in Rust sources (`codes_written_as_string_literals_are_all_catalogued`)
/// reads a quoted code as an emitted one, and none of these is catalogued.
const DEFERRED_OR_RETIRED: &[(&str, u16, &str)] = &[
    (
        "TYPL",
        107,
        "deferred: no pass emits it (driftsys/ridl#172)",
    ),
    (
        "TYPL",
        112,
        "deferred: no pass emits it (driftsys/ridl#172)",
    ),
    (
        "TYPL",
        205,
        "deferred: no pass emits it (driftsys/ridl#172)",
    ),
    (
        "TYPL",
        402,
        "deferred: the `@labels` vocabulary check is not emitted (driftsys/ridl#172)",
    ),
    (
        "TYPL",
        403,
        "deferred: the `@labels` combination check is not emitted (driftsys/ridl#172)",
    ),
    (
        "RIDL",
        140,
        "retired: a service name is in its package's namespace (ADR-0034 decision 6)",
    ),
    (
        "RIDL",
        146,
        "retired by the lock: a service's list holds no tombstone",
    ),
    (
        "RIDL",
        147,
        "retired by the lock: interface names are keyed by interface number",
    ),
    (
        "RIDL",
        148,
        "retired by the lock: `reserved` in a service's list is a parse error",
    ),
    (
        "RIDL",
        150,
        "retired: the error RIDL-157 reports a payload above the default ceiling of its kind \
         (ADR-0030 decision 7 as amended)",
    ),
    (
        "RIDL",
        158,
        "retired: the podbuf codec and the C header carry an open enum or enum set \
         (ADR-0031 decision 12)",
    ),
    (
        "RIDL",
        501,
        "deferred: the family and obligation checks of ridl §16.5 are not emitted",
    ),
    (
        "RIDL",
        502,
        "deferred: the family and obligation checks of ridl §16.5 are not emitted",
    ),
    (
        "RIDL",
        503,
        "deferred: the family and obligation checks of ridl §16.5 are not emitted",
    ),
    (
        "RIDL",
        504,
        "deferred: the family and obligation checks of ridl §16.5 are not emitted",
    ),
    (
        "RIDL",
        505,
        "deferred: the family and obligation checks of ridl §16.5 are not emitted",
    ),
    (
        "RIDL",
        506,
        "deferred: the family and obligation checks of ridl §16.5 are not emitted",
    ),
    (
        "RIDL",
        507,
        "deferred: the family and obligation checks of ridl §16.5 are not emitted",
    ),
    (
        "RIDL",
        508,
        "deferred: the family and obligation checks of ridl §16.5 are not emitted",
    ),
];

/// The [`DEFERRED_OR_RETIRED`] codes that start with `prefix`, written out.
fn deferred_or_retired(prefix: &str) -> Vec<(String, &'static str)> {
    DEFERRED_OR_RETIRED
        .iter()
        .filter(|(family, _, _)| prefix.starts_with(family))
        .map(|(family, number, reason)| (format!("{family}-{number}"), *reason))
        .collect()
}

/// The rows of a table whose code cell starts with `prefix`, each mapped to
/// its rule cell and its severity cell. A `\|` inside a cell is an escaped
/// pipe, not a column border, and reads as `|`. The code, rule and severity are
/// the first three cells, so a table may go on with more columns.
fn table_rows(section: &str, prefix: &str, what: &str) -> BTreeMap<String, (String, String)> {
    let mut rows = BTreeMap::new();
    for line in section.lines() {
        let cells: Vec<String> = line
            .replace("\\|", "\u{0}")
            .split('|')
            .map(|cell| cell.trim().replace('\u{0}', "|"))
            .collect();
        let [_, code, rule, severity, _, ..] = cells.as_slice() else {
            continue;
        };
        if !code.starts_with(prefix) {
            continue;
        }
        let previous = rows.insert(code.clone(), (rule.clone(), severity.clone()));
        assert!(previous.is_none(), "{what}: {code} has two rows");
    }
    rows
}

/// The rows of a language reference's `## 16. Diagnostics` tables whose code
/// starts with `prefix`.
fn reference_diagnostic_rows(file: &str, prefix: &str) -> BTreeMap<String, (String, String)> {
    let path = repository_root().join("docs/specification").join(file);
    let reference = std::fs::read_to_string(&path).expect("the reference is readable");
    let section = reference
        .split("## 16. Diagnostics")
        .nth(1)
        .and_then(|rest| rest.split("## 17.").next())
        .unwrap_or_else(|| panic!("{file} has a §16 Diagnostics section"));
    table_rows(section, prefix, &format!("{file} §16"))
}

/// The rows of the rsdl reference's §16.1 table.
fn rsdl_reference_rows() -> BTreeMap<String, (String, String)> {
    let path = repository_root().join("docs/specification/rsdl-language-reference.md");
    let reference = std::fs::read_to_string(&path).expect("the rsdl reference is readable");
    let table = reference
        .split("### 16.1 Codes in force")
        .nth(1)
        .and_then(|rest| rest.split("### 16.2").next())
        .expect("the rsdl reference has a §16.1 table");
    table_rows(table, "RSDL-", "the rsdl reference §16.1")
}

/// Compares a reference rule cell with a catalogue summary. The rule is the
/// summary, or the summary followed by a parenthesis (` (`) or an explanation
/// (` — `). A `, ` after the summary is not accepted: it is how a clause that
/// the catalogue lost stays hidden behind the summary that remains. Returns the
/// mismatch text, or `None` when the two agree.
fn compare_rule(code: &str, summary: &str, rule: &str) -> Option<String> {
    let leads = rule == summary
        || [" (", " — "]
            .iter()
            .any(|separator| rule.starts_with(&format!("{summary}{separator}")));
    (!leads).then(|| {
        format!(
            "{code}: the reference rule does not start with the catalogue summary\n    \
             summary: {summary}\n    rule:    {rule}"
        )
    })
}

/// The mismatches between the codes of a reference table and the codes of its
/// catalogue: a row with no catalogue entry must be on `allowed` (the deferred
/// and retired codes, each with its reason), an `allowed` code must have a row,
/// and an `allowed` code must have no catalogue entry.
fn table_only_mismatches(
    row_codes: &BTreeSet<&str>,
    catalogue_codes: &BTreeSet<&str>,
    allowed: &[(String, &str)],
) -> Vec<String> {
    let mut mismatches = Vec::new();
    for code in row_codes.difference(catalogue_codes) {
        if !allowed.iter().any(|(listed, _)| listed == code) {
            mismatches.push(format!(
                "{code}: a row with no catalogue entry that is not on the deferred or retired list"
            ));
        }
    }
    for (code, _) in allowed {
        if !row_codes.contains(code.as_str()) {
            mismatches.push(format!(
                "{code}: on the deferred or retired list, with no row"
            ));
        }
        if catalogue_codes.contains(code.as_str()) {
            mismatches.push(format!(
                "{code}: on the deferred or retired list, but the catalogue has an entry"
            ));
        }
    }
    mismatches
}

/// Every TYPL and RIDL catalogue entry has a row in its language reference's
/// §16 tables, the row gives the catalogue severity, and the row's rule starts
/// with the catalogue summary (see [`compare_rule`]). A row with no catalogue
/// entry must be on [`DEFERRED_OR_RETIRED`].
#[test]
fn typl_and_ridl_catalogue_entries_match_the_reference_tables() {
    let tables = [
        (
            "typl-language-reference.md",
            "TYPL-",
            ridl_core::diag::TYPL_CATALOG,
        ),
        (
            "ridl-language-reference.md",
            "RIDL-",
            ridl_core::diag::RIDL_CATALOG,
        ),
    ];
    let mut mismatches = Vec::new();
    for (file, prefix, catalogue) in tables {
        let rows = reference_diagnostic_rows(file, prefix);
        for entry in catalogue {
            let code = entry.code.as_str();
            let Some((rule, severity)) = rows.get(code) else {
                mismatches.push(format!("{code}: no row in {file} §16"));
                continue;
            };
            let expected = match entry.severity {
                Severity::Error => "error",
                Severity::Warning => "warning",
                Severity::Info => "info",
            };
            // A row may qualify the default severity after it: "warning; error
            // if active profile requires".
            let tabled = severity
                .split(|c: char| !c.is_ascii_alphabetic())
                .next()
                .unwrap_or_default();
            if tabled != expected {
                mismatches.push(format!(
                    "{code}: the catalogue severity is {expected}, {file} §16 gives `{severity}`"
                ));
            }
            mismatches.extend(compare_rule(code, entry.summary, rule));
        }
        let row_codes: BTreeSet<&str> = rows.keys().map(String::as_str).collect();
        let catalogue_codes: BTreeSet<&str> =
            catalogue.iter().map(|entry| entry.code.as_str()).collect();
        let allowed = deferred_or_retired(prefix);
        mismatches.extend(table_only_mismatches(
            &row_codes,
            &catalogue_codes,
            &allowed,
        ));
    }
    assert!(
        mismatches.is_empty(),
        "the TYPL and RIDL catalogues disagree with the reference tables:\n  {}",
        mismatches.join("\n  ")
    );
}

/// The rsdl showcase emits every `RSDL-` code at the severity the reference
/// §16.1 table gives it, and every shared code (`FORM-`, TYPL-009) as an error.
/// The catalogue severity is checked above; this checks the passes, which set a
/// diagnostic's severity themselves.
#[test]
fn rsdl_showcase_emits_each_code_at_its_reference_severity() {
    let reference = rsdl_reference_codes();
    let compiled = compile_entry(Path::new("tests/corpus/rsdl-diag-showcase"));
    for (code, severity) in &compiled.coded {
        let expected = if code.starts_with("RSDL-") {
            reference[code]
        } else {
            Severity::Error
        };
        assert_eq!(
            *severity, expected,
            "{code} is emitted at the wrong severity"
        );
    }
}

/// rsdl reference Appendix A, verbatim, as a workspace. It checks with no
/// error, and its only diagnostics are the warnings the example lists: RSDL-409
/// twice, for `Panel`'s and `Backend`'s `requires CruiseControl`, and RSDL-804
/// for `linux.cpuset`, which the command drivers raise because they claim no
/// backend namespace (plan decision P-B4). The coded list is in the order the
/// diagnostics snapshot lists them.
#[test]
fn rsdl_appendix_a_checks_with_only_its_listed_warnings() {
    let compiled = compile_entry(Path::new("tests/corpus/rsdl-appendix-a"));
    let warning = |code: &str| (code.to_string(), Severity::Warning);
    assert_eq!(
        compiled.coded,
        [
            warning("RSDL-409"),
            warning("RSDL-409"),
            warning("RSDL-804")
        ]
    );
}

/// Severity is part of what a diagnostic promises: the reference §16 tables
/// classify each code, and a code that silently changes severity changes
/// whether a build fails. The showcase pins every code's severity.
#[test]
fn showcase_pins_every_severity() {
    use std::collections::BTreeMap;

    const EXPECTED: &[(&str, Severity)] = &[
        ("FORM-101", Severity::Error),
        ("FORM-102", Severity::Error),
        ("FORM-106", Severity::Error),
        ("FORM-107", Severity::Error),
        ("FORM-108", Severity::Error),
        ("MANI-009", Severity::Error),
        ("RIDL-100", Severity::Warning),
        ("RIDL-101", Severity::Error),
        ("RIDL-102", Severity::Error),
        ("RIDL-103", Severity::Error),
        ("RIDL-104", Severity::Error),
        ("RIDL-105", Severity::Error),
        ("RIDL-106", Severity::Error),
        ("RIDL-107", Severity::Error),
        ("RIDL-108", Severity::Warning),
        ("RIDL-109", Severity::Error),
        ("RIDL-110", Severity::Error),
        ("RIDL-112", Severity::Warning),
        ("RIDL-141", Severity::Error),
        ("RIDL-142", Severity::Error),
        ("RIDL-143", Severity::Error),
        ("RIDL-144", Severity::Error),
        ("RIDL-145", Severity::Error),
        ("RIDL-149", Severity::Error),
        ("RIDL-159", Severity::Error),
        ("RIDL-161", Severity::Error),
        ("RIDL-162", Severity::Error),
        ("RIDL-163", Severity::Error),
        ("RIDL-164", Severity::Error),
        ("RIDL-165", Severity::Error),
        ("RIDL-201", Severity::Error),
        ("RIDL-202", Severity::Error),
        ("RIDL-301", Severity::Error),
        ("RIDL-302", Severity::Error),
        ("RIDL-303", Severity::Error),
        ("RIDL-304", Severity::Warning),
        ("RIDL-305", Severity::Warning),
        ("RIDL-306", Severity::Error),
        ("RIDL-307", Severity::Warning),
        ("RIDL-308", Severity::Warning),
        ("RIDL-401", Severity::Error),
        ("RIDL-402", Severity::Error),
        ("RIDL-403", Severity::Error),
        ("RIDL-404", Severity::Warning),
        ("RIDL-405", Severity::Info),
        ("RIDL-406", Severity::Info),
        ("RIDL-409", Severity::Error),
        ("RIDL-410", Severity::Error),
        ("RIDL-413", Severity::Error),
        ("RIDL-418", Severity::Error),
        ("TYPL-005", Severity::Error),
        ("TYPL-106", Severity::Error),
        ("TYPL-115", Severity::Info),
        ("TYPL-215", Severity::Error),
        ("TYPL-216", Severity::Error),
        ("TYPL-217", Severity::Error),
        ("TYPL-218", Severity::Error),
        ("TYPL-219", Severity::Error),
        ("TYPL-220", Severity::Error),
        ("TYPL-225", Severity::Error),
        ("TYPL-301", Severity::Error),
        ("TYPL-303", Severity::Error),
        ("TYPL-304", Severity::Error),
    ];

    let compiled = compile_entry(Path::new("tests/corpus/ridl-diag-showcase"));
    let mut seen: BTreeMap<&str, Severity> = BTreeMap::new();
    for (code, severity) in &compiled.coded {
        if let Some(previous) = seen.insert(code.as_str(), *severity) {
            assert_eq!(
                previous, *severity,
                "{code} was emitted at two different severities in one compile",
            );
        }
    }

    let expected: BTreeMap<&str, Severity> = EXPECTED.iter().copied().collect();
    assert_eq!(
        seen.keys().collect::<Vec<_>>(),
        expected.keys().collect::<Vec<_>>(),
        "the severity table and the showcase list different codes",
    );
    for (code, severity) in &expected {
        assert_eq!(
            seen.get(code),
            Some(severity),
            "{code} changed severity: the reference §16 tables classify it as {severity:?}",
        );
    }
}

/// The generated Rust for the clean `veh-common` entry compiles end to end
/// through the whole pipeline, composed with the standard package's own
/// generated Rust — the same artifact `ridlc build` writes beside it (issue
/// #190) — under the module path the cross-package references resolve to
/// (`ridl::std::…`).
///
/// The assertion is on the rustc **exit status**, not on empty stderr: the
/// generated code may carry non-fatal lints, which are warnings, not errors.
/// `dead_code` is denied by name, because the items of an `internal`
/// declaration carry an allowance for it (driftsys/ridl#819).
#[test]
fn veh_common_generated_rust_compiles_with_rustc() {
    let source = composed_source(Path::new("tests/corpus/veh-common"));
    // The codec, which the source holds only because it is generated with the
    // FlatBuffers encoding; types-only output fails here.
    assert!(
        source.contains(
            "impl ::ridl_rt::payload::Payload<::ridl_rt::encoding::FlatBuffers> for Speed {"
        ),
        "the composed source must carry the FlatBuffers codec, or this proof checks types only",
    );

    // A unique temp directory (removed at the end), mirroring the golden CLI
    // test rather than adding a `tempfile` dev-dependency.
    let dir = std::env::temp_dir().join(format!(
        "ridlc_corpus_rustc_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system clock reads a time after the unix epoch")
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).expect("the temp dir is created");
    let source_path = dir.join("veh_common.rs");
    let meta_path = dir.join("veh_common.rmeta");
    std::fs::write(&source_path, &source).expect("the generated source is written");
    let rlib = support::ridl_rt_rlib(&dir);

    let status = std::process::Command::new("rustc")
        .args([
            "--edition",
            "2024",
            "--crate-type",
            "lib",
            "--emit",
            "metadata",
            // driftsys/ridl#506: an enum variant is the `pascal_case` of its
            // typl name. `veh-common` holds multi-word enum values
            // (`CHECK_ENGINE`), so the deny fails the proof if a generated
            // variant keeps a typl SCREAMING_SNAKE spelling with an
            // underscore. It does not by itself check the full `pascal_case`
            // spelling, which the backend's unit tests pin.
            "-D",
            "non_camel_case_types",
            // The regression guard for issue #819: the items of an `internal`
            // declaration are `pub(crate)`, nothing in this crate uses most of
            // them, and each carries an allowance.
            "-D",
            "dead_code",
        ])
        .arg("-o")
        .arg(&meta_path)
        .arg("--extern")
        .arg(format!("ridl_rt={}", rlib.display()))
        .arg(&source_path)
        .status()
        .expect("rustc must be installed and runnable for this test to be meaningful");

    let succeeded = status.success();
    std::fs::remove_dir_all(&dir).ok();
    assert!(
        succeeded,
        "the pipeline's generated Rust for veh-common must compile, source:\n{source}"
    );
}

/// The Rust the pipeline emits for `ir` when the package's `encodings` names
/// `flatbuffers`: the domain types, the FlatBuffers codec over them, and the
/// interaction-face descriptors and face. The corpus snapshots go through this
/// rather than `generate`, which emits the domain types only, so that the codec
/// and the face stay covered over the corpus; the composed rustc proofs below go
/// through [`generate_rust_beside`]. The `others` list is empty, so a type that
/// reaches another package gets no codec; the snapshots carry a
/// `__RIDL_FB_NO_CODEC_*` note for each such type.
fn generate_rust(
    ir: &ridl_ir::v2::Package,
) -> Result<ridl_backend_rust::Generated, ridl_backend_rust::GenerateError> {
    generate_rust_beside(ir, &[])
}

/// [`generate_rust`] with the other packages of the entry given, as `ridl
/// build` gives them, so that a type which reaches another package gets its
/// codec. The composed proofs need it for a face whose payload is such a type.
fn generate_rust_beside(
    ir: &ridl_ir::v2::Package,
    others: &[&ridl_ir::v2::Package],
) -> Result<ridl_backend_rust::Generated, ridl_backend_rust::GenerateError> {
    ridl_backend_rust::generate_pipeline(
        ir,
        &[ridl_backend_rust::WireEncoding::FlatBuffers],
        false,
        others,
    )
}

/// The generated Rust of every package in the entry rooted at `entry`, as
/// `(package-name, rust-source)` pairs, in workspace order, with the standard
/// package's own generated Rust first. The standard package is not a workspace
/// member, so it is generated separately and prepended — the same artifact
/// `run_build` writes beside a workspace's own packages when one of them
/// references it (issue #190).
fn generated_packages(entry: &Path) -> Vec<(String, String)> {
    let mut db = RidlDatabase::default();
    let std = std_package(&mut db);
    let workspace = load_workspace(&mut db, entry, ridlc::running_release())
        .expect("a corpus entry loads")
        .workspace;
    let packages: Vec<Package> = workspace.packages(&db).clone();

    let std_checked = check_package(&db, workspace, std, std);
    let checked: Vec<_> = packages
        .iter()
        .map(|pkg| {
            (
                pkg.name(&db).clone(),
                check_package(&db, workspace, *pkg, std),
            )
        })
        .collect();
    // Each package is generated beside every other one, the standard package
    // included, the way `ridl build` generates it.
    let beside = |skip: Option<usize>| -> Vec<&ridl_ir::v2::Package> {
        std::iter::once(&std_checked.ir)
            .chain(
                checked
                    .iter()
                    .enumerate()
                    .filter(|(index, _)| Some(*index) != skip)
                    .map(|(_, (_, package))| &package.ir),
            )
            .collect()
    };
    let std_generated = generate_rust_beside(&std_checked.ir, &beside(None)[1..])
        .expect("the standard package generates Rust");
    let mut generated = vec![("ridl.std".to_string(), std_generated.rust_source)];

    generated.extend(checked.iter().enumerate().map(|(index, (name, package))| {
        let pkg_generated = generate_rust_beside(&package.ir, &beside(Some(index)))
            .expect("a clean entry's IR generates Rust");
        (name.clone(), pkg_generated.rust_source)
    }));
    generated
}

/// A tree of Rust modules keyed by dotted package name, so several generated
/// packages compose as nested modules that share their common name prefixes
/// (`veh.common` and `veh.cluster` both nest under one `mod veh`).
#[derive(Default)]
struct ModuleTree {
    children: std::collections::BTreeMap<String, ModuleTree>,
    body: Option<String>,
}

impl ModuleTree {
    fn insert(&mut self, segments: &[&str], body: String) {
        match segments.split_first() {
            None => self.body = Some(body),
            Some((head, rest)) => self
                .children
                .entry((*head).to_string())
                .or_default()
                .insert(rest, body),
        }
    }

    fn render(&self, out: &mut String) {
        if let Some(body) = &self.body {
            out.push_str(body);
            out.push('\n');
        }
        for (name, child) in &self.children {
            out.push_str(&format!("pub mod {name} {{\n"));
            child.render(out);
            out.push_str("}\n");
        }
    }
}

/// The two-member workspace's generated Rust composes: nesting each package
/// under its dotted module path (`crate::veh::common`, `crate::veh::cluster`)
/// and compiling the whole together with `rustc` succeeds. This proves the
/// cross-package references are crate-anchored (`crate::veh::common::Speed`), so
/// a consumer can drop the generated packages in as sibling modules without
/// hand-injecting `use` items (I4).
#[test]
fn workspace_two_members_composed_compiles_with_rustc() {
    let packages = generated_packages(Path::new("tests/corpus/workspace-two-members"));
    let mut tree = ModuleTree::default();
    for (name, body) in &packages {
        let segments: Vec<&str> = name.split('.').collect();
        tree.insert(&segments, body.clone());
    }
    let mut source = String::new();
    tree.render(&mut source);
    // The codec, which the source holds only because it is generated with the
    // FlatBuffers encoding; types-only output fails here.
    assert!(
        source.contains(
            "impl ::ridl_rt::payload::Payload<::ridl_rt::encoding::FlatBuffers> for Speed {"
        ),
        "the composed source must carry the FlatBuffers codec, or this proof checks types only",
    );

    let dir = std::env::temp_dir().join(format!(
        "ridlc_corpus_composed_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system clock reads a time after the unix epoch")
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).expect("the temp dir is created");
    let source_path = dir.join("composed.rs");
    let meta_path = dir.join("composed.rmeta");
    std::fs::write(&source_path, &source).expect("the composed source is written");
    let rlib = support::ridl_rt_rlib(&dir);

    let status = std::process::Command::new("rustc")
        .args([
            "--edition",
            "2024",
            "--crate-type",
            "lib",
            "--emit",
            "metadata",
            // driftsys/ridl#506: an enum variant is the `pascal_case` of its
            // typl name, and this deny keeps it there. It is inert on this
            // fixture, which declares no enum
            // (`crates/ridlc/tests/corpus/workspace-two-members/`); it keeps
            // this a proof if one is added.
            "-D",
            "non_camel_case_types",
        ])
        .arg("-o")
        .arg(&meta_path)
        .arg("--extern")
        .arg(format!("ridl_rt={}", rlib.display()))
        .arg(&source_path)
        .status()
        .expect("rustc must be installed and runnable for this test to be meaningful");

    let succeeded = status.success();
    std::fs::remove_dir_all(&dir).ok();
    assert!(
        succeeded,
        "the composed workspace-two-members Rust must compile, source:\n{source}"
    );
}

/// Runs `rustc` over `source` as a library, returning whether it exited zero.
/// The assertion is on the **exit status**, not on empty stderr: the generated
/// code may carry non-fatal lints, which are warnings, not errors. Five lints
/// are denied by name, so that they do fail the run: `private-interfaces` and
/// `private-bounds` (issue #161), `non_snake_case` (issue #243),
/// `non_camel_case_types` (issue #506) and `dead_code` (issue #819).
fn rustc_accepts(label: &str, source: &str) -> bool {
    let dir = std::env::temp_dir().join(format!(
        "ridlc_corpus_{label}_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system clock reads a time after the unix epoch")
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).expect("the temp dir is created");
    let source_path = dir.join(format!("{label}.rs"));
    let meta_path = dir.join(format!("{label}.rmeta"));
    std::fs::write(&source_path, source).expect("the generated source is written");
    let rlib = support::ridl_rt_rlib(&dir);

    let status = std::process::Command::new("rustc")
        .args([
            "--edition",
            "2024",
            "--crate-type",
            "lib",
            "--emit",
            "metadata",
            // The first of the five lints denied by name (issue #161). A
            // generated `pub` item
            // over a `pub(crate)` type is warn-by-default on current rustc, so
            // a plain exit-status check accepts it — which is why the corpus's
            // own compile proof did not notice a public interface carrying an
            // `internal` payload. A blanket `-D warnings` is not used
            // here: the lints are denied one by one, so that a failure names
            // the property it breaks.
            "-D",
            "private-interfaces",
            "-D",
            "private-bounds",
            // The regression guard for issue #243. A struct field name
            // reached generated Rust verbatim, so a multi-word typl field
            // drew `non_snake_case` at every consumer, and a plain
            // exit-status check accepts a warning. The field name now goes
            // through `ridl_ir::name::snake_case`, and denying the lint by
            // name is what keeps it there. The same holds for an enum
            // variant and `non_camel_case_types` (driftsys/ridl#506): the
            // variant goes through `ridl_ir::name::pascal_case`.
            // `veh-cluster` holds multi-word enum values (`CHECK_ENGINE`), so
            // the deny fails the proof if a generated variant keeps a typl
            // SCREAMING_SNAKE spelling with an underscore. It does not by
            // itself check the full `pascal_case` spelling, which the
            // backend's unit tests pin.
            "-D",
            "non_snake_case",
            "-D",
            "non_camel_case_types",
            // The regression guard for issue #819: the items of an `internal`
            // declaration are `pub(crate)`, nothing in this crate uses most of
            // them, and each carries an allowance.
            "-D",
            "dead_code",
        ])
        .arg("-o")
        .arg(&meta_path)
        .arg("--extern")
        .arg(format!("ridl_rt={}", rlib.display()))
        .arg(&source_path)
        .status()
        .expect("rustc must be installed and runnable for this test to be meaningful");

    let succeeded = status.success();
    std::fs::remove_dir_all(&dir).ok();
    succeeded
}

/// The generated packages of `entry`, including the standard package's own
/// generated Rust, nested under their dotted module paths as one compilable
/// crate root.
fn composed_source(entry: &Path) -> String {
    let mut tree = ModuleTree::default();
    for (name, body) in &generated_packages(entry) {
        let segments: Vec<&str> = name.split('.').collect();
        tree.insert(&segments, body.clone());
    }
    let mut composed = String::new();
    tree.render(&mut composed);
    composed
}

/// The generated Rust for `veh-cluster` compiles.
///
/// `veh-cluster` is the entry that exercises the interaction layer. Its source
/// is composed through [`generate_rust_beside`], so rustc checks the domain
/// types, the FlatBuffers codec over them, and the descriptors and face of each
/// interface the face can carry (`FaultLog`, `WheelHistory`, `WheelSummary`).
/// A text snapshot records
/// what was emitted; this proof checks that it is valid Rust.
///
/// It also carries a **tuple under an `internal` declaration**, in both layers
/// (`internal-shape.ridl`). That is the shape issue #167 was about: the entry
/// deliberately held no such tuple while the defect was open, so the
/// `-D private-interfaces` deny in [`rustc_accepts`] had nothing to bite on.
/// The `RawWheelSpanSpan` marker below keeps the tuple's struct in the source
/// this proof compiles.
#[test]
fn veh_cluster_generated_rust_compiles_with_rustc() {
    let source = composed_source(Path::new("tests/corpus/veh-cluster"));
    // Anti-vacuity: rustc accepts an empty crate, so the proof is only worth
    // something if the corpus's vocabulary is actually in the source it sees —
    // a named scalar, a constant, an enum, and a cross-package reference.
    for marker in [
        "pub struct Speed(::core::primitive::f64);",
        "pub const MAX_SPEED: Speed",
        "pub enum GearPosition",
        "crate::veh::common::",
        // The tuple under an `internal` declaration (issue #167).
        "pub(crate) struct RawWheelSpanSpan {",
        // The codec and the face, which the composed source holds only
        // because it is generated with the FlatBuffers encoding.
        "impl ::ridl_rt::payload::Payload<::ridl_rt::encoding::FlatBuffers> for Speed {",
        "impl ::ridl_rt::contract::Interface for WheelHistory {",
    ] {
        assert!(
            source.contains(marker),
            "the composed source must contain `{marker}`, or this proof compiles nothing",
        );
    }
    let succeeded = rustc_accepts("veh_cluster", &source);
    assert!(
        succeeded,
        "the interaction layer's generated Rust for veh-cluster must compile, source:\n{source}"
    );
}

// ==========================================================================
// The emit decision.
//
// The compile proofs above generate the standard package in-process and prepend
// it, so what they establish is that its *content* is sufficient to compile the
// rest. None of them calls `run_build`, so none of them observes whether `ridlc
// build` decides to write it. That decision is `referenced_packages` (issue
// #190), and the test below is its guard.
// ==========================================================================

/// A line of `source` names a `crate::ridl::std::` path.
///
/// The Rust backend renders a token stream, so the spacing inside a path is not
/// part of its contract — today it emits `crate::ridl::std::Timestamp`, and a
/// change of renderer could emit `crate :: ridl :: std :: Timestamp` without
/// changing anything this test is about. Whitespace is therefore dropped before
/// the match, one line at a time: dropping it across the whole file would let
/// the end of one line and the start of the next join into a match that is in
/// neither.
fn names_the_standard_package(source: &str) -> bool {
    source.lines().any(|line| {
        let dense: String = line.chars().filter(|ch| !ch.is_whitespace()).collect();
        dense.contains("crate::ridl::std::")
    })
}

/// Every corpus entry that compiles satisfies the biconditional: `ridlc build`
/// writes `ridl.std.rs` **exactly when** the entry's own generated Rust names a
/// `crate::ridl::std::` path.
///
/// Driven through the real [`ridlc::run_build`] into a temp directory rather
/// than through this file's helpers, because the emit decision is what is under
/// test and the helpers generate the standard package unconditionally.
///
/// Both directions are asserted from one equality, so the test fails on a
/// detection rule that under-reports — generated code that references a module
/// no artifact supplies, which is the defect issue #190 reported — and on one
/// that over-reports, which writes a file into `--out-dir` that the workspace
/// never asked for. The two counts at the end are what keep that meaningful: a
/// corpus whose entries all fell on the same side would pass with detection
/// hard-wired to that side.
#[test]
fn build_writes_the_standard_package_exactly_when_the_generated_rust_names_it() {
    let mut entries: Vec<PathBuf> = std::fs::read_dir("tests/corpus")
        .expect("the corpus directory is readable")
        .map(|entry| entry.expect("a readable corpus entry").path())
        .filter(|path| path.join("ridl.toml").is_file())
        .collect();
    entries.sort();
    assert!(
        !entries.is_empty(),
        "the corpus glob found no entry — this proof would check nothing",
    );

    let mut referencing: Vec<String> = Vec::new();
    let mut not_referencing: Vec<String> = Vec::new();

    for entry in &entries {
        let name = entry
            .file_name()
            .expect("a corpus entry has a directory name")
            .to_string_lossy()
            .into_owned();
        let out = std::env::temp_dir().join(format!(
            "ridlc_corpus_std_emit_{name}_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("system clock reads a time after the unix epoch")
                .as_nanos()
        ));

        let run = ridlc::run_build(entry, &out, &[ridlc::Emit::Rust], ridl_core::Frozen::No)
            .expect("a corpus entry loads");
        if run.has_error() {
            // A diagnostic showcase. `build` writes no artifact at all for an
            // error-bearing workspace, so there is no emit decision to observe.
            std::fs::remove_dir_all(&out).ok();
            continue;
        }

        let standard = out.join("ridl.std.rs");
        let mut names_std = false;
        let mut artifacts: Vec<String> = Vec::new();
        for artifact in std::fs::read_dir(&out).expect("a clean build created the out dir") {
            let path = artifact.expect("a readable artifact").path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
                continue;
            }
            artifacts.push(
                path.file_name()
                    .expect("a file has a name")
                    .to_string_lossy()
                    .into_owned(),
            );
            // Defensive, not corrective: a same-package reference renders as a
            // bare name, not a `crate::ridl::std::`-anchored path, so the
            // standard artifact does not name itself today and this guard
            // changes nothing it emits. It stays in place so the left side
            // keeps meaning "a package OTHER than the standard one names it",
            // which remains true even if same-package rendering changes later.
            if path == standard {
                continue;
            }
            let source = std::fs::read_to_string(&path).expect("an artifact is readable");
            names_std |= names_the_standard_package(&source);
        }
        let emitted = standard.is_file();
        std::fs::remove_dir_all(&out).ok();

        artifacts.sort();
        assert_eq!(
            names_std, emitted,
            "`{name}`: the generated Rust names `crate::ridl::std::` = {names_std}, but \
             `ridl.std.rs` was written = {emitted}. `ridlc build` must write the standard \
             artifact exactly when the code it emits references it (issue #190). \
             Artifacts: {artifacts:?}",
        );

        if names_std {
            referencing.push(name);
        } else {
            not_referencing.push(name);
        }
    }

    // Anti-vacuity, in both directions: the equality above discriminates only
    // where the corpus supplies an entry on each side.
    assert!(
        !referencing.is_empty(),
        "no compilable corpus entry references the standard package, so this proof \
         cannot catch under-reporting. Entries checked: {not_referencing:?}",
    );
    assert!(
        !not_referencing.is_empty(),
        "every compilable corpus entry references the standard package, so this proof \
         cannot catch over-reporting. Entries checked: {referencing:?}",
    );
}

// ==========================================================================
// The TypeScript half of the compile proof.
//
// The IR must stay neutral between backends, demonstrated by two of them, so a
// corpus that compiles one backend's output and only text-compares the other
// is weakest exactly where that requirement rests. These proofs close that gap.
// ==========================================================================

/// The checked IR of the package named `package` in the entry rooted at
/// `entry`. The snapshots render the same data as JSON; these tests read the
/// typed form so an assertion names a field rather than a substring.
fn checked_ir(entry: &Path, package: &str) -> ridl_ir::v2::Package {
    let mut db = RidlDatabase::default();
    let std = std_package(&mut db);
    let workspace = load_workspace(&mut db, entry, ridlc::running_release())
        .expect("a corpus entry loads")
        .workspace;
    let packages: Vec<Package> = workspace.packages(&db).clone();
    let pkg = packages
        .iter()
        .find(|pkg| pkg.name(&db) == package)
        .unwrap_or_else(|| panic!("the entry has a package named {package}"));
    check_package(&db, workspace, *pkg, std).ir
}

/// The generated TypeScript of every package in the entry rooted at `entry`, as
/// `(package-name, typescript-source)` pairs, in workspace order, with the
/// standard package's own generated TypeScript first — the TypeScript
/// counterpart of [`generated_packages`]. One file per package, because the
/// emitted cross-package imports are module specifiers
/// (`import * as fleet_contracts from './fleet.contracts.js'`) that only resolve
/// against a file of that name.
fn generated_typescript_packages(entry: &Path) -> Vec<(String, String)> {
    let mut db = RidlDatabase::default();
    let std = std_package(&mut db);
    let workspace = load_workspace(&mut db, entry, ridlc::running_release())
        .expect("a corpus entry loads")
        .workspace;
    let packages: Vec<Package> = workspace.packages(&db).clone();

    let std_checked = check_package(&db, workspace, std, std);
    let std_generated = ridl_backend_ts::generate(&std_checked.ir)
        .expect("the standard package generates TypeScript");
    let mut generated = vec![("ridl.std".to_string(), std_generated.source)];

    generated.extend(packages.iter().map(|pkg| {
        let name = pkg.name(&db).clone();
        let checked = check_package(&db, workspace, *pkg, std);
        let pkg_generated = ridl_backend_ts::generate(&checked.ir)
            .expect("a clean entry's IR generates TypeScript");
        (name, pkg_generated.source)
    }));
    generated
}

/// Finds a runnable tsc: the `tsc` binary on PATH first, then
/// `npx --no-install tsc` (network-free). Returns the program and its leading
/// arguments, or `None` when neither responds to `--version`.
///
/// Mirrors `discover_tsc` in `crates/ridl-backend-ts/src/tests.rs` exactly — that
/// helper is `pub(crate)` inside a `#[cfg(test)]` module and so is not
/// reachable from an integration test in another crate. Deliberately the same
/// mechanism rather than a second one: skip-if-absent is the established
/// convention for the TypeScript proofs in this workspace, which is why Node is
/// not a hard dependency of `cargo test`.
fn discover_tsc() -> Option<(String, Vec<String>)> {
    let candidates: [(&str, &[&str]); 2] = [("tsc", &[]), ("npx", &["--no-install", "tsc"])];
    for (program, prefix) in candidates {
        let probe = std::process::Command::new(program)
            .args(prefix)
            .arg("--version")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
        if matches!(probe, Ok(status) if status.success()) {
            return Some((
                program.to_string(),
                prefix.iter().map(|s| s.to_string()).collect(),
            ));
        }
    }
    None
}

/// Type-checks the generated TypeScript of `entry` under `tsc --strict`.
///
/// Two properties, in this order, and the order matters:
///
/// 1. **`markers` are present in the generated source.** This runs whether or
///    not tsc is discoverable, so the test still asserts something on a machine
///    with no Node — an empty or truncated emission fails here rather than
///    type-checking vacuously.
/// 2. **tsc accepts it**, when tsc is discoverable. When it is not, the test
///    prints a skip notice naming the entry and the reason, and returns. A
///    silent skip is indistinguishable from a pass, which is the failure family
///    this corpus exists to catch; run `cargo test -- --nocapture` to see the
///    notice.
fn type_check_entry(label: &str, entry: &Path, markers: &[&str]) {
    let packages = generated_typescript_packages(entry);
    let all: String = packages
        .iter()
        .map(|(_, source)| source.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    for marker in markers {
        assert!(
            all.contains(marker),
            "the generated TypeScript for {label} must contain `{marker}`, \
             or this proof type-checks nothing",
        );
    }

    let Some(tsc) = discover_tsc() else {
        println!(
            "SKIPPED tsc --strict for corpus entry `{label}`: no tsc binary discoverable \
             (`tsc` on PATH or `npx --no-install tsc`). The generated-source markers were \
             still checked; the TypeScript snapshot remains the gate."
        );
        return;
    };

    let dir = std::env::temp_dir().join(format!(
        "ridlc_corpus_tsc_{label}_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system clock reads a time after the unix epoch")
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).expect("the temp dir is created");

    // A generated module imports its constraint error from the runtime package,
    // so the check resolves those names to the runtime's own sources.
    let runtime_dir = dir.join("node_modules/@driftsys/ridl-runtime");
    std::fs::create_dir_all(&runtime_dir).expect("the runtime stand-in directory is created");
    std::fs::write(
        runtime_dir.join("errors.ts"),
        include_str!("../../../packages/ridl-runtime/src/errors.ts"),
    )
    .expect("the runtime errors source is written");
    std::fs::write(
        runtime_dir.join("step.ts"),
        include_str!("../../../packages/ridl-runtime/src/step.ts"),
    )
    .expect("the runtime step source is written");
    std::fs::write(
        runtime_dir.join("length.ts"),
        include_str!("../../../packages/ridl-runtime/src/length.ts"),
    )
    .expect("the runtime length source is written");
    std::fs::write(
        runtime_dir.join("well_formed.ts"),
        // The runtime imports its sibling with a `.ts` suffix, which tsc refuses
        // without an option the stand-in does not set.
        include_str!("../../../packages/ridl-runtime/src/well_formed.ts")
            .replace("./errors.ts", "./errors.js"),
    )
    .expect("the runtime well-formed source is written");
    std::fs::write(
        runtime_dir.join("runtime.ts"),
        "export * from './errors.js';\nexport * from './length.js';\nexport * from './step.js';\nexport * from './well_formed.js';\n",
    )
    .expect("the runtime entry point is written");
    std::fs::write(
        runtime_dir.join("package.json"),
        "{\"name\":\"@driftsys/ridl-runtime\",\"version\":\"0.0.0\",\"type\":\"module\",\"types\":\"runtime.ts\"}",
    )
    .expect("the runtime stand-in manifest is written");

    let mut module_paths = Vec::new();
    for (name, source) in &packages {
        let path = dir.join(format!("{name}.ts"));
        std::fs::write(&path, source).expect("the generated module is written");
        module_paths.push(path);
    }

    let status = std::process::Command::new(&tsc.0)
        .args(&tsc.1)
        .args([
            "--noEmit",
            "--strict",
            "--target",
            "es2020",
            "--lib",
            "es2022,dom",
            "--module",
            "commonjs",
        ])
        .args(&module_paths)
        .status()
        .expect("the discovered tsc must be runnable");

    let succeeded = status.success();

    // A second run treats the modules as ESM under node16 resolution, which
    // rejects a relative import without a `.js` suffix (TS2835). The commonjs
    // run above accepts a bare specifier, so it cannot catch a missing suffix.
    std::fs::write(dir.join("package.json"), "{\"type\":\"module\"}")
        .expect("the package manifest is written");
    let esm_status = std::process::Command::new(&tsc.0)
        .args(&tsc.1)
        .args([
            "--noEmit",
            "--strict",
            "--target",
            "es2020",
            "--lib",
            "es2022,dom",
            "--module",
            "node16",
            "--moduleResolution",
            "node16",
        ])
        .args(&module_paths)
        .status()
        .expect("the discovered tsc must be runnable");
    let esm_succeeded = esm_status.success();
    std::fs::remove_dir_all(&dir).ok();
    assert!(
        succeeded,
        "the generated TypeScript for {label} must type-check under `tsc --strict`, source:\n{all}"
    );
    assert!(
        esm_succeeded,
        "the generated TypeScript for {label} must type-check as ESM under node16 resolution, \
         source:\n{all}"
    );
}

/// The generated TypeScript for `veh-cluster` type-checks under `tsc --strict`
/// — the counterpart of [`veh_cluster_generated_rust_compiles_with_rustc`], so
/// the entry that exercises the whole interaction surface is held to
/// compilation by both backends rather than to compilation by one and text
/// comparison by the other.
#[test]
fn veh_cluster_generated_typescript_type_checks() {
    type_check_entry(
        "veh-cluster",
        Path::new("tests/corpus/veh-cluster"),
        &[
            "export type Speed = number & { readonly __ridl: 'veh.common.Speed' }",
            "export const MAX_SPEED",
            // The array-of-tuple init (issue #177). Without this marker the
            // proof goes quiet if `RawWheelSpan.bursts` is ever dropped from
            // the corpus: the remaining source still type-checks, so only the
            // snapshot would move, and `cargo insta accept` would take it.
            "bursts: Array.from({ length: 2 }, () => ({",
        ],
    );
}

// ==========================================================================
// Message-level and IR-level pins.
//
// The snapshots record everything below, but a snapshot is reviewed by a human
// and set equality over diagnostic codes is reviewed by a machine that cannot
// tell two FORM-102s apart. These tests name the property each construct is in
// the corpus for, so a regression reports which guarantee broke rather than
// which bytes changed.
// ==========================================================================

/// The interaction boundary narrows the typl type surface: optional in any
/// interaction position, a map in any position, and a collection in return
/// position are all rejected. Function signatures and a registry
/// built on the interaction layer would inherit that rule, and it had no corpus
/// instance before `narrowing.ridl`.
///
/// Asserted on the messages, not the codes. These paths report FORM-101 and
/// FORM-102, both of which the showcase raises from several other places, so
/// the set-equality guard cannot see one of them starting to accept — which is
/// precisely the silent-acceptance direction.
#[test]
fn showcase_pins_the_interaction_boundary_narrowings() {
    let rendered = compile_entry(Path::new("tests/corpus/ridl-diag-showcase")).diagnostics;

    for (construct, expected) in [
        (
            "optional signal payload",
            "error[FORM-102]: signal payload must be a named type",
        ),
        (
            "optional event payload",
            "error[FORM-102]: event payload must be a named type",
        ),
        (
            "optional command parameter",
            "error[FORM-102]: command parameter must be a named type or a stream",
        ),
        (
            "optional fixed payload",
            "error[FORM-102]: fixed payload must be a named type or an array",
        ),
        // The map parameter shares the command-parameter message; the count
        // assertion below is what distinguishes the two occurrences.
        (
            "map command parameter",
            "error[FORM-102]: command parameter must be a named type or a stream",
        ),
        (
            "collection return type",
            "error[FORM-101]: a return type must be a named type, a named-field tuple \
             `(a: A, b: B)`, a stream `<T>`, or a fallible `T | E` (ridl reference §7.1)",
        ),
    ] {
        assert!(
            rendered.contains(expected),
            "the interaction boundary must still reject a {construct}: `{expected}` is gone from \
             the showcase diagnostics",
        );
    }

    // Two command parameters are rejected — the optional one and the map one.
    // Without this the optional case could start being accepted and the map
    // case would keep the message alive.
    assert_eq!(
        rendered
            .matches("error[FORM-102]: command parameter must be a named type or a stream")
            .count(),
        2,
        "both the optional and the map command parameter must be rejected",
    );

    // The rejected return type is *one* diagnostic. It used to be three: the
    // parser left `[Level; 0..8]` for the annotation parser, which read it as
    // this member's attribute block and produced a FORM-102 plus a FORM-106
    // naming the array's element type as an unknown attribute key — the last of
    // them rendered after unrelated files, because attribute checks run in a
    // different pass from parse errors. `Level` is the array element in
    // `narrowing_returns.ridl` and an attribute key nowhere in the showcase, so
    // the absence of that key is exactly the absence of the cascade.
    assert!(
        !rendered.contains("unknown attribute key `Level`"),
        "a rejected return type must not be re-read as an attribute block:\n{rendered}",
    );
    assert_eq!(
        rendered.matches("narrowing_returns.ridl").count(),
        1,
        "the rejected return type draws exactly one diagnostic:\n{rendered}",
    );
}

/// A `reserved` tombstone holds its ordinal for ever, in both the named-form
/// (`reserved legacyWheelPhase`) and the nameless form (`reserved 4`), and in
/// both interaction stores — a named `interface` and a service's inline shape,
/// which lower through separate loops.
///
/// The load-bearing consumer is `crates/ridl-diff/src/classify.rs::slots`, which
/// folds tombstones into the ordinal sequence so a freed slot never looks free.
/// Without that, a new interaction reusing a retired wire identity classifies
/// as a clean append — the identity-reuse guarantee a registry gate rests on.
/// The assertion here is on the *gap*: the interaction after two tombstones
/// must carry ordinal 5, not ordinal 3.
#[test]
fn tombstones_hold_their_ordinals_in_both_interaction_stores() {
    use ridl_ir::v2::decl::Kind;

    let ir = checked_ir(Path::new("tests/corpus/veh-cluster"), "veh.cluster");

    // `Package::shapes` keys a named interface on its own name and an inline
    // shape on the owning service's global name, so one lookup finds both.
    let named = ir
        .shapes()
        .find(|shape| shape.name == "WheelHistory")
        .expect("the tombstone interface is in the corpus")
        .interface;
    let inline = ir
        .shapes()
        .find(|shape| shape.name == "veh.cluster.Wheels")
        .expect("the tombstone inline shape is in the corpus")
        .interface;

    for (store, interface) in [("interface", named), ("inline shape", inline)] {
        let reserved: Vec<(u32, Option<String>, Option<i64>)> = interface
            .interactions
            .iter()
            .filter_map(|decl| match &decl.kind {
                Some(Kind::ReservedSlot(slot)) => {
                    Some((decl.ordinal, slot.name.clone(), slot.value))
                }
                _ => None,
            })
            .collect();
        assert_eq!(
            reserved.len(),
            2,
            "{store}: both tombstone forms must survive lowering, got {reserved:?}",
        );
        assert!(
            reserved.iter().any(|(_, name, _)| name.is_some()),
            "{store}: the named form must keep its retired name, got {reserved:?}",
        );
        assert!(
            reserved
                .iter()
                .any(|(ordinal, name, value)| name.is_none() && value == &Some(i64::from(*ordinal))),
            "{store}: the nameless form must keep the ordinal it protects, got {reserved:?}",
        );
    }

    // The gap, stated directly: two tombstones sit at ordinals 2 and 4, so the
    // last live interaction is 5. If a tombstone ever stopped consuming a slot
    // this would read 3 and a retired wire identity would be reissuable.
    let last = named
        .interactions
        .last()
        .expect("WheelHistory has interactions");
    assert_eq!(
        (last.name.as_str(), last.ordinal),
        ("wheelSlipRate", 5),
        "a tombstone must consume an ordinal slot",
    );
}

/// The guaranteed expression subset (ridl §13) is exercised end to end.
/// Comparison, boolean connectives, enum access, tuple-field access and
/// duration comparison were already in the corpus; conjunction, arithmetic and
/// a reference to a declared `const` were not. A change that restructures
/// `Contract.source` from canonical text into an expression tree has this
/// corpus as its regression set, so a form with no instance here is a form that
/// restructure would land without ever having been exercised.
#[test]
fn contract_clauses_cover_the_guaranteed_expression_subset() {
    let ir = checked_ir(Path::new("tests/corpus/veh-cluster"), "veh.cluster");
    let sources: Vec<String> = ir
        .shapes()
        .flat_map(|shape| shape.interface.interactions.iter())
        .flat_map(|decl| match &decl.kind {
            Some(ridl_ir::v2::decl::Kind::CommandDef(command)) => command.contracts.clone(),
            Some(ridl_ir::v2::decl::Kind::QueryDef(query)) => query.contracts.clone(),
            _ => Vec::new(),
        })
        .map(|contract| contract.source)
        .collect();

    for (form, needle) in [
        ("boolean conjunction", "level >= 0 && level <= 7"),
        ("boolean disjunction", "||"),
        ("arithmetic over a parameter", "level + 1 <= 7"),
        ("arithmetic over `result`", "result * 2 >= 0"),
        ("a reference to a declared `const`", "level <= MAX_FAN"),
        ("enum member access", "GearPosition.PARK"),
        ("tuple-field access on `result`", "result.min <= result.max"),
        ("duration comparison", "window > 0ms"),
    ] {
        assert!(
            sources.iter().any(|source| source.contains(needle)),
            "the corpus must exercise {form}: no contract clause contains `{needle}`",
        );
    }
}

/// **Issue #170.** A constant whose value is another constant reaches both
/// backends as a **value**, never as the referenced name.
///
/// The compile proofs above are not enough on their own, and the two halves
/// asserted here say why:
///
/// - `FAN_LIMIT`, a two-hop chain at a named integer backing, used to emit
///   `FanLevel(MAX_FAN)` in Rust — `error[E0308]`, caught by compilation.
/// - `FAN_LABEL`, the same shape at a string backing, used to emit
///   `"FAN_TAG"` — the *reference's own name* as the string value. That
///   compiles. A compile proof, a `tsc --strict` run and a snapshot review all
///   pass on it, which is why the value is asserted directly.
///
/// Both backends are checked from one lowering, which is the point of fixing it
/// there: `ConstDef.value` carries no discriminator between a value and a
/// reference, so no backend could have told them apart, and each one failed
/// differently — Rust would not compile, TypeScript refused the package
/// outright with a message about `Number.MAX_SAFE_INTEGER`.
#[test]
fn const_chains_lower_as_values_not_names() {
    let compiled = compile_entry(Path::new("tests/corpus/veh-cluster"));

    // The IR: the value at the end of the chain, not the name of the next hop.
    let ir = checked_ir(Path::new("tests/corpus/veh-cluster"), "veh.cluster");
    let const_value = |name: &str| -> String {
        let decl = ir
            .decls
            .iter()
            .find(|decl| decl.name == name)
            .unwrap_or_else(|| panic!("the corpus declares `{name}`"));
        let Some(ridl_ir::v2::decl::Kind::ConstDef(def)) = &decl.kind else {
            panic!("`{name}` is not a constant");
        };
        def.value.clone()
    };
    assert_eq!(const_value("FAN_CEILING"), "7", "one hop");
    assert_eq!(const_value("FAN_LIMIT"), "7", "two hops");
    assert_eq!(const_value("FAN_LABEL"), "cabin-fan");

    for (backend, source, expected) in [
        (
            "Rust",
            &compiled.rust,
            "pub const FAN_LIMIT: FanLevel = FanLevel::new_unchecked(7);",
        ),
        (
            "Rust",
            &compiled.rust,
            "pub const FAN_LABEL: &::core::primitive::str = \"cabin-fan\";",
        ),
        (
            "TypeScript",
            &compiled.typescript,
            "export const FAN_LIMIT = 7;",
        ),
        (
            "TypeScript",
            &compiled.typescript,
            "export const FAN_LABEL = 'cabin-fan' as const;",
        ),
    ] {
        assert!(
            source.contains(expected),
            "the {backend} backend must emit `{expected}`",
        );
    }

    // The negatives: the referenced NAME must not be the emitted value. Each is
    // an INITIALIZER rather than a bare name, because `FAN_CEILING` and
    // `FAN_TAG` are still declared names in both outputs, and because the
    // source doc comment quoting the old wrong output rides into the generated
    // one.
    for (backend, source, leaked) in [
        (
            "Rust",
            &compiled.rust,
            "= FanLevel::new_unchecked(FAN_CEILING);",
        ),
        ("Rust", &compiled.rust, "= \"FAN_TAG\";"),
        ("TypeScript", &compiled.typescript, "= FAN_CEILING;"),
        ("TypeScript", &compiled.typescript, "= 'FAN_TAG' as const;"),
    ] {
        assert!(
            !source.contains(leaked),
            "the {backend} backend must not emit `{leaked}` — that is the \
             unresolved reference issue #170 reported",
        );
    }
}

/// **This test pins a defect, deliberately.**
///
/// typl Appendix E defines `reserved = "reserved" ( camelCase_id | int_lit )`,
/// and the parser holds that line: every other literal shape draws FORM-102.
///
/// This test pinned the opposite until the parser was fixed. Any other literal
/// used to parse as an ordinary `Literal`, and since lowering keeps only a name
/// or an integer, `reserved "oldName"`, `reserved true` and `reserved 1.5`
/// compiled with **no diagnostic at all** and lowered to
/// `Reserved { name: None, value: None }` — a slot that still held its ordinal,
/// so the identity-reuse guarantee survived, but that recorded nothing about
/// *what* was retired. That is what `ridl diff` needs in order to report a
/// dangling tombstone (TYPL-211), and in an `enum` body the retired wire value
/// was lost outright.
///
/// The corpus files themselves use only the two grammatical forms; this test
/// drives `compile` directly so the golden entries stay grammatical.
#[test]
fn reserved_rejects_ungrammatical_literals() {
    for literal in ["\"oldName\"", "true", "1.5", "-MAX"] {
        let source = format!(
            "package app\ntype L: integer [0..7]\ninterface I {{\n  signal a : L @1s\n  \
             reserved {literal}\n  signal b : L @1s\n}}\n"
        );
        let output = ridlc::compile("app.ridl", &source);

        let form_102: Vec<&str> = output
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.code.as_str() == "FORM-102")
            .map(|diagnostic| diagnostic.message.as_str())
            .collect();
        assert_eq!(
            form_102.len(),
            1,
            "`reserved {literal}` is outside the grammar and must draw exactly one FORM-102, \
             got {:?}",
            output
                .diagnostics
                .iter()
                .map(|diagnostic| diagnostic.code.as_str())
                .collect::<Vec<_>>(),
        );
        assert!(
            form_102[0].starts_with(
                "a `reserved` tombstone takes a retired member name or a retired integer value"
            ),
            "the message must say what a tombstone does take, got {:?}",
            form_102[0],
        );

        // Recovery keeps the tombstone in place: the entry still occupies its
        // ordinal and the interaction after it is still ordinal 3, so a refused
        // literal never silently renumbers the interactions that follow it.
        let ordinals: Vec<(u32, &str)> = output.package.interfaces[0]
            .interactions
            .iter()
            .map(|decl| (decl.ordinal, decl.name.as_str()))
            .collect();
        assert_eq!(
            ordinals,
            vec![(1, "a"), (2, ""), (3, "b")],
            "`reserved {literal}` must keep its slot and leave the ordinals after it alone",
        );
    }
}

/// Every tombstone spelling that is **meaningful** in its body compiles clean:
/// the name form in a struct, a union, an enum, a named `interface` and a
/// `service` inline shape, and the integer form where it carries a retired
/// identity — an enum wire value (TYPL-210) and the nameless interaction
/// spelling that records the ordinal it protects
/// (`veh-cluster/cluster/evolution.ridl`, guarded by `parity.rs`'s
/// `MUST_COVER`).
///
/// The companion of [`reserved_rejects_ungrammatical_literals`]: refusing the
/// ungrammatical literals must not narrow the production past what Appendix E
/// writes. The struct/union integer case is deliberately **not** here — see
/// [`reserved_integer_in_a_struct_or_union_is_inert`].
#[test]
fn reserved_accepts_every_meaningful_form() {
    let source = "package app\n\
         type L: integer [0..7]\n\
         struct S {\n  a : L\n  reserved legacyChecksum\n  b : L\n}\n\
         enum E {\n  A = 1\n  reserved 2\n  reserved -3\n  B = 4\n}\n\
         union U {\n  x : L\n  reserved oldArm\n  y : L\n}\n\
         interface I {\n  signal a : L @1s\n  reserved legacyTemp\n  reserved 3\n  \
         signal b : L @1s\n}\n\
         service Svc {\n  signal c : L @1s\n  reserved legacyRate\n  reserved 3\n  \
         signal d : L @1s\n}\n";
    let output = ridlc::compile("app.ridl", source);

    // TYPL-406 (`missing-docs`) is left out: the fixture has no docs.
    let codes: Vec<&str> = output
        .diagnostics
        .iter()
        .map(|diagnostic| diagnostic.code.as_str())
        .filter(|code| *code != "TYPL-406")
        .collect();
    assert!(
        codes.is_empty(),
        "the meaningful tombstone forms must compile clean, got {codes:?}",
    );
}

/// **This test pins a residual, deliberately.** It replaces the pin
/// `reserved_accepts_ungrammatical_literals_and_discards_them` carried, at the
/// one spelling that still reaches the same outcome through a *grammatical*
/// form.
///
/// `reserved <int>` in a `struct` or `union` body lowers to
/// `Reserved { name: None, value: Some(n) }` and compiles clean. Members there
/// carry no explicit value, so nothing can ever match `value`, and `name: None`
/// leaves TYPL-210 with no retired name to match — the same empty provenance
/// the ungrammatical literals produced, reached through a form Appendix E's
/// body-agnostic production admits.
///
/// It is recorded rather than repaired because refusing it needs a per-body
/// checker rule under a new TYPL-2xx code, and allocating a code is an ADR
/// decision (ADR-0008 decision 13). `test_data/parser/ok/grammar_overapprox.typl`
/// already carries the case as an over-approximation awaiting exactly that
/// rule. When the rule lands, flip the assertions to expect a diagnostic and
/// update `veh-cluster/NOTES`.
///
/// Not in scope, and asserted as legal above: the *enum* integer form retires a
/// wire value and TYPL-210 matches it, and the nameless *interaction* form
/// records the ordinal it protects by design.
#[test]
fn reserved_integer_in_a_struct_or_union_is_inert() {
    for (kind, body) in [
        ("struct", "struct S {\n  a : L\n  reserved 3\n  b : L\n}"),
        ("union", "union U {\n  x : L\n  reserved 7\n  y : L\n}"),
    ] {
        let source = format!("package app\ntype L: integer [0..7]\n{body}\n");
        let output = ridlc::compile("app.typl", &source);

        // TYPL-406 (`missing-docs`) is left out: the fixture has no docs.
        let codes: Vec<&str> = output
            .diagnostics
            .iter()
            .map(|diagnostic| diagnostic.code.as_str())
            .filter(|code| *code != "TYPL-406")
            .collect();
        assert!(
            codes.is_empty(),
            "the {kind} integer tombstone has learned to draw a diagnostic — good. \
             Flip this assertion and update `veh-cluster/NOTES`. Got: {codes:?}",
        );
    }

    // The retired identity is empty, which is the residual stated as an
    // assertion rather than only in prose.
    let source = "package app\ntype L: integer [0..7]\n\
         struct S {\n  a : L\n  reserved 3\n  b : L\n}\n";
    let output = ridlc::compile("app.typl", source);
    let structure = output
        .package
        .decls
        .iter()
        .find_map(|decl| match &decl.kind {
            Some(ridl_ir::v2::decl::Kind::StructDef(structure)) => Some(structure),
            _ => None,
        })
        .expect("the struct lowers");
    let tombstones: Vec<(u32, Option<String>, Option<i64>)> = structure
        .members
        .iter()
        .filter_map(|member| match &member.member {
            Some(ridl_ir::v2::struct_member::Member::Reserved(slot)) => {
                Some((slot.ordinal, slot.name.clone(), slot.value))
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        tombstones,
        vec![(2, None, Some(3))],
        "the struct tombstone holds its ordinal but records no retired name",
    );
}

/// The reference's rule cell for `code`, read through the table reader.
fn real_rule(rows: &BTreeMap<String, (String, String)>, code: &str) -> String {
    rows.get(code)
        .unwrap_or_else(|| panic!("{code} has a row"))
        .0
        .clone()
}

#[test]
fn a_catalogue_summary_that_lost_a_clause_is_rejected() {
    let rows = reference_diagnostic_rows("ridl-language-reference.md", "RIDL-");
    let rule = real_rule(&rows, "RIDL-408");
    assert!(
        compare_rule("RIDL-408", "interaction removed", &rule).is_some(),
        "a summary cut to `interaction removed` must not match the rule `{rule}`"
    );
}

#[test]
fn a_rsdl_summary_altered_by_one_word_is_rejected() {
    let rows = rsdl_reference_rows();
    let entry = ridl_core::diag::RSDL_CATALOG
        .iter()
        .find(|entry| entry.code.as_str() == "RSDL-306")
        .expect("RSDL-306 is in the catalogue");
    let rule = real_rule(&rows, "RSDL-306");
    assert_eq!(compare_rule("RSDL-306", entry.summary, &rule), None);
    let altered = entry.summary.replacen("duplicate", "repeated", 1);
    assert_ne!(altered, entry.summary, "the alteration changes the summary");
    assert!(compare_rule("RSDL-306", &altered, &rule).is_some());
}

#[test]
fn a_renamed_table_only_row_is_rejected_and_the_missing_row_reported() {
    let rows = reference_diagnostic_rows("typl-language-reference.md", "TYPL-");
    let mut codes: BTreeSet<&str> = rows.keys().map(String::as_str).collect();
    let catalogue: BTreeSet<&str> = ridl_core::diag::TYPL_CATALOG
        .iter()
        .map(|entry| entry.code.as_str())
        .collect();
    let allowed = deferred_or_retired("TYPL-");
    assert!(
        table_only_mismatches(&codes, &catalogue, &allowed).is_empty(),
        "the unmutated table passes"
    );
    // The codes are built, not written as literals: no catalogue lists the typo.
    let deferred = format!("TYPL-{}", 107);
    let typo = format!("TYPL-{}", 170);
    assert!(codes.remove(deferred.as_str()), "{deferred} has a row");
    codes.insert(typo.as_str());
    let mismatches = table_only_mismatches(&codes, &catalogue, &allowed);
    assert!(
        mismatches
            .iter()
            .any(|m| m.starts_with(&format!("{typo}:"))),
        "{typo} is rejected: {mismatches:?}"
    );
    assert!(
        mismatches
            .iter()
            .any(|m| m.starts_with(&format!("{deferred}:")) && m.contains("with no row")),
        "{deferred} is reported missing: {mismatches:?}"
    );
}

#[test]
fn a_stale_exception_is_rejected() {
    let codes: BTreeSet<&str> = ["TYPL-001"].into();
    let catalogue: BTreeSet<&str> = ["TYPL-001"].into();
    let mismatches = table_only_mismatches(&codes, &catalogue, &[(format!("TYPL-{:03}", 1), "x")]);
    assert!(
        mismatches
            .iter()
            .any(|m| m.contains("catalogue has an entry"))
    );
}

/// A `RIDL-` code that [`DEFERRED_OR_RETIRED`] marks retired is listed in
/// `ridl_core::diag::RETIRED_RIDL_CODES`, so the guard that keeps a retired
/// number out of the catalogue covers it: a number dropped from that list
/// could be declared again (ADR-0008 decision 13). The converse does not hold:
/// a code retired before it shipped, such as RIDL-415, has no reference row.
#[test]
fn every_ridl_code_the_reference_marks_retired_is_in_the_retired_list() {
    let missing: Vec<u16> = DEFERRED_OR_RETIRED
        .iter()
        .filter(|(prefix, _, reason)| *prefix == "RIDL" && reason.starts_with("retired"))
        .map(|(_, number, _)| *number)
        .filter(|number| !ridl_core::diag::RETIRED_RIDL_CODES.contains(number))
        .collect();
    assert_eq!(
        missing,
        Vec::<u16>::new(),
        "retired in the reference, not in RETIRED_RIDL_CODES"
    );
}

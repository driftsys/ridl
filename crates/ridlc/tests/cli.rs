//! Integration tests for the `ridlc` plumbing binary: the stable `check` / `build` flag surface, the exit-code contract,
//! the `--emit` outputs, and the `--frozen` lockfile gate.
//!
//! Every fixture is built in an isolated temp directory (no manifest up the
//! tree unless the test writes one), so single-file and package modes are both
//! exercised without touching the repository or the network.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

/// A unique directory under the system temp dir, removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let mut path = std::env::temp_dir();
        path.push(format!(
            "ridlc-cli-{label}-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst),
        ));
        std::fs::create_dir_all(&path).expect("create the temp dir");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }

    /// Writes `text` at `relative`, creating parent directories, and returns the
    /// full path.
    fn write(&self, relative: &str, text: &str) -> PathBuf {
        let path = self.0.join(relative);
        std::fs::create_dir_all(path.parent().expect("a relative path has a parent"))
            .expect("create parent directories");
        std::fs::write(&path, text).expect("write the fixture file");
        path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Runs `ridlc` with `args` and returns `(exit_code, stderr)`.
fn ridlc(args: &[&std::ffi::OsStr]) -> (i32, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_ridlc"))
        .args(args)
        .output()
        .expect("the ridlc binary must run");
    let code = output.status.code().expect("the process exits with a code");
    (code, String::from_utf8_lossy(&output.stderr).into_owned())
}

const PACKAGE_MANIFEST: &str = "[package]\nname = \"veh.common\"\nversion = \"1.0.0\"\n";
const SPEED_SOURCE: &str = "package veh.common\ntype Speed: km/h [0.0..250.0 step 0.5]\n";

/// `check` on a clean single `.typl` file (single-file mode) exits 0.
#[test]
fn check_clean_single_file_exits_zero() {
    let dir = TempDir::new("check-file");
    let file = dir.write("speed.typl", SPEED_SOURCE);
    let (code, stderr) = ridlc(&["check".as_ref(), file.as_os_str()]);
    assert_eq!(code, 0, "a clean file must exit 0, stderr:\n{stderr}");
}

/// `check` on a file with a duplicate declaration exits 1 and renders TYPL-009.
#[test]
fn check_duplicate_declaration_exits_one() {
    let dir = TempDir::new("check-dup");
    let file = dir.write("dup.typl", "package veh.common\ntype A: m\ntype A: s\n");
    let (code, stderr) = ridlc(&["check".as_ref(), file.as_os_str()]);
    assert_eq!(code, 1, "an error diagnostic must exit 1");
    assert!(
        stderr.contains("TYPL-009"),
        "the duplicate declaration must render TYPL-009, got:\n{stderr}"
    );
}

/// `check` runs the rsdl system query over a package's `.rsdl` files: an
/// attribute rule of rsdl §5 fails the check, and a backend key draws the
/// RSDL-804 warning, because the command claims no backend namespace.
#[test]
fn check_reports_the_rsdl_attribute_rules() {
    let dir = TempDir::new("check-rsdl");
    dir.write("ridl.toml", PACKAGE_MANIFEST);
    dir.write(
        "system.rsdl",
        "package veh.common\n\nsystem Vehicle [ owner ] {\n  Cruise [ linux.cpuset = (2, 3) ]\n}\n",
    );
    let (code, stderr) = ridlc(&["check".as_ref(), dir.path().as_os_str()]);
    assert_eq!(code, 1, "FORM-106 fails the check, stderr:\n{stderr}");
    assert!(
        stderr.contains("error[FORM-106]") && stderr.contains("warning[RSDL-804]"),
        "both rsdl diagnostics render, got:\n{stderr}"
    );
}

/// RSDL-804 is a warning: a workspace whose only rsdl finding is an unclaimed
/// backend key checks with exit 0 (rsdl reference §13).
#[test]
fn check_passes_with_only_an_rsdl_804_warning() {
    let dir = TempDir::new("check-rsdl-warning");
    dir.write("ridl.toml", PACKAGE_MANIFEST);
    dir.write(
        "system.rsdl",
        "package veh.common\n\nsystem Vehicle [ rust.crate = \"vehicle\" ] { Cruise }\ncomponent Cruise {}\n",
    );
    let (code, stderr) = ridlc(&["check".as_ref(), dir.path().as_os_str()]);
    assert_eq!(
        code, 0,
        "a warning does not fail the check, stderr:\n{stderr}"
    );
    assert!(
        stderr.contains("warning[RSDL-804]"),
        "the warning renders, got:\n{stderr}"
    );
}

/// `build` on a package directory writes `<pkg-name>.rs` and exits 0.
#[test]
fn build_package_writes_generated_rust() {
    let dir = TempDir::new("build-pkg");
    dir.write("pkg/ridl.toml", PACKAGE_MANIFEST);
    dir.write("pkg/speed.typl", SPEED_SOURCE);
    let out = TempDir::new("build-pkg-out");

    let (code, stderr) = ridlc(&[
        "build".as_ref(),
        dir.path().join("pkg").as_os_str(),
        "--out-dir".as_ref(),
        out.path().as_os_str(),
    ]);
    assert_eq!(code, 0, "a clean package must exit 0, stderr:\n{stderr}");

    let generated = std::fs::read_to_string(out.path().join("veh.common.rs"))
        .expect("the package name is the artifact base");
    assert!(
        generated.contains("pub struct Speed"),
        "the generated Rust must declare Speed, got:\n{generated}"
    );
}

/// `build --emit ir-json` writes `<pkg-name>.ir.json` with exact-decimal values
/// (ADR-0007 decision 9): the range bound is a JSON string, never a float.
#[test]
fn build_emit_ir_json_is_exact_decimal() {
    let dir = TempDir::new("build-json");
    dir.write("pkg/ridl.toml", PACKAGE_MANIFEST);
    dir.write("pkg/speed.typl", SPEED_SOURCE);
    let out = TempDir::new("build-json-out");

    let (code, _) = ridlc(&[
        "build".as_ref(),
        dir.path().join("pkg").as_os_str(),
        "--out-dir".as_ref(),
        out.path().as_os_str(),
        "--emit".as_ref(),
        "ir-json".as_ref(),
    ]);
    assert_eq!(code, 0);

    let json = std::fs::read_to_string(out.path().join("veh.common.ir.json"))
        .expect("ir-json writes <pkg-name>.ir.json");
    // Exactness is visible: the step is a quoted decimal *string*, never a JSON
    // float (a float field would render `"step": 0.5`).
    assert!(
        json.contains(r#""step": "0.5""#),
        "the step must be an exact-decimal JSON string, got:\n{json}"
    );
    assert!(
        !out.path().join("veh.common.rs").exists(),
        "ir-json alone writes no Rust file"
    );
}

/// `build --emit typescript` writes `<pkg-name>.ts` holding the TypeScript
/// backend's output for that package.
///
/// The expected source is regenerated inside the test from the same entry over
/// the public library path (`compile_workspace` then
/// `ridl_backend_ts::generate`), so the assertion is byte equality against the
/// backend rather than a restatement of whatever the emit happens to write. The
/// non-empty guard is what keeps the equality meaningful: an emit arm that
/// wrote nothing would otherwise have to be compared against an empty string.
#[test]
fn build_emit_typescript_writes_the_backend_module() {
    let dir = TempDir::new("build-ts");
    dir.write("pkg/ridl.toml", PACKAGE_MANIFEST);
    dir.write("pkg/speed.typl", SPEED_SOURCE);
    let out = TempDir::new("build-ts-out");
    let entry = dir.path().join("pkg");

    let (code, stderr) = ridlc(&[
        "build".as_ref(),
        entry.as_os_str(),
        "--out-dir".as_ref(),
        out.path().as_os_str(),
        "--emit".as_ref(),
        "typescript".as_ref(),
    ]);
    assert_eq!(code, 0, "a clean package must exit 0, stderr:\n{stderr}");

    let written = std::fs::read_to_string(out.path().join("veh.common.ts"))
        .expect("typescript writes <pkg-name>.ts");

    let mut db = ridl_core::RidlDatabase::default();
    let checked = ridlc::compile_workspace(&mut db, &entry)
        .expect("the fixture loads")
        .checked;
    let [package] = checked.as_slice() else {
        panic!("the fixture is one package, got {}", checked.len());
    };
    let expected = ridl_backend_ts::generate(&package.ir)
        .expect("the fixture generates TypeScript")
        .source;
    let expected = format!(
        "// @generated by ridl from package veh.common. Do not edit.\n\n/* eslint-disable */\n\n{expected}"
    );

    assert!(
        expected.contains("export type Speed"),
        "the fixture must generate a branded Speed, or the equality below proves nothing, got:\n{expected}"
    );
    assert_eq!(
        written, expected,
        "the emitted file must hold the TypeScript backend's output"
    );
    assert!(
        !out.path().join("veh.common.rs").exists(),
        "typescript alone writes no Rust file"
    );
    assert!(
        !out.path().join("Cargo.toml").exists() && !out.path().join("lib.rs").exists(),
        "the crate root and the manifest belong to the Rust emit alone: a TypeScript build \
         writes neither"
    );
}

/// `build --emit proto` writes `<pkg-name>.proto` holding the proto3 backend's
/// output for that package.
///
/// The interaction-boundary counterpart of
/// [`build_emit_typescript_writes_the_backend_module`]: no `ridlc`-level
/// integration test drove `--emit proto` before this one, even though the
/// emit value has been wired since the backend crate was added — the wiring
/// was exercised only through `ridl-backend-proto`'s own unit and corpus
/// tests, never end to end through the CLI. The expected source is
/// regenerated inside the test from the same entry over the public library
/// path (`compile_workspace` then `ridl_backend_proto::generate`), so the
/// assertion is byte equality against the backend rather than a restatement
/// of whatever the emit happens to write.
#[test]
fn build_emit_proto_writes_the_backend_schema() {
    // A bare named scalar alone would prove less: the proto3 backend gives a
    // named scalar only its root box message `SpeedBox`, and inlines it where
    // a field references it (the design this crate's own `ridl-backend-proto`
    // tests already pin). `SPEED_SOURCE` alone would emit `SpeedBox` and
    // nothing else, so `Reading` adds a struct whose field takes the inlined
    // scalar and its constraint comment.
    const PROTO_SOURCE: &str = "package veh.common\n\
         type Speed: km/h [0.0..250.0 step 0.5]\n\
         struct Reading {\n  value: Speed\n}\n";

    let dir = TempDir::new("build-proto");
    dir.write("pkg/ridl.toml", PACKAGE_MANIFEST);
    dir.write("pkg/speed.typl", PROTO_SOURCE);
    let out = TempDir::new("build-proto-out");
    let entry = dir.path().join("pkg");

    let (code, stderr) = ridlc(&[
        "build".as_ref(),
        entry.as_os_str(),
        "--out-dir".as_ref(),
        out.path().as_os_str(),
        "--emit".as_ref(),
        "proto".as_ref(),
    ]);
    assert_eq!(code, 0, "a clean package must exit 0, stderr:\n{stderr}");

    let written = std::fs::read_to_string(out.path().join("veh.common.proto"))
        .expect("proto writes <pkg-name>.proto");

    let mut db = ridl_core::RidlDatabase::default();
    let checked = ridlc::compile_workspace(&mut db, &entry)
        .expect("the fixture loads")
        .checked;
    let [package] = checked.as_slice() else {
        panic!("the fixture is one package, got {}", checked.len());
    };
    let expected = ridl_backend_proto::generate(&package.ir)
        .expect("the fixture generates proto3")
        .proto_source;
    let expected =
        format!("// @generated by ridl from package veh.common. Do not edit.\n\n{expected}");

    assert!(
        expected.contains("message Reading")
            && expected.contains("// Speed — km/h [0..250 step 0.5]"),
        "the fixture must generate a message with a constraint comment for Speed, or the \
         equality below proves nothing, got:\n{expected}"
    );
    assert_eq!(
        written, expected,
        "the emitted file must hold the proto3 backend's output"
    );
    assert!(
        !out.path().join("veh.common.rs").exists(),
        "proto alone writes no Rust file"
    );
}

/// `build --emit flatbuffers` writes `<pkg-name>.fbs` holding the FlatBuffers
/// backend's output for that package.
///
/// The FlatBuffers counterpart of [`build_emit_proto_writes_the_backend_schema`]:
/// no `ridlc`-level integration test drove `--emit flatbuffers` before this
/// one, even though the emit value has been wired since the backend crate was
/// added — the wiring was exercised only through `ridl-backend-flatbuffers`'s
/// own unit and corpus tests, never end to end through the CLI. The expected
/// source is regenerated inside the test from the same entry over the public
/// library path (`compile_workspace` then `ridl_backend_flatbuffers::generate`),
/// so the assertion is byte equality against the backend rather than a
/// restatement of whatever the emit happens to write.
#[test]
fn build_emit_flatbuffers_writes_the_backend_schema() {
    // A bare named scalar alone would not do: like the proto3 backend, the
    // FlatBuffers backend gives a named scalar no declaration of its own — it
    // inlines only where a field references it (the design this crate's own
    // `ridl-backend-flatbuffers` tests already pin) — so `SPEED_SOURCE` alone
    // would emit nothing past the namespace header, and the equality below
    // would prove nothing.
    const FLATBUFFERS_SOURCE: &str = "package veh.common\n\
         type Speed: km/h [0.0..250.0 step 0.5]\n\
         struct Reading {\n  value: Speed\n}\n";

    let dir = TempDir::new("build-flatbuffers");
    dir.write("pkg/ridl.toml", PACKAGE_MANIFEST);
    dir.write("pkg/speed.typl", FLATBUFFERS_SOURCE);
    let out = TempDir::new("build-flatbuffers-out");
    let entry = dir.path().join("pkg");

    let (code, stderr) = ridlc(&[
        "build".as_ref(),
        entry.as_os_str(),
        "--out-dir".as_ref(),
        out.path().as_os_str(),
        "--emit".as_ref(),
        "flatbuffers".as_ref(),
    ]);
    assert_eq!(code, 0, "a clean package must exit 0, stderr:\n{stderr}");

    let written = std::fs::read_to_string(out.path().join("veh.common.fbs"))
        .expect("flatbuffers writes <pkg-name>.fbs");

    let mut db = ridl_core::RidlDatabase::default();
    let checked = ridlc::compile_workspace(&mut db, &entry)
        .expect("the fixture loads")
        .checked;
    let [package] = checked.as_slice() else {
        panic!("the fixture is one package, got {}", checked.len());
    };
    let expected = ridl_backend_flatbuffers::generate(&package.ir)
        .expect("the fixture generates a FlatBuffers schema")
        .fbs_source;
    let expected =
        format!("// @generated by ridl from package veh.common. Do not edit.\n\n{expected}");

    assert!(
        expected.contains("table Reading")
            && expected.contains("// Speed — km/h [0..250 step 0.5]"),
        "the fixture must generate a table with a constraint comment for Speed, or the \
         equality below proves nothing, got:\n{expected}"
    );
    assert_eq!(
        written, expected,
        "the emitted file must hold the FlatBuffers backend's output"
    );
    assert!(
        !out.path().join("veh.common.rs").exists(),
        "flatbuffers alone writes no Rust file"
    );
}

/// `build --help` offers exactly the artifacts [`ridlc::Emit`] defines, and the
/// `--emit` summary line names every one of them.
///
/// A variant added to the enum without extending that summary line compiles,
/// runs, and leaves the flag's own documentation stale — the defect this test
/// guards.
#[test]
fn build_help_documents_every_emit_value() {
    let output = Command::new(env!("CARGO_BIN_EXE_ridlc"))
        .args(["build", "--help"])
        .output()
        .expect("the ridlc binary must run");
    let help = String::from_utf8_lossy(&output.stdout).into_owned();

    // The only list items in `build --help` are the `--emit` possible values.
    let listed: Vec<&str> = help
        .lines()
        .filter_map(|line| line.trim().strip_prefix("- "))
        .filter_map(|item| item.split_once(':'))
        .map(|(value, _)| value)
        .collect();
    assert_eq!(
        listed,
        [
            "rust",
            "ir-json",
            "ir-text",
            "ir-binary",
            "typescript",
            "proto",
            "flatbuffers",
            "podbuf",
            "codegen-model",
            "codegen-request",
            "catalog",
            "deployment"
        ],
        "`--emit` must offer exactly these artifacts, help:\n{help}"
    );

    let summary = help
        .lines()
        .find(|line| line.contains("The artifacts to emit"))
        .expect("the --emit flag carries a summary line");
    for value in &listed {
        assert!(
            summary.contains(value),
            "the --emit summary must name `{value}`, got:{summary}"
        );
    }
}

/// `build --emit ir-json,ir-text,ir-binary` writes all three IR encodings
/// and they carry one IR (ADR-0014 decision 4): each package's three
/// artifacts, read back through the matching `ridl-ir` readers, decode to
/// the same package. Driven over the `veh-cluster` corpus workspace so the
/// equality covers the full ridl surface — both service forms, all five
/// interaction kinds, contracts, streams, tombstones — rather than a
/// minimal fixture.
#[test]
fn build_ir_emits_round_trip_to_one_ir() {
    let out = TempDir::new("ir-emits-out");

    let (code, stderr) = ridlc(&[
        "build".as_ref(),
        "tests/corpus/veh-cluster".as_ref(),
        "--out-dir".as_ref(),
        out.path().as_os_str(),
        "--emit".as_ref(),
        "ir-json,ir-text,ir-binary".as_ref(),
    ]);
    assert_eq!(code, 0, "the corpus entry must exit 0, stderr:\n{stderr}");

    for package in ["veh.common", "veh.cluster"] {
        let json = std::fs::read_to_string(out.path().join(format!("{package}.ir.json")))
            .expect("ir-json writes <pkg-name>.ir.json");
        let text = std::fs::read_to_string(out.path().join(format!("{package}.ir.txtpb")))
            .expect("ir-text writes <pkg-name>.ir.txtpb");
        let binary = std::fs::read(out.path().join(format!("{package}.ir.binpb")))
            .expect("ir-binary writes <pkg-name>.ir.binpb");

        let from_json = ridl_ir::v2::from_json(&json).expect("the JSON artifact parses");
        let from_binary =
            ridl_ir::v2::from_binary(binary.as_slice()).expect("the binary artifact decodes");

        // The prototext leg is asserted through the writer rather than a
        // reader: the artifact must be exactly what `to_text_format` renders
        // for the IR the other two artifacts carry. That is the same property
        // — this artifact holds that IR — and it is byte equality rather than
        // parse-and-compare, so it also pins the decision-8 rendering options.
        // `from_text_format` is not public (ADR-0014 decision 7, and
        // driftsys/ridl#218 for why), so a reader is not available here.
        let rendered =
            ridl_ir::v2::to_text_format(&from_json).expect("the parsed IR renders as prototext");
        assert_eq!(
            text, rendered,
            "`{package}`: the prototext artifact must be what the writer renders for this IR"
        );
        assert_eq!(
            from_json, from_binary,
            "`{package}`: JSON and binary must carry the same IR"
        );
    }
}

/// No `ridl.std` artifact appears for any of the three IR emits: a direct IR
/// dump is not code, and `ridl.std` is not part of a workspace's contract
/// snapshot (ADR-0014 decision 10). The corpus entry references `ridl.std`,
/// so a code emit *does* write the standard artifact — which is exactly when
/// a wrongly classified IR dump would write a spurious one.
#[test]
fn build_ir_emits_write_no_standard_artifact() {
    let out = TempDir::new("ir-emits-no-std");

    let (code, stderr) = ridlc(&[
        "build".as_ref(),
        "tests/corpus/veh-cluster".as_ref(),
        "--out-dir".as_ref(),
        out.path().as_os_str(),
        "--emit".as_ref(),
        "ir-json,ir-text,ir-binary".as_ref(),
    ]);
    assert_eq!(code, 0, "the corpus entry must exit 0, stderr:\n{stderr}");

    // Read the artifact directory itself, not the filter's return value: the
    // claim is about what a build leaves on disk.
    let mut written: Vec<String> = std::fs::read_dir(out.path())
        .expect("the artifact directory exists")
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    written.sort();
    assert!(
        !written.iter().any(|name| name.starts_with("ridl.std.")),
        "no `ridl.std` artifact for a direct IR dump, got: {written:?}"
    );
    // The absence proves nothing over an empty directory: the workspace's own
    // dumps must all be present.
    assert_eq!(
        written,
        [
            "veh.cluster.ir.binpb",
            "veh.cluster.ir.json",
            "veh.cluster.ir.txtpb",
            "veh.common.ir.binpb",
            "veh.common.ir.json",
            "veh.common.ir.txtpb",
        ],
        "one artifact per package per IR emit and nothing else"
    );
}

/// [`ridlc::Emit::is_ir_dump`] gives every variant its intended answer
/// (ADR-0014 decision 10): the three IR encodings are direct dumps, the three
/// language emits are code. The classifier's own exhaustive `match` makes an
/// unclassified new variant a compile error; this test writes the intended
/// answer down per variant, so a variant classified on the *wrong* side —
/// which compiles — fails here instead.
///
/// The variant list comes from `clap`'s derive rather than a hand-kept array,
/// so a new variant joins the sweep with no maintenance — unless it is marked
/// `#[value(skip)]`, which removes it from `value_variants()` and so from this
/// sweep. No variant is skipped today, and a skipped one would be unreachable
/// from the command line, but the classifier's own `match` is what forces it
/// to be classified at all. The expectation here is itself a wildcard-free
/// `match`, so a new variant stops this test compiling until its intended
/// answer is added. Neither `match` can check that the answer
/// chosen for a new variant is correct — rustc forces *an* arm, not the right
/// one.
#[test]
#[deny(
    clippy::wildcard_enum_match_arm,
    clippy::match_wildcard_for_single_variants
)]
fn every_emit_variant_is_classified() {
    for &emit in <ridlc::Emit as clap::ValueEnum>::value_variants() {
        let expected = match emit {
            ridlc::Emit::Rust
            | ridlc::Emit::TypeScript
            | ridlc::Emit::Proto
            | ridlc::Emit::Flatbuffers
            | ridlc::Emit::Podbuf
            | ridlc::Emit::CodegenModel
            | ridlc::Emit::CodegenRequest
            | ridlc::Emit::Catalog
            | ridlc::Emit::Deployment => false,
            ridlc::Emit::IrJson | ridlc::Emit::IrText | ridlc::Emit::IrBinary => true,
        };
        assert_eq!(
            emit.is_ir_dump(),
            expected,
            "`{emit:?}` must classify as {}",
            if expected { "an IR dump" } else { "code" }
        );
    }
}

/// [`ridlc::Emit::ir_dump_suffix`] gives every variant its intended suffix —
/// the one table both the artifact writer and the snapshot-path recognition
/// in `ridl` read (issue #218 item 4). Same construction as
/// [`every_emit_variant_is_classified`]: the table's own `match` forces a new
/// variant to be classified at all, and this test's wildcard-free `match`
/// stops compiling until the intended suffix is written down here too — so a
/// variant given the *wrong* suffix, which compiles, fails here instead.
#[test]
#[deny(
    clippy::wildcard_enum_match_arm,
    clippy::match_wildcard_for_single_variants
)]
fn every_emit_variant_names_its_intended_suffix() {
    for &emit in <ridlc::Emit as clap::ValueEnum>::value_variants() {
        let expected = match emit {
            ridlc::Emit::Rust
            | ridlc::Emit::TypeScript
            | ridlc::Emit::Proto
            | ridlc::Emit::Flatbuffers
            | ridlc::Emit::Podbuf
            | ridlc::Emit::CodegenModel
            | ridlc::Emit::CodegenRequest
            | ridlc::Emit::Catalog
            | ridlc::Emit::Deployment => None,
            ridlc::Emit::IrJson => Some(".ir.json"),
            ridlc::Emit::IrText => Some(".ir.txtpb"),
            ridlc::Emit::IrBinary => Some(".ir.binpb"),
        };
        assert_eq!(
            emit.ir_dump_suffix(),
            expected,
            "`{emit:?}` must name the suffix its artifact is written under"
        );
    }
}

/// Every IR dump emit writes its artifact under `<base><suffix>` with the
/// suffix the table names, every suffix carries the `.ir.` infix that
/// separates an artifact from a source file by name, and no two emits share
/// a suffix. The emit list and the expected file names are both swept from
/// [`ridlc::Emit::ir_dump_suffixes`], so a new encoding joins this test with
/// no edit — it guards the writer against naming an artifact around the
/// table rather than through it (issue #218 item 4).
#[test]
fn every_ir_dump_emit_writes_the_suffix_the_table_names() {
    let dir = TempDir::new("suffix-sweep");
    let file = dir.write("pkg.typl", "package veh.sweep\ntype N : integer [0..1]\n");
    let out = TempDir::new("suffix-sweep-out");

    let mut suffixes: Vec<&str> = Vec::new();
    let mut flags: Vec<String> = Vec::new();
    for (emit, suffix) in ridlc::Emit::ir_dump_suffixes() {
        assert!(
            suffix.starts_with(".ir."),
            "`{emit:?}`: every IR dump suffix carries the `.ir.` infix, got `{suffix}`"
        );
        assert!(
            !suffixes.contains(&suffix),
            "`{emit:?}`: the suffix `{suffix}` is already taken"
        );
        suffixes.push(suffix);
        flags.push(
            clap::ValueEnum::to_possible_value(&emit)
                .expect("no emit variant is skipped")
                .get_name()
                .to_owned(),
        );
    }

    let (code, stderr) = ridlc(&[
        "build".as_ref(),
        file.as_os_str(),
        "--out-dir".as_ref(),
        out.path().as_os_str(),
        "--emit".as_ref(),
        flags.join(",").as_ref(),
    ]);
    assert_eq!(code, 0, "the fixture builds, stderr:\n{stderr}");
    for suffix in suffixes {
        assert!(
            out.path().join(format!("pkg{suffix}")).is_file(),
            "the build must write `pkg{suffix}`"
        );
    }
}

/// [`ridlc::Emit::system_dump_suffix`] gives every variant its intended
/// system suffix, by the construction of
/// [`every_emit_variant_names_its_intended_suffix`]: an IR dump writes the
/// lowered system under `.system.*`, which the `.ir.*` snapshot recognition
/// never matches, and a code emit writes none.
#[test]
#[deny(
    clippy::wildcard_enum_match_arm,
    clippy::match_wildcard_for_single_variants
)]
fn every_emit_variant_names_its_intended_system_suffix() {
    for &emit in <ridlc::Emit as clap::ValueEnum>::value_variants() {
        let expected = match emit {
            ridlc::Emit::Rust
            | ridlc::Emit::TypeScript
            | ridlc::Emit::Proto
            | ridlc::Emit::Flatbuffers
            | ridlc::Emit::Podbuf
            | ridlc::Emit::CodegenModel
            | ridlc::Emit::CodegenRequest
            | ridlc::Emit::Catalog
            | ridlc::Emit::Deployment => None,
            ridlc::Emit::IrJson => Some(".system.json"),
            ridlc::Emit::IrText => Some(".system.txtpb"),
            ridlc::Emit::IrBinary => Some(".system.binpb"),
        };
        assert_eq!(
            emit.system_dump_suffix(),
            expected,
            "`{emit:?}` must name the suffix its system artifact is written under"
        );
    }
}

/// The file names directly inside `dir` that contain `.system.`, sorted.
fn system_artifacts(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .flatten()
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .filter(|name| name.contains(".system."))
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

/// `build --emit ir-json,ir-text,ir-binary` on the rsdl reference Appendix A
/// writes the lowered system beside the package IR in all three encodings,
/// named after the system's qualified name, and the three carry one system
/// (rsdl reference §13, ADR-0014 decision 4). A code emit writes no system.
#[test]
fn build_ir_emits_write_the_lowered_system() {
    let out = TempDir::new("system-emits-out");
    let (code, stderr) = ridlc(&[
        "build".as_ref(),
        "tests/corpus/rsdl-appendix-a".as_ref(),
        "--out-dir".as_ref(),
        out.path().as_os_str(),
        "--emit".as_ref(),
        "ir-json,ir-text,ir-binary".as_ref(),
    ]);
    assert_eq!(
        code, 0,
        "Appendix A builds with warnings only, stderr:\n{stderr}"
    );
    assert_eq!(
        system_artifacts(out.path()),
        [
            "veh.topology.Vehicle.system.binpb",
            "veh.topology.Vehicle.system.json",
            "veh.topology.Vehicle.system.txtpb",
        ]
    );
    assert!(out.path().join("veh.topology.ir.json").is_file());

    let json = std::fs::read_to_string(out.path().join("veh.topology.Vehicle.system.json"))
        .expect("the JSON artifact is readable");
    let text = std::fs::read_to_string(out.path().join("veh.topology.Vehicle.system.txtpb"))
        .expect("the prototext artifact is readable");
    let binary = std::fs::read(out.path().join("veh.topology.Vehicle.system.binpb"))
        .expect("the binary artifact is readable");
    let from_json = ridl_ir::v2::system_from_json(&json).expect("the JSON artifact parses");
    let from_binary =
        ridl_ir::v2::system_from_binary(binary.as_slice()).expect("the binary artifact decodes");
    assert_eq!(from_json, from_binary, "JSON and binary carry one system");
    assert_eq!(
        text,
        ridl_ir::v2::system_to_text_format(&from_json).expect("the system renders as prototext"),
        "the prototext artifact is what the writer renders for this system"
    );
    let deployments: Vec<&str> = from_json
        .deployments
        .iter()
        .map(|deployment| deployment.name.as_str())
        .collect();
    // Declarations are in package, then file, then source order, and
    // `bench.rsdl` sorts before `production.rsdl`.
    assert_eq!(deployments, ["Bench", "Production"]);

    let rust_out = TempDir::new("system-emits-rust-out");
    let (code, stderr) = ridlc(&[
        "build".as_ref(),
        "tests/corpus/rsdl-appendix-a".as_ref(),
        "--out-dir".as_ref(),
        rust_out.path().as_os_str(),
    ]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert!(system_artifacts(rust_out.path()).is_empty());
}

/// Builds `entry` with `--emit <emits>` into a fresh directory and returns the
/// lowered system it writes as `<system>.system.json`, and the directory.
fn build_system(entry: &Path, system: &str, emits: &str) -> (ridl_ir::v2::System, TempDir) {
    let out = TempDir::new("system-hash-out");
    let (code, stderr) = ridlc(&[
        "build".as_ref(),
        entry.as_os_str(),
        "--out-dir".as_ref(),
        out.path().as_os_str(),
        "--emit".as_ref(),
        emits.as_ref(),
    ]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    let json = std::fs::read_to_string(out.path().join(format!("{system}.system.json")))
        .expect("the system is written");
    let system = ridl_ir::v2::system_from_json(&json).expect("the JSON artifact parses");
    (system, out)
}

/// The catalog hash in the descriptor of `unit`, `<unit>.catalog.binfb`,
/// that the build wrote to `out`.
fn descriptor_hash(out: &Path, unit: &str) -> Vec<u8> {
    let bytes = std::fs::read(out.join(format!("{unit}{}", ridl_descriptor::FILE_SUFFIX)))
        .expect("the catalog descriptor is written");
    let descriptor = ridl_descriptor::verify(&bytes).expect("the descriptor verifies");
    descriptor.hash().expect("the hash reads").to_vec()
}

/// `--emit catalog` writes one descriptor for each unit with an interface
/// shape: the corpus is the one unit `veh`, whose three shapes sit in two
/// source packages.
#[test]
fn emit_catalog_writes_one_file_per_unit() {
    let out = TempDir::new("catalog-per-unit");
    let (code, stderr) = ridlc(&[
        "build".as_ref(),
        Path::new("tests/corpus/rsdl-appendix-a").as_os_str(),
        "--out-dir".as_ref(),
        out.path().as_os_str(),
        "--emit".as_ref(),
        "catalog".as_ref(),
    ]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    let mut files: Vec<String> = std::fs::read_dir(out.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(ridl_descriptor::FILE_SUFFIX))
        .collect();
    files.sort();
    assert_eq!(files, ["veh.catalog.binfb"]);
    let bytes = std::fs::read(out.path().join("veh.catalog.binfb")).unwrap();
    let catalog = ridl_descriptor::verify(&bytes).unwrap();
    assert_eq!(catalog.name().unwrap(), "veh");
    let names: Vec<&str> = catalog
        .interfaces()
        .unwrap()
        .iter()
        .map(|i| i.unwrap().name().unwrap())
        .collect();
    assert_eq!(
        names,
        ["adas.CruiseControl", "adas.LaneAssist", "veh.diag.Access"]
    );
}

/// A unit with only types has no catalog: of a workspace with the unit
/// `veh.a` (an interface) and the unit `veh.b` (a type), only `veh.a` gets a
/// file.
#[test]
fn emit_catalog_writes_nothing_for_a_unit_without_an_interface() {
    let dir = TempDir::new("catalog-type-only");
    dir.write("ridl.toml", "[workspace]\nmembers = [\"a\", \"b\"]\n");
    dir.write(
        "a/ridl.toml",
        "[package]\nname = \"veh.a\"\nversion = \"1.0.0\"\n",
    );
    dir.write(
        "a/a.ridl",
        "package veh.a\ntype Level: integer [0..100]\ninterface Panel {\n  signal level: Level @10ms\n}\n",
    );
    dir.write(
        "b/ridl.toml",
        "[package]\nname = \"veh.b\"\nversion = \"1.0.0\"\n",
    );
    dir.write("b/b.typl", "package veh.b\ntype B: s\n");
    let out = TempDir::new("catalog-type-only-out");
    let (code, stderr) = ridlc(&[
        "build".as_ref(),
        dir.path().as_os_str(),
        "--out-dir".as_ref(),
        out.path().as_os_str(),
        "--emit".as_ref(),
        "catalog".as_ref(),
    ]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    let mut files: Vec<String> = std::fs::read_dir(out.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(ridl_descriptor::FILE_SUFFIX))
        .collect();
    files.sort();
    assert_eq!(files, ["veh.a.catalog.binfb"]);
}

/// rsdl reference §13 (driftsys/ridl#367): each region of
/// the lowered system carries the catalog hash of its catalog, 32 bytes, equal
/// to the hash in the catalog descriptor the same build writes. The build
/// writes the same system `compile_workspace` returns.
#[test]
fn each_region_carries_its_catalog_hash() {
    let entry = Path::new("tests/corpus/rsdl-appendix-a");
    let (written, out) = build_system(entry, "veh.topology.Vehicle", "ir-json,catalog");
    let catalogs: Vec<&str> = written
        .regions
        .iter()
        .map(|region| region.catalog.as_str())
        .collect();
    assert_eq!(catalogs, ["veh"]);
    for region in &written.regions {
        assert_eq!(region.hash.len(), 32, "`{}`", region.catalog);
        assert_eq!(
            region.hash,
            descriptor_hash(out.path(), &region.catalog),
            "`{}`",
            region.catalog
        );
    }

    let mut db = ridl_core::RidlDatabase::default();
    let output = ridlc::compile_workspace(&mut db, entry).expect("the corpus entry loads");
    assert_eq!(output.system.expect("Appendix A lowers"), written);
}

/// A region whose catalog reaches a `ridl.std` type: the region hash is the
/// descriptor's, which covers that type, and a build that emits only the IR
/// (no code emit or plugin, so the system lowering of the build checks
/// `ridl.std` itself) writes the same hash.
#[test]
fn a_region_hash_covers_the_standard_types_its_catalog_reaches() {
    let dir = TempDir::new("system-hash-std");
    dir.write(
        "ridl.toml",
        "[package]\nname = \"veh.demo\"\nversion = \"1.0.0\"\n",
    );
    dir.write(
        "lane.ridl",
        "package veh.demo\n\n\
         interface LaneAssist {\n  command choose(id: Uuid) @[..50ms]\n}\n\n\
         service LaneService : LaneAssist\n",
    );
    dir.write(
        "topology.rsdl",
        "package veh.demo\n\n\
         component Lane { offers veh.demo.LaneService }\n\
         component Panel { requires LaneAssist }\n\
         system Vehicle { Lane, Panel }\n\
         deployment Good for Vehicle { machine A { Lane, Panel } }\n",
    );

    let (with_catalog, out) = build_system(dir.path(), "veh.demo.Vehicle", "ir-json,catalog");
    let [region] = with_catalog.regions.as_slice() else {
        panic!("one region, got {:?}", with_catalog.regions);
    };
    assert_eq!(region.catalog, "veh.demo");
    assert_eq!(region.hash, descriptor_hash(out.path(), "veh.demo"));

    let (ir_only, _out) = build_system(dir.path(), "veh.demo.Vehicle", "ir-json");
    assert_eq!(ir_only.regions[0].hash, region.hash);

    let mut db = ridl_core::RidlDatabase::default();
    let output = ridlc::compile_workspace(&mut db, dir.path()).expect("the workspace loads");
    assert_eq!(output.system.expect("the system lowers"), with_catalog);

    // Without `ridl.std` the hash would differ, so the test above pins it.
    let package = &output.checked[0].ir;
    assert_ne!(
        region.hash,
        ridl_ir::catalog_hash::catalog_hash("veh.demo", &[package]).to_vec(),
        "LaneAssist reaches ridl.std.Uuid"
    );
}

/// A package holding a contract and a topology whose deployment `Bad` leaves
/// `Panel` unplaced (RSDL-701), or, with `closure` replacing the system line,
/// a closure error.
fn placement_workspace(label: &str, system: &str) -> TempDir {
    let dir = TempDir::new(label);
    dir.write(
        "ridl.toml",
        "[package]\nname = \"veh.demo\"\nversion = \"1.0.0\"\n",
    );
    dir.write(
        "lane.ridl",
        "package veh.demo\n\ntype Flag: boolean\n\n\
         interface LaneAssist {\n  signal active: Flag @[100ms..1s]\n}\n\n\
         service LaneService : LaneAssist\n",
    );
    dir.write(
        "topology.rsdl",
        &format!(
            "package veh.demo\n\n\
             component Lane {{ offers veh.demo.LaneService }}\n\
             component Panel {{ requires LaneAssist }}\n\
             {system}\n\
             deployment Good for Vehicle {{ machine A {{ Lane, Panel }} }}\n\
             deployment Bad for Vehicle {{ machine A {{ Lane }} }}\n"
        ),
    );
    dir
}

/// rsdl reference §13: an RSDL-7xx error blocks only its own deployment. The
/// build exits 1 and still writes the package IR and the system without that
/// deployment.
#[test]
fn build_leaves_out_a_deployment_a_placement_error_blocks() {
    let dir = placement_workspace("system-placement", "system Vehicle { Lane, Panel }");
    let out = TempDir::new("system-placement-out");
    let (code, stderr) = ridlc(&[
        "build".as_ref(),
        dir.path().as_os_str(),
        "--out-dir".as_ref(),
        out.path().as_os_str(),
        "--emit".as_ref(),
        "ir-json".as_ref(),
    ]);
    assert_eq!(code, 1, "an error exits 1, stderr:\n{stderr}");
    assert!(stderr.contains("error[RSDL-701]"), "got:\n{stderr}");
    assert!(out.path().join("veh.demo.ir.json").is_file());
    let json = std::fs::read_to_string(out.path().join("veh.demo.Vehicle.system.json"))
        .expect("the system is written");
    let system = ridl_ir::v2::system_from_json(&json).expect("the JSON artifact parses");
    let deployments: Vec<&str> = system
        .deployments
        .iter()
        .map(|deployment| deployment.name.as_str())
        .collect();
    assert_eq!(deployments, ["Good"]);
}

/// rsdl reference §13: an error in the closure blocks every deployment, and
/// the build writes nothing at all (C1).
#[test]
fn build_with_a_closure_error_writes_nothing() {
    let dir = placement_workspace("system-closure", "system Vehicle { Lane, Lane, Panel }");
    let out = TempDir::new("system-closure-out");
    let (code, stderr) = ridlc(&[
        "build".as_ref(),
        dir.path().as_os_str(),
        "--out-dir".as_ref(),
        out.path().as_os_str(),
        "--emit".as_ref(),
        "ir-json".as_ref(),
    ]);
    assert_eq!(code, 1, "stderr:\n{stderr}");
    assert!(stderr.contains("error[RSDL-603]"), "got:\n{stderr}");
    let written: Vec<_> = std::fs::read_dir(out.path())
        .map(|entries| entries.flatten().collect())
        .unwrap_or_default();
    assert!(written.is_empty(), "nothing is written, got {written:?}");
}

/// A package whose composite nesting crosses the transcoding decoder's
/// recursion limit (ADR-0014 decision 12) is legal source. Only prototext
/// still transcodes (decision 14): `ir-text` reports a detached error
/// diagnostic and writes no artifact, while `ir-json` — the failure that
/// triggered decision 14's contingency — now writes its artifact through the
/// pbjson-generated impls, exactly as `ir-binary` and `--emit rust` always
/// did for this package.
#[test]
fn build_ir_emits_past_the_nesting_limit_fail_only_for_prototext() {
    let dir = TempDir::new("build-deep");
    // 60 nested inline arrays — past the limit, which the transcode reaches
    // at roughly 49 array levels (two message levels each, ADR-0014
    // decision 12).
    let mut element = String::from("N");
    for _ in 0..60 {
        element = format!("[{element}; 1]");
    }
    let file = dir.write(
        "deep.typl",
        &format!("package veh.deep\ntype N : integer [0..1]\nstruct S {{\n  f : {element}\n}}\n"),
    );
    let out = TempDir::new("build-deep-out");

    let (code, stderr) = ridlc(&[
        "build".as_ref(),
        file.as_os_str(),
        "--out-dir".as_ref(),
        out.path().as_os_str(),
        "--emit".as_ref(),
        "ir-json,ir-text,ir-binary".as_ref(),
    ]);
    assert_eq!(
        code, 1,
        "a failed serialization must exit 1, stderr:\n{stderr}"
    );
    assert!(
        stderr.contains("recursion limit"),
        "the diagnostic must name the known cause, got:\n{stderr}"
    );
    // Exactly one failed encoding, naming its own artifact: prototext keeps
    // the transcode, JSON no longer has one (ADR-0014 decision 14).
    assert!(
        stderr.contains("prototext"),
        "the prototext emit must report its own failure, got:\n{stderr}"
    );
    assert!(
        !stderr.contains("canonical protobuf JSON"),
        "the JSON emit has no nesting limit and must not report, got:\n{stderr}"
    );
    assert!(
        !out.path().join("deep.ir.txtpb").exists(),
        "a failed prototext serialization must write no artifact"
    );
    assert!(
        out.path().join("deep.ir.binpb").is_file(),
        "the binary emit has no recursion limit and still writes"
    );
    // The JSON artifact is written and reads back — the depth that used to
    // fail this emit now round-trips. (The binary artifact is not the
    // comparator here: prost's own decoder enforces its recursion limit, so
    // `from_binary` refuses this depth even though the encoder wrote it.)
    let json = std::fs::read_to_string(out.path().join("deep.ir.json"))
        .expect("the JSON emit has no nesting limit and still writes");
    let decoded = ridl_ir::v2::from_json(&json).expect("the deep JSON artifact parses");
    assert_eq!(decoded.name, "veh.deep");
}

/// A workspace build emits every member package's artifacts.
#[test]
fn build_workspace_emits_every_member() {
    let dir = TempDir::new("build-ws");
    dir.write("ridl.toml", "[workspace]\nmembers = [\"a\", \"b\"]\n");
    dir.write(
        "a/ridl.toml",
        "[package]\nname = \"veh.a\"\nversion = \"1.0.0\"\n",
    );
    dir.write("a/a.typl", "package veh.a\ntype A: m\n");
    dir.write(
        "b/ridl.toml",
        "[package]\nname = \"veh.b\"\nversion = \"1.0.0\"\n",
    );
    dir.write("b/b.typl", "package veh.b\ntype B: s\n");
    let out = TempDir::new("build-ws-out");

    let (code, stderr) = ridlc(&[
        "build".as_ref(),
        dir.path().as_os_str(),
        "--out-dir".as_ref(),
        out.path().as_os_str(),
    ]);
    assert_eq!(code, 0, "a clean workspace must exit 0, stderr:\n{stderr}");
    assert!(
        out.path().join("veh.a.rs").exists(),
        "member veh.a must be emitted"
    );
    assert!(
        out.path().join("veh.b.rs").exists(),
        "member veh.b must be emitted"
    );
}

/// A workspace that names a standard type gets the standard artifact beside
/// its packages, for each selected emit kind. The corpus entry is used rather
/// than a fixture because it is the same input the compile proofs use.
#[test]
fn build_emits_the_standard_package_when_referenced() {
    let out = TempDir::new("emits-std-out");

    let (code, stderr) = ridlc(&[
        "build".as_ref(),
        "tests/corpus/veh-cluster".as_ref(),
        "--out-dir".as_ref(),
        out.path().as_os_str(),
        "--emit".as_ref(),
        "typescript,rust".as_ref(),
    ]);
    assert_eq!(code, 0, "the corpus entry must exit 0, stderr:\n{stderr}");
    assert!(
        out.path().join("ridl.std.rs").is_file(),
        "the Rust standard artifact must be written beside the packages",
    );
    assert!(
        out.path().join("ridl.std.ts").is_file(),
        "the TypeScript standard artifact must be written beside the packages",
    );
}

/// A workspace naming no standard type gets no standard artifact. This is the
/// only guard against a detection rule that reports every package: without it,
/// "always emit" would pass the test above.
#[test]
fn build_omits_the_standard_package_when_unreferenced() {
    let dir = TempDir::new("omits-std");
    dir.write("pkg/ridl.toml", PACKAGE_MANIFEST);
    dir.write(
        "pkg/counter.typl",
        "package veh.common\ntype Counter : integer [0..65535]\n",
    );
    let out = TempDir::new("omits-std-out");

    let (code, stderr) = ridlc(&[
        "build".as_ref(),
        dir.path().join("pkg").as_os_str(),
        "--out-dir".as_ref(),
        out.path().as_os_str(),
        "--emit".as_ref(),
        "rust".as_ref(),
    ]);
    assert_eq!(code, 0, "a clean package must exit 0, stderr:\n{stderr}");
    assert!(
        out.path().join("veh.common.rs").is_file(),
        "the package itself is still emitted",
    );
    assert!(
        !out.path().join("ridl.std.rs").exists(),
        "no standard artifact for a workspace that references none",
    );
}

/// `check --frozen` on a package with a remote import but no `ridl.lock` fails
/// with MANI-103 and never touches the network (a frozen build never fetches).
#[test]
fn frozen_without_lockfile_is_mani_103() {
    let dir = TempDir::new("frozen");
    dir.write(
        "pkg/ridl.toml",
        "[package]\nname = \"veh.common\"\nversion = \"1.0.0\"\n\n[imports]\n\"other.dep\" = \"https://registry.example.com/other/dep@v1.0.0\"\n",
    );
    dir.write("pkg/speed.typl", SPEED_SOURCE);

    let (code, stderr) = ridlc(&[
        "check".as_ref(),
        dir.path().join("pkg").as_os_str(),
        "--frozen".as_ref(),
    ]);
    assert_eq!(code, 1, "a missing lockfile under --frozen must exit 1");
    assert!(
        stderr.contains("MANI-103"),
        "the missing lockfile entry must render MANI-103, got:\n{stderr}"
    );
    assert!(
        !dir.path().join("pkg").join("ridl.lock").exists(),
        "a frozen build must never write the lockfile"
    );
}

/// `build --frozen` on a package with a remote import but no `ridl.lock` fails
/// with MANI-103 and writes no artifact: a manifest/lockfile error suppresses
/// code generation exactly like a compile error, because materialization runs
/// before the emit gate (C1).
#[test]
fn frozen_build_without_lockfile_writes_nothing() {
    let dir = TempDir::new("frozen-build");
    dir.write(
        "pkg/ridl.toml",
        "[package]\nname = \"veh.common\"\nversion = \"1.0.0\"\n\n[imports]\n\"other.dep\" = \"https://registry.example.com/other/dep@v1.0.0\"\n",
    );
    dir.write("pkg/speed.typl", SPEED_SOURCE);
    let out = TempDir::new("frozen-build-out");

    let (code, stderr) = ridlc(&[
        "build".as_ref(),
        dir.path().join("pkg").as_os_str(),
        "--out-dir".as_ref(),
        out.path().as_os_str(),
        "--frozen".as_ref(),
    ]);
    assert_eq!(
        code, 1,
        "a missing lockfile under --frozen must exit 1, stderr:\n{stderr}"
    );
    assert!(
        stderr.contains("MANI-103"),
        "the missing lockfile entry must render MANI-103, got:\n{stderr}"
    );
    assert!(
        std::fs::read_dir(out.path())
            .expect("the output directory is readable")
            .next()
            .is_none(),
        "a manifest/lockfile error must write nothing at all, which is what C1 states — not \
         merely no Rust source: the output directory was {:?}",
        std::fs::read_dir(out.path())
            .expect("the output directory is readable")
            .map(|entry| entry.expect("a directory entry is readable").file_name())
            .collect::<Vec<_>>()
    );
    assert!(
        !dir.path().join("pkg").join("ridl.lock").exists(),
        "a frozen build must never write the lockfile"
    );
}

/// `build` on an error-bearing package writes no artifacts and exits 1: code
/// generation over error-bearing IR is skipped, matching `check` (C1). A
/// non-optional recursive struct is TYPL-206; before the build gate it also
/// crashed the backend's Default recursion with a stack overflow, so this
/// fixture proves the build both refuses to emit and does not overflow.
#[test]
fn build_recursive_struct_writes_nothing_and_does_not_overflow() {
    let dir = TempDir::new("build-recursive");
    let file = dir.write(
        "recursive.typl",
        "package veh.common\nstruct S {\n  next : S\n}\n",
    );
    let out = TempDir::new("build-recursive-out");

    // The helper asserts the process exits with a code; a stack overflow would
    // terminate it by signal (no exit code) and fail that assertion here.
    let (code, stderr) = ridlc(&[
        "build".as_ref(),
        file.as_os_str(),
        "--out-dir".as_ref(),
        out.path().as_os_str(),
        "--emit".as_ref(),
        "rust".as_ref(),
        "--emit".as_ref(),
        "ir-json".as_ref(),
    ]);
    assert_eq!(
        code, 1,
        "an error-bearing build must exit 1, stderr:\n{stderr}"
    );
    assert!(
        stderr.contains("TYPL-206"),
        "the recursive struct must render TYPL-206, got:\n{stderr}"
    );
    assert!(
        !out.path().join("recursive.rs").exists(),
        "an error-bearing build must write no Rust artifact"
    );
    assert!(
        !out.path().join("recursive.ir.json").exists(),
        "an error-bearing build must write no ir-json artifact"
    );
}

/// A non-existent entry is an I/O error: exit 2.
#[test]
fn missing_entry_is_io_error() {
    let dir = TempDir::new("missing");
    let (code, _) = ridlc(&[
        "check".as_ref(),
        dir.path().join("does-not-exist.typl").as_os_str(),
    ]);
    assert_eq!(code, 2, "a missing entry is an I/O error, exit 2");
}

/// A malformed `interfaces.lock` beside the sources is RIDL-410, exit 1,
/// reported on the lock file's own line — git conflict markers included
/// (lock design §2, §8; plan decision PD-3).
#[test]
fn check_malformed_interfaces_lock_exits_one_with_ridl_410() {
    let dir = TempDir::new("check-badlock");
    dir.write("ridl.toml", PACKAGE_MANIFEST);
    dir.write("speed.typl", SPEED_SOURCE);
    let lock = dir.write(
        "interfaces.lock",
        "# interfaces.lock — written by ridl lock; do not edit by hand.\n\
         next 3\n\
         <<<<<<< HEAD\n\
         A 1\n\
         =======\n\
         B 1\n\
         >>>>>>> feature\n",
    );
    let (code, stderr) = ridlc(&["check".as_ref(), dir.path().as_os_str()]);
    assert_eq!(
        code, 1,
        "a malformed lock is a diagnostic error, exit 1; stderr:\n{stderr}"
    );
    assert!(
        stderr.contains("error[RIDL-410]: `interfaces.lock` is malformed: line does not parse:"),
        "stderr:\n{stderr}"
    );
    assert!(
        stderr.contains(
            "resolve the conflict or restore the file from version control, then run `ridl lock`"
        ),
        "stderr:\n{stderr}"
    );
    let location = format!("{}:3:1", lock.display());
    assert!(
        stderr.contains(&location),
        "the span is the first conflict marker line, {location}; stderr:\n{stderr}"
    );
}

/// PD-8: a bare `.ridl` file with no manifest reads `interfaces.lock` from
/// the file's own directory, so a malformed one is RIDL-410 there too.
#[test]
fn check_single_file_reads_the_lock_beside_the_file() {
    let dir = TempDir::new("check-file-badlock");
    let file = dir.write("speed.ridl", SPEED_SOURCE);
    dir.write("interfaces.lock", "next 2\nA 1\nA 1\n");
    let (code, stderr) = ridlc(&["check".as_ref(), file.as_os_str()]);
    assert_eq!(code, 1, "stderr:\n{stderr}");
    assert!(
        stderr.contains("error[RIDL-410]: `interfaces.lock` is malformed: number 1 is on two entries: `A` and `A`"),
        "stderr:\n{stderr}"
    );
}

/// A well-formed `interfaces.lock` draws nothing: `check` exits 0.
#[test]
fn check_with_a_well_formed_interfaces_lock_exits_zero() {
    let dir = TempDir::new("check-goodlock");
    dir.write("ridl.toml", PACKAGE_MANIFEST);
    dir.write("speed.typl", SPEED_SOURCE);
    dir.write(
        "interfaces.lock",
        "# interfaces.lock — written by ridl lock; do not edit by hand.\nnext 1\n",
    );
    let (code, stderr) = ridlc(&["check".as_ref(), dir.path().as_os_str()]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert!(!stderr.contains("RIDL-410"), "stderr:\n{stderr}");
}

/// `ridlc --version` reports the binary's own name and version and exits 0
/// (driftsys/ridl#194); before the fix it was an unrecognised argument and
/// exited 2.
#[test]
fn version_flag_exits_zero() {
    let output = Command::new(env!("CARGO_BIN_EXE_ridlc"))
        .arg("--version")
        .output()
        .expect("the ridlc binary must run");
    assert_eq!(
        output.status.code(),
        Some(0),
        "`ridlc --version` must exit 0, stderr:\n{}",
        String::from_utf8_lossy(&output.stderr),
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.trim_start().starts_with("ridlc "),
        "`ridlc --version` must report the binary's own name, got:\n{stdout}"
    );
}

/// A live `interfaces.lock` entry with no declaration is RIDL-409, exit 1,
/// reported on the entry's own line of the lock file and naming `ridl lock`
/// with the unit directory (lock design §4, §8; plan decisions PD-3, PD-4).
#[test]
fn check_orphan_lock_entry_exits_one_with_ridl_409() {
    let dir = TempDir::new("check-orphan");
    dir.write("ridl.toml", PACKAGE_MANIFEST);
    dir.write(
        "hvac.ridl",
        "package veh.common\ntype State: integer [0..1]\ninterface Cabin { signal c : State @[100ms..1s] }\n",
    );
    let lock = dir.write(
        "interfaces.lock",
        "# interfaces.lock — written by ridl lock; do not edit by hand.\n\
         next 3\n\
         Cabin 1\n\
         Legacy 2\n",
    );
    let (code, stderr) = ridlc(&["check".as_ref(), dir.path().as_os_str()]);
    assert_eq!(
        code, 1,
        "an orphan entry is a diagnostic error, exit 1; stderr:\n{stderr}"
    );
    let expected = format!(
        "error[RIDL-409]: `Legacy` is a live entry of `interfaces.lock` with no declaration in \
         the unit: run `ridl lock {} --retire Legacy` to record that the interface is gone",
        dir.path().display()
    );
    assert!(stderr.contains(&expected), "stderr:\n{stderr}");
    let location = format!("{}:4:1", lock.display());
    assert!(
        stderr.contains(&location),
        "the span is the entry's own line, {location}; stderr:\n{stderr}"
    );
}

/// `build --plugin <language>` with no `ridlc-gen-<language>` on `PATH` is an
/// error diagnostic naming the plugin (ADR-0020 decision 9), and — like a
/// compile error — a build that writes nothing: the misspelled plugin does
/// not leave every other artifact behind.
#[test]
fn build_plugin_not_on_path_exits_one_naming_the_plugin_and_writes_nothing() {
    let dir = TempDir::new("build-plugin-missing");
    dir.write("pkg/ridl.toml", PACKAGE_MANIFEST);
    dir.write("pkg/speed.typl", SPEED_SOURCE);
    let out = TempDir::new("build-plugin-missing-out");

    let (code, stderr) = ridlc(&[
        "build".as_ref(),
        dir.path().join("pkg").as_os_str(),
        "--out-dir".as_ref(),
        out.path().as_os_str(),
        "--emit".as_ref(),
        "rust".as_ref(),
        "--plugin".as_ref(),
        "no-such-language-ridl-p3".as_ref(),
    ]);
    assert_eq!(
        code, 1,
        "a plugin that cannot be found is an error, stderr:\n{stderr}"
    );
    assert!(
        stderr.contains("plugin `ridlc-gen-no-such-language-ridl-p3` not found"),
        "the error names the plugin, stderr:\n{stderr}"
    );
    assert!(
        !out.path().join("veh.common.rs").exists(),
        "no artifact is written when a plugin cannot be found"
    );
}

/// A `--plugin` value that is not `<language>` or `<language>=<path>` is a
/// usage error, exit 2, before anything is compiled.
#[test]
fn build_plugin_with_a_malformed_value_is_a_usage_error() {
    let dir = TempDir::new("build-plugin-usage");
    let file = dir.write("speed.typl", SPEED_SOURCE);
    let out = TempDir::new("build-plugin-usage-out");
    let (code, stderr) = ridlc(&[
        "build".as_ref(),
        file.as_os_str(),
        "--out-dir".as_ref(),
        out.path().as_os_str(),
        "--plugin".as_ref(),
        "=/nowhere".as_ref(),
    ]);
    assert_eq!(
        code, 2,
        "a malformed --plugin value is a usage error, stderr:\n{stderr}"
    );
    assert!(stderr.contains("<language>=<path>"), "stderr:\n{stderr}");
}

/// `build --plugin <language>=<path>` runs the executable at `<path>` and
/// writes the files its response carries under `--out-dir`, beside the
/// in-tree emits, from the same request — here a shell script standing in
/// for a plugin, answering with one file whose content names the artifact
/// base it was given. Unix only, for the script.
#[cfg(unix)]
#[test]
fn build_plugin_by_path_writes_the_files_the_response_carries() {
    use std::os::unix::fs::PermissionsExt as _;

    let dir = TempDir::new("build-plugin-path");
    dir.write("pkg/ridl.toml", PACKAGE_MANIFEST);
    dir.write("pkg/speed.typl", SPEED_SOURCE);
    // The script reads the request, keeps only its `artifactBase` line, and
    // answers with a nested path so the host's directory creation is seen.
    let script = dir.write(
        "ridlc-gen-echo",
        r#"#!/bin/sh
base=$(grep '"artifactBase"' | sed 's/.*: "\(.*\)".*/\1/')
printf '{"files": [{"path": "echo/%s.txt", "text": "base=%s\\n"}], "diagnostics": []}\n' "$base" "$base"
"#,
    );
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let out = TempDir::new("build-plugin-path-out");

    let (code, stderr) = ridlc(&[
        "build".as_ref(),
        dir.path().join("pkg").as_os_str(),
        "--out-dir".as_ref(),
        out.path().as_os_str(),
        "--emit".as_ref(),
        "rust".as_ref(),
        "--plugin".as_ref(),
        format!("echo={}", script.display()).as_ref(),
    ]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert!(
        out.path().join("veh.common.rs").exists(),
        "the in-tree emit is written too"
    );
    let echoed = std::fs::read_to_string(out.path().join("echo").join("veh.common.txt"))
        .expect("the plugin's file is written under --out-dir, directories created");
    assert_eq!(echoed, "base=veh.common\n");
}

/// The `Catalog.hash` that `ridlc build --emit codegen-model` writes for a
/// package with cross-package references is
/// `ridl_ir::catalog_hash::catalog_hash` over that package and the other
/// packages of the build. The build passes every package, the hashed one
/// included, as `others`; the hash must be the one computed without that
/// copy (ADR-0014 decision 15).
#[test]
fn build_writes_the_catalog_hash_over_the_other_packages_of_the_build() {
    let entry = Path::new("tests/corpus/veh-cluster");
    let out = TempDir::new("catalog-hash-out");
    let (code, stderr) = ridlc(&[
        "build".as_ref(),
        entry.as_os_str(),
        "--out-dir".as_ref(),
        out.path().as_os_str(),
        "--emit".as_ref(),
        "codegen-model".as_ref(),
    ]);
    assert_eq!(code, 0, "the corpus entry must exit 0, stderr:\n{stderr}");
    let json = std::fs::read_to_string(out.path().join("veh.cluster.codegen.json"))
        .expect("codegen-model writes <pkg-name>.codegen.json");
    let model = ridl_ir::codegen::from_json(&json).expect("the model is canonical JSON");
    let written = model.catalog.expect("a catalog").hash;

    let mut db = ridl_core::RidlDatabase::default();
    let output = ridlc::compile_workspace(&mut db, entry).expect("the corpus entry loads");
    let cluster = output
        .checked
        .iter()
        .map(|checked| &checked.ir)
        .find(|ir| ir.name == "veh.cluster")
        .expect("the entry declares veh.cluster");
    let scope: Vec<&ridl_ir::v2::Package> = output
        .checked
        .iter()
        .map(|checked| &checked.ir)
        .chain(std::iter::once(&output.std_ir))
        .collect();
    let expected = ridl_ir::catalog_hash::catalog_hash("veh.cluster", &scope);
    assert_eq!(written, expected.to_vec());
    // The interfaces reach `veh.common`, so the scope is part of the hash.
    assert_ne!(
        expected,
        ridl_ir::catalog_hash::catalog_hash("veh.cluster", &[cluster]),
        "veh.cluster's interfaces reach a declaration of veh.common"
    );
}

/// A `--deployment` value that no deployment carries is a bad flag value:
/// exit 2, and the message names the known deployments (ADR-0010
/// decision 1).
#[test]
fn build_with_an_unknown_deployment_exits_two_and_names_the_known_ones() {
    let out = TempDir::new("unknown-deployment-out");
    let (code, stderr) = ridlc(&[
        "build".as_ref(),
        "../../examples/cabin".as_ref(),
        "--out-dir".as_ref(),
        out.path().as_os_str(),
        "--deployment".as_ref(),
        "Nope".as_ref(),
    ]);
    assert_eq!(code, 2, "stderr:\n{stderr}");
    assert!(stderr.contains("Bench"), "stderr:\n{stderr}");
}

/// Runs `ridlc build <entry> --out-dir <out> --plugin dump=<script> <extra>`
/// where the script stands in for a plugin: it saves each request it is given
/// under `requests/` and answers with no files. Returns the parsed requests,
/// the exit code and stderr. Unix only, for the script.
#[cfg(unix)]
fn build_dumping_requests(entry: &Path, extra: &[&str]) -> (Vec<serde_json::Value>, i32, String) {
    use std::os::unix::fs::PermissionsExt as _;

    let dir = TempDir::new("dump-requests");
    let requests = dir.path().join("requests");
    std::fs::create_dir_all(&requests).unwrap();
    let script = dir.write(
        "ridlc-gen-dump",
        &format!(
            "#!/bin/sh\ncat > '{}'/$$.json\n\
             printf '{{\"files\": [], \"diagnostics\": []}}\\n'\n",
            requests.display()
        ),
    );
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let out = TempDir::new("dump-requests-out");
    let mut args: Vec<std::ffi::OsString> = vec![
        "build".into(),
        entry.into(),
        "--out-dir".into(),
        out.path().into(),
        "--emit".into(),
        "codegen-model".into(),
        "--plugin".into(),
        format!("dump={}", script.display()).into(),
    ];
    args.extend(extra.iter().map(Into::into));
    let args: Vec<&std::ffi::OsStr> = args.iter().map(AsRef::as_ref).collect();
    let (code, stderr) = ridlc(&args);
    let parsed = std::fs::read_dir(&requests)
        .unwrap()
        .map(|file| {
            let text = std::fs::read_to_string(file.unwrap().path()).unwrap();
            serde_json::from_str(&text).expect("a request is JSON")
        })
        .collect();
    (parsed, code, stderr)
}

/// (driftsys/ridl#760) The manifest's `[codegen] header-file` text, and the
/// per-package `@generated` marker, reach a process plugin's request on its
/// standard input, each without a comment prefix. The in-process path was
/// tested; the process path was not, so a change that filled the two fields
/// only for an in-tree backend would have passed. Unix only, for the script.
#[cfg(unix)]
#[test]
fn a_plugin_receives_the_header_and_the_marker_in_its_request() {
    let dir = TempDir::new("plugin-header");
    dir.write(
        "ridl.toml",
        "[package]\nname = \"acme.demo\"\nversion = \"1.0.0\"\n\n\
         [codegen]\nheader-file = \"H.txt\"\n",
    );
    dir.write("H.txt", "Copyright Acme\n");
    dir.write(
        "demo.typl",
        "package acme.demo\n\n/// Vehicle speed over ground\n\
         type Speed : km/h [0.0..250.0 step 0.5]\n",
    );

    let (requests, code, stderr) = build_dumping_requests(dir.path(), &[]);

    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert_eq!(requests.len(), 1, "one package, one request");
    let request = &requests[0];
    // Both fields carry the text without a comment prefix: a plugin composes
    // the preamble in the comment syntax of the language it emits (ADR-0020
    // decision 7), so `ridlc` must not prefix them here.
    assert_eq!(
        request["header"].as_str(),
        Some("Copyright Acme"),
        "the request carries the normalised header: {request}"
    );
    assert_eq!(
        request["generatedMarker"].as_str(),
        Some("@generated by ridl from package acme.demo. Do not edit."),
        "the request carries the package's own marker: {request}"
    );
}

/// A plugin receives the options of its own `[backend.<name>]` table and no
/// other: the fixture's manifest has tables for `rust` and `kotlin`, so a
/// plugin started as `kotlin` is handed `encodings=proto3,flatbuffers` and one
/// started as `swift` is handed none. The `kotlin` list is not in alphabetical
/// order, so the value also pins that the names keep their manifest order from
/// the manifest parser to the plugin's request. Unix only, for the scripts.
#[cfg(unix)]
#[test]
fn a_plugin_receives_its_own_backend_table() {
    use std::os::unix::fs::PermissionsExt as _;

    let dir = TempDir::new("plugin-own-table");
    let requests = dir.path().join("requests");
    std::fs::create_dir_all(&requests).unwrap();
    let mut args: Vec<std::ffi::OsString> = Vec::new();
    for language in ["kotlin", "swift"] {
        let script = dir.write(
            &format!("ridlc-gen-{language}"),
            &format!(
                "#!/bin/sh\ncat > '{}'/{language}.json\n\
                 printf '{{\"files\": [], \"diagnostics\": []}}\\n'\n",
                requests.display()
            ),
        );
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        args.push("--plugin".into());
        args.push(format!("{language}={}", script.display()).into());
    }
    let out = TempDir::new("plugin-own-table-out");
    let entry = Path::new("tests/fixtures/backend-tables");
    let mut full: Vec<&std::ffi::OsStr> = vec![
        "build".as_ref(),
        entry.as_os_str(),
        "--out-dir".as_ref(),
        out.path().as_os_str(),
        "--emit".as_ref(),
        "codegen-model".as_ref(),
    ];
    full.extend(args.iter().map(|arg| arg.as_os_str()));
    let (code, stderr) = ridlc(&full);
    assert_eq!(code, 0, "stderr:\n{stderr}");

    let read = |language: &str| -> serde_json::Value {
        let text = std::fs::read_to_string(requests.join(format!("{language}.json")))
            .expect("the plugin was run");
        serde_json::from_str(&text).expect("a request is JSON")
    };
    // The value joins the table's names in manifest order, not sorted.
    assert_eq!(
        read("kotlin")["options"],
        serde_json::json!([{"key": "encodings", "value": "proto3,flatbuffers"}])
    );
    assert!(
        read("swift")
            .get("options")
            .is_none_or(|options| options.as_array().is_some_and(Vec::is_empty)),
        "a plugin with no table is handed no option"
    );
}

/// An in-tree emit receives the options of its own `[backend.<name>]` table.
/// The codegen model backend takes no option, so a `[backend.codegen-model]`
/// table with an `encodings` list makes `--emit codegen-model` fail naming the
/// option; the same build without `--emit codegen-model` is not affected.
#[test]
fn an_in_tree_emit_receives_its_own_backend_table() {
    let entry = Path::new("tests/fixtures/backend-table-model");
    let out = TempDir::new("in-tree-own-table");
    let (code, stderr) = ridlc(&[
        "build".as_ref(),
        entry.as_os_str(),
        "--out-dir".as_ref(),
        out.path().as_os_str(),
        "--emit".as_ref(),
        "codegen-model".as_ref(),
    ]);
    assert_eq!(code, 1, "stderr:\n{stderr}");
    assert!(stderr.contains("encodings"), "stderr:\n{stderr}");

    let out = TempDir::new("in-tree-other-table");
    let (code, stderr) = ridlc(&[
        "build".as_ref(),
        entry.as_os_str(),
        "--out-dir".as_ref(),
        out.path().as_os_str(),
        "--emit".as_ref(),
        "proto".as_ref(),
    ]);
    assert_eq!(
        code, 0,
        "an emit with no table is handed no option, stderr:\n{stderr}"
    );
}

/// Every request a build hands a plugin carries the selected deployment,
/// whichever package the request is run for. Three cases: one deployment in
/// the workspace and no flag, a flag that names one of two, and two
/// deployments with no flag, which carries none.
#[cfg(unix)]
#[test]
fn build_hands_every_plugin_request_the_selected_deployment() {
    let (requests, code, stderr) = build_dumping_requests(Path::new("../../examples/cabin"), &[]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert!(!requests.is_empty());
    for request in &requests {
        assert_eq!(
            request["deployment"]["name"], "Bench",
            "{}",
            request["artifactBase"]
        );
    }

    let (requests, code, stderr) = build_dumping_requests(
        Path::new("tests/corpus/rsdl-appendix-a"),
        &["--deployment", "Production"],
    );
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert!(!requests.is_empty());
    for request in &requests {
        assert_eq!(
            request["deployment"]["name"], "Production",
            "{}",
            request["artifactBase"]
        );
    }

    let (requests, code, stderr) =
        build_dumping_requests(Path::new("tests/corpus/rsdl-appendix-a"), &[]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert!(!requests.is_empty());
    for request in &requests {
        assert!(
            request.get("deployment").is_none(),
            "{}",
            request["artifactBase"]
        );
    }
}

/// A workspace with no system cannot name a deployment: exit 2, and the
/// message says why. No output directory is created.
#[test]
fn build_with_a_deployment_flag_and_no_system_exits_two_and_says_why() {
    let out = TempDir::new("no-system-deployment-out");
    let fresh = out.path().join("fresh");
    let (code, stderr) = ridlc(&[
        "build".as_ref(),
        "tests/corpus/veh-common".as_ref(),
        "--out-dir".as_ref(),
        fresh.as_os_str(),
        "--deployment".as_ref(),
        "X".as_ref(),
    ]);
    assert_eq!(code, 2, "stderr:\n{stderr}");
    assert!(
        stderr.contains("the workspace declares no system, so no deployment can be named"),
        "stderr:\n{stderr}"
    );
    assert!(!fresh.exists(), "a refused build creates no directory");
}

/// A deployment that an RSDL-7xx error dropped is declared in the source, so
/// it is not an unknown name: the build reports the error, exits 1 and writes
/// nothing.
#[test]
fn build_with_the_flag_naming_a_dropped_deployment_reports_the_rsdl_error() {
    let dir = placement_workspace("system-dropped-flag", "system Vehicle { Lane, Panel }");
    let out = TempDir::new("system-dropped-flag-out");
    let fresh = out.path().join("fresh");
    let (code, stderr) = ridlc(&[
        "build".as_ref(),
        dir.path().as_os_str(),
        "--out-dir".as_ref(),
        fresh.as_os_str(),
        "--deployment".as_ref(),
        "Bad".as_ref(),
    ]);
    assert_eq!(code, 1, "stderr:\n{stderr}");
    assert!(stderr.contains("error[RSDL-701]"), "stderr:\n{stderr}");
    assert!(
        !stderr.contains("no deployment named"),
        "the name is declared, stderr:\n{stderr}"
    );
    assert!(!fresh.exists(), "nothing is written");
}

/// A workspace that declares two deployments carries none in its requests,
/// even when an `RSDL-7xx` error dropped one of them from the lowered system:
/// the count that decides "exactly one deployment" is the count the source
/// declares. The build still writes what the error does not block, and exits 1
/// (rsdl reference §13).
#[cfg(unix)]
#[test]
fn build_carries_no_deployment_when_two_are_declared_and_one_is_dropped() {
    let dir = placement_workspace("two-declared-one-dropped", "system Vehicle { Lane, Panel }");
    let (requests, code, stderr) = build_dumping_requests(dir.path(), &[]);
    assert_eq!(code, 1, "stderr:\n{stderr}");
    assert!(stderr.contains("error[RSDL-701]"), "stderr:\n{stderr}");
    assert!(!requests.is_empty(), "the error blocks no package");
    for request in &requests {
        assert!(
            request.get("deployment").is_none(),
            "two deployments are declared, so none is carried: {}",
            request["artifactBase"]
        );
    }
}

/// An unknown `--deployment` name in a workspace that also has an `RSDL-7xx`
/// error on another deployment: the error takes precedence, so the build exits
/// 1 reporting it and never calls the name a bad flag value.
#[test]
fn build_with_an_unknown_name_and_an_rsdl_error_reports_the_error() {
    let dir = placement_workspace("unknown-and-dropped", "system Vehicle { Lane, Panel }");
    let out = TempDir::new("unknown-and-dropped-out");
    let fresh = out.path().join("fresh");
    let (code, stderr) = ridlc(&[
        "build".as_ref(),
        dir.path().as_os_str(),
        "--out-dir".as_ref(),
        fresh.as_os_str(),
        "--deployment".as_ref(),
        "Nope".as_ref(),
    ]);
    assert_eq!(code, 1, "stderr:\n{stderr}");
    assert!(stderr.contains("error[RSDL-701]"), "stderr:\n{stderr}");
    assert!(
        !stderr.contains("no deployment named"),
        "the error takes precedence, stderr:\n{stderr}"
    );
    assert!(!fresh.exists(), "nothing is written");
}

/// A `--deployment` typo does not discard the diagnostics the compile already
/// drew: every other post-compile failure of `run_build_with` keeps them.
#[test]
fn build_with_an_unknown_deployment_keeps_the_diagnostics_it_drew() {
    let out = TempDir::new("unknown-keeps-diagnostics-out");
    let cabin: &std::ffi::OsStr = "../../examples/cabin".as_ref();
    let clean = out.path().join("clean");
    let (code, without) = ridlc(&[
        "build".as_ref(),
        cabin,
        "--out-dir".as_ref(),
        clean.as_os_str(),
    ]);
    assert_eq!(code, 0, "stderr:\n{without}");
    let expected = without.matches("TYPL-406").count();
    assert!(expected > 0, "the example draws doc warnings:\n{without}");

    let named = out.path().join("named");
    let (code, with) = ridlc(&[
        "build".as_ref(),
        cabin,
        "--out-dir".as_ref(),
        named.as_os_str(),
        "--deployment".as_ref(),
        "Nope".as_ref(),
    ]);
    assert_eq!(code, 2, "stderr:\n{with}");
    assert!(
        with.contains("no deployment named `Nope`"),
        "stderr:\n{with}"
    );
    assert_eq!(
        with.matches("TYPL-406").count(),
        expected,
        "the bad flag value keeps the diagnostics:\nwith:\n{with}\nwithout:\n{without}"
    );
}

/// Every region of the section a plugin is handed carries its catalog's
/// 32-byte hash, which is 44 characters of base64 in the JSON. A plugin keys a
/// region's layout on that hash, so an empty one is useless to it.
#[cfg(unix)]
#[test]
fn build_hands_a_plugin_the_catalog_hash_of_every_region() {
    let (requests, code, stderr) = build_dumping_requests(Path::new("../../examples/cabin"), &[]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert!(!requests.is_empty());
    for request in &requests {
        let regions = request["deployment"]["regions"]
            .as_array()
            .expect("the section carries its regions");
        assert!(!regions.is_empty(), "{}", request["artifactBase"]);
        for region in regions {
            let hash = region["hash"].as_str().unwrap_or_default();
            assert_eq!(
                hash.len(),
                44,
                "32 bytes of base64 for `{}`",
                region["catalog"]
            );
        }
    }
}

/// Every request of one build carries the same section, the `ridl.std` request
/// included (`docs/design/codegen-plugins.md`, the deployment section).
#[cfg(unix)]
#[test]
fn the_standard_packages_request_carries_the_same_deployment() {
    let dir = TempDir::new("std-request-deployment");
    dir.write(
        "ridl.toml",
        "[package]\nname = \"veh.demo\"\nversion = \"1.0.0\"\n",
    );
    dir.write(
        "lane.ridl",
        "package veh.demo\n\n\
         interface LaneAssist {\n  command choose(id: Uuid) @[..50ms]\n}\n\n\
         service LaneService : LaneAssist\n",
    );
    dir.write(
        "topology.rsdl",
        "package veh.demo\n\n\
         component Lane { offers veh.demo.LaneService }\n\
         component Panel { requires LaneAssist }\n\
         system Vehicle { Lane, Panel }\n\
         deployment Good for Vehicle { machine A { Lane, Panel } }\n",
    );
    let (requests, code, stderr) = build_dumping_requests(dir.path(), &[]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    let standard = requests
        .iter()
        .find(|request| request["artifactBase"] == "ridl.std")
        .expect("the catalog reaches `ridl.std`, so a plugin is run for it");
    assert_eq!(standard["deployment"]["name"], "Good");
    for request in &requests {
        assert_eq!(
            request["deployment"], standard["deployment"],
            "{}",
            request["artifactBase"]
        );
    }
}

/// A build with no emit and no plugin lowers the system because
/// `--deployment` was given: the selection needs the lowered system, and
/// nothing else in such a build asks for it. Both commands always pass an
/// emit, so this is the library call's contract.
#[test]
fn a_build_with_no_emit_and_a_deployment_name_still_lowers_the_system() {
    let out = TempDir::new("no-emit-deployment-out");
    let run = ridlc::run_build_with(
        Path::new("../../examples/cabin"),
        out.path(),
        &[],
        &[],
        std::time::Duration::from_secs(ridlc::plugin::DEFAULT_TIMEOUT_SECONDS),
        ridl_core::Frozen::No,
        ridlc::ApplyLints::Yes,
        Some("Bench"),
        &std::collections::BTreeMap::new(),
    )
    .expect("the build runs");
    assert!(!run.usage_error, "`Bench` is a declared deployment");
    assert!(!run.has_error(), "the example is clean");
}

/// A workspace that declares a `system` and no `deployment` block cannot name
/// a deployment either, and the message says which of the two reasons it is:
/// the system is there, the deployment is not. Telling the reader that the
/// workspace declares no system would send them to the wrong file.
#[test]
fn build_with_a_deployment_flag_and_a_system_with_no_deployment_says_which() {
    let dir = TempDir::new("no-deployment-block");
    dir.write(
        "ridl.toml",
        "[package]\nname = \"veh.demo\"\nversion = \"1.0.0\"\n",
    );
    dir.write(
        "lane.ridl",
        "package veh.demo\n\ntype Flag: boolean\n\n\
         interface LaneAssist {\n  signal active: Flag @[100ms..1s]\n}\n\n\
         service LaneService : LaneAssist\n",
    );
    dir.write(
        "topology.rsdl",
        "package veh.demo\n\n\
         component Lane { offers veh.demo.LaneService }\n\
         component Panel { requires LaneAssist }\n\
         system Vehicle { Lane, Panel }\n",
    );
    let out = TempDir::new("no-deployment-block-out");
    let fresh = out.path().join("fresh");
    let (code, stderr) = ridlc(&[
        "build".as_ref(),
        dir.path().as_os_str(),
        "--out-dir".as_ref(),
        fresh.as_os_str(),
        "--deployment".as_ref(),
        "X".as_ref(),
    ]);
    assert_eq!(code, 2, "stderr:\n{stderr}");
    assert!(
        stderr.contains("the system declares no deployment, so no deployment can be named"),
        "stderr:\n{stderr}"
    );
    assert!(
        !stderr.contains("declares no system"),
        "the system is declared, stderr:\n{stderr}"
    );
    assert!(!fresh.exists(), "a refused build creates no directory");
}

/// `ridlc` reads no baseline (ADR-0008 decisions 9 and 14): with a published
/// chain under `.ridl/baseline/` and a compatible change on top of it, the
/// descriptor `ridlc build` writes lists no earlier catalog. The `ridl`
/// facade is what computes the list.
#[test]
fn ridlc_build_reads_no_baseline() {
    const MANIFEST: &str = "[package]\nname = \"veh.cluster\"\nversion = \"1.0.0\"\n";
    const BASE: &str = "package veh.cluster
type Speed: km/h [0.0..250.0 step 0.5]
type DoorState: integer [0..1]
interface VehicleStatus {
  signal currentSpeed: Speed @10ms
  event doorOpened: DoorState @[100ms..1s]
}
";
    const APPENDED: &str = "package veh.cluster
type Speed: km/h [0.0..250.0 step 0.5]
type DoorState: integer [0..1]
interface VehicleStatus {
  signal currentSpeed: Speed @10ms
  event doorOpened: DoorState @[100ms..1s]
  event doorClosed: DoorState @[100ms..1s]
}
";
    let dir = TempDir::new("reads-no-baseline");
    let before = TempDir::new("reads-no-baseline-before");
    let out = TempDir::new("reads-no-baseline-out");
    dir.write("ridl.toml", MANIFEST);
    dir.write("cluster.ridl", BASE);
    // The chain `ridl baseline` would publish: the snapshot, and the history
    // file holding the catalog's hash.
    let baseline = dir.path().join(".ridl").join("baseline");
    for (emit, target) in [("ir-json", baseline.as_path()), ("catalog", before.path())] {
        let (code, stderr) = ridlc(&[
            "build".as_ref(),
            dir.path().as_os_str(),
            "--out-dir".as_ref(),
            target.as_os_str(),
            "--emit".as_ref(),
            emit.as_ref(),
        ]);
        assert_eq!(code, 0, "stderr:\n{stderr}");
    }
    let mut hash = [0u8; 32];
    hash.copy_from_slice(&descriptor_hash(before.path(), "veh.cluster"));
    let history = ridl_core::catalog_history::CatalogHistory { hashes: vec![hash] };
    std::fs::write(
        baseline.join(format!(
            "veh.cluster{}",
            ridl_core::catalog_history::FILE_SUFFIX
        )),
        history.render(),
    )
    .expect("write the history");

    dir.write("cluster.ridl", APPENDED);
    let (code, stderr) = ridlc(&[
        "build".as_ref(),
        dir.path().as_os_str(),
        "--out-dir".as_ref(),
        out.path().as_os_str(),
        "--emit".as_ref(),
        "catalog".as_ref(),
    ]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    let bytes = std::fs::read(
        out.path()
            .join(format!("veh.cluster{}", ridl_descriptor::FILE_SUFFIX)),
    )
    .expect("the descriptor is written");
    let descriptor = ridl_descriptor::verify(&bytes).expect("the descriptor verifies");
    let compatible: Vec<Vec<u8>> = descriptor
        .compatible()
        .expect("the field reads")
        .map(|earlier| {
            earlier
                .iter()
                .map(|entry| entry.unwrap().hash().unwrap().to_vec())
                .collect()
        })
        .unwrap_or_default();
    assert_eq!(compatible, Vec::<Vec<u8>>::new());
}

/// The `link-encodings` fixture: a topology whose deployment `Bench` has one
/// same-machine link (`Panel -> Lane`) and one different-machine link
/// (`Telemetry -> Klaxon`, the `requires` on line 6 of `topology.rsdl`), and
/// whose deployment `Lab` places everything on one machine.
const LINK_ENCODINGS_FIXTURE: &str = "tests/fixtures/link-encodings";

/// The fixture's own manifest, as the fixture directory holds it.
const LINK_ENCODINGS_MANIFEST: &str = "[package]\nname = \"veh.bench\"\nversion = \"1.0.0\"\n\n\
                                       [backend.rust]\nencodings = [\"flatbuffers\"]\n\n\
                                       [lints]\nmissing-docs = \"allow\"\n";

/// The fixture's manifest without its `[backend.rust]` table.
const LINK_ENCODINGS_TYPES_ONLY: &str = "[package]\nname = \"veh.bench\"\nversion = \"1.0.0\"\n\n\
                                         [lints]\nmissing-docs = \"allow\"\n";

/// The `link-encodings` fixture copied into a temp dir, with `manifest` as its
/// `ridl.toml` and, when given, `topology` as its `topology.rsdl`.
fn link_encodings_workspace(label: &str, manifest: &str, topology: Option<&str>) -> TempDir {
    let dir = TempDir::new(label);
    let fixture = Path::new(LINK_ENCODINGS_FIXTURE);
    for name in ["lane.ridl", "topology.rsdl"] {
        let text = std::fs::read_to_string(fixture.join(name)).expect("the fixture file reads");
        dir.write(name, &text);
    }
    dir.write("ridl.toml", manifest);
    if let Some(topology) = topology {
        dir.write("topology.rsdl", topology);
    }
    dir
}

/// `ridlc build <entry> --out-dir <out> --emit rust`, with `--deployment
/// <name>` when given.
fn build_rust(entry: &Path, out: &Path, deployment: Option<&str>) -> (i32, String) {
    let mut args: Vec<&std::ffi::OsStr> = vec![
        "build".as_ref(),
        entry.as_os_str(),
        "--out-dir".as_ref(),
        out.as_os_str(),
        "--emit".as_ref(),
        "rust".as_ref(),
    ];
    if let Some(name) = deployment {
        args.push("--deployment".as_ref());
        args.push(name.as_ref());
    }
    ridlc(&args)
}

/// A build whose selected deployment has one link across machines, which
/// carries `proto3`, and a `[backend.rust]` table that names only
/// `flatbuffers`: exactly one RSDL-807, at the consumer's `requires` line.
#[test]
fn a_link_whose_encoding_is_not_emitted_warns_once() {
    let out = TempDir::new("link-encoding-warns");
    let (code, stderr) = build_rust(Path::new(LINK_ENCODINGS_FIXTURE), out.path(), Some("Bench"));
    assert_eq!(
        code, 0,
        "a warning does not fail the build, stderr:\n{stderr}"
    );
    assert_eq!(
        stderr.matches("warning[RSDL-807]").count(),
        1,
        "one link carries an encoding the table does not name, stderr:\n{stderr}"
    );
    assert!(
        stderr.contains("`Telemetry -> Klaxon`")
            && stderr.contains("`Bench`")
            && stderr.contains("carries `proto3`")
            && stderr.contains("`[backend.rust] encodings`"),
        "the message names the link, the deployment, the encoding and the table, got:\n{stderr}"
    );
    assert!(
        stderr.contains("topology.rsdl:6:"),
        "the location is the different-machine `requires` line, got:\n{stderr}"
    );
}

/// A link from a component to itself is compared as any other link: it stays
/// on one machine, carries `flatbuffers`, and a table that names only `proto3`
/// draws one RSDL-807 for it.
#[test]
fn a_link_from_a_component_to_itself_warns_for_its_encoding() {
    let topology = "package veh.bench\n\n\
                    component Lane { offers veh.bench.LaneService requires LaneAssist }\n\n\
                    system Vehicle { Lane }\n\n\
                    deployment Bench for Vehicle {\n  \
                      machine Head { Lane }\n\
                    }\n";
    let manifest = "[package]\nname = \"veh.bench\"\nversion = \"1.0.0\"\n\n\
                    [backend.rust]\nencodings = [\"proto3\"]\n\n\
                    [lints]\nmissing-docs = \"allow\"\n";
    let dir = link_encodings_workspace("link-encoding-own-link", manifest, Some(topology));
    let out = TempDir::new("link-encoding-own-link-out");
    let (code, stderr) = build_rust(dir.path(), out.path(), Some("Bench"));
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert_eq!(
        stderr.matches("warning[RSDL-807]").count(),
        1,
        "the one link of `Lane` carries an encoding the table does not name, stderr:\n{stderr}"
    );
    assert!(
        stderr.contains("`Lane -> Lane`") && stderr.contains("carries `flatbuffers`"),
        "the message names the link and the encoding, got:\n{stderr}"
    );
}

/// The location is the consumer's own `requires` line, not its first: a
/// consumer with two `requires`, of which only the second crosses machines,
/// warns once, at the second line.
#[test]
fn the_location_is_the_links_own_requires_line() {
    let topology = "package veh.bench\n\n\
                    component Lane { offers veh.bench.LaneService }\n\
                    component Klaxon { offers veh.bench.HornService }\n\
                    component Telemetry {\n  \
                      requires LaneAssist\n  \
                      requires Horn\n\
                    }\n\n\
                    system Vehicle { Lane, Klaxon, Telemetry }\n\n\
                    deployment Bench for Vehicle {\n  \
                      machine Head { Klaxon }\n  \
                      machine Body { Lane, Telemetry }\n\
                    }\n";
    let manifest = "[package]\nname = \"veh.bench\"\nversion = \"1.0.0\"\n\n\
                    [backend.rust]\nencodings = [\"flatbuffers\"]\n\n\
                    [lints]\nmissing-docs = \"allow\"\n";
    let dir = link_encodings_workspace("link-encoding-own-line", manifest, Some(topology));
    let out = TempDir::new("link-encoding-own-line-out");
    let (code, stderr) = build_rust(dir.path(), out.path(), Some("Bench"));
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert_eq!(
        stderr.matches("warning[RSDL-807]").count(),
        1,
        "only `Telemetry -> Klaxon` crosses machines, stderr:\n{stderr}"
    );
    assert!(
        stderr.contains("`Telemetry -> Klaxon`") && stderr.contains("topology.rsdl:7:"),
        "the location is the second `requires` line of `Telemetry`, got:\n{stderr}"
    );
    assert!(
        !stderr.contains("topology.rsdl:6:"),
        "the first `requires` line, whose link stays on one machine, draws nothing, got:\n{stderr}"
    );
}

/// A schema emit is independent of the codecs a package carries, and its
/// backend takes no `encodings` option, so RSDL-807 is not compared against
/// its table: `--emit rust --emit proto` draws the one warning for
/// `[backend.rust]` and none for `[backend.proto]`.
#[test]
fn a_schema_emit_draws_no_rsdl_807() {
    let out = TempDir::new("link-encoding-schema-emit");
    let (code, stderr) = ridlc(&[
        "build".as_ref(),
        Path::new(LINK_ENCODINGS_FIXTURE).as_os_str(),
        "--out-dir".as_ref(),
        out.path().as_os_str(),
        "--emit".as_ref(),
        "rust".as_ref(),
        "--emit".as_ref(),
        "proto".as_ref(),
        "--emit".as_ref(),
        "flatbuffers".as_ref(),
        "--emit".as_ref(),
        "typescript".as_ref(),
        "--deployment".as_ref(),
        "Bench".as_ref(),
    ]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert_eq!(
        stderr.matches("warning[RSDL-807]").count(),
        1,
        "only the Rust emit's table is compared, stderr:\n{stderr}"
    );
    assert!(
        stderr.contains("`[backend.rust] encodings`")
            && !stderr.contains("[backend.proto]")
            && !stderr.contains("[backend.flatbuffers]")
            && !stderr.contains("[backend.typescript]"),
        "the warning names the Rust table and no schema or TypeScript table, got:\n{stderr}"
    );
}

/// A deployment whose every link stays on one machine carries `flatbuffers`
/// only, which the table names: no RSDL-807.
#[test]
fn a_same_machine_link_does_not_warn() {
    let out = TempDir::new("link-encoding-same-machine");
    let (code, stderr) = build_rust(Path::new(LINK_ENCODINGS_FIXTURE), out.path(), Some("Lab"));
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert!(
        !stderr.contains("RSDL-807"),
        "a same-machine link carries `flatbuffers`, got:\n{stderr}"
    );
}

/// A manifest with no `[backend.rust]` table is a types-only build: every
/// link of the selected deployment warns, one RSDL-807 per link.
#[test]
fn a_types_only_build_warns_for_every_link() {
    let dir = link_encodings_workspace("link-encoding-types-only", LINK_ENCODINGS_TYPES_ONLY, None);
    let out = TempDir::new("link-encoding-types-only-out");
    let (code, stderr) = build_rust(dir.path(), out.path(), Some("Bench"));
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert_eq!(
        stderr.matches("warning[RSDL-807]").count(),
        2,
        "both links warn, stderr:\n{stderr}"
    );
    assert!(
        stderr.contains("carries `flatbuffers`") && stderr.contains("carries `proto3`"),
        "each link's own encoding is named, got:\n{stderr}"
    );
}

/// A deployment whose placement an RSDL-7xx error blocked draws no RSDL-807,
/// although its links have placed endpoints: the types-only manifest would
/// make each of them warn, and the placement error is what the build reports.
#[test]
fn a_deployment_with_a_placement_error_does_not_warn() {
    let topology = "package veh.bench\n\n\
                    component Lane { offers veh.bench.LaneService }\n\
                    component Klaxon { offers veh.bench.HornService }\n\
                    component Panel { requires LaneAssist }\n\
                    component Telemetry { requires Horn }\n\n\
                    system Vehicle { Lane, Klaxon, Panel, Telemetry }\n\n\
                    deployment Bench for Vehicle {\n\
                    \x20 machine Head { Lane, Klaxon, Panel }\n\
                    \x20 machine Body { Telemetry, Panel }\n\
                    }\n";
    let dir = link_encodings_workspace(
        "link-encoding-placement-error",
        LINK_ENCODINGS_TYPES_ONLY,
        Some(topology),
    );
    let out = TempDir::new("link-encoding-placement-error-out");
    let (code, stderr) = build_rust(dir.path(), out.path(), Some("Bench"));
    assert_eq!(
        code, 1,
        "the placement error fails the build, stderr:\n{stderr}"
    );
    assert!(
        stderr.contains("error[RSDL-706]"),
        "`Panel` is placed twice, got:\n{stderr}"
    );
    assert!(
        !stderr.contains("RSDL-807"),
        "a blocked placement draws no RSDL-807, got:\n{stderr}"
    );
}

/// The lint reads the table of each backend the build emits, not every table
/// of the manifest: a `[backend.kotlin]` table that names `proto3` does not
/// cover a Rust emit whose own table names only `flatbuffers`.
#[test]
fn the_lint_is_compared_against_the_emitted_backends_table() {
    let manifest = "[package]\nname = \"veh.bench\"\nversion = \"1.0.0\"\n\n\
                    [backend.kotlin]\nencodings = [\"proto3\"]\n\n\
                    [backend.rust]\nencodings = [\"flatbuffers\"]\n\n\
                    [lints]\nmissing-docs = \"allow\"\n";
    let dir = link_encodings_workspace("link-encoding-emitted-table", manifest, None);
    let out = TempDir::new("link-encoding-emitted-table-out");
    let (code, stderr) = build_rust(dir.path(), out.path(), Some("Bench"));
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert_eq!(
        stderr.matches("warning[RSDL-807]").count(),
        1,
        "the Rust table is the one compared, stderr:\n{stderr}"
    );
    assert!(
        stderr.contains("`[backend.rust] encodings`") && !stderr.contains("kotlin"),
        "the message names the emitted backend's table, got:\n{stderr}"
    );
    // The Rust table names `flatbuffers`, so the cross-machine `proto3` link
    // warns and the same-machine `flatbuffers` link does not. Compared
    // against the `[backend.kotlin]` list instead, the warning would fall on
    // the other link, with the same count and the same table name.
    assert!(
        stderr.contains("link `Telemetry -> Klaxon` of deployment `Bench` carries `proto3`"),
        "the warning is the cross-machine link's, got:\n{stderr}"
    );
    assert!(
        !stderr.contains("Panel -> Lane"),
        "the same-machine link carries `flatbuffers`, which the Rust table names, got:\n{stderr}"
    );
}

/// `[lints] link-encoding-not-emitted = "allow"` removes the diagnostic;
/// `"deny"` makes it an error that stops the build before any artifact is
/// written (ADR-0024 decision 4).
#[test]
fn allow_silences_it_and_deny_fails_the_build() {
    let manifest = |level: &str| {
        format!(
            "[package]\nname = \"veh.bench\"\nversion = \"1.0.0\"\n\n\
             [backend.rust]\nencodings = [\"flatbuffers\"]\n\n\
             [lints]\nmissing-docs = \"allow\"\nlink-encoding-not-emitted = \"{level}\"\n"
        )
    };

    let dir = link_encodings_workspace("link-encoding-allow", &manifest("allow"), None);
    let out = TempDir::new("link-encoding-allow-out");
    let (code, stderr) = build_rust(dir.path(), out.path(), Some("Bench"));
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert!(
        !stderr.contains("RSDL-807"),
        "`allow` removes the diagnostic, got:\n{stderr}"
    );
    assert!(out.path().join("lib.rs").is_file(), "the crate is written");

    let dir = link_encodings_workspace("link-encoding-deny", &manifest("deny"), None);
    let out = TempDir::new("link-encoding-deny-out");
    let (code, stderr) = build_rust(dir.path(), out.path(), Some("Bench"));
    assert_eq!(code, 1, "`deny` fails the build, stderr:\n{stderr}");
    assert!(
        stderr.contains("error[RSDL-807]"),
        "`deny` renders the diagnostic as an error, got:\n{stderr}"
    );
    assert!(
        !out.path().join("lib.rs").exists(),
        "a build that fails writes no crate root"
    );
}

/// `check` emits nothing, so it has no backend table to compare against: no
/// RSDL-807.
#[test]
fn check_does_not_raise_it() {
    let (code, stderr) = ridlc(&[
        "check".as_ref(),
        Path::new(LINK_ENCODINGS_FIXTURE).as_os_str(),
    ]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert!(
        !stderr.contains("RSDL-807"),
        "`check` does not raise the lint, got:\n{stderr}"
    );
}

/// The fixture declares two deployments, so a build with no `--deployment`
/// selects none: no link is read, and nothing is drawn.
#[test]
fn no_deployment_selected_draws_nothing() {
    let out = TempDir::new("link-encoding-no-deployment");
    let (code, stderr) = build_rust(Path::new(LINK_ENCODINGS_FIXTURE), out.path(), None);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert!(
        !stderr.contains("RSDL-807"),
        "no deployment is selected, got:\n{stderr}"
    );
}

/// The fixture's topology with a directive that allows
/// `link-encoding-not-emitted` on `Telemetry`, the consumer of the link that
/// crosses machines in `Bench` only.
fn topology_allowing_link_encoding() -> String {
    let fixture = Path::new(LINK_ENCODINGS_FIXTURE).join("topology.rsdl");
    let text = std::fs::read_to_string(fixture).expect("the fixture file reads");
    text.replace(
        "component Telemetry { requires Horn }",
        "component Telemetry { requires Horn } // lint: allow link-encoding-not-emitted -- bench",
    )
}

/// A directive that allows `link-encoding-not-emitted` is used by the build
/// that selects the deployment whose link draws it, and by a build that
/// selects the other deployment, which runs the check over every declared
/// deployment for the report; it is not unused where the check does not run:
/// `check` and a build with no deployment selected.
#[test]
fn a_directive_on_the_link_encoding_lint_is_unused_only_where_the_check_ran() {
    let topology = topology_allowing_link_encoding();
    let dir = link_encodings_workspace(
        "link-encoding-directive",
        LINK_ENCODINGS_MANIFEST,
        Some(&topology),
    );

    let (code, stderr) = ridlc(&["check".as_ref(), dir.path().as_os_str()]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert!(
        !stderr.contains("TYPL-411") && !stderr.contains("TYPL-412"),
        "`check` does not run the link-encoding check, got:\n{stderr}"
    );

    for deployment in [None, Some("Lab"), Some("Bench")] {
        let out = TempDir::new("link-encoding-directive-out");
        let (code, stderr) = build_rust(dir.path(), out.path(), deployment);
        assert_eq!(code, 0, "{deployment:?}, stderr:\n{stderr}");
        assert!(
            !stderr.contains("RSDL-807"),
            "{deployment:?}: the directive allows the lint, got:\n{stderr}"
        );
        assert!(
            !stderr.contains("TYPL-411"),
            "{deployment:?}: the directive is used by `Bench`'s link, got:\n{stderr}"
        );
    }

    // With the encoding emitted, no deployment draws the lint, and the build
    // that ran the check reports the directive as unused.
    let manifest =
        LINK_ENCODINGS_MANIFEST.replace("[\"flatbuffers\"]", "[\"flatbuffers\", \"proto3\"]");
    let dir = link_encodings_workspace("link-encoding-directive-stale", &manifest, Some(&topology));
    let out = TempDir::new("link-encoding-directive-stale-out");
    let (code, stderr) = build_rust(dir.path(), out.path(), Some("Bench"));
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert_eq!(
        stderr.matches("[TYPL-411]").count(),
        1,
        "the check ran and raised nothing, got:\n{stderr}"
    );
    let out = TempDir::new("link-encoding-directive-stale-check-out");
    let (code, stderr) = build_rust(dir.path(), out.path(), None);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert!(
        !stderr.contains("TYPL-411"),
        "no deployment selected, so the check did not run, got:\n{stderr}"
    );
}

/// What the check raises for the other deployments counts for the report
/// only: at `link-encoding-not-emitted = "deny"`, a `--deployment Lab` build
/// reports no RSDL-807 and succeeds, as `Lab` places everything on one
/// machine.
#[test]
fn the_other_deployments_links_are_not_reported_at_deny() {
    let manifest = LINK_ENCODINGS_MANIFEST.replace(
        "missing-docs = \"allow\"\n",
        "missing-docs = \"allow\"\nlink-encoding-not-emitted = \"deny\"\n",
    );
    let dir = link_encodings_workspace("link-encoding-other-deny", &manifest, None);
    let out = TempDir::new("link-encoding-other-deny-out");
    let (code, stderr) = build_rust(dir.path(), out.path(), Some("Lab"));
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert!(
        !stderr.contains("RSDL-807"),
        "`Bench`'s link is not reported by a `Lab` build, got:\n{stderr}"
    );
    assert!(out.path().join("lib.rs").is_file(), "the crate is written");
}

/// A build that selects a deployment but emits no backend with a codec
/// compares nothing, so the check does not run and a directive that names
/// `link-encoding-not-emitted` is not unused.
#[test]
fn a_build_that_compares_no_backend_does_not_run_the_check() {
    let topology = topology_allowing_link_encoding();
    let dir = link_encodings_workspace(
        "link-encoding-no-codec",
        LINK_ENCODINGS_MANIFEST,
        Some(&topology),
    );
    let out = TempDir::new("link-encoding-no-codec-out");
    let (code, stderr) = ridlc(&[
        "build".as_ref(),
        dir.path().as_os_str(),
        "--out-dir".as_ref(),
        out.path().as_os_str(),
        "--emit".as_ref(),
        "ir-json".as_ref(),
        "--deployment".as_ref(),
        "Bench".as_ref(),
    ]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert!(
        !stderr.contains("TYPL-411") && !stderr.contains("RSDL-807"),
        "no backend is compared, got:\n{stderr}"
    );
}

/// A build whose only backend table declares `encodings = []` compares
/// nothing, so the check does not run and a directive that names
/// `link-encoding-not-emitted` is not unused.
#[test]
fn a_backend_with_no_encodings_does_not_make_the_directive_unused() {
    let topology = topology_allowing_link_encoding();
    let manifest = LINK_ENCODINGS_MANIFEST.replace("[\"flatbuffers\"]", "[]");
    assert_ne!(
        manifest, LINK_ENCODINGS_MANIFEST,
        "the fixture declares an encodings list"
    );
    let dir = link_encodings_workspace("link-encoding-empty-list", &manifest, Some(&topology));
    let out = TempDir::new("link-encoding-empty-list-out");
    let (code, stderr) = build_rust(dir.path(), out.path(), Some("Bench"));
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert!(
        !stderr.contains("TYPL-411") && !stderr.contains("RSDL-807"),
        "no table is compared, got:\n{stderr}"
    );
}

/// A workspace with exactly one deployment selects it without the flag, and
/// the lint reads that selection: the one different-machine link warns.
#[test]
fn a_single_deployment_is_selected_without_the_flag() {
    let topology = "package veh.bench\n\n\
                    component Lane { offers veh.bench.LaneService }\n\
                    component Klaxon { offers veh.bench.HornService }\n\
                    component Panel { requires LaneAssist }\n\
                    component Telemetry { requires Horn }\n\n\
                    system Vehicle { Lane, Klaxon, Panel, Telemetry }\n\n\
                    deployment Bench for Vehicle {\n  \
                      machine Head { Lane, Klaxon, Panel }\n  \
                      machine Body { Telemetry }\n\
                    }\n";
    let manifest = "[package]\nname = \"veh.bench\"\nversion = \"1.0.0\"\n\n\
                    [backend.rust]\nencodings = [\"flatbuffers\"]\n\n\
                    [lints]\nmissing-docs = \"allow\"\n";
    let dir = link_encodings_workspace("link-encoding-single", manifest, Some(topology));
    let out = TempDir::new("link-encoding-single-out");
    let (code, stderr) = build_rust(dir.path(), out.path(), None);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert_eq!(
        stderr.matches("warning[RSDL-807]").count(),
        1,
        "the only deployment is selected, stderr:\n{stderr}"
    );
}

/// (driftsys/ridl#853) A backend that emits no codec says so with an empty
/// `encodings` list, and RSDL-807 does not compare its table. A schema-only
/// plugin needs this: it cannot name an encoding, and the global `allow` is
/// the only other way to silence the warning, which also hides a real finding
/// for every other backend. Unix only, for the script.
#[cfg(unix)]
#[test]
fn a_backend_that_declares_no_encoding_is_not_compared() {
    use std::os::unix::fs::PermissionsExt as _;

    let manifest = "[package]\nname = \"veh.bench\"\nversion = \"1.0.0\"\n\n\
                    [backend.rust]\nencodings = [\"flatbuffers\"]\n\n\
                    [backend.kotlin]\nencodings = []\n\n\
                    [lints]\nmissing-docs = \"allow\"\n";
    let dir = link_encodings_workspace("link-encoding-no-codec", manifest, None);
    let script = dir.write(
        "ridlc-gen-kotlin",
        "#!/bin/sh\nprintf '{\"files\": [], \"diagnostics\": []}\\n'\n",
    );
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let out = TempDir::new("link-encoding-no-codec-out");
    let plugin = format!("kotlin={}", script.display());
    let (code, stderr) = ridlc(&[
        "build".as_ref(),
        dir.path().as_os_str(),
        "--out-dir".as_ref(),
        out.path().as_os_str(),
        "--emit".as_ref(),
        "rust".as_ref(),
        "--plugin".as_ref(),
        plugin.as_ref(),
        "--deployment".as_ref(),
        "Bench".as_ref(),
    ]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert!(
        !stderr.contains("[backend.kotlin]"),
        "the empty list silences the plugin's table, got:\n{stderr}"
    );
    assert_eq!(
        stderr.matches("warning[RSDL-807]").count(),
        1,
        "the Rust table is still compared, stderr:\n{stderr}"
    );
    assert!(
        stderr.contains("`[backend.rust] encodings`"),
        "the one warning is the Rust table's, got:\n{stderr}"
    );
}

/// (driftsys/ridl#853) A `[backend.<name>]` table written with no `encodings`
/// key at all is the same declaration as an empty list — the manifest records
/// the two forms alike — so it is not compared either.
#[test]
fn a_backend_table_with_no_encodings_key_is_not_compared() {
    let manifest = "[package]\nname = \"veh.bench\"\nversion = \"1.0.0\"\n\n\
                    [backend.rust]\n\n\
                    [lints]\nmissing-docs = \"allow\"\n";
    let dir = link_encodings_workspace("link-encoding-bare-table", manifest, None);
    let out = TempDir::new("link-encoding-bare-table-out");
    let (code, stderr) = build_rust(dir.path(), out.path(), Some("Bench"));
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert!(
        !stderr.contains("RSDL-807"),
        "a table that names no encoding declares no codec, got:\n{stderr}"
    );
}

/// (driftsys/ridl#859) `--emit rust` and `--plugin rust` name the same
/// backend table, and the table is compared once, so each link draws one
/// RSDL-807 rather than two. Unix only, for the script.
#[cfg(unix)]
#[test]
fn an_emit_and_a_plugin_of_the_same_name_are_compared_once() {
    use std::os::unix::fs::PermissionsExt as _;

    let dir = link_encodings_workspace("link-encoding-same-name", LINK_ENCODINGS_MANIFEST, None);
    let script = dir.write(
        "ridlc-gen-rust",
        "#!/bin/sh\nprintf '{\"files\": [], \"diagnostics\": []}\\n'\n",
    );
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let out = TempDir::new("link-encoding-same-name-out");
    let plugin = format!("rust={}", script.display());
    let (code, stderr) = ridlc(&[
        "build".as_ref(),
        dir.path().as_os_str(),
        "--out-dir".as_ref(),
        out.path().as_os_str(),
        "--emit".as_ref(),
        "rust".as_ref(),
        "--plugin".as_ref(),
        plugin.as_ref(),
        "--deployment".as_ref(),
        "Bench".as_ref(),
    ]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert_eq!(
        stderr.matches("warning[RSDL-807]").count(),
        1,
        "the `rust` table is compared once, stderr:\n{stderr}"
    );
}

/// A plugin is an emitted backend too: a build whose only backend is a
/// `kotlin` plugin compares the links with `[backend.kotlin] encodings`, and
/// the different-machine link warns once, naming that table. Unix only, for
/// the script.
#[cfg(unix)]
#[test]
fn a_plugin_is_an_emitted_backend_the_lint_compares_against() {
    use std::os::unix::fs::PermissionsExt as _;

    let manifest = "[package]\nname = \"veh.bench\"\nversion = \"1.0.0\"\n\n\
                    [backend.kotlin]\nencodings = [\"flatbuffers\"]\n\n\
                    [lints]\nmissing-docs = \"allow\"\n";
    let dir = link_encodings_workspace("link-encoding-plugin", manifest, None);
    let script = dir.write(
        "ridlc-gen-kotlin",
        "#!/bin/sh\nprintf '{\"files\": [], \"diagnostics\": []}\\n'\n",
    );
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let out = TempDir::new("link-encoding-plugin-out");
    let plugin = format!("kotlin={}", script.display());
    let (code, stderr) = ridlc(&[
        "build".as_ref(),
        dir.path().as_os_str(),
        "--out-dir".as_ref(),
        out.path().as_os_str(),
        "--emit".as_ref(),
        "ir-json".as_ref(),
        "--plugin".as_ref(),
        plugin.as_ref(),
        "--deployment".as_ref(),
        "Bench".as_ref(),
    ]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert_eq!(
        stderr.matches("warning[RSDL-807]").count(),
        1,
        "the plugin's table is compared once, stderr:\n{stderr}"
    );
    assert!(
        stderr.contains("`[backend.kotlin] encodings`"),
        "the message names the plugin's table, got:\n{stderr}"
    );
}

/// A named file whose extension is not a RIDL extension is refused with exit
/// 2 (driftsys/ridl#1577).
#[test]
fn a_file_with_an_unknown_extension_is_refused() {
    let dir = TempDir::new("unknown-extension");
    let file = dir.write("x.rdl", SPEED_SOURCE);
    let out = dir.path().join("out");
    for args in [
        vec!["check".as_ref(), file.as_os_str()],
        vec![
            "build".as_ref(),
            file.as_os_str(),
            "--out-dir".as_ref(),
            out.as_os_str(),
        ],
    ] {
        let (code, stderr) = ridlc(&args);
        assert_eq!(code, 2, "{stderr}");
        assert!(
            stderr.contains("`.rdl` is not a RIDL extension"),
            "{stderr}"
        );
    }
    assert!(!out.exists());
}

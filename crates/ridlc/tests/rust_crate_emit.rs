//! `--emit rust` writes a compiling crate (Task 7,
//! docs/archive/typl-value-objects-plan.md): a `Cargo.toml` and `lib.rs` alongside
//! the per-package `.rs` files, so the flat emitted files resolve at the
//! `crate::…` paths `ridl_backend_rust::type_path` already generates.
//!
//! The property has two exceptions, each tested below rather than assumed
//! away. A build that draws an error-severity diagnostic writes neither file,
//! and a build whose output directory already holds a `lib.rs` or a
//! `Cargo.toml` that ridlc did not write writes nothing at all. Neither is a
//! crate that fails to compile — both are the absence of one. A package
//! `veh.common` alongside a type named `common` in package `veh`, which
//! rustc refused with E0573 until driftsys/ridl#416, compiles: the type is
//! named through `crate::veh::__ridl_package::common`.

use std::path::{Path, PathBuf};

use ridlc::Emit;

mod support;

/// Writes a one-package fixture (a `ridl.toml` naming `package_name` and one
/// source file) into `dir` and returns the package directory, for the package
/// shapes no corpus fixture has: a name whose segment is a Rust keyword, a
/// single-segment name, and a package whose Rust generation fails.
fn write_package_fixture(dir: &Path, package_name: &str, source: &str) -> PathBuf {
    let package_dir = dir.join("pkg");
    std::fs::create_dir_all(&package_dir).expect("the package directory is created");
    std::fs::write(
        package_dir.join("ridl.toml"),
        format!("[package]\nname = \"{package_name}\"\nversion = \"1.0.0\"\n"),
    )
    .expect("the manifest is written");
    std::fs::write(package_dir.join("source.typl"), source).expect("the source is written");
    package_dir
}

/// Compiles `<dir>/lib.rs` as a crate root with `rustc`, which is the only
/// thing that proves a module tree resolves. Panics with the crate root's own
/// text when it does not compile.
///
/// The `ridl-rt` rlib is built into its own directory, so a test that reads
/// `dir` afterwards sees only what the build wrote.
fn compile_crate_root(dir: &Path) {
    let rlib_dir = tempfile::tempdir().expect("a temp dir is created");
    let rlib = support::ridl_rt_rlib(rlib_dir.path());
    let status = std::process::Command::new("rustc")
        .current_dir(dir)
        .args([
            "--edition",
            "2024",
            "--crate-type",
            "lib",
            "--emit",
            "metadata",
            "-o",
        ])
        .arg(dir.join("out.rmeta"))
        .arg("--extern")
        .arg(format!("ridl_rt={}", rlib.display()))
        .arg("lib.rs")
        .status()
        .expect("rustc must be installed and runnable for this test to be meaningful");
    let lib = std::fs::read_to_string(dir.join("lib.rs")).unwrap_or_default();
    assert!(
        status.success(),
        "the emitted crate root must compile, lib.rs was:\n{lib}"
    );
}

/// [`compile_crate_root`] with every warning denied.
fn compile_crate_root_denying_warnings(dir: &Path) {
    let rlib_dir = tempfile::tempdir().expect("a temp dir is created");
    let rlib = support::ridl_rt_rlib(rlib_dir.path());
    let output = std::process::Command::new("rustc")
        .current_dir(dir)
        .args([
            "--edition",
            "2024",
            "--crate-type",
            "lib",
            "--emit",
            "metadata",
            "-D",
            "warnings",
            "-o",
        ])
        .arg(dir.join("out.rmeta"))
        .arg("--extern")
        .arg(format!("ridl_rt={}", rlib.display()))
        .arg("lib.rs")
        .output()
        .expect("rustc must be installed and runnable for this test to be meaningful");
    assert!(
        output.status.success(),
        "the emitted crate root must compile without a warning, rustc said:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// Every file named by a `#[path = "…"]` attribute in a generated crate root,
/// in the order they appear. The inline-module anchor `#[path = "."]` is not
/// one: it names the output directory, not a file.
fn path_attribute_targets(lib: &str) -> Vec<String> {
    const OPEN: &str = "#[path = \"";
    lib.match_indices(OPEN)
        .map(|(index, _)| {
            let rest = &lib[index + OPEN.len()..];
            let end = rest.find('"').expect("a path attribute is closed");
            rest[..end].to_string()
        })
        .filter(|target| target != ".")
        .collect()
}

/// Every per-package `.rs` file in `dir`, sorted — the crate root itself is
/// not one. An empty result is what a build that wrote nothing looks like.
fn emitted_package_sources(dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<String> = entries
        .map(|entry| entry.expect("a directory entry is readable").file_name())
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".rs") && name != "lib.rs")
        .collect();
    files.sort();
    files
}

/// Writes a two-member workspace into `dir` where one package is the parent of
/// the other — package `veh` alongside package `veh.common` — and returns the
/// workspace root.
///
/// No corpus fixture has this shape: every package name in every one of them
/// is exactly two segments, and each fixture declares one package, so no
/// existing test ever produces a package that is also the parent of another.
/// That is the one branch `render_lib_rs` builds by hand, the one that loads
/// `veh`'s own file as the module `__ridl_package` and re-exports it.
///
/// `veh.common` names a type from `veh`, so the crate root must make
/// `crate::veh::Speed` resolve as well as `crate::veh::common::Reading`.
fn write_prefix_package_workspace(dir: &Path) -> PathBuf {
    let root = dir.join("workspace");
    std::fs::create_dir_all(root.join("member-veh")).expect("the parent member directory");
    std::fs::create_dir_all(root.join("member-common")).expect("the child member directory");
    std::fs::write(
        root.join("ridl.toml"),
        "[workspace]\nmembers = [\"member-veh\", \"member-common\"]\n",
    )
    .expect("the workspace manifest is written");

    std::fs::write(
        root.join("member-veh/ridl.toml"),
        "[package]\nname = \"veh\"\nversion = \"1.0.0\"\n",
    )
    .expect("the parent manifest is written");
    std::fs::write(
        root.join("member-veh/veh.typl"),
        "package veh\n\n/// Vehicle speed over ground\ntype Speed : km/h [0.0..250.0 step 0.5]\n",
    )
    .expect("the parent source is written");

    std::fs::write(
        root.join("member-common/ridl.toml"),
        "[package]\nname = \"veh.common\"\nversion = \"1.0.0\"\n",
    )
    .expect("the child manifest is written");
    std::fs::write(
        root.join("member-common/common.typl"),
        "package veh.common\n\nimport veh.Speed\n\n/// A reading carrying a speed from the \
         parent package.\nstruct Reading {\n  speed : Speed\n}\n",
    )
    .expect("the child source is written");

    root
}

/// `run_build` over a multi-package workspace with `&[Emit::Rust]` writes a
/// `Cargo.toml` and a `lib.rs` alongside the per-package sources, and the
/// manifest carries the `validate-pattern`/`std` feature set and the `regex`
/// and `ridl-rt` dependencies the plan specifies.
#[test]
fn rust_emit_writes_a_compiling_crate() {
    let out = tempfile::tempdir().expect("temp dir");
    let run = ridlc::run_build(
        Path::new("tests/corpus/workspace-two-members"),
        out.path(),
        &[Emit::Rust],
        false.into(),
    )
    .expect("build runs");
    assert!(
        !run.has_error(),
        "expected no error, got: {:?}",
        run.diagnostics
    );

    assert!(out.path().join("Cargo.toml").exists());
    assert!(out.path().join("lib.rs").exists());

    let manifest = std::fs::read_to_string(out.path().join("Cargo.toml")).unwrap();
    assert!(manifest.contains("default = [\"validate-pattern\", \"std\"]"));
    assert!(manifest.contains("regex = { version = \"1.13\", optional = true }"));
    assert!(manifest.contains("ridl-rt = "));

    let lib = std::fs::read_to_string(out.path().join("lib.rs")).unwrap();
    assert!(lib.contains("pub mod veh"), "lib.rs was:\n{lib}");
}

/// The `ridl-rt` dependency of the emitted manifest names one feature per
/// encoding of the package's `[backend.rust] encodings` list, in list order:
/// `podbuf` is a name like the other two, and the generated codec needs the
/// module it enables.
#[test]
fn the_emitted_manifest_enables_the_podbuf_feature_when_named() {
    let out = tempfile::tempdir().expect("temp dir");
    let run = ridlc::run_build(
        Path::new("tests/corpus/veh-cluster"),
        out.path(),
        &[Emit::Rust],
        false.into(),
    )
    .expect("build runs");
    assert!(
        !run.has_error(),
        "expected no error, got: {:?}",
        run.diagnostics
    );
    let text = std::fs::read_to_string(out.path().join("Cargo.toml")).unwrap();
    let manifest: toml::Table = text.parse().expect("the manifest parses");
    let features: Vec<&str> = manifest["dependencies"]["ridl-rt"]["features"]
        .as_array()
        .expect("ridl-rt names features")
        .iter()
        .map(|feature| feature.as_str().expect("a feature is a string"))
        .collect();
    assert_eq!(features, ["flatbuffers", "proto3", "podbuf"]);
}

/// The crate `ridl build` emits for `veh-cluster`, whose manifest lists
/// `podbuf` beside the other two encodings, compiles with every warning
/// denied. The podbuf codec's head structs, views, verifiers and decoders are
/// reached from a `Payload<Podbuf>` implementation or marked as the code of an
/// internal declaration, so none is dead code, and every interface's
/// `Sizes<Podbuf>` table names a payload bound that exists.
#[test]
fn the_emitted_veh_cluster_crate_with_podbuf_compiles_without_a_warning() {
    let out = tempfile::tempdir().expect("temp dir");
    let run = ridlc::run_build(
        Path::new("tests/corpus/veh-cluster"),
        out.path(),
        &[Emit::Rust],
        false.into(),
    )
    .expect("build runs");
    assert!(
        !run.has_error(),
        "expected no error, got: {:?}",
        run.diagnostics
    );
    // Whitespace is dropped before the match: the emitted source is
    // formatted, and a long `impl` header wraps across lines.
    let source: String = emitted_package_sources(out.path())
        .iter()
        .map(|name| std::fs::read_to_string(out.path().join(name)).expect("a package file"))
        .collect::<String>()
        .chars()
        .filter(|ch| !ch.is_whitespace())
        .collect();
    for marker in [
        "impl::ridl_rt::payload::Payload<::ridl_rt::encoding::Podbuf>forFaultPage",
        "::ridl_rt::contract::Sizes<::ridl_rt::encoding::Podbuf>forWheelHistory",
    ] {
        assert!(
            source.contains(marker),
            "the emitted crate must contain `{marker}`, or this proof compiles nothing"
        );
    }
    compile_crate_root_denying_warnings(out.path());
}

/// The crate `ridl build` emits for `nested-face`, whose interfaces nest
/// interface members and whose system has a component that provides them and
/// one that requires them, compiles with every warning denied: the attach
/// table of each component lists the row of each nested instance, which
/// borrows an element of `Interface::NESTED` for `'static`.
#[test]
fn the_emitted_nested_face_crate_compiles_without_a_warning() {
    let out = tempfile::tempdir().expect("temp dir");
    let run = ridlc::run_build(
        Path::new("tests/corpus/nested-face"),
        out.path(),
        &[Emit::Rust],
        false.into(),
    )
    .expect("build runs");
    assert!(
        !run.has_error(),
        "expected no error, got: {:?}",
        run.diagnostics
    );
    let instances: String = std::fs::read_to_string(out.path().join("__ridl_instances.rs"))
        .expect("the instances module")
        .chars()
        .filter(|ch| !ch.is_whitespace())
        .collect();
    for marker in [
        "&<crate::lint::nested::Screenas::ridl_rt::contract::Interface>::NESTED[5],\
         ::ridl_rt::attach::Role::Provided",
        "&<crate::lint::nested::Screenas::ridl_rt::contract::Interface>::NESTED[5],\
         ::ridl_rt::attach::Role::Required",
        "&<crate::lint::nested::Doorsas::ridl_rt::contract::Interface>::NESTED[0],",
    ] {
        assert!(
            instances.contains(marker),
            "the instances module must contain `{marker}`, or this proof compiles nothing"
        );
    }
    compile_crate_root_denying_warnings(out.path());
}

/// What `ridl build --emit rust` relies on for a field whose type another
/// package declares: the build lowers each package with the other packages in
/// scope, so the field's doc carries that type's `# Rules`. `veh.common`'s
/// `Reading.speed` is of `veh.Speed`, a ranged type declared in `veh`.
#[test]
fn a_field_of_a_ranged_type_of_another_package_carries_its_rules_in_the_emitted_rust() {
    let dir = tempfile::tempdir().expect("temp dir");
    let root = write_prefix_package_workspace(dir.path());
    let out = tempfile::tempdir().expect("temp dir");
    let run = ridlc::run_build(&root, out.path(), &[Emit::Rust], false.into()).expect("build runs");
    assert!(
        !run.has_error(),
        "expected no error, got: {:?}",
        run.diagnostics
    );
    let source = std::fs::read_to_string(out.path().join("veh.common.rs"))
        .expect("the build writes veh.common.rs");
    let reading = source
        .split_once("pub struct Reading")
        .map(|(_, rest)| rest)
        .expect("`Reading` is generated");
    let field = reading
        .split_once("pub speed:")
        .map(|(doc, _)| doc)
        .expect("`Reading.speed` is generated");
    assert!(
        field.contains("/// # Rules") && field.contains("/// - range 0 ..= 250"),
        "the field's rules, got:\n{field}"
    );
}

/// Both generated files begin with their own generated-by marker. The two
/// lines are load-bearing rather than decorative: a build refuses to overwrite
/// a `lib.rs` or a `Cargo.toml` that does not begin with them
/// (`refusing_to_overwrite_*` below), so a renderer that stopped writing one
/// would turn every subsequent build of the same output directory into a
/// refusal.
#[test]
fn both_generated_files_carry_their_generated_by_marker() {
    let out = tempfile::tempdir().expect("temp dir");
    let run = ridlc::run_build(
        Path::new("tests/corpus/workspace-two-members"),
        out.path(),
        &[Emit::Rust],
        false.into(),
    )
    .expect("build runs");
    assert!(
        !run.has_error(),
        "expected no error, got: {:?}",
        run.diagnostics
    );

    let lib = std::fs::read_to_string(out.path().join("lib.rs")).unwrap();
    assert!(
        lib.starts_with("// @generated by ridl. Do not edit.\n"),
        "lib.rs must open with the crate-root marker, was:\n{lib}"
    );
    let manifest = std::fs::read_to_string(out.path().join("Cargo.toml")).unwrap();
    assert!(
        manifest.starts_with("# @generated by ridl. Do not edit.\n"),
        "Cargo.toml must open with the manifest marker, was:\n{manifest}"
    );
}

/// THE INVARIANT. Every assertion above names one file by hand, so a package
/// silently dropped from the module tree passes all of them — and passes the
/// `rustc` proof too, which happily compiles a crate root that merely omits a
/// module. This states the property instead, in both directions: every
/// emitted `.rs` file is named by exactly one `#[path]` in the crate root, and
/// every `#[path]` in the crate root names a file that exists.
#[test]
fn every_emitted_file_is_named_exactly_once_in_the_crate_root() {
    let out = tempfile::tempdir().expect("temp dir");
    let run = ridlc::run_build(
        Path::new("tests/corpus/workspace-two-members"),
        out.path(),
        &[Emit::Rust],
        false.into(),
    )
    .expect("build runs");
    assert!(
        !run.has_error(),
        "expected no error, got: {:?}",
        run.diagnostics
    );

    let lib = std::fs::read_to_string(out.path().join("lib.rs")).unwrap();
    let targets = path_attribute_targets(&lib);

    let emitted = emitted_package_sources(out.path());
    assert!(
        emitted.len() > 1,
        "the fixture must emit several packages, or this test proves nothing, got: {emitted:?}"
    );

    for file in &emitted {
        let named = targets.iter().filter(|target| *target == file).count();
        assert_eq!(
            named, 1,
            "`{file}` must be named by exactly one #[path] in the crate root, it is named \
             {named} times; lib.rs was:\n{lib}"
        );
    }
    for target in &targets {
        assert!(
            out.path().join(target).exists(),
            "the crate root names `{target}`, which no build wrote; lib.rs was:\n{lib}"
        );
    }
}

/// The invariant again, over the one package shape no corpus fixture has: a
/// package that is also the parent of another (`veh` alongside `veh.common`).
/// That shape is the only thing that reaches the branch `render_lib_rs` builds
/// by hand — the `__ridl_package` module and its `pub use` — so over
/// the two-segment, one-package-each fixtures every other test uses, deleting
/// that branch outright changes nothing any assertion can see.
///
/// Three things are proved here, because each catches a different way of
/// breaking the branch. The invariant catches `veh.rs` being dropped from the
/// tree, which is what deleting the whole branch does. `rustc` catches
/// `crate::veh::Speed` failing to resolve, which is what deleting the `pub use`
/// does — the crate root still parses and still names every file. The third is
/// the module's own visibility: `__ridl_package` is `pub`, because a reference
/// to a type named like a child package is written through it
/// (driftsys/ridl#416, pinned by
/// [`a_type_named_like_its_child_package_is_named_through_ridl_package`]), and
/// `#[doc(hidden)]`, because it is a second path to every item in package `veh`
/// and not one the crate's documented API offers. Neither of the other two
/// checks notices that attribute.
#[test]
fn a_package_that_is_also_a_parent_is_named_once_and_re_exported() {
    let fixture = tempfile::tempdir().expect("temp fixture dir");
    let entry = write_prefix_package_workspace(fixture.path());

    let out = tempfile::tempdir().expect("temp dir");
    let run =
        ridlc::run_build(&entry, out.path(), &[Emit::Rust], false.into()).expect("build runs");
    assert!(
        !run.has_error(),
        "expected no error, got: {:?}",
        run.diagnostics
    );

    let lib = std::fs::read_to_string(out.path().join("lib.rs")).unwrap();
    let targets = path_attribute_targets(&lib);
    let emitted = emitted_package_sources(out.path());
    assert!(
        emitted.contains(&"veh.rs".to_string()) && emitted.contains(&"veh.common.rs".to_string()),
        "the fixture must emit both the parent and the child package, got: {emitted:?}"
    );

    for file in &emitted {
        let named = targets.iter().filter(|target| *target == file).count();
        assert_eq!(
            named, 1,
            "`{file}` must be named by exactly one #[path] in the crate root, it is named \
             {named} times; lib.rs was:\n{lib}"
        );
    }
    for target in &targets {
        assert!(
            out.path().join(target).exists(),
            "the crate root names `{target}`, which no build wrote; lib.rs was:\n{lib}"
        );
    }

    assert!(
        lib.contains("pub use __ridl_package::*;"),
        "package `veh`'s own items must be re-exported at `crate::veh`, which is the path \
         `veh.common`'s reference to `Speed` uses; lib.rs was:\n{lib}"
    );
    assert!(
        lib.contains("#[doc(hidden)]\n    pub mod __ridl_package;"),
        "the module the parent's file is loaded under is public for a path through it and \
         hidden from the documentation; lib.rs was:\n{lib}"
    );

    compile_crate_root(out.path());
}

/// The emitted manifest is parsed as TOML and asserted as structure, not as a
/// handful of substrings: a `[lib]` section deleted, an `edition` changed, a
/// `[dependencies]` header deleted so both dependencies become feature keys,
/// a feature deleted while `default` still names it, or a feature list emptied
/// all leave every substring assertion above passing, and each of them breaks
/// the crate the build claims to have written.
#[test]
fn the_emitted_manifest_parses_and_carries_the_declared_structure() {
    use std::collections::BTreeMap;

    #[derive(serde::Deserialize)]
    struct GeneratedManifest {
        package: GeneratedPackage,
        lib: GeneratedLib,
        features: BTreeMap<String, Vec<String>>,
        dependencies: BTreeMap<String, Dependency>,
    }
    #[derive(serde::Deserialize)]
    struct GeneratedPackage {
        name: String,
        version: String,
        edition: String,
        #[serde(rename = "rust-version")]
        rust_version: Option<String>,
    }
    #[derive(serde::Deserialize)]
    struct GeneratedLib {
        path: String,
    }
    #[derive(serde::Deserialize)]
    #[serde(untagged)]
    enum Dependency {
        Plain(String),
        Detailed {
            version: String,
            #[serde(default)]
            optional: bool,
        },
    }
    impl Dependency {
        fn version(&self) -> &str {
            match self {
                Dependency::Plain(version) => version,
                Dependency::Detailed { version, .. } => version,
            }
        }
        fn optional(&self) -> bool {
            match self {
                Dependency::Plain(_) => false,
                Dependency::Detailed { optional, .. } => *optional,
            }
        }
    }

    let out = tempfile::tempdir().expect("temp dir");
    let run = ridlc::run_build(
        Path::new("tests/corpus/veh-common"),
        out.path(),
        &[Emit::Rust],
        false.into(),
    )
    .expect("build runs");
    assert!(
        !run.has_error(),
        "expected no error, got: {:?}",
        run.diagnostics
    );

    let text = std::fs::read_to_string(out.path().join("Cargo.toml")).unwrap();
    let manifest: GeneratedManifest = toml::from_str(&text)
        .unwrap_or_else(|err| panic!("the manifest must parse: {err}\n{text}"));

    assert_eq!(manifest.package.name, "veh_common");
    assert_eq!(
        manifest.package.version, "0.0.0",
        "the generated crate is unpublished and says so; a version cargo rejects (`0`, \
         `0.0.0.0`) is still TOML that parses and Rust that compiles"
    );
    assert_eq!(
        manifest.package.edition, "2021",
        "the generated crate is edition 2021 (ADR-0029 decision 5)"
    );
    assert_eq!(
        manifest.package.rust_version.as_deref(),
        Some("1.88"),
        "the generated manifest declares the family's minimum Rust version (ADR-0029 decision 5)"
    );
    let ridl_rt: toml::Table = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../ridl-rt/Cargo.toml"),
    )
    .expect("ridl-rt's manifest is readable")
    .parse()
    .expect("ridl-rt's manifest parses");
    assert_eq!(
        manifest.package.rust_version.as_deref(),
        ridl_rt["package"]["rust-version"].as_str(),
        "the generated manifest declares the rust-version of the ridl-rt it depends on"
    );
    assert_eq!(
        manifest.lib.path, "lib.rs",
        "the crate root is the generated lib.rs, not src/lib.rs"
    );

    let features: BTreeMap<String, Vec<String>> = manifest.features;
    assert_eq!(
        features.keys().collect::<Vec<_>>(),
        vec!["debug", "default", "std", "validate-pattern"],
        "the feature table must hold exactly these four features, was: {features:?}"
    );
    assert_eq!(
        features["default"],
        vec!["validate-pattern".to_string(), "std".to_string()],
        "both features are on by default"
    );
    assert_eq!(
        features["validate-pattern"],
        vec!["dep:regex".to_string()],
        "the feature must actually enable the optional regex dependency"
    );
    assert_eq!(
        features["std"],
        vec!["ridl-rt/std".to_string()],
        "`std` gates the generated `blocking` module, which is `block_on` over the async \
         face, and `block_on` is what `ridl-rt`'s `std` feature carries"
    );

    let dependencies = manifest.dependencies;
    assert_eq!(
        dependencies.keys().collect::<Vec<_>>(),
        vec!["regex", "ridl-rt"],
        "the generated crate depends on exactly these two crates, was: {:?}",
        dependencies.keys().collect::<Vec<_>>()
    );
    assert!(
        dependencies["regex"].optional(),
        "regex is optional — `validate-pattern` is what enables it"
    );
    assert_eq!(
        dependencies["regex"].version(),
        "1.13",
        "the regex requirement is the checker's major and minor version (TYPL-220)"
    );
    assert!(
        !dependencies["ridl-rt"].optional(),
        "ridl-rt is not optional: every generated constructor names it"
    );
    assert!(
        !dependencies["ridl-rt"].version().is_empty(),
        "ridl-rt carries a version requirement; \
         `ridl_rt_version_requirement_matches_the_crate` pins which one"
    );
}

/// A typl package segment may be a Rust keyword — `is_valid_name_segment`
/// accepts any lowercase segment, so `veh.mod` is a legal package name. The
/// crate root must escape it the same way `ridl_backend_rust::type_path`
/// escapes it in a cross-package reference, which is what
/// `ridl_backend_rust::module_segment` is for. Written raw, the crate root
/// says `pub mod mod;` and does not even parse.
#[test]
fn a_keyword_package_segment_emits_a_crate_root_that_compiles() {
    let fixture = tempfile::tempdir().expect("temp fixture dir");
    let entry = write_package_fixture(
        fixture.path(),
        "veh.mod",
        "package veh.mod\n\ntype Speed : km/h [0.0..250.0 step 0.5]\n",
    );

    let out = tempfile::tempdir().expect("temp dir");
    let run =
        ridlc::run_build(&entry, out.path(), &[Emit::Rust], false.into()).expect("build runs");
    assert!(
        !run.has_error(),
        "expected no error, got: {:?}",
        run.diagnostics
    );

    let lib = std::fs::read_to_string(out.path().join("lib.rs")).unwrap();
    assert!(
        lib.contains("pub mod r#mod;"),
        "the keyword segment must be escaped as a raw identifier, lib.rs was:\n{lib}"
    );
    compile_crate_root(out.path());
}

/// The same rule over every segment that forces a spelling, rather than the
/// single `mod` the test above pins. `mod` alone leaves the crate root's
/// spelling satisfiable by a function hardcoded to that one keyword, which is
/// not what `ridl_backend_rust::module_segment` does and not what a package
/// name may contain: `is_valid_name_segment` accepts any lowercase ASCII
/// segment, so all five of these are legal typl package names.
///
/// The two escapes are different, which is the point of the table. `mod` and
/// `fn` become raw identifiers. `crate`, `self` and `super` cannot be raw
/// identifiers at all — `r#crate` is not valid Rust — so they take a trailing
/// underscore instead. A crate root is compiled for a mangled case as well as
/// a raw one, because only the mangled path leaves the segment spelled
/// differently from the package name.
///
/// `type` is absent, and only because a build cannot reach the crate root with
/// it: `ridl_core::manifest`'s `is_valid_name_segment` accepts `veh.type`, but
/// `type` is a family-reserved word (typl §1.4), so the `package veh.type`
/// declaration the sources must carry does not parse. Its spelling is pinned
/// where it can be, in `ridl_backend_rust`'s own
/// `module_segment_spells_a_segment_the_way_type_path_does`.
#[test]
fn every_keyword_package_segment_is_escaped_the_way_a_reference_spells_it() {
    for (segment, expected, compile) in [
        ("mod", "pub mod r#mod;", false),
        ("fn", "pub mod r#fn;", false),
        ("crate", "pub mod crate_;", true),
        ("self", "pub mod self_;", true),
        ("super", "pub mod super_;", false),
    ] {
        let fixture = tempfile::tempdir().expect("temp fixture dir");
        let entry = write_package_fixture(
            fixture.path(),
            &format!("veh.{segment}"),
            &format!("package veh.{segment}\n\ntype Speed : km/h [0.0..250.0 step 0.5]\n"),
        );

        let out = tempfile::tempdir().expect("temp dir");
        let run =
            ridlc::run_build(&entry, out.path(), &[Emit::Rust], false.into()).expect("build runs");
        assert!(
            !run.has_error(),
            "`veh.{segment}` is a legal package name, got: {:?}",
            run.diagnostics
        );

        let lib = std::fs::read_to_string(out.path().join("lib.rs")).unwrap();
        assert!(
            lib.contains(expected),
            "`veh.{segment}` must reach the crate root as `{expected}`, \
             which is how `ridl_backend_rust::type_path` spells it in a reference; lib.rs was:\n\
             {lib}"
        );
        if compile {
            compile_crate_root(out.path());
        }
    }
}

/// A warning does not stop the crate files. The re-check after the write loop
/// asks for an error-severity diagnostic specifically, and relaxing it to any
/// diagnostic at all passes every other test here, because every other fixture
/// used is warning-free and none of them asserts that its diagnostics are
/// empty.
///
/// The warning is TYPL-103: a `string` with no explicit bounds takes the
/// `[0..256]` default and says so (typl §4.4). The test asserts the warning is
/// present before it asserts the files are written, so a fixture that stopped
/// warning would fail here rather than quietly stop testing the severity.
#[test]
fn a_warning_does_not_stop_the_crate_files() {
    let fixture = tempfile::tempdir().expect("temp fixture dir");
    let entry = write_package_fixture(
        fixture.path(),
        "app",
        "package app\n\n/// A name with no explicit length bound.\ntype Tag : string\n",
    );

    let out = tempfile::tempdir().expect("temp dir");
    let run =
        ridlc::run_build(&entry, out.path(), &[Emit::Rust], false.into()).expect("build runs");
    assert!(
        !run.has_error(),
        "an unbounded string warns, it does not error, got: {:?}",
        run.diagnostics
    );
    assert!(
        run.diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code.as_str() == "TYPL-103"),
        "the fixture must draw the typl §4.4 default-bound warning, or this test proves \
         nothing about severity, got: {:?}",
        run.diagnostics
    );

    assert!(
        out.path().join("lib.rs").exists(),
        "a build that only warns still writes the crate root"
    );
    assert!(
        out.path().join("Cargo.toml").exists(),
        "a build that only warns still writes the manifest"
    );
    compile_crate_root(out.path());
}
/// common real shape, and the one every other test misses, because every name
/// they reach the crate root with is dotted.
#[test]
fn a_single_segment_package_emits_a_crate_root_that_compiles() {
    let fixture = tempfile::tempdir().expect("temp fixture dir");
    let entry = write_package_fixture(
        fixture.path(),
        "app",
        "package app\n\ntype Speed : km/h [0.0..250.0 step 0.5]\n",
    );

    let out = tempfile::tempdir().expect("temp dir");
    let run =
        ridlc::run_build(&entry, out.path(), &[Emit::Rust], false.into()).expect("build runs");
    assert!(
        !run.has_error(),
        "expected no error, got: {:?}",
        run.diagnostics
    );

    let lib = std::fs::read_to_string(out.path().join("lib.rs")).unwrap();
    assert!(
        lib.contains("#[path = \"app.rs\"]") && lib.contains("pub mod app;"),
        "a depth-0 leaf must be a plain module, lib.rs was:\n{lib}"
    );
    compile_crate_root(out.path());
}

/// A package that checks clean but whose Rust generation fails makes the build
/// skip that package's `.rs` and record a diagnostic instead. The module tree
/// is built from every checked package, so it would name a file that was never
/// written — the crate root would not compile. Neither generated file is
/// written when any error-severity diagnostic is present after the write loop.
///
/// The failure used here is the generated-name collision between two tuple
/// types (`ridl_backend_rust::tuple_collision`): `AB.c` and `A.bC` both reach
/// the induced struct name `ABC`, and the two tuples have different shapes, so
/// the backend refuses the package. Nothing upstream draws a diagnostic for
/// it, which is exactly why the emit gate computed before the write loop
/// cannot see it — and the same fixture is built with `&[Emit::IrJson]` first
/// to establish that. Without that precondition the test asserts only that
/// *something* failed, which a fixture that started failing at check time
/// satisfies too, and then it silently becomes a second test of the pre-loop
/// gate and stops testing the re-check after the loop at all.
#[test]
fn a_package_that_fails_rust_generation_writes_no_crate_files() {
    let fixture = tempfile::tempdir().expect("temp fixture dir");
    let entry = write_package_fixture(
        fixture.path(),
        "app",
        "package app\n\nstruct AB {\n  c : (x: integer)\n}\n\nstruct A {\n  bC : (y: integer)\n}\n",
    );

    let checked_out = tempfile::tempdir().expect("temp dir for the precondition build");
    let checked = ridlc::run_build(&entry, checked_out.path(), &[Emit::IrJson], false.into())
        .expect("the precondition build runs");
    assert!(
        !checked.has_error(),
        "the fixture must check clean and fail only in the Rust backend, or this test is a \
         second test of the pre-loop emit gate, got: {:?}",
        checked.diagnostics
    );

    let out = tempfile::tempdir().expect("temp dir");
    let run =
        ridlc::run_build(&entry, out.path(), &[Emit::Rust], false.into()).expect("build runs");
    assert!(
        run.has_error(),
        "the fixture must fail Rust generation, or this test proves nothing, got: {:?}",
        run.diagnostics
    );

    assert!(
        !out.path().join("app.rs").exists(),
        "the failing package writes no source"
    );
    assert!(
        !out.path().join("lib.rs").exists(),
        "a crate root naming a file no build wrote does not compile, so none is written"
    );
    assert!(
        !out.path().join("Cargo.toml").exists(),
        "a manifest without a crate root is not a crate"
    );
}

/// `lib.rs` and `Cargo.toml` are not package-scoped names and `--out-dir` is
/// any directory the caller names, including the root of a hand-written crate.
/// `std::fs::write` truncates, so a build must check before it writes: a file
/// that does not begin with its generated-by marker is left exactly as it is.
///
/// The check runs before the per-package write loop, so a refused build writes
/// nothing at all — not the other crate file, and not a single `<package>.rs`.
/// A refusal that ran after the loop would have already scattered the
/// per-package sources through the hand-written crate it was protecting.
#[test]
fn a_hand_written_crate_root_is_refused_and_left_untouched() {
    let out = tempfile::tempdir().expect("temp dir");
    let hand_written = "//! A crate a person wrote.\npub fn main_logic() {}\n";
    std::fs::write(out.path().join("lib.rs"), hand_written).expect("the crate root is written");

    let run = ridlc::run_build(
        Path::new("tests/corpus/veh-common"),
        out.path(),
        &[Emit::Rust],
        false.into(),
    )
    .expect("build runs");

    assert!(
        run.has_error(),
        "overwriting a hand-written file is an error, got: {:?}",
        run.diagnostics
    );
    let message = run
        .diagnostics
        .iter()
        .map(|diagnostic| diagnostic.message.clone())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        message.contains("lib.rs") && message.contains("ridlc did not write it"),
        "the diagnostic must name the file and say it was not written, got:\n{message}"
    );

    assert_eq!(
        std::fs::read_to_string(out.path().join("lib.rs")).unwrap(),
        hand_written,
        "the hand-written crate root must be byte-identical"
    );
    assert!(
        !out.path().join("Cargo.toml").exists(),
        "a refusal on either file writes neither"
    );
    assert_eq!(
        emitted_package_sources(out.path()),
        Vec::<String>::new(),
        "a refused build writes no package source either: the check runs before the write loop"
    );
}

/// The manifest half of the same rule: a hand-written `Cargo.toml` is refused,
/// no crate root is written next to it, and no package source either.
#[test]
fn a_hand_written_manifest_is_refused_and_left_untouched() {
    let out = tempfile::tempdir().expect("temp dir");
    let hand_written = "[package]\nname = \"written_by_a_person\"\nversion = \"0.1.0\"\n";
    std::fs::write(out.path().join("Cargo.toml"), hand_written).expect("the manifest is written");

    let run = ridlc::run_build(
        Path::new("tests/corpus/veh-common"),
        out.path(),
        &[Emit::Rust],
        false.into(),
    )
    .expect("build runs");

    assert!(
        run.has_error(),
        "overwriting a hand-written file is an error, got: {:?}",
        run.diagnostics
    );
    assert_eq!(
        std::fs::read_to_string(out.path().join("Cargo.toml")).unwrap(),
        hand_written,
        "the hand-written manifest must be byte-identical"
    );
    assert!(
        !out.path().join("lib.rs").exists(),
        "a refusal on either file writes neither"
    );
    assert_eq!(
        emitted_package_sources(out.path()),
        Vec::<String>::new(),
        "a refused build writes no package source either: the check runs before the write loop"
    );
}

/// The refusal reads the start of the file, not the whole file. A hand-written
/// `lib.rs` that merely quotes either marker (the current `@generated by ridl`
/// one or the earlier `Generated by ridlc` one) somewhere in its body — in a
/// comment explaining the rule, for one — is still hand-written and is still
/// refused. `starts_with` relaxed to `contains` passes the tests that write a
/// marker on line 1 only.
#[test]
fn a_hand_written_crate_root_quoting_the_marker_is_still_refused() {
    let out = tempfile::tempdir().expect("temp dir");
    let hand_written = "//! A crate a person wrote.\n\
         // ridlc refuses a file that does not open with\n\
         // `// @generated by ridl` or `// Generated by ridlc. Do not edit.`,\n\
         // which this one does not.\n\
         pub fn main_logic() {}\n";
    std::fs::write(out.path().join("lib.rs"), hand_written).expect("the crate root is written");

    let run = ridlc::run_build(
        Path::new("tests/corpus/veh-common"),
        out.path(),
        &[Emit::Rust],
        false.into(),
    )
    .expect("build runs");

    assert!(
        run.has_error(),
        "the marker must be the first line, not merely present, got: {:?}",
        run.diagnostics
    );
    assert_eq!(
        std::fs::read_to_string(out.path().join("lib.rs")).unwrap(),
        hand_written,
        "the hand-written crate root must be byte-identical"
    );
    assert!(
        !out.path().join("Cargo.toml").exists(),
        "a refusal on either file writes neither"
    );
}

/// A `lib.rs` or `Cargo.toml` whose first line is the current marker is a
/// previous build's output: the build overwrites it. Relaxing the check to
/// `contains` is caught by
/// `a_hand_written_crate_root_quoting_the_marker_is_still_refused`, and a
/// shorter prefix by `a_file_that_opens_with_a_near_marker_is_refused`.
#[test]
fn a_file_that_opens_with_the_current_marker_is_overwritten() {
    let out = tempfile::tempdir().expect("temp dir");
    let lib = "// @generated by ridl from package x. Do not edit.\nstale text\n";
    let manifest = "# @generated by ridl from package x. Do not edit.\nstale text\n";
    std::fs::write(out.path().join("lib.rs"), lib).expect("lib.rs is written");
    std::fs::write(out.path().join("Cargo.toml"), manifest).expect("Cargo.toml is written");

    let run = ridlc::run_build(
        Path::new("tests/corpus/veh-common"),
        out.path(),
        &[Emit::Rust],
        false.into(),
    )
    .expect("build runs");

    assert!(!run.has_error(), "got: {:?}", run.diagnostics);
    for name in ["lib.rs", "Cargo.toml"] {
        let text = std::fs::read_to_string(out.path().join(name)).unwrap();
        assert!(!text.contains("stale text"), "{name} was not overwritten");
    }
}

/// The crate files of a workspace build begin with the marker that names no
/// package. A second build into the same directory must accept it.
#[test]
fn a_second_workspace_build_overwrites_the_first_builds_crate_files() {
    let out = tempfile::tempdir().expect("temp dir");
    for _ in 0..2 {
        let run = ridlc::run_build(
            Path::new("tests/corpus/workspace-two-members"),
            out.path(),
            &[Emit::Rust],
            false.into(),
        )
        .expect("build runs");
        assert!(!run.has_error(), "got: {:?}", run.diagnostics);
    }
    let lib = std::fs::read_to_string(out.path().join("lib.rs")).unwrap();
    assert!(
        lib.starts_with("// @generated by ridl. Do not edit.\n"),
        "{lib}"
    );
    let manifest = std::fs::read_to_string(out.path().join("Cargo.toml")).unwrap();
    assert!(
        manifest.starts_with("# @generated by ridl. Do not edit.\n"),
        "{manifest}"
    );
}

/// The refusal message names both accepted markers.
#[test]
fn the_refusal_message_names_both_markers() {
    let out = tempfile::tempdir().expect("temp dir");
    std::fs::write(out.path().join("lib.rs"), "pub fn f() {}\n").unwrap();
    let run = ridlc::run_build(
        Path::new("tests/corpus/veh-common"),
        out.path(),
        &[Emit::Rust],
        false.into(),
    )
    .expect("build runs");
    let message = &run
        .diagnostics
        .iter()
        .find(|d| d.message.contains("did not write it"))
        .expect("a refusal is reported")
        .message;
    assert!(message.contains("`// @generated by ridl`"), "{message}");
    assert!(
        message.contains("`// Generated by ridlc. Do not edit.`"),
        "{message}"
    );
}

/// A first line that starts like the marker but is not the marker is
/// hand-written: both files are refused and left untouched.
#[test]
fn a_file_that_opens_with_a_near_marker_is_refused() {
    for (name, text) in [
        ("lib.rs", "// @generated by someone else\npub fn f() {}\n"),
        ("Cargo.toml", "# @generated by someone else\n[package]\n"),
    ] {
        let out = tempfile::tempdir().expect("temp dir");
        std::fs::write(out.path().join(name), text).expect("the file is written");

        let run = ridlc::run_build(
            Path::new("tests/corpus/veh-common"),
            out.path(),
            &[Emit::Rust],
            false.into(),
        )
        .expect("build runs");

        assert!(run.has_error(), "{name}: got: {:?}", run.diagnostics);
        assert_eq!(
            std::fs::read_to_string(out.path().join(name)).unwrap(),
            text,
            "{name} must be byte-identical"
        );
    }
}

/// A destination ridlc cannot read is neither written nor refused: the read
/// error is returned as the `std::io::Error` it is, so `run_build` returns
/// `Err` and the command exits 2, which is ADR-0010's exit code for an I/O
/// failure. A diagnostic would exit 1 and would assert that the file does not
/// begin with the marker — which, for a file whose bytes could not be read, is
/// not something the build established.
#[test]
fn an_unreadable_crate_root_aborts_the_build_rather_than_drawing_a_diagnostic() {
    let out = tempfile::tempdir().expect("temp dir");
    // Not valid UTF-8: a lone continuation byte cannot start a sequence, so
    // `read_to_string` fails with `InvalidData`.
    let raw: &[u8] = &[0x80, 0x00, 0xff, 0xfe];
    std::fs::write(out.path().join("lib.rs"), raw).expect("the unreadable crate root is written");

    let run = ridlc::run_build(
        Path::new("tests/corpus/veh-common"),
        out.path(),
        &[Emit::Rust],
        false.into(),
    );

    let err = run
        .err()
        .expect("an unreadable destination is an I/O failure, not a diagnostic");
    assert_eq!(
        err.kind(),
        std::io::ErrorKind::InvalidData,
        "the read error is propagated as itself, got: {err}"
    );

    assert_eq!(
        std::fs::read(out.path().join("lib.rs")).unwrap(),
        raw,
        "the unreadable file must be byte-identical"
    );
    assert!(
        !out.path().join("Cargo.toml").exists(),
        "an aborted build writes neither crate file"
    );
    assert_eq!(
        emitted_package_sources(out.path()),
        Vec::<String>::new(),
        "an aborted build writes no package source either"
    );
}

/// The other direction: a file a previous build wrote carries the marker, so
/// rebuilding into the same output directory overwrites it. Without this, the
/// refusal above would make a second build of any output directory fail.
#[test]
fn a_previously_generated_crate_root_is_overwritten() {
    let out = tempfile::tempdir().expect("temp dir");
    std::fs::write(
        out.path().join("lib.rs"),
        "// Generated by ridlc. Do not edit.\n\n// stale content from an earlier build\n",
    )
    .expect("the stale crate root is written");
    std::fs::write(
        out.path().join("Cargo.toml"),
        "# Generated by ridlc. Do not edit.\n[package]\nname = \"stale\"\n",
    )
    .expect("the stale manifest is written");

    let run = ridlc::run_build(
        Path::new("tests/corpus/veh-common"),
        out.path(),
        &[Emit::Rust],
        false.into(),
    )
    .expect("build runs");
    assert!(
        !run.has_error(),
        "expected no error, got: {:?}",
        run.diagnostics
    );

    let lib = std::fs::read_to_string(out.path().join("lib.rs")).unwrap();
    assert!(
        !lib.contains("stale content") && lib.contains("#[path = \"veh.common.rs\"]"),
        "a marked crate root is overwritten, was:\n{lib}"
    );
    let manifest = std::fs::read_to_string(out.path().join("Cargo.toml")).unwrap();
    assert!(
        manifest.contains("name = \"veh_common\""),
        "a marked manifest is overwritten, was:\n{manifest}"
    );
}

const CABIN_SOURCE: &str = "package veh.cabin\n\ntype Speed : km/h [0.0..250.0 step 0.5]\n";

/// A package build of `veh.cabin`, with an optional header file, into `out`.
fn build_cabin(src: &Path, out: &Path, header: Option<&str>) {
    let package_dir = write_package_fixture(src, "veh.cabin", CABIN_SOURCE);
    let manifest = package_dir.join("ridl.toml");
    let mut text = std::fs::read_to_string(&manifest).unwrap();
    if let Some(header) = header {
        text.push_str("\n[codegen]\nheader-file = \"H.txt\"\n");
        std::fs::write(package_dir.join("H.txt"), header).unwrap();
    }
    std::fs::write(&manifest, text).unwrap();
    let run = ridlc::run_build(&package_dir, out, &[Emit::Rust], false.into()).expect("build runs");
    assert!(
        !run.has_error(),
        "expected no error, got: {:?}",
        run.diagnostics
    );
}

/// A package build names the manifest's package in the marker of both crate
/// files, and `lib.rs` switches no lint off at the crate root: each allow is
/// on the generated item that needs it.
#[test]
fn crate_files_begin_with_the_generated_marker() {
    let src = tempfile::tempdir().expect("temp dir");
    let out = tempfile::tempdir().expect("temp dir");
    build_cabin(src.path(), out.path(), None);

    let lib = std::fs::read_to_string(out.path().join("lib.rs")).unwrap();
    assert!(
        lib.starts_with("// @generated by ridl from package veh.cabin. Do not edit.\n"),
        "lib.rs was:\n{lib}"
    );
    assert!(!lib.contains("#![allow("), "lib.rs was:\n{lib}");
    let manifest = std::fs::read_to_string(out.path().join("Cargo.toml")).unwrap();
    assert!(
        manifest.starts_with("# @generated by ridl from package veh.cabin. Do not edit.\n"),
        "Cargo.toml was:\n{manifest}"
    );
}

/// The project header is line 2 of both crate files, and the manifest still
/// parses as TOML.
#[test]
fn crate_files_carry_the_project_header() {
    let src = tempfile::tempdir().expect("temp dir");
    let out = tempfile::tempdir().expect("temp dir");
    build_cabin(
        src.path(),
        out.path(),
        Some("Copyright Acme\nSPDX-License-Identifier: MIT\n"),
    );

    let lib = std::fs::read_to_string(out.path().join("lib.rs")).unwrap();
    assert_eq!(
        lib.lines().nth(1),
        Some("// Copyright Acme"),
        "lib.rs was:\n{lib}"
    );
    let manifest = std::fs::read_to_string(out.path().join("Cargo.toml")).unwrap();
    assert_eq!(
        manifest.lines().nth(1),
        Some("# Copyright Acme"),
        "Cargo.toml was:\n{manifest}"
    );
    toml::from_str::<toml::Table>(&manifest).expect("the manifest parses");
}

/// A directory written by an earlier release, with the old markers, is
/// overwritten and not refused.
#[test]
fn an_old_marker_output_dir_is_overwritten() {
    let src = tempfile::tempdir().expect("temp dir");
    let out = tempfile::tempdir().expect("temp dir");
    std::fs::write(
        out.path().join("lib.rs"),
        "// Generated by ridlc. Do not edit.\n\n// old\n",
    )
    .unwrap();
    std::fs::write(
        out.path().join("Cargo.toml"),
        "# Generated by ridlc. Do not edit.\n[package]\nname = \"old\"\n",
    )
    .unwrap();
    build_cabin(src.path(), out.path(), None);

    let lib = std::fs::read_to_string(out.path().join("lib.rs")).unwrap();
    assert!(
        lib.starts_with("// @generated by ridl from package veh.cabin."),
        "was:\n{lib}"
    );
    let manifest = std::fs::read_to_string(out.path().join("Cargo.toml")).unwrap();
    assert!(
        manifest.starts_with("# @generated by ridl from package veh.cabin."),
        "was:\n{manifest}"
    );
}

/// A changed header leaves the marker in place, so the next build overwrites.
#[test]
fn a_header_change_does_not_refuse() {
    let src = tempfile::tempdir().expect("temp dir");
    let out = tempfile::tempdir().expect("temp dir");
    build_cabin(src.path(), out.path(), Some("Header A"));
    build_cabin(src.path(), out.path(), Some("Header B"));

    let lib = std::fs::read_to_string(out.path().join("lib.rs")).unwrap();
    assert_eq!(
        lib.lines().nth(1),
        Some("// Header B"),
        "lib.rs was:\n{lib}"
    );
}

/// THE REAL PROOF: the emitted crate root actually compiles with `rustc`,
/// which is the only thing that proves the module tree resolves — including
/// every `crate::…` cross-package reference the packages make to each other.
/// `compile_crate_root` passes `--extern ridl_rt`, because every generated
/// named scalar names `::ridl_rt::payload::Violation` from its `new`.
#[test]
fn emitted_lib_rs_compiles_with_rustc() {
    let out = tempfile::tempdir().expect("temp dir");
    let run = ridlc::run_build(
        Path::new("tests/corpus/veh-cluster"),
        out.path(),
        &[Emit::Rust],
        false.into(),
    )
    .expect("build runs");
    assert!(
        !run.has_error(),
        "expected no error, got: {:?}",
        run.diagnostics
    );

    compile_crate_root(out.path());
}

/// A package referencing `ridl.std` makes the build write `ridl.std.rs`
/// (issue #190); `lib.rs` must make it reachable as `crate::ridl::std`, or the
/// crate the other packages reference from does not compile.
#[test]
fn ridl_std_is_reachable_from_lib_rs() {
    let out = tempfile::tempdir().expect("temp dir");
    let run = ridlc::run_build(
        Path::new("tests/corpus/veh-common"),
        out.path(),
        &[Emit::Rust],
        false.into(),
    )
    .expect("build runs");
    assert!(
        !run.has_error(),
        "expected no error, got: {:?}",
        run.diagnostics
    );

    assert!(
        out.path().join("ridl.std.rs").exists(),
        "the fixture references ridl.std, so the build must write ridl.std.rs"
    );

    let lib = std::fs::read_to_string(out.path().join("lib.rs")).unwrap();
    assert!(
        lib.contains("#[path = \"ridl.std.rs\"]") && lib.contains("pub mod std"),
        "lib.rs must make ridl.std.rs reachable as crate::ridl::std, was:\n{lib}"
    );
}

/// Single-file mode (no manifest anywhere up the tree) keeps writing only
/// `<stem>.rs`, matching the documented single-file asymmetry on
/// `Emit::TypeScript` — it never writes `Cargo.toml` or `lib.rs`.
#[test]
fn single_file_mode_writes_neither_manifest_nor_lib_rs() {
    let out = tempfile::tempdir().expect("temp dir");
    let entry_dir = tempfile::tempdir().expect("temp entry dir");
    let entry = entry_dir.path().join("standalone.typl");
    std::fs::write(
        &entry,
        "package standalone\ntype Speed: km/h [0.0..250.0 step 0.5]\n",
    )
    .unwrap();

    let run =
        ridlc::run_build(&entry, out.path(), &[Emit::Rust], false.into()).expect("build runs");
    assert!(
        !run.has_error(),
        "expected no error, got: {:?}",
        run.diagnostics
    );

    assert!(out.path().join("standalone.rs").exists());
    assert!(!out.path().join("Cargo.toml").exists());
    assert!(!out.path().join("lib.rs").exists());
}

/// The generated crate name comes from the manifest's `[package]` name with
/// every `.` replaced by `_`, since a dotted ridl package name (`veh.common`)
/// is not a legal Cargo package name.
#[test]
fn crate_name_replaces_dots_with_underscores() {
    let out = tempfile::tempdir().expect("temp dir");
    let run = ridlc::run_build(
        Path::new("tests/corpus/veh-common"),
        out.path(),
        &[Emit::Rust],
        false.into(),
    )
    .expect("build runs");
    assert!(
        !run.has_error(),
        "expected no error, got: {:?}",
        run.diagnostics
    );

    let manifest = std::fs::read_to_string(out.path().join("Cargo.toml")).unwrap();
    assert!(
        manifest.contains("name = \"veh_common\""),
        "manifest was:\n{manifest}"
    );
}

/// (driftsys/ridl#760) An entry inside a workspace member gets the same crate
/// name as an entry at the workspace root: `find_root` walks from the member
/// up to the workspace, and a `[workspace]` manifest names no package, so the
/// name falls back to `ridl_generated` rather than taking the member's. This
/// is the path the root-package name now travels on `LoadedWorkspace`, so it
/// is pinned here rather than left to the two cases either side of it.
#[test]
fn crate_name_of_a_member_entry_is_the_workspace_fallback() {
    let out = tempfile::tempdir().expect("temp dir");
    let run = ridlc::run_build(
        Path::new("tests/corpus/workspace-two-members/member-common"),
        out.path(),
        &[Emit::Rust],
        false.into(),
    )
    .expect("build runs");
    assert!(
        !run.has_error(),
        "expected no error, got: {:?}",
        run.diagnostics
    );

    let manifest = std::fs::read_to_string(out.path().join("Cargo.toml")).unwrap();
    assert!(
        manifest.contains("name = \"ridl_generated\""),
        "manifest was:\n{manifest}"
    );
}

/// A `[workspace]` manifest names no package, so the generated crate falls
/// back to `ridl_generated`.
#[test]
fn crate_name_falls_back_for_a_workspace_manifest() {
    let out = tempfile::tempdir().expect("temp dir");
    let run = ridlc::run_build(
        Path::new("tests/corpus/workspace-two-members"),
        out.path(),
        &[Emit::Rust],
        false.into(),
    )
    .expect("build runs");
    assert!(
        !run.has_error(),
        "expected no error, got: {:?}",
        run.diagnostics
    );

    let manifest = std::fs::read_to_string(out.path().join("Cargo.toml")).unwrap();
    assert!(
        manifest.contains("name = \"ridl_generated\""),
        "manifest was:\n{manifest}"
    );
}

/// The `ridl-rt` dependency requirement in the emitted manifest and
/// `crates/ridl-rt`'s own version must agree on major and minor, or the
/// generated crate could pin a `ridl-rt` release that predates the API the
/// codegen it emits actually needs. `ridlc` cannot read
/// `crates/ridl-rt/Cargo.toml` at run time — it is an installed binary with no
/// access to this repository's sources — so the manifest string is a literal;
/// this test is what keeps the literal and the crate's real version from
/// drifting apart silently (Task 7's own rationale for reading the version at
/// emit time, redirected into a guard test instead).
///
/// `ridl-rt` shares the workspace version (ADR-0007 decision 14's 2026-09-21
/// amendment) rather than pinning one of its own, so its manifest says
/// `version.workspace = true`, not a literal string; `PackageVersion` reads
/// through that indirection to the root manifest's `[workspace.package]`.
#[test]
fn ridl_rt_version_requirement_matches_the_crate() {
    let requirement = ridl_rt_requirement();
    // The requirement carries one `ridl-rt` feature per encoding the
    // manifest's `[backend.rust]` table names, and none for this fixture.
    // Only the version half is what this test guards, so it matches the
    // version string inside the dependency table rather than the whole line;
    // `cargo_toml_enables_one_feature_per_encoding` and
    // `cargo_toml_has_no_feature_for_types_only` pin the whole line.
    let expected = format!("ridl-rt = {{ version = \"{requirement}\"");

    let out = tempfile::tempdir().expect("temp dir");
    let run = ridlc::run_build(
        Path::new("tests/corpus/veh-common"),
        out.path(),
        &[Emit::Rust],
        false.into(),
    )
    .expect("build runs");
    assert!(
        !run.has_error(),
        "expected no error, got: {:?}",
        run.diagnostics
    );
    let manifest = std::fs::read_to_string(out.path().join("Cargo.toml")).unwrap();
    assert!(
        manifest.contains(&expected),
        "expected `{expected}` in the emitted manifest, got:\n{manifest}"
    );
}

/// The `ridl-rt` requirement the emitted manifest is expected to carry,
/// `<major>.<minor>` of the workspace version `crates/ridl-rt/Cargo.toml`
/// inherits, or the full version for a pre-release (see
/// `requirement_for_version`). Every test that pins a `ridl-rt = ...` line
/// reads it from here, so a release moves only the literal in
/// `render_cargo_toml`.
fn ridl_rt_requirement() -> String {
    #[derive(serde::Deserialize)]
    struct CargoManifest {
        package: CargoPackage,
    }
    #[derive(serde::Deserialize)]
    struct CargoPackage {
        version: PackageVersion,
    }
    #[derive(serde::Deserialize)]
    #[serde(untagged)]
    enum PackageVersion {
        Literal(String),
        Inherited { workspace: bool },
    }

    let ridl_rt_manifest_text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../ridl-rt/Cargo.toml"
    ))
    .expect("crates/ridl-rt/Cargo.toml must exist");
    let ridl_rt_manifest: CargoManifest = toml::from_str(&ridl_rt_manifest_text)
        .expect("crates/ridl-rt/Cargo.toml must be valid TOML");
    let version = match ridl_rt_manifest.package.version {
        PackageVersion::Literal(version) => version,
        PackageVersion::Inherited { workspace: true } => {
            let root_manifest_text =
                std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../Cargo.toml"))
                    .expect("the workspace root Cargo.toml must exist");
            let root_manifest: RootManifest = toml::from_str(&root_manifest_text)
                .expect("the workspace root Cargo.toml must be valid TOML");
            root_manifest.workspace.package.version
        }
        PackageVersion::Inherited { workspace: false } => {
            panic!("crates/ridl-rt/Cargo.toml: version is a table but not `{{ workspace = true }}`")
        }
    };

    #[derive(serde::Deserialize)]
    struct RootManifest {
        workspace: RootWorkspace,
    }
    #[derive(serde::Deserialize)]
    struct RootWorkspace {
        package: RootWorkspacePackage,
    }
    #[derive(serde::Deserialize)]
    struct RootWorkspacePackage {
        version: String,
    }

    requirement_for_version(&version)
}

/// `<major>.<minor>` of `version`, or `version` itself when it is a
/// pre-release: a `0.15` requirement does not match `0.15.0-rc.1`.
/// `just release-sync` writes the requirement by the same rule.
fn requirement_for_version(version: &str) -> String {
    if version.contains('-') {
        return version.to_string();
    }
    let mut segments = version.split('.');
    let major = segments
        .next()
        .expect("a semver version has a major segment");
    let minor = segments
        .next()
        .expect("a semver version has a minor segment");
    format!("{major}.{minor}")
}

#[test]
fn the_ridl_rt_requirement_of_a_pre_release_is_the_full_version() {
    assert_eq!(requirement_for_version("0.15.0"), "0.15");
    assert_eq!(requirement_for_version("0.15.0-rc.1"), "0.15.0-rc.1");
    assert_eq!(requirement_for_version("1.0.0-beta.2"), "1.0.0-beta.2");
}

/// The `regex` requirement in the emitted manifest and the `regex` version the
/// checker compiles patterns with (TYPL-220) must agree on major and minor.
/// The checker's version is the one the workspace's `Cargo.lock` resolves,
/// not the requirement in `[workspace.dependencies]`: a `cargo update` can
/// move the lockfile to a later minor and leave the requirement as it is
/// (driftsys/ridl#605). A consumer that resolves an older `regex` than the
/// checker's could refuse a pattern the checker accepted, and the generated
/// `Regex::new(..).expect(..)` would panic: `regex` before 1.8 refuses
/// `(?<name>…)` and `\/`, which TYPL-220 passes. `ridlc` cannot read the
/// workspace lockfile at run time, so the emitted requirement is a literal
/// and this test keeps the two together.
#[test]
fn regex_version_requirement_matches_the_checker() {
    #[derive(serde::Deserialize)]
    struct Lockfile {
        package: Vec<LockedPackage>,
    }
    #[derive(serde::Deserialize)]
    struct LockedPackage {
        name: String,
        version: String,
    }

    let lockfile_text =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../Cargo.lock"))
            .expect("the workspace Cargo.lock must exist");
    let lockfile: Lockfile =
        toml::from_str(&lockfile_text).expect("the workspace Cargo.lock must be valid TOML");
    let versions: Vec<&str> = lockfile
        .package
        .iter()
        .filter(|package| package.name == "regex")
        .map(|package| package.version.as_str())
        .collect();
    let [version] = versions[..] else {
        panic!(
            "the workspace Cargo.lock must resolve exactly one `regex` crate, the one the \
             checker links; got: {versions:?}"
        )
    };
    let mut segments = version.split('.');
    let major = segments.next().expect("a version has a major segment");
    let minor = segments
        .next()
        .expect("the locked `regex` version names a minor segment");
    let expected = format!("regex = {{ version = \"{major}.{minor}\"");

    let out = tempfile::tempdir().expect("temp dir");
    let run = ridlc::run_build(
        Path::new("tests/corpus/veh-common"),
        out.path(),
        &[Emit::Rust],
        false.into(),
    )
    .expect("build runs");
    assert!(
        !run.has_error(),
        "expected no error, got: {:?}",
        run.diagnostics
    );
    let manifest = std::fs::read_to_string(out.path().join("Cargo.toml")).unwrap();
    assert!(
        manifest.contains(&expected),
        "expected `{expected}` in the emitted manifest, got:\n{manifest}"
    );
}

/// Writes a two-package workspace into `dir` and returns its root: `px.a`
/// holding `source_a`, `px.b` holding `source_b`. The two package
/// directories and the workspace manifest are what `run_build` needs to see
/// both packages in one build, which is the condition under which a
/// cross-package reference resolves at all.
fn write_two_package_workspace(dir: &Path, source_a: &str, source_b: &str) -> PathBuf {
    std::fs::write(
        dir.join("ridl.toml"),
        "[workspace]\nmembers = [\"a\", \"b\"]\n\n[backend.rust]\nencodings = [\"flatbuffers\"]\n",
    )
    .expect("the workspace manifest is written");
    for (member, name, source) in [("a", "px.a", source_a), ("b", "px.b", source_b)] {
        let member_dir = dir.join(member);
        std::fs::create_dir_all(&member_dir).expect("the member directory is created");
        std::fs::write(
            member_dir.join("ridl.toml"),
            format!("[package]\nname = \"{name}\"\nversion = \"1.0.0\"\n"),
        )
        .expect("the member manifest is written");
        std::fs::write(member_dir.join("source.ridl"), source)
            .expect("the member source is written");
    }
    dir.to_path_buf()
}

/// A **struct** and a **union arm** that reach into another package of the
/// build emit a crate that compiles (driftsys/ridl#467).
///
/// The codec names a foreign view type by a path and builds it with a struct
/// literal, so the view's fields have to be reachable from the other
/// package's module. They were private, and this was the shape that proved
/// it: the corpus's own cross-package references are all named scalars, enums
/// and enum sets, none of which has a view, so nothing else in the tree
/// reaches the struct literal at all.
///
/// The mutation that proves this test: make either field of the emitted
/// `#view` struct in `codec.rs` private again, and `rustc` reports E0451
/// twice — once per field accessor of `Line`. The union is here for a
/// different path: its arm reaches the foreign `__ridl_fb_*` free functions
/// rather than a view literal, so it is what covers their `pub(crate)`.
/// Emptying the codec's `owner_path` prefix instead fails the path assertion below, not the
/// compile, so the two assertions are independently load-bearing.
#[test]
fn a_cross_package_struct_or_union_reference_compiles() {
    let dir = tempfile::tempdir().expect("temp dir");
    let entry = write_two_package_workspace(
        dir.path(),
        "package px.a\n\nstruct Point {\n  x : integer [0..100]\n  y : integer [0..100]\n}\n",
        "package px.b\n\nimport px.a.Point\n\n\
         struct Line {\n  from : Point\n  to : Point\n}\n\n\
         union Shape {\n  point : Point\n  line : Line\n}\n",
    );
    let out = tempfile::tempdir().expect("temp dir");
    let run =
        ridlc::run_build(&entry, out.path(), &[Emit::Rust], false.into()).expect("build runs");
    assert!(
        !run.has_error(),
        "expected no error, got: {:?}",
        run.diagnostics
    );

    let source = std::fs::read_to_string(out.path().join("px.b.rs")).expect("px.b.rs is written");
    assert!(
        !source.contains("__RIDL_FB_NO_CODEC"),
        "no type here may be withheld a codec any more, got:\n{source}"
    );
    assert!(
        source.contains("crate::px::a::PointFbView"),
        "the foreign view is named by a path, got:\n{source}"
    );

    compile_crate_root(out.path());
}

/// An **interface** named `Wire` builds and the emitted crate compiles.
///
/// The descriptor emitter writes `pub struct <Interface>;` at package scope,
/// which is where the `pub type Wire` alias used to land, so interaction-face design rule 5
/// refused this package. The alias is gone (`docs/technotes/rust-backend-name-collisions.md`, decision 5, driftsys/ridl#588): every site that named it writes
/// `::ridl_rt::encoding::FlatBuffers`, so the interface's identity struct
/// collides with nothing and no name is reserved.
#[test]
fn an_interface_named_wire_compiles() {
    let dir = tempfile::tempdir().expect("temp dir");
    // Written by hand rather than through `write_package_fixture`, which
    // writes a `.typl` file: an interface is a ridl declaration and draws
    // "interaction declaration in typl context" from a typl source.
    let entry = dir.path().join("pkg");
    std::fs::create_dir_all(&entry).expect("the package directory is created");
    std::fs::write(
        entry.join("ridl.toml"),
        "[package]\nname = \"px.w\"\nversion = \"1.0.0\"\n\n[backend.rust]\nencodings = [\"flatbuffers\"]\n",
    )
    .expect("the manifest is written");
    std::fs::write(
        entry.join("source.ridl"),
        "package px.w\n\ntype Level : integer [0..100]\n\n\
         interface Wire {\n  signal level : Level @10ms\n}\n",
    )
    .expect("the source is written");
    let out = tempfile::tempdir().expect("temp dir");
    let run =
        ridlc::run_build(&entry, out.path(), &[Emit::Rust], false.into()).expect("build runs");
    assert!(
        !run.has_error(),
        "an interface named `Wire` collides with nothing, diagnostics: {:?}",
        run.diagnostics
    );
    let source = std::fs::read_to_string(out.path().join("px.w.rs")).expect("px.w.rs is written");
    assert!(
        source.contains("pub struct Wire;"),
        "the interface's identity struct is emitted, got:\n{source}"
    );
    assert!(
        !source.contains("pub type Wire"),
        "the package carries no encoding alias, got:\n{source}"
    );
    compile_crate_root(out.path());
}

/// An interface the face cannot carry is skipped with a note, and the rest of
/// the package is still emitted and still compiles (interaction-face design rule 2).
///
/// The corpus's `veh-cluster` is the fixture that exercises this without one
/// being written for it: two of its interfaces carry a contract clause the
/// translator does not accept, so a build of it emits two notes.
///
/// The mutation that proves this test: replace the `Err` arm of
/// `generate_pipeline`'s per-interface match with `Err(_) => {}`, emitting
/// nothing on a skip, and the note assertions below fail. Without this test
/// that arm — and `skipped_interface_note`, `face_gap` and `FaceGap` with it —
/// could be deleted whole and every other test would stay green.
#[test]
fn a_skipped_interface_leaves_a_note_and_the_package_still_compiles() {
    let out = tempfile::tempdir().expect("temp dir");
    let run = ridlc::run_build(
        Path::new("tests/corpus/veh-cluster"),
        out.path(),
        &[Emit::Rust],
        false.into(),
    )
    .expect("build runs");
    assert!(
        !run.has_error(),
        "a skipped interface is not an error, got: {:?}",
        run.diagnostics
    );

    let source =
        std::fs::read_to_string(out.path().join("veh.cluster.rs")).expect("the package is written");

    // The note exists, and names the interface it stands for.
    assert!(
        source.contains("__RIDL_NO_FACE_VehicleStatus"),
        "a skipped interface leaves a note naming it, got:\n{source}"
    );
    assert!(
        source.contains("Interface `VehicleStatus` carries no generated interaction face."),
        "the note names the interface in prose, got:\n{source}"
    );
    // It carries a reason and what the source can change to get a face,
    // which is what makes it a note rather than a silent omission.
    assert!(
        source.contains("The emitter refused it:"),
        "the note carries the refusal's own reason, got:\n{source}"
    );
    // The owner line must match the reason above it. `VehicleStatus` has a
    // call-shape gap *and* an untranslatable clause, and the refusal that
    // stopped it is the clause — so a note that reads the interface instead
    // of the refusal names the call-shape gap under a clause reason, which is
    // what this pins.
    let note = source
        .split("const __RIDL_NO_FACE_VehicleStatus")
        .next()
        .expect("the note precedes its constant");
    let note = &note[note
        .rfind("Interface `VehicleStatus`")
        .expect("the note's headline")..];
    assert!(
        note.contains("cannot translate contract clause"),
        "this interface is skipped for a clause, got:\n{note}"
    );
    assert!(
        note.contains("which the face is built on"),
        "a public note's trailer names the face, got:\n{note}"
    );
    assert!(
        note.contains("a form or an operand that the backend does not render")
            && !note.contains("A call the face cannot carry"),
        "the owner line must name the clause gap, not the call-shape one, \
         got:\n{note}"
    );
    // A generated doc cites no issue (the generated-code documentation
    // design, "Maintainer notes").
    assert!(!note.contains("driftsys/ridl"), "{note}");
    // A run of literal spaces inside a note is a broken line continuation in
    // the emitter's string, which reaches the reader's source. Both notes are
    // checked: `VehicleStatus` carries the clause owner line, and
    // `WheelDiagnostics`, which is `internal`, carries the internal one. They
    // are separate string literals, so checking one leaves the other free to
    // break. The call-shape and unowned owner lines are checked the same way
    // by the `skipped_interface_note` unit tests in
    // `crates/ridl-backend-rust/src/tests.rs`, because no interface of this
    // corpus reaches them.
    let internal_note = source
        .split("const __RIDL_NO_FACE_WheelDiagnostics")
        .next()
        .expect("the note precedes its constant");
    let internal_note = &internal_note[internal_note
        .rfind("Interface `WheelDiagnostics`")
        .expect("the internal note's headline")..];
    // `WheelDiagnostics` is `internal`: it never gets a face, so its note
    // names the lost descriptors and the refusal reason, not a face gap. Its
    // refusal is its `fixed` member, whose payload is an array of a tuple and
    // not a named type; its calls are carried by their induced argument and
    // reply structs.
    assert!(
        internal_note.contains("carries no generated interaction descriptors"),
        "the internal interface's note names its descriptors, got:\n{internal_note}"
    );
    assert!(
        internal_note.contains("fixed `tickBounds`'s payload must be a named type")
            && !internal_note.contains("driftsys/ridl"),
        "the refusal reason names the `fixed` payload and no issue, got:\n{internal_note}"
    );
    assert!(
        internal_note.contains("The interface is `internal`, so it has no face in any case"),
        "the note says an internal interface has no face, got:\n{internal_note}"
    );
    assert!(
        !internal_note.contains("which the face is built on"),
        "the internal note names no face in its trailer, got:\n{internal_note}"
    );
    for (which, text) in [("clause", note), ("internal", internal_note)] {
        assert!(
            !text.contains("     "),
            "the {which} note may not carry a run of literal spaces from a \
             broken string continuation, got:\n{text}"
        );
    }

    // The skip is per interface: the package's other interfaces keep their
    // face, and its payload types are unaffected.
    assert!(
        source.contains("pub struct Client"),
        "an interface the face can carry still gets one, got:\n{source}"
    );

    compile_crate_root(out.path());
}

/// Writes a single package manifested `p`, whose subdirectories `self/` and
/// `self_/` become the packages `p.self` and `p.self_` under the
/// package↔directory law (`load_package_tree`, ADR-0002 §1) — the shape of
/// X-1f, `docs/technotes/rust-backend-name-collisions.md`: a package name whose
/// last segment is a keyword-escape target (`self`) alongside one whose last
/// segment is that target with a trailing underscore already on it
/// (`self_`). MANI-006 (`is_valid_package_name`) checks only the manifest's
/// own `[package] name`, `p`; a subdirectory's name is never run through it,
/// so `self_` reaches the package tree with no diagnostic.
fn write_self_package(dir: &Path) -> PathBuf {
    let root = dir.join("p");
    std::fs::create_dir_all(root.join("self")).expect("the self directory is created");
    std::fs::create_dir_all(root.join("self_")).expect("the self_ directory is created");
    std::fs::write(
        root.join("ridl.toml"),
        "[package]\nname = \"p\"\nversion = \"1.0.0\"\n",
    )
    .expect("the manifest is written");
    std::fs::write(
        root.join("self/source.ridl"),
        "package p.self\n\ntype A : integer [0..100]\n",
    )
    .expect("p.self's source is written");
    std::fs::write(
        root.join("self_/source.ridl"),
        "package p.self_\n\ntype B : integer [0..100]\n",
    )
    .expect("p.self_'s source is written");
    root
}

/// Packages `p.self` and `p.self_` both build and both reach the crate tree
/// (`docs/technotes/rust-backend-name-collisions.md`, decision 7, X-1f, driftsys/ridl#583).
///
/// `module_segment("self")` and `module_segment("self_")` are `self_` and
/// `self__` — the same injective escape [`the_keyword_escape_is_injective`]
/// (`ridl-backend-rust/src/tests.rs`) pins for a declaration — so
/// `render_lib_rs`'s per-segment `BTreeMap` gets two distinct keys instead of
/// reusing one node for both packages. Before the escape was injective,
/// `module_segment` sent both segments to `self_`: `render_lib_rs` visited
/// `p.self` first and wrote its file to that node, then visited `p.self_` and
/// overwrote the same node's file with its own, so `lib.rs` held one module
/// naming `p.self_.rs` and `p.self` was not in the crate at all, with no
/// error from `ridl check` or `ridl build` (recorded as the fail-before
/// evidence for this test, since the old code is only reachable from a
/// checkout of the commit before this fix).
#[test]
fn packages_named_self_and_self_underscore_both_reach_the_crate_tree() {
    let dir = tempfile::tempdir().expect("temp dir");
    let entry = write_self_package(dir.path());

    let out = tempfile::tempdir().expect("temp dir");
    let run =
        ridlc::run_build(&entry, out.path(), &[Emit::Rust], false.into()).expect("build runs");
    assert!(
        !run.has_error(),
        "expected no error, got: {:?}",
        run.diagnostics
    );

    let mut lib = std::fs::read_to_string(out.path().join("lib.rs")).expect("lib.rs is written");
    assert!(
        lib.contains("pub mod self_;"),
        "`p.self` must reach the crate tree as `self_`, lib.rs was:\n{lib}"
    );
    assert!(
        lib.contains("pub mod self__;"),
        "`p.self_` must reach the crate tree as `self__`, lib.rs was:\n{lib}"
    );

    lib.push_str("\nfn consumer(_a: p::self_::A, _b: p::self__::B) {}\n");
    std::fs::write(out.path().join("lib.rs"), &lib).expect("the consumer is appended");
    compile_crate_root(out.path());
}

/// Writes a single package manifested `veh` that declares a type `common`,
/// with a subdirectory `common/` that becomes the package `veh.common` — the
/// shape of X-18, `docs/technotes/rust-backend-name-collisions.md`
/// (driftsys/ridl#416). Package `veh.common` names the type `veh.common`
/// two ways: as a struct field, and as an interface's signal payload, so the
/// codec, the descriptors and the face name it too. The fixture declares no
/// constant of that type.
fn write_type_named_like_child_package(dir: &Path) -> PathBuf {
    let root = dir.join("veh");
    std::fs::create_dir_all(root.join("common")).expect("the common directory is created");
    std::fs::write(
        root.join("ridl.toml"),
        "[package]\nname = \"veh\"\nversion = \"1.0.0\"\n",
    )
    .expect("the manifest is written");
    std::fs::write(
        root.join("veh.ridl"),
        "package veh\n\ntype common : integer [0..100]\n",
    )
    .expect("veh's source is written");
    std::fs::write(
        root.join("common/common.ridl"),
        "package veh.common\n\nimport veh.common as Common\n\n\
         struct Uses {\n  c : Common\n}\n\n\
         interface Gauge {\n  signal level : Common @10ms\n}\n",
    )
    .expect("veh.common's source is written");
    root
}

/// A type named like its child package builds, the emitted crate compiles, and
/// a consumer names the type through `__ridl_package` (`docs/technotes/rust-backend-name-collisions.md`, X-18, driftsys/ridl#416).
///
/// Rust keeps one type namespace per module, and the child package module
/// `veh::common` is declared there explicitly, so it hides the type `common`
/// that `pub use __ridl_package::*;` re-exports under the same name. Before
/// this fix every reference to the type was written `crate::veh::common` and
/// rustc refused the crate with E0573 (expected type, found module). The
/// reference is now written through the package's own module,
/// `crate::veh::__ridl_package::common`, and that module is
/// `#[doc(hidden)] pub` so the consumer below can write the same path.
#[test]
fn a_type_named_like_its_child_package_is_named_through_ridl_package() {
    let dir = tempfile::tempdir().expect("temp dir");
    let entry = write_type_named_like_child_package(dir.path());

    let out = tempfile::tempdir().expect("temp dir");
    let run =
        ridlc::run_build(&entry, out.path(), &[Emit::Rust], false.into()).expect("build runs");
    assert!(
        !run.has_error(),
        "expected no error, got: {:?}",
        run.diagnostics
    );

    let mut lib = std::fs::read_to_string(out.path().join("lib.rs")).expect("lib.rs is written");
    lib.push_str("\npub fn consumer(_c: veh::__ridl_package::common, _u: veh::common::Uses) {}\n");
    std::fs::write(out.path().join("lib.rs"), &lib).expect("the consumer is appended");
    compile_crate_root(out.path());

    let source = std::fs::read_to_string(out.path().join("veh.common.rs"))
        .expect("veh.common.rs is written");
    assert!(
        source.contains("crate::veh::__ridl_package::common"),
        "a reference to the type `veh.common` is written through `__ridl_package`, got:\n{source}"
    );
    assert!(
        !source.contains("crate::veh::common"),
        "no reference names the type as `crate::veh::common`, which is the child module, \
         got:\n{source}"
    );
}

/// Writes a single package manifested `veh` that declares a struct `Reading`,
/// with a subdirectory `ReadingFbView/` that becomes the package
/// `veh.ReadingFbView`, whose own struct holds a `veh.Reading`. The codec
/// reads that field through the view `ReadingFbView` of package `veh`, which
/// is the name the child package's module takes in the crate tree.
fn write_view_named_like_child_package(dir: &Path) -> PathBuf {
    let root = dir.join("veh");
    std::fs::create_dir_all(root.join("ReadingFbView")).expect("the child directory is created");
    std::fs::write(
        root.join("ridl.toml"),
        "[package]\nname = \"veh\"\nversion = \"1.0.0\"\n\n[backend.rust]\nencodings = [\"flatbuffers\"]\n",
    )
    .expect("the manifest is written");
    std::fs::write(
        root.join("veh.ridl"),
        "package veh\n\ntype Level : integer [0..100]\n\nstruct Reading {\n  level : Level\n}\n",
    )
    .expect("veh's source is written");
    std::fs::write(
        root.join("ReadingFbView/child.ridl"),
        "package veh.ReadingFbView\n\nimport veh.Reading\n\nstruct Uses {\n  r : Reading\n}\n",
    )
    .expect("veh.ReadingFbView's source is written");
    root
}

/// The codec names another package's view through the same prefix as a type,
/// so a view hidden by a child package module is reached through
/// `__ridl_package` too (driftsys/ridl#416, found by the review of the pull
/// request that fixed it). Before, the codec wrote
/// `crate::veh::ReadingFbView`, which names the module, and rustc refused the
/// crate.
#[test]
fn a_view_named_like_a_child_package_is_named_through_ridl_package() {
    let dir = tempfile::tempdir().expect("temp dir");
    let entry = write_view_named_like_child_package(dir.path());

    let out = tempfile::tempdir().expect("temp dir");
    let run =
        ridlc::run_build(&entry, out.path(), &[Emit::Rust], false.into()).expect("build runs");
    assert!(
        !run.has_error(),
        "expected no error, got: {:?}",
        run.diagnostics
    );
    compile_crate_root(out.path());

    let source = std::fs::read_to_string(out.path().join("veh.ReadingFbView.rs"))
        .expect("veh.ReadingFbView.rs is written");
    assert!(
        source.contains("crate::veh::__ridl_package::ReadingFbView"),
        "the view of `veh.Reading` is named through `__ridl_package`, got:\n{source}"
    );
    assert!(
        source.contains("crate::veh::Reading"),
        "the type `veh.Reading` itself is hidden by nothing and keeps its direct path, \
         got:\n{source}"
    );
}

/// Writes a single package manifested `veh` that declares an interface
/// `Climate`, whose face module is `climate`, with a subdirectory `climate/`
/// that becomes the package `veh.climate`.
fn write_face_named_like_child_package(dir: &Path) -> PathBuf {
    let root = dir.join("veh");
    std::fs::create_dir_all(root.join("climate")).expect("the child directory is created");
    std::fs::write(
        root.join("ridl.toml"),
        "[package]\nname = \"veh\"\nversion = \"1.0.0\"\n\n[backend.rust]\nencodings = [\"flatbuffers\"]\n",
    )
    .expect("the manifest is written");
    std::fs::write(
        root.join("veh.ridl"),
        "package veh\n\ntype Level : integer [0..100]\n\n\
         interface Climate {\n  signal level : Level @10ms\n}\n",
    )
    .expect("veh's source is written");
    std::fs::write(
        root.join("climate/climate.ridl"),
        "package veh.climate\n\ntype Mode : integer [0..3]\n",
    )
    .expect("veh.climate's source is written");
    root
}

/// A face module named like a child package is hidden at `veh::climate`,
/// which names the child package's module, and is reachable as
/// `veh::__ridl_package::climate` (driftsys/ridl#416). Generated code never
/// names a face module by a path from another module, so the crate compiles
/// with no change; this pins the path a consumer writes instead.
#[test]
fn a_face_module_named_like_a_child_package_is_reachable_through_ridl_package() {
    let dir = tempfile::tempdir().expect("temp dir");
    let entry = write_face_named_like_child_package(dir.path());

    let out = tempfile::tempdir().expect("temp dir");
    let run =
        ridlc::run_build(&entry, out.path(), &[Emit::Rust], false.into()).expect("build runs");
    assert!(
        !run.has_error(),
        "expected no error, got: {:?}",
        run.diagnostics
    );

    let mut lib = std::fs::read_to_string(out.path().join("lib.rs")).expect("lib.rs is written");
    lib.push_str(
        "\npub use veh::__ridl_package::climate::Client as ClimateClient;\n\
         pub fn consumer(_m: veh::climate::Mode) {}\n",
    );
    std::fs::write(out.path().join("lib.rs"), &lib).expect("the consumer is appended");
    compile_crate_root(out.path());
}

/// A one-package fixture with an interface, whose manifest ends with
/// `manifest_tail`: a package that carries a codec, descriptors and a face
/// when its `[backend.rust]` table names an encoding, and the domain types
/// only when no table names one for the Rust backend.
fn write_interface_fixture(dir: &Path, manifest_tail: &str) -> PathBuf {
    let package_dir = dir.join("pkg");
    std::fs::create_dir_all(&package_dir).expect("the package directory is created");
    std::fs::write(
        package_dir.join("ridl.toml"),
        format!("[package]\nname = \"veh.cabin\"\nversion = \"1.0.0\"\n{manifest_tail}"),
    )
    .expect("the manifest is written");
    std::fs::write(
        package_dir.join("source.ridl"),
        "package veh.cabin\n\ntype Level : integer [0..100]\n\ninterface Cabin {\n  signal level : Level @10ms\n}\n",
    )
    .expect("the source is written");
    package_dir
}

/// `--emit rust` of `entry` into `out`, with no error drawn.
fn build_rust(entry: &Path, out: &Path) {
    let run = ridlc::run_build(entry, out, &[Emit::Rust], false.into()).expect("build runs");
    assert!(
        !run.has_error(),
        "expected no error, got: {:?}",
        run.diagnostics
    );
}

/// The `ridl-rt` dependency line of the manifest a build wrote to `out`.
fn ridl_rt_line(out: &Path) -> String {
    let manifest = std::fs::read_to_string(out.join("Cargo.toml")).expect("Cargo.toml is written");
    manifest
        .lines()
        .find(|line| line.starts_with("ridl-rt = "))
        .unwrap_or_else(|| panic!("the manifest names ridl-rt, was:\n{manifest}"))
        .to_string()
}

/// The two markers a codec brings into a package's generated source: a
/// `Payload` implementation and the interface descriptor the face reads.
const CODEC_MARKERS: [&str; 2] = ["Payload<", "impl ::ridl_rt::contract::Interface"];

/// `[backend.rust] encodings = ["flatbuffers"]` enables the `flatbuffers`
/// feature of `ridl-rt` in the generated manifest, and the package carries
/// the codec and the descriptors: the table's `rust` key is the one the Rust
/// emit reads.
#[test]
fn cargo_toml_enables_one_feature_per_encoding() {
    let dir = tempfile::tempdir().expect("temp dir");
    let entry = write_interface_fixture(
        dir.path(),
        "\n[backend.rust]\nencodings = [\"flatbuffers\"]\n",
    );
    let out = tempfile::tempdir().expect("temp dir");
    build_rust(&entry, out.path());

    assert_eq!(
        ridl_rt_line(out.path()),
        format!(
            r#"ridl-rt = {{ version = "{}", features = ["flatbuffers"] }}"#,
            ridl_rt_requirement()
        )
    );
    let source =
        std::fs::read_to_string(out.path().join("veh.cabin.rs")).expect("veh.cabin.rs is written");
    for marker in CODEC_MARKERS {
        assert!(
            source.contains(marker),
            "the table's encoding reaches the Rust backend, so the package carries `{marker}`, \
             got:\n{source}"
        );
    }
    compile_crate_root(out.path());
}

/// No `[backend.rust]` table is a types-only build: the generated manifest
/// enables no `ridl-rt` feature, and the package carries no codec and no
/// descriptor.
#[test]
fn cargo_toml_has_no_feature_for_types_only() {
    let dir = tempfile::tempdir().expect("temp dir");
    let entry = write_interface_fixture(dir.path(), "");
    let out = tempfile::tempdir().expect("temp dir");
    build_rust(&entry, out.path());

    assert_eq!(
        ridl_rt_line(out.path()),
        format!(r#"ridl-rt = {{ version = "{}" }}"#, ridl_rt_requirement())
    );
    let source =
        std::fs::read_to_string(out.path().join("veh.cabin.rs")).expect("veh.cabin.rs is written");
    assert!(
        source.contains("pub struct Level("),
        "the domain types are emitted, got:\n{source}"
    );
    for marker in CODEC_MARKERS {
        assert!(
            !source.contains(marker),
            "a types-only build carries no `{marker}`, got:\n{source}"
        );
    }
    compile_crate_root(out.path());
}

/// A table for another backend is not the Rust backend's: with only
/// `[backend.kotlin] encodings = ["flatbuffers"]`, `--emit rust` sends the
/// Rust backend no option, the package is types only, and the generated
/// manifest enables no `ridl-rt` encoding feature.
#[test]
fn a_table_for_another_backend_leaves_the_rust_emit_types_only() {
    let dir = tempfile::tempdir().expect("temp dir");
    let entry = write_interface_fixture(
        dir.path(),
        "\n[backend.kotlin]\nencodings = [\"flatbuffers\"]\n",
    );
    let out = tempfile::tempdir().expect("temp dir");
    build_rust(&entry, out.path());

    assert_eq!(
        ridl_rt_line(out.path()),
        format!(r#"ridl-rt = {{ version = "{}" }}"#, ridl_rt_requirement())
    );
    let source =
        std::fs::read_to_string(out.path().join("veh.cabin.rs")).expect("veh.cabin.rs is written");
    assert!(
        source.contains("pub struct Level("),
        "the domain types are emitted, got:\n{source}"
    );
    for marker in CODEC_MARKERS {
        assert!(
            !source.contains(marker),
            "another backend's table reaches no Rust emit, so the package carries no \
             `{marker}`, got:\n{source}"
        );
    }
}

#[test]
fn generated_debug_forwards_only_runtime_debug() {
    for options in ["", "\n[backend.rust]\nencodings = [\"flatbuffers\"]\n"] {
        let fixture = tempfile::tempdir().unwrap();
        let entry = write_interface_fixture(fixture.path(), options);
        let out = tempfile::tempdir().unwrap();
        build_rust(&entry, out.path());
        let text = std::fs::read_to_string(out.path().join("Cargo.toml")).unwrap();
        let manifest: toml::Table = text.parse().unwrap();
        assert_eq!(
            manifest["features"].get("debug"),
            Some(&toml::Value::Array(vec![toml::Value::String(
                "ridl-rt/debug".into()
            )])),
            "debug must forward only ridl-rt/debug"
        );
        assert_eq!(
            manifest["features"]["default"].as_array().unwrap(),
            &["validate-pattern", "std"].map(|name| toml::Value::String(name.into())),
            "debug must remain opt-in"
        );
    }
}

#[test]
fn generated_instances_remain_positive_i32() {
    let out = tempfile::tempdir().unwrap();
    build_rust(Path::new("../../examples/cabin"), out.path());
    let source = std::fs::read_to_string(out.path().join("__ridl_instances.rs")).unwrap();
    let constants: Vec<_> = source
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with("pub const ") && !line.starts_with("pub const __CATALOG_"))
        .collect();
    assert_eq!(
        constants,
        [
            "pub const UNIT: i32 = 1;",
            "pub const UNIT: i32 = 2;",
            "pub const UNIT: i32 = 3;",
        ],
        "generated instance constants retain their public type and positive numbers"
    );
}

#[test]
fn generated_debug_consumer_feature_probe() {
    let fixture = tempfile::tempdir().unwrap();
    let entry = write_interface_fixture(fixture.path(), "");
    let out = tempfile::tempdir().unwrap();
    build_rust(&entry, out.path());
    let manifest_path = out.path().join("Cargo.toml");
    let mut manifest: toml::Table = std::fs::read_to_string(&manifest_path)
        .unwrap()
        .parse()
        .unwrap();
    let runtime = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../ridl-rt")
        .canonicalize()
        .unwrap();
    let runtime_path = runtime.to_str().unwrap();
    manifest.insert(
        "patch".into(),
        toml::Value::Table(toml::toml! {
            [crates-io.ridl-rt]
            path = runtime_path
        }),
    );
    std::fs::write(&manifest_path, toml::to_string(&manifest).unwrap()).unwrap();
    std::fs::create_dir(out.path().join("examples")).unwrap();
    std::fs::write(
        out.path().join("examples/debug_identity.rs"),
        "use ridl_rt::contract::InstanceNo;\n\
         fn main() {\n\
         let _ = InstanceNo::LISTENER;\n\
         let _ = InstanceNo::new(1).unwrap().twin();\n\
         }\n",
    )
    .unwrap();

    for (features, succeeds) in [
        (&[][..], false),
        (&["--features", "debug"][..], true),
        (&["--no-default-features", "--features", "debug"][..], true),
    ] {
        let output = std::process::Command::new(env!("CARGO"))
            .current_dir(out.path())
            .args(["check", "--offline", "--example", "debug_identity"])
            .args(features)
            .env("RUSTC_WRAPPER", "")
            .output()
            .expect("cargo must be runnable for the generated consumer probe");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.success(), succeeds, "{features:?}:\n{stderr}");
        if !succeeds {
            assert_eq!(stderr.matches("error[E0599]").count(), 2, "{stderr}");
        }
    }
}

/// A parent package whose own file emits no public item still compiles with
/// every warning denied. The crate root re-exports the parent's module with a
/// glob, and rustc reports a glob over a module with no public item as an
/// unused import, which `-D warnings` turns into an error.
#[test]
fn a_parent_package_with_no_public_item_compiles_denying_warnings() {
    let fixture = tempfile::tempdir().expect("temp fixture dir");
    let entry = write_prefix_package_workspace(fixture.path());
    std::fs::write(entry.join("member-veh/veh.typl"), "package veh\n")
        .expect("the parent source is rewritten");
    std::fs::write(
        entry.join("member-common/common.typl"),
        "package veh.common\n\n/// Vehicle speed over ground\ntype Speed : km/h [0.0..250.0 step 0.5]\n",
    )
    .expect("the child source is rewritten");

    let out = tempfile::tempdir().expect("temp dir");
    let run =
        ridlc::run_build(&entry, out.path(), &[Emit::Rust], false.into()).expect("build runs");
    assert!(
        !run.has_error(),
        "expected no error, got: {:?}",
        run.diagnostics
    );

    let lib = std::fs::read_to_string(out.path().join("lib.rs")).unwrap();
    assert!(
        lib.contains("pub use __ridl_package::*;"),
        "the fixture must exercise the parent re-export; lib.rs was:\n{lib}"
    );
    compile_crate_root_denying_warnings(out.path());
}

/// A constant of package `pb` typed by a named scalar of package `pa` is
/// emitted in `pb.rs` and compiles. `pa` declares four scalars, an integer, a
/// float, a boolean and a string, so a lookup that always takes the first
/// foreign declaration renders a constant of the wrong type and fails to
/// compile.
#[test]
fn a_constant_typed_by_a_scalar_of_another_package_compiles_in_the_emitted_crate() {
    let dir = tempfile::tempdir().expect("temp dir");
    let root = dir.path().join("workspace");
    for (member, package, source) in [
        (
            "member-pa",
            "pa",
            "package pa\n\ntype Level: integer [0..100] = 7\n\n\
             type Ratio: float [0.0..1.0] = 0.0\n\ntype On: boolean = false\n\n\
             type Name: string = \"\"\n",
        ),
        (
            "member-pb",
            "pb",
            "package pb\n\nimport pa.Level\nimport pa.Ratio\nimport pa.On\n\
             import pa.Name\n\nconst MAX: Level = 50\n\nconst HALF: Ratio = 0.5\n\n\
             const ENABLED: On = true\n\nconst LABEL: Name = \"cabin\"\n",
        ),
    ] {
        std::fs::create_dir_all(root.join(member)).expect("the member directory");
        std::fs::write(
            root.join(member).join("ridl.toml"),
            format!("[package]\nname = \"{package}\"\nversion = \"1.0.0\"\n"),
        )
        .expect("the member manifest is written");
        std::fs::write(root.join(member).join(format!("{package}.ridl")), source)
            .expect("the member source is written");
    }
    std::fs::write(
        root.join("ridl.toml"),
        "[workspace]\nmembers = [\"member-pa\", \"member-pb\"]\n",
    )
    .expect("the workspace manifest is written");
    let out = tempfile::tempdir().expect("temp dir");
    let run = ridlc::run_build(&root, out.path(), &[Emit::Rust], false.into()).expect("build runs");
    assert!(
        !run.has_error(),
        "expected no error, got: {:?}",
        run.diagnostics
    );
    let pb = std::fs::read_to_string(out.path().join("pb.rs")).expect("the build writes pb.rs");
    for constant in ["const MAX", "const HALF", "const ENABLED", "const LABEL"] {
        assert!(
            pb.contains(constant),
            "{constant} must be emitted, or this proof compiles nothing:\n{pb}"
        );
    }
    compile_crate_root(out.path());
}

/// A contract clause on a parameter and on a reply whose named scalar is
/// declared in another package compiles in the emitted crate: the other
/// package's newtype field is private to its module, so the clause must read
/// it through the newtype's public accessor (driftsys/ridl#1414).
#[test]
fn a_clause_on_a_scalar_of_another_package_compiles_in_the_emitted_crate() {
    let dir = tempfile::tempdir().expect("temp dir");
    let root = dir.path().join("workspace");
    for (member, package, source) in [
        (
            "member-pa",
            "pa",
            "package pa\n\ntype Level: integer [0..100] = 7\n\ntype Ratio: float [0.0..1.0] = 0.0\n",
        ),
        (
            "member-pb",
            "pb",
            "package pb\n\nimport pa.Level\nimport pa.Ratio\n\ninterface Svc {\n  \
             command set(level: Level) @[..50ms] [ require level < 100 ]\n  \
             command scale(ratio: Ratio) @[..50ms] [ require ratio <= 0.5 ]\n  \
             query peek(): Level @[..50ms] [ ensure result < 80 ]\n}\n",
        ),
    ] {
        std::fs::create_dir_all(root.join(member)).expect("the member directory");
        std::fs::write(
            root.join(member).join("ridl.toml"),
            format!("[package]\nname = \"{package}\"\nversion = \"1.0.0\"\n"),
        )
        .expect("the member manifest is written");
        std::fs::write(root.join(member).join(format!("{package}.ridl")), source)
            .expect("the member source is written");
    }
    std::fs::write(
        root.join("ridl.toml"),
        "[workspace]\nmembers = [\"member-pa\", \"member-pb\"]\n\n\
         [backend.rust]\nencodings = [\"podbuf\"]\n",
    )
    .expect("the workspace manifest is written");
    let out = tempfile::tempdir().expect("temp dir");
    let run = ridlc::run_build(&root, out.path(), &[Emit::Rust], false.into()).expect("build runs");
    assert!(
        !run.has_error(),
        "expected no error, got: {:?}",
        run.diagnostics
    );
    let pb = std::fs::read_to_string(out.path().join("pb.rs")).expect("the build writes pb.rs");
    assert!(
        pb.contains("fn require") && !pb.contains("__RIDL_NO_FACE_Svc"),
        "the face of Svc must be emitted, or this proof compiles nothing:\n{pb}"
    );
    compile_crate_root(out.path());
}

/// A package `veh.pump` whose components `Panel` and `Driver` use the
/// interface `Pump`, which the backend skips: its call carries a contract
/// clause that the face cannot translate. `Sensor` and `Display` use `Gauge`,
/// which has a generated type. `lints` is appended to the manifest.
fn write_pump_workspace(src: &Path, lints: &str) -> PathBuf {
    let dir = write_package_fixture(src, "veh.pump", "");
    std::fs::remove_file(dir.join("source.typl")).unwrap();
    std::fs::write(
        dir.join("ridl.toml"),
        format!(
            "[package]\nname = \"veh.pump\"\nversion = \"1.0.0\"\n\n\
             [backend.rust]\nencodings = [\"flatbuffers\"]\n{lints}"
        ),
    )
    .unwrap();
    std::fs::write(
        dir.join("pump.ridl"),
        "package veh.pump\n\
         /// A level.\ntype Level : integer [0..100]\n\
         /// The gauge.\ninterface Gauge {\n  /// The level.\n  signal level: Level @10ms\n}\n\
         /// The pump.\ninterface Pump {\n  /// Sets the level.\n  \
         command set(level: Level) @[..50ms] [\n    require level < 10 || level + 1 > 20\n  ]\n}\n\
         /// The gauge service.\nservice Gauging: Gauge\n\
         /// The pump service.\nservice Pumping: Pump\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("plant.rsdl"),
        "package veh.pump\n\
         /// The sensor.\ncomponent Sensor { offers Gauging }\n\
         /// The driver.\ncomponent Driver { offers Pumping }\n\
         /// The panel.\ncomponent Panel { requires Gauge\n  requires Pump }\n\
         /// The display.\ncomponent Display { requires Gauge }\n\
         /// The plant.\nsystem Plant { Sensor, Driver, Panel, Display }\n",
    )
    .unwrap();
    dir
}

/// A component that uses an interface with no generated Rust type draws
/// RSDL-808 and gets no attach table, and the crate still builds with the
/// tables of the other components.
#[test]
fn a_component_with_an_untyped_interface_draws_the_lint_and_still_builds() {
    let src = tempfile::tempdir().expect("temp dir");
    let dir = write_pump_workspace(src.path(), "");
    let out = tempfile::tempdir().expect("temp dir");
    let run = ridlc::run_build(&dir, out.path(), &[Emit::Rust], false.into()).expect("build runs");
    assert!(!run.has_error(), "{:?}", run.diagnostics);
    let mut warned: Vec<&str> = run
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.code.as_str() == "RSDL-808")
        .map(|diagnostic| diagnostic.message.as_str())
        .collect();
    warned.sort_unstable();
    assert_eq!(warned.len(), 2, "{:?}", run.diagnostics);
    assert!(
        warned[0].contains("veh.pump.Driver") && warned[0].contains("`Pump`"),
        "{warned:?}"
    );
    assert!(
        warned[1].contains("veh.pump.Panel") && warned[1].contains("`Pump`"),
        "{warned:?}"
    );
    let instances = std::fs::read_to_string(out.path().join("__ridl_instances.rs")).unwrap();
    assert!(instances.contains("pub struct Sensor;"), "{instances}");
    assert!(instances.contains("pub struct Display;"), "{instances}");
    assert!(!instances.contains("pub struct Panel;"), "{instances}");
    assert!(!instances.contains("pub struct Driver;"), "{instances}");
    compile_crate_root_denying_warnings(out.path());
}

/// `deny` makes RSDL-808 an error, so the build writes no crate files, and
/// `allow` removes it and leaves the other components their tables.
#[test]
fn the_level_of_the_untyped_interface_lint_applies() {
    for (level, errors, warned) in [("deny", true, true), ("allow", false, false)] {
        let src = tempfile::tempdir().expect("temp dir");
        let dir = write_pump_workspace(
            src.path(),
            &format!("\n[lints]\ncomponent-not-attachable = \"{level}\"\n"),
        );
        let out = tempfile::tempdir().expect("temp dir");
        let run =
            ridlc::run_build(&dir, out.path(), &[Emit::Rust], false.into()).expect("build runs");
        let raised = run
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.code.as_str() == "RSDL-808")
            .count();
        assert_eq!(run.has_error(), errors, "{level}: {:?}", run.diagnostics);
        assert_eq!(raised > 0, warned, "{level}: {:?}", run.diagnostics);
        assert_eq!(out.path().join("lib.rs").exists(), !errors, "{level}");
        if errors {
            let written: Vec<_> = std::fs::read_dir(out.path())
                .unwrap()
                .map(|entry| entry.unwrap().file_name())
                .collect();
            assert!(written.is_empty(), "{level} wrote {written:?}");
        }
    }
}

/// A workspace of two members: `veh.pump` (the entry), which holds the typed
/// interface, and `veh.plant`, which holds a component that uses an interface
/// of a service with no generated type. `lints` is the `[lints]` table of
/// `veh.plant`.
fn write_two_member_pump_workspace(src: &Path, lints: &str) -> (PathBuf, PathBuf) {
    std::fs::write(
        src.join("ridl.toml"),
        "[workspace]\nmembers = [\"pump\", \"plant\"]\n\n[backend.rust]\nencodings = [\"flatbuffers\"]\n",
    )
    .unwrap();
    let pump = src.join("pump");
    let plant = src.join("plant");
    std::fs::create_dir_all(&pump).unwrap();
    std::fs::create_dir_all(&plant).unwrap();
    std::fs::write(
        pump.join("ridl.toml"),
        "[package]\nname = \"veh.pump\"\nversion = \"1.0.0\"\n",
    )
    .unwrap();
    std::fs::write(
        pump.join("pump.ridl"),
        "package veh.pump\n\
         type Level : integer [0..100]\n\
         interface Gauge {\n  signal level: Level @10ms\n}\n\
         interface Pump {\n  command set(level: Level) @[..50ms] [\n    \
         require level < 10 || level + 1 > 20\n  ]\n}\n\
         service Gauging: Gauge\nservice Pumping: Pump\n",
    )
    .unwrap();
    std::fs::write(
        plant.join("ridl.toml"),
        format!(
            "[package]\nname = \"veh.plant\"\nversion = \"1.0.0\"\n\n\
             {lints}"
        ),
    )
    .unwrap();
    std::fs::write(
        plant.join("plant.rsdl"),
        "package veh.plant\n\
         import veh.pump.Gauging\nimport veh.pump.Pumping\nimport veh.pump.Pump\n\
         component Sensor { offers Gauging }\n\
         component Driver { offers Pumping }\n\
         component Panel { requires Pump }\n\
         system Plant { Sensor, Driver, Panel }\n",
    )
    .unwrap();
    (pump, plant)
}

/// The level of RSDL-808 that a member sets applies to the member's own
/// component even when the entry is inside another member: the build stops
/// and writes nothing, as it does for any lint at `deny`.
#[test]
fn a_deny_of_another_member_stops_the_build_before_any_artifact() {
    let src = tempfile::tempdir().expect("temp dir");
    let (pump, _plant) = write_two_member_pump_workspace(
        src.path(),
        "\n[lints]\ncomponent-not-attachable = \"deny\"\n",
    );
    let out = tempfile::tempdir().expect("temp dir");
    let run = ridlc::run_build(&pump, out.path(), &[Emit::Rust], false.into()).expect("build runs");
    assert!(run.has_error(), "{:?}", run.diagnostics);
    let written: Vec<_> = std::fs::read_dir(out.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert!(written.is_empty(), "wrote {written:?}");
}

/// A `// lint: allow` directive silences RSDL-808 on its line, and a directive
/// for a component that has an attach table is reported as unused, because the
/// build ran the check.
#[test]
fn a_directive_on_the_untyped_interface_lint_is_used_or_unused() {
    let src = tempfile::tempdir().expect("temp dir");
    let dir = write_pump_workspace(src.path(), "");
    let plant = dir.join("plant.rsdl");
    let text = std::fs::read_to_string(&plant).unwrap();
    let directive = " // lint: allow component-not-attachable -- test";
    let text = text
        .replace(
            "component Driver { offers Pumping }",
            &format!("component Driver {{ offers Pumping }}{directive}"),
        )
        .replace(
            "component Panel { requires Gauge",
            &format!("component Panel {{{directive}\n  requires Gauge"),
        )
        .replace(
            "component Display { requires Gauge }",
            &format!("component Display {{ requires Gauge }}{directive}"),
        );
    std::fs::write(&plant, text).unwrap();
    let out = tempfile::tempdir().expect("temp dir");
    let run = ridlc::run_build(&dir, out.path(), &[Emit::Rust], false.into()).expect("build runs");
    assert!(!run.has_error(), "{:?}", run.diagnostics);
    let count = |code: &str| {
        run.diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.code.as_str() == code)
            .count()
    };
    assert_eq!(count("RSDL-808"), 0, "{:?}", run.diagnostics);
    assert_eq!(count("TYPL-411"), 1, "{:?}", run.diagnostics);
}

/// The pump workspace with a directive that allows `component-not-attachable`
/// on `Driver`, a component the attach check reports.
fn write_pump_workspace_allowing_untyped(src: &Path) -> PathBuf {
    let dir = write_pump_workspace(src, "");
    let plant = dir.join("plant.rsdl");
    let text = std::fs::read_to_string(&plant).unwrap();
    let text = text.replace(
        "component Driver { offers Pumping }",
        "component Driver { offers Pumping } // lint: allow component-not-attachable -- test",
    );
    std::fs::write(&plant, text).unwrap();
    dir
}

/// A crate whose components are all unattachable still builds: the catalogs
/// that the components use are lowered, and the lowering of a checked catalog
/// does not depend on which of its interfaces have a generated type.
#[test]
fn a_crate_with_only_unattachable_components_still_builds() {
    let src = tempfile::tempdir().expect("temp dir");
    let dir = write_pump_workspace(src.path(), "");
    let plant = dir.join("plant.rsdl");
    let text = std::fs::read_to_string(&plant).unwrap();
    let text = text
        .replace("/// The sensor.\ncomponent Sensor { offers Gauging }\n", "")
        .replace(
            "/// The display.\ncomponent Display { requires Gauge }\n",
            "",
        )
        .replace("requires Gauge\n  requires Pump", "requires Pump")
        .replace(
            "Plant { Sensor, Driver, Panel, Display }",
            "Plant { Driver, Panel }",
        );
    assert!(!text.contains("Sensor"), "{text}");
    std::fs::write(&plant, text).unwrap();
    let out = tempfile::tempdir().expect("temp dir");
    let run = ridlc::run_build(&dir, out.path(), &[Emit::Rust], false.into()).expect("build runs");
    assert!(!run.has_error(), "{:?}", run.diagnostics);
    let warned = run
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.code.as_str() == "RSDL-808")
        .count();
    assert_eq!(warned, 2, "{:?}", run.diagnostics);
    let instances = std::fs::read_to_string(out.path().join("__ridl_instances.rs")).unwrap();
    assert!(!instances.contains("pub struct"), "{instances}");
}

/// A build that emits no Rust does not run the attach check: it raises no
/// RSDL-808, and a directive that names the lint is not reported as unused.
#[test]
fn a_build_that_emits_no_rust_does_not_run_the_attach_check() {
    for allow in [false, true] {
        let src = tempfile::tempdir().expect("temp dir");
        let dir = if allow {
            write_pump_workspace_allowing_untyped(src.path())
        } else {
            write_pump_workspace(src.path(), "")
        };
        let out = tempfile::tempdir().expect("temp dir");
        let run =
            ridlc::run_build(&dir, out.path(), &[Emit::IrJson], false.into()).expect("build runs");
        assert!(!run.has_error(), "{:?}", run.diagnostics);
        assert!(
            run.diagnostics
                .iter()
                .all(|diagnostic| !matches!(diagnostic.code.as_str(), "TYPL-411" | "RSDL-808")),
            "allow={allow}: {:?}",
            run.diagnostics
        );
    }
}

/// A Rust build with encodings for a workspace that declares no system does
/// not run the attach check, so a directive that names the lint is not
/// reported as unused.
#[test]
fn a_workspace_without_a_system_does_not_run_the_attach_check() {
    let src = tempfile::tempdir().expect("temp dir");
    let dir = write_pump_workspace(src.path(), "");
    std::fs::remove_file(dir.join("plant.rsdl")).unwrap();
    let pump = dir.join("pump.ridl");
    let text = std::fs::read_to_string(&pump).unwrap();
    std::fs::write(
        &pump,
        text.replace(
            "interface Gauge {",
            "interface Gauge { // lint: allow component-not-attachable -- test",
        ),
    )
    .unwrap();
    let out = tempfile::tempdir().expect("temp dir");
    let run = ridlc::run_build(&dir, out.path(), &[Emit::Rust], false.into()).expect("build runs");
    assert!(!run.has_error(), "{:?}", run.diagnostics);
    assert!(
        run.diagnostics
            .iter()
            .all(|diagnostic| !matches!(diagnostic.code.as_str(), "TYPL-411" | "RSDL-808")),
        "{:?}",
        run.diagnostics
    );
}

/// `check` emits no crate, so it does not run the attach check: a directive
/// that names `component-not-attachable` is not unused there.
#[test]
fn check_does_not_report_a_directive_on_the_untyped_interface_lint_as_unused() {
    let src = tempfile::tempdir().expect("temp dir");
    let dir = write_pump_workspace_allowing_untyped(src.path());
    let run = ridlc::run_check(&dir, ridl_core::Frozen::No).expect("the check runs");
    assert!(
        run.diagnostics
            .iter()
            .all(|diagnostic| !matches!(diagnostic.code.as_str(), "TYPL-411" | "RSDL-808")),
        "{:?}",
        run.diagnostics
    );
}

/// A build that does not run the attach check, because its `[backend.rust]`
/// table names no encoding, does not report the directive as unused.
#[test]
fn a_build_that_skips_the_attach_check_does_not_report_its_directive_as_unused() {
    let src = tempfile::tempdir().expect("temp dir");
    let dir = write_pump_workspace_allowing_untyped(src.path());
    let manifest = dir.join("ridl.toml");
    let text = std::fs::read_to_string(&manifest).unwrap();
    std::fs::write(
        &manifest,
        text.replace("encodings = [\"flatbuffers\"]", "encodings = []"),
    )
    .unwrap();
    let out = tempfile::tempdir().expect("temp dir");
    let run = ridlc::run_build(&dir, out.path(), &[Emit::Rust], false.into()).expect("build runs");
    assert!(!run.has_error(), "{:?}", run.diagnostics);
    assert!(
        run.diagnostics
            .iter()
            .all(|diagnostic| !matches!(diagnostic.code.as_str(), "TYPL-411" | "RSDL-808")),
        "the check did not run, got {:?}",
        run.diagnostics
    );
}

/// A build whose `[backend.rust]` table names no encoding has no generated
/// interface type at all, so no component is reported: RSDL-808 is raised only
/// when the table names an encoding.
#[test]
fn a_system_built_with_no_encodings_draws_no_untyped_interface_lint() {
    // The corpus entry declares a system and names no encoding.
    let silent = tempfile::tempdir().expect("temp dir");
    let run = ridlc::run_build(
        Path::new("tests/corpus/instance-numbers"),
        silent.path(),
        &[Emit::Rust],
        false.into(),
    )
    .expect("build runs");
    assert!(!run.has_error(), "{:?}", run.diagnostics);
    assert!(
        run.diagnostics
            .iter()
            .all(|diagnostic| diagnostic.code.as_str() != "RSDL-808"),
        "{:?}",
        run.diagnostics
    );
    let instances = std::fs::read_to_string(silent.path().join("__ridl_instances.rs")).unwrap();
    assert!(!instances.contains("pub struct"), "{instances}");
}

/// The system dump of a build that also emits Rust holds the hash of each
/// region's catalog. The build reuses the lowering of the attach check for the
/// dump, and the hashes are embedded in that lowering, so each hash equals the
/// hash in the catalog descriptor of the same build.
#[test]
fn the_system_dump_of_a_build_that_emits_rust_holds_each_region_hash() {
    let out = tempfile::tempdir().unwrap();
    let run = ridlc::run_build(
        Path::new("../../examples/cabin"),
        out.path(),
        &[Emit::Rust, Emit::IrJson, Emit::Catalog],
        false.into(),
    )
    .expect("build runs");
    assert!(
        !run.has_error(),
        "expected no error, got: {:?}",
        run.diagnostics
    );
    let dump = std::fs::read_dir(out.path())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| path.to_string_lossy().ends_with(".system.json"))
        .expect("the build writes a system dump");
    let system = ridl_ir::v2::system_from_json(&std::fs::read_to_string(dump).unwrap())
        .expect("the system dump parses");
    assert!(!system.regions.is_empty(), "{system:?}");
    for region in &system.regions {
        let bytes = std::fs::read(out.path().join(format!(
            "{}{}",
            region.catalog,
            ridl_descriptor::FILE_SUFFIX
        )))
        .expect("the build writes the catalog descriptor of the region");
        let descriptor = ridl_descriptor::verify(&bytes).expect("the descriptor verifies");
        let expected = descriptor.hash().expect("the hash reads");
        assert!(
            !region.hash.is_empty(),
            "a region without a hash: {region:?}"
        );
        assert_eq!(
            region.hash.as_slice(),
            expected,
            "the hash of region `{}` differs from its descriptor",
            region.catalog
        );
    }
}

/// Writes a system of one component, `Combined`, that offers the services `A`
/// and `B` and requires `Inside`, the interface `B` lists. `component` is the
/// text of the attribute list of the component, and `machines` the machine
/// lines of the deployment.
fn write_own_interface_system(dir: &Path, component: &str, machines: &str) -> PathBuf {
    let source = "package veh.own\n\
        type Level: integer [0..100]\n\
        interface Outside { signal level: Level @10ms }\n\
        interface Inside {\n\
          signal temperature: Level @10ms\n\
          event changed: Level @[100ms..1s]\n\
          command setLevel(level: Level) @[..50ms]\n\
        }\n\
        service A: Outside\n\
        service B: Inside\n";
    let package = write_package_fixture(dir, "veh.own", "package veh.own\n");
    std::fs::write(package.join("own.ridl"), source).expect("the interfaces are written");
    let manifest = package.join("ridl.toml");
    let mut text = std::fs::read_to_string(&manifest).expect("the manifest");
    text.push_str("\n[backend.rust]\nencodings = [\"flatbuffers\", \"proto3\", \"podbuf\"]\n");
    std::fs::write(&manifest, text).expect("the manifest is written");
    std::fs::write(
        package.join("system.rsdl"),
        format!(
            "package veh.own\n\
             component Combined {component} {{\n  offers A\n  offers B\n  requires Inside\n}}\n\
             system Own {{ Combined }}\n\
             deployment Bench for Own {{\n{machines}}}\n"
        ),
    )
    .expect("the system is written");
    package
}

/// `text` without its whitespace, so that an assertion does not depend on how
/// a generated file is wrapped.
fn dense(path: &Path) -> String {
    std::fs::read_to_string(path)
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()))
        .chars()
        .filter(|ch| !ch.is_whitespace())
        .collect()
}

/// The program over the generated crate of [`write_own_interface_system`]. It
/// binds the two faces of `Inside` through the marker type `Combined`, once
/// over the store of `ridl-loopback` and once over a `Node` of the deployment
/// descriptor the same build wrote. A participant receives its own signals and
/// events, and its own provider serves the command it sends. A participant
/// that drops its consumer face keeps its handler and its other
/// subscriptions, and one that drops its provider face keeps the event
/// subscription and the signal of its consumer face.
const OWN_INTERFACE_PROGRAM: &str = r#"
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};

use ridl_loopback::{Loopback, Node};
use ridl_rt::attach::{Component, PortSource};
use ridl_rt::contract::{CatalogRef, InstanceNo, Interface};
use veh_own::instances::veh::own::combined::{Combined, UNIT};
use veh_own::veh::own::inside::prelude::*;
use veh_own::veh::own::{inside, Inside, Level};

struct Store<'a>(&'a Loopback);

impl PortSource for Store<'_> {
    type Port = Loopback;
    type Error = std::convert::Infallible;

    fn producer<I: Interface>(&self) -> Result<Loopback, Self::Error> {
        Ok(self.0.attach())
    }

    fn consumer(&self, _catalog: &CatalogRef) -> Result<Loopback, Self::Error> {
        Ok(self.0.attach())
    }
}

#[derive(Default)]
struct Provider(Vec<i64>);

impl inside::Provider for Provider {
    fn set_level(&mut self, level: &Level) {
        self.0.push(level.get());
    }
}

fn poll_once<F: Future + Unpin>(future: &mut F) -> Poll<F::Output> {
    let waker = ridl_rt::task::noop_waker();
    Pin::new(future).poll(&mut Context::from_waker(&waker))
}

fn level(value: i64) -> Level {
    Level::new(value).expect("inside the range of Level")
}

macro_rules! round_trip {
    ($name:literal, $source:expr) => {{
        let source = $source;
        let mut publisher: inside::Publisher<_> =
            Combined::provide(&source).expect("a provider face");
        let mut client: inside::Client<_> =
            Combined::require(&source).expect("a consumer face");

        publisher.temperature(level(21)).expect("publish");
        publisher.commit();
        let sample = client.temperature().expect("read its own signal");
        assert_eq!(sample.value.get(), 21, "{}: its own signal", $name);
        println!("{} signal {}", $name, sample.value.get());

        client.subscribe_changed().expect("subscribe");
        publisher.changed(level(22)).expect("raise");
        {
            let mut next = client.next_event();
            let Poll::Ready(event) = poll_once(&mut next) else {
                panic!("{}: its own event did not arrive", $name);
            };
            let inside::Event::Changed(occurrence) = event.expect("next_event");
            let value = occurrence.payload.expect("the payload verifies").get();
            assert_eq!(value, 22, "{}: its own event", $name);
            println!("{} event {}", $name, value);
        }

        let mut provider = Provider::default();
        {
            let handler =
                Combined::producer_port::<Inside, _>(&source).expect("a handler port");
            let mut serve = inside::serve(handler, &mut provider);
            let mut call = client.set_level(level(23));
            assert!(poll_once(&mut call).is_pending(), "{}: not served yet", $name);
            assert!(poll_once(&mut serve).is_pending(), "{}: serve runs on", $name);
            assert_eq!(
                poll_once(&mut call),
                Poll::Ready(Ok(())),
                "{}: its own provider did not serve the command",
                $name
            );
            drop(call);
            println!("{} command 23", $name);

            // A second consumer face subscribes, and the first one is
            // dropped while the provider face and the handler stay.
            let mut other: inside::Client<_> =
                Combined::require(&source).expect("a second consumer face");
            other.subscribe_changed().expect("subscribe");
            drop(client);

            publisher.temperature(level(24)).expect("publish again");
            publisher.commit();
            publisher.changed(level(25)).expect("raise again");
            {
                let mut next = other.next_event();
                let Poll::Ready(event) = poll_once(&mut next) else {
                    panic!("{}: a subscription was lost with a consumer face", $name);
                };
                let inside::Event::Changed(occurrence) = event.expect("next_event");
                let value = occurrence.payload.expect("the payload verifies").get();
                assert_eq!(value, 25, "{}: after the consumer drop", $name);
                println!("{} after consumer drop event {}", $name, value);
            }
            {
                let mut call = other.set_level(level(26));
                assert!(poll_once(&mut call).is_pending(), "{}: not served yet", $name);
                assert!(poll_once(&mut serve).is_pending(), "{}: serve runs on", $name);
                assert_eq!(
                    poll_once(&mut call),
                    Poll::Ready(Ok(())),
                    "{}: the handler was lost with a consumer face",
                    $name
                );
            }
            println!("{} after consumer drop command 26", $name);

            // The provider face and the handler are dropped, and the
            // consumer face keeps its signal and its subscription.
            drop(publisher);
            drop(serve);
            let sample = other.temperature().expect("read after the drop");
            assert_eq!(sample.value.get(), 24, "{}: after the provider drop", $name);
            println!("{} after provider drop signal {}", $name, sample.value.get());

            let mut again: inside::Publisher<_> =
                Combined::provide(&source).expect("a second provider face");
            again.changed(level(27)).expect("raise once more");
            let mut next = other.next_event();
            let Poll::Ready(event) = poll_once(&mut next) else {
                panic!("{}: a subscription was lost with a provider face", $name);
            };
            let inside::Event::Changed(occurrence) = event.expect("next_event");
            let value = occurrence.payload.expect("the payload verifies").get();
            assert_eq!(value, 27, "{}: after the provider drop", $name);
            println!("{} after provider drop event {}", $name, value);
        }
        assert_eq!(provider.0, [23, 26], "{}: the commands", $name);
    }};
}

fn main() {
    let catalog = *<Inside as Interface>::CATALOG;
    use ridl_rt::port::{Attached, ScopedPort, Side};
    use ridl_rt::face::Bind;
    let mut different = catalog;
    different.hash.0[0] ^= 1;
    let other = Loopback::new(different);
    let consumer = ScopedPort::new::<Inside>(other.attach(), Side::Consumer);
    assert_eq!(consumer.catalog(), &catalog);
    let client = <inside::Client<_> as Bind>::new(consumer);
    let producer = ScopedPort::new::<Inside>(other.attach(), Side::Provider);
    let mut publisher = <inside::Publisher<_> as Bind>::new(producer);
    publisher.temperature(level(19)).unwrap();
    publisher.commit();
    assert_eq!(client.temperature().unwrap().value.get(), 19);

    let store = Loopback::new(catalog);
    round_trip!("store", Store(&store));

    let node = Node::from_descriptor(
        include_bytes!("../../generated/veh.own.bench.deployment.binfb"),
        "Hpc",
    )
    .expect("the node of the machine");
    let unit = InstanceNo::new(UNIT).expect("a positive instance number");
    round_trip!("node", node.source(unit));

    let newer = Node::from_descriptor(
        include_bytes!("../../newer/veh.own.bench.deployment.binfb"),
        "Hpc",
    ).unwrap();
    assert_ne!(newer.catalogs().next().unwrap().hash, catalog.hash);
    assert_eq!(
        newer.source(unit).consumer_for::<veh_own::veh::own::Outside>().err(),
        Some(ridl_loopback::AttachError::InterfaceRefused)
    );
    round_trip!("newer", newer.source(unit));
}
"#;

/// The whole pipeline for a component that requires an interface it offers:
/// the attach table holds the role `Both`, the marker type implements
/// `Provides` and `Requires`, the system and the deployment descriptor hold
/// the link from the instance to itself, and a program over the crate binds
/// both faces and exchanges a signal, an event and a command with itself.
#[test]
fn a_component_that_requires_an_interface_it_offers_binds_both_faces() {
    let fixture = tempfile::tempdir().expect("temp fixture dir");
    let entry = write_own_interface_system(fixture.path(), "", "  machine Hpc { Combined }\n");
    let workspace = tempfile::tempdir().expect("temp dir");
    let out = workspace.path().join("generated");
    let run = ridlc::run_build(
        &entry,
        &out,
        &[Emit::Rust, Emit::IrText, Emit::Deployment],
        false.into(),
    )
    .expect("build runs");
    assert!(!run.has_error(), "{:?}", run.diagnostics);

    // Keep the generated app and change only Outside in the platform.
    let path = entry.join("own.ridl");
    let source = std::fs::read_to_string(&path).unwrap();
    std::fs::write(
        path,
        source.replace(
            "signal level: Level @10ms",
            "event level: Level @[100ms..1s]",
        ),
    )
    .unwrap();
    let newer = ridlc::run_build(
        &entry,
        &workspace.path().join("newer"),
        &[Emit::Deployment],
        false.into(),
    )
    .unwrap();
    assert!(!newer.has_error(), "{:?}", newer.diagnostics);

    let instances = dense(&out.join("__ridl_instances.rs"));
    for expected in [
        "InterfaceUse::of::<crate::veh::own::Inside,>(::ridl_rt::attach::Role::Both)",
        "impl::ridl_rt::attach::Provides<crate::veh::own::Inside>forCombined{}",
        "impl::ridl_rt::attach::Requires<crate::veh::own::Inside>forCombined{}",
    ] {
        assert!(instances.contains(expected), "`{expected}` in {instances}");
    }
    assert!(
        !instances.contains("Requires<crate::veh::own::Outside>"),
        "{instances}"
    );

    let system = dense(&out.join("veh.own.Own.system.txtpb"));
    let end = r#"{component:"veh.own.Combined"instance:"Unit"machine:"Hpc"}"#;
    let link = format!(r#"service:"veh.own.B"consumer{end}producer{end}"#);
    assert!(system.contains(&link), "`{link}` in {system}");

    let bytes = std::fs::read(out.join("veh.own.bench.deployment.binfb")).expect("the descriptor");
    let view = ridl_descriptor::deployment::verify(&bytes).expect("the descriptor verifies");
    let json = ridl_descriptor::deployment::to_json(view).expect("the descriptor prints");
    let links = json["links"].as_array().expect("links");
    assert_eq!(links.len(), 1, "{json}");
    for side in ["consumer", "producer"] {
        assert_eq!(links[0][side]["component"], "veh.own.Combined", "{json}");
    }

    let program = workspace.path().join("program");
    std::fs::create_dir_all(program.join("src")).expect("the program directory");
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let runtime = crates.join("ridl-rt");
    std::fs::write(
        workspace.path().join("Cargo.toml"),
        format!(
            "[workspace]\nresolver = \"2\"\nmembers = [\"generated\", \"program\"]\n\n\
             [patch.crates-io]\nridl-rt = {{ path = {runtime:?} }}\n"
        ),
    )
    .expect("the workspace manifest");
    std::fs::write(
        program.join("Cargo.toml"),
        format!(
            "[package]\nname = \"program\"\nversion = \"0.0.0\"\nedition = \"2021\"\n\n\
             [dependencies]\nveh_own = {{ path = \"../generated\" }}\n\
             ridl-rt = {{ path = {runtime:?}, features = [\"std\"] }}\n\
             ridl-loopback = {{ path = {:?}, features = [\"node\"] }}\n",
            crates.join("ridl-loopback")
        ),
    )
    .expect("the program manifest");
    std::fs::write(program.join("src/main.rs"), OWN_INTERFACE_PROGRAM).expect("the program");
    // The registry versions are the ones this repository's lockfile holds.
    std::fs::copy(
        crates.join("../Cargo.lock"),
        workspace.path().join("Cargo.lock"),
    )
    .expect("the lockfile is copied");

    let output = std::process::Command::new(env!("CARGO"))
        .current_dir(workspace.path())
        .args(["run", "--quiet", "--offline", "-p", "program"])
        .env(
            "CARGO_TARGET_DIR",
            Path::new(env!("CARGO_TARGET_TMPDIR")).join("own-interface"),
        )
        .env("RUSTC_WRAPPER", "")
        .output()
        .expect("cargo runs");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "the program must complete:\n{stdout}{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let expected: Vec<String> = ["store", "node", "newer"]
        .iter()
        .flat_map(|name| {
            [
                "signal 21",
                "event 22",
                "command 23",
                "after consumer drop event 25",
                "after consumer drop command 26",
                "after provider drop signal 24",
                "after provider drop event 27",
            ]
            .map(|line| format!("{name} {line}"))
        })
        .collect();
    assert_eq!(stdout.lines().collect::<Vec<_>>(), expected, "{stdout}");
}

/// The crate of the same component with two instances compiles with every
/// warning denied, and the line draws RSDL-409 and no other RSDL diagnostic.
#[test]
fn a_component_with_two_instances_that_requires_its_own_interface_compiles() {
    let fixture = tempfile::tempdir().expect("temp fixture dir");
    let entry = write_own_interface_system(
        fixture.path(),
        "[ instances = (left, right) ]",
        "  machine M { Combined.left }\n  machine N { Combined.right }\n",
    );
    let out = tempfile::tempdir().expect("temp dir");
    let run =
        ridlc::run_build(&entry, out.path(), &[Emit::Rust], false.into()).expect("build runs");
    assert!(!run.has_error(), "{:?}", run.diagnostics);
    let rsdl: Vec<&str> = run
        .diagnostics
        .iter()
        .map(|diagnostic| diagnostic.code.as_str())
        .filter(|code| code.starts_with("RSDL-"))
        .collect();
    assert_eq!(rsdl, ["RSDL-409"]);
    let instances = dense(&out.path().join("__ridl_instances.rs"));
    assert!(
        instances.contains("Role::Both") && instances.contains("RIGHT"),
        "{instances}"
    );
    compile_crate_root_denying_warnings(out.path());
}

//! The process host's parity test over the Rust backend (ADR-0020 decision 11
//! as amended 2026-09-22): the Rust backend, run by `ridlc`'s process host, is
//! byte-identical to the in-process path over every corpus package.
//!
//! This is the exit test of the plugin split. It could first only run over
//! `ridlc-gen-model`, because the Rust backend read the raw IR and a plugin has
//! none; the backend now reads the lowered model, so the backend a plugin can
//! wrap is now the one a user's `--emit rust` reaches.
//!
//! Two levels. At the contract's level, one request per corpus package is
//! answered by `ridl_backend_rust::Backend` in process and by
//! `ridlc-gen-rust` across the pipe, and the two responses are equal. At the
//! command's level, every corpus entry is built twice, `--emit rust` and
//! `--plugin rust=<the built binary>`, and the two output directories hold
//! the same `<package>.rs` files with the same bytes. The binary is the one
//! cargo built for this test (`CARGO_BIN_EXE_ridlc-gen-rust`): no
//! installation, no `PATH`, no network.
//!
//! The command's level compares the per-package sources only. A build with
//! `--emit rust` also writes the crate root, the manifest and, for a package
//! with `wasm = true`, the `wasm` module, which `ridlc` writes for itself and
//! no backend produces (ADR-0020 decision 9), and a build that names only a
//! plugin writes none of them.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use ridl_core::RidlDatabase;
use ridl_ir::codegen::Backend as _;
use ridl_ir::v2;
use ridlc::plugin::{Plugin, PluginSpec, run};

const TIMEOUT: Duration = Duration::from_secs(120);

fn plugin() -> Plugin {
    Plugin {
        language: "rust".to_string(),
        executable: PathBuf::from(env!("CARGO_BIN_EXE_ridlc-gen-rust")),
    }
}

fn spec() -> PluginSpec {
    PluginSpec {
        language: "rust".to_string(),
        executable: Some(PathBuf::from(env!("CARGO_BIN_EXE_ridlc-gen-rust"))),
    }
}

/// Every corpus entry of `crates/ridlc/tests/corpus`, in directory order.
fn corpus_entries() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("ridlc")
        .join("tests")
        .join("corpus");
    let mut entries: Vec<PathBuf> = std::fs::read_dir(&root)
        .expect("the corpus directory is readable")
        .map(|entry| entry.expect("a corpus directory entry").path())
        .filter(|path| path.is_dir())
        .collect();
    entries.sort();
    assert!(!entries.is_empty(), "the corpus must not be empty");
    entries
}

/// Every package of every corpus entry, with the scope the CLI hands the
/// backends: every sibling of the build plus `ridl.std`.
fn corpus_packages() -> Vec<(String, Vec<v2::Package>)> {
    corpus_entries()
        .into_iter()
        .map(|entry| {
            let name = entry
                .file_name()
                .expect("a named entry")
                .to_string_lossy()
                .into_owned();
            let mut db = RidlDatabase::default();
            let output = ridlc::compile_workspace(&mut db, &entry).expect("a corpus entry loads");
            let mut packages: Vec<v2::Package> = output
                .checked
                .iter()
                .map(|checked| checked.ir.clone())
                .collect();
            packages.push(output.std_ir.clone());
            (name, packages)
        })
        .collect()
}

#[test]
fn the_plugin_answers_every_corpus_request_as_the_in_process_backend_does() {
    let plugin = plugin();
    let mut compared = 0usize;
    for (entry, packages) in corpus_packages() {
        let others: Vec<&v2::Package> = packages.iter().collect();
        for package in &packages {
            let request = ridlc::codegen_request(
                &package.name,
                package,
                &others,
                &[],
                Vec::new(),
                None,
                None,
            );
            let label = format!("{entry}: package {}", package.name);

            let in_process = ridl_backend_rust::Backend.generate(&request);
            let through_the_host = run(&plugin, &request, TIMEOUT)
                .unwrap_or_else(|err| panic!("{label}: the process host failed: {err}"));

            assert_eq!(
                through_the_host, in_process,
                "{label}: the response across the pipe differs from the response in process"
            );
            compared += 1;
        }
    }
    assert!(compared > 0, "the corpus yielded no package");
}

/// Every `.rs` file under `dir`, keyed by its path relative to `dir`.
fn sources_under(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for entry in std::fs::read_dir(dir).expect("the directory is readable") {
            let path = entry.expect("a directory entry").path();
            if path.is_dir() {
                walk(root, &path, out);
                continue;
            }
            if path.extension().is_none_or(|extension| extension != "rs") {
                continue;
            }
            let relative = path
                .strip_prefix(root)
                .expect("under the root")
                .to_string_lossy()
                .replace('\\', "/");
            // `lib.rs` is the crate root `ridlc` writes for itself,
            // `__ridl_wasm.rs` the `wasm` module it writes for a package
            // with `wasm = true`, and `__ridl_instances.rs` the `instances`
            // module it writes for a workspace that declares a system. No
            // per-package response carries any of them, and a plugin-only
            // build writes no crate files, so it writes none of them.
            if relative == "lib.rs"
                || relative == "__ridl_wasm.rs"
                || relative == "__ridl_instances.rs"
            {
                continue;
            }
            out.insert(
                relative,
                std::fs::read(&path).expect("the file is readable"),
            );
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

#[test]
fn a_build_through_the_plugin_writes_what_a_build_through_the_emit_writes() {
    let mut wrote = 0usize;
    for entry in corpus_entries() {
        let label = entry
            .file_name()
            .expect("a named entry")
            .to_string_lossy()
            .into_owned();
        let in_process = tempfile::tempdir().expect("a temp dir");
        let through_the_host = tempfile::tempdir().expect("a temp dir");

        let emit_run = ridlc::run_build_with(
            &entry,
            in_process.path(),
            &[ridlc::Emit::Rust],
            &[],
            TIMEOUT,
            ridl_core::Frozen::No,
            ridlc::ApplyLints::Yes,
            None,
            &std::collections::BTreeMap::new(),
        )
        .expect("the build runs");
        let plugin_run = ridlc::run_build_with(
            &entry,
            through_the_host.path(),
            &[],
            &[spec()],
            TIMEOUT,
            ridl_core::Frozen::No,
            ridlc::ApplyLints::Yes,
            None,
            &std::collections::BTreeMap::new(),
        )
        .expect("the build runs");

        assert_eq!(
            emit_run.has_error(),
            plugin_run.has_error(),
            "{label}: the two builds disagree on whether the entry builds"
        );
        let plugin_messages: Vec<&str> = plugin_run
            .diagnostics
            .iter()
            .map(|diagnostic| diagnostic.message.as_str())
            .filter(|message| message.starts_with("plugin `"))
            .collect();
        assert!(
            plugin_messages.is_empty(),
            "{label}: the plugin drew a diagnostic: {plugin_messages:?}"
        );

        let expected = sources_under(in_process.path());
        let actual = sources_under(through_the_host.path());
        assert_eq!(
            actual.keys().collect::<Vec<_>>(),
            expected.keys().collect::<Vec<_>>(),
            "{label}: the two builds wrote different files"
        );
        for (path, bytes) in &expected {
            assert!(
                actual[path] == *bytes,
                "{label}: `{path}` differs between the emit and the plugin"
            );
        }
        // Two failed builds write two equal, empty directories.
        assert!(
            label != "nested-face" || !expected.is_empty(),
            "{label}: neither build wrote a file"
        );
        wrote += expected.len();
    }
    assert!(wrote > 0, "no corpus entry wrote a source file");
}

#[test]
fn a_plugin_without_the_key_is_refused_for_a_nested_unit() {
    let entry = corpus_entries()
        .into_iter()
        .find(|entry| entry.ends_with("nested-face"))
        .expect("the corpus holds nested-face");
    let source = tempfile::tempdir().expect("a temp dir");
    for file in std::fs::read_dir(&entry).expect("the entry is readable") {
        let path = file.expect("a directory entry").path();
        let name = path.file_name().expect("a file name");
        let text = std::fs::read_to_string(&path).expect("the file is text");
        let text: String = if name == "ridl.toml" {
            text.lines()
                .filter(|line| !line.starts_with("nested-members"))
                .map(|line| format!("{line}\n"))
                .collect()
        } else {
            text
        };
        std::fs::write(source.path().join(name), text).expect("the copy is written");
    }
    let output = tempfile::tempdir().expect("a temp dir");
    let run = ridlc::run_build_with(
        source.path(),
        output.path(),
        &[],
        &[spec()],
        TIMEOUT,
        ridl_core::Frozen::No,
        ridlc::ApplyLints::Yes,
        None,
        &std::collections::BTreeMap::new(),
    )
    .expect("the build runs");
    assert!(
        run.diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code.as_str() == "RIDL-167"),
        "the build must be refused with RIDL-167: {:?}",
        run.diagnostics
    );
    assert!(
        std::fs::read_dir(output.path())
            .expect("the output directory is readable")
            .next()
            .is_none(),
        "a refused build must write nothing"
    );
}

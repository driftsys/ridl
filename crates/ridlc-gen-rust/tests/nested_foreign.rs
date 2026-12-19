//! The plugin answers a nested member whose interface is declared by another
//! package with one error diagnostic per member and no file (driftsys/ridl#1545).
//! A plugin receives the model of one package, so it cannot tell whether the
//! Rust emitter generates a face for that interface, and it refuses instead of
//! writing Rust that does not compile. `--emit rust` has the whole scope and
//! refuses an interface the emitter skips, and a nested interface with a
//! stream member or an upload, with RIDL-168.

use std::path::Path;
use std::time::Duration;

use ridl_core::RidlDatabase;
use ridl_ir::codegen::{self, v1};
use ridlc::plugin::{Plugin, run};

/// The request of the package `package` of the fixture `unit` under
/// `crates/ridl/tests/fixtures/nested-members`, with the `flatbuffers`
/// encoding so that the backend emits the face.
fn request_of(unit: &str, package: &str) -> v1::CodegenRequest {
    let entry = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("ridl")
        .join("tests")
        .join("fixtures")
        .join("nested-members")
        .join(unit);
    let mut db = RidlDatabase::default();
    let output = ridlc::compile_workspace(&mut db, &entry).expect("the fixture loads");
    let mut packages: Vec<_> = output.checked.iter().map(|c| c.ir.clone()).collect();
    packages.push(output.std_ir.clone());
    let others: Vec<_> = packages.iter().collect();
    let package = packages
        .iter()
        .find(|p| p.name == package)
        .expect("the package is in the unit");
    let options = vec![v1::BackendOption {
        key: "encodings".to_string(),
        value: "flatbuffers".to_string(),
    }];
    ridlc::codegen_request(&package.name, package, &others, &[], options, None, None)
}

fn answer(request: &v1::CodegenRequest) -> v1::CodegenResponse {
    let plugin = Plugin {
        language: "rust".to_string(),
        executable: env!("CARGO_BIN_EXE_ridlc-gen-rust").into(),
    };
    run(&plugin, request, Duration::from_secs(120)).expect("a response")
}

fn assert_refused(response: &v1::CodegenResponse, outer: &str, member: &str, nested: &str) {
    assert!(response.files.is_empty(), "{response:?}");
    assert_eq!(response.diagnostics.len(), 1, "{response:?}");
    assert!(codegen::has_error(response), "{response:?}");
    assert_message(&response.diagnostics[0].message, outer, member, nested);
}

/// The message names the member, the nested interface, the declaring package
/// and the issue.
fn assert_message(message: &str, outer: &str, member: &str, nested: &str) {
    let (declaring, _) = nested.rsplit_once('.').expect("a qualified name");
    assert!(
        message.contains(&format!("package `{declaring}`")),
        "{message}"
    );
    assert!(
        message.contains(&format!("`{outer}.{member}`")),
        "{message}"
    );
    assert!(message.contains(&format!("`{nested}`")), "{message}");
    assert!(message.contains("one package"), "{message}");
    assert!(message.contains("driftsys/ridl#1545"), "{message}");
}

/// The nested interface is one the Rust emitter skips.
#[test]
fn a_nested_member_of_another_package_that_the_emitter_skips_is_refused() {
    let response = answer(&request_of("skipped", "app.holder"));
    assert_refused(&response, "Screen", "slots", "app.parts.Widget");
}

/// The refusal does not depend on the skip: `other-package` nests an interface
/// the emitter does not skip, and the plugin cannot know that.
#[test]
fn a_nested_member_of_another_package_that_the_emitter_keeps_is_refused() {
    let response = answer(&request_of("other-package", "app"));
    assert!(response.files.is_empty(), "{response:?}");
    assert!(codegen::has_error(&response), "{response:?}");
    assert_eq!(response.diagnostics.len(), 2, "{response:?}");
    assert_message(
        &response.diagnostics[0].message,
        "Screen",
        "slots",
        "app.parts.Widget",
    );
    assert_message(
        &response.diagnostics[1].message,
        "Screen",
        "extra",
        "app.parts.Widget",
    );
}

/// Both interfaces hold a nested member of the same package and then a nested
/// member of another package: only the foreign members are refused, in model
/// order.
#[test]
fn a_foreign_nested_member_after_a_same_package_one_is_refused() {
    let response = answer(&request_of("same-then-foreign", "app"));
    assert!(response.files.is_empty(), "{response:?}");
    assert!(codegen::has_error(&response), "{response:?}");
    assert_eq!(response.diagnostics.len(), 2, "{response:?}");
    assert_message(
        &response.diagnostics[0].message,
        "Panel",
        "extra",
        "app.parts.Widget",
    );
    assert_message(
        &response.diagnostics[1].message,
        "Screen",
        "more",
        "app.parts.Widget",
    );
}

/// The nested interface is declared in a parent package of the request's
/// package: a package that is a prefix of the request's is still another
/// package, so the member is refused.
#[test]
fn a_nested_member_of_a_parent_package_is_refused() {
    let response = answer(&request_of("parent-package", "app.holder"));
    assert_refused(&response, "Screen", "slot", "app.Widget");
}

/// A nested member of the same package is generated.
#[test]
fn a_nested_member_of_the_same_package_is_generated() {
    let response = answer(&request_of("unit", "app"));
    assert!(!codegen::has_error(&response), "{response:?}");
    assert_eq!(response.files.len(), 1, "{response:?}");
}

/// An inline service body that nests an interface of another package is
/// refused too, and the diagnostic names the service.
#[test]
fn a_nested_member_of_an_inline_service_body_is_refused() {
    let response = answer(&request_of("inline-skipped", "app"));
    assert_refused(&response, "app.Panel", "slots", "app.parts.Widget");
}

fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("create the directory");
    for entry in std::fs::read_dir(from).expect("read the directory") {
        let path = entry.expect("a directory entry").path();
        let target = to.join(path.file_name().expect("a file name"));
        if path.is_dir() {
            copy_tree(&path, &target);
        } else {
            std::fs::copy(&path, &target).expect("copy the file");
        }
    }
}

/// The build of the `skipped` unit through the plugin, with the key the plugin
/// needs: the build fails with the plugin's diagnostic.
#[test]
fn a_build_of_the_skipped_unit_through_the_plugin_fails() {
    let source = tempfile::tempdir().expect("a temp dir");
    copy_tree(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("ridl")
            .join("tests")
            .join("fixtures")
            .join("nested-members")
            .join("skipped"),
        source.path(),
    );
    let manifest = source.path().join("ridl.toml");
    let text = std::fs::read_to_string(&manifest).expect("read the manifest");
    let keyed = text.replace(
        "encodings = [\"flatbuffers\"]\n",
        "encodings = [\"flatbuffers\"]\nnested-members = true\n",
    );
    assert_ne!(keyed, text, "the manifest lists a Rust encoding");
    std::fs::write(&manifest, keyed).expect("write the manifest");

    let out = tempfile::tempdir().expect("a temp dir");
    let run = ridlc::run_build_with(
        source.path(),
        out.path(),
        &[],
        &[ridlc::plugin::PluginSpec {
            language: "rust".to_string(),
            executable: Some(env!("CARGO_BIN_EXE_ridlc-gen-rust").into()),
        }],
        Duration::from_secs(120),
        ridl_core::Frozen::No,
        ridlc::ApplyLints::Yes,
        None,
        &std::collections::BTreeMap::new(),
    )
    .expect("the build runs");
    assert!(run.has_error(), "{:?}", run.diagnostics);
    let refusals: Vec<_> = run
        .diagnostics
        .iter()
        .filter(|d| d.message.contains("driftsys/ridl#1545"))
        .collect();
    assert_eq!(refusals.len(), 1, "{:?}", run.diagnostics);
    assert!(
        refusals[0].message.contains("`Screen.slots`"),
        "{}",
        refusals[0].message
    );
    // The host runs the plugin once per package and writes the files of each
    // package that answered without an error, so the sibling package is written
    // and the refused package is not.
    assert!(!out.path().join("app.holder.rs").exists());
    assert!(out.path().join("app.parts.rs").exists());
}

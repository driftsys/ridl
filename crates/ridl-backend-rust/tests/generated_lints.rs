//! The generated crate passes the tools a consumer runs on it: `rustc` and
//! `clippy` under `-D warnings`, and `rustdoc --test`, for source shapes that
//! once drew a lint or a failing doctest.
//!
//! Each workspace goes through `ridlc::run_build`, as `ridl build` does, and
//! the generated crate is compiled with the drivers `rustc`, `clippy-driver`
//! and `rustdoc` directly, so no network and no cargo run is needed.

#[path = "support/rustc.rs"]
mod rustc;

use std::path::{Path, PathBuf};
use std::process::Command;

/// Builds the packages `members` (name of the member directory and package,
/// and its source) with the Rust backend, and returns the `lib.rs` path.
fn build(root: &Path, encodings: &str, members: &[(&str, &str, &str)]) -> PathBuf {
    let names: Vec<String> = members.iter().map(|(m, ..)| format!("\"{m}\"")).collect();
    let mut manifest = format!("[workspace]\nmembers = [{}]\n", names.join(", "));
    if !encodings.is_empty() {
        manifest.push_str(&format!("[backend.rust]\nencodings = [{encodings}]\n"));
        // The `wasm` module needs a build of one package.
        if encodings.contains("flatbuffers") && members.len() == 1 {
            manifest.push_str("wasm = true\n");
        }
        if encodings.contains(',') {
            manifest.push_str("transcode = true\n");
        }
    }
    std::fs::write(root.join("ridl.toml"), manifest).expect("the manifest is written");
    for (member, package, source) in members {
        let dir = root.join(member);
        std::fs::create_dir(&dir).expect("the member directory is created");
        std::fs::write(
            dir.join("ridl.toml"),
            format!("[package]\nname = \"{package}\"\nversion = \"1.0.0\"\n"),
        )
        .expect("the member manifest is written");
        std::fs::write(dir.join(format!("{member}.ridl")), source).expect("the source is written");
    }
    let out = root.join("generated");
    let run = ridlc::run_build(root, &out, &[ridlc::Emit::Rust], ridl_core::Frozen::No)
        .expect("the build runs");
    assert!(!run.has_error(), "{:?}", run.diagnostics);
    out.join("lib.rs")
}

/// Runs `driver` over the generated crate at `lib`, with `ridl-rt` linked and
/// the `std` feature on, and asserts that it succeeds.
fn drive(driver: &str, args: &[&str], root: &Path, lib: &Path, context: &str) {
    let ridl_rt = rustc::ridl_rt_rlib(root);
    let mut command = Command::new(driver);
    command
        .args(["--edition", "2021", "--crate-name", "generated"])
        .args(["--cfg", r#"feature="std""#])
        .arg("--extern")
        .arg(format!("ridl_rt={}", ridl_rt.display()))
        .args(args)
        .arg(lib)
        .current_dir(root);
    let output = command.output().expect("the driver runs");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let shown: String = text.chars().take(6000).collect();
    assert!(
        output.status.success(),
        "{driver} must accept the generated crate ({context}):\n{shown}"
    );
}

const METADATA: &[&str] = &["--crate-type", "rlib", "--emit=metadata", "-D", "warnings"];

const EVERY: &str = "\"flatbuffers\", \"proto3\", \"podbuf\"";

/// Maps keyed by an inline string and by a named string type.
const KEYED: &str = r#"package q.a
type Name : string [1..8]
struct Inner { m : [string [1..8] : boolean; 0..2] }
struct S {
  inline : [string [1..8] : boolean; 0..3]
  named : [Name : boolean; 0..3]
  nested : [string [1..8] : Inner; 0..2]
}
interface I { event e : S }
"#;

#[test]
fn a_string_keyed_map_passes_clippy() {
    for encodings in ["\"podbuf\"", EVERY] {
        let dir = tempfile::tempdir().expect("a temp dir is created");
        let lib = build(dir.path(), encodings, &[("a", "q.a", KEYED)]);
        let mut args = METADATA.to_vec();
        args.extend(["-o", "lib.rmeta"]);
        drive("clippy-driver", &args, dir.path(), &lib, encodings);
    }
}

/// A float literal near a standard library constant, or with more digits than
/// `f64` holds, in every position that writes one.
const FLOATS: &str = r#"package q.a

type Pi : float [0.0..10.0] = 3.14159265
type Third : float [0.0..10.0] = 0.333333333333333333
type Neg : float [-10.0..10.0] = -2.718281828
type Bounds : float [3.14159265..6.283185307]
type Stepped : float [0.0..100.0 step 3.14159265]
type Offset : float [2.718281828..100.0 step 1.414213562]
type Fine : float [0.333333333333333333..10.0 step 0.333333333333333333]
type Wide : float [0.0..10.000000000000000001]
type Speed : km/h [0.0..3.14159265] = 1.414213562
type Plain : float [0.0..10.0]

const PI_ISH : float = 3.14159
const THIRD : float = 0.333333333333333333
const LN_ISH : Plain = 0.693147180
const E_ISH : Plain = 2.71828

struct S {
  pi : Plain = 3.14159265
  third : Third = 0.333333333333333333
  log : Plain = 2.302585092
  list : [Pi; 2]
  keyed : [string [1..4] : Third; 0..2]
  pair : (a : Pi, b : Third)
  /// @deprecated "gone"
  old : Plain = 1.570796326
}

interface I {
  signal pi : Plain = 3.14159265 @[50ms..500ms]
  signal e : Plain = 2.718281828 @[50ms..500ms]
  signal third : Plain = 0.333333333333333333 @[50ms..500ms]
  signal s : S @[50ms..500ms]
  signal stepped : Stepped @[50ms..500ms]
  command set(v : Plain) [
    require v < 3.14159265
    require v > 0.333333333333333333
  ] @[..50ms]
  query get(v : Plain) : (out : Plain) [
    ensure result.out <= 6.283185307
  ] @[..50ms]
}
"#;

#[test]
fn a_float_literal_near_a_constant_passes_clippy() {
    for encodings in ["", "\"flatbuffers\"", "\"proto3\"", "\"podbuf\"", EVERY] {
        let dir = tempfile::tempdir().expect("a temp dir is created");
        let lib = build(dir.path(), encodings, &[("a", "q.a", FLOATS)]);
        let mut args = METADATA.to_vec();
        args.extend(["-o", "lib.rmeta"]);
        drive("clippy-driver", &args, dir.path(), &lib, encodings);
    }
}

/// Doc comments with code blocks: a fence with no language, a tilde fence, an
/// indented block, the same inside a list item and a block quote, and fences
/// that name a language.
const DOCS: &str = r#"package t.p
/// A level. Example of a source line:
///
/// ```
/// signal level : Level @[1s..2s]
/// ```
///
///     indented code block here
///
///     with a second paragraph ```
///
/// ~~~
/// tilde fence here
/// ~~~
///
/// - a list item
///
///   ```
///   in the list
///   ```
///
///       indented in the list
///
/// > quoted
/// >
/// >     indented in the quote
///
/// ```ridl,ignore
/// type Level : integer
/// ```
///
/// ```rust
/// assert!(true);
/// ```
type Level : integer [0..100]

/// Ends inside an unclosed fence.
///
/// ```
/// never closed here
type Open : integer [0..100]

interface I {
  /// The level.
  ///
  ///     indented on an interaction
  signal s : Level @[1s..2s]
  command set(
    /// The value.
    ///
    /// ```
    /// in a parameter doc
    /// ```
    v : Level)
}
"#;

#[test]
fn a_code_block_in_a_doc_comment_is_no_failing_doctest() {
    let dir = tempfile::tempdir().expect("a temp dir is created");
    let lib = build(dir.path(), "\"flatbuffers\"", &[("a", "t.p", DOCS)]);
    let args = ["--crate-type", "rlib", "-o", "libgenerated.rlib"];
    drive("rustc", &args, dir.path(), &lib, "rlib");
    let library = format!(
        "generated={}",
        dir.path().join("libgenerated.rlib").display()
    );
    let args = ["--test", "--extern", &library];
    drive("rustdoc", &args, dir.path(), &lib, "doctest");

    // The blocks are still code blocks, and a named language stays.
    let source = std::fs::read_to_string(lib.with_file_name("t.p.rs")).expect("the module");
    assert!(source.contains("/// ```text"), "{source}");
    assert!(source.contains("/// ~~~text"), "{source}");
    assert!(source.contains("/// ```ridl,ignore"), "{source}");
    assert!(source.contains("/// ```rust"), "{source}");
}

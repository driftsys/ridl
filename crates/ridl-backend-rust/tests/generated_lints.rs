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
    drive_in("2021", driver, args, root, lib, context);
}

fn drive_in(edition: &str, driver: &str, args: &[&str], root: &Path, lib: &Path, context: &str) {
    drive_with_std(edition, driver, args, root, lib, context, true);
}

fn drive_with_std(
    edition: &str,
    driver: &str,
    args: &[&str],
    root: &Path,
    lib: &Path,
    context: &str,
    std: bool,
) {
    let ridl_rt = if std {
        rustc::ridl_rt_rlib(root)
    } else {
        rustc::ridl_rt_rlib_without_std(root)
    };
    let mut command = Command::new(driver);
    command.args(["--edition", edition, "--crate-name", "generated"]);
    if std {
        command.args(["--cfg", r#"feature="std""#]);
    }
    command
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
        "{driver} must accept the generated crate ({context}, edition {edition}):\n{shown}"
    );
}

const METADATA: &[&str] = &["--crate-type", "rlib", "--emit=metadata", "-D", "warnings"];

const EVERY: &str = "\"flatbuffers\", \"proto3\", \"podbuf\"";

/// Every kind of declaration marked `@deprecated`, and every position that
/// names one.
const DEPRECATED: &str = r#"package q.a

/// @deprecated "gone"
type Aged : integer [0..100] = 2
/// @deprecated "gone"
type Ratio : float [0.0..1.0 step 0.25] = 0.5
/// @deprecated "gone"
type Label : string [0..8] = "xy"
/// @deprecated "gone"
type Blob : bytes [0..8] = "xy"
/// @deprecated "gone"
type Flag : boolean = true
/// @deprecated "gone"
type Free : integer
/// @deprecated "gone"
enum Mode { OFF = 0  ON = 1 }
/// @deprecated "gone"
open enum Lamp { OFF = 0  ON = 1 }
/// @deprecated "gone"
enumset Bits { A = 0  B = 1 }
/// @deprecated "gone"
open enumset OBits { A = 0 }
/// @deprecated "gone"
struct Old { a : Aged  m : Mode  l : [Label; 0..2]  k : [Label : Ratio; 0..2] }
/// @deprecated "gone"
union Choice { left : Aged  right : Old }
/// @deprecated "gone"
const LIMIT : Aged = 3
/// @deprecated "gone"
const PLAIN : integer = 3

struct Holder {
  aged : Aged
  ratio : Ratio
  label : Label
  blob : Blob
  flag : Flag
  free : Free
  mode : Mode
  lamp : Lamp
  bits : Bits
  obits : OBits
  old : Old
  choice : Choice
  list : [Aged; 0..2]
  pairs : [Mode; 2]
  keyed : [Label : Old; 0..2]
  pair : (x : Aged, y : Mode)
  opt : Aged?
  /// @deprecated "gone"
  gone : Aged
}
union Wrap { one : Holder  two : Choice  three : Mode }

interface I {
  signal aged : Aged @[50ms..500ms]
  signal agedInit : Aged = 4 @[50ms..500ms]
  signal mode : Mode = 1 @[50ms..500ms]
  signal holder : Holder @[50ms..500ms]
  signal choice : Choice @[50ms..500ms]
  /// @deprecated "gone"
  signal dead : Aged @[50ms..500ms]
  event old : Old
  event bits : Bits
  command set(v : Aged, m : Mode, o : Old)
  query get(v : Aged) : (out : Aged, m : Mode)
  query pick(c : Choice) : Old
  fixed f : Aged
}
"#;

#[test]
fn a_deprecated_type_draws_no_warning_in_the_wasm_module() {
    let dir = tempfile::tempdir().expect("a temp dir is created");
    let lib = build(dir.path(), EVERY, &[("a", "q.a", DEPRECATED)]);
    let mut args = METADATA.to_vec();
    args.extend(["--cfg", r#"feature="wasm-exports""#, "-o", "lib.rmeta"]);
    drive("rustc", &args, dir.path(), &lib, "wasm");
}

/// Stream replies of a deprecated struct and scalar, and of a deprecated
/// struct of another package. The face names each only in the `where` clause
/// of its `Serve` type.
const STREAMS: &str = r#"package q.a
/// @deprecated "gone"
struct Old { a : integer [0..9] }
/// @deprecated "gone"
type Aged : integer [0..100] = 2
type Arg : integer [0..9]
interface Whole {
  query stream(c : Arg) : <Old>
}
interface Scalar {
  query stream(c : Arg) : <Aged>
}
interface Upload {
  command put(s : <Old>)
  query sum(s : <Aged>) : Old
  query pipe(s : <Old>) : <Aged>
}
"#;

const FOREIGN_STREAM: &str = r#"package q.b
type Arg : integer [0..9]
interface Far {
  query stream(c : Arg) : <q.a.Old>
}
"#;

#[test]
fn a_stream_reply_of_a_deprecated_type_draws_no_warning() {
    for encodings in ["\"flatbuffers\"", "\"proto3\"", "\"podbuf\"", EVERY] {
        let dir = tempfile::tempdir().expect("a temp dir is created");
        let lib = build(
            dir.path(),
            encodings,
            &[("a", "q.a", STREAMS), ("b", "q.b", FOREIGN_STREAM)],
        );
        assert_interface(&lib, "q.a", "whole");
        assert_interface(&lib, "q.a", "scalar");
        assert_interface(&lib, "q.a", "upload");
        assert_interface(&lib, "q.b", "far");
        let mut args = METADATA.to_vec();
        args.extend(["-o", "lib.rmeta"]);
        drive("rustc", &args, dir.path(), &lib, encodings);
    }
}

/// Names the deprecated types of `q.a` from another package.
const DEPRECATED_USE: &str = r#"package q.b
struct Far { aged : q.a.Aged  mode : q.a.Mode  old : q.a.Old  list : [q.a.Label; 0..2] }
union Pick { a : q.a.Aged  b : q.a.Choice }
interface J {
  signal aged : q.a.Aged @[50ms..500ms]
  signal mode : q.a.Mode = 1 @[50ms..500ms]
  event old : q.a.Old
  command set(v : q.a.Aged)
}
"#;

fn deprecated_builds_without_warnings(encodings: &str) {
    let dir = tempfile::tempdir().expect("a temp dir is created");
    let lib = build(
        dir.path(),
        encodings,
        &[("a", "q.a", DEPRECATED), ("b", "q.b", DEPRECATED_USE)],
    );
    let mut args = METADATA.to_vec();
    args.extend(["-o", "lib.rmeta"]);
    if !encodings.is_empty() {
        assert_interface(&lib, "q.a", "i");
        assert_interface(&lib, "q.b", "j");
    }
    drive("rustc", &args, dir.path(), &lib, encodings);
}

#[test]
fn a_deprecated_type_draws_no_warning_without_an_encoding() {
    deprecated_builds_without_warnings("");
}

#[test]
fn a_deprecated_type_draws_no_warning_with_flatbuffers() {
    deprecated_builds_without_warnings("\"flatbuffers\"");
}

#[test]
fn a_deprecated_type_draws_no_warning_with_proto3() {
    deprecated_builds_without_warnings("\"proto3\"");
}

#[test]
fn a_deprecated_type_draws_no_warning_with_podbuf() {
    deprecated_builds_without_warnings("\"podbuf\"");
}

#[test]
fn a_deprecated_type_draws_no_warning_with_every_encoding() {
    deprecated_builds_without_warnings(EVERY);
}

/// A package whose own `Aged` is not deprecated and that also names the
/// deprecated `q.a.Aged`.
const SAME_NAME: &str = r#"package q.b
type Aged : integer [0..100] = 2
struct Local { aged : Aged }
struct Far { aged : q.a.Aged }
"#;

/// The attributes of each struct and impl of `items`, with the name of the
/// struct or of the implementing type.
fn attributed(items: &[syn::Item]) -> Vec<(String, bool)> {
    let allows = |attrs: &[syn::Attribute]| {
        attrs.iter().any(|attr| {
            attr.path().is_ident("allow")
                && attr
                    .parse_args::<syn::Ident>()
                    .is_ok_and(|lint| lint == "deprecated")
        })
    };
    items
        .iter()
        .filter_map(|item| match item {
            syn::Item::Struct(item) => Some((item.ident.to_string(), allows(&item.attrs))),
            syn::Item::Impl(item) => match item.self_ty.as_ref() {
                syn::Type::Path(path) => Some((
                    path.path.segments.last()?.ident.to_string(),
                    allows(&item.attrs),
                )),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

#[test]
fn a_type_named_like_a_deprecated_one_of_another_package_gets_no_allow() {
    // The same sources with nothing deprecated: some generated items allow the
    // lint whatever the source says, so the two builds are compared.
    let plain = DEPRECATED.replace("/// @deprecated \"gone\"\n", "");
    for encodings in ["", EVERY] {
        let allows = |declaring: &str| {
            let dir = tempfile::tempdir().expect("a temp dir is created");
            let lib = build(
                dir.path(),
                encodings,
                &[("a", "q.a", declaring), ("b", "q.b", SAME_NAME)],
            );
            let mut args = METADATA.to_vec();
            args.extend(["-o", "lib.rmeta"]);
            drive("rustc", &args, dir.path(), &lib, encodings);
            let source = std::fs::read_to_string(lib.with_file_name("q.b.rs")).expect("the module");
            attributed(&syn::parse_file(&source).expect("the module parses").items)
        };
        let with = allows(DEPRECATED);
        let without = allows(&plain);
        let of = |found: &[(String, bool)], name: &str| -> Vec<bool> {
            found
                .iter()
                .filter(|(item, _)| item == name)
                .map(|(_, allow)| *allow)
                .collect()
        };
        for name in ["Aged", "Local"] {
            assert!(!of(&with, name).is_empty(), "no item of {name}");
            assert_eq!(
                of(&with, name),
                of(&without, name),
                "{name} names no deprecated type ({encodings})"
            );
        }
        // `Far` names `q.a.Aged`, so the two builds differ on it.
        assert!(of(&with, "Far").iter().all(|allow| *allow), "{encodings}");
        assert_ne!(of(&with, "Far"), of(&without, "Far"), "{encodings}");
    }
}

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

/// Asserts that the module `lib` belongs to has the face of the interface
/// `name`: a skipped interface leaves only a note, and then nothing of it is
/// compiled.
fn assert_interface(lib: &Path, package: &str, name: &str) {
    let source =
        std::fs::read_to_string(lib.with_file_name(format!("{package}.rs"))).expect("the module");
    assert!(
        source.contains(&format!("pub mod {name} {{")),
        "the interface `{name}` of `{package}` must be generated:\n{}",
        source
            .lines()
            .filter(|line| line.contains("carries no generated"))
            .collect::<Vec<_>>()
            .join("\n")
    );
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
  query get(v : Plain) : Plain [
    ensure result <= 6.283185307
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
        if !encodings.is_empty() {
            assert_interface(&lib, "q.a", "i");
        }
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

fn lint_generated(root: &Path, lib: &Path, context: &str) {
    let mut args = METADATA.to_vec();
    args.extend(["-o", "libgenerated.rmeta"]);
    for edition in ["2021", "2024"] {
        drive_in(edition, "clippy-driver", &args, root, lib, context);
    }
}

#[test]
fn fixed_array_fills_pass_clippy() {
    let arrays = r#"package demo
enum Mode { OFF = 0 ON = 1 }
open enum Lamp { OFF = 0 ON = 1 }
enumset Bits { LEFT = 0 }
type Count : integer [0..10]
type Tag : string [1..8] = "unit"
struct Item { value : boolean }
struct Holder {
    modes : [Mode; 2]
    lights : [Lamp; 2]
    masks : [Bits; 2]
    flags : [boolean; 2]
    numbers : [integer; 2]
    ratios : [float; 2]
    names : [string [0..8]; 2]
    blobs : [bytes [0..8]; 2]
    counts : [Count; 2]
    tags : [Tag; 2]
    items : [Item; 2]
}
"#;
    for encodings in ["", "\"proto3\"", "\"flatbuffers\"", "\"podbuf\"", EVERY] {
        let dir = tempfile::tempdir().unwrap();
        let mut source = arrays.to_owned();
        // Only include shapes that every selected encoding can represent.
        if !encodings.contains("proto3") {
            source.push_str("struct Nested { pairs : [[integer; 2]; 2] }\n");
            if encodings.is_empty() {
                source.push_str("struct Optional { pairs : [integer?; 2] }\n");
            }
        }
        let lib = build(dir.path(), encodings, &[("a", "demo", &source)]);
        lint_generated(dir.path(), &lib, encodings);
        if encodings.contains("proto3") {
            let code = std::fs::read_to_string(lib.with_file_name("demo.rs")).unwrap();
            assert!(code.contains("unwrap_or(Mode::Off)"));
            assert!(code.contains("unwrap_or_else(|| <Lamp as ::core::convert::From<"));
            assert_eq!(code.matches("__it.next().unwrap_or_default()").count(), 2);
            assert!(code.contains("unwrap_or_else(|| Count::new_unchecked(0i64))"));
            // A named string keeps its empty fill: its `Default` is its init.
            assert!(code.contains("unwrap_or_else(|| Tag::new_unchecked("));
            assert!(code.contains("unwrap_or_else(|| __ridl_pb_decode_Item(&[]))"));
        }
    }
}

#[test]
fn enumset_spelling_passes_clippy_in_the_crate_and_a_consumer() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let source = "package demo\nenumset Doors { FrontLeft = 0 REAR = 1 }\n";
    let lib = build(root, "", &[("a", "demo", source)]);
    std::fs::write(
        root.join("consumer.rs"),
        "use generated::demo::Doors;\npub const FRONT: Doors = Doors::FrontLeft;\n",
    )
    .unwrap();
    for edition in ["2021", "2024"] {
        let mut args = METADATA.to_vec();
        args.extend(["-o", "libgenerated.rmeta"]);
        drive_in(edition, "clippy-driver", &args, root, &lib, "enum set");
        let output = Command::new("clippy-driver")
            .current_dir(root)
            .args(METADATA)
            .args([
                "--edition",
                edition,
                "-L",
                ".",
                "--extern",
                "generated=libgenerated.rmeta",
                "consumer.rs",
            ])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "consumer ({edition}): {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

#[test]
fn tabs_in_documentation_pass_clippy_and_survive_rustdoc() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let source = "package demo
/// A value\twith a tab.
///
/// ```text
/// \tfirst\tsecond
/// ```
///
/// \tindented\tblock
struct Holder { value : boolean }

/// Two columns.
///
/// ```text
/// left\tright
/// ```
struct Columns { value : boolean }
";
    let lib = build(root, "", &[("a", "demo", source)]);
    lint_generated(root, &lib, "tabs");
    drive("rustdoc", &["-o", "html"], root, &lib, "tabs");
    let html =
        std::fs::read_to_string(root.join("html/generated/demo/struct.Holder.html")).unwrap();
    assert!(html.contains("A value\twith a tab."));
    assert!(html.contains("<code>\tfirst\tsecond</code>"));
    assert!(html.contains("<code>indented\tblock</code>"));
    let columns =
        std::fs::read_to_string(root.join("html/generated/demo/struct.Columns.html")).unwrap();
    assert!(columns.contains("<code>left\tright</code>"));
}

#[test]
fn podbuf_refuses_optional_array_elements() {
    for (body, field) in [
        ("struct Holder { items : [integer?; 2] }", "Holder.items"),
        (
            "enum Mode { OFF = 0 } struct Holder { items : [Mode?; 0..2] }",
            "Holder.items",
        ),
        (
            "struct Holder { items : [[integer?; 2]; 0..2] }",
            "Holder.items",
        ),
        (
            "struct Holder { items : [[integer; 2]?; 2] }",
            "Holder.items",
        ),
        (
            "struct Holder { items : [integer : [boolean?; 2]; 0..2] }",
            "Holder.items",
        ),
        (
            "struct Holder { pair : (x : [integer?; 2], y : boolean) }",
            "HolderPair.x",
        ),
        (
            "interface I { query read() : (items : [integer?; 2], n : integer) }",
            "IReadReply.items",
        ),
        (
            "struct Arg { items : [integer?; 2] } interface I { command send(arg : Arg) }",
            "Arg.items",
        ),
        (
            "struct Arm { items : [integer?; 2] } union Choice { item : Arm }",
            "Arm.items",
        ),
    ] {
        let source = format!("package demo\n{body}\n");
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        build(root, "", &[("a", "demo", &source)]);
        for (emit, encodings) in [(ridlc::Emit::Podbuf, ""), (ridlc::Emit::Rust, "\"podbuf\"")] {
            std::fs::write(
                root.join("ridl.toml"),
                format!(
                    "[workspace]\nmembers = [\"a\"]\n[backend.rust]\nencodings = [{encodings}]\n"
                ),
            )
            .unwrap();
            let run =
                ridlc::run_build(root, &root.join("out"), &[emit], ridl_core::Frozen::No).unwrap();
            let expected = format!(
                "an array element of `demo.{field}` is optional, but podbuf has no presence bit for an array element"
            );
            assert!(
                run.has_error() && run.diagnostics.iter().any(|d| d.message == expected),
                "{emit:?} should refuse {field}: {:?}",
                run.diagnostics
            );
        }
    }
}

#[test]
fn only_the_rust_codec_checks_optional_elements_in_a_zero_size_head() {
    for length in ["0", "0..0"] {
        let source = format!("package demo\nstruct Holder {{ items : [integer?; {length}] }}\n");
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        build(root, "", &[("a", "demo", &source)]);
        let headers = root.join("headers");
        let run = ridlc::run_build(
            root,
            &headers,
            &[ridlc::Emit::Podbuf],
            ridl_core::Frozen::No,
        )
        .unwrap();
        assert!(!run.has_error(), "{:?}", run.diagnostics);
        let header = std::fs::read_to_string(headers.join("demo.h")).unwrap();
        assert!(!header.contains("demo_holder"));

        std::fs::write(
            root.join("ridl.toml"),
            "[workspace]\nmembers = [\"a\"]\n[backend.rust]\nencodings = [\"podbuf\"]\n",
        )
        .unwrap();
        let run = ridlc::run_build(
            root,
            &root.join("out"),
            &[ridlc::Emit::Rust],
            ridl_core::Frozen::No,
        )
        .unwrap();
        let expected = "an array element of `demo.Holder.items` is optional";
        assert!(
            run.has_error() && run.diagnostics.iter().any(|d| d.message.contains(expected)),
            "{:?}",
            run.diagnostics
        );
    }
}

#[test]
fn podbuf_preserves_optional_fields() {
    let source = "package demo
struct Item { value : integer? }
struct Holder {
    items : [Item; 2]?
    pairs : [(x : integer?, y : boolean); 2]
    byId : [integer : boolean; 0..2]?
}
interface I { query read() : (item : Item?, n : integer) }
";
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let lib = build(root, "\"podbuf\"", &[("a", "demo", source)]);
    let run = ridlc::run_build(
        root,
        &root.join("headers"),
        &[ridlc::Emit::Podbuf],
        ridl_core::Frozen::No,
    )
    .unwrap();
    assert!(!run.has_error(), "{:?}", run.diagnostics);
    let header = std::fs::read_to_string(root.join("headers/demo.h")).unwrap();
    assert!(header.contains("demo_item_has_value_at"));
    assert!(header.contains("demo_holder_has_items_at"));
    lint_generated(root, &lib, "optional fields");
}

#[test]
fn direction_marks_in_documentation_keep_line_comments() {
    for mark in ['\u{200e}', '\u{200f}', '\u{061c}'] {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let comment = format!("/// left{mark}right");
        let source = format!("package demo\n{comment}\nstruct Holder {{ value : boolean }}\n");
        build(root, "", &[("a", "demo", &source)]);
        let code = std::fs::read_to_string(root.join("generated/demo.rs")).unwrap();
        assert!(code.lines().any(|line| line == comment), "{mark:?}");
    }
}

#[test]
fn direction_controls_in_documentation_are_escaped() {
    let template = r#"package demo
/// Scalar MARK.
type Level : integer [0..10]
/// Constant MARK.
const MAX : Level = 10
/// Enumeration MARK.
enum Mode {
    /// Variant MARK.
    OFF = 0
}
/// Set MARK.
enumset Flags {
    /// Bit MARK.
    LOW = 0
}
/// Structure MARK.
struct Holder {
    /// Field MARK.
    level : Level
}
/// Union MARK.
union Choice {
    /// Arm MARK.
    one : Holder
}
/// Interface MARK.
interface Panel {
    /// Signal MARK.
    signal level : Level @10ms
    /// Event MARK.
    event change : Level
    /// Command MARK.
    command set(
        /// Parameter MARK.
        value : Level, mode : Mode
    )
    /// Query MARK.
    query read(
        /// Argument MARK.
        index : Level
    ) : Level
}
/// Service MARK.
service Screen {
    /// Nested MARK.
    panel : Panel
}
/// Ordinary text.
struct Plain { value : boolean }
type Tag : string [0..32 matches /aCONTROLb/]
"#;
    let controls = ('\u{202a}'..='\u{202e}').chain('\u{2066}'..='\u{2069}');
    for control in controls {
        for tab in ["", "\t"] {
            let dir = tempfile::tempdir().unwrap();
            let root = dir.path();
            let source = template
                .replace("MARK", &format!("left{tab}{control}right"))
                .replace("CONTROL", &control.to_string());
            let lib = build(root, "\"podbuf\"", &[("a", "demo", &source)]);
            let code = std::fs::read_to_string(root.join("generated/demo.rs")).unwrap();
            assert!(
                !code.contains(control),
                "raw {control:?} in generated source"
            );
            let escaped = format!(
                "left{}{}right",
                tab.escape_debug(),
                control.escape_unicode()
            );
            for line in template.lines().filter(|line| line.contains("MARK")) {
                let text = line
                    .trim()
                    .strip_prefix("/// ")
                    .unwrap()
                    .replace("MARK", &escaped);
                assert!(code.contains(&text), "missing {text}");
            }
            assert!(code.contains("#[doc = ::core::concat!("));
            assert!(code.contains("/// Ordinary text.\n#[derive("));
            assert!(code.contains(&format!("pattern `/a{}b/`", control.escape_unicode())));
            lint_generated(root, &lib, "direction controls");
            if control == '\u{202e}' {
                drive("rustdoc", &["-o", "html"], root, &lib, "direction controls");
                let html =
                    std::fs::read_to_string(root.join("html/generated/demo/struct.Holder.html"))
                        .unwrap();
                assert!(html.contains(&format!("Structure left{tab}{control}right.")));
            }
        }
    }
}

#[test]
fn declared_names_pass_naming_lints() {
    // A union arm requires a named type. Numeric constants need a declared type.
    // The interface name must differ from its face module. Services require
    // CamelCase, so Self exercises the keyword escape in derived descriptors.
    let source = r#"package demo
enum kind { A = 0 }
struct my_struct { v : boolean d : (x : boolean, y : boolean) }
type my_level : integer [0..3]
type UPPER_T : integer [0..3]
type free_value : integer
type Flag : boolean
union my_union { a : Flag }
type Ratio : float [0.0..10.0]
type Label : string [0..8]
const pattern = /[a-z]+/
const namedFloat : Ratio = 1.5
const namedInteger : my_level = 2
const namedBoolean : Flag = true
const namedString : Label = "hi"
const primitiveFloat : float = 1.5
const primitiveBoolean : boolean = true
const primitiveString : string = "hi"
const maxSpeed : integer = 5
const Max_Speed : integer = 6
const MAX : integer = 7
open enum open_kind { A = 0 }
open enum lamp { A = 0 }
enumset my_flags { FrontLeft = 0 REAR = 1 }
open enumset open_flags { left = 0 RIGHT = 1 }
internal struct AAC { v : boolean }
internal type DEF : integer [0..3]
internal type GHI : integer
internal enum JKL { A_B_C = 0 }
internal open enum MNO { A = 0 }
internal union PQR { a : Flag }
internal enumset STU { A = 0 }
internal open enumset VWX { A = 0 }
internal struct AB { d : (x : boolean, y : boolean) }
struct XYZ { v : boolean }
type QRS : integer [0..3]
type TUV : integer
enum WXY { A_B_C = 0 X = 1 }
open enum YZA { A_B_C = 0 X = 1 }
union BCD { a_b_c : Flag }
enumset EFG { A = 0 }
open enumset HIJ { A = 0 }
struct KL { m : (x : boolean, y : boolean) }
internal enum Kind { A_B_C = 0 X = 1 }
internal open enum OpenKind { A_B_C = 0 X = 1 }
internal union Choice { a_b_c : Flag }
internal interface ABC {
    signal c : Flag @[100ms..1s]
}
internal interface AD {
    signal c : Flag @[100ms..1s]
    b : ABC
}
interface PUB {
    signal c : Flag @[100ms..1s]
    b : my_Panel
}
service SVC {
    signal c : Flag @[100ms..1s]
}
struct Tail_ { v : boolean }
struct A1_2 { v : boolean d : (x : boolean, y : boolean) }
interface my_Panel {
    signal level : my_level @10ms
    event updated : my_struct
}
service Self {
    event ready : Flag
    panel : my_Panel
}
"#;
    for encodings in ["", EVERY] {
        let dir = tempfile::tempdir().unwrap();
        let lib = build(dir.path(), encodings, &[("a", "demo", source)]);
        let code = std::fs::read_to_string(lib.with_file_name("demo.rs")).unwrap();
        assert!(code.contains("#[allow(non_camel_case_types)]\npub struct my_struct"));
        for name in [
            "pattern",
            "namedFloat",
            "namedInteger",
            "namedBoolean",
            "namedString",
            "primitiveFloat",
            "maxSpeed",
            "primitiveBoolean",
            "primitiveString",
        ] {
            assert!(
                code.contains(&format!(
                    "#[allow(non_upper_case_globals)]\npub const {name}:"
                )),
                "{name}"
            );
        }
        for (kind, name) in [
            ("struct", "AAC"),
            ("struct", "DEF"),
            ("struct", "GHI"),
            ("enum", "JKL"),
            ("enum", "MNO"),
            ("enum", "PQR"),
            ("struct", "STU"),
            ("struct", "VWX"),
            ("struct", "ABD"),
            ("enum", "Kind"),
            ("enum", "OpenKind"),
            ("enum", "Choice"),
        ] {
            assert!(
                code.contains(&format!(
                    "#[allow(clippy::upper_case_acronyms)]\n#[allow(dead_code)]\npub(crate) {kind} {name}"
                )),
                "{name}"
            );
        }
        assert!(code.contains("pub struct MyStructD {"));
        assert!(code.contains("pub struct A12D {"));
        let mut expected = 12;
        if !encodings.is_empty() {
            for name in ["ABC", "ABCC", "ADC", "ADB"] {
                assert!(
                    code.contains(&format!(
                        "#[allow(clippy::upper_case_acronyms)]\n#[allow(dead_code)]\npub(crate) struct {name};"
                    )),
                    "{name}"
                );
            }
            assert!(code.contains(
                "#[allow(clippy::upper_case_acronyms)]\n#[allow(dead_code)]\npub(crate) enum ChoicePodbufArm"
            ));
            expected += 5;
        }
        assert_eq!(
            code.matches("#[allow(clippy::upper_case_acronyms)]")
                .count(),
            expected
        );
        assert!(!code.contains("#[allow(non_camel_case_types)]\npub struct A1_2 {"));
        assert!(!code.contains("#[allow(non_camel_case_types)]\npub struct Tail_ {"));
        assert!(code.contains("pub struct Unknownlamp("));
        assert!(!code.contains("#[allow(non_camel_case_types)]\npub struct Unknownlamp"));
        assert!(!code.contains("#[allow(non_upper_case_globals)]\npub const MAX:"));
        assert!(code.contains("#[allow(non_camel_case_types)]\npub struct Unknownopen_kind"));
        if !encodings.is_empty() {
            assert_interface(&lib, "demo", "my_panel");
            assert_interface(&lib, "demo", "self_");
            assert!(code.contains("#[allow(non_camel_case_types)]\npub struct Tail_FbView"));
            assert!(code.contains("#[repr(C, align(8))]\npub struct my_structPodbufHead"));
        }
        let mut args = METADATA.to_vec();
        args.extend(["-o", "libgenerated.rmeta"]);
        for edition in ["2021", "2024"] {
            for driver in ["rustc", "clippy-driver"] {
                drive_in(edition, driver, &args, dir.path(), &lib, encodings);
            }
        }
    }
}

#[test]
fn member_names_pass_naming_lints() {
    let source = r#"package demo
struct Holder {
    d__e : boolean
    s__t : string [0..8]
    o__p : integer?
    a__r : [boolean; 2]
    m__p : [integer : boolean; 0..2]
    t__p : (x__y : boolean, z : boolean)
    i__n : boolean = true
}
struct Plain { d_e : boolean h__ : boolean }
type Level : integer [0..100]
enum Mode { A__B = 0 }
enumset Bits { A__B = 0 }
union Choice { a__b : Holder }
interface Child {
    signal level : Level @10ms
    command set(value : Level)
}
interface Panel {
    signal s__g : Level @10ms
    signal signal_ : Level @10ms
    event e__v : Holder
    event event_ : Holder
    command c__m(p__a : Level)
    command plain(p__a : Level)
    command pair(p__a : Level, other : Level)
    command command_(value : Level)
    query q__r(p__a : Level) : Level [require p__a > 0]
    query checked(p__a : Level) : Level [require p__a > 0]
    query query_(value : Level) : Level
    fixed f__x : Level
    fixed fixed_ : Level
    query st__ream(value : Level) : <Holder>
    query stream_(value : Level) : <Holder>
    command up__load(data : <Holder>)
    command upload_(data : <Holder>)
    query up__query(data : <Holder>) : Level
    query uploadQuery_(data : <Holder>) : Level
    n__s : Child
    n__a : [Child; 2]
    nested_ : Child
}
interface Bad__Name { signal s__g : Level @10ms }
service InlineService { event e__v : Holder }

"#;
    for (encodings, expected) in [
        ("", 3),
        ("\"flatbuffers\"", 68),
        ("\"proto3\"", 59),
        ("\"podbuf\"", 71),
        (EVERY, 80),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let lib = build(dir.path(), encodings, &[("a", "demo", source)]);
        let code = std::fs::read_to_string(lib.with_file_name("demo.rs")).unwrap();
        assert!(code.contains("#[allow(non_snake_case)]\npub struct Holder {"));
        assert!(!code.contains("#[allow(non_snake_case)]\npub struct Plain {"));
        // `Child` has no name that draws the lint.
        for method in ["fn set(", "fn level("] {
            let mut lines = code.lines().map(str::trim);
            let mut previous = "";
            assert_eq!(code.contains(method), !encodings.is_empty(), "{method}");
            assert!(lines.all(|line| {
                let allowed = previous == "#[allow(non_snake_case)]";
                previous = line;
                !(allowed && line.contains(method))
            }));
        }
        assert_eq!(
            code.matches("#[allow(non_snake_case)]").count(),
            expected,
            "{encodings}"
        );
        if !encodings.is_empty() {
            assert_interface(&lib, "demo", "panel");
            assert_interface(&lib, "demo", "bad__name");
            assert_interface(&lib, "demo", "inline_service");
        }
        let mut args = METADATA.to_vec();
        args.extend(["-o", "libgenerated.rmeta"]);
        for edition in ["2021", "2024"] {
            // `clippy-driver` also reports every lint of rustc.
            drive_in(edition, "clippy-driver", &args, dir.path(), &lib, encodings);
            if encodings == EVERY {
                drive_with_std(
                    edition,
                    "clippy-driver",
                    &args,
                    dir.path(),
                    &lib,
                    encodings,
                    false,
                );
            }
        }
    }
}

/// MANI-006 checks the package name of a manifest only, so a package in a
/// subdirectory can have a name that draws the lint. Its name is a module of
/// the crate root, and a module of `instances` when the system has a component
/// of the package.
#[test]
fn package_names_pass_naming_lints() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("ridl.toml"),
        "[package]\nname = \"demo\"\nversion = \"1.0.0\"\n[backend.rust]\nencodings = [\"podbuf\"]\n",
    )
    .unwrap();
    for (folder, file, source) in [
        (
            "sub__dir",
            "api.ridl",
            "package demo.sub__dir\ntype Level : integer [0..100]\nservice Panel { signal level : Level @[100ms..1s] }\n",
        ),
        (
            "sub__dir",
            "parts.rsdl",
            "package demo.sub__dir\ncomponent Lamp { offers Panel }\ncomponent Eye { requires Panel }\n",
        ),
        (
            "sub__dir/in_ner",
            "inner.ridl",
            "package demo.sub__dir.in_ner\ntype Inner : integer [0..100]\n",
        ),
        (
            "leaf__dir",
            "leaf.ridl",
            "package demo.leaf__dir\ntype Leaf : integer [0..100]\n",
        ),
        (
            "inNer",
            "camel.ridl",
            "package demo.inNer\ntype Camel : integer [0..100]\n",
        ),
        (
            "top",
            "system.rsdl",
            "package demo.top\nimport demo.sub__dir.Lamp\nimport demo.sub__dir.Eye\nsystem Top { Lamp Eye }\n",
        ),
    ] {
        let folder = dir.path().join(folder);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(file), source).unwrap();
    }
    let out = dir.path().join("generated");
    let run = ridlc::run_build(
        dir.path(),
        &out,
        &[ridlc::Emit::Rust],
        ridl_core::Frozen::No,
    )
    .expect("the build runs");
    assert!(!run.has_error(), "{:?}", run.diagnostics);
    let lib = out.join("lib.rs");
    let root = std::fs::read_to_string(&lib).unwrap();
    assert_eq!(
        root.matches("#[allow(non_snake_case)]").count(),
        3,
        "{root}"
    );
    let instances = std::fs::read_to_string(out.join("__ridl_instances.rs")).unwrap();
    assert!(
        instances.contains("#[allow(non_snake_case)]\npub mod sub__dir")
            || instances.contains("#[allow(non_snake_case)]\n    pub mod sub__dir"),
        "{instances}"
    );
    let mut args = METADATA.to_vec();
    args.extend(["-o", "libgenerated.rmeta"]);
    for edition in ["2021", "2024"] {
        drive_in(
            edition,
            "clippy-driver",
            &args,
            dir.path(),
            &lib,
            "package names",
        );
    }
}

#[test]
fn compound_contracts_pass_clippy() {
    let source = r#"package q.a
type Count : integer
type Rate : float
type Flag : boolean
enum State { OFF = 0, ON = 1 }
open enum Mode { LOW = 0, HIGH = 1 }
const HIGH : Mode = 1
const ALIAS = HIGH
const LIMIT = 0.1
const YES = true
interface Checks {
 command rangeCheck(x: Count) [
 require x >= 0 && x <= 2
 ] @[..1s]
 command extreme(x: Count) [
 require x <= 9223372036854775807
 ] @[..1s]
 command extremeEqual(x: Count) [
 require x >= 9223372036854775807 || x <= -9223372036854775808
 ] @[..1s]
 command extremeBeside(x: Count) [
 require x > 0 && x <= 9223372036854775807
 ] @[..1s]
 command extremeTwice(x: Count) [
 require x <= 9223372036854775807 && x >= -9223372036854775808
 ] @[..1s]
 query extremePair(x: Count): Count [
 ensure result <= 9223372036854775807
 ensure x >= -9223372036854775808
 ] @[..1s]
 query extremeOther(x: Count): Count [
 ensure result > 0 && x >= -9223372036854775808
 ] @[..1s]
 query twiceAsked(x: Count): Count [
 require x > 1 || x > 1
 ensure result > 1 || result > 1
 ] @[..1s]
 query twiceStreamed(x: Count): <Count> [
 require x > 1 || x > 1
 ] @[..1s]
 command twoAsOne(x: Count) [
 require x == 1 || x > 1
 ] @[..1s]
 command twice(x: Count) [
 require x > 1 || x > 1
 ] @[..1s]
 command neverTrue(x: Count) [
 require x > 1
 require x <= 1
 ] @[..1s]
 command redundant(x: Count) [
 require x > 1 && x > 5
 ] @[..1s]
 // The pinned clippy does not refuse this one by default. Earlier releases,
 // 1.96 among them, do: `nonminimal_bool` and `overly_complex_bool_expr`.
 command absorbed(x: Flag) [
 require x && (x || x == false)
 ] @[..1s]
 query check(x: Count): Count [
 require x < 0 || x >= 10
 require x != 20
 ensure result >= x && result < 30
 ] @[..1s]
 query flags(x: Flag): Flag [
 require !x || x == true
 ensure result && x != YES
 ] @[..1s]
 query rates(x: Rate): Rate [
 require !(LIMIT <= x)
 ensure result < x || -0.1 > result
 ] @[..1s]
 query modes(x: Mode): Mode [
 require ALIAS != x
 ensure result == Mode.HIGH
 ] @[..1s]
 query stateCheck(x: State): State [
 require x == State.ON
 ensure State.OFF != result
 ] @[..1s]
 query pair(x: Count): (min: Count, max: Count) [
 ensure result.min <= result.max && result.max > x
 ] @[..1s]
}
"#;
    let dir = tempfile::tempdir().unwrap();
    let lib = build(dir.path(), "\"flatbuffers\"", &[("a", "q.a", source)]);
    assert_interface(&lib, "q.a", "checks");
    lint_generated(dir.path(), &lib, "contract expressions");
}

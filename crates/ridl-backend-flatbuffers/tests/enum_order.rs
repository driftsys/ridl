//! The order of an enum and the tables that use it in the schema text
//! (driftsys/ridl#1600). `flatc` accepts a forward reference to a table, but
//! not to an enum, so the emit writes an enum before the first table whose
//! field is typed by it, and moves no other declaration.
//!
//! `planus` accepts a forward reference to an enum, so it cannot show the
//! defect. These tests pin the order of the declarations.

mod support;

use ridl_ir::v2;
use support::{compile_with_planus, compile_with_planus_and_siblings};

const Z: &str = "enum Z {\n  a = 0\n}\n";
const NO_ZERO: &str = "enum Z {\n  a = 1\n}\n";

fn compile(file: &str, body: &str) -> v2::Package {
    let output = ridlc::compile(file, &format!("package p\n{body}"));
    // TYPL-406 (`missing-docs`) is left out: the sources have no docs.
    assert!(
        output
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.code.as_str() == "TYPL-406"),
        "{body}: {:?}",
        output.diagnostics
    );
    output.package
}

/// The kind and name of every declaration of the schema, in text order.
fn declarations(package: &v2::Package) -> Vec<String> {
    let generated = ridl_backend_flatbuffers::generate(package)
        .unwrap_or_else(|error| panic!("{}", error.message));
    compile_with_planus("p.fbs", &generated.fbs_source);
    generated
        .fbs_source
        .lines()
        .filter(|line| {
            ["enum ", "table ", "union "]
                .iter()
                .any(|start| line.starts_with(start))
        })
        .map(|line| {
            line.split_whitespace()
                .take(2)
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect()
}

#[track_caller]
fn assert_order(body: &str, expected: &[&str]) {
    assert_eq!(declarations(&compile("p.ridl", body)), expected, "{body}");
}

#[test]
fn an_enum_used_before_its_declaration_is_written_first() {
    for decl in [Z, NO_ZERO] {
        for field in ["Z", "Z?", "[Z; 0..4]", "[Z; 4]", "[Z; 0..4]?"] {
            assert_order(
                &format!("struct S {{\n  f: {field}\n}}\n{decl}"),
                &["enum Z", "table S", "table ZBox"],
            );
        }
    }
}

/// `flatc` rejects an enum written twice ("enum already exists").
#[test]
fn an_enum_that_two_tables_need_is_written_once() {
    assert_order(
        &format!("struct S {{\n  f: Z\n}}\nstruct T {{\n  f: Z\n}}\n{Z}"),
        &["enum Z", "table S", "table T", "table ZBox"],
    );
}

#[test]
fn an_enum_with_a_null_value_used_before_its_declaration_is_written_first() {
    let null = "enum Z {\n  null = 0\n  b = 1\n}\n";
    for field in ["Z", "[Z; 0..4]"] {
        assert_order(
            &format!("struct S {{\n  f: {field}\n}}\n{null}"),
            &["enum Z", "table S", "table ZBox"],
        );
    }
}

#[test]
fn a_struct_that_an_interaction_carries_is_written_after_its_enum() {
    assert_order(
        &format!("struct S {{\n  f: Z\n}}\ninterface I {{\n  signal s: S @[100ms..1s]\n}}\n{Z}"),
        &["enum Z", "table S", "table ZBox", "enum IOrdinal"],
    );
}

#[test]
fn an_enum_of_a_later_file_is_written_first() {
    let dir = tempfile::tempdir().expect("temp dir");
    let write = |path: &str, text: &str| {
        std::fs::write(dir.path().join(path), text).expect("write");
    };
    write(
        "ridl.toml",
        "[package]\nname = \"p\"\nversion = \"1.0.0\"\n",
    );
    write("a.typl", "package p\nstruct S {\n  f: Z\n  g: Z?\n}\n");
    write("b.typl", &format!("package p\n{Z}"));
    let mut db = ridl_core::RidlDatabase::default();
    let output = ridlc::compile_workspace(&mut db, dir.path()).expect("load");
    assert_eq!(
        declarations(&output.checked[0].ir),
        ["enum Z", "table S", "table ZBox"]
    );
}

/// The order inside an included schema counts too: `flatc` reads it first.
#[test]
fn an_included_schema_writes_its_enum_first() {
    let dir = tempfile::tempdir().expect("temp dir");
    let write = |path: &str, text: &str| {
        let path = dir.path().join(path);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("directory");
        std::fs::write(path, text).expect("write");
    };
    write("ridl.toml", "[workspace]\nmembers = [\"p\", \"q\"]\n");
    for name in ["p", "q"] {
        write(
            &format!("{name}/ridl.toml"),
            &format!("[package]\nname = \"{name}\"\nversion = \"1.0.0\"\n"),
        );
    }
    write("p/p.typl", "package p\nimport q.T\nstruct S {\n  f: T\n}\n");
    write(
        "q/q.typl",
        &format!("package q\nstruct T {{\n  f: Z\n}}\n{Z}"),
    );
    let mut db = ridl_core::RidlDatabase::default();
    let output = ridlc::compile_workspace(&mut db, dir.path()).expect("load");
    let package = |name: &str| {
        &output
            .checked
            .iter()
            .find(|checked| checked.ir.name == name)
            .expect("member")
            .ir
    };
    let p = ridl_backend_flatbuffers::generate_with(package("p"), &[package("q")]).expect("p");
    let q = ridl_backend_flatbuffers::generate(package("q")).expect("q");
    compile_with_planus_and_siblings("p.fbs", &p.fbs_source, &[("q.fbs", &q.fbs_source)]);
    assert_eq!(
        declarations(package("q")),
        ["enum Z", "table T", "table ZBox"]
    );
}

/// A field names an enum of its own package by the bare name, also when a
/// package whose name is a prefix of this one declares the same name.
#[test]
fn a_local_enum_is_written_first_when_a_parent_package_has_the_same_name() {
    let dir = tempfile::tempdir().expect("temp dir");
    let write = |path: &str, text: &str| {
        let path = dir.path().join(path);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("directory");
        std::fs::write(path, text).expect("write");
    };
    write("ridl.toml", "[workspace]\nmembers = [\"a\", \"a.b\"]\n");
    for name in ["a", "a.b"] {
        write(
            &format!("{name}/ridl.toml"),
            &format!("[package]\nname = \"{name}\"\nversion = \"1.0.0\"\n"),
        );
    }
    write("a/a.typl", &format!("package a\n{Z}"));
    write(
        "a.b/b.typl",
        &format!("package a.b\nstruct S {{\n  f: Z\n}}\n{Z}"),
    );
    let mut db = ridl_core::RidlDatabase::default();
    let output = ridlc::compile_workspace(&mut db, dir.path()).expect("load");
    assert!(
        output
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.code.as_str() == "TYPL-406"),
        "{:?}",
        output.diagnostics
    );
    let package = output
        .checked
        .iter()
        .find(|checked| checked.ir.name == "a.b")
        .expect("member");
    assert_eq!(
        declarations(&package.ir),
        ["enum Z", "table S", "table ZBox"]
    );
}

/// An enum moves to the first table that needs it. The enums that one table
/// needs keep their source order, and every other declaration keeps its place.
#[test]
fn only_an_enum_that_a_table_needs_moves() {
    assert_order(
        "struct A {\n  x: boolean\n}\n\
         struct S {\n  f: Y\n  g: X\n}\n\
         enum W {\n  a = 0\n}\n\
         struct B {\n  x: boolean\n}\n\
         enum X {\n  a = 0\n}\n\
         enum Y {\n  a = 0\n}\n\
         struct T {\n  f: X\n}\n",
        &[
            "table A",
            "enum X",
            "enum Y",
            "table S",
            "enum W",
            "table B",
            "table T",
            "table WBox",
            "table XBox",
            "table YBox",
        ],
    );
}

/// No table needs the enum before its place: a tuple, a map value and a union
/// arm are written in generated tables after every declaration.
#[test]
fn an_enum_that_no_declared_table_needs_keeps_its_place() {
    for field in ["(x: Z, y: Z?)", "[string [0..8] : Z?; 0..4]", "boolean"] {
        let order = declarations(&compile(
            "p.ridl",
            &format!("struct S {{\n  f: {field}\n}}\n{Z}"),
        ));
        assert_eq!(&order[..2], ["table S", "enum Z"], "{field}");
    }
    assert_order(
        &format!("union U {{\n  a: Z\n}}\nstruct S {{\n  f: U\n}}\n{Z}"),
        &[
            "union UUnion",
            "table U",
            "table S",
            "enum Z",
            "table UABox",
            "table ZBox",
        ],
    );
}

/// An enum named like a scalar keyword is referenced by its qualified name, so
/// the field needs it like any other (driftsys/ridl#1601).
#[test]
fn an_enum_named_like_a_scalar_keyword_is_written_before_the_struct() {
    assert_order(
        "struct S {\n  f: bool\n}\nenum bool {\n  a = 0\n}\n",
        &["enum bool", "table S", "table boolBox"],
    );
}

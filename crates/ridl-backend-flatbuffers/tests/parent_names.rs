//! References to a declaration of the package itself whose short name a parent
//! package also declares (driftsys/ridl#1611). `flatc` looks a short name up in
//! the parent namespaces too: it takes a parent's enum or union before any
//! table of the package, and a parent's table where the package's own table is
//! not yet declared. So the emit writes such a reference fully qualified.
//!
//! `planus` does not show the defect. These tests pin the schema text.

#[allow(dead_code)]
mod support;

use support::compile_with_planus_and_siblings;

/// The schema of `target`, generated beside the other packages of a workspace
/// that holds `packages`, each a `(name, body)` pair.
fn schema(packages: &[(&str, &str)], target: &str) -> String {
    let dir = tempfile::tempdir().expect("temp dir");
    let write = |path: &str, text: &str| {
        let path = dir.path().join(path);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("directory");
        std::fs::write(path, text).expect("write");
    };
    let members: Vec<String> = packages
        .iter()
        .map(|(name, _)| format!("\"{name}\""))
        .collect();
    write(
        "ridl.toml",
        &format!("[workspace]\nmembers = [{}]\n", members.join(", ")),
    );
    for (name, body) in packages {
        write(
            &format!("{name}/ridl.toml"),
            &format!("[package]\nname = \"{name}\"\nversion = \"1.0.0\"\n"),
        );
        write(
            &format!("{name}/p.ridl"),
            &format!("package {name}\ntype T : integer [0..10]\ntype K : string [0..8]\n{body}"),
        );
    }
    let mut db = ridl_core::RidlDatabase::default();
    let output = ridlc::compile_workspace(&mut db, dir.path()).expect("load");
    // Warnings are left out: the sources have no docs.
    assert!(
        output
            .diagnostics
            .iter()
            .all(|diagnostic| !diagnostic.code.as_str().starts_with("FORM-")
                && diagnostic.severity != ridl_core::Severity::Error),
        "{:?}",
        output.diagnostics
    );
    let others: Vec<&ridl_ir::v2::Package> =
        output.checked.iter().map(|checked| &checked.ir).collect();
    let generate = |ir: &ridl_ir::v2::Package| {
        ridl_backend_flatbuffers::generate_with(ir, &others).map(|generated| generated.fbs_source)
    };
    let mut siblings = Vec::new();
    let mut entry = None;
    for checked in &output.checked {
        if checked.ir.name == target {
            entry = Some(generate(&checked.ir).unwrap_or_else(|error| panic!("{}", error.message)));
        } else if let Ok(source) = generate(&checked.ir) {
            siblings.push((format!("{}.fbs", checked.ir.name), source));
        }
    }
    let entry = entry.expect("target member");
    let siblings: Vec<(&str, &str)> = siblings
        .iter()
        .map(|(file, source)| (file.as_str(), source.as_str()))
        .collect();
    compile_with_planus_and_siblings(&format!("{target}.fbs"), &entry, &siblings);
    entry
}

/// The field lines and union declarations of the schema, each prefixed with the
/// name of its table.
fn references(schema: &str) -> Vec<String> {
    let mut table = "";
    let mut lines = Vec::new();
    for line in schema.lines() {
        if let Some(rest) = line.strip_prefix("table ") {
            table = rest.trim_end_matches(" {");
        } else if line.starts_with("union ") {
            lines.push(line.to_string());
        } else if let Some(field) = line.strip_prefix("  ")
            && field.contains(" (id: ")
        {
            lines.push(format!("{table}.{}", field.split(" (id: ").next().unwrap()));
        }
    }
    lines
}

#[track_caller]
fn assert_references(schema: &str, expected: &[&str]) {
    let found = references(schema);
    for line in expected {
        assert!(found.iter().any(|f| f == line), "no `{line}` in:\n{schema}");
    }
}

const PARENT_STRUCT: &str = "struct W { x: T }\nstruct Z { p: T }\n";
const PARENT_ENUM: &str = "struct W { x: T }\nenum Z { a = 0 }\n";
const USES: &str = "struct S {\n  w: a.W\n  f: Z\n  o: Z?\n  r: [Z; 0..4]\n  m: [K : Z; 0..4]\n}\n";

#[test]
fn a_reference_to_a_struct_declared_later_is_qualified() {
    let child = format!("import a.W\n{USES}struct Z {{ q: T }}\n");
    let out = schema(&[("a", PARENT_STRUCT), ("a.b", &child)], "a.b");
    assert_references(
        &out,
        &[
            "S.f: a.b.Z",
            "S.o: a.b.Z",
            "S.r: [a.b.Z]",
            "SMEntry.value: a.b.Z",
        ],
    );
}

#[test]
fn a_reference_to_a_union_declared_later_is_qualified() {
    let child = format!("import a.W\n{USES}struct N {{ q: T }}\nunion Z {{ n: N }}\n");
    let out = schema(&[("a", PARENT_STRUCT), ("a.b", &child)], "a.b");
    assert_references(
        &out,
        &[
            "S.f: a.b.Z",
            "S.o: a.b.Z",
            "S.r: [a.b.Z]",
            "SMEntry.value: a.b.Z",
        ],
    );
}

/// `flatc` takes the parent's enum also where the struct is declared first.
#[test]
fn a_struct_named_like_a_parent_enum_is_qualified_at_every_position() {
    for child in [
        format!("import a.W\n{USES}struct Z {{ q: T }}\n"),
        format!("import a.W\nstruct Z {{ q: T }}\n{USES}"),
    ] {
        let out = schema(&[("a", PARENT_ENUM), ("a.b", &child)], "a.b");
        assert_references(
            &out,
            &[
                "S.f: a.b.Z",
                "S.o: a.b.Z",
                "S.r: [a.b.Z]",
                "SMEntry.value: a.b.Z",
            ],
        );
    }
}

#[test]
fn a_union_arm_is_qualified() {
    let child = "import a.W\nstruct H { w: a.W }\nunion U { z: Z  y: Y }\n\
                 struct Z { q: T }\nstruct N { q: T }\nunion Y { n: N }\n";
    let parent = "struct W { x: T }\nstruct Z { p: T }\nstruct Y { p: T }\n";
    let out = schema(&[("a", parent), ("a.b", child)], "a.b");
    assert_references(&out, &["union UUnion { z: a.b.Z, y: a.b.Y }"]);
}

#[test]
fn a_reference_to_a_generated_table_is_qualified() {
    let parent = "struct W { x: T }\nstruct SF { p: T }\nstruct SGEntry { p: T }\n\
                  struct UTBox { p: T }\nstruct SHField1 { p: T }\n";
    let child = "import a.W\nstruct S {\n  w: a.W\n  f: (x: T, y: T)\n  g: [K : T; 0..4]\n\
                 \x20 h: (u: (x: T, y: T), v: T)\n}\nunion U { t: T }\n";
    let out = schema(&[("a", parent), ("a.b", child)], "a.b");
    assert_references(
        &out,
        &[
            "S.f: a.b.SF",
            "S.g: [a.b.SGEntry]",
            "SH.field_1: a.b.SHField1",
            "union UUnion { t: a.b.UTBox }",
        ],
    );
}

/// The parent's name can be one its schema generates: `ZBox` is the box table
/// of the parent's named scalar `Z`.
#[test]
fn a_name_that_the_parent_schema_generates_counts() {
    let parent = "struct W { x: T }\ntype Z : integer [0..3]\n";
    let child = "import a.W\nstruct S {\n  w: a.W\n  f: ZBox\n}\nstruct ZBox { q: T }\n";
    let out = schema(&[("a", parent), ("a.b", child)], "a.b");
    assert_references(&out, &["S.f: a.b.ZBox"]);
}

#[test]
fn a_parent_two_levels_up_counts() {
    let child = "import a.W\nstruct S {\n  w: a.W\n  f: Z\n}\nstruct Z { q: T }\n";
    let out = schema(&[("a", PARENT_STRUCT), ("a.b.c", child)], "a.b.c");
    assert_references(&out, &["S.f: a.b.c.Z"]);
}

/// A schema that includes both this one and the parent's can read the parent's
/// first, so the parent counts also where this schema does not include it.
#[test]
fn a_parent_that_the_schema_does_not_include_counts() {
    let child = "struct S {\n  f: Z\n}\nstruct Z { q: T }\n";
    let out = schema(&[("a", PARENT_STRUCT), ("a.b", child)], "a.b");
    assert!(!out.contains("include"), "{out}");
    assert_references(&out, &["S.f: a.b.Z"]);
}

/// `flatc` looks a name up in the parent namespaces only.
#[test]
fn a_package_that_is_not_a_parent_does_not_count() {
    let child = "struct S {\n  f: Z\n}\nstruct Z { q: T }\n";
    for other in ["a.c", "a.b.c", "b"] {
        let out = schema(&[(other, PARENT_STRUCT), ("a.b", child)], "a.b");
        assert_references(&out, &["S.f: Z"]);
    }
    // `a` is a string prefix of `ab` but not its parent.
    let out = schema(&[("a", PARENT_STRUCT), ("ab", child)], "ab");
    assert_references(&out, &["S.f: Z"]);
}

/// A parent whose schema the backend refuses has no file to clash with.
#[test]
fn a_parent_that_cannot_be_projected_does_not_stop_the_package() {
    let parent = "enum Z { null = 1 }\nstruct R { z: Z }\n";
    let child = "struct S {\n  f: Z\n}\nstruct Z { q: T }\n";
    let out = schema(&[("a", parent), ("a.b", child)], "a.b");
    assert_references(&out, &["S.f: Z"]);
}

/// An enum of the package is declared before each table that uses it, so
/// `flatc` finds it first and its short name stays.
#[test]
fn a_reference_to_an_enum_of_the_package_stays_short() {
    let child = "struct S {\n  f: Z\n}\nenum Z { a = 0 }\n";
    for parent in [PARENT_STRUCT, PARENT_ENUM] {
        let out = schema(&[("a", parent), ("a.b", child)], "a.b");
        assert_references(&out, &["S.f: Z"]);
    }
}

/// `flatc` reads the short name `int` as the scalar, and `a.b.int` as the
/// table.
#[test]
fn a_struct_named_like_a_scalar_keyword_is_qualified() {
    let parent = "struct W { x: T }\nstruct int { p: T }\n";
    let child = "import a.W\nstruct int { q: T }\nstruct S {\n  w: a.W\n  f: int\n}\n";
    let out = schema(&[("a", parent), ("a.b", child)], "a.b");
    assert_references(&out, &["S.f: a.b.int"]);
}

/// From the namespace `a.b`, `flatc` reads `a.b.Z` in `a.a.b` and in
/// `a.b.a.b` before it reads it in `a.b`, so the short name stays where one of
/// those packages declares `Z`.
#[test]
fn a_name_that_would_capture_the_qualified_spelling_stays_short() {
    for capturing in ["a.a.b", "a.b.a.b"] {
        let child = format!(
            "import {capturing}.W\nstruct Z {{ q: T }}\nstruct S {{\n  w: {capturing}.W\n  f: Z\n}}\n"
        );
        let out = schema(
            &[
                ("a", PARENT_STRUCT),
                (capturing, PARENT_STRUCT),
                ("a.b", &child),
            ],
            "a.b",
        );
        assert_references(&out, &["S.f: Z"]);
    }
}

/// `flatc` does not read `a.b.Z` in these packages from the namespace `a.b`.
#[test]
fn a_name_that_cannot_capture_does_not_stop_the_qualification() {
    let child = "struct S {\n  f: Z\n}\nstruct Z { q: T }\n";
    for other in ["b.a.b", "a.c.a.b", "a.a.b.c", "aa.b"] {
        let out = schema(
            &[("a", PARENT_STRUCT), (other, PARENT_STRUCT), ("a.b", child)],
            "a.b",
        );
        assert_references(&out, &["S.f: a.b.Z"]);
    }
}

//! References to a declaration of the package itself whose short name a parent
//! package also declares (driftsys/ridl#1611). `flatc` looks a short name up in
//! the parent namespaces too: it takes a parent's enum or union before any
//! table of the package, and a parent's table where the package's own table is
//! not yet declared.
//!
//! A reference to a declaration named like a scalar keyword starts with the
//! full name and can use a relative name such as `x.int` in `int.x`.
//! `flatc` reads the short name as the scalar
//! (driftsys/ridl#1601, driftsys/ridl#1619).
//!
//! `planus` does not show these defects. These tests pin the schema text.

#[allow(dead_code)]
mod support;

use support::compile_with_planus_and_siblings;

/// The schema of `target`, generated beside the other packages of a workspace
/// that holds `packages`, each a `(name, body)` pair, checked with `planus`.
fn schema(packages: &[(&str, &str)], target: &str) -> String {
    generate_target(packages, target).unwrap_or_else(|message| panic!("{message}"))
}

/// [`schema`], or the message of the refusal.
fn generate_target(packages: &[(&str, &str)], target: &str) -> Result<String, String> {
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
            entry = Some(generate(&checked.ir).map_err(|error| error.message));
        } else if let Ok(source) = generate(&checked.ir) {
            siblings.push((format!("{}.fbs", checked.ir.name), source));
        }
    }
    let entry = entry.expect("target member")?;
    let siblings: Vec<(&str, &str)> = siblings
        .iter()
        .map(|(file, source)| (file.as_str(), source.as_str()))
        .collect();
    compile_with_planus_and_siblings(&format!("{target}.fbs"), &entry, &siblings);
    Ok(entry)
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

#[test]
fn a_scalar_field_stays_distinct_from_a_local_table_named_like_its_type() {
    let body = "struct int { q: T }\ntype N : integer [-100000..100000]\n\
                struct S {\n  v: N\n  w: int\n}\n";
    let out = schema(&[("p", body)], "p");
    assert_references(&out, &["S.v: int", "S.w: p.int"]);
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

const SCALAR_KEYWORDS: [&str; 20] = [
    "bool", "byte", "ubyte", "short", "ushort", "int", "uint", "long", "ulong", "double", "int8",
    "uint8", "int16", "uint16", "int32", "uint32", "int64", "uint64", "float32", "float64",
];

/// A body that declares `decl` last and references it, as `name`, at every
/// position.
fn keyword_uses(name: &str, decl: &str) -> String {
    format!(
        "struct L {{}}\nstruct S {{\n  f: {name}\n  o: {name}?\n  r: [{name}; 0..4]\n  \
         m: [K : {name}; 0..4]\n  t: (x: {name}, y: {name}?)\n}}\n\
         union U {{ z: {name}  l: L }}\n{decl}\n"
    )
}

/// The lines of [`keyword_uses`] outside the union, with `name` as written.
fn keyword_lines(name: &str) -> Vec<String> {
    [
        format!("S.f: {name}"),
        format!("S.r: [{name}]"),
        format!("SMEntry.value: {name}"),
        format!("ST.field_1: {name}"),
    ]
    .to_vec()
}

#[test]
fn a_struct_or_union_named_like_a_scalar_keyword_is_qualified_at_every_position() {
    for name in SCALAR_KEYWORDS {
        for decl in [
            format!("struct {name} {{ q: T }}"),
            format!("union {name} {{ l: L }}"),
        ] {
            let out = schema(&[("p", &keyword_uses(name, &decl))], "p");
            let mut expected = keyword_lines(&format!("p.{name}"));
            expected.push(format!("S.o: p.{name}"));
            expected.push(format!("union UUnion {{ z: p.{name}, l: L }}"));
            let expected: Vec<&str> = expected.iter().map(String::as_str).collect();
            assert_references(&out, &expected);
        }
    }
}

/// `flatc` accepts no forward reference to an enum, so the enum is also written
/// before the first table that uses it.
#[test]
fn an_enum_named_like_a_scalar_keyword_is_qualified_and_written_first() {
    for name in SCALAR_KEYWORDS {
        for keyword in ["enum", "open enum"] {
            let decl = format!("{keyword} {name} {{ a = 0 }}");
            let out = schema(&[("a.b", &keyword_uses(name, &decl))], "a.b");
            let mut expected = keyword_lines(&format!("a.b.{name}"));
            expected.push(format!("S.o: a.b.{name} = null"));
            expected.push(format!("{name}Box.value: a.b.{name}"));
            expected.push(format!("UZBox.value: a.b.{name}"));
            let expected: Vec<&str> = expected.iter().map(String::as_str).collect();
            assert_references(&out, &expected);
            let declared = out.find(&format!("enum {name} : int")).expect("enum");
            assert!(declared < out.find("table S {").expect("table"), "{out}");
        }
    }
}

/// The refusal for `p.int` in the packages `packages`, generated for `target`.
#[track_caller]
fn assert_keyword_refused(packages: &[(&str, &str)], target: &str, reason: &str) {
    let error = generate_target(packages, target).expect_err("must refuse");
    assert_eq!(
        error,
        format!(
            "package `{target}`: `int` cannot be referenced in the FlatBuffers schema: flatc \
             reads the short name as the scalar `int`, and {reason}. Rename the declaration."
        )
    );
}

const TABLES: [&str; 2] = [
    "struct int { p: T }",
    "struct L { p: T }\nunion int { l: L }",
];
const ENUMS: [&str; 2] = ["enum int { a = 0 }", "open enum int { a = 0 }"];
/// Declarations that have no FlatBuffers declaration of their own name.
const INLINED: [&str; 2] = ["type int : integer [0..1]", "enumset int { a = 0 }"];

/// A body that declares `decl` and references `int` from a field.
fn referencing(decl: &str) -> String {
    format!("{decl}\nstruct S {{\n  f: int\n}}\n")
}

/// From `a.b`, `flatc` reads `a.b.int` in `a.a.b` first. An enum of that name
/// there takes any reference; a struct or a union takes a reference to a struct
/// or a union.
#[test]
fn a_scalar_keyword_name_is_refused_only_if_both_qualified_spellings_are_taken() {
    let local_tables =
        TABLES.map(|decl| (decl, ENUMS.to_vec().into_iter().chain(TABLES).collect()));
    let local_enums = ENUMS.map(|decl| (decl, ENUMS.to_vec()));
    let cells: Vec<(&str, Vec<&str>)> = local_tables.into_iter().chain(local_enums).collect();
    for capturing in ["a.a.b", "a.b.a.b"] {
        for (local, captures) in &cells {
            for capture in captures {
                let body = referencing(local);
                let out = schema(&[(capturing, capture), ("a.b", &body)], "a.b");
                assert_references(&out, &["S.f: b.int"]);
                assert_keyword_refused(
                    &[(capturing, capture), ("a.b.b", capture), ("a.b", &body)],
                    "a.b",
                    &format!("package `{capturing}` takes the qualified name `a.b.int`"),
                );
            }
        }
    }
}

/// `flatc` looks an enum up before a table, so a struct or a union of another
/// package does not take a reference to an enum. A named scalar and an enum set
/// have no declaration in the schema and take nothing.
#[test]
fn a_scalar_keyword_name_that_nothing_captures_is_qualified() {
    for capturing in ["a.a.b", "a.b.a.b"] {
        let enum_local = ENUMS.iter().flat_map(|local| {
            TABLES
                .iter()
                .chain(&INLINED)
                .map(move |other| (local, other))
        });
        let table_local = TABLES
            .iter()
            .flat_map(|local| INLINED.iter().map(move |other| (local, other)));
        // A capturing package that does not declare the name.
        let absent = TABLES
            .iter()
            .chain(&ENUMS)
            .map(|local| (local, &"struct Other { p: T }"));
        for (local, other) in enum_local.chain(table_local).chain(absent) {
            let out = schema(&[(capturing, other), ("a.b", &referencing(local))], "a.b");
            assert_references(&out, &["S.f: a.b.int"]);
        }
    }
}

/// `a.ab.c` is not `ab.c` or a parent of it followed by `ab.c`, so it takes
/// nothing from `ab.c`.
#[test]
fn a_package_name_that_only_ends_like_a_capturing_one_does_not_capture() {
    let out = schema(
        &[
            ("a.ab.c", TABLES[0]),
            ("ab.c", &referencing("struct int { q: T }")),
        ],
        "ab.c",
    );
    assert_references(&out, &["S.f: ab.c.int"]);
}

/// Only the first segment of a dotted name is read as a type.
#[test]
fn a_scalar_keyword_name_in_a_package_with_a_later_keyword_segment_is_qualified() {
    for package in ["a.int", "a.string"] {
        let out = schema(&[(package, &referencing("struct int { q: T }"))], package);
        assert_references(&out, &[&format!("S.f: {package}.int")]);
    }
}

#[test]
fn a_scalar_keyword_name_stays_qualified_when_the_other_file_includes_this_one() {
    let other = "import a.b.S\nstruct int { x: T }\nstruct U { s: S }\n";
    let out = schema(&[("a.a.b", other), ("a.b", &referencing(TABLES[0]))], "a.b");
    assert_references(&out, &["S.f: a.b.int"]);
}

#[test]
fn a_scalar_package_segment_is_omitted_at_each_reference() {
    for first in ["int", "string", "bool", "float32"] {
        let target = format!("{first}.x");
        let caller = format!("{first}.y");
        let body = format!("import {target}.Z\n{}", keyword_uses("Z", ""));
        for decl in [
            DECLARES_Z,
            "enum Z { a = 0 }",
            "struct N {}\nunion Z { n: N }",
        ] {
            let out = schema(&[(&target, decl), (&caller, &body)], &caller);
            let mut expected = keyword_lines("x.Z");
            if decl.starts_with("enum") {
                expected.extend([
                    "S.o: x.Z = null".to_string(),
                    "UZBox.value: x.Z".to_string(),
                ]);
            } else {
                expected.extend([
                    "S.o: x.Z".to_string(),
                    "union UUnion { z: x.Z, l: L }".to_string(),
                ]);
            }
            assert_references(
                &out,
                &expected.iter().map(String::as_str).collect::<Vec<_>>(),
            );
        }
    }
}

#[test]
fn a_scalar_package_segment_can_be_omitted_for_a_local_or_parent_name() {
    let local = referencing(TABLES[0]);
    let out = schema(&[("int.x", &local)], "int.x");
    assert_references(&out, &["S.f: x.int"]);
    let child = "import int.Z\nstruct S { f: Z }";
    let out = schema(&[("int", DECLARES_Z), ("int.x", child)], "int.x");
    assert_references(&out, &["S.f: Z"]);
    let child = "struct Z { q: T }\nstruct S { f: Z }";
    let out = schema(&[("int", PARENT_ENUM), ("int.x", child)], "int.x");
    assert_references(&out, &["S.f: x.Z"]);
}

#[track_caller]
fn assert_segment_refused(packages: &[(&str, &str)], caller: &str, full: &str, advice: &str) {
    let first = full.split('.').next().unwrap();
    assert_eq!(
        generate_target(packages, caller),
        Err(format!(
            "package `{caller}`: `{full}` cannot be referenced in the FlatBuffers schema: \
             flatc reads the package segment `{first}` as a type. {advice}"
        ))
    );
}

#[test]
fn a_scalar_package_segment_is_refused_only_without_a_usable_spelling() {
    for target in ["int.x", "bool", "float.x", "string.x", "string"] {
        let body = format!("import {target}.Z\nstruct S {{ f: Z }}");
        assert_segment_refused(
            &[(target, DECLARES_Z), ("app", &body)],
            "app",
            &format!("{target}.Z"),
            "Rename the package segment.",
        );
    }
}

#[test]
fn a_scalar_segment_refusal_offers_to_rename_only_a_source_struct_or_union() {
    for decl in TABLES {
        assert_segment_refused(
            &[("bool", &referencing(decl))],
            "bool",
            "bool.int",
            "flatc reads the short name as the scalar `int`. \
             Rename the declaration or the package segment.",
        );
    }
    assert_segment_refused(
        &[("bool", &referencing(ENUMS[0]))],
        "bool",
        "bool.int",
        "flatc reads the short name as the scalar `int`. Rename the package segment.",
    );
}

#[test]
fn a_scalar_segment_refusal_suggests_an_earlier_declaration_only_when_it_helps() {
    let later = "struct S { f: Z }\nstruct Z { q: T }";
    for body in [later, "struct S { f: Z }\nunion Z { q: T }"] {
        assert_segment_refused(
            &[("int", DECLARES_Z), ("int.x", body)],
            "int.x",
            "int.x.Z",
            "Declare `Z` before this use, rename the declaration, or rename the package segment.",
        );
    }
    // Even after the declaration, the parent enum takes Z and int.x.x takes x.Z.
    assert_segment_refused(
        &[
            ("int", PARENT_ENUM),
            ("int.x.x", DECLARES_Z),
            ("int.x", later),
        ],
        "int.x",
        "int.x.Z",
        "Rename the declaration or the package segment.",
    );
}

#[test]
fn a_generated_tuple_table_has_no_declaration_to_move_or_rename() {
    let field = "struct S { t: (x: T, y: T) }";
    // A scalar of the same name does not declare the table either.
    for body in [field, &format!("type ST : integer [0..2]\n{field}")] {
        assert_segment_refused(
            &[("int", "struct ST { p: T }"), ("int.x", body)],
            "int.x",
            "int.x.ST",
            "Rename the package segment.",
        );
    }
}

#[test]
fn a_generated_map_entry_has_no_declaration_to_move_or_rename() {
    assert_segment_refused(
        &[
            ("int", "struct SMEntry { p: T }"),
            ("int.x", "struct S { m: [K : T; 0..4] }"),
        ],
        "int.x",
        "int.x.SMEntry",
        "Rename the package segment.",
    );
}

#[test]
fn a_generated_union_arm_box_has_no_declaration_to_move_or_rename() {
    assert_segment_refused(
        &[
            ("int", "struct UZBox { p: T }"),
            ("int.x", "union U { z: T }"),
        ],
        "int.x",
        "int.x.UZBox",
        "Rename the package segment.",
    );
}

#[test]
fn a_captured_generated_table_has_no_declaration_to_rename() {
    let parent = "struct ST { p: T }";
    assert_eq!(
        generate_target(
            &[
                ("a", parent),
                ("a.a.b", parent),
                ("a.b", "struct S { t: (x: T, y: T) }"),
            ],
            "a.b",
        ),
        Err(
            "package `a.b`: `a.b.ST` cannot be referenced in the FlatBuffers schema: \
             flatc reads the short name as the `ST` of package `a`, and package `a.a.b` takes the \
             qualified name `a.b.ST`. Rename the first package segment."
                .to_string()
        )
    );
}

/// The refusal of a reference that no spelling binds.
#[track_caller]
fn assert_refused(packages: &[(&str, &str)], target: &str, expected: &str) {
    let error = generate_target(packages, target).expect_err("must refuse");
    assert_eq!(
        error,
        format!("package `{target}`: {expected}. Rename the declaration.")
    );
}

const DECLARES_Z: &str = "struct Z { p: T }\n";

#[test]
fn a_captured_foreign_scalar_name_is_reported_with_its_package() {
    assert_refused(
        &[
            ("b", TABLES[0]),
            ("a.b", TABLES[0]),
            ("a.c", "import b.int\nstruct S { f: int }"),
        ],
        "a.c",
        "`b.int` cannot be referenced in the FlatBuffers schema: package `a.b` takes the \
         qualified name `b.int`",
    );
}

/// From `a.c`, `flatc` reads `b.Z` in `a.b` before `b`, and `b.Z` has no other
/// spelling there (driftsys/ridl#1618).
#[test]
fn a_reference_to_a_package_that_a_third_package_captures_is_refused() {
    let referencing = "import a.b.W\nimport b.Z\nstruct S {\n  w: a.b.W\n  f: b.Z\n}\n";
    let third = "struct Z { q: T }\nstruct W { x: T }\n";
    assert_refused(
        &[("b", DECLARES_Z), ("a.b", third), ("a.c", referencing)],
        "a.c",
        "`b.Z` cannot be referenced in the FlatBuffers schema: package `a.b` takes the \
         qualified name `b.Z`",
    );
    // A third schema can include the file of `a.b` before this one.
    assert_refused(
        &[
            ("b", DECLARES_Z),
            ("a.b", DECLARES_Z),
            ("a.c", "import b.Z\nstruct S {\n  f: b.Z\n}\n"),
        ],
        "a.c",
        "`b.Z` cannot be referenced in the FlatBuffers schema: package `a.b` takes the \
         qualified name `b.Z`",
    );
}

/// `flatc` reads `b.Z` as `a.b.Z` from `a.c`, and `a.a.b` does not declare
/// that name.
#[test]
fn a_captured_qualified_name_is_written_relative_to_a_shared_parent() {
    let referencing = format!(
        "import a.b.Z\n{}struct V {{}}\nunion U {{ z: a.b.Z  v: V }}\n",
        "struct S {\n  f: a.b.Z\n  o: a.b.Z?\n  r: [a.b.Z; 0..4]\n  m: [K : a.b.Z; 0..4]\n}\n"
    );
    for target in [DECLARES_Z, "enum Z { a = 0 }\n"] {
        let out = schema(
            &[("a.b", target), ("a.a.b", target), ("a.c", &referencing)],
            "a.c",
        );
        assert_references(&out, &["S.f: b.Z", "S.r: [b.Z]", "SMEntry.value: b.Z"]);
    }
}

/// The target is in a parent package, so its short name reaches it.
#[test]
fn a_captured_name_of_a_parent_package_is_written_short() {
    let out = schema(
        &[
            ("a", DECLARES_Z),
            ("a.b.a", DECLARES_Z),
            ("a.b.c", "import a.Z\nstruct S {\n  f: a.Z\n}\n"),
        ],
        "a.b.c",
    );
    assert_references(&out, &["S.f: Z"]);
}

/// A schema that includes this one is read after it, so its declarations take
/// no name here.
#[test]
fn a_package_that_includes_the_referencing_one_does_not_capture() {
    let third = "import a.c.S\nstruct Z { q: T }\nstruct W { s: a.c.S }\n";
    let out = schema(
        &[
            ("b", DECLARES_Z),
            ("a.b", third),
            ("a.c", "import b.Z\nstruct S {\n  f: b.Z\n}\n"),
        ],
        "a.c",
    );
    assert_references(&out, &["S.f: b.Z"]);
}

/// A name of this package, declared before the reference, takes it too.
#[test]
fn an_own_declaration_that_captures_is_refused_only_before_the_reference() {
    let referencing =
        |first: &str, last: &str| format!("import b.Z\n{first}struct S {{\n  f: b.Z\n}}\n{last}");
    let own = "struct Z { q: T }\n";
    assert_refused(
        &[("b", DECLARES_Z), ("a.b", &referencing(own, ""))],
        "a.b",
        "`b.Z` cannot be referenced in the FlatBuffers schema: package `a.b` takes the \
         qualified name `b.Z`",
    );
    let out = schema(&[("b", DECLARES_Z), ("a.b", &referencing("", own))], "a.b");
    assert_references(&out, &["S.f: b.Z"]);
}

/// `flatc` takes the parent's enum for `Z`, and reads `a.b.Z` in `a.a.b`, so
/// the reference to the table of this package is written `b.Z`.
#[test]
fn an_own_table_that_both_spellings_miss_is_written_relative() {
    let child = "struct Z { q: T }\nstruct S {\n  f: Z\n}\n";
    let out = schema(
        &[("a", PARENT_ENUM), ("a.a.b", DECLARES_Z), ("a.b", child)],
        "a.b",
    );
    assert_references(&out, &["S.f: b.Z"]);
}

/// `flatc` resolves no relative name before its declaration.
#[test]
fn an_own_table_declared_later_that_both_spellings_miss_is_refused() {
    let child = "struct S {\n  f: Z\n}\nstruct Z { q: T }\n";
    assert_refused(
        &[("a", PARENT_STRUCT), ("a.a.b", DECLARES_Z), ("a.b", child)],
        "a.b",
        "`a.b.Z` cannot be referenced in the FlatBuffers schema: flatc reads the short name \
         as the `Z` of package `a`, and package `a.a.b` takes the qualified name `a.b.Z`",
    );
}

/// Each arm of a union line is read and written, also where two arms of one
/// line change.
#[test]
fn each_captured_arm_of_a_union_is_written_relative() {
    let target = "struct Z { p: T }\nstruct Y { p: T }\n";
    let referencing = "import a.b.Z\nimport a.b.Y\nunion U { z: a.b.Z  y: a.b.Y }\n";
    let out = schema(
        &[("a.b", target), ("a.a.b", target), ("a.c", referencing)],
        "a.c",
    );
    assert_references(&out, &["union UUnion { z: b.Z, y: b.Y }"]);
}

/// The union `Z` of `a.b` declares the FlatBuffers union `ZUnion`, which
/// `flatc` looks up with the enums. So it takes a reference to an enum of that
/// name.
#[test]
fn a_generated_union_of_another_package_takes_an_enum_reference() {
    assert_refused(
        &[
            ("b", "enum ZUnion { a = 0 }\n"),
            ("a.b", "struct L { p: T }\nunion Z { l: L }\n"),
            ("a.c", "import b.ZUnion\nstruct S {\n  f: b.ZUnion\n}\n"),
        ],
        "a.c",
        "`b.ZUnion` cannot be referenced in the FlatBuffers schema: package `a.b` takes the \
         qualified name `b.ZUnion`",
    );
}

/// `flatc` looks an enum up before a table, so a struct of a third package
/// does not take a reference to an enum of another one.
#[test]
fn a_struct_of_a_third_package_does_not_take_an_enum_reference() {
    let out = schema(
        &[
            ("b", "enum Z { a = 0 }\n"),
            ("a.b", DECLARES_Z),
            ("a.c", "import b.Z\nstruct S {\n  f: b.Z\n}\n"),
        ],
        "a.c",
    );
    assert_references(&out, &["S.f: b.Z"]);
}

/// `flatc` has read the name of a table when it reads the fields of the table.
#[test]
fn a_table_takes_a_reference_of_its_own_field() {
    assert_refused(
        &[
            ("b", DECLARES_Z),
            ("a.b", "import b.Z\nstruct Z {\n  f: b.Z?\n}\n"),
        ],
        "a.b",
        "`b.Z` cannot be referenced in the FlatBuffers schema: package `a.b` takes the \
         qualified name `b.Z`",
    );
}

/// `a.b` includes `a.d`, which includes `a.c`.
#[test]
fn a_package_that_includes_the_referencing_one_through_another_does_not_capture() {
    let through = "import a.c.S\nstruct X { s: a.c.S }\n";
    let third = "import a.d.X\nstruct Z { q: T }\nstruct W { x: a.d.X }\n";
    let out = schema(
        &[
            ("b", DECLARES_Z),
            ("a.b", third),
            ("a.d", through),
            ("a.c", "import b.Z\nstruct S {\n  f: b.Z\n}\n"),
        ],
        "a.c",
    );
    assert_references(&out, &["S.f: b.Z"]);
}

/// `flatc` has read the name of a union when it reads the arms of the union.
/// The union `X` of `a.b` declares the FlatBuffers union `XUnion`.
#[test]
fn a_union_takes_a_reference_of_its_own_arm() {
    assert_refused(
        &[
            ("b", "struct XUnion { p: T }\n"),
            ("a.b", "import b.XUnion\nunion X { u: b.XUnion }\n"),
        ],
        "a.b",
        "`b.XUnion` cannot be referenced in the FlatBuffers schema: package `a.b` takes the \
         qualified name `b.XUnion`",
    );
}

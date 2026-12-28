//! The refusal of an enum value named `null` (driftsys/ridl#1593). `flatc`
//! rejects `= null` on a field whose enum declares a value named `null`, so the
//! emit refuses exactly the sources whose schema would hold such a field.

mod support;

use ridl_ir::v2;
use support::{compile_with_planus, compile_with_planus_and_siblings};

/// An enum whose `null` value is the zero member, so only an optional field
/// of it takes `= null`.
const ZERO: &str = "enum E {\n  null = 0\n  b = 1\n}\n";

/// An enum with no zero member, so every field of it takes `= null`.
const NO_ZERO: &str = "enum E {\n  null = 1\n  b = 2\n}\n";

fn compile(body: &str) -> v2::Package {
    let output = ridlc::compile("p.ridl", &format!("package p\n{body}"));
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

/// The message of the refusal for `E.null`, checked to name `field`.
#[track_caller]
fn assert_refused(body: &str, field: &str) {
    match ridl_backend_flatbuffers::generate(&compile(body)) {
        Ok(generated) => panic!("accepted:\n{}", generated.fbs_source),
        Err(error) => assert_eq!(error.message, refusal("E", field)),
    }
}

fn refusal(enum_name: &str, field: &str) -> String {
    format!(
        "package `p`: value `null` of enum `{enum_name}` cannot be in the FlatBuffers schema: \
         field `{field}` of the schema takes `= null`, and flatc rejects `= null` on a field \
         of an enum that declares a value named `null`. Rename the value."
    )
}

#[track_caller]
fn assert_accepted(body: &str) {
    let generated = ridl_backend_flatbuffers::generate(&compile(body))
        .unwrap_or_else(|error| panic!("{body}: {}", error.message));
    compile_with_planus("p.fbs", &generated.fbs_source);
}

#[test]
fn an_optional_field_is_refused() {
    assert_refused(&format!("{ZERO}struct S {{\n  f: E?\n}}\n"), "S.f");
}

#[test]
fn a_null_value_that_is_not_the_first_value_is_refused() {
    assert_refused(
        "enum E {\n  a = 0\n  null = 1\n}\nstruct S {\n  f: E?\n}\n",
        "S.f",
    );
}

#[test]
fn an_optional_tuple_field_is_refused() {
    assert_refused(
        &format!("{ZERO}struct S {{\n  f: (x: E?, y: E)\n}}\n"),
        "SF.field_1",
    );
}

#[test]
fn an_optional_map_value_is_refused() {
    assert_refused(
        &format!("{ZERO}struct S {{\n  f: [string [0..8] : E?; 0..4]\n}}\n"),
        "SFEntry.value",
    );
}

#[test]
fn a_required_field_of_an_enum_with_no_zero_member_is_refused() {
    // `S` is declared first, so its field is written before the box of `E`.
    assert_refused(&format!("struct S {{\n  f: E\n}}\n{NO_ZERO}"), "S.f");
}

#[test]
fn an_enum_with_no_zero_member_is_refused_by_its_box_table() {
    assert_refused(NO_ZERO, "EBox.value");
}

/// The packages `p` and `q`, where `p` imports the enum `q.E` declared by
/// `decl` and types a field by `field`.
fn generate_foreign(decl: &str, field: &str) -> (v2::Package, v2::Package) {
    import("p", "q", "E", decl, field)
}

/// The packages `user` and `home`, where `user` imports `home.name`, declared
/// by `decl`, and types the field `S.f` by `field`.
fn import(
    user: &str,
    home: &str,
    name: &str,
    decl: &str,
    field: &str,
) -> (v2::Package, v2::Package) {
    let dir = tempfile::tempdir().expect("temp dir");
    let write = |path: &str, text: &str| {
        let path = dir.path().join(path);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("directory");
        std::fs::write(path, text).expect("write");
    };
    write(
        "ridl.toml",
        &format!("[workspace]\nmembers = [\"{home}\", \"{user}\"]\n"),
    );
    for package in [user, home] {
        write(
            &format!("{package}/ridl.toml"),
            &format!("[package]\nname = \"{package}\"\nversion = \"1.0.0\"\n"),
        );
    }
    write(
        &format!("{home}/p.typl"),
        &format!("package {home}\n{decl}"),
    );
    write(
        &format!("{user}/p.typl"),
        &format!("package {user}\nimport {home}.{name}\nstruct S {{\n  f: {field}\n}}\n"),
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
    let package = |name: &str| {
        output
            .checked
            .iter()
            .find(|checked| checked.ir.name == name)
            .expect("member")
            .ir
            .clone()
    };
    (package(user), package(home))
}

/// The child package `a.b` of `a` is not `a` itself: the reference stays
/// foreign (driftsys/ridl#1601).
#[test]
fn an_optional_field_of_a_scalar_keyword_enum_of_a_child_package_is_refused() {
    let decl = "enum int {\n  null = 0\n  b = 1\n}\n";
    let (a, child) = import("a", "a.b", "int", decl, "int?");
    let error = ridl_backend_flatbuffers::generate_with(&a, &[&child]).expect_err("must refuse");
    assert_eq!(
        error.message,
        refusal("a.b.int", "S.f").replace("package `p`", "package `a`")
    );
}

#[test]
fn an_optional_field_of_a_foreign_enum_is_refused() {
    let (p, q) = generate_foreign(ZERO, "E?");
    let error = ridl_backend_flatbuffers::generate_with(&p, &[&q]).expect_err("must refuse");
    assert_eq!(error.message, refusal("q.E", "S.f"));
}

#[test]
fn a_required_field_of_a_foreign_enum_with_a_zero_member_is_accepted() {
    let (p, q) = generate_foreign(ZERO, "E");
    let p = ridl_backend_flatbuffers::generate_with(&p, &[&q]).expect("p");
    let q = ridl_backend_flatbuffers::generate(&q).expect("q");
    compile_with_planus_and_siblings("p.fbs", &p.fbs_source, &[("q.fbs", &q.fbs_source)]);
}

#[test]
fn a_value_that_differs_in_case_is_accepted() {
    for value in ["Null", "NULL"] {
        assert_accepted(&format!(
            "enum E {{\n  {value} = 1\n  b = 2\n}}\nstruct S {{\n  f: E?\n}}\n"
        ));
    }
}

#[test]
fn a_longer_name_that_starts_with_null_is_accepted() {
    for value in ["null_", "nullable"] {
        assert_accepted(&format!(
            "enum E {{\n  {value} = 1\n  b = 2\n}}\nstruct S {{\n  f: E?\n}}\n"
        ));
    }
}

/// The schema writes a bare scalar keyword only for a scalar, so an enum of
/// that name does not stop `= null` there.
#[test]
fn a_scalar_field_beside_an_enum_named_like_its_keyword_is_accepted() {
    assert_accepted("enum bool {\n  null = 0\n  b = 1\n}\nstruct S {\n  f: boolean?\n}\n");
    assert_accepted(
        "enum ubyte {\n  null = 0\n  b = 1\n}\nstruct S {\n  f: integer [0..100]?\n}\n",
    );
}

/// A field of an enum named like a scalar keyword is written qualified, so
/// `flatc` binds the enum and rejects `= null` on the field
/// (driftsys/ridl#1601).
#[test]
fn an_enum_named_like_a_scalar_keyword_is_refused() {
    let body = "enum bool {\n  null = 0\n  b = 1\n}\nstruct S {\n  f: bool?\n}\n";
    match ridl_backend_flatbuffers::generate(&compile(body)) {
        Ok(generated) => panic!("accepted:\n{}", generated.fbs_source),
        Err(error) => assert_eq!(error.message, refusal("bool", "S.f")),
    }
    let body = "enum int {\n  null = 1\n  b = 2\n}\n";
    match ridl_backend_flatbuffers::generate(&compile(body)) {
        Ok(generated) => panic!("accepted:\n{}", generated.fbs_source),
        Err(error) => assert_eq!(error.message, refusal("int", "intBox.value")),
    }
}

#[test]
fn a_field_that_does_not_take_null_is_accepted() {
    // The declaration alone, a required field, an optional array and a union
    // arm: none of them writes `= null` for an enum with a zero member.
    assert_accepted(ZERO);
    assert_accepted(&format!("{ZERO}struct S {{\n  f: E\n}}\n"));
    assert_accepted(&format!("{ZERO}struct S {{\n  f: [E; 0..4]?\n}}\n"));
    assert_accepted(&format!("{ZERO}union U {{\n  a: E\n}}\n"));
}

#[test]
fn another_field_that_takes_null_is_accepted() {
    assert_accepted(&format!(
        "{ZERO}enum F {{\n  b = 1\n}}\nstruct S {{\n  f: F?\n  g: boolean?\n  h: E\n}}\n"
    ));
}

#[test]
fn null_as_another_name_is_accepted() {
    assert_accepted("enumset F {\n  null = 0\n  b = 1\n}\nstruct S {\n  f: F?\n}\n");
    assert_accepted("struct A {\n  x: boolean\n}\nunion U {\n  null: A\n}\n");
    assert_accepted("struct S {\n  null: boolean?\n}\n");
}

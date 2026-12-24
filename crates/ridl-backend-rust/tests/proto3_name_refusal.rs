//! The proto3 codec refuses a package whose projected proto3 names collide,
//! and each source here gets the message `--emit proto` prints for it
//! (driftsys/ridl#997): a codec for such a package would write bytes that no
//! schema describes.

use ridl_backend_rust::WireEncoding;
use ridl_ir::v2;

/// Compiles `source` and requires that no diagnostic is an error.
fn package(source: &str) -> v2::Package {
    let output = ridlc::compile("names.ridl", source);
    assert!(
        output
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.severity != ridl_core::diag::Severity::Error),
        "the source compiles: {:?}\n{source}",
        output.diagnostics
    );
    output.package
}

fn rust_build(
    package: &v2::Package,
    encodings: &[WireEncoding],
) -> Result<ridl_backend_rust::Generated, ridl_backend_rust::GenerateError> {
    ridl_backend_rust::generate_pipeline(package, encodings, false, &[])
}

/// One source per kind of name collision that the checker accepts and the
/// `.proto` emitter refuses.
const COLLISIONS: &[(&str, &str)] = &[
    (
        "a union arm named `value`",
        "package p\nstruct A { x: integer [0..1] }\nunion U { value: A }\n",
    ),
    (
        "a declared type named like a root box",
        "package p\nenum E { A = 0 }\nstruct EBox { z: integer [0..1] }\n",
    ),
    (
        "a declared type named like an ordinal table",
        "package p\nstruct SOrdinal { z: integer [0..1] }\ninterface S {\n  signal reading: SOrdinal\n}\n",
    ),
    (
        "an interaction named `unspecified`",
        "package p\nstruct R { z: integer [0..1] }\ninterface S {\n  signal unspecified: R\n}\n",
    ),
    (
        "an interaction of an inline service named `unspecified`",
        "package p\nstruct R { z: integer [0..1] }\nservice Panel {\n  signal unspecified: R\n}\n",
    ),
    (
        "two enums with one value prefix",
        "package p\nenum FooBar { A = 1 }\nenum FOO_BAR { B = 1 }\n",
    ),
    (
        "two enum values with one prefixed name",
        "package p\nenum E { F_X = 1 }\nenum E_F { X = 1 }\n",
    ),
    (
        "a declared value named like the synthesized zero",
        "package p\nenum E { UNSPECIFIED = 1 }\n",
    ),
    (
        "a field named like a C++ presence accessor",
        "package p\nstruct S {\n  a: integer [0..1]?\n  has_a: integer [0..1]\n}\n",
    ),
    (
        "a field named like a C++ size accessor",
        "package p\nstruct S {\n  a: [integer [0..1]; 0..2]\n  a_size: integer [0..1]\n}\n",
    ),
    (
        "two fields with one escaped C++ getter",
        "package p\nstruct S {\n  class: integer [0..1]\n  class_: integer [0..1]\n}\n",
    ),
    (
        "a struct named like an enum value",
        "package p\nenum E { A = 0 }\nstruct E_A { z: integer [0..1] }\n",
    ),
    (
        "an enum named like an enum value",
        "package p\nenum E { A = 0 }\nenum E_A { B = 0 }\n",
    ),
    (
        "a union named like an enum value",
        "package p\nstruct R { z: integer [0..1] }\nenum E { A = 0 }\nunion E_A { first: R }\n",
    ),
    (
        "an enum value named like the zero of an ordinal table",
        "package p\nstruct R { z: integer [0..1] }\nenum Cabin_Ordinal { UNSPECIFIED = 0 }\ninterface Cabin {\n  signal reading: R\n}\n",
    ),
    (
        "a reserved name equal to the synthesized zero",
        "package p\nenum E {\n  A = 1\n  reserved UNSPECIFIED\n}\n",
    ),
    (
        "two ordinal tables with one prefix, in a package with no message",
        "package p\ninterface FooBar {}\ninterface Foo_Bar {}\n",
    ),
    (
        "two struct fields with one JSON name",
        "package p\nstruct S {\n  x1: integer [0..1]\n  x_1: integer [0..1]\n}\n",
    ),
    (
        "a field name ending in `_` beside the name without it",
        "package p\nstruct S {\n  a: integer [0..1]\n  a_: integer [0..1]\n}\n",
    ),
    (
        "two union arms with one JSON name",
        "package p\nstruct R { z: integer [0..1] }\nunion U {\n  FOO_1: R\n  foo1: R\n}\n",
    ),
    (
        "a map value named like the entry of its own map",
        "package p\nstruct FooEntry { z: integer [0..1] }\nstruct S { foo: [integer: FooEntry; 0..2] }\n",
    ),
    (
        "a field of a type named like a map entry of the struct",
        "package p\nstruct FooBarEntry { z: integer [0..1] }\nstruct S {\n  e: FooBarEntry\n  fooBar: [integer: integer [0..1]; 0..2]\n}\n",
    ),
    (
        "an array element named like a map entry of the struct",
        "package p\nstruct Foo1Entry { z: integer [0..1] }\nstruct S {\n  foo_1: [integer: integer [0..1]; 0..2]\n  e: [Foo1Entry; 0..2]\n}\n",
    ),
    (
        "an enum named like a map entry of the struct that names it",
        "package p\nenum FooEntry { A = 0 }\nstruct S {\n  foo: [integer: integer [0..1]; 0..2]\n  e: FooEntry\n}\n",
    ),
    (
        "a union named like a map entry of the struct that names it",
        "package p\nstruct R { z: integer [0..1] }\nunion FooEntry { r: R }\nstruct S {\n  foo: [integer: integer [0..1]; 0..2]\n  e: FooEntry\n}\n",
    ),
    (
        "a tuple message named like a map entry of its struct",
        "package p\nstruct S {\n  s: [integer: integer [0..1]; 0..2]\n  entry: (a: integer [0..1])\n}\n",
    ),
    (
        "a tuple message that names the entry of its own map",
        "package p\nstruct Field2Entry { z: integer [0..1] }\nstruct S { t: (a: Field2Entry, b: [integer: integer [0..1]; 0..2]) }\n",
    ),
    (
        "a reply tuple that names the entry of its own map",
        "package p\nstruct Field2Entry { z: integer [0..1] }\ninterface I {\n  query q(): (a: Field2Entry, b: [integer: integer [0..1]; 0..2]) @[..50ms]\n}\n",
    ),
    (
        "a tuple in a reply tuple that names the entry of its own map",
        "package p\nstruct Field2Entry { z: integer [0..1] }\ninterface I {\n  query q(): (a: (x: Field2Entry, y: [integer: integer [0..1]; 0..2]), b: integer [0..1]) @[..50ms]\n}\n",
    ),
    (
        "an interaction that protoc reads as the zero of its ordinal table",
        "package p\nstruct R { z: integer [0..1] }\ninterface I {\n  signal unspecified_: R\n}\n",
    ),
    (
        "an enum value that protoc reads as the synthesized zero",
        "package p\nenum E { Unspecified_ = 1 }\n",
    ),
];

#[test]
fn a_rust_build_with_proto3_refuses_what_the_proto_emitter_refuses() {
    let mut failures = Vec::new();
    for (row, source) in COLLISIONS {
        let package = package(source);
        let schema = match ridl_backend_proto::generate(&package) {
            Ok(_) => {
                failures.push(format!("{row}: --emit proto writes a schema"));
                continue;
            }
            Err(err) => err.message,
        };
        for encodings in [
            &[WireEncoding::Proto3][..],
            &[WireEncoding::FlatBuffers, WireEncoding::Proto3][..],
        ] {
            match rust_build(&package, encodings) {
                Ok(_) => failures.push(format!("{row}: {encodings:?} generates")),
                Err(err) if err.message != schema => failures.push(format!(
                    "{row}: {encodings:?} refuses with `{}`, not `{schema}`",
                    err.message
                )),
                Err(_) => {}
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_rust_build_without_proto3_accepts_a_colliding_package() {
    for (row, source) in COLLISIONS {
        let package = package(source);
        for encodings in [&[][..], &[WireEncoding::FlatBuffers][..]] {
            if let Err(err) = rust_build(&package, encodings) {
                panic!("{row}: {encodings:?} refuses with `{}`", err.message);
            }
        }
    }
}

/// Sources near a JSON name, a map entry or an enum value name collision that
/// `protoc` accepts.
const NEAR_COLLISIONS: &[(&str, &str)] = &[
    (
        "JSON names that differ after the character that follows an underscore",
        "package p\nstruct S {\n  a_bc: integer [0..1]\n  a_b_c: integer [0..1]\n}\n",
    ),
    (
        "enum value names that protoc reads apart",
        "package p\nstruct R { z: integer [0..1] }\nenum E { un_specified = 1 }\ninterface I {\n  signal x_ab: R\n  signal xab: R\n}\n",
    ),
    (
        "names that differ in the case of one letter of the JSON name",
        "package p\nstruct S {\n  a_b: integer [0..1]\n  ab: integer [0..1]\n}\n",
    ),
    (
        "one JSON name in two tuple positions, which are written as `field_N`",
        "package p\nstruct S { t: (x1: integer [0..1], x_1: integer [0..1]) }\n",
    ),
    (
        "a type named like a map entry that nothing names",
        "package p\nstruct FooEntry { z: integer [0..1] }\nstruct S { foo: [integer: integer [0..1]; 0..2] }\n",
    ),
    (
        "a type named like a map entry, named by another message",
        "package p\nstruct FooEntry { z: integer [0..1] }\nstruct S { foo: [integer: integer [0..1]; 0..2] }\nstruct T { e: FooEntry }\n",
    ),
    (
        "a named scalar, which is written as its backing type",
        "package p\ntype FooEntry : integer [0..1]\nstruct S {\n  foo: [integer: integer [0..1]; 0..2]\n  e: FooEntry\n}\n",
    ),
    (
        "a tuple that names the entry of a map in another position",
        "package p\nstruct Field1Entry { z: integer [0..1] }\nstruct S { t: (a: Field1Entry, b: [integer: integer [0..1]; 0..2]) }\n",
    ),
];

#[test]
fn a_name_near_a_collision_gets_both_the_schema_and_the_codec() {
    for (row, source) in NEAR_COLLISIONS {
        let package = package(source);
        if let Err(err) = ridl_backend_proto::generate(&package) {
            panic!("{row}: the schema is refused with `{}`", err.message);
        }
        if let Err(err) = rust_build(&package, &[WireEncoding::Proto3]) {
            panic!("{row}: the codec is refused with `{}`", err.message);
        }
    }
}

/// The whole text of each refusal of a name that only `protoc` compares: it
/// names the fields or values, the message or enum, and the first field that
/// names the type.
#[test]
fn each_protoc_name_refusal_says_what_collides() {
    let rows = [
        (
            "package p\nstruct S {\n  x1: integer [0..1]\n  x_1: integer [0..1]\n}\n",
            "`x1` is the default JSON name of two fields of message `S`: field `x1` of struct \
             `S`, and field `x_1` of struct `S`. protoc rejects that, so rename one of the two \
             so their JSON names differ.",
        ),
        (
            "package p\nstruct R { z: integer [0..1] }\nunion U {\n  FOO_1: R\n  foo1: R\n}\n",
            "`foo1` is the default JSON name of two fields of message `U`: arm `FOO_1` of union \
             `U`, and arm `foo1` of union `U`. protoc rejects that, so rename one of the two so \
             their JSON names differ.",
        ),
        (
            "package p\nstruct FooEntry { z: integer [0..1] }\nstruct S {\n  e: FooEntry\n  foo: [integer: integer [0..1]; 0..2]\n  tail: FooEntry\n}\n",
            "`FooEntry` is claimed twice in message `S`: once by the entry message protoc \
             synthesizes for the map field `foo` of struct `S`, and again by the type that field \
             `e` of struct `S` names. protoc resolves the name to the entry message, so rename \
             the type or the map field so their names differ.",
        ),
        (
            "package p\nstruct Field2Entry { z: integer [0..1] }\ninterface I {\n  query q(): (a: Field2Entry, b: [integer: integer [0..1]; 0..2]) @[..50ms]\n}\n",
            "`Field2Entry` is claimed twice in message `IQReply`: once by the entry message \
             protoc synthesizes for the map field `b` of the tuple, and again by the type that \
             field `a` of the tuple names. protoc resolves the name to the entry message, so \
             rename the type or the map field so their names differ.",
        ),
        (
            "package p\nstruct R { z: integer [0..1] }\ninterface I {\n  signal x_1: R\n  signal x1: R\n}\n",
            "`I_ORDINAL_X_1` and `I_ORDINAL_X1` are one value name to protoc in enum \
             `IOrdinal`: interaction `x_1` of `I`, and interaction `x1` of `I`. protoc ignores \
             case, underscores and the enum name at the front when it compares them, so rename \
             one so their names differ.",
        ),
        (
            "package p\nenum E { Unspecified_ = 1 }\n",
            "`E_UNSPECIFIED` and `E_UNSPECIFIED_` are one value name to protoc in enum `E`: \
             the `E_UNSPECIFIED = 0` member synthesized for enum `E` (proto3 requires a \
             zero-valued first member), and value `Unspecified_` of enum `E`. protoc ignores \
             case, underscores and the enum name at the front when it compares them, so rename \
             one so their names differ.",
        ),
    ];
    for (source, expected) in rows {
        let message = ridl_backend_proto::generate(&package(source))
            .err()
            .map(|err| err.message);
        assert_eq!(message.as_deref(), Some(expected), "{source}");
    }
}

#[test]
fn a_package_with_no_collision_gets_both_the_schema_and_the_codec() {
    let package = package(
        "package p\nenum E { A = 0 }\nstruct R {\n  a: integer [0..1]?\n  has_b: integer [0..1]\n  pair: (x: E, y: integer [0..1])\n}\nunion U { first: R }\ninterface S {\n  signal reading: R\n}\n",
    );
    ridl_backend_proto::generate(&package).expect("the schema is generated");
    let generated = rust_build(&package, &[WireEncoding::Proto3]).expect("the codec is generated");
    assert!(generated.rust_source.contains("Proto3"));
}

/// The codec's other refusals come first, the bound of a type included, so a
/// package refused for one of them keeps its message.
#[test]
fn a_codec_refusal_is_reported_before_a_name_collision() {
    let package = package(
        "package p\ntype Big : string [0..18446744073709551615]\nstruct S { s: Big }\nenum E { UNSPECIFIED = 1 }\n",
    );
    let message = match rust_build(&package, &[WireEncoding::Proto3]) {
        Ok(_) => panic!("the package is refused"),
        Err(err) => err.message,
    };
    assert!(
        message.starts_with("`p.Big` has no proto3 codec: "),
        "{message}"
    );
}

/// Under `flatbuffers` this source is refused for a FlatBuffers cause, so the
/// row is apart from the ones above.
#[test]
fn a_collision_with_a_tuple_nested_in_a_tuple_is_refused() {
    let package = package(
        "package p\nstruct ABCField1 { z: integer [0..1] }\nstruct A { bC: (x: (y: integer [0..1]), w: integer [0..1]) }\n",
    );
    let schema = ridl_backend_proto::generate(&package)
        .expect_err("the schema is refused")
        .message;
    match rust_build(&package, &[WireEncoding::Proto3]) {
        Ok(_) => panic!("the codec is generated"),
        Err(err) => assert_eq!(err.message, schema),
    }
    rust_build(&package, &[]).expect("a build without a codec is generated");
}

/// Two interactions that `protoc` reads as one enum value name also collide as
/// the generated Rust names of their descriptors, which a build with a codec
/// writes. The Rust backend reports that collision, not the `protoc` one.
#[test]
fn two_interactions_with_one_enum_value_name_are_refused_by_both_backends() {
    let package = package(
        "package p\nstruct R { z: integer [0..1] }\ninterface I {\n  signal x_1: R\n  signal x1: R\n}\n",
    );
    assert!(
        ridl_backend_proto::generate(&package).is_err(),
        "--emit proto writes a schema"
    );
    let Err(refused) = rust_build(&package, &[WireEncoding::Proto3]) else {
        panic!("the proto3 codec is built");
    };
    assert!(
        refused
            .message
            .starts_with("the generated Rust name `IX1` is claimed twice"),
        "{}",
        refused.message
    );
}

//! The name collisions come from `ridl-ir`, and the emitter has refusals of
//! its own. A package with both reports the one the emitter's walk reaches
//! first.

fn refusal(source: &str) -> String {
    let output = ridlc::compile("order.ridl", &format!("package p\n{source}"));
    ridl_backend_proto::generate(&output.package)
        .expect_err("the package is refused")
        .message
}

const COLLISION: &str = "struct A { x: integer [0..1] }\nunion U { value: A }\n";
const OPTIONAL_ARRAY: &str = "struct Z { x: [integer [0..1]; 0..2]? }\n";

#[test]
fn the_first_refusal_of_the_walk_is_reported() {
    let array_first = refusal(&format!("{OPTIONAL_ARRAY}{COLLISION}"));
    assert!(
        array_first.starts_with("Z.x is an optional array"),
        "{array_first}"
    );
    let collision_first = refusal(&format!("{COLLISION}{OPTIONAL_ARRAY}"));
    assert!(
        collision_first.starts_with("`value` is claimed twice in message `U`"),
        "{collision_first}"
    );
}

#[test]
fn the_accessor_refusal_follows_the_fields_of_its_struct() {
    let message = refusal(
        "struct S {\n  a: integer [0..1]?\n  has_a: integer [0..1]\n  z: [integer [0..1]; 0..2]?\n}\n",
    );
    assert!(message.starts_with("S.z is an optional array"), "{message}");
}

/// `S.aB` and `SA.b` both induce `SABParams`, from parameter lists that
/// differ. The Rust backend refuses this pair with its own message, so only
/// the schema shows the proto3 one.
#[test]
fn two_interaction_tuples_with_one_name_are_refused() {
    let message = refusal(
        "type N : integer [0..1]\ninterface S {\n  command aB(a: N, b: N)\n}\ninterface SA {\n  command b(c: N, d: N)\n}\n",
    );
    assert!(
        message.starts_with("`SABParams` is claimed twice in package `p`"),
        "{message}"
    );
}

/// Names that a later declaration or a later member claims a second time.
#[test]
fn a_second_claim_is_refused_at_each_kind_of_declaration() {
    const R: &str = "struct R { z: integer [0..1] }\n";
    for (source, name) in [
        (
            "enum E { A = 0 }\nstruct E_A { z: integer [0..1] }\n",
            "E_A",
        ),
        ("enum E { A = 0 }\nenum E_A { B = 0 }\n", "E_A"),
        (
            &*format!("{R}enum E {{ A = 0 }}\nunion E_A {{ first: R }}\n"),
            "E_A",
        ),
        (
            &*format!(
                "{R}enum Cabin_Ordinal {{ UNSPECIFIED = 0 }}\ninterface Cabin {{\n  signal reading: R\n}}\n"
            ),
            "CABIN_ORDINAL_UNSPECIFIED",
        ),
        (
            &*format!("{R}interface S {{\n  signal unspecified: R\n}}\n"),
            "S_ORDINAL_UNSPECIFIED",
        ),
    ] {
        let message = refusal(source);
        assert!(
            message.starts_with(&format!("`{name}` is claimed twice in package `p`")),
            "{source}: {message}"
        );
    }
}

const N: &str = "type N : integer [0..1]\n";
/// A struct the emitter refuses when its walk reaches it, written last.
const LATER_FAULT: &str = "struct Z { x: [N; 0..2]? }\n";

fn assert_starts_with(source: &str, start: &str) {
    let message = refusal(source);
    assert!(message.starts_with(start), "{source}: {message}");
}

/// `A.bC` and `AB.c` both induce the message `ABC`.
fn two_tuples(first: &str, second: &str) -> String {
    format!("{N}type M : integer [0..2]\nstruct A {{ bC: {first} }}\nstruct AB {{ c: {second} }}\n")
}

const TWO_SHAPES: &str = "the generated message name ABC is claimed by two different tuple types";

#[test]
fn two_tuple_types_under_one_message_name_are_refused() {
    for (first, second) in [
        ("(x: N)", "(y: N)"),
        ("(x: N)", "(x: M)"),
        ("(x: N)", "(x: N?)"),
        ("(x: N)", "(x: N, y: N)"),
        ("(x: [N; 0..2])", "(x: [N; 0..3])"),
        ("(x: [N; 0..2])", "(x: [M; 0..2])"),
        ("(x: [N: N; 0..2])", "(x: [M: N; 0..2])"),
        ("(x: [N: N; 0..2])", "(x: [N: M; 0..2])"),
        ("(x: (y: N))", "(x: (y: N?))"),
    ] {
        assert_starts_with(&two_tuples(first, second), TWO_SHAPES);
    }
}

#[test]
fn one_tuple_type_under_one_message_name_is_one_message() {
    for tuple in [
        "(x: N)",
        "(x: [N; 0..2])",
        "(x: [N: M; 0..2])",
        "(x: (y: N))",
        "(x: [(y: N); 0..2])",
    ] {
        let output = ridlc::compile(
            "order.ridl",
            &format!("package p\n{}", two_tuples(tuple, tuple)),
        );
        let schema = ridl_backend_proto::generate(&output.package)
            .unwrap_or_else(|err| panic!("{tuple}: {}", err.message))
            .proto_source;
        assert_eq!(schema.matches("\nmessage ABC {").count(), 1, "{schema}");
    }
}

/// The two-tuple refusal is met at the second path, before a tuple written
/// after it.
#[test]
fn the_tuple_refusal_is_reported_at_the_second_path() {
    let source = format!(
        "{}struct Y {{ t: (a: [N; 0..2]?) }}\n",
        two_tuples("(x: N)", "(y: N)")
    );
    assert_starts_with(&source, TWO_SHAPES);
}

/// A tombstone holds a slot of its struct, so the member after it is at the
/// position the emitter reaches it at.
#[test]
fn a_collision_after_a_tombstone_is_met_at_its_member() {
    for (fields, start) in [
        (
            "fooBar: N\n  foo_bar: N",
            "`foo_bar` is claimed twice in message `S`",
        ),
        ("class: N\n  class_: N", "protoc's C++ accessor `class_()`"),
        ("a: N?\n  has_a: N", "protoc's C++ accessor `has_a()`"),
    ] {
        assert_starts_with(
            &format!(
                "{N}struct S {{\n  reserved old\n  reserved older\n  {fields}\n}}\n{LATER_FAULT}"
            ),
            start,
        );
    }
}

/// The getter refusals follow every field of their struct.
#[test]
fn the_getter_refusal_follows_the_fields_of_its_struct() {
    assert_starts_with(
        &format!("{N}struct S {{\n  class: N\n  class_: N\n  z: [N; 0..2]?\n}}\n"),
        "S.z is an optional array",
    );
}

/// A declared zero is written first, so it is claimed first.
#[test]
fn a_declared_zero_is_claimed_before_the_other_values() {
    let structs = format!("{N}struct E_Y {{ z: N }}\nstruct E_Z {{ z: N }}\n");
    assert_starts_with(
        &format!("{structs}enum E {{\n  Y = 1\n  Z = 0\n}}\n"),
        "`E_Z` is claimed twice",
    );
}

/// A value written after the declared zero keeps the position it is declared
/// at.
#[test]
fn a_collision_at_a_value_declared_before_the_zero_is_met_there() {
    assert_starts_with(
        &format!("{N}struct E_B {{ z: N }}\nenum E {{\n  B = 1\n  Z = 0\n}}\n{LATER_FAULT}"),
        "`E_B` is claimed twice",
    );
}

/// The interaction tuples are written before the root boxes.
#[test]
fn an_interaction_tuple_collision_precedes_a_root_box_collision() {
    assert_starts_with(
        &format!(
            "{N}enum E {{ A = 0 }}\nstruct EBox {{ z: N }}\ninterface S {{\n  command aB(a: N, b: N)\n}}\ninterface SA {{\n  command b(c: N, d: N)\n}}\n"
        ),
        "`SABParams` is claimed twice",
    );
}

/// A tombstone holds a slot of its interface. The ordinal proto reserves,
/// which no source this short declares, is put into the IR by hand.
#[test]
fn a_collision_after_an_interaction_tombstone_is_met_at_its_slot() {
    let source = format!(
        "package p\n{N}interface S {{\n  reserved old\n  signal unspecified: N\n  signal later: N\n}}\n"
    );
    let mut package = ridlc::compile("order.ridl", &source).package;
    let later = package.interfaces[0]
        .interactions
        .last_mut()
        .expect("an interaction");
    assert_eq!(later.name, "later");
    later.ordinal = 19_000;
    let message = ridl_backend_proto::generate(&package)
        .expect_err("the package is refused")
        .message;
    assert!(
        message.starts_with("`S_ORDINAL_UNSPECIFIED` is claimed twice"),
        "{message}"
    );
}

/// A value written after the declared zero keeps its own position, so the
/// emitter refuses its number, which it converts first, rather than meet the
/// collision early. The number, which TYPL-225 rejects in source, is put into
/// the IR by hand.
#[test]
fn a_value_is_converted_before_its_name_is_claimed() {
    let source = format!("package p\n{N}struct E_B {{ z: N }}\nenum E {{\n  B = 1\n  Z = 0\n}}\n");
    let mut package = ridlc::compile("order.ridl", &source).package;
    let value = package
        .decls
        .iter_mut()
        .find_map(|decl| match decl.kind.as_mut() {
            Some(ridl_ir::v2::decl::Kind::EnumDef(def)) => {
                def.values.iter_mut().find(|v| v.name == "B")
            }
            _ => None,
        })
        .expect("the value");
    value.value = 3_000_000_000;
    let message = ridl_backend_proto::generate(&package)
        .expect_err("the package is refused")
        .message;
    assert!(
        message.starts_with("E.B takes value 3000000000"),
        "{message}"
    );
}

/// A reserved name is refused at its own entry, before the number of a later
/// entry is converted.
#[test]
fn a_reserved_name_collision_is_met_at_its_entry() {
    assert_starts_with(
        "enum E {\n  A = 0\n  reserved A\n  reserved 3000000000\n}\n",
        "`E_A` is both a live value and a reserved name",
    );
}

/// The name check claims a tuple message by the name the emitter writes it
/// under, at each kind of position a tuple can take.
#[test]
fn a_tuple_message_is_named_for_its_position() {
    let source = format!(
        "package p\n{N}struct A {{\n  items: [(x: N); 0..2]\n  byKey: [N: (y: N); 0..2]\n  pair: (a: N, b: (c: N))\n}}\n"
    );
    let output = ridlc::compile("order.ridl", &source);
    let schema = ridl_backend_proto::generate(&output.package)
        .expect("the package is generated")
        .proto_source;
    let messages: Vec<&str> = schema
        .lines()
        .filter_map(|line| line.strip_prefix("message ")?.strip_suffix(" {"))
        .collect();
    assert_eq!(
        messages,
        [
            "A",
            "NBox",
            "AItemsElement",
            "AByKeyValue",
            "APair",
            "APairField2"
        ]
    );
}

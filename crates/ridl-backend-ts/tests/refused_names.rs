//! The names whose generated TypeScript fails `deno check` in every package,
//! which the TypeScript emit refuses. Each list below was found by building one
//! package per name with `flatc` and `deno check`; the lists here are written
//! out again, not read from the emitter.

use ridl_backend_ts::{GenerateError, generate, generate_codec_with};
use ridl_ir::codegen;
use ridl_ir::v2;

/// Words that TypeScript refuses where a type is declared.
const DECLARED: [&str; 41] = [
    "any",
    "await",
    "bigint",
    "break",
    "catch",
    "class",
    "continue",
    "debugger",
    "default",
    "delete",
    "do",
    "export",
    "extends",
    "finally",
    "implements",
    "in",
    "instanceof",
    "never",
    "new",
    "null",
    "number",
    "object",
    "private",
    "protected",
    "public",
    "return",
    "static",
    "super",
    "switch",
    "symbol",
    "this",
    "throw",
    "try",
    "typeof",
    "undefined",
    "unknown",
    "var",
    "void",
    "while",
    "with",
    "yield",
];

/// Words that TypeScript refuses only where the bare name is written as a
/// type.
const REFERRED: [&str; 4] = ["infer", "keyof", "readonly", "unique"];

/// Words that TypeScript refuses as the name of a constant.
const CONSTANTS: [&str; 35] = [
    "arguments",
    "await",
    "break",
    "catch",
    "class",
    "continue",
    "debugger",
    "default",
    "delete",
    "do",
    "eval",
    "export",
    "extends",
    "finally",
    "implements",
    "in",
    "instanceof",
    "new",
    "null",
    "private",
    "protected",
    "public",
    "return",
    "static",
    "super",
    "switch",
    "this",
    "throw",
    "try",
    "typeof",
    "var",
    "void",
    "while",
    "with",
    "yield",
];

/// Names that the code of `flatc` for a struct cannot take.
const FLATC_STRUCTS: [&str; 4] = ["bb", "builder", "flatbuffers", "obj"];
/// The same for a union, which also has a box table.
const FLATC_UNIONS: [&str; 7] = [
    "bb",
    "builder",
    "flatbuffers",
    "obj",
    "value",
    "valueOffset",
    "valueType",
];
/// The same for an enum, which has a box table.
const FLATC_ENUMS: [&str; 4] = ["builder", "flatbuffers", "offset", "value"];
/// The enum names of them that fail only when the enum declares the value 0.
const FLATC_ZERO_ENUMS: [&str; 3] = ["builder", "offset", "value"];
/// The members that the code of `flatc` for a table cannot take.
const FLATC_FIELDS: [&str; 8] = [
    "await",
    "bb",
    "builder",
    "constructor",
    "eval",
    "pack",
    "unpack",
    "unpackTo",
];

/// The package `t.p` that `body` declares.
fn package(body: &str) -> v2::Package {
    let source = format!("package t.p\n{body}\n");
    let output = ridlc::compile("a.ridl", &source);
    assert!(
        output
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.severity != ridl_core::diag::Severity::Error),
        "{source}\nmust compile with no error, got: {:?}",
        output.diagnostics,
    );
    output.package
}

/// The refusal of `<base>.ts`, or `None` when the module is generated.
fn domain_refusal(package: &v2::Package) -> Option<String> {
    match generate(package) {
        Ok(_) => None,
        Err(GenerateError::Unrepresentable(message)) => Some(message),
    }
}

/// The refusal of `<base>.codec.ts`, or `None` when the codec is generated or
/// the package gets none.
fn codec_refusal(package: &v2::Package) -> Option<String> {
    let model = codegen::lower(package, &[]);
    match generate_codec_with(&model, package, &[], "base") {
        Ok(_) => None,
        Err(GenerateError::Unrepresentable(message)) => Some(message),
    }
}

/// An unrelated payload, so that the package gets a codec module that imports
/// `flatc`'s.
const PAYLOAD: &str = "struct Zz { a : boolean }\n";

fn declaration(kind: &str, name: &str) -> String {
    match kind {
        "struct" => format!("struct {name} {{ a : boolean }}"),
        "union" => format!(
            "struct Hard {{ a : boolean }}\nstruct Hard2 {{ a : boolean }}\n\
             union {name} {{ x : Hard  y : Hard2 }}"
        ),
        "type" => format!("type {name} : integer [0..5]"),
        "enum" => format!("enum {name} {{\n  A = 0\n  B = 1\n}}"),
        "enumset" => format!("enumset {name} {{\n  A = 0\n  B = 1\n}}"),
        "const" => format!("const {name} : integer = 6"),
        "interface" => format!("interface {name} {{\n  event q : Zz @[1s..2s]\n}}"),
        other => panic!("no declaration of kind {other}"),
    }
}

/// The word of the kind in a message, for the kind of `declaration`.
fn noun(kind: &str) -> &str {
    match kind {
        "type" => "scalar",
        "const" => "constant",
        other => other,
    }
}

fn domain_message(kind: &str, name: &str) -> String {
    format!(
        "the TypeScript emit refuses {} `{name}` of package `t.p`: `t.p.ts` does not \
         type-check with this name",
        noun(kind)
    )
}

fn flatc_message(kind: &str, name: &str) -> String {
    format!(
        "the TypeScript codec refuses {kind} `{name}` of package `t.p`: the code that \
         `flatc --ts` writes for it does not type-check with this name"
    )
}

/// Every case of `cases` whose refusal is not the expected one.
fn assert_refusals(cases: Vec<(String, Option<String>, Option<String>)>) {
    let wrong: Vec<String> = cases
        .into_iter()
        .filter(|(_, expected, actual)| expected != actual)
        .map(|(case, expected, actual)| format!("{case}: expected {expected:?}, got {actual:?}"))
        .collect();
    assert!(
        wrong.is_empty(),
        "{} wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

#[test]
fn a_declaration_named_as_a_typescript_word_is_refused() {
    let mut cases = Vec::new();
    let mut case = |kind: &str, name: &str| {
        let body = declaration(kind, name);
        let actual = domain_refusal(&package(&body));
        cases.push((body, Some(domain_message(kind, name)), actual));
    };
    for name in DECLARED {
        for kind in ["struct", "union", "type", "enum", "enumset"] {
            case(kind, name);
        }
    }
    for name in REFERRED {
        for kind in ["struct", "union", "type", "enum", "enumset"] {
            case(kind, name);
        }
    }
    for name in CONSTANTS {
        case("const", name);
    }
    assert_refusals(cases);
}

#[test]
fn an_internal_declaration_is_refused_too() {
    let cases = [
        ("struct", "new"),
        ("type", "number"),
        ("enum", "keyof"),
        ("enumset", "readonly"),
        ("const", "eval"),
    ]
    .into_iter()
    .map(|(kind, name)| {
        let body = format!("internal {}", declaration(kind, name));
        let actual = domain_refusal(&package(&body));
        (body, Some(domain_message(kind, name)), actual)
    })
    .collect();
    assert_refusals(cases);
}

#[test]
fn a_word_of_a_type_position_is_accepted_where_the_module_writes_no_such_type() {
    let mut cases = Vec::new();
    for name in REFERRED {
        for body in [
            format!("type Req : bytes [8]\nstruct {name} {{ a : Req }}"),
            format!(
                "type Req : bytes [8]\nstruct Hard {{ a : Req }}\n\
                 union {name} {{ x : Hard  y : Req }}"
            ),
            format!("internal type {name} : bytes [8]"),
        ] {
            let actual = domain_refusal(&package(&body));
            cases.push((body, None, actual));
        }
        // A public scalar has a constructor, which returns the type.
        let body = format!("type {name} : bytes [8]");
        let actual = domain_refusal(&package(&body));
        cases.push((body, Some(domain_message("type", name)), actual));
    }
    assert_refusals(cases);
}

#[test]
fn a_name_that_flatc_cannot_take_is_refused_by_the_codec_only() {
    let mut cases = Vec::new();
    for (kind, names) in [
        ("struct", FLATC_STRUCTS.as_slice()),
        ("union", FLATC_UNIONS.as_slice()),
        ("enum", FLATC_ENUMS.as_slice()),
    ] {
        for name in names {
            let body = format!("{PAYLOAD}{}", declaration(kind, name));
            let package = package(&body);
            cases.push((body.clone(), None, domain_refusal(&package)));
            cases.push((
                body,
                Some(flatc_message(kind, name)),
                codec_refusal(&package),
            ));
        }
    }
    assert_refusals(cases);
}

#[test]
fn a_field_that_flatc_cannot_take_is_refused_by_the_codec_only() {
    // `flatc` writes the field in lower camel case, so these spellings meet
    // the same member.
    let spellings = FLATC_FIELDS.iter().map(|member| (*member, *member)).chain([
        ("Pack", "pack"),
        ("unpack_to", "unpackTo"),
        ("Builder", "builder"),
    ]);
    let mut cases = Vec::new();
    for (field, member) in spellings {
        for body in [
            format!("struct S {{ {field} : boolean }}"),
            format!("internal struct S {{ {field} : string [0..8] }}\n{PAYLOAD}"),
        ] {
            let package = package(&body);
            cases.push((body.clone(), None, domain_refusal(&package)));
            let message = format!(
                "the TypeScript codec refuses field `{field}` of struct `S` of package `t.p`: \
                 the code that `flatc --ts` writes for its member `{member}` does not type-check"
            );
            cases.push((body, Some(message), codec_refusal(&package)));
        }
    }
    assert_refusals(cases);
}

#[test]
fn an_interface_named_as_a_typescript_word_is_refused_by_the_codec_only() {
    let mut cases = Vec::new();
    for name in CONSTANTS.into_iter().chain(["globalThis"]) {
        for interface in [
            declaration("interface", name),
            format!("internal {}", declaration("interface", name)),
            format!("interface {name} {{\n}}"),
        ] {
            let body = format!("{PAYLOAD}{interface}");
            let package = package(&body);
            cases.push((body.clone(), None, domain_refusal(&package)));
            let message = format!(
                "the TypeScript codec refuses interface `{name}` of package `t.p`: the codec \
                 module cannot declare a constant of this name"
            );
            cases.push((body, Some(message), codec_refusal(&package)));
        }
    }
    assert_refusals(cases);
}

/// Sources close to the refused ones, whose TypeScript type-checks.
#[test]
fn a_close_neighbour_of_a_refused_name_is_accepted() {
    let mut bodies = Vec::new();
    // The same words in another case.
    for name in ["New", "Number", "Keyof", "Arguments", "Eval", "Await"] {
        for kind in ["struct", "union", "type", "enum", "enumset", "const"] {
            bodies.push(format!("{PAYLOAD}{}", declaration(kind, name)));
        }
    }
    for name in ["Builder", "Bb", "Obj", "Value", "Offset", "Flatbuffers"] {
        for kind in ["struct", "union", "enum"] {
            bodies.push(format!("{PAYLOAD}{}", declaration(kind, name)));
        }
    }
    // A word that one kind of declaration refuses and another takes.
    for name in ["globalThis", "eval"] {
        bodies.push(format!("{PAYLOAD}{}", declaration("enum", name)));
    }
    bodies.push(format!("{PAYLOAD}{}", declaration("const", "globalThis")));
    for name in ["arguments", "offset", "value"] {
        bodies.push(format!("{PAYLOAD}{}", declaration("struct", name)));
    }
    for name in ["bb", "obj"] {
        bodies.push(format!("{PAYLOAD}{}", declaration("enum", name)));
    }
    for name in ["builder", "offset", "value", "bb", "flatbuffers_"] {
        bodies.push(format!("{PAYLOAD}{}", declaration("type", name)));
    }
    // A keyword as a member that the codec follows or that is no table field.
    for name in FLATC_FIELDS.into_iter().chain(["new", "class"]) {
        bodies.push(format!(
            "{PAYLOAD}enum E {{\n  {name} = 0\n}}\nunion U {{ {name} : Zz  other : E }}\n\
             struct Holder {{ pairing : (first: boolean, {name}: boolean)  e : E }}\n\
             interface I {{\n  event q : Zz @[1s..2s]\n  command c({name}: E, other: E) @[..1s]\n}}"
        ));
    }
    bodies.push(format!(
        "{PAYLOAD}struct S {{ new : boolean  class : boolean  value : boolean  obj : boolean }}"
    ));
    let cases = bodies
        .into_iter()
        .flat_map(|body| {
            let package = package(&body);
            [
                (body.clone(), None, domain_refusal(&package)),
                (body, None, codec_refusal(&package)),
            ]
        })
        .collect();
    assert_refusals(cases);
}

/// Without a value 0, `flatc` writes `null` as the default of the box of the
/// enum, and the box does not read a member from the enum.
#[test]
fn an_enum_name_that_needs_a_zero_value_is_accepted_without_one() {
    let mut cases = Vec::new();
    for name in FLATC_ZERO_ENUMS {
        for body in [
            format!("enum {name} {{\n  A = 1\n  B = 2\n}}"),
            format!("enum {name} {{\n  A = 5\n}}"),
            format!("enum {name} {{\n  A = -1\n  B = 2\n}}"),
            format!("internal enum {name} {{\n  A = 1\n}}"),
            format!("open enum {name} {{\n  A = 1\n}}"),
            format!("open enum {name} {{\n}}"),
            format!("enum {name} {{\n  A = 1\n}}\nstruct S {{ e : {name} }}"),
        ] {
            let body = format!("{PAYLOAD}{body}");
            let package = package(&body);
            cases.push((body, None, codec_refusal(&package)));
        }
        // The value 0 in any position, strict or open.
        for body in [
            format!("enum {name} {{\n  A = 1\n  B = 0\n}}"),
            format!("open enum {name} {{\n  A = -1\n  B = 0\n}}"),
            format!("internal enum {name} {{\n  A = 0\n}}"),
        ] {
            let body = format!("{PAYLOAD}{body}");
            let package = package(&body);
            cases.push((
                body,
                Some(flatc_message("enum", name)),
                codec_refusal(&package),
            ));
        }
    }
    // `flatbuffers` fails with any values.
    for body in [
        "enum flatbuffers {\n  A = 1\n}",
        "open enum flatbuffers {\n}",
    ] {
        let body = format!("{PAYLOAD}{body}");
        let package = package(&body);
        cases.push((
            body,
            Some(flatc_message("enum", "flatbuffers")),
            codec_refusal(&package),
        ));
    }
    assert_refusals(cases);
}

/// `initarguments` reads a member of the function's `arguments`, which fails
/// for some member names only, so the name is not refused.
#[test]
fn an_enum_named_arguments_is_accepted() {
    let cases = [
        "enum arguments {\n  length = 0\n}",
        "enum arguments {\n  A = 0\n}",
        "open enum arguments {\n}",
        "internal enum arguments {\n  length = 1\n  A = 2\n}",
    ]
    .into_iter()
    .flat_map(|body| {
        let body = format!("{PAYLOAD}{body}");
        let package = package(&body);
        [
            (body.clone(), None, domain_refusal(&package)),
            (body, None, codec_refusal(&package)),
        ]
    })
    .collect();
    assert_refusals(cases);
}

/// `flatc` keeps a `_` at the end of a field name, and drops one that precedes
/// a letter or a digit, so only the member it writes counts.
#[test]
fn a_field_whose_flatc_member_is_not_a_refused_one_is_accepted() {
    let cases = [
        "eval_",
        "await_",
        "bb_",
        "builder_",
        "constructor_",
        "pack_",
        "pack__",
        "unpack_",
        "unpack_to_",
        "unpack__to",
        "bb_1",
    ]
    .into_iter()
    .flat_map(|field| {
        [
            format!("{PAYLOAD}internal struct S {{ {field} : boolean }}"),
            format!("{PAYLOAD}struct S {{ {field} : boolean }}"),
        ]
    })
    .map(|body| {
        let package = package(&body);
        let actual = codec_refusal(&package);
        (body, None, actual)
    })
    .collect();
    assert_refusals(cases);
}

/// The scalar has no constructor, and its `init` function writes the name.
#[test]
fn an_internal_scalar_with_an_init_function_is_refused() {
    let body = "internal type infer : integer [0..5]";
    assert_eq!(
        domain_refusal(&package(body)),
        Some(domain_message("type", "infer"))
    );
}

/// A constant of a bytes type is not emitted, so its name is not written.
#[test]
fn a_constant_that_is_not_emitted_takes_a_refused_name() {
    let body = "type By : bytes [8]\nconst new : By = \"12345678\"";
    assert_eq!(domain_refusal(&package(body)), None, "{body}");
}

/// With no payload type there is no codec module to declare the constant.
#[test]
fn an_interface_without_a_codec_module_takes_a_refused_name() {
    let body = "interface eval {\n}";
    assert_eq!(codec_refusal(&package(body)), None, "{body}");
}

/// The class of a table named with one of these words does not parse, whether
/// or not `<base>.ts` writes the name as a type.
#[test]
fn a_table_that_flatc_cannot_name_is_refused_without_an_init_function() {
    let mut cases = Vec::new();
    for name in REFERRED {
        for body in [
            format!("struct {name} {{ a : Req }}"),
            format!("internal struct {name} {{ a : Req }}"),
            format!("struct Hard {{ a : Req }}\nunion {name} {{ x : Hard  y : Req }}"),
        ] {
            let kind = if body.contains("union ") {
                "union"
            } else {
                "struct"
            };
            let body = format!("type Req : bytes [8]\n{body}");
            let package = package(&body);
            cases.push((body.clone(), None, domain_refusal(&package)));
            cases.push((
                body,
                Some(flatc_message(kind, name)),
                codec_refusal(&package),
            ));
        }
    }
    assert_refusals(cases);
}

/// The codec refusal of `what` of package `t.p`.
fn refuses(what: &str, why: &str) -> String {
    format!("the TypeScript codec refuses {what} of package `t.p`: {why}")
}

/// Each body gets the codec refusal of its message, and no refusal of
/// `<base>.ts`.
fn assert_codec_refuses(cases: &[(&str, String)]) {
    assert_refusals(
        cases
            .iter()
            .flat_map(|(body, message)| {
                let package = package(body);
                [
                    (body.to_string(), None, domain_refusal(&package)),
                    (
                        body.to_string(),
                        Some(message.clone()),
                        codec_refusal(&package),
                    ),
                ]
            })
            .collect(),
    );
}

/// Neither module refuses any of `bodies`.
fn assert_accepted(bodies: &[&str]) {
    assert_refusals(
        bodies
            .iter()
            .flat_map(|body| {
                let package = package(body);
                [
                    (body.to_string(), None, domain_refusal(&package)),
                    (body.to_string(), None, codec_refusal(&package)),
                ]
            })
            .collect(),
    );
}

/// `flatc --ts` writes one member for both names, so the class declares it
/// twice.
#[test]
fn two_fields_with_one_flatc_member_are_refused() {
    let pair = |a: &str, b: &str, member: &str| {
        (
            format!("struct S {{ {a} : boolean  {b} : boolean }}"),
            refuses(
                &format!("fields `{a}` and `{b}` of struct `S`"),
                &format!("`flatc --ts` writes the member `{member}` for both"),
            ),
        )
    };
    let cases = [
        pair("a1", "a_1", "a1"),
        pair("class", "class__", "class_"),
        pair("leaf_", "leaf__", "leaf_"),
        pair("x_", "x__", "x_"),
        pair("new", "new_", "new_"),
    ];
    assert_codec_refuses(&cases.each_ref().map(|(b, m)| (b.as_str(), m.clone())));
    assert_accepted(&[
        "struct S { a1 : boolean  a2 : boolean }",
        "struct S { x : boolean  x_ : boolean }",
        "struct S { a_b : boolean  a__b : boolean }",
        "struct S { a1 : boolean }\nstruct R { a_1 : boolean }",
    ]);
}

#[test]
fn a_field_named_as_the_typed_array_method_of_a_vector_is_refused() {
    let message = |field: &str, member: &str, vector: &str| {
        refuses(
            &format!("field `{field}` of struct `S`"),
            &format!(
                "its `flatc` member `{member}` is also the name of the typed array method of \
                 vector field `{vector}`"
            ),
        )
    };
    let of = |element: &str| {
        (
            format!(
                "type U : integer [0..200]\ntype F : float [0.0..1.0]\n\
                 enum E {{\n  A = 0\n}}\nenumset Es {{\n  A = 0\n}}\ntype By : bytes [0..4]\n\
                 struct S {{ a : {element}  aArray : boolean }}"
            ),
            message("aArray", "aArray", "a"),
        )
    };
    let mut cases: Vec<(String, String)> = [
        "[boolean; 0..4]",
        "[U; 0..4]",
        "[F; 0..4]",
        "[E; 0..4]",
        "[Es; 0..4]",
        "By",
    ]
    .into_iter()
    .map(of)
    .collect();
    cases.push((
        "struct S { a_ : [boolean; 0..4]  a__array : boolean }".to_string(),
        message("a__array", "a_array", "a_"),
    ));
    assert_codec_refuses(
        &cases
            .iter()
            .map(|(b, m)| (b.as_str(), m.clone()))
            .collect::<Vec<_>>(),
    );
    assert_accepted(&[
        "type T : string [0..4]\nstruct S { a : [T; 0..4]  aArray : boolean }",
        "type T : integer [0..9000000000000]\nstruct S { a : [T; 0..4]  aArray : boolean }",
        "struct Q { x : boolean }\nstruct S { a : [Q; 0..4]  aArray : boolean }",
        "type T : string [0..4]\nstruct S { a : [T: boolean; 0..4]  aArray : boolean }",
        "struct S { a : boolean  aArray : boolean }",
        "struct S { a_ : [boolean; 0..4]  aArray : boolean }",
    ]);
}

#[test]
fn a_field_named_as_the_length_method_of_a_vector_is_refused() {
    let message = |field: &str, member: &str, vector: &str| {
        refuses(
            &format!("field `{field}` of struct `S`"),
            &format!(
                "its `flatc` member `{member}` is also the name of the length method of vector \
                 field `{vector}`"
            ),
        )
    };
    assert_codec_refuses(&[
        (
            "type T : string [0..4]\nstruct S { a : [T; 0..4]  aLength : boolean }",
            message("aLength", "aLength", "a"),
        ),
        (
            "type By : bytes [0..4]\nstruct S { a : By  a_length : boolean }",
            message("a_length", "aLength", "a"),
        ),
        (
            "type T : string [0..4]\nstruct S { a : [T: boolean; 0..4]  aLength : boolean }",
            message("aLength", "aLength", "a"),
        ),
        (
            "struct S { a1 : [boolean; 0..4]  a_1_length : boolean }",
            message("a_1_length", "a1Length", "a1"),
        ),
    ]);
    assert_accepted(&[
        "struct S { a : boolean  aLength : boolean }",
        "type T : string [0..4]\nstruct S { a : T  aLength : boolean }",
        "struct S { aLength : [boolean; 0..4]  a : boolean }",
    ]);
}

/// `create<S>` takes `aOffset` for the field `a` of an offset type. `flatc`
/// writes it only when no field after the first is a table.
#[test]
fn a_field_named_as_the_offset_parameter_of_another_is_refused() {
    let message = refuses(
        "field `aOffset` of struct `S`",
        "`flatc --ts` writes the parameter `aOffset` of `createS` for it and for field `a`",
    );
    let t = "type T : string [0..4]\nstruct Q { x : boolean }\n";
    let cases = [
        "struct S { a : T  aOffset : boolean }",
        "struct S { aOffset : boolean  a : T }",
        "struct S { a : Q  aOffset : boolean }",
        "struct S { a : T  aOffset : boolean  q : [Q; 0..3] }",
        "struct S { a : T  reserved 2  aOffset : boolean }",
        "enum E {\n  A = 0\n}\nstruct S { a : T  aOffset : E }",
    ]
    .map(|body| format!("{t}{body}"));
    assert_codec_refuses(&cases.each_ref().map(|b| (b.as_str(), message.clone())));
    let accepted = [
        "struct S { a : T  aOffset : boolean  q : Q }",
        "struct S { reserved 1  q : Q  a : T  aOffset : boolean }",
        "struct R { x : boolean }\nunion U { q : Q  r : R }\n\
         struct S { a : T  aOffset : boolean  u : U }",
        "struct S { a : T  aOffset : boolean  u : (x: boolean, y: boolean) }",
        "struct S { a : T  aOffset : T }",
        "struct S { a : boolean  aOffset : boolean }",
    ]
    .map(|body| format!("{t}{body}"));
    assert_accepted(&accepted.each_ref().map(String::as_str));
}

#[test]
fn a_field_that_hides_the_enum_of_a_default_is_refused() {
    let message = |field: &str, member: &str, table: &str, name: &str| {
        refuses(
            &format!("field `{field}` of struct `{table}`"),
            &format!(
                "the parameter `{member}` that `flatc --ts` writes for it hides enum `{name}`"
            ),
        )
    };
    assert_codec_refuses(&[
        (
            "enum e {\n  A = 0\n}\nstruct H { e : e }",
            message("e", "e", "H", "e"),
        ),
        (
            "enum e {\n  A = 0\n}\nstruct H { e : boolean  x : e }",
            message("e", "e", "H", "e"),
        ),
        (
            "enum e {\n  A = 0\n}\nstruct H { x : e  e : boolean }",
            message("e", "e", "H", "e"),
        ),
        (
            "enum myE {\n  A = 0\n}\nstruct H { my_e : boolean  x : myE }",
            message("my_e", "myE", "H", "myE"),
        ),
        (
            "enum e {\n  length = 0\n}\nstruct H { x : e  e : [boolean; 0..3] }",
            message("e", "e", "H", "e"),
        ),
        // The exception needs an array parameter and the member `length`.
        (
            "enum e {\n  length = 0\n}\ntype S : string [0..3]\nstruct H { e : S  x : e }",
            message("e", "e", "H", "e"),
        ),
        (
            "enum e {\n  A = 0\n}\nstruct H { e : [boolean; 0..3]  x : e }",
            message("e", "e", "H", "e"),
        ),
    ]);
    assert_accepted(&[
        "enum e {\n  A = 0\n}\nstruct H { e : boolean }",
        "enum e {\n  A = 1\n}\nstruct H { e : e }",
        "enum e {\n  A = 0\n}\nstruct H { e : e? }",
        "enum e {\n  A = 0\n}\nstruct H { e : [e; 0..3] }",
        // An earlier array parameter has the member `length`.
        "enum e {\n  length = 0\n}\nstruct H { e : [boolean; 0..3]  x : e }",
    ]);
}

/// A parameter or a local of `flatc`'s table takes the name of its class.
#[test]
fn a_field_that_hides_the_class_of_its_struct_is_refused() {
    let message = |field: &str, local: &str, table: &str| {
        refuses(
            &format!("field `{field}` of struct `{table}`"),
            &format!(
                "the name `{local}` that `flatc --ts` writes for it hides the class of struct \
                 `{table}`"
            ),
        )
    };
    assert_codec_refuses(&[
        (
            "type T : string [0..4]\nstruct myS { my_s : T }",
            message("my_s", "myS", "myS"),
        ),
        (
            "struct myS { my_s : boolean }",
            message("my_s", "myS", "myS"),
        ),
        (
            "struct Q { x : boolean }\nstruct myS { a : boolean  my_s : Q }",
            message("my_s", "myS", "myS"),
        ),
        (
            "struct Q { x : boolean }\nstruct aOffset { a : Q }",
            message("a", "aOffset", "aOffset"),
        ),
    ]);
    assert_accepted(&[
        "struct Q { x : boolean }\nstruct myS { my_s : boolean  q : Q }",
        "struct S { S : boolean }",
    ]);
}

/// The schema parser of `flatc` refuses a field that has the name of a table it
/// has declared or referenced before the field.
#[test]
fn a_field_with_the_name_of_a_table_read_before_it_is_refused() {
    let message = |field: &str, owner: &str, table: &str| {
        refuses(
            &format!("field `{field}` of {owner}"),
            &format!("`flatc` refuses a field with the name of {table}"),
        )
    };
    let s = "struct `s`";
    assert_codec_refuses(&[
        ("struct s { s : boolean }", message("s", "struct `s`", s)),
        (
            "struct s { a : boolean }\nstruct H { s : boolean }",
            message("s", "struct `H`", s),
        ),
        (
            "struct H { x : s }\nstruct K { s : boolean }\nstruct s { a : boolean }",
            message("s", "struct `K`", s),
        ),
        (
            "struct H { x : s  s : boolean }\nstruct s { a : boolean }",
            message("s", "struct `H`", s),
        ),
        (
            "struct Q { x : boolean }\nunion U { q : Q  s : s }\nstruct H { s : boolean }\n\
             struct s { a : boolean }",
            message("s", "struct `H`", s),
        ),
        (
            "struct value { x : boolean }\nenum E {\n  A = 0\n}",
            message("value", "the box table of enum `E`", "struct `value`"),
        ),
        (
            "struct key { x : boolean }\nstruct H { m : [string [0..2]: boolean; 0..2] }",
            message(
                "key",
                "the entry table of the map in field `m` of struct `H`",
                "struct `key`",
            ),
        ),
        (
            "struct reserved_1 { a : boolean }\nstruct H { reserved 1  b : boolean }",
            message("reserved_1", "struct `H`", "struct `reserved_1`"),
        ),
        // The map is not the first field of its struct.
        (
            "struct key { x : boolean }\nstruct H { a : boolean  m : [string [0..2]: boolean; 0..2] }",
            message(
                "key",
                "the entry table of the map in field `m` of struct `H`",
                "struct `key`",
            ),
        ),
        (
            "struct value { x : boolean }\nstruct Q { a : boolean }\nstruct R { a : boolean }\n\
             union U { q : Q  r : R }",
            message("value", "union `U`", "struct `value`"),
        ),
        (
            "struct H { x : [s; 0..3] }\nstruct K { s : boolean }\nstruct s { a : boolean }",
            message("s", "struct `K`", "struct `s`"),
        ),
    ]);
    // The schema names the fields of a tuple by their position.
    let tuple = |field: &str, table: &str, name: &str| {
        refuses(
            &format!("field `{field}` of {table}"),
            &format!(
                "`flatc` names the field `{name}`, and refuses a field with the name of struct \
                 `{name}`"
            ),
        )
    };
    assert_codec_refuses(&[
        (
            "struct field_1 { x : boolean }\nstruct H { t : (a: boolean, b: boolean) }",
            tuple("a", "the table of the tuple at `H.t`", "field_1"),
        ),
        (
            "struct field_2 { x : boolean }\ninterface I {\n  \
             command c(a: field_2, b: field_2) @[..1s]\n}",
            tuple("b", "the table of the tuple of `I.c`", "field_2"),
        ),
    ]);
    assert_accepted(&[
        "struct H { s : boolean }\nstruct s { a : boolean }",
        "struct H { s : boolean  x : s }\nstruct s { a : boolean }",
        "struct H { s : s }\nstruct s { a : boolean }",
    ]);
}

#[test]
fn a_name_that_is_the_object_class_of_a_table_is_refused() {
    let message = |what: &str, name: &str, table: &str| {
        refuses(
            what,
            &format!(
                "its name `{name}` is also the object class that `flatc --ts` writes for {table}"
            ),
        )
    };
    assert_codec_refuses(&[
        (
            "struct X { a : boolean }\nstruct XT { b : boolean }",
            message("struct `XT`", "XT", "struct `X`"),
        ),
        (
            "struct X { a : boolean }\nenum XT {\n  A = 0\n}",
            message("enum `XT`", "XT", "struct `X`"),
        ),
        (
            "struct Q { a : boolean }\nstruct R { a : boolean }\nunion X { a : Q  r : R }\n\
             struct XT { b : boolean }",
            message("struct `XT`", "XT", "union `X`"),
        ),
        (
            "struct S { t : (a: boolean, b: boolean) }",
            message("the table of the tuple at `S.t`", "ST", "struct `S`"),
        ),
        (
            "struct S { fooT : (a: boolean, b: boolean) }\nstruct SFoo { b : boolean }",
            message(
                "the table of the tuple at `S.fooT`",
                "SFooT",
                "struct `SFoo`",
            ),
        ),
        (
            "struct S { u : (a: boolean, b: boolean) }\nstruct SUT { b : boolean }",
            message("struct `SUT`", "SUT", "the table of the tuple at `S.u`"),
        ),
    ]);
    assert_accepted(&[
        "struct X { a : boolean }\ntype XT : integer [0..5]",
        "struct X { a : boolean }\nenumset XT {\n  A = 0\n}",
        "enum X {\n  A = 0\n}\nstruct XT { b : boolean }",
        "struct S { u : (a: boolean, b: boolean) }",
        "struct Object { a : boolean }\nstruct ObjectT { b : boolean }",
        "struct Object { a : boolean }\nstruct Object_T { b : boolean }",
    ]);
}

#[test]
fn two_types_that_flatc_writes_to_one_file_are_refused() {
    let message = |a: &str, b: &str, file: &str| {
        refuses(
            &format!("{a} and {b}"),
            &format!("`flatc --ts` writes both to the file `{file}.ts`"),
        )
    };
    assert_codec_refuses(&[
        (
            "struct AB { a : boolean }\nstruct Ab { a : boolean }",
            message("struct `AB`", "struct `Ab`", "ab"),
        ),
        (
            "struct FooBar { a : boolean }\nstruct Foo_bar { a : boolean }",
            message("struct `FooBar`", "struct `Foo_bar`", "foo-bar"),
        ),
        (
            "struct A1 { a : boolean }\nstruct A_1 { a : boolean }",
            message("struct `A1`", "struct `A_1`", "a1"),
        ),
        (
            "struct AB { a : boolean }\nenum Ab {\n  A = 0\n}",
            message("struct `AB`", "enum `Ab`", "ab"),
        ),
        (
            "struct Q { a : boolean }\nstruct R { a : boolean }\nunion X { a : Q  r : R }\n\
             struct Xunion { a : boolean }",
            message("struct `Xunion`", "the arm enum of union `X`", "xunion"),
        ),
        (
            "enum E {\n  A = 0\n}\nstruct Ebox { a : boolean }",
            message("struct `Ebox`", "the box table of enum `E`", "ebox"),
        ),
        (
            "struct S { m : [string [0..2]: boolean; 0..2] }\nstruct SMentry { a : boolean }",
            message(
                "struct `SMentry`",
                "the entry table of the map in field `m` of struct `S`",
                "smentry",
            ),
        ),
        (
            "struct Zz { a : boolean }\nstruct Iordinal { a : boolean }\n\
             interface I {\n  event q : Zz @[1s..2s]\n}",
            message(
                "struct `Iordinal`",
                "the identity table of interface `I`",
                "iordinal",
            ),
        ),
    ]);
    assert_accepted(&[
        "struct HttpX { a : boolean }\nstruct HTTPX { a : boolean }",
        "struct AB { a : boolean }\ntype Ab : integer [0..5]",
        "struct A_ { a : boolean }\nstruct A { a : boolean }",
    ]);
}

#[test]
fn a_type_that_hides_a_global_of_flatc_is_refused() {
    let message = |kind: &str, name: &str, field: &str, table: &str| {
        refuses(
            &format!("{kind} `{name}`"),
            &format!(
                "the code that `flatc --ts` writes for field `{field}` of struct `{table}` reads \
                 the global `{name}`, which this name hides"
            ),
        )
    };
    let holder = |name: &str, field: &str| {
        (
            format!("struct {name} {{ x : boolean }}\nstruct H {{ w : {name}  v : {field} }}"),
            message("struct", name, "v", "H"),
        )
    };
    let mut cases = vec![
        holder("Int8Array", "[boolean; 0..4]"),
        holder("Int8Array", "[integer [-5..5]; 0..4]"),
        holder("Uint8Array", "[integer [0..200]; 0..4]"),
        holder("Int16Array", "[integer [-30000..30000]; 0..4]"),
        holder("Uint16Array", "[integer [0..60000]; 0..4]"),
        holder("Int32Array", "[integer [-100000..100000]; 0..4]"),
        holder("Uint32Array", "[integer [0..3000000000]; 0..4]"),
        holder("Float64Array", "[float [0.0..1.0]; 0..4]"),
        // The overload of the vector builder names `Uint8Array` for every
        // number, and the accessor of a string does too.
        holder("Uint8Array", "[integer [-5..5]; 0..4]"),
        holder("Uint8Array", "string [0..4]"),
        holder("Uint8Array", "[string [0..4]; 0..4]"),
        holder("Uint8Array", "bytes [0..4]"),
        holder("BigInt", "integer [0..9000000000000]"),
        holder("BigInt", "[integer [0..9000000000000]; 0..4]"),
    ];
    cases.push((
        "struct Int8Array { v : [boolean; 0..4] }".to_string(),
        message("struct", "Int8Array", "v", "Int8Array"),
    ));
    cases.push((
        "enum Int32Array {\n  A = 0\n}\nstruct H { e : [Int32Array; 0..4] }".to_string(),
        message("enum", "Int32Array", "e", "H"),
    ));
    cases.push((
        "struct Q { x : boolean }\nstruct R { x : boolean }\nunion Uint8Array { a : Q  r : R }\n\
         struct H { s : string [0..4]  u : Uint8Array }"
            .to_string(),
        message("union", "Uint8Array", "s", "H"),
    ));
    assert_codec_refuses(
        &cases
            .iter()
            .map(|(b, m)| (b.as_str(), m.clone()))
            .collect::<Vec<_>>(),
    );
    assert_accepted(&[
        "struct Uint8Array { x : boolean }\nstruct H { s : string [0..3] }",
        "struct Int8Array { x : boolean }\nstruct Uint8Array { x : boolean }\n\
         struct BigInt { x : boolean }",
        "struct Uint8Array { x : boolean }\nstruct H { w : Uint8Array  v : [boolean; 0..4] }",
        "struct Int16Array { x : boolean }\nstruct H { w : Int16Array  v : [boolean; 0..4] }",
        "enum E {\n  A = 0\n}\nstruct Uint8Array { x : boolean }\n\
         struct H { w : Uint8Array  v : [E; 0..4] }",
        "struct BigInt { x : boolean }\n\
         struct H { w : BigInt  v : integer [0..9000000000000]? }",
        "struct BigInt { x : boolean }\n\
         struct H { w : BigInt  v : [integer [0..200]; 0..4] }",
    ]);
}

/// `flatc` writes the type `Object` as `Object_`. The pair fails when `Object`
/// is an enum, when the `Object_` of an enum `Object_` beside it is public, or
/// when a struct or union `Object_` is public.
#[test]
fn a_type_named_object_beside_one_named_object_underscore_is_refused() {
    let two = "struct Q { a : boolean }\nstruct R { a : boolean }\n";
    let declaration = |visibility: &str, kind: &str, name: &str| match kind {
        "struct" => format!("{visibility}struct {name} {{ a : boolean }}"),
        "enum" => format!("{visibility}enum {name} {{\n  A = 0\n}}"),
        "enum without 0" => format!("{visibility}enum {name} {{\n  B = 1\n}}"),
        _ => format!("{visibility}union {name} {{ q : Q  r : R }}"),
    };
    let body = |object: (&str, &str), other: (&str, &str)| {
        format!(
            "{two}{}\n{}",
            declaration(object.0, object.1, "Object"),
            declaration(other.0, other.1, "Object_")
        )
    };
    let noun = |kind: &str| kind.split(' ').next().unwrap_or_default().to_string();
    let refused = [
        (("", "struct"), ("", "struct")),
        (("", "union"), ("", "struct")),
        (("internal ", "struct"), ("", "struct")),
        (("internal ", "union"), ("", "struct")),
        (("", "struct"), ("", "enum")),
        (("", "struct"), ("internal ", "enum")),
        (("", "union"), ("internal ", "enum without 0")),
        (("", "enum"), ("", "struct")),
        (("", "enum"), ("internal ", "struct")),
        (("internal ", "enum"), ("internal ", "struct")),
        (("internal ", "enum without 0"), ("internal ", "union")),
        (("", "enum"), ("", "enum")),
    ];
    let cases: Vec<(String, String)> = refused
        .iter()
        .map(|&(object, other)| {
            let message = refuses(
                &format!(
                    "{} `Object` and {} `Object_`",
                    noun(object.1),
                    noun(other.1)
                ),
                "`flatc --ts` writes both as the type `Object_`",
            );
            (body(object, other), message)
        })
        .collect();
    let cases: Vec<(&str, String)> = cases
        .iter()
        .map(|(body, message)| (body.as_str(), message.clone()))
        .collect();
    let accepted = [
        (("", "struct"), ("internal ", "struct")),
        (("", "union"), ("internal ", "struct")),
        (("", "struct"), ("internal ", "union")),
        (("internal ", "struct"), ("internal ", "struct")),
        (("internal ", "struct"), ("", "enum")),
        (("internal ", "struct"), ("", "enum without 0")),
        (("internal ", "struct"), ("internal ", "enum")),
        (("internal ", "union"), ("", "enum")),
    ];
    let mut bodies: Vec<String> = accepted
        .iter()
        .map(|&(object, other)| body(object, other))
        .collect();
    bodies.push("struct Object_ { a : boolean }".to_string());
    bodies.push("struct Object { a : boolean }\ntype Object_ : integer [0..5]".to_string());
    assert_accepted(&bodies.iter().map(String::as_str).collect::<Vec<_>>());
    assert_codec_refuses(&cases);
}

/// The identity enum of the inline body of a service is named after the
/// qualified name of the service.
#[test]
fn the_identity_table_of_an_inline_service_has_the_qualified_name() {
    let services = [
        "struct Q { x : boolean }\nservice Sv {\n  signal s : Q @1s\n}\n",
        "struct Q { x : boolean }\ninterface In {\n  signal s : Q @1s\n}\n\
         service Sv {\n  sub : In\n}\n",
    ];
    for service in services {
        assert_accepted(&[&format!("{service}struct SvOrdinal {{ x : boolean }}")]);
        assert_codec_refuses(&[(
            &format!("{service}struct TPsvOrdinal {{ x : boolean }}"),
            refuses(
                "struct `TPsvOrdinal` and the identity table of service `Sv`",
                "`flatc --ts` writes both to the file `tpsv-ordinal.ts`",
            ),
        )]);
    }
}

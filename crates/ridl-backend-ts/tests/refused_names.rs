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
    let body = "type By : bytes [8]\nconst new : By = 1";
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

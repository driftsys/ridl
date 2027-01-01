//! Compare generated checks with exact rational bounds and the contract evaluator.

#[path = "support/rustc.rs"]
mod rustc;

use num_rational::BigRational;

#[test]
fn inexact_float_equality_skips_the_interface_with_a_refusal_note() {
    let source = r#"
package clause_test
type Rate: float
interface Bounds {
  command set(rate: Rate) @[..1s] [require rate == 0.1]
}
"#;
    let compiled = ridlc::compile("inexact_float_equality.ridl", source);
    let errors: Vec<_> = compiled
        .diagnostics
        .iter()
        .filter(|d| d.severity == ridl_core::diag::Severity::Error)
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
    let generated = ridl_backend_rust::generate_pipeline(
        &compiled.package,
        &[ridl_backend_rust::WireEncoding::FlatBuffers],
        false,
        &[],
    )
    .expect("the pipeline skips the interface rather than refusing the package")
    .rust_source;
    assert!(
        generated.contains("const __RIDL_NO_FACE_Bounds: () = ();"),
        "the refused interface must leave a note constant:\n{generated}"
    );
    assert!(!generated.contains("pub mod bounds {"), "{generated}");
    let note = generated
        .split("const __RIDL_NO_FACE_Bounds")
        .next()
        .expect("the note precedes its constant")
        .rsplit_once("Interface `Bounds`")
        .expect("the note has an interface headline")
        .1;
    for part in [
        "carries no generated interaction face",
        "cannot translate contract clause `rate == 0.1`",
        "the literal has no exact binary64 value, so `==` and `!=` cannot be checked exactly",
        "`==` and `!=` require an exactly representable binary64 literal",
        "a literal outside the finite binary64 range is refused",
    ] {
        assert!(note.contains(part), "missing `{part}` in note:\n{note}");
    }
}

#[test]
fn generated_float_clauses_match_exact_rational_comparisons() {
    let cases = [
        (
            "Positive",
            "0.1".to_string(),
            BigRational::new(1.into(), 10.into()),
        ),
        (
            "Negative",
            "-0.1".to_string(),
            BigRational::new((-1).into(), 10.into()),
        ),
        (
            "Tiny",
            format!("0.{}1", "0".repeat(323)),
            BigRational::new(1.into(), num_bigint::BigInt::from(10).pow(324)),
        ),
        (
            "NegativeTiny",
            format!("-0.{}1", "0".repeat(323)),
            BigRational::new((-1).into(), num_bigint::BigInt::from(10).pow(324)),
        ),
    ];
    let mut source = String::from("package clause_test\ntype Rate: float\ninterface Bounds {\n");
    for (suffix, literal, _) in &cases {
        for (name, op) in [("le", "<="), ("gt", ">"), ("ge", ">="), ("lt", "<")] {
            source.push_str(&format!(
            "query {name}{suffix}(rate: Rate): Rate @[..1s] [require rate {op} {literal}\nensure result {op} {literal}]\n"
        ));
        }
    }
    source.push_str("}\n");
    let compiled = ridlc::compile("float_clauses.ridl", &source);
    let errors: Vec<_> = compiled
        .diagnostics
        .iter()
        .filter(|d| d.severity == ridl_core::diag::Severity::Error)
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
    let generated = ridl_backend_rust::generate_face_with(
        &compiled.package,
        &[ridl_backend_rust::WireEncoding::FlatBuffers],
    )
    .expect("float comparisons generate")
    .rust_source;
    let mut main = String::from("fn main() {\n");
    // Include both neighbours and their neighbours, plus zero and extremes.
    for value in [
        0.0,
        -0.0,
        -0.1,
        f64::MAX,
        -f64::MAX,
        f64::from_bits(1),
        -f64::from_bits(1),
        f64::from_bits(2),
        -f64::from_bits(2),
        f64::from_bits((-0.1f64).to_bits() - 1),
        f64::from_bits((-0.1f64).to_bits() + 1),
        f64::from_bits(0.1f64.to_bits() - 2),
        f64::from_bits(0.1f64.to_bits() - 1),
        0.1f64,
        f64::from_bits(0.1f64.to_bits() + 1),
    ] {
        let exact = BigRational::from_float(value).expect("finite");
        for (suffix, _, literal) in &cases {
            for (prefix, expected) in [
                ("BoundsLe", &exact <= literal),
                ("BoundsGt", &exact > literal),
                ("BoundsGe", &exact >= literal),
                ("BoundsLt", &exact < literal),
            ] {
                let descriptor = format!("{prefix}{suffix}");
                main.push_str(&format!(r#"
                let value = Rate::new({value:?});
                assert_eq!(<{descriptor} as ridl_rt::contract::Query>::require(&value).is_ok(), {expected}, "require {descriptor} at {value:?}");
                assert_eq!(<{descriptor} as ridl_rt::contract::Query>::ensure(&value, &value).is_ok(), {expected}, "ensure {descriptor} at {value:?}");
            "#));
            }
        }
    }
    main.push_str("}\n");
    rustc::run_program(
        "float_clause_predicates",
        &format!("#![allow(dead_code)]\n{generated}\n{main}"),
    );
}

#[test]
fn generated_exact_literal_clauses_match_exact_rational_comparisons() {
    // Source spellings that are exactly representable: a fraction, a trailing
    // zero in the fraction, a negative value and an integer.
    let cases = [
        ("Half", "0.5", BigRational::new(1.into(), 2.into())),
        ("Padded", "1.50", BigRational::new(3.into(), 2.into())),
        ("NegFive", "-5", BigRational::from_integer((-5).into())),
        ("Zero", "0", BigRational::from_integer(0.into())),
    ];
    let ops = [
        ("le", "Le", "<="),
        ("gt", "Gt", ">"),
        ("ge", "Ge", ">="),
        ("lt", "Lt", "<"),
        ("eq", "Eq", "=="),
        ("ne", "Ne", "!="),
    ];
    let mut source = String::from("package clause_test\ntype Rate: float\ninterface Bounds {\n");
    for (suffix, literal, _) in &cases {
        for (name, _, op) in ops {
            source.push_str(&format!(
                "query {name}{suffix}(rate: Rate): Rate @[..1s] [require rate {op} {literal}\nensure result {op} {literal}]\n"
            ));
        }
    }
    source.push_str("}\n");
    let compiled = ridlc::compile("exact_float_clauses.ridl", &source);
    let errors: Vec<_> = compiled
        .diagnostics
        .iter()
        .filter(|d| d.severity == ridl_core::diag::Severity::Error)
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
    let generated = ridl_backend_rust::generate_face_with(
        &compiled.package,
        &[ridl_backend_rust::WireEncoding::FlatBuffers],
    )
    .expect("exact float comparisons generate")
    .rust_source;
    let mut main = String::from("fn main() {\n");
    for value in [
        0.0,
        -0.0,
        0.25,
        -0.25,
        0.5,
        f64::from_bits(0.5f64.to_bits() - 1),
        f64::from_bits(0.5f64.to_bits() + 1),
        1.5,
        -5.0,
        f64::from_bits(1.5f64.to_bits() + 1),
        f64::from_bits((-5.0f64).to_bits() + 1),
        f64::MAX,
        -f64::MAX,
    ] {
        let exact = BigRational::from_float(value).expect("finite");
        for (suffix, _, literal) in &cases {
            for (_, prefix, op) in ops {
                let expected = match op {
                    "<=" => &exact <= literal,
                    ">" => &exact > literal,
                    ">=" => &exact >= literal,
                    "<" => &exact < literal,
                    "==" => &exact == literal,
                    _ => &exact != literal,
                };
                let descriptor = format!("Bounds{prefix}{suffix}");
                main.push_str(&format!(r#"
                let value = Rate::new({value:?});
                assert_eq!(<{descriptor} as ridl_rt::contract::Query>::require(&value).is_ok(), {expected}, "require {descriptor} at {value:?}");
                assert_eq!(<{descriptor} as ridl_rt::contract::Query>::ensure(&value, &value).is_ok(), {expected}, "ensure {descriptor} at {value:?}");
            "#));
            }
        }
    }
    main.push_str("}\n");
    rustc::run_program(
        "exact_float_clause_predicates",
        &format!("#![allow(dead_code)]\n{generated}\n{main}"),
    );
}

#[test]
fn tree_checks_match_the_contract_evaluator() {
    use ridl_sem::{
        expr::NumericBacking,
        expr_eval::{EvalEnv, Value, eval_expr, parse_contract_expr},
        scalar::ExactValue,
    };
    let mut source = String::from(
        "package p\ntype Count: integer\ntype Rate: float\ntype Flag: boolean\nopen enum Mode { LOW = 0, HIGH = 2 }\nconst LIMIT = 0.1\nconst HIGH : Mode = 2\nconst ALIAS = HIGH\nconst ONE = 1\ninterface Checks {\n",
    );
    let mut main = String::from("fn main() {\n");
    let cases = [
        ("Grouped", "Count", "(x < 0 || x == 2) && x >= -1"),
        ("Ordered", "Count", "x < 0 || x >= 2 && x < 4"),
        ("Negated", "Count", "!(x >= 0 && x < 2)"),
        ("Nested", "Count", "!(x < -1 || x > 2 && x != 4)"),
        ("Separate", "Count", "(x < 0 || x == 2) && x >= -1"),
        ("Integral", "Count", "x > 2.0"),
        ("LeftLess", "Count", "2 < x"),
        ("LeftGreater", "Count", "2 > x"),
        ("Maximum", "Count", "x <= 9223372036854775807"),
        ("AboveMaximum", "Count", "x > 9223372036854775807"),
        ("Plain", "Flag", "x"),
        ("IsTrue", "Flag", "x == true"),
        ("IsFalse", "Flag", "false == x"),
        ("NotTrue", "Flag", "x != true"),
        ("NotFalse", "Flag", "x != false"),
        ("Alias", "Mode", "ALIAS == x"),
        ("IntegerBound", "Rate", "ONE <= x"),
        ("Left", "Rate", "0.1 <= x"),
        ("Upper", "Rate", "LIMIT >= x"),
        ("Inverse", "Rate", "!(x <= LIMIT)"),
        ("Member", "Mode", "x != Mode.HIGH"),
    ];
    for (name, ty, expr) in cases {
        let require = if name == "Separate" {
            "x < 0 || x == 2\nrequire x >= -1"
        } else {
            expr
        };
        source.push_str(&format!(
            "query test{name}(x: {ty}): {ty} [require {require}\nensure {}\n] @[..1s]\n",
            expr.replace('x', "result")
        ));
        let ast = parse_contract_expr(expr).unwrap();
        let values = match ty {
            "Rate" => [
                0.1_f64.next_down(),
                0.1,
                0.1_f64.next_up(),
                1.0_f64.next_down(),
                1.0,
                1.0_f64.next_up(),
            ]
            .into_iter()
            .map(|x| {
                (
                    format!("Rate::new({x:?})"),
                    Value::Num(
                        ExactValue(BigRational::from_float(x).unwrap()),
                        NumericBacking::Float,
                    ),
                )
            })
            .collect::<Vec<_>>(),
            "Mode" => (1..=3)
                .map(|x| {
                    (
                        format!("Mode::from({x}_i64)"),
                        Value::EnumVal("p.Mode".into(), x),
                    )
                })
                .collect(),
            "Flag" => [false, true]
                .map(|x| (format!("Flag::new({x})"), Value::Bool(x)))
                .into(),
            _ => (-2..=5)
                .map(|x| {
                    (
                        format!("Count::new({x})"),
                        Value::Num(
                            ExactValue::parse(&x.to_string()).unwrap(),
                            NumericBacking::Integer,
                        ),
                    )
                })
                .collect(),
        };
        for (init, value) in values {
            let env = EvalEnv {
                params: &[("x".into(), value)],
                result: None,
                consts: &|key| match key {
                    "LIMIT" => Some(Value::Num(
                        ExactValue::parse("0.1").unwrap(),
                        NumericBacking::Float,
                    )),
                    "ONE" => Some(Value::Num(
                        ExactValue::parse("1").unwrap(),
                        NumericBacking::Integer,
                    )),
                    "Mode.HIGH" | "ALIAS" => Some(Value::EnumVal("p.Mode".into(), 2)),
                    _ => None,
                },
            };
            let Value::Bool(expected) = eval_expr(&ast, &env).unwrap() else {
                panic!()
            };
            main.push_str(&format!("let v = {init}; assert_eq!(<ChecksTest{name} as ridl_rt::contract::Query>::require(&v).is_ok(),{expected}); assert_eq!(<ChecksTest{name} as ridl_rt::contract::Query>::ensure(&v,&v).is_ok(),{expected});\n"));
        }
    }
    source.push_str("}\n");
    let compiled = ridlc::compile("checks.ridl", &source);
    assert!(
        !compiled
            .diagnostics
            .iter()
            .any(|d| d.severity == ridl_core::diag::Severity::Error),
        "{:?}",
        compiled.diagnostics
    );
    let generated = ridl_backend_rust::generate_face_with(
        &compiled.package,
        &[ridl_backend_rust::WireEncoding::FlatBuffers],
    );
    assert!(generated.is_ok(), "{:?}", generated.err());
    rustc::run_program(
        "tree_checks",
        &format!("{}\n{main}}}", generated.unwrap().rust_source),
    );
}

#[test]
fn tree_refusals_name_the_unsupported_operand() {
    for (ty, expr, reason) in [
        ("Count", "x > 0 || x + 1 == 2", "arithmetic"),
        ("Count", "true", "literal"),
        ("Count", "1 < 2", "run-time"),
        ("Count", "A < B", "run-time"),
        ("Count", "Mode.LOW == Mode.HIGH", "run-time"),
        ("Count", "x == x", "itself"),
        ("Count", "x > 1 || YES", "constant"),
        ("Count", "reading > 0", "signal"),
        ("Duration", "x < D", "Duration"),
        ("Duration", "x < X", "Duration"),
        ("Rate", "x != LIMIT", "no exact binary64"),
        ("Count, y: Count", "x > 0", "driftsys/ridl#713"),
    ] {
        let source = format!(
            "package p\ntype Count: integer\ntype Rate: float\nenum Mode {{ LOW = 0, HIGH = 1 }}\nconst A = 1\nconst B = 2\nconst D : Duration = 1000\nconst X = D\nconst YES = true\nconst LIMIT = 0.1\ninterface Checks {{\nsignal reading: Count @10ms\ncommand check(x: {ty}) [require {expr}] @[..1s]\n}}\n"
        );
        let compiled = ridlc::compile("checks.ridl", &source);
        assert!(
            !compiled
                .diagnostics
                .iter()
                .any(|d| d.severity == ridl_core::diag::Severity::Error),
            "{:?}",
            compiled.diagnostics
        );
        let generated = ridl_backend_rust::generate_pipeline(
            &compiled.package,
            &[ridl_backend_rust::WireEncoding::FlatBuffers],
            false,
            &[],
        )
        .unwrap()
        .rust_source;
        let note = generated
            .split("Interface `Checks`")
            .last()
            .unwrap()
            .split("const __RIDL_NO_FACE_Checks")
            .next()
            .unwrap();
        assert!(
            generated.contains("__RIDL_NO_FACE_Checks")
                && note.contains(reason)
                && !note.contains("#704"),
            "{expr}: {note}"
        );
    }
}

#[test]
fn the_model_keeps_the_legacy_translation_beside_the_tree() {
    let source = "package p\ntype Count: integer\ninterface Checks { command set(x: Count) [require x > 0\nrequire x > 0 || x == -1] @[..1s] }";
    let compiled = ridlc::compile("model.ridl", source);
    let model = ridl_ir::codegen::lower(&compiled.package, &[]);
    use ridl_ir::codegen::v1::{
        clause::Translation, interaction::Shape, interaction_slot::Occupant,
    };
    let Some(Occupant::Interaction(interaction)) = &model.interfaces[0].slots[0].occupant else {
        panic!()
    };
    let Some(Shape::Command(command)) = &interaction.shape else {
        panic!()
    };
    assert!(command.clauses.iter().all(|c| c.tree.is_some()));
    assert!(matches!(
        command.clauses[0].translation,
        Some(Translation::Comparison(_))
    ));
    assert!(matches!(
        command.clauses[1].translation,
        Some(Translation::Refused(_))
    ));
}

#[test]
fn an_unsupported_tree_never_falls_back_to_the_legacy_comparison() {
    use ridl_ir::v2;
    for reason in ["absent", "another package", "itself", "different enum"] {
        let mut compiled = ridlc::compile(
            "checks.ridl",
            "package p\ntype Count: integer\nenum Mode { LOW = 0 }\nenum Other { LOW = 0 }\nconst C = 2\ninterface Checks {\nquery check(x: Count): Count [ensure result > 0] @[..1s]\nquery mode(x: Count): Mode [ensure result == Mode.LOW] @[..1s]\n}",
        );
        let member = usize::from(reason == "different enum");
        let Some(v2::decl::Kind::QueryDef(q)) =
            &mut compiled.package.interfaces[0].interactions[member].kind
        else {
            panic!()
        };
        let operands = &mut q.contracts[0].tree.as_mut().unwrap().operands;
        match reason {
            "absent" => {
                operands[0].kind = v2::contract_expr::Kind::Parameter as i32;
                operands[0].token = "missing".into();
            }
            "itself" => operands[1] = operands[0].clone(),
            "different enum" => operands[1].operands[0].canonical = "p.Other".into(),
            _ => {
                operands[1].kind = v2::contract_expr::Kind::Constant as i32;
                operands[1].canonical = "other.C".into();
            }
        }
        let result = ridl_backend_rust::generate_face_with(
            &compiled.package,
            &[ridl_backend_rust::WireEncoding::FlatBuffers],
        );
        let error = result.err();
        assert!(
            error.as_ref().is_some_and(|e| e.message.contains(reason)),
            "{reason}: {error:?}"
        );
    }
}

/// Two shapes have a face whatever their `ensure` reads: a query with several
/// parameters whose clause reads only `result`, and a streamed reply, whose
/// `ensure` is not evaluated.
#[test]
fn a_clause_that_reads_no_parameter_struct_keeps_its_face() {
    let compiled = ridlc::compile(
        "checks.ridl",
        "package p\ntype Count: integer\ninterface Checks {\nquery pair(x: Count, y: Count): Count [ensure result > 0] @[..1s]\nquery items(x: Count): <Count> [ensure x > 0] @[..1s]\n}",
    );
    let source = ridl_backend_rust::generate_face_with(
        &compiled.package,
        &[ridl_backend_rust::WireEncoding::FlatBuffers],
    )
    .unwrap()
    .rust_source;
    assert!(source.contains("if reply.0 > 0 {"), "{source}");
    assert!(
        source.contains("impl ::ridl_rt::contract::Query for ChecksItems"),
        "{source}"
    );
}

/// The fields of a tuple reply are read by their own name and their own type.
/// The checker also refuses two fields of different types (RIDL-306).
#[test]
fn a_clause_reads_the_fields_of_a_tuple_reply() {
    let face = |ensure: &str| {
        let compiled = ridlc::compile(
            "checks.ridl",
            &format!(
                "package p\ntype Count: integer\ntype Rate: float\ninterface Checks {{\nquery check(x: Count): (low: Count, high: Count, rate: Rate, maybe: Count?) [ensure {ensure}] @[..1s]\n}}"
            ),
        );
        ridl_backend_rust::generate_face_with(
            &compiled.package,
            &[ridl_backend_rust::WireEncoding::FlatBuffers],
        )
    };
    let source = face("result.low < result.high").unwrap().rust_source;
    assert!(
        source.contains("if reply.low.0 < reply.high.0 {"),
        "{source}"
    );
    for (ensure, reason) in [
        ("result.low < result.rate", "different run-time domains"),
        ("result.maybe > 0", "optional"),
    ] {
        let error = face(ensure).err().map(|e| e.message);
        assert!(
            error.as_ref().is_some_and(|e| e.contains(reason)),
            "{ensure}: {error:?}"
        );
    }
}

/// A stream parameter is not in the argument struct, so a clause reads the one
/// ordinary parameter beside it.
#[test]
fn a_stream_parameter_does_not_count_as_an_ordinary_one() {
    let compiled = ridlc::compile(
        "checks.ridl",
        "package p\ntype Count: integer\ninterface Checks {\ncommand load(items: <Count>, x: Count) [require x > 0 || x == -1] @[..1s]\n}",
    );
    let source = ridl_backend_rust::generate_face_with(
        &compiled.package,
        &[ridl_backend_rust::WireEncoding::FlatBuffers],
    )
    .unwrap()
    .rust_source;
    assert!(
        source.contains("if args.0 > 0 || args.0 == -1 {"),
        "{source}"
    );
}

#[test]
fn the_model_bounds_tree_height_and_preserves_a_missing_tree() {
    use ridl_ir::{
        codegen::v1::{interaction::Shape, interaction_slot::Occupant},
        v2,
    };
    let mut compiled = ridlc::compile(
        "depth.ridl",
        "package p\ntype Count: integer\ninterface Checks { command set(x: Count) [require x > 0] @[..1s] }",
    );
    for (height, extra_prefixes) in [(128, 126), (129, 1), (0, 0)] {
        let Some(v2::decl::Kind::CommandDef(command)) =
            &mut compiled.package.interfaces[0].interactions[0].kind
        else {
            panic!()
        };
        if height == 0 {
            command.contracts[0].tree = None;
        } else {
            let tree = &mut command.contracts[0].tree;
            for _ in 0..extra_prefixes {
                *tree = Some(v2::ContractExpr {
                    kind: v2::contract_expr::Kind::Prefix as i32,
                    token: "!".into(),
                    operands: vec![tree.take().unwrap()],
                    ..Default::default()
                });
            }
        }
        let model = ridl_ir::codegen::lower(&compiled.package, &[]);
        let Some(Occupant::Interaction(interaction)) = &model.interfaces[0].slots[0].occupant
        else {
            panic!()
        };
        let Some(Shape::Command(command)) = &interaction.shape else {
            panic!()
        };
        let mut depth = 0;
        let mut node = command.clauses[0].tree.as_ref();
        while let Some(expr) = node {
            depth += 1;
            node = expr.operands.first();
        }
        assert_eq!(depth, height.min(128));
        if height == 0 {
            let source = ridl_backend_rust::generate_face_with(
                &compiled.package,
                &[ridl_backend_rust::WireEncoding::FlatBuffers],
            )
            .unwrap()
            .rust_source;
            assert!(source.contains("if args.0 > 0 {"));
        }
    }
}

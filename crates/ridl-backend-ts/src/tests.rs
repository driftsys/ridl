//! Backend tests: per-construct snapshots, init-function derivation (the
//! leaf-recursion rule), totality (`GenerateError`, never a panic), the
//! Appendix B example, and the best-effort tsc strict-compile check.

use super::{GenerateError, generate};
use ridl_ir::codegen::v1;
use ridl_ir::v2;

// ---------------------------------------------------------------------------
// Fixture builders (mirroring crates/ridl-backend-rust/src/tests.rs, lifted to v2 —
// package-level declarations carry ordinal 0).
// ---------------------------------------------------------------------------

fn public_decl(name: &str, kind: v2::decl::Kind) -> v2::Decl {
    v2::Decl {
        limit: None,
        name: name.to_string(),
        visibility: v2::Visibility::Public as i32,
        is_error: false,
        doc: String::new(),
        labels: Vec::new(),
        deprecated: None,
        ordinal: 0,
        kind: Some(kind),
        links: Vec::new(),
        see: Vec::new(),
        since: Vec::new(),
    }
}

fn package(name: &str, decls: Vec<v2::Decl>) -> v2::Package {
    v2::Package {
        name: name.to_string(),
        decls,
        interfaces: Vec::new(),
        services: Vec::new(),
        retired: Vec::new(),
        unit: String::new(),
    }
}

fn init_value(derivable: bool, value: Option<&str>) -> v2::InitValue {
    v2::InitValue {
        derivable,
        value: value.map(str::to_string),
    }
}

fn constraint(min: Option<&str>, max: Option<&str>, step: Option<&str>) -> v2::Constraint {
    v2::Constraint {
        min: min.map(str::to_string),
        max: max.map(str::to_string),
        step: step.map(str::to_string),
        len_min: None,
        len_max: None,
        ..Default::default()
    }
}

fn unit_type(unit: &str, min: &str, max: &str, step: &str, init: &str) -> v2::decl::Kind {
    v2::decl::Kind::TypeDef(v2::TypeDef {
        backing: Some(v2::Backing {
            kind: Some(v2::backing::Kind::Unit(unit.to_string())),
        }),
        constraint: Some(constraint(Some(min), Some(max), Some(step))),
        declared_init: None,
        init: Some(init_value(true, Some(init))),
        width: Some(v2::type_def::Width::FloatWidth(v2::FloatWidth::F32 as i32)),
    })
}

fn primitive_type(
    prim: v2::PrimitiveType,
    init: v2::InitValue,
    width: Option<v2::type_def::Width>,
) -> v2::decl::Kind {
    v2::decl::Kind::TypeDef(v2::TypeDef {
        backing: Some(v2::Backing {
            kind: Some(v2::backing::Kind::Primitive(prim as i32)),
        }),
        constraint: None,
        declared_init: None,
        init: Some(init),
        width,
    })
}

fn named_field(
    name: &str,
    ordinal: u32,
    type_ref: &str,
    optional: bool,
    init: v2::InitValue,
) -> v2::Field {
    v2::Field {
        name: name.to_string(),
        ordinal,
        r#type: Some(v2::FieldType {
            optional,
            kind: Some(v2::field_type::Kind::Named(type_ref.to_string())),
        }),
        declared_init: None,
        init: Some(init),
        doc: String::new(),
        labels: Vec::new(),
        deprecated: None,
        links: Vec::new(),
        see: Vec::new(),
        since: Vec::new(),
    }
}

fn field_member(field: v2::Field) -> v2::StructMember {
    v2::StructMember {
        member: Some(v2::struct_member::Member::Field(Box::new(field))),
    }
}

fn reserved_member(ordinal: u32, name: &str) -> v2::StructMember {
    v2::StructMember {
        member: Some(v2::struct_member::Member::Reserved(v2::Reserved {
            ordinal,
            name: Some(name.to_string()),
            value: None,
        })),
    }
}

fn enum_value(name: &str, value: i64) -> v2::EnumValue {
    v2::EnumValue {
        name: name.to_string(),
        value,
        doc: String::new(),
        links: Vec::new(),
        see: Vec::new(),
        since: Vec::new(),
    }
}

fn warning_bits() -> Vec<v2::EnumValue> {
    vec![
        enum_value("LOW_FUEL", 0),
        enum_value("CHECK_ENGINE", 1),
        enum_value("DOOR_OPEN", 2),
        enum_value("SEATBELT", 3),
    ]
}

/// A `Speed`-like unit type declaration used across the small fixtures.
fn speed_decl() -> v2::Decl {
    v2::Decl {
        doc: "Vehicle speed over ground".to_string(),
        ..public_decl("Speed", unit_type("km/h", "0.0", "250.0", "0.5", "0.0"))
    }
}

fn counter_decl() -> v2::Decl {
    public_decl(
        "Counter",
        primitive_type(
            v2::PrimitiveType::Integer,
            init_value(true, Some("0")),
            Some(v2::type_def::Width::IntWidth(v2::IntWidth::U16 as i32)),
        ),
    )
}

/// `type Odometer : integer [0..2^63-1]` — a U64-width named scalar, the
/// bigint-branding case (exactness beyond 2^53, task 13 mapping).
fn odometer_decl() -> v2::Decl {
    public_decl(
        "Odometer",
        v2::decl::Kind::TypeDef(v2::TypeDef {
            backing: Some(v2::Backing {
                kind: Some(v2::backing::Kind::Primitive(
                    v2::PrimitiveType::Integer as i32,
                )),
            }),
            constraint: Some(constraint(Some("0"), Some("18446744073709551615"), None)),
            declared_init: None,
            init: Some(init_value(true, Some("0"))),
            width: Some(v2::type_def::Width::IntWidth(v2::IntWidth::U64 as i32)),
        }),
    )
}

fn ts_for(decls: Vec<v2::Decl>) -> String {
    generate(&package("veh.common", decls))
        .expect("generation succeeds")
        .source
}

// ---------------------------------------------------------------------------
// Per-construct snapshots.
// ---------------------------------------------------------------------------

#[test]
fn scalar_unit_type_with_doc() {
    insta::assert_snapshot!(ts_for(vec![speed_decl()]));
}

#[test]
fn named_scalar_backings() {
    let decls = vec![
        speed_decl(),
        counter_decl(),
        public_decl(
            "Enabled",
            primitive_type(
                v2::PrimitiveType::Boolean,
                init_value(true, Some("false")),
                None,
            ),
        ),
        public_decl(
            "Label",
            primitive_type(v2::PrimitiveType::String, init_value(true, Some("")), None),
        ),
        public_decl(
            "Blob",
            primitive_type(v2::PrimitiveType::Bytes, init_value(true, Some("")), None),
        ),
    ];
    insta::assert_snapshot!(ts_for(decls));
}

#[test]
fn u64_width_brands_bigint() {
    let source = ts_for(vec![odometer_decl()]);
    assert!(
        source.contains("bigint & { readonly __ridl: 'veh.common.Odometer' }"),
        "a U64-width scalar must brand bigint, not number, got:\n{source}"
    );
    assert!(
        source.contains("0n as Odometer"),
        "the bigint init must use an n-suffixed literal, got:\n{source}"
    );
    insta::assert_snapshot!(source);
}

#[test]
fn constants_all_forms() {
    let decls = vec![
        speed_decl(),
        public_decl(
            "MAX_SPEED",
            v2::decl::Kind::ConstDef(v2::ConstDef {
                type_ref: Some("Speed".to_string()),
                value: "250.0".to_string(),
                regex: None,
            }),
        ),
        public_decl(
            "MAX_GEAR",
            v2::decl::Kind::ConstDef(v2::ConstDef {
                type_ref: Some("integer".to_string()),
                value: "6".to_string(),
                regex: None,
            }),
        ),
        odometer_decl(),
        // A constant of a bigint-branded type must be an n-suffixed literal.
        public_decl(
            "MAX_ODOMETER",
            v2::decl::Kind::ConstDef(v2::ConstDef {
                type_ref: Some("Odometer".to_string()),
                value: "18446744073709551615".to_string(),
                regex: None,
            }),
        ),
        public_decl(
            "Greeting",
            primitive_type(v2::PrimitiveType::String, init_value(true, Some("")), None),
        ),
        public_decl(
            "BANNER",
            v2::decl::Kind::ConstDef(v2::ConstDef {
                type_ref: Some("Greeting".to_string()),
                value: "hello".to_string(),
                regex: None,
            }),
        ),
        public_decl(
            "VIN_PATTERN",
            v2::decl::Kind::ConstDef(v2::ConstDef {
                type_ref: None,
                value: String::new(),
                regex: Some("/^[A-HJ-NPR-Z0-9]{17}$/".to_string()),
            }),
        ),
    ];
    insta::assert_snapshot!(ts_for(decls));
}

#[test]
fn struct_with_optional_and_reserved() {
    // A struct that mixes a normal field, a reserved tombstone (occupies an
    // ordinal, emits no property), and an optional field.
    let struct_def = v2::StructDef {
        members: vec![
            field_member(named_field(
                "name",
                1,
                "Label",
                false,
                init_value(false, None),
            )),
            reserved_member(2, "legacyChecksum"),
            field_member(named_field(
                "speed",
                3,
                "Speed",
                false,
                init_value(true, None),
            )),
            field_member(named_field(
                "override",
                4,
                "Speed",
                true,
                init_value(true, None),
            )),
        ],
        fixed_layout: false,
    };
    let decls = vec![
        speed_decl(),
        public_decl(
            "Label",
            primitive_type(
                v2::PrimitiveType::String,
                // A `matches`-constrained string is not derivable.
                init_value(false, None),
                None,
            ),
        ),
        public_decl("DriverProfile", v2::decl::Kind::StructDef(struct_def)),
    ];
    let source = ts_for(decls);
    assert!(
        !source.contains("legacyChecksum"),
        "a reserved tombstone must emit no property, got:\n{source}"
    );
    assert!(
        source.contains("override?: Speed;"),
        "an optional field must use the ?: form, got:\n{source}"
    );
    insta::assert_snapshot!(source);
}

#[test]
fn enum_with_discriminants() {
    let decls = vec![public_decl(
        "GearPosition",
        v2::decl::Kind::EnumDef(v2::EnumDef {
            values: vec![
                enum_value("PARK", 0),
                enum_value("DRIVE", 1),
                enum_value("REVERSE", 2),
                enum_value("NEUTRAL", 3),
            ],
            reserved: Vec::new(),
            open: false,
        }),
    )];
    insta::assert_snapshot!(ts_for(decls));
}

#[test]
fn enumset_standalone_form() {
    let decls = vec![public_decl(
        "WarningFlags",
        v2::decl::Kind::EnumSetDef(v2::EnumSetDef {
            backing_enum: None,
            bits: warning_bits(),
            width: v2::IntWidth::U8 as i32,
            open: false,
        }),
    )];
    insta::assert_snapshot!(ts_for(decls));
}

#[test]
fn enumset_derived_form() {
    // The derived form carries a backing enum name; the checker copies the
    // backing enum's values into `bits`, so the emitted TypeScript for the
    // enumset itself is identical to the standalone form.
    let decls = vec![
        public_decl(
            "Warning",
            v2::decl::Kind::EnumDef(v2::EnumDef {
                values: warning_bits(),
                reserved: Vec::new(),
                open: false,
            }),
        ),
        public_decl(
            "WarningFlags",
            v2::decl::Kind::EnumSetDef(v2::EnumSetDef {
                backing_enum: Some("Warning".to_string()),
                bits: warning_bits(),
                width: v2::IntWidth::U8 as i32,
                open: false,
            }),
        ),
    ];
    insta::assert_snapshot!(ts_for(decls));
}

#[test]
fn enumset_u64_width_brands_bigint() {
    // A 64-bit enumset cannot ride JS number bitwise operators (they truncate
    // to 32 bits), so U64/I64 widths brand bigint and the bit constants are
    // n-suffixed.
    let decls = vec![public_decl(
        "WideFlags",
        v2::decl::Kind::EnumSetDef(v2::EnumSetDef {
            backing_enum: None,
            bits: vec![enum_value("LOW", 0), enum_value("TOP", 63)],
            width: v2::IntWidth::U64 as i32,
            open: false,
        }),
    )];
    let source = ts_for(decls);
    assert!(
        source.contains("bigint & { readonly __ridl: 'veh.common.WideFlags' }"),
        "a U64-width enumset must brand bigint, got:\n{source}"
    );
    assert!(
        source.contains("TOP: 9223372036854775808n"),
        "bit 63 must be an exact n-suffixed constant, got:\n{source}"
    );
    insta::assert_snapshot!(source);
}

#[test]
fn result_union() {
    let reading = v2::StructDef {
        members: vec![field_member(named_field(
            "value",
            1,
            "Speed",
            false,
            init_value(true, None),
        ))],
        fixed_layout: true,
    };
    let fault = v2::StructDef {
        members: vec![field_member(named_field(
            "code",
            1,
            "Counter",
            false,
            init_value(true, None),
        ))],
        fixed_layout: true,
    };
    let union = v2::UnionDef {
        arms: vec![
            v2::UnionArm {
                name: "ok".to_string(),
                ordinal: 1,
                type_ref: "SensorReading".to_string(),
                doc: "Successful reading".to_string(),
                links: Vec::new(),
                see: Vec::new(),
                since: Vec::new(),
            },
            v2::UnionArm {
                name: "err".to_string(),
                ordinal: 2,
                type_ref: "SensorFault".to_string(),
                doc: String::new(),
                links: Vec::new(),
                see: Vec::new(),
                since: Vec::new(),
            },
        ],
        is_result: true,
        reserved: Vec::new(),
    };
    let decls = vec![
        speed_decl(),
        counter_decl(),
        public_decl("SensorReading", v2::decl::Kind::StructDef(reading)),
        v2::Decl {
            is_error: true,
            ..public_decl("SensorFault", v2::decl::Kind::StructDef(fault))
        },
        public_decl("SensorResult", v2::decl::Kind::UnionDef(union)),
    ];
    insta::assert_snapshot!(ts_for(decls));
}

fn tuple_field(name: &str, type_ref: &str) -> v2::TupleField {
    v2::TupleField {
        name: name.to_string(),
        r#type: Some(v2::FieldType {
            optional: false,
            kind: Some(v2::field_type::Kind::Named(type_ref.to_string())),
        }),
    }
}

#[test]
fn tuple_field_becomes_inline_object_type() {
    let range = v2::Field {
        r#type: Some(v2::FieldType {
            optional: false,
            kind: Some(v2::field_type::Kind::Tuple(v2::TupleType {
                fields: vec![tuple_field("min", "Speed"), tuple_field("max", "Speed")],
            })),
        }),
        ..named_field("range", 1, "", false, init_value(true, None))
    };
    let struct_def = v2::StructDef {
        members: vec![field_member(range)],
        fixed_layout: false,
    };
    let decls = vec![
        speed_decl(),
        public_decl("SensorBounds", v2::decl::Kind::StructDef(struct_def)),
    ];
    let source = ts_for(decls);
    assert!(
        source.contains("range: { min: Speed; max: Speed };"),
        "a tuple field must become an inline object type, got:\n{source}"
    );
    insta::assert_snapshot!(source);
}

fn array_field(name: &str, element: &str, min: u64, max: u64) -> v2::Field {
    v2::Field {
        r#type: Some(v2::FieldType {
            optional: false,
            kind: Some(v2::field_type::Kind::Array(Box::new(v2::ArrayType {
                element: Some(Box::new(v2::FieldType {
                    optional: false,
                    kind: Some(v2::field_type::Kind::Named(element.to_string())),
                })),
                min,
                max,
            }))),
        }),
        ..named_field(name, 1, "", false, init_value(true, None))
    }
}

#[test]
fn fixed_and_bounded_arrays() {
    let struct_def = v2::StructDef {
        members: vec![
            field_member(array_field("readings", "Speed", 8, 8)),
            field_member(v2::Field {
                ordinal: 2,
                ..array_field("history", "Speed", 2, 8)
            }),
        ],
        fixed_layout: false,
    };
    let decls = vec![
        speed_decl(),
        public_decl("Samples", v2::decl::Kind::StructDef(struct_def)),
    ];
    let source = ts_for(decls);
    assert!(
        source.contains("readonly Speed[]"),
        "arrays must map to readonly T[], got:\n{source}"
    );
    assert!(
        source.contains("@bounds 8") && source.contains("@bounds 2..8"),
        "array bounds must ride a JSDoc @bounds tag, got:\n{source}"
    );
    insta::assert_snapshot!(source);
}

/// An array whose element is a tuple is the one shape that puts an object
/// literal in the concise arrow body of the generated `Array.from` init. A
/// concise arrow body is parsed as a **block**, so the literal has to be
/// parenthesised: unparenthesised, the two-field spelling below is a syntax
/// error, and a one-field tuple parses as a labelled statement whose callback
/// returns `undefined` (issue #177).
///
/// The direct tuple field beside it is the control — it is emitted as a plain
/// object literal, was correct throughout, and must stay unparenthesised.
#[test]
fn array_of_tuple_init_parenthesizes_the_arrow_body() {
    let tuple_element = || v2::FieldType {
        optional: false,
        kind: Some(v2::field_type::Kind::Tuple(v2::TupleType {
            fields: vec![tuple_field("min", "Speed"), tuple_field("max", "Speed")],
        })),
    };
    let range = v2::Field {
        r#type: Some(tuple_element()),
        ..named_field("range", 1, "", false, init_value(true, None))
    };
    let spans = v2::Field {
        r#type: Some(v2::FieldType {
            optional: false,
            kind: Some(v2::field_type::Kind::Array(Box::new(v2::ArrayType {
                element: Some(Box::new(tuple_element())),
                min: 2,
                max: 2,
            }))),
        }),
        ..named_field("spans", 2, "", false, init_value(true, None))
    };
    let struct_def = v2::StructDef {
        members: vec![field_member(range), field_member(spans)],
        fixed_layout: false,
    };
    let decls = vec![
        speed_decl(),
        public_decl("SpanTable", v2::decl::Kind::StructDef(struct_def)),
    ];
    let source = ts_for(decls);
    assert!(
        source.contains(
            "spans: globalThis.Array.from({ length: 2 }, () => ({ min: initSpeed(), max: initSpeed() })),"
        ),
        "an array-of-tuple init must parenthesise its arrow body, got:\n{source}"
    );
    assert!(
        source.contains("range: { min: initSpeed(), max: initSpeed() },"),
        "a tuple in direct field position must stay an unparenthesised object \
         literal, got:\n{source}"
    );
    insta::assert_snapshot!(source);
}

#[test]
fn bounded_map() {
    let map_field = v2::Field {
        r#type: Some(v2::FieldType {
            optional: false,
            kind: Some(v2::field_type::Kind::Map(Box::new(v2::MapType {
                key: Some(Box::new(v2::FieldType {
                    optional: false,
                    kind: Some(v2::field_type::Kind::Named("Counter".to_string())),
                })),
                value: Some(Box::new(v2::FieldType {
                    optional: false,
                    kind: Some(v2::field_type::Kind::Named("Speed".to_string())),
                })),
                min: 0,
                max: 32,
            }))),
        }),
        ..named_field("meta", 1, "", false, init_value(true, None))
    };
    let struct_def = v2::StructDef {
        members: vec![field_member(map_field)],
        fixed_layout: false,
    };
    let decls = vec![
        speed_decl(),
        counter_decl(),
        public_decl("Table", v2::decl::Kind::StructDef(struct_def)),
    ];
    let source = ts_for(decls);
    assert!(
        source.contains("globalThis.ReadonlyArray<readonly [Counter, Speed]>"),
        "maps must be deterministic readonly entry lists, got:\n{source}"
    );
    insta::assert_snapshot!(source);
}

/// The map init is the other site that emits a concise arrow body, and its
/// body is an array literal — `[k, v] as const` — so the parenthesisation rule
/// of [`array_of_tuple_init_parenthesizes_the_arrow_body`] must leave it
/// alone. Asserted rather than assumed: no snapshot covered a map with a
/// non-zero minimum, so nothing else pins this form.
#[test]
fn a_map_init_with_a_non_zero_minimum_keeps_its_array_literal_arrow_body() {
    let map_field = v2::Field {
        r#type: Some(v2::FieldType {
            optional: false,
            kind: Some(v2::field_type::Kind::Map(Box::new(v2::MapType {
                key: Some(Box::new(v2::FieldType {
                    optional: false,
                    kind: Some(v2::field_type::Kind::Named("Counter".to_string())),
                })),
                value: Some(Box::new(v2::FieldType {
                    optional: false,
                    kind: Some(v2::field_type::Kind::Named("Speed".to_string())),
                })),
                min: 3,
                max: 32,
            }))),
        }),
        ..named_field("meta", 1, "", false, init_value(true, None))
    };
    let struct_def = v2::StructDef {
        members: vec![field_member(map_field)],
        fixed_layout: false,
    };
    let decls = vec![
        speed_decl(),
        counter_decl(),
        public_decl("Table", v2::decl::Kind::StructDef(struct_def)),
    ];
    let source = ts_for(decls);
    assert!(
        source.contains(
            "meta: globalThis.Array.from({ length: 3 }, () => [initCounter(), initSpeed()] as const),"
        ),
        "a map init must build its entries as `[k, v] as const`, got:\n{source}"
    );
}

#[test]
fn deprecated_and_internal_visibility() {
    let decls = vec![
        v2::Decl {
            deprecated: Some("use Velocity".to_string()),
            ..speed_decl()
        },
        v2::Decl {
            deprecated: Some(String::new()),
            ..public_decl(
                "OldFlag",
                primitive_type(
                    v2::PrimitiveType::Boolean,
                    init_value(true, Some("false")),
                    None,
                ),
            )
        },
        v2::Decl {
            visibility: v2::Visibility::Internal as i32,
            ..public_decl(
                "RawTicks",
                primitive_type(
                    v2::PrimitiveType::Integer,
                    init_value(true, Some("0")),
                    Some(v2::type_def::Width::IntWidth(v2::IntWidth::U32 as i32)),
                ),
            )
        },
    ];
    let source = ts_for(decls);
    assert!(
        source.contains("@deprecated use Velocity"),
        "a deprecation reason must ride the JSDoc tag, got:\n{source}"
    );
    assert!(
        !source.contains("export type RawTicks"),
        "an internal declaration must stay module-local, got:\n{source}"
    );
    insta::assert_snapshot!(source);
}

// ---------------------------------------------------------------------------
// Init-function derivation — the leaf-recursion rule.
// ---------------------------------------------------------------------------

#[test]
fn init_functions_derive_recursively() {
    // Outer { inner: Inner { speed: Speed } } — the derivation must recurse
    // through the same-package composite and call the inner init function.
    let inner = v2::StructDef {
        members: vec![field_member(named_field(
            "speed",
            1,
            "Speed",
            false,
            init_value(true, None),
        ))],
        fixed_layout: false,
    };
    let outer = v2::StructDef {
        members: vec![field_member(named_field(
            "inner",
            1,
            "Inner",
            false,
            init_value(true, None),
        ))],
        fixed_layout: false,
    };
    let decls = vec![
        speed_decl(),
        public_decl("Inner", v2::decl::Kind::StructDef(inner)),
        public_decl("Outer", v2::decl::Kind::StructDef(outer)),
    ];
    let source = ts_for(decls);
    assert!(
        source.contains("export function initInner(): Inner"),
        "a derivable struct must get an init function, got:\n{source}"
    );
    assert!(
        source.contains("inner: initInner()"),
        "a composite field init must call the member's init function, got:\n{source}"
    );
    insta::assert_snapshot!(source);
}

#[test]
fn leaf_recursion_denies_init_through_a_composite_field() {
    // The trap: `Outer { inner: Inner }` where `Inner` holds a non-derivable
    // leaf. T15 marks `Outer.inner.init.derivable == true` (a one-level flag),
    // yet neither `Inner` nor `Outer` is init-constructible, so neither may
    // receive an init function.
    let inner = v2::StructDef {
        members: vec![field_member(named_field(
            "pattern",
            1,
            "Vin",
            false,
            // A `matches`-constrained string leaf: not derivable.
            init_value(false, None),
        ))],
        fixed_layout: false,
    };
    let outer = v2::StructDef {
        members: vec![field_member(named_field(
            "inner",
            1,
            "Inner",
            false,
            // The one-level composite flag reads derivable despite the leaf.
            init_value(true, None),
        ))],
        fixed_layout: false,
    };
    let decls = vec![
        public_decl(
            "Vin",
            primitive_type(v2::PrimitiveType::String, init_value(false, None), None),
        ),
        public_decl("Inner", v2::decl::Kind::StructDef(inner)),
        public_decl("Outer", v2::decl::Kind::StructDef(outer)),
    ];
    let source = ts_for(decls);
    assert!(
        !source.contains("function initInner"),
        "Inner has a non-derivable leaf; it must not get an init function, got:\n{source}"
    );
    assert!(
        !source.contains("function initOuter"),
        "Outer transitively contains a non-derivable leaf; it must not get an init function despite the one-level flag, got:\n{source}"
    );
}

/// C1b defense in depth: a cyclic IR (`struct S { next: S }`) is TYPL-206
/// upstream, but the backend must terminate rather than overflow the stack.
#[test]
fn recursive_struct_init_terminates() {
    let recursive = v2::StructDef {
        members: vec![field_member(named_field(
            "next",
            1,
            "S",
            false,
            init_value(true, None),
        ))],
        fixed_layout: false,
    };
    let generated = generate(&package(
        "veh.common",
        vec![public_decl("S", v2::decl::Kind::StructDef(recursive))],
    ))
    .expect("a cyclic struct's init derivation must terminate, not overflow");
    assert!(
        !generated.source.contains("function initS"),
        "a cyclic struct must get no init function, got:\n{}",
        generated.source
    );
}

#[test]
fn enum_init_prefers_the_zero_discriminant() {
    // Values start at 5; none is 0, so the init is the lowest declared.
    let source = ts_for(vec![public_decl(
        "Mode",
        v2::decl::Kind::EnumDef(v2::EnumDef {
            values: vec![enum_value("SLOW", 5), enum_value("FAST", 9)],
            reserved: Vec::new(),
            open: false,
        }),
    )]);
    assert!(
        source.contains("return Mode.SLOW;"),
        "with no zero value the init is the lowest discriminant, got:\n{source}"
    );
}

#[test]
fn enumset_init_is_the_empty_set() {
    let source = ts_for(vec![public_decl(
        "WarningFlags",
        v2::decl::Kind::EnumSetDef(v2::EnumSetDef {
            backing_enum: None,
            bits: warning_bits(),
            width: v2::IntWidth::U8 as i32,
            open: false,
        }),
    )]);
    assert!(
        source.contains("return 0 as WarningFlags;"),
        "the enumset init must be the empty-set sentinel 0, got:\n{source}"
    );
}

// ---------------------------------------------------------------------------
// Totality — GenerateError, never a panic.
// ---------------------------------------------------------------------------

#[test]
fn enum_discriminants_at_int32_boundaries_are_representable() {
    let source = ts_for(vec![public_decl(
        "Limits",
        v2::decl::Kind::EnumDef(v2::EnumDef {
            values: vec![
                enum_value("LOW", -2147483648),
                enum_value("HIGH", 2147483647),
            ],
            reserved: Vec::new(),
            open: false,
        }),
    )]);
    assert!(source.contains("= -2147483648"), "{source}");
    assert!(source.contains("= 2147483647"), "{source}");
}

#[test]
fn enumset_bit_beyond_31_needs_a_64_bit_width() {
    // A number-branded enumset rides JS 32-bit bitwise operators; a bit
    // position past 31 under a narrow width is an IR inconsistency and must
    // surface as an error, not a silently wrong mask.
    let result = generate(&package(
        "veh.common",
        vec![public_decl(
            "BadFlags",
            v2::decl::Kind::EnumSetDef(v2::EnumSetDef {
                backing_enum: None,
                bits: vec![enum_value("WAY_UP", 40)],
                width: v2::IntWidth::U8 as i32,
                open: false,
            }),
        )],
    ));
    assert!(
        matches!(result, Err(GenerateError::Unrepresentable(_))),
        "a bit past 31 under a number brand must be Unrepresentable, got {result:?}"
    );
}

#[test]
fn a_hand_built_enum_at_max_safe_integer_is_representable() {
    for value in [9_007_199_254_740_991, -9_007_199_254_740_991] {
        let mut values = warning_bits();
        values[0].value = value;
        generate(&package(
            "veh.common",
            vec![public_decl(
                "Warning",
                v2::decl::Kind::EnumDef(v2::EnumDef {
                    values,
                    reserved: Vec::new(),
                    open: false,
                }),
            )],
        ))
        .expect("MAX_SAFE_INTEGER is exact");
    }
}

#[test]
fn a_hand_built_enum_beyond_max_safe_integer_is_unrepresentable() {
    // Source rejects these values with TYPL-225, but callers can build IR directly.
    for value in [9_007_199_254_740_992, -9_007_199_254_740_992] {
        let mut values = warning_bits();
        values[0].value = value;
        let result = generate(&package(
            "veh.common",
            vec![public_decl(
                "Warning",
                v2::decl::Kind::EnumDef(v2::EnumDef {
                    values,
                    reserved: Vec::new(),
                    open: false,
                }),
            )],
        ));
        let Err(GenerateError::Unrepresentable(message)) = result else {
            panic!("an enum beyond MAX_SAFE_INTEGER must be Unrepresentable, got {result:?}");
        };
        assert!(message.contains("enum Warning value"), "{message}");
        assert!(message.contains(&value.to_string()), "{message}");
        assert!(
            message.contains("exceeds Number.MAX_SAFE_INTEGER"),
            "{message}"
        );
    }
}

#[test]
fn narrow_width_const_beyond_2_53_is_unrepresentable() {
    // Defense in depth: a narrow (U32) width claiming a value past 2^53 is a
    // malformed IR — emitting it as a number literal would silently round,
    // and TypeScript would compile the wrong value without complaint.
    let result = generate(&package(
        "veh.common",
        vec![
            counter_decl(),
            public_decl(
                "BAD_COUNT",
                v2::decl::Kind::ConstDef(v2::ConstDef {
                    type_ref: Some("Counter".to_string()),
                    value: "9007199254740993".to_string(),
                    regex: None,
                }),
            ),
        ],
    ));
    let Err(GenerateError::Unrepresentable(message)) = result else {
        panic!("a narrow-width const past 2^53 must be Unrepresentable, got {result:?}");
    };
    assert!(
        message.contains("BAD_COUNT"),
        "the error must name the constant, got: {message}"
    );
}

#[test]
fn narrow_width_init_beyond_2_53_is_not_derivable() {
    // The same malformed shape in init position: the init function is
    // omitted rather than emitting a rounding literal; the type itself
    // still emits.
    let source = ts_for(vec![public_decl(
        "Sus",
        primitive_type(
            v2::PrimitiveType::Integer,
            init_value(true, Some("9007199254740993")),
            Some(v2::type_def::Width::IntWidth(v2::IntWidth::U32 as i32)),
        ),
    )]);
    assert!(
        source.contains("export type Sus"),
        "the branded type must still emit, got:\n{source}"
    );
    assert!(
        !source.contains("function initSus"),
        "an init value past 2^53 under a narrow width must not derive an init function, got:\n{source}"
    );
}

#[test]
fn stream_field_in_typl_surface_is_unrepresentable() {
    // The stream container is an interaction shape (ridl §12); meeting one
    // in a struct field is an IR inconsistency, reported rather than
    // guessed around.
    let stream_field = v2::Field {
        r#type: Some(v2::FieldType {
            optional: false,
            kind: Some(v2::field_type::Kind::Stream(v2::StreamType {
                element: Some(v2::stream_type::Element::Primitive(
                    v2::PrimitiveType::String as i32,
                )),
            })),
        }),
        ..named_field("tail", 1, "", false, init_value(false, None))
    };
    let result = generate(&package(
        "veh.common",
        vec![public_decl(
            "Bad",
            v2::decl::Kind::StructDef(v2::StructDef {
                members: vec![field_member(stream_field)],
                fixed_layout: false,
            }),
        )],
    ));
    assert!(
        matches!(result, Err(GenerateError::Unrepresentable(_))),
        "a stream in a typl-surface field must be Unrepresentable, got {result:?}"
    );
}

// ---------------------------------------------------------------------------
// Appendix B — the full typl example.
// ---------------------------------------------------------------------------

/// The typl reference Appendix B package `veh.common`, built as IR v2 with
/// populated init values. Cross-package references to `ridl.std` are fully
/// qualified, as the resolver leaves them (typl §3.2).
#[allow(clippy::vec_init_then_push)]
fn appendix_b() -> v2::Package {
    let mut decls = Vec::new();

    // ---- Units and scalars ----
    decls.push(v2::Decl {
        doc: "Vehicle speed over ground".to_string(),
        ..public_decl("Speed", unit_type("km/h", "0.0", "250.0", "0.5", "0.0"))
    });
    decls.push(v2::Decl {
        doc: "Coolant / ambient temperature".to_string(),
        ..public_decl(
            "Temperature",
            unit_type("Cel", "-40.0", "125.0", "0.1", "0.0"),
        )
    });
    decls.push(v2::Decl {
        doc: "Engine crankshaft speed".to_string(),
        ..public_decl("RPM", unit_type("/min", "0.0", "8000.0", "10.0", "0.0"))
    });
    decls.push(v2::Decl {
        doc: "Normalised ratio".to_string(),
        ..public_decl("Ratio", unit_type("%", "0.0", "100.0", "0.1", "0.0"))
    });
    decls.push(counter_decl());
    decls.push(public_decl(
        "Gain",
        v2::decl::Kind::TypeDef(v2::TypeDef {
            backing: Some(v2::Backing {
                kind: Some(v2::backing::Kind::Primitive(
                    v2::PrimitiveType::Float as i32,
                )),
            }),
            constraint: Some(constraint(Some("0.0"), Some("1.0"), Some("0.01"))),
            declared_init: None,
            init: Some(init_value(true, Some("0.0"))),
            width: Some(v2::type_def::Width::FloatWidth(v2::FloatWidth::F32 as i32)),
        }),
    ));

    // ---- Constants ----
    for (name, type_ref, value) in [
        ("MAX_SPEED", "Speed", "250.0"),
        ("SPEED_LIMIT_EU", "Speed", "130.0"),
        ("IDLE_RPM", "RPM", "800.0"),
    ] {
        decls.push(public_decl(
            name,
            v2::decl::Kind::ConstDef(v2::ConstDef {
                type_ref: Some(type_ref.to_string()),
                value: value.to_string(),
                regex: None,
            }),
        ));
    }
    decls.push(public_decl(
        "MAX_GEAR",
        v2::decl::Kind::ConstDef(v2::ConstDef {
            type_ref: Some("integer".to_string()),
            value: "6".to_string(),
            regex: None,
        }),
    ));

    // ---- Enums ----
    decls.push(public_decl(
        "GearPosition",
        v2::decl::Kind::EnumDef(v2::EnumDef {
            values: vec![
                enum_value("PARK", 0),
                enum_value("DRIVE", 1),
                enum_value("REVERSE", 2),
                enum_value("NEUTRAL", 3),
            ],
            reserved: Vec::new(),
            open: false,
        }),
    ));
    decls.push(public_decl(
        "Warning",
        v2::decl::Kind::EnumDef(v2::EnumDef {
            values: warning_bits(),
            reserved: Vec::new(),
            open: false,
        }),
    ));
    decls.push(public_decl(
        "WarningFlags",
        v2::decl::Kind::EnumSetDef(v2::EnumSetDef {
            backing_enum: Some("Warning".to_string()),
            bits: warning_bits(),
            width: v2::IntWidth::U8 as i32,
            open: false,
        }),
    ));

    // ---- Composites ----
    decls.push(public_decl(
        "SpeedLimitPayload",
        v2::decl::Kind::StructDef(v2::StructDef {
            members: vec![
                field_member(named_field(
                    "limit",
                    1,
                    "Speed",
                    false,
                    init_value(true, None),
                )),
                field_member(named_field(
                    "actual",
                    2,
                    "Speed",
                    false,
                    init_value(true, None),
                )),
            ],
            fixed_layout: true,
        }),
    ));

    // gears : integer [0..MAX_GEAR] = 6 (inline scalar with declared init)
    let gears = v2::Field {
        r#type: Some(v2::FieldType {
            optional: false,
            kind: Some(v2::field_type::Kind::InlineScalar(Box::new(v2::TypeDef {
                backing: Some(v2::Backing {
                    kind: Some(v2::backing::Kind::Primitive(
                        v2::PrimitiveType::Integer as i32,
                    )),
                }),
                constraint: Some(constraint(Some("0"), Some("6"), None)),
                declared_init: None,
                init: None,
                width: Some(v2::type_def::Width::IntWidth(v2::IntWidth::U8 as i32)),
            }))),
        }),
        declared_init: Some("6".to_string()),
        ..named_field("gears", 4, "", false, init_value(true, Some("6")))
    };
    decls.push(public_decl(
        "DriverProfile",
        v2::decl::Kind::StructDef(v2::StructDef {
            members: vec![
                // name : Name — ridl.std, string + `matches`, not derivable.
                field_member(named_field(
                    "name",
                    1,
                    "ridl.std.Name",
                    false,
                    init_value(false, None),
                )),
                field_member(named_field(
                    "speed",
                    2,
                    "Speed",
                    false,
                    init_value(true, None),
                )),
                field_member(named_field(
                    "override",
                    3,
                    "Speed",
                    true,
                    init_value(true, None),
                )),
                field_member(gears),
            ],
            fixed_layout: false,
        }),
    ));

    // SensorBounds
    let range = v2::Field {
        r#type: Some(v2::FieldType {
            optional: false,
            kind: Some(v2::field_type::Kind::Tuple(v2::TupleType {
                fields: vec![tuple_field("min", "Speed"), tuple_field("max", "Speed")],
            })),
        }),
        ..named_field("range", 1, "", false, init_value(true, None))
    };
    let readings = v2::Field {
        ordinal: 2,
        ..array_field("readings", "Speed", 8, 8)
    };
    // labels : [Label; 1..16] — Label is ridl.std, not derivable; min 1 makes
    // the field non-derivable.
    let labels = v2::Field {
        r#type: Some(v2::FieldType {
            optional: false,
            kind: Some(v2::field_type::Kind::Array(Box::new(v2::ArrayType {
                element: Some(Box::new(v2::FieldType {
                    optional: false,
                    kind: Some(v2::field_type::Kind::Named("ridl.std.Label".to_string())),
                })),
                min: 1,
                max: 16,
            }))),
        }),
        ..named_field("labels", 3, "", false, init_value(false, None))
    };
    let meta = v2::Field {
        r#type: Some(v2::FieldType {
            optional: false,
            kind: Some(v2::field_type::Kind::Map(Box::new(v2::MapType {
                key: Some(Box::new(v2::FieldType {
                    optional: false,
                    kind: Some(v2::field_type::Kind::Named("ridl.std.Label".to_string())),
                })),
                value: Some(Box::new(v2::FieldType {
                    optional: false,
                    kind: Some(v2::field_type::Kind::Named("ridl.std.Name".to_string())),
                })),
                min: 0,
                max: 32,
            }))),
        }),
        ..named_field("meta", 4, "", false, init_value(true, None))
    };
    decls.push(public_decl(
        "SensorBounds",
        v2::decl::Kind::StructDef(v2::StructDef {
            members: vec![
                field_member(range),
                field_member(readings),
                field_member(labels),
                field_member(meta),
            ],
            fixed_layout: false,
        }),
    ));

    decls.push(public_decl(
        "SensorResult",
        v2::decl::Kind::UnionDef(v2::UnionDef {
            arms: vec![
                v2::UnionArm {
                    name: "ok".to_string(),
                    ordinal: 1,
                    type_ref: "SensorReading".to_string(),
                    doc: String::new(),
                    links: Vec::new(),
                    see: Vec::new(),
                    since: Vec::new(),
                },
                v2::UnionArm {
                    name: "err".to_string(),
                    ordinal: 2,
                    type_ref: "SensorFault".to_string(),
                    doc: String::new(),
                    links: Vec::new(),
                    see: Vec::new(),
                    since: Vec::new(),
                },
            ],
            is_result: true,
            reserved: Vec::new(),
        }),
    ));

    decls.push(public_decl(
        "SensorReading",
        v2::decl::Kind::StructDef(v2::StructDef {
            members: vec![
                field_member(named_field(
                    "value",
                    1,
                    "Speed",
                    false,
                    init_value(true, None),
                )),
                // timestamp : Timestamp — ridl.std integer, derivable.
                field_member(named_field(
                    "timestamp",
                    2,
                    "ridl.std.Timestamp",
                    false,
                    init_value(true, None),
                )),
            ],
            fixed_layout: true,
        }),
    ));

    decls.push(v2::Decl {
        is_error: true,
        ..public_decl(
            "SensorFault",
            v2::decl::Kind::StructDef(v2::StructDef {
                members: vec![
                    field_member(named_field(
                        "code",
                        1,
                        "Counter",
                        false,
                        init_value(true, None),
                    )),
                    field_member(named_field(
                        "message",
                        2,
                        "ridl.std.Message",
                        false,
                        init_value(false, None),
                    )),
                ],
                fixed_layout: false,
            }),
        )
    });

    // internal struct RawWheelFrame { ticks : Counter, frame : bytes [8] }
    let frame = v2::Field {
        r#type: Some(v2::FieldType {
            optional: false,
            kind: Some(v2::field_type::Kind::InlineScalar(Box::new(v2::TypeDef {
                backing: Some(v2::Backing {
                    kind: Some(v2::backing::Kind::Primitive(
                        v2::PrimitiveType::Bytes as i32,
                    )),
                }),
                constraint: Some(v2::Constraint {
                    len_min: Some(8),
                    len_max: Some(8),
                    ..constraint(None, None, None)
                }),
                declared_init: None,
                init: None,
                width: None,
            }))),
        }),
        ..named_field("frame", 2, "", false, init_value(false, None))
    };
    decls.push(v2::Decl {
        visibility: v2::Visibility::Internal as i32,
        ..public_decl(
            "RawWheelFrame",
            v2::decl::Kind::StructDef(v2::StructDef {
                members: vec![
                    field_member(named_field(
                        "ticks",
                        1,
                        "Counter",
                        false,
                        init_value(true, None),
                    )),
                    field_member(frame),
                ],
                fixed_layout: false,
            }),
        )
    });

    package("veh.common", decls)
}

#[test]
fn appendix_b_ts_snapshot() {
    let generated = generate(&appendix_b()).expect("Appendix B generates");
    insta::assert_snapshot!(generated.source);
}

/// The generated TypeScript for the full Appendix B package compiles with
/// `tsc --noEmit --strict` when a tsc binary is discoverable; otherwise the
/// check is skipped with a printed notice — the snapshot tests are the gate,
/// this is best-effort local evidence (network-free, mirroring the
/// rustc-compile check of the Rust backend).
#[test]
fn appendix_b_compiles_with_tsc_strict() {
    let Some(tsc) = discover_tsc() else {
        println!(
            "SKIPPED: no tsc binary discoverable (`tsc` on PATH or `npx --no-install tsc`); \
             the snapshot tests remain the gate"
        );
        return;
    };

    let mut pkg = appendix_b();
    // A declared enum occupies the value namespace as well as the type namespace.
    pkg.decls.push(public_decl(
        "Number",
        v2::decl::Kind::EnumDef(v2::EnumDef {
            values: vec![enum_value("ZERO", 0)],
            reserved: Vec::new(),
            open: false,
        }),
    ));
    let generated = generate(&pkg).expect("Appendix B generates with a Number enum");

    // A minimal module stands in for the `ridl.std` types the package
    // imports, matching the module specifier the cross-package references
    // map to.
    const PRELUDE: &str = "\
export type Name = string & { readonly __ridl: 'ridl.std.Name' };
export type Label = string & { readonly __ridl: 'ridl.std.Label' };
export type Message = string & { readonly __ridl: 'ridl.std.Message' };
export type Timestamp = bigint & { readonly __ridl: 'ridl.std.Timestamp' };
export function initTimestamp(): Timestamp {
  return 0n as Timestamp;
}
";

    let dir = tempfile::tempdir().expect("a temp dir is created");
    std::fs::write(dir.path().join("ridl.std.ts"), PRELUDE).expect("the prelude is written");
    let module_path = dir.path().join("veh.common.ts");
    std::fs::write(&module_path, &generated.source).expect("the generated source is written");

    // Resolve the runtime import to its real, dependency-free error module.
    std::fs::write(
        dir.path().join("errors.ts"),
        include_str!("../../../packages/ridl-runtime/src/errors.ts"),
    )
    .expect("the runtime errors are written");
    std::fs::write(
        dir.path().join("step.ts"),
        include_str!("../../../packages/ridl-runtime/src/step.ts"),
    )
    .expect("the runtime step helpers are written");
    std::fs::write(
        dir.path().join("length.ts"),
        include_str!("../../../packages/ridl-runtime/src/length.ts"),
    )
    .expect("the runtime length helper is written");
    std::fs::write(
        dir.path().join("runtime.ts"),
        "export * from './errors';\nexport * from './length';\nexport * from './step';\n",
    )
    .expect("the runtime entry point is written");
    std::fs::write(
        dir.path().join("tsconfig.json"),
        r#"{
          "compilerOptions": {
            "noEmit": true, "strict": true, "target": "es2020",
            "lib": ["es2022", "dom"], "module": "commonjs",
            "paths": { "@driftsys/ridl-runtime": ["./runtime.ts"] }
          }
        }"#,
    )
    .expect("the runtime import mapping is written");
    let status = std::process::Command::new(&tsc.0)
        .args(&tsc.1)
        .args(["--project"])
        .arg(dir.path().join("tsconfig.json"))
        .status()
        .expect("the discovered tsc must be runnable");
    assert!(
        status.success(),
        "generated TypeScript for Appendix B must compile strict, source:\n{}",
        generated.source
    );
}

/// Finds a runnable tsc: the `tsc` binary on PATH first, then
/// `npx --no-install tsc` (network-free). Returns the program and its
/// leading arguments, or `None` when neither responds to `--version`.
pub(crate) fn discover_tsc() -> Option<(String, Vec<String>)> {
    let candidates: [(&str, &[&str]); 2] = [("tsc", &[]), ("npx", &["--no-install", "tsc"])];
    for (program, prefix) in candidates {
        let probe = std::process::Command::new(program)
            .args(prefix)
            .arg("--version")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
        if matches!(probe, Ok(status) if status.success()) {
            return Some((
                program.to_string(),
                prefix.iter().map(|s| s.to_string()).collect(),
            ));
        }
    }
    None
}

// ---------------------------------------------------------------------------
// TSDoc blocks: links, rules, `see` and `since`, read from the model.
// ---------------------------------------------------------------------------

/// One resolved doc link of `doc`: the bytes of `written` at its first
/// occurrence, with the text inside the brackets, pointing at `target`.
fn doc_link(doc: &str, written: &str, target: &str) -> v2::DocLink {
    let offset = doc.find(written).expect("the link is written in the doc");
    v2::DocLink {
        text: written
            .trim_start_matches('[')
            .trim_end_matches(']')
            .to_string(),
        offset: offset as u32,
        len: written.len() as u32,
        target: target.to_string(),
    }
}

/// One `@see` target: no offset and no length, as the checker stores it.
fn see_link(text: &str, target: &str) -> v2::DocLink {
    v2::DocLink {
        text: text.to_string(),
        offset: 0,
        len: 0,
        target: target.to_string(),
    }
}

/// `type Vin : string [len 17] matches <pattern>`.
#[allow(deprecated)]
fn string_type(name: &str, pattern: &str) -> v2::Decl {
    public_decl(
        name,
        v2::decl::Kind::TypeDef(v2::TypeDef {
            backing: Some(v2::Backing {
                kind: Some(v2::backing::Kind::Primitive(
                    v2::PrimitiveType::String as i32,
                )),
            }),
            constraint: Some(v2::Constraint {
                len_min: Some(17),
                len_max: Some(17),
                pattern: Some(pattern.to_string()),
                ..constraint(None, None, None)
            }),
            declared_init: None,
            init: Some(init_value(false, None)),
            width: None,
        }),
    )
}

/// The declarations the doc-block tests share: `Speed` (range, step and
/// unit), `Vin` (length and pattern), an internal `Hidden`, a `bytes`
/// constant the backend does not emit, and a struct `Reading` whose doc links
/// a local type, a type member, a type of a package outside the output, the
/// internal type and the constant, and whose fields carry the rules of their
/// types and a collection bound.
fn documented_decls() -> Vec<v2::Decl> {
    let reading_doc = "Combines [Speed] and [Reading.speed], \
        from [other.pkg.Thing], [Hidden] and [BLOB].";
    let speed_doc = "The speed of this reading.";
    let samples = v2::Field {
        r#type: Some(v2::FieldType {
            optional: false,
            kind: Some(v2::field_type::Kind::Array(Box::new(v2::ArrayType {
                element: Some(Box::new(v2::FieldType {
                    optional: false,
                    kind: Some(v2::field_type::Kind::Named("Speed".to_string())),
                })),
                min: 1,
                max: 8,
            }))),
        }),
        doc: "The raw samples.".to_string(),
        ..named_field("samples", 2, "Speed", false, init_value(false, None))
    };
    let reading = v2::StructDef {
        members: vec![
            field_member(v2::Field {
                doc: speed_doc.to_string(),
                see: vec![see_link("Vin", "veh.common.Vin")],
                since: vec!["0.2".to_string()],
                ..named_field("speed", 1, "Speed", false, init_value(true, None))
            }),
            field_member(samples),
            field_member(v2::Field {
                deprecated: Some("use the frame number".to_string()),
                ..named_field("vin", 3, "Vin", false, init_value(false, None))
            }),
        ],
        fixed_layout: false,
    };
    vec![
        speed_decl(),
        string_type("Vin", "/[A-HJ-NPR-Z0-9]{17}/"),
        v2::Decl {
            visibility: v2::Visibility::Internal as i32,
            ..public_decl(
                "Hidden",
                primitive_type(
                    v2::PrimitiveType::Integer,
                    init_value(true, Some("0")),
                    Some(v2::type_def::Width::IntWidth(v2::IntWidth::U16 as i32)),
                ),
            )
        },
        public_decl(
            "BLOB",
            v2::decl::Kind::ConstDef(v2::ConstDef {
                type_ref: Some("bytes".to_string()),
                value: "00".to_string(),
                regex: None,
            }),
        ),
        v2::Decl {
            doc: reading_doc.to_string(),
            links: vec![
                doc_link(reading_doc, "[Speed]", "veh.common.Speed"),
                doc_link(reading_doc, "[Reading.speed]", "veh.common.Reading.speed"),
                doc_link(reading_doc, "[other.pkg.Thing]", "other.pkg.Thing"),
                doc_link(reading_doc, "[Hidden]", "veh.common.Hidden"),
                doc_link(reading_doc, "[BLOB]", "veh.common.BLOB"),
            ],
            see: vec![
                see_link("Speed", "veh.common.Speed"),
                see_link("other.pkg.Thing", "other.pkg.Thing"),
            ],
            since: vec!["0.3".to_string(), "0.4".to_string()],
            deprecated: Some("use Frame".to_string()),
            ..public_decl("Reading", v2::decl::Kind::StructDef(reading))
        },
    ]
}

/// An enum, an enum set and a union whose members carry docs: a link to an
/// enum value, to an enum set bit, to a union arm (no TypeScript member, so a
/// code span), `@see` and `@since`.
fn documented_members() -> Vec<v2::Decl> {
    let park_doc = "Held by [Gear.DRIVE] until released.";
    let gear = public_decl(
        "Gear",
        v2::decl::Kind::EnumDef(v2::EnumDef {
            values: vec![
                v2::EnumValue {
                    doc: park_doc.to_string(),
                    links: vec![doc_link(park_doc, "[Gear.DRIVE]", "veh.common.Gear.DRIVE")],
                    see: vec![see_link("Speed", "veh.common.Speed")],
                    since: vec!["0.2".to_string(), "0.5".to_string()],
                    ..enum_value("PARK", 0)
                },
                enum_value("DRIVE", 1),
            ],
            reserved: Vec::new(),
            open: false,
        }),
    );
    let low_fuel_doc = "Raised with [Warnings.DOOR_OPEN] off.";
    let mut bits = warning_bits();
    bits[0] = v2::EnumValue {
        doc: low_fuel_doc.to_string(),
        links: vec![doc_link(
            low_fuel_doc,
            "[Warnings.DOOR_OPEN]",
            "veh.common.Warnings.DOOR_OPEN",
        )],
        since: vec!["0.6".to_string()],
        ..enum_value("LOW_FUEL", 0)
    };
    let warnings = public_decl(
        "Warnings",
        v2::decl::Kind::EnumSetDef(v2::EnumSetDef {
            backing_enum: None,
            bits,
            width: v2::IntWidth::U8 as i32,
            open: false,
        }),
    );
    let arm_doc = "A value in [Speed], see [Measurement.fault].";
    let measurement = v2::UnionDef {
        arms: vec![
            v2::UnionArm {
                name: "reading".to_string(),
                ordinal: 1,
                type_ref: "Speed".to_string(),
                doc: arm_doc.to_string(),
                links: vec![
                    doc_link(arm_doc, "[Speed]", "veh.common.Speed"),
                    doc_link(
                        arm_doc,
                        "[Measurement.fault]",
                        "veh.common.Measurement.fault",
                    ),
                ],
                see: vec![see_link("other.pkg.Thing", "other.pkg.Thing")],
                since: vec!["0.3".to_string()],
            },
            v2::UnionArm {
                name: "fault".to_string(),
                ordinal: 2,
                type_ref: "Counter".to_string(),
                doc: String::new(),
                links: Vec::new(),
                see: Vec::new(),
                since: Vec::new(),
            },
        ],
        is_result: false,
        reserved: Vec::new(),
    };
    vec![
        speed_decl(),
        counter_decl(),
        gear,
        warnings,
        public_decl("Measurement", v2::decl::Kind::UnionDef(measurement)),
    ]
}

#[test]
fn tsdoc_on_declarations_and_fields() {
    insta::assert_snapshot!(ts_for(documented_decls()));
}

#[test]
fn tsdoc_on_enum_values_enum_set_bits_and_union_arms() {
    insta::assert_snapshot!(ts_for(documented_members()));
}

/// The two packages of the foreign-link test: `other.pkg` declares a public
/// `Thing` and an internal `Secret`; `veh.common` holds a field of type
/// `other.pkg.Thing`, so its module imports `other.pkg`, and a doc that links
/// `Thing`, a member of it, and `Secret`.
fn foreign_link_packages() -> (v2::Package, v2::Package) {
    let thing = v2::StructDef {
        members: vec![field_member(named_field(
            "level",
            1,
            "Counter",
            false,
            init_value(true, None),
        ))],
        fixed_layout: false,
    };
    let other = package(
        "other.pkg",
        vec![
            counter_decl(),
            public_decl("Thing", v2::decl::Kind::StructDef(thing.clone())),
            v2::Decl {
                visibility: v2::Visibility::Internal as i32,
                ..public_decl("Secret", v2::decl::Kind::StructDef(thing))
            },
        ],
    );
    let doc = "Wraps [other.pkg.Thing], reads [other.pkg.Thing.level], \
        never [other.pkg.Secret].";
    let holder = v2::StructDef {
        members: vec![field_member(named_field(
            "thing",
            1,
            "other.pkg.Thing",
            false,
            init_value(true, None),
        ))],
        fixed_layout: false,
    };
    let local = package(
        "veh.common",
        vec![v2::Decl {
            doc: doc.to_string(),
            links: vec![
                doc_link(doc, "[other.pkg.Thing]", "other.pkg.Thing"),
                doc_link(doc, "[other.pkg.Thing.level]", "other.pkg.Thing.level"),
                doc_link(doc, "[other.pkg.Secret]", "other.pkg.Secret"),
            ],
            see: vec![see_link("other.pkg.Thing", "other.pkg.Thing")],
            ..public_decl("Holder", v2::decl::Kind::StructDef(holder))
        }],
    );
    (local, other)
}

/// A link to a declaration of an imported package renders with the import
/// alias; one to an internal declaration of that package is a code span.
#[test]
fn tsdoc_link_to_a_foreign_declaration_uses_the_import_alias() {
    let (local, other) = foreign_link_packages();
    let model = ridl_ir::codegen::lower(&local, &[&other]);
    let source = super::generate_with(&local, &model)
        .expect("generation succeeds")
        .source;
    assert!(
        source.contains("import * as other_pkg from './other.pkg.js';"),
        "got:\n{source}"
    );
    assert!(
        source.contains(
            "Wraps {@link other_pkg.Thing}, reads {@link other_pkg.Thing.level}, \
             never `other.pkg.Secret`."
        ),
        "got:\n{source}"
    );
    assert!(
        source.contains(" * @see {@link other_pkg.Thing}\n"),
        "got:\n{source}"
    );
}

/// The public `generate` lowers the package alone, so a foreign declaration
/// is not in its model and a link to it is a code span.
#[test]
fn tsdoc_link_to_a_foreign_declaration_without_its_package_is_a_code_span() {
    let (local, _) = foreign_link_packages();
    let source = generate(&local).expect("generation succeeds").source;
    assert!(
        source.contains("Wraps `other.pkg.Thing`, reads `other.pkg.Thing.level`"),
        "got:\n{source}"
    );
    assert!(!source.contains("{@link other_pkg"), "got:\n{source}");
}

/// A link to an internal type, to a type of a package outside the output, to
/// a constant the backend does not emit, and to a union arm render as code
/// spans of the qualified name, never as `{@link}`.
#[test]
fn tsdoc_link_to_internal_or_absent_target_is_a_code_span() {
    let source = ts_for(documented_decls());
    for target in ["veh.common.Hidden", "other.pkg.Thing", "veh.common.BLOB"] {
        assert!(source.contains(&format!("`{target}`")), "got:\n{source}");
    }
    for written in ["{@link Hidden", "{@link other", "{@link BLOB"] {
        assert!(!source.contains(written), "got:\n{source}");
    }
    let members = ts_for(documented_members());
    assert!(
        members.contains("see `veh.common.Measurement.fault`."),
        "got:\n{members}"
    );
}

/// A link after a multi-byte character: the offsets are bytes, so a
/// replacement that counted characters would land one byte early.
#[test]
fn tsdoc_link_after_multibyte_text() {
    let doc = "Measured in °C, see [Speed].";
    let source = ts_for(vec![
        speed_decl(),
        v2::Decl {
            doc: doc.to_string(),
            links: vec![doc_link(doc, "[Speed]", "veh.common.Speed")],
            ..public_decl("Celsius", unit_type("Cel", "-40.0", "125.0", "0.5", "0.0"))
        },
    ]);
    assert!(
        source.contains(" * Measured in °C, see {@link Speed}.\n"),
        "got:\n{source}"
    );
}

/// An offset inside a multi-byte character, a range past the end, and a
/// length that overflows leave the text as written, never a panic.
#[test]
fn tsdoc_link_off_a_character_boundary_or_out_of_range_leaves_the_text() {
    let doc = "in °C [X]";
    for (offset, len) in [(4, 2), (8, 9), (1, u32::MAX), (7, 0)] {
        let source = ts_for(vec![v2::Decl {
            doc: doc.to_string(),
            links: vec![v2::DocLink {
                text: "X".to_string(),
                offset,
                len,
                target: "veh.common.X".to_string(),
            }],
            ..speed_decl()
        }]);
        assert!(source.contains(" * in °C [X]\n"), "got:\n{source}");
    }
}

/// A zero-length link at the offset of a link already replaced inserts
/// nothing: only the real link is rendered.
#[test]
fn tsdoc_zero_length_link_at_a_replaced_offset_inserts_nothing() {
    let doc = "in °C [X]";
    let link = |len| v2::DocLink {
        text: "X".to_string(),
        offset: 7,
        len,
        target: "veh.common.X".to_string(),
    };
    let source = ts_for(vec![v2::Decl {
        doc: doc.to_string(),
        links: vec![link(3), link(0)],
        ..speed_decl()
    }]);
    assert!(
        source.contains(" * in °C `veh.common.X`\n"),
        "got:\n{source}"
    );
}

/// `lower` adds foreign declarations transitively: `veh.common` imports only
/// `other.pkg`, whose `Thing` has a field of type `third.pkg.Deep`, so
/// `third.pkg.Deep` is in the model's foreign declarations while the module
/// does not import `third.pkg`. A link to it is a code span.
#[test]
fn tsdoc_link_to_a_foreign_declaration_of_a_package_not_imported_is_a_code_span() {
    let third = package(
        "third.pkg",
        vec![counter_decl(), {
            let deep = v2::StructDef {
                members: vec![field_member(named_field(
                    "level",
                    1,
                    "Counter",
                    false,
                    init_value(true, None),
                ))],
                fixed_layout: false,
            };
            public_decl("Deep", v2::decl::Kind::StructDef(deep))
        }],
    );
    let thing = v2::StructDef {
        members: vec![field_member(named_field(
            "deep",
            1,
            "third.pkg.Deep",
            false,
            init_value(true, None),
        ))],
        fixed_layout: false,
    };
    let other = package(
        "other.pkg",
        vec![public_decl("Thing", v2::decl::Kind::StructDef(thing))],
    );
    let doc = "Holds [other.pkg.Thing], which holds [third.pkg.Deep].";
    let holder = v2::StructDef {
        members: vec![field_member(named_field(
            "thing",
            1,
            "other.pkg.Thing",
            false,
            init_value(true, None),
        ))],
        fixed_layout: false,
    };
    let local = package(
        "veh.common",
        vec![v2::Decl {
            doc: doc.to_string(),
            links: vec![
                doc_link(doc, "[other.pkg.Thing]", "other.pkg.Thing"),
                doc_link(doc, "[third.pkg.Deep]", "third.pkg.Deep"),
            ],
            ..public_decl("Holder", v2::decl::Kind::StructDef(holder))
        }],
    );
    let model = ridl_ir::codegen::lower(&local, &[&other, &third]);
    assert!(
        model
            .foreign
            .iter()
            .any(|foreign| foreign.package == "third.pkg"),
        "the fixture must put third.pkg.Deep in the model: {:?}",
        model.foreign
    );
    let source = super::generate_with(&local, &model)
        .expect("generation succeeds")
        .source;
    assert!(!source.contains("from './third.pkg"), "got:\n{source}");
    assert!(
        source.contains("Holds {@link other_pkg.Thing}, which holds `third.pkg.Deep`."),
        "got:\n{source}"
    );
}

/// A foreign constant that the foreign module does not emit (a `bytes`
/// constant) is a code span, as a local one is. No typl source reaches a
/// foreign constant through a type reference; the fixture is built by hand
/// to put one in the model's foreign declarations, next to a string constant
/// the foreign module does emit.
#[test]
fn tsdoc_link_to_a_foreign_constant_the_foreign_module_skips_is_a_code_span() {
    let constant = |name: &str, type_ref: &str, value: &str| {
        public_decl(
            name,
            v2::decl::Kind::ConstDef(v2::ConstDef {
                type_ref: Some(type_ref.to_string()),
                value: value.to_string(),
                regex: None,
            }),
        )
    };
    let other = package(
        "other.pkg",
        vec![
            constant("BLOB", "bytes", "00"),
            constant("GREETING", "string", "hello"),
        ],
    );
    let doc = "Not [other.pkg.BLOB], but [other.pkg.GREETING].";
    let holder = v2::StructDef {
        members: vec![
            field_member(named_field(
                "blob",
                1,
                "other.pkg.BLOB",
                false,
                init_value(false, None),
            )),
            field_member(named_field(
                "greeting",
                2,
                "other.pkg.GREETING",
                false,
                init_value(false, None),
            )),
        ],
        fixed_layout: false,
    };
    let local = package(
        "veh.common",
        vec![v2::Decl {
            doc: doc.to_string(),
            links: vec![
                doc_link(doc, "[other.pkg.BLOB]", "other.pkg.BLOB"),
                doc_link(doc, "[other.pkg.GREETING]", "other.pkg.GREETING"),
            ],
            ..public_decl("Holder", v2::decl::Kind::StructDef(holder))
        }],
    );
    let model = ridl_ir::codegen::lower(&local, &[&other]);
    let in_model = |name: &str| {
        model.foreign.iter().any(|foreign| {
            foreign
                .declaration
                .as_ref()
                .and_then(|decl| decl.name.as_ref())
                .is_some_and(|spelled| spelled.declared == name)
        })
    };
    assert!(
        in_model("BLOB") && in_model("GREETING"),
        "the fixture must put both constants in the model: {:?}",
        model.foreign
    );
    let source = super::generate_with(&local, &model)
        .expect("generation succeeds")
        .source;
    assert!(
        source.contains("Not `other.pkg.BLOB`, but {@link other_pkg.GREETING}."),
        "got:\n{source}"
    );
}

/// Two packages declare a scalar of the same name with different backings, a
/// float in `a.pkg` and a 64-bit integer in `b.pkg`. Each constant takes the
/// backing of the package its type names.
#[test]
fn a_foreign_constant_takes_the_backing_of_its_own_package() {
    let b_speed = v2::Decl {
        name: "Speed".to_string(),
        ..odometer_decl()
    };
    let a = package("a.pkg", vec![speed_decl()]);
    let b = package("b.pkg", vec![b_speed]);
    let local = package(
        "veh.common",
        vec![
            foreign_typed_const("FROM_A", "a.pkg.Speed", "50.5"),
            foreign_typed_const("FROM_B", "b.pkg.Speed", "7"),
        ],
    );
    let model = ridl_ir::codegen::lower(&local, &[&a, &b]);
    let source = super::generate_with(&local, &model)
        .expect("generation succeeds")
        .source;
    assert!(
        source.contains("export const FROM_A = 50.5;"),
        "got:\n{source}"
    );
    assert!(
        source.contains("export const FROM_B = 7n;"),
        "got:\n{source}"
    );
}

/// A doc link to a constant of another package, typed by a scalar, renders as
/// a link: the rule that decides whether the foreign module emits the
/// constant agrees with `emit_const`.
#[test]
fn tsdoc_link_to_a_foreign_constant_typed_by_a_scalar_is_a_link() {
    let other = package(
        "other.pkg",
        vec![
            speed_decl(),
            foreign_typed_const("LIMIT", "other.pkg.Speed", "50.5"),
        ],
    );
    let doc = "Bounded by [other.pkg.LIMIT].";
    let holder = v2::StructDef {
        members: vec![field_member(named_field(
            "limit",
            1,
            "other.pkg.LIMIT",
            false,
            init_value(false, None),
        ))],
        fixed_layout: false,
    };
    let local = package(
        "veh.common",
        vec![v2::Decl {
            doc: doc.to_string(),
            links: vec![doc_link(doc, "[other.pkg.LIMIT]", "other.pkg.LIMIT")],
            ..public_decl("Holder", v2::decl::Kind::StructDef(holder))
        }],
    );
    let model = ridl_ir::codegen::lower(&local, &[&other]);
    let source = super::generate_with(&local, &model)
        .expect("generation succeeds")
        .source;
    assert!(
        source.contains("Bounded by {@link other_pkg.LIMIT}."),
        "got:\n{source}"
    );
}

/// The packages of the contract tests: `other.pkg` declares a public `Thing`
/// and a ranged scalar `Speed`; `veh.common` holds a field of each type, and
/// a doc that links `Thing`.
fn contract_packages() -> (v2::Package, v2::Package) {
    let (local, mut other) = foreign_link_packages();
    other.decls.push(speed_decl());
    let mut local = local;
    if let Some(v2::decl::Kind::StructDef(holder)) = local.decls[0].kind.as_mut() {
        holder.members.push(field_member(named_field(
            "speed",
            2,
            "other.pkg.Speed",
            false,
            init_value(true, None),
        )));
    }
    (local, other)
}

/// The one file `Backend::generate` writes for `request`.
fn contract_source(raw: ridl_ir::codegen::RawIr<'_>, request: &v1::CodegenRequest) -> String {
    use ridl_ir::codegen::Backend as _;

    let response = crate::Backend::new(raw).generate(request);
    assert!(
        response.diagnostics.is_empty(),
        "{:?}",
        response.diagnostics
    );
    response
        .files
        .iter()
        .find_map(|file| match &file.content {
            Some(v1::generated_file::Content::Text(text)) => Some(text.clone()),
            _ => None,
        })
        .expect("the backend writes one text file")
}

/// What `ridl build --emit typescript` relies on: through the backend
/// contract, a foreign link resolves and a field of a foreign type carries
/// that type's rules. The request's model is lowered with the other package
/// while the raw IR holds none, so a backend that lowered the raw IR itself
/// would render a code span and no rule.
#[test]
fn the_contract_reads_the_doc_comments_from_the_request_model() {
    let (local, other) = contract_packages();
    let request = v1::CodegenRequest {
        model: Some(ridl_ir::codegen::lower(&local, &[&other])),
        artifact_base: "veh.common".to_string(),
        ..Default::default()
    };
    let raw = ridl_ir::codegen::RawIr {
        package: &local,
        others: &[],
    };
    let source = contract_source(raw, &request);
    assert!(
        source.contains("Wraps {@link other_pkg.Thing}"),
        "got:\n{source}"
    );
    assert!(
        source.contains(" * - range 0.0 ..= 250.0\n"),
        "got:\n{source}"
    );
}

/// A request with no model is lowered from the raw IR with the other
/// packages, so the foreign link and the foreign type's rules are there as
/// well.
#[test]
fn the_contract_lowers_a_request_without_a_model_with_the_other_packages() {
    let (local, other) = contract_packages();
    let request = v1::CodegenRequest {
        model: None,
        artifact_base: "veh.common".to_string(),
        ..Default::default()
    };
    let others = [&other];
    let raw = ridl_ir::codegen::RawIr {
        package: &local,
        others: &others,
    };
    let source = contract_source(raw, &request);
    assert!(
        source.contains("Wraps {@link other_pkg.Thing}"),
        "got:\n{source}"
    );
    assert!(
        source.contains(" * - range 0.0 ..= 250.0\n"),
        "got:\n{source}"
    );
}

/// The backend takes the option `codec` with the value `true` or `false`, and
/// refuses another value and another key.
#[test]
fn the_codec_option_is_accepted_and_other_keys_are_refused() {
    use ridl_ir::codegen::Backend as _;

    let (local, _) = contract_packages();
    let generate = |key: &str, value: &str| {
        let request = v1::CodegenRequest {
            model: Some(ridl_ir::codegen::lower(&local, &[])),
            artifact_base: "veh.common".to_string(),
            options: vec![v1::BackendOption {
                key: key.to_string(),
                value: value.to_string(),
            }],
            ..Default::default()
        };
        let raw = ridl_ir::codegen::RawIr {
            package: &local,
            others: &[],
        };
        crate::Backend::new(raw).generate(&request)
    };
    let response = generate("codec", "false");
    assert!(
        response.diagnostics.is_empty(),
        "{:?}",
        response.diagnostics
    );
    let names: Vec<&str> = response
        .files
        .iter()
        .map(|file| file.path.as_str())
        .collect();
    assert_eq!(names, ["veh.common.ts"]);
    for (key, value, message) in [
        (
            "codec",
            "yes",
            "`codec` is `yes`; the value is `true` or `false`",
        ),
        (
            "wasm",
            "true",
            "the typescript backend takes the option `codec`; `wasm` is not one it knows",
        ),
    ] {
        let response = generate(key, value);
        assert!(response.files.is_empty(), "{key}");
        let messages: Vec<&str> = response
            .diagnostics
            .iter()
            .map(|diagnostic| diagnostic.message.as_str())
            .collect();
        assert_eq!(messages, [message]);
    }
}

/// With `codec = true` the backend writes `<base>.codec.ts` after
/// `<base>.ts`, under the same generated marker and header, then
/// `/* eslint-disable */`; with `codec = false` it writes `<base>.ts` alone.
/// The package is the Rust backend's `interaction_face.ridl` fixture,
/// compiled as one file.
#[test]
fn the_codec_option_writes_a_second_file() {
    use ridl_ir::codegen::Backend as _;

    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../ridl-backend-rust/tests/fixtures/interaction_face.ridl");
    let text = std::fs::read_to_string(&path).expect("read interaction_face.ridl");
    let package = ridlc::compile(&path.display().to_string(), &text).package;
    let generate = |value: &str| {
        let request = v1::CodegenRequest {
            model: Some(ridl_ir::codegen::lower(&package, &[])),
            artifact_base: "face.demo".to_string(),
            generated_marker: ridl_ir::codegen::generated_marker(Some("face.demo")),
            header: "Copyright: the example.\nLicense: none.".to_string(),
            options: vec![v1::BackendOption {
                key: "codec".to_string(),
                value: value.to_string(),
            }],
            ..Default::default()
        };
        let raw = ridl_ir::codegen::RawIr {
            package: &package,
            others: &[],
        };
        crate::Backend::new(raw).generate(&request)
    };
    let response = generate("true");
    assert!(
        response.diagnostics.is_empty(),
        "{:?}",
        response.diagnostics
    );
    let names: Vec<&str> = response
        .files
        .iter()
        .map(|file| file.path.as_str())
        .collect();
    assert_eq!(names, ["face.demo.ts", "face.demo.codec.ts"]);
    let Some(v1::generated_file::Content::Text(codec)) = &response.files[1].content else {
        panic!("the codec file is text");
    };
    let marker = ridl_ir::codegen::generated_marker(Some("face.demo"));
    let preamble = ridl_ir::codegen::comment_preamble(
        &marker,
        "Copyright: the example.\nLicense: none.",
        "//",
    );
    assert!(
        preamble.starts_with(&format!("// {marker}\n"))
            && preamble.contains("// Copyright: the example.\n// License: none.\n"),
        "the preamble is the marker then the header: {preamble}"
    );
    assert!(
        codec.starts_with(&format!("{preamble}/* eslint-disable */\n\nimport ")),
        "got:\n{codec}"
    );
    assert!(codec.contains("export const Cabin = {"), "got:\n{codec}");
    let names: Vec<String> = generate("false")
        .files
        .into_iter()
        .map(|file| file.path)
        .collect();
    assert_eq!(names, ["face.demo.ts"]);
}

/// A target whose name begins with the name of another declaration resolves
/// to its own declaration: `[SpeedLimit]` is not `Speed`.
#[test]
fn tsdoc_link_to_a_name_that_extends_another_resolves_to_its_own_declaration() {
    let doc = "Capped by [SpeedLimit].";
    let source = ts_for(vec![
        speed_decl(),
        public_decl(
            "SpeedLimit",
            unit_type("km/h", "0.0", "250.0", "0.5", "0.0"),
        ),
        v2::Decl {
            doc: doc.to_string(),
            links: vec![doc_link(doc, "[SpeedLimit]", "veh.common.SpeedLimit")],
            ..public_decl("Cap", unit_type("km/h", "0.0", "250.0", "0.5", "0.0"))
        },
    ]);
    assert!(
        source.contains(" * Capped by {@link SpeedLimit}.\n"),
        "got:\n{source}"
    );
}

/// A link that overlaps a link already replaced leaves the text that
/// replacement wrote.
#[test]
fn tsdoc_link_overlapping_a_replaced_link_is_skipped() {
    let doc = "see [A.B] now";
    let link = |offset, len, target: &str| v2::DocLink {
        text: "X".to_string(),
        offset,
        len,
        target: target.to_string(),
    };
    let source = ts_for(vec![v2::Decl {
        doc: doc.to_string(),
        links: vec![
            link(4, 5, "veh.common.Whole"),
            link(6, 3, "veh.common.Tail"),
        ],
        ..speed_decl()
    }]);
    assert!(
        source.contains(" * see [A`veh.common.Tail` now\n"),
        "got:\n{source}"
    );
}

/// The comment blocks of `source`: each run of lines from a `/**` to the
/// line that closes it.
fn comment_blocks(source: &str) -> Vec<String> {
    let mut blocks = Vec::new();
    let mut open: Option<String> = None;
    for line in source.lines() {
        let trimmed = line.trim_start();
        if open.is_none() && trimmed.starts_with("/**") {
            open = Some(String::new());
        }
        if let Some(block) = open.as_mut() {
            block.push_str(line);
            block.push('\n');
            // A block closes on its own line, or on its only line.
            if trimmed.ends_with("*/") {
                blocks.extend(open.take());
            }
        }
    }
    assert!(open.is_none(), "a comment block is not closed:\n{source}");
    blocks
}

/// A pattern rule whose regex holds `*/` is escaped like the doc body: each
/// comment block holds exactly one `*/`, the one that closes it.
#[test]
fn pattern_rule_with_comment_close_is_escaped() {
    let source = ts_for(vec![string_type("Code", "/a*/b/")]);
    assert!(source.contains("a*\\/b"), "got:\n{source}");
    let blocks = comment_blocks(&source);
    assert!(!blocks.is_empty(), "got:\n{source}");
    for block in blocks {
        assert_eq!(block.matches("*/").count(), 1, "got:\n{block}");
        assert!(block.trim_end().ends_with("*/"), "got:\n{block}");
    }
}

/// No generated doc comment of any snapshot fixture carries an issue
/// reference (`#` and a digit, or `driftsys/ridl`) or a URL. The snapshot
/// files are read rather than the fixtures regenerated, so a new snapshot
/// test is covered without editing this one. No fixture doc text written by
/// a user contains a URL.
#[test]
fn ts_docs_carry_no_issue_reference() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/snapshots");
    let mut read = 0usize;
    for entry in std::fs::read_dir(&dir).expect("the snapshot directory is readable") {
        let path = entry.expect("a directory entry").path();
        if path.extension().is_none_or(|ext| ext != "snap") {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("the snapshot is readable");
        // The insta header is the snapshot file's metadata, not output.
        let body = text.splitn(3, "---\n").nth(2).unwrap_or_default();
        for line in body.lines() {
            let trimmed = line.trim_start();
            if !(trimmed.starts_with("/*") || trimmed.starts_with('*') || trimmed.starts_with("//"))
            {
                continue;
            }
            let issue = trimmed
                .as_bytes()
                .windows(2)
                .any(|pair| pair[0] == b'#' && pair[1].is_ascii_digit());
            assert!(
                !issue && !trimmed.contains("driftsys/ridl") && !trimmed.contains("://"),
                "{}: a doc comment line carries an issue reference or a URL: {line}",
                path.display()
            );
        }
        read += 1;
    }
    assert!(read > 0, "no snapshot was read from {}", dir.display());
}

fn dtc_status_decl(open: bool) -> v2::Decl {
    public_decl(
        "DtcStatus",
        v2::decl::Kind::EnumDef(v2::EnumDef {
            values: vec![enum_value("INACTIVE", 0), enum_value("ACTIVE", 1)],
            reserved: Vec::new(),
            open,
        }),
    )
}

#[test]
fn an_open_enum_emits_a_value_type_with_an_unknown_case() {
    let source = ts_for(vec![dtc_status_decl(true)]);
    assert!(
        source.contains("export type DtcStatusValue = DtcStatus | { readonly unknown: number };"),
        "an open enum must emit its value type, got:\n{source}"
    );
    insta::assert_snapshot!(source);
}

#[test]
fn a_strict_enum_emits_no_value_type() {
    let source = ts_for(vec![dtc_status_decl(false)]);
    assert!(
        !source.contains("DtcStatusValue"),
        "a strict enum must not emit a value type, got:\n{source}"
    );
}

#[test]
fn a_field_of_an_open_enum_is_typed_with_the_value_type() {
    let decls = vec![
        dtc_status_decl(true),
        public_decl(
            "Report",
            v2::decl::Kind::StructDef(v2::StructDef {
                members: vec![field_member(named_field(
                    "status",
                    1,
                    "DtcStatus",
                    false,
                    init_value(true, None),
                ))],
                fixed_layout: false,
            }),
        ),
    ];
    let source = ts_for(decls);
    assert!(
        source.contains("status: DtcStatusValue;"),
        "a field of an open enum must use the value type, got:\n{source}"
    );
}

/// A field typed with an open enum of an imported package is spelled with
/// that package's value type; a strict one keeps its plain name.
#[test]
fn a_field_of_a_foreign_open_enum_is_typed_with_the_foreign_value_type() {
    for (open, expected) in [
        (true, "status: other_pkg.DtcStatusValue;"),
        (false, "status: other_pkg.DtcStatus;"),
    ] {
        let other = package("other.pkg", vec![dtc_status_decl(open)]);
        let holder = v2::StructDef {
            members: vec![field_member(named_field(
                "status",
                1,
                "other.pkg.DtcStatus",
                false,
                init_value(true, None),
            ))],
            fixed_layout: false,
        };
        let local = package(
            "veh.common",
            vec![public_decl("Holder", v2::decl::Kind::StructDef(holder))],
        );
        let model = ridl_ir::codegen::lower(&local, &[&other]);
        let source = super::generate_with(&local, &model)
            .expect("generation succeeds")
            .source;
        assert!(source.contains(expected), "open {open}, got:\n{source}");
    }
}

#[test]
fn an_open_enumset_adds_the_unknown_bits_function() {
    let decls = vec![public_decl(
        "Flags",
        v2::decl::Kind::EnumSetDef(v2::EnumSetDef {
            backing_enum: None,
            bits: vec![enum_value("A", 0), enum_value("B", 1)],
            width: v2::IntWidth::U8 as i32,
            open: true,
        }),
    )];
    let source = ts_for(decls);
    assert!(
        source.contains("unknownBits(value: Flags): Flags {"),
        "an open enumset must emit unknownBits, got:\n{source}"
    );
    insta::assert_snapshot!(source);
}

#[test]
fn an_open_wide_enumset_keeps_the_bigint_form() {
    let decls = vec![public_decl(
        "WideFlags",
        v2::decl::Kind::EnumSetDef(v2::EnumSetDef {
            backing_enum: None,
            bits: vec![enum_value("LOW", 0), enum_value("TOP", 63)],
            width: v2::IntWidth::I64 as i32,
            open: true,
        }),
    )];
    let source = ts_for(decls);
    assert!(
        source.contains("unknownBits(value: WideFlags): WideFlags {"),
        "an open enumset must emit unknownBits, got:\n{source}"
    );
    insta::assert_snapshot!(source);
}

#[test]
fn an_empty_open_enum_inits_to_unknown_zero_and_so_does_a_struct_holding_it() {
    let decls = vec![
        public_decl(
            "Empty",
            v2::decl::Kind::EnumDef(v2::EnumDef {
                values: Vec::new(),
                reserved: Vec::new(),
                open: true,
            }),
        ),
        public_decl(
            "Holder",
            v2::decl::Kind::StructDef(v2::StructDef {
                members: vec![field_member(named_field(
                    "value",
                    1,
                    "Empty",
                    false,
                    init_value(true, None),
                ))],
                fixed_layout: false,
            }),
        ),
    ];
    let source = ts_for(decls);
    assert!(
        source.contains("export function initEmpty(): EmptyValue {\n  return { unknown: 0 };\n}"),
        "got:\n{source}"
    );
    assert!(
        source.contains("export function initHolder(): Holder {"),
        "got:\n{source}"
    );
    insta::assert_snapshot!(source);
}

/// Numeric constructors cover each backing, open bound and visibility.
#[test]
fn numeric_constructors() {
    use v2::type_def::Width;
    let cases = [
        (
            "integer_range",
            v2::PrimitiveType::Integer,
            Some(Width::IntWidth(v2::IntWidth::I16 as i32)),
            Some("-10"),
            Some("20"),
            false,
        ),
        (
            "integer_number_min",
            v2::PrimitiveType::Integer,
            Some(Width::IntWidth(v2::IntWidth::I16 as i32)),
            Some("-10"),
            None,
            false,
        ),
        (
            "integer_min",
            v2::PrimitiveType::Integer,
            Some(Width::IntWidth(v2::IntWidth::I64 as i32)),
            Some("-10"),
            None,
            false,
        ),
        (
            "integer_max",
            v2::PrimitiveType::Integer,
            Some(Width::IntWidth(v2::IntWidth::U8 as i32)),
            None,
            Some("20"),
            false,
        ),
        (
            "integer_bigint_max",
            v2::PrimitiveType::Integer,
            Some(Width::IntWidth(v2::IntWidth::I64 as i32)),
            Some("0"),
            Some("9223372036854775807"),
            false,
        ),
        (
            "integer_bigint_range",
            v2::PrimitiveType::Integer,
            Some(Width::IntWidth(v2::IntWidth::I64 as i32)),
            Some("-9007199254740993"),
            Some("9007199254740993"),
            false,
        ),
        (
            "float64_range",
            v2::PrimitiveType::Float,
            Some(Width::FloatWidth(v2::FloatWidth::F64 as i32)),
            Some("-1.5"),
            Some("2.5"),
            false,
        ),
        (
            "float32_range",
            v2::PrimitiveType::Float,
            Some(Width::FloatWidth(v2::FloatWidth::F32 as i32)),
            Some("-1"),
            Some("2"),
            false,
        ),
        (
            "float_min",
            v2::PrimitiveType::Float,
            None,
            Some("-1"),
            None,
            false,
        ),
        (
            "float_max",
            v2::PrimitiveType::Float,
            None,
            None,
            Some("2"),
            false,
        ),
        (
            "integer_unconstrained",
            v2::PrimitiveType::Integer,
            None,
            None,
            None,
            false,
        ),
        (
            "integer_bigint_unconstrained",
            v2::PrimitiveType::Integer,
            Some(Width::IntWidth(v2::IntWidth::I64 as i32)),
            None,
            None,
            false,
        ),
        (
            "integer_unsigned_bigint_unconstrained",
            v2::PrimitiveType::Integer,
            Some(Width::IntWidth(v2::IntWidth::U64 as i32)),
            None,
            None,
            false,
        ),
        (
            "integer_bigint_open_max",
            v2::PrimitiveType::Integer,
            Some(Width::IntWidth(v2::IntWidth::I64 as i32)),
            None,
            Some("20"),
            false,
        ),
        (
            "float_unconstrained",
            v2::PrimitiveType::Float,
            None,
            None,
            None,
            false,
        ),
        (
            "internal_range",
            v2::PrimitiveType::Integer,
            None,
            Some("0"),
            Some("10"),
            true,
        ),
        (
            "boolean_unconstrained",
            v2::PrimitiveType::Boolean,
            None,
            None,
            None,
            false,
        ),
    ];
    for (snapshot, prim, width, min, max, internal) in cases {
        let mut kind = primitive_type(prim, init_value(false, None), width);
        if let v2::decl::Kind::TypeDef(td) = &mut kind {
            td.constraint = (min.is_some() || max.is_some()).then(|| constraint(min, max, None));
        }
        let mut decl = public_decl("Value", kind);
        if internal {
            decl.visibility = v2::Visibility::Internal as i32;
        }
        let source = generate(&package("test.ctor", vec![decl])).unwrap().source;
        // An `internal` scalar has no constructor, so it needs no import either.
        assert_eq!(
            source.contains("function makeValue(value:"),
            !internal,
            "{source}"
        );
        let checked = prim == v2::PrimitiveType::Integer || min.is_some() || max.is_some();
        assert_eq!(
            source.contains("import * as $rt from '@driftsys/ridl-runtime';"),
            checked && !internal
        );
        assert_eq!(
            source.contains("function makeValueUnchecked"),
            checked && !internal
        );
        if internal {
            assert!(!source.contains("export "));
        }
        insta::assert_snapshot!(snapshot, source);
    }
}

/// A declaration may spell any name the runtime package exports, because the
/// module reaches the runtime only through the `$rt` namespace import, and `$`
/// cannot occur in a RIDL name.
#[test]
fn a_declaration_may_take_a_runtime_name() {
    let names = [
        "ConstraintError",
        "codePointLength",
        "isWellFormedString",
        "offFloatPoints",
        "offFloatStep",
    ];
    let mut decls: Vec<v2::Decl> = names
        .iter()
        .map(|name| {
            public_decl(
                name,
                primitive_type(v2::PrimitiveType::Float, init_value(false, None), None),
            )
        })
        .collect();
    // The declarations above have no check. These three emit every runtime
    // helper that a check calls.
    decls.push(text_decl(
        "Word",
        v2::PrimitiveType::String,
        (Some(1), Some(4)),
        None,
    ));
    for (name, min, max, step) in [
        ("Never", None, None, "0"),
        ("Lattice", Some("-1.0"), Some("2.0"), "0.1"),
    ] {
        let mut kind = primitive_type(v2::PrimitiveType::Float, init_value(false, None), None);
        if let v2::decl::Kind::TypeDef(td) = &mut kind {
            td.constraint = Some(constraint(min, max, Some(step)));
        }
        decls.push(public_decl(name, kind));
    }
    let source = ts_for(decls);
    assert!(
        source.contains("import * as $rt from '@driftsys/ridl-runtime';"),
        "{source}"
    );
    for name in names {
        assert!(source.contains(&format!("export type {name} ")), "{source}");
        assert!(
            source.contains(&format!("function make{name}(")),
            "{source}"
        );
    }
    assert!(source.contains("new $rt.ConstraintError('"), "{source}");
    // Every call of a runtime helper goes through the namespace.
    for helper in [
        "codePointLength",
        "isWellFormedString",
        "offFloatStep",
        "offFloatPoints",
    ] {
        for (at, _) in source.match_indices(&format!("{helper}(")) {
            assert!(
                source[..at].ends_with("$rt.") || source[..at].ends_with("function make"),
                "{helper} at {at}: {source}"
            );
        }
    }
    insta::assert_snapshot!(source);
}

/// A string or bytes declaration with a length bound and an optional pattern.
#[allow(deprecated)]
fn text_decl(
    name: &str,
    prim: v2::PrimitiveType,
    len: (Option<u64>, Option<u64>),
    pattern: Option<&str>,
) -> v2::Decl {
    let mut kind = primitive_type(prim, init_value(false, None), None);
    if let v2::decl::Kind::TypeDef(td) = &mut kind {
        let mut c = constraint(None, None, None);
        c.len_min = len.0;
        c.len_max = len.1;
        c.pattern = pattern.map(str::to_string);
        td.constraint = Some(c);
    }
    public_decl(name, kind)
}

#[test]
fn a_string_length_counts_code_points() {
    let decl = text_decl("Word", v2::PrimitiveType::String, (Some(1), Some(4)), None);
    let source = ts_for(vec![decl]);
    assert!(
        source.contains("$rt.codePointLength(value) < 1"),
        "{source}"
    );
    assert!(
        source.contains("$rt.codePointLength(value) > 4"),
        "{source}"
    );
    assert!(!source.contains("value.length"), "{source}");
    insta::assert_snapshot!(source);
}

#[test]
fn a_bytes_length_counts_bytes() {
    let decl = text_decl("Blob", v2::PrimitiveType::Bytes, (Some(2), Some(4)), None);
    let source = ts_for(vec![decl]);
    assert!(source.contains("value.length < 2"), "{source}");
    assert!(source.contains("value.length > 4"), "{source}");
    assert!(!source.contains("codePointLength"), "{source}");
    insta::assert_snapshot!(source);
}

#[test]
fn a_zero_minimum_and_an_unreachable_maximum_emit_no_length_comparison() {
    let decl = text_decl(
        "Open",
        v2::PrimitiveType::String,
        (Some(0), Some(u64::MAX)),
        None,
    );
    let source = ts_for(vec![decl]);
    assert!(!source.contains("codePointLength"), "{source}");
    assert!(source.contains("function makeOpen("), "{source}");
    assert!(source.contains("function makeOpenUnchecked("), "{source}");
    assert!(
        source.contains("import * as $rt from '@driftsys/ridl-runtime';"),
        "{source}"
    );
    insta::assert_snapshot!(source);
}

#[test]
fn a_string_scalar_checks_well_formedness_before_length_and_pattern() {
    let decl = text_decl(
        "Code",
        v2::PrimitiveType::String,
        (Some(1), Some(8)),
        Some("/^[a-z]+$/"),
    );
    let source = ts_for(vec![decl]);
    let utf8 = source
        .find("if (!$rt.isWellFormedString(value)) {")
        .unwrap_or_else(|| panic!("the well-formedness check:\n{source}"));
    assert!(
        source.contains("new $rt.ConstraintError('utf8', 'veh.common.Code', value, "),
        "{source}"
    );
    let min = source.find("$rt.codePointLength(value) < 1").expect("min");
    let pattern = source.find("test(value)").expect("pattern");
    assert!(utf8 < min && min < pattern, "{source}");
    insta::assert_snapshot!(source);
}

#[test]
fn a_bytes_scalar_has_no_well_formedness_check() {
    let decl = text_decl("Blob", v2::PrimitiveType::Bytes, (Some(2), Some(4)), None);
    let source = ts_for(vec![decl]);
    assert!(!source.contains("isWellFormedString"), "{source}");
}

#[test]
fn an_unconstrained_string_scalar_checks_well_formedness() {
    let decl = public_decl(
        "Free",
        primitive_type(v2::PrimitiveType::String, init_value(false, None), None),
    );
    let source = ts_for(vec![decl]);
    assert!(source.contains("$rt.isWellFormedString(value)"), "{source}");
    assert!(source.contains("function makeFreeUnchecked("), "{source}");
}

#[test]
fn a_pattern_is_checked_after_the_length_with_a_module_level_regexp() {
    let decl = text_decl(
        "Code",
        v2::PrimitiveType::String,
        (Some(1), Some(8)),
        Some("/^\\d+'x$/"),
    );
    let source = ts_for(vec![decl]);
    let regexp = source
        .find("const __ridlPatternCode = new globalThis.RegExp('^\\\\d+\\'x$');")
        .unwrap_or_else(|| panic!("the pattern is built once at module level:\n{source}"));
    let function = source.find("function makeCode(").expect("the constructor");
    assert!(regexp < function, "{source}");
    let max = source.find("$rt.codePointLength(value) > 8").expect("max");
    let pattern = source
        .find("!__ridlPatternCode.test(value)")
        .expect("pattern");
    assert!(max < pattern, "the length is checked first:\n{source}");
    assert_eq!(source.matches("RegExp(").count(), 1, "{source}");
    assert!(!source.contains("/u'"), "no unicode flag:\n{source}");
    insta::assert_snapshot!(source);
}

#[test]
fn a_pattern_on_bytes_is_not_emitted() {
    let decl = text_decl(
        "Blob",
        v2::PrimitiveType::Bytes,
        (None, Some(4)),
        Some("/x/"),
    );
    let source = ts_for(vec![decl]);
    assert!(!source.contains("RegExp"), "{source}");
    assert!(source.contains("value.length > 4"), "{source}");
}

#[test]
fn an_internal_string_constructor_is_not_exported() {
    let mut decl = text_decl(
        "Hidden",
        v2::PrimitiveType::String,
        (None, Some(4)),
        Some("/x/"),
    );
    decl.visibility = v2::Visibility::Internal as i32;
    let source = ts_for(vec![decl]);
    assert!(!source.contains("export"), "{source}");
    // A module-local constructor that nothing calls fails `noUnusedLocals`, and
    // the codec module cannot import it, so an `internal` scalar has none.
    assert!(!source.contains("make"), "{source}");
    assert!(!source.contains("ridl-runtime"), "{source}");
    insta::assert_snapshot!(source);
}

#[test]
fn a_step_is_checked_after_the_range() {
    use v2::type_def::Width;
    let i32_width = Some(Width::IntWidth(v2::IntWidth::I32 as i32));
    let i64_width = Some(Width::IntWidth(v2::IntWidth::I64 as i32));
    let u64_width = Some(Width::IntWidth(v2::IntWidth::U64 as i32));
    let f32_width = Some(Width::FloatWidth(v2::FloatWidth::F32 as i32));
    let f64_width = Some(Width::FloatWidth(v2::FloatWidth::F64 as i32));
    let cases = [
        // (snapshot, primitive, width, min, max, step, helper)
        (
            "step_integer_number",
            v2::PrimitiveType::Integer,
            i32_width,
            Some("-10"),
            Some("20"),
            "5",
            None,
        ),
        (
            "step_integer_number_origin_zero",
            v2::PrimitiveType::Integer,
            i32_width,
            None,
            Some("20"),
            "5",
            None,
        ),
        (
            "step_integer_number_beyond_safe",
            v2::PrimitiveType::Integer,
            i32_width,
            Some("0"),
            Some("20"),
            "100000000000000000000",
            None,
        ),
        (
            "step_integer_bigint",
            v2::PrimitiveType::Integer,
            i64_width,
            Some("-10"),
            Some("20"),
            "5",
            None,
        ),
        (
            "step_integer_unsigned_bigint",
            v2::PrimitiveType::Integer,
            u64_width,
            None,
            None,
            "3",
            None,
        ),
        (
            "step_float_f64",
            v2::PrimitiveType::Float,
            f64_width,
            Some("-1.0"),
            Some("2.0"),
            "0.1",
            Some("offFloatStep"),
        ),
        (
            "step_float_f32",
            v2::PrimitiveType::Float,
            f32_width,
            Some("-1.0"),
            Some("2.0"),
            "0.1",
            Some("offFloatStep"),
        ),
        (
            "step_float_finer_than_binary64",
            v2::PrimitiveType::Float,
            f64_width,
            None,
            None,
            "1e-400",
            None,
        ),
        (
            "step_float_finer_than_binary32",
            v2::PrimitiveType::Float,
            f32_width,
            None,
            None,
            "1e-400",
            None,
        ),
        (
            "step_float_beyond_binary64",
            v2::PrimitiveType::Float,
            f64_width,
            Some("0"),
            None,
            "1e400",
            Some("offFloatPoints"),
        ),
    ];
    for (snapshot, prim, width, min, max, step, helper) in cases {
        let mut kind = primitive_type(prim, init_value(false, None), width);
        if let v2::decl::Kind::TypeDef(td) = &mut kind {
            td.constraint = Some(constraint(min, max, Some(step)));
        }
        let source = generate(&package("test.ctor", vec![public_decl("Value", kind)]))
            .unwrap()
            .source;
        assert!(
            source.contains("throw new $rt.ConstraintError('step'"),
            "{source}"
        );
        assert!(source.contains("function makeValueUnchecked"), "{source}");
        let range_at = source.find("$rt.ConstraintError('range'");
        let step_at = source.find("$rt.ConstraintError('step'").unwrap();
        assert!(
            range_at.is_none_or(|range_at| range_at < step_at),
            "{source}"
        );
        assert_eq!(
            source.lines().next().unwrap(),
            "import * as $rt from '@driftsys/ridl-runtime';"
        );
        if let Some(helper) = helper {
            assert!(source.contains(&format!("$rt.{helper}(")), "{source}");
        }
        insta::assert_snapshot!(snapshot, source);
    }
}

#[test]
fn an_unusable_float_step_refuses_every_value() {
    let mut kind = primitive_type(v2::PrimitiveType::Float, init_value(false, None), None);
    if let v2::decl::Kind::TypeDef(td) = &mut kind {
        td.constraint = Some(constraint(None, None, Some("0")));
    }
    let source = generate(&package("test.ctor", vec![public_decl("Value", kind)]))
        .unwrap()
        .source;
    assert!(
        source.contains("$rt.offFloatPoints(value, false, [])"),
        "{source}"
    );
}

#[test]
fn an_integer_step_that_is_not_a_positive_integer_has_no_check() {
    for step in ["0", "-5", "2.5"] {
        let mut kind = primitive_type(
            v2::PrimitiveType::Integer,
            init_value(false, None),
            Some(v2::type_def::Width::IntWidth(v2::IntWidth::I32 as i32)),
        );
        if let v2::decl::Kind::TypeDef(td) = &mut kind {
            td.constraint = Some(constraint(None, None, Some(step)));
        }
        let source = generate(&package("test.ctor", vec![public_decl("Value", kind)]))
            .unwrap()
            .source;
        assert!(
            !source.contains("$rt.ConstraintError('step'"),
            "{step}: {source}"
        );
    }
}

#[test]
fn scalar_constructor_name_collisions_are_refused() {
    let decl = |name| {
        public_decl(
            name,
            primitive_type(v2::PrimitiveType::Integer, init_value(false, None), None),
        )
    };
    for names in [["Value", "ValueUnchecked"], ["ValueUnchecked", "Value"]] {
        let error =
            generate(&package("test.ctor", names.into_iter().map(decl).collect())).unwrap_err();
        let GenerateError::Unrepresentable(message) = error;
        for source in [
            "test.ctor.Value",
            "test.ctor.ValueUnchecked",
            "makeValueUnchecked",
        ] {
            assert!(message.contains(source), "{message}");
        }
    }
}

#[test]
fn the_model_and_the_ir_agree_on_which_string_scalars_have_an_unchecked_constructor() {
    let scalar = v1::Scalar {
        class: v1::ScalarClass::String as i32,
        ..Default::default()
    };
    assert!(crate::scalar_has_unchecked(&scalar));
    let decl = public_decl(
        "Free",
        primitive_type(v2::PrimitiveType::String, init_value(false, None), None),
    );
    assert!(ts_for(vec![decl]).contains("function makeFreeUnchecked("));
}

#[test]
fn match_clauses_emit_two_whole_value_regexes_and_checks_in_order() {
    let mut d = text_decl("Code", v2::PrimitiveType::String, (Some(0), Some(8)), None);
    let Some(v2::decl::Kind::TypeDef(td)) = d.kind.as_mut() else {
        panic!("scalar")
    };
    td.constraint.as_mut().unwrap().matches = vec![
        v2::Match {
            pattern: Some("/first/".into()),
            pattern_const: None,
        },
        v2::Match {
            pattern: Some("/second/".into()),
            pattern_const: Some("P".into()),
        },
    ];
    let source = ts_for(vec![d]);
    assert!(
        source.contains("const __ridlPatternCode_0 = new globalThis.RegExp('^(?:first)$', 'u');"),
        "{source}"
    );
    assert!(
        source.contains("const __ridlPatternCode_1 = new globalThis.RegExp('^(?:second)$', 'u');"),
        "{source}"
    );
    assert!(
        source.find("!__ridlPatternCode_0.test(value)").unwrap()
            < source.find("!__ridlPatternCode_1.test(value)").unwrap()
    );
    assert!(
        source.contains("value, '/first/'") && source.contains("value, '/second/'"),
        "{source}"
    );
}

#[test]
fn match_clause_dot_is_normalised_in_the_emitted_regexp() {
    let mut d = text_decl("Dot", v2::PrimitiveType::String, (Some(0), Some(8)), None);
    let Some(v2::decl::Kind::TypeDef(td)) = d.kind.as_mut() else {
        panic!("scalar")
    };
    td.constraint.as_mut().unwrap().matches = vec![v2::Match {
        pattern: Some("/a.b/".into()),
        pattern_const: None,
    }];
    let source = ts_for(vec![d]);
    assert!(
        source.contains(
            r"const __ridlPatternDot_0 = new globalThis.RegExp('^(?:a[^\\n\\r]b)$', 'u');"
        ),
        "{source}"
    );
}

#[test]
fn match_clauses_legacy_ir_emits_the_original_search() {
    let source = ts_for(vec![text_decl(
        "Code",
        v2::PrimitiveType::String,
        (Some(0), Some(8)),
        Some("/a.b/"),
    )]);
    assert_eq!(
        source.matches("new globalThis.RegExp('a.b')").count(),
        1,
        "{source}"
    );
    assert!(!source.contains("(?:a.b)"), "{source}");
}

#[test]
fn match_clause_vin_uses_a_whole_value_unicode_regexp() {
    let mut decl = string_type("Vin", "/[A-Z]{17}/");
    let Some(v2::decl::Kind::TypeDef(td)) = decl.kind.as_mut() else {
        panic!("string scalar")
    };
    td.constraint.as_mut().unwrap().matches = vec![v2::Match {
        pattern: Some("/[A-Z]{17}/".into()),
        pattern_const: None,
    }];
    let source = ts_for(vec![decl]);
    assert!(
        source.contains("new globalThis.RegExp('^(?:[A-Z]{17})$', 'u')"),
        "{source}"
    );
    assert!(source.contains("value, '/[A-Z]{17}/'"), "{source}");
}

/// A constant of the package `veh.common` typed by `reference`, a scalar of
/// another package.
fn foreign_typed_const(name: &str, reference: &str, value: &str) -> v2::Decl {
    public_decl(
        name,
        v2::decl::Kind::ConstDef(v2::ConstDef {
            type_ref: Some(reference.to_string()),
            value: value.to_string(),
            regex: None,
        }),
    )
}

/// A constant typed by a named scalar of another package is emitted when the
/// model holds the declaring package. Three scalars are declared there, and
/// each constant names a different one, so a lookup that takes the wrong
/// foreign declaration renders the wrong literal: a float (`Speed`), a 64-bit
/// integer (`Odometer`, a `bigint`) and a 16-bit integer (`Counter`, a
/// `number`).
#[test]
fn a_constant_typed_by_a_scalar_of_another_package_is_emitted() {
    let other = package(
        "other.pkg",
        vec![speed_decl(), odometer_decl(), counter_decl()],
    );
    let local = package(
        "veh.common",
        vec![
            foreign_typed_const("LIMIT", "other.pkg.Speed", "50.5"),
            foreign_typed_const("TOTAL", "other.pkg.Odometer", "9007199254740993"),
            foreign_typed_const("COUNT", "other.pkg.Counter", "7"),
        ],
    );
    let model = ridl_ir::codegen::lower(&local, &[&other]);
    let source = super::generate_with(&local, &model)
        .expect("generation succeeds")
        .source;
    assert!(
        source.contains("export const LIMIT = 50.5;"),
        "got:\n{source}"
    );
    assert!(
        source.contains("export const TOTAL = 9007199254740993n;"),
        "got:\n{source}"
    );
    assert!(source.contains("export const COUNT = 7;"), "got:\n{source}");
}

/// Without the package that declares the scalar, the model cannot resolve the
/// constant's type, so the constant is not emitted.
#[test]
fn a_constant_typed_by_a_scalar_of_a_package_not_given_is_not_emitted() {
    let local = package(
        "veh.common",
        vec![foreign_typed_const("LIMIT", "other.pkg.Speed", "50.5")],
    );
    let source = generate(&local).expect("generation succeeds").source;
    assert!(!source.contains("LIMIT"), "got:\n{source}");
}

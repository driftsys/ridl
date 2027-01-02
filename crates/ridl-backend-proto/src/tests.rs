use crate::{generate, generate_with};
use ridl_ir::v2;

// `compile_with_protox` and `compile_with_protox_and_siblings` live in
// `tests/support/mod.rs`, loaded here by path so the unit tests and
// `tests/corpus.rs` (an integration test, which cannot see this `#[cfg(test)]`
// module) share one definition rather than carrying two copies.
#[path = "../tests/support/mod.rs"]
mod support;
use support::{compile_with_protox, compile_with_protox_and_siblings};

fn package(name: &str) -> v2::Package {
    v2::Package {
        name: name.to_string(),
        ..Default::default()
    }
}

#[test]
fn an_empty_package_emits_a_valid_file_header() {
    let generated = generate(&package("veh.common")).expect("generate");
    assert_eq!(
        generated.proto_source,
        "syntax = \"proto3\";\n\npackage veh.common;\n"
    );
    compile_with_protox("veh.common.proto", &generated.proto_source);
}

#[test]
fn an_interface_emits_its_ordinal_table() {
    let package = v2::Package {
        name: "veh.cluster".to_string(),
        interfaces: vec![v2::Interface {
            name: "VehicleStatus".to_string(),
            interactions: vec![
                signal_decl("currentSpeed", 1),
                signal_decl("doorOpened", 2),
                reserved_decl(3),
                signal_decl("tyrePressure", 4),
            ],
            ..Default::default()
        }],
        ..Default::default()
    };

    let generated = generate(&package).expect("generate");

    assert!(
        generated.proto_source.contains(
            "enum VehicleStatusOrdinal {\n  \
         VEHICLE_STATUS_ORDINAL_UNSPECIFIED = 0;\n  \
         VEHICLE_STATUS_ORDINAL_CURRENT_SPEED = 1;\n  \
         VEHICLE_STATUS_ORDINAL_DOOR_OPENED = 2;\n  \
         reserved 3;\n  \
         VEHICLE_STATUS_ORDINAL_TYRE_PRESSURE = 4;\n}"
        ),
        "got:\n{}",
        generated.proto_source
    );

    compile_with_protox("veh.cluster.proto", &generated.proto_source);
}

#[test]
fn an_inline_service_shape_is_named_from_the_global_name() {
    // Interface.name is "" for an inline shape (ridl §14.5), so the enum takes
    // the service's global name instead.
    let package = v2::Package {
        name: "corpus.baseline".to_string(),
        services: vec![v2::Service {
            name: "corpus.baseline.Hvac".to_string(),
            shapes: vec![v2::ServiceShape {
                kind: Some(v2::service_shape::Kind::Inline(v2::Interface {
                    name: String::new(),
                    interactions: vec![signal_decl("cabinTemp", 1)],
                    ..Default::default()
                })),
            }],
            ..Default::default()
        }],
        ..Default::default()
    };

    let generated = generate(&package).expect("generate");

    assert!(
        generated
            .proto_source
            .contains("enum CorpusBaselineHvacOrdinal {"),
        "got:\n{}",
        generated.proto_source
    );
    assert!(
        generated
            .proto_source
            .contains("CORPUS_BASELINE_HVAC_ORDINAL_CABIN_TEMP = 1;"),
        "got:\n{}",
        generated.proto_source
    );

    compile_with_protox("corpus.baseline.proto", &generated.proto_source);
}

#[test]
fn an_ordinal_in_the_protobuf_reserved_span_is_refused() {
    // Field numbers 19,000 to 19,999 belong to protobuf itself (note §4.2).
    let package = v2::Package {
        name: "veh.cluster".to_string(),
        interfaces: vec![v2::Interface {
            name: "Wide".to_string(),
            interactions: vec![signal_decl("far", 19_000)],
            ..Default::default()
        }],
        ..Default::default()
    };

    let error = generate(&package).expect_err("must refuse");
    assert!(error.message.contains("19000"), "got: {}", error.message);
    assert!(
        error.message.contains("reserved by protobuf"),
        "got: {}",
        error.message
    );
}

#[test]
fn an_ordinal_above_the_proto_ceiling_is_refused() {
    let package = v2::Package {
        name: "veh.cluster".to_string(),
        interfaces: vec![v2::Interface {
            name: "Wide".to_string(),
            interactions: vec![signal_decl("far", 536_870_912)],
            ..Default::default()
        }],
        ..Default::default()
    };

    let error = generate(&package).expect_err("must refuse");
    assert!(
        error.message.contains("536870911"),
        "got: {}",
        error.message
    );
}

#[test]
fn a_struct_emits_a_message_numbered_by_typl_ordinals() {
    let package = v2::Package {
        name: "veh.common".to_string(),
        decls: vec![v2::Decl {
            name: "SensorReading".to_string(),
            kind: Some(v2::decl::Kind::StructDef(v2::StructDef {
                members: vec![
                    field_member("currentSpeed", 1, float64_type()),
                    field_member("sensorId", 2, int64_type()),
                    reserved_member(3),
                ],
                fixed_layout: false,
            })),
            ..Default::default()
        }],
        ..Default::default()
    };

    let generated = generate(&package).expect("generate");

    assert!(
        generated.proto_source.contains(
            "message SensorReading {\n  \
         double current_speed = 1;\n  \
         sint64 sensor_id = 2;\n  \
         reserved 3;\n}"
        ),
        "got:\n{}",
        generated.proto_source
    );

    compile_with_protox("veh.common.proto", &generated.proto_source);
}

#[test]
fn a_named_scalar_inlines_and_leaves_its_constraint_in_a_comment() {
    // type Speed : km/h [0.0..250.0] — no step, so the checker derives f64
    // (`scalar::derive_float_width` gives f32 only when a step is declared).
    let package = v2::Package {
        name: "veh.common".to_string(),
        decls: vec![
            v2::Decl {
                name: "Speed".to_string(),
                kind: Some(v2::decl::Kind::TypeDef(speed_type_def())),
                ..Default::default()
            },
            v2::Decl {
                name: "Reading".to_string(),
                kind: Some(v2::decl::Kind::StructDef(v2::StructDef {
                    members: vec![field_member("value", 1, named_type("Speed"))],
                    fixed_layout: false,
                })),
                ..Default::default()
            },
        ],
        ..Default::default()
    };

    let generated = generate(&package).expect("generate");

    // The named type does not become a declaration of its own: it inlines.
    assert!(
        !generated.proto_source.contains("message Speed {"),
        "got:\n{}",
        generated.proto_source
    );
    assert!(
        generated
            .proto_source
            .contains("// Speed — km/h [0.0..250.0]"),
        "got:\n{}",
        generated.proto_source
    );
    assert!(
        generated.proto_source.contains("double value = 1;"),
        "got:\n{}",
        generated.proto_source
    );

    compile_with_protox("veh.common.proto", &generated.proto_source);
}

#[test]
fn a_quantized_float_keeps_its_native_width() {
    // type Speed : km/h [0.0..250.0 step 0.5] — the step makes the checker
    // derive f32 (typl §4.3), and a wire backend keeps that native form: the
    // scaled-integer encoding belongs to CAN/DBC and to SOME/IP per
    // deployment, and must not be applied unasked (ADR-0013 decision 4).
    let mut quantized = speed_type_def();
    quantized
        .constraint
        .as_mut()
        .expect("speed_type_def has a constraint")
        .step = Some("0.5".to_string());
    quantized.width = Some(v2::type_def::Width::FloatWidth(v2::FloatWidth::F32 as i32));
    let package = v2::Package {
        name: "veh.common".to_string(),
        decls: vec![
            v2::Decl {
                name: "Speed".to_string(),
                kind: Some(v2::decl::Kind::TypeDef(quantized)),
                ..Default::default()
            },
            v2::Decl {
                name: "Reading".to_string(),
                kind: Some(v2::decl::Kind::StructDef(v2::StructDef {
                    members: vec![field_member("value", 1, named_type("Speed"))],
                    fixed_layout: false,
                })),
                ..Default::default()
            },
        ],
        ..Default::default()
    };

    let generated = generate(&package).expect("generate");

    assert!(
        generated
            .proto_source
            .contains("// Speed — km/h [0.0..250.0 step 0.5]"),
        "got:\n{}",
        generated.proto_source
    );
    assert!(
        generated.proto_source.contains("float value = 1;"),
        "got:\n{}",
        generated.proto_source
    );

    compile_with_protox("veh.common.proto", &generated.proto_source);
}

#[test]
fn an_optional_field_takes_the_proto3_optional_keyword() {
    // ADR-0013 decision 7: proto3 represents absence structurally, so it does.
    let mut ty = float64_type();
    ty.optional = true;
    let package = v2::Package {
        name: "veh.common".to_string(),
        decls: vec![v2::Decl {
            name: "Reading".to_string(),
            kind: Some(v2::decl::Kind::StructDef(v2::StructDef {
                members: vec![field_member("value", 1, ty)],
                fixed_layout: false,
            })),
            ..Default::default()
        }],
        ..Default::default()
    };

    let generated = generate(&package).expect("generate");
    assert!(
        generated
            .proto_source
            .contains("optional double value = 1;"),
        "got:\n{}",
        generated.proto_source
    );
    compile_with_protox("veh.common.proto", &generated.proto_source);
}

#[test]
fn an_enum_prefixes_its_values_and_gains_a_zero_member() {
    // proto3 scopes enum values as siblings of the enum, so two enums in one
    // package could otherwise both declare OK. And the first value must be 0.
    let package = v2::Package {
        name: "veh.common".to_string(),
        decls: vec![v2::Decl {
            name: "GearPosition".to_string(),
            kind: Some(v2::decl::Kind::EnumDef(v2::EnumDef {
                values: vec![
                    v2::EnumValue {
                        name: "PARK".to_string(),
                        value: 1,
                        doc: String::new(),
                        links: Vec::new(),
                        see: Vec::new(),
                        since: Vec::new(),
                    },
                    v2::EnumValue {
                        name: "DRIVE".to_string(),
                        value: 2,
                        doc: String::new(),
                        links: Vec::new(),
                        see: Vec::new(),
                        since: Vec::new(),
                    },
                ],
                // The retired identity of an enum tombstone lives in `value`,
                // not `ordinal`: `ordinal` is 0 in enum bodies (ir.proto,
                // Reserved.ordinal doc comment).
                reserved: vec![v2::Reserved {
                    value: Some(3),
                    ..Default::default()
                }],
                open: false,
            })),
            ..Default::default()
        }],
        ..Default::default()
    };

    let generated = generate(&package).expect("generate");

    assert!(
        generated.proto_source.contains(
            "enum GearPosition {\n  \
         GEAR_POSITION_UNSPECIFIED = 0;\n  \
         GEAR_POSITION_PARK = 1;\n  \
         GEAR_POSITION_DRIVE = 2;\n  \
         reserved 3;\n}"
        ),
        "got:\n{}",
        generated.proto_source
    );

    compile_with_protox("veh.common.proto", &generated.proto_source);
}

#[test]
fn an_enum_that_already_declares_zero_gains_no_synthetic_member() {
    let package = v2::Package {
        name: "veh.common".to_string(),
        decls: vec![v2::Decl {
            name: "Mode".to_string(),
            kind: Some(v2::decl::Kind::EnumDef(v2::EnumDef {
                values: vec![
                    v2::EnumValue {
                        name: "OFF".to_string(),
                        value: 0,
                        doc: String::new(),
                        links: Vec::new(),
                        see: Vec::new(),
                        since: Vec::new(),
                    },
                    v2::EnumValue {
                        name: "ON".to_string(),
                        value: 1,
                        doc: String::new(),
                        links: Vec::new(),
                        see: Vec::new(),
                        since: Vec::new(),
                    },
                ],
                reserved: Vec::new(),
                open: false,
            })),
            ..Default::default()
        }],
        ..Default::default()
    };

    let generated = generate(&package).expect("generate");
    assert!(
        !generated.proto_source.contains("MODE_UNSPECIFIED"),
        "got:\n{}",
        generated.proto_source
    );
    assert!(
        generated.proto_source.contains("MODE_OFF = 0;"),
        "got:\n{}",
        generated.proto_source
    );
    compile_with_protox("veh.common.proto", &generated.proto_source);
}

#[test]
fn a_declared_zero_leads_even_when_it_is_not_declared_first() {
    // typl §8 assigns every enum value explicitly and does not require the
    // zero-valued member to come first in source order — `lower_enum`
    // preserves source order and does not sort. proto3 requires the emitted
    // first value to be zero regardless, so a zero declared later must still
    // be moved to lead.
    let package = v2::Package {
        name: "veh.common".to_string(),
        decls: vec![v2::Decl {
            name: "Mode".to_string(),
            kind: Some(v2::decl::Kind::EnumDef(v2::EnumDef {
                values: vec![
                    v2::EnumValue {
                        name: "ON".to_string(),
                        value: 1,
                        doc: String::new(),
                        links: Vec::new(),
                        see: Vec::new(),
                        since: Vec::new(),
                    },
                    v2::EnumValue {
                        name: "OFF".to_string(),
                        value: 0,
                        doc: String::new(),
                        links: Vec::new(),
                        see: Vec::new(),
                        since: Vec::new(),
                    },
                ],
                reserved: Vec::new(),
                open: false,
            })),
            ..Default::default()
        }],
        ..Default::default()
    };

    let generated = generate(&package).expect("generate");
    assert!(
        generated
            .proto_source
            .contains("enum Mode {\n  MODE_OFF = 0;\n  MODE_ON = 1;\n}"),
        "got:\n{}",
        generated.proto_source
    );
    compile_with_protox("veh.common.proto", &generated.proto_source);
}

#[test]
fn a_retired_zero_slot_synthesizes_unspecified_without_a_conflicting_reserved() {
    // typl allows retiring the zero slot with `reserved 0` instead of giving
    // it a live member. proto3 still requires a live value at 0, so
    // MODE_UNSPECIFIED = 0 is synthesized to fill it — and the matching
    // `reserved 0;` must NOT also be emitted, because protoc rejects the
    // same number claimed as both a live value and reserved.
    let package = v2::Package {
        name: "veh.common".to_string(),
        decls: vec![v2::Decl {
            name: "Mode".to_string(),
            kind: Some(v2::decl::Kind::EnumDef(v2::EnumDef {
                values: vec![v2::EnumValue {
                    name: "ON".to_string(),
                    value: 1,
                    doc: String::new(),
                    links: Vec::new(),
                    see: Vec::new(),
                    since: Vec::new(),
                }],
                reserved: vec![v2::Reserved {
                    value: Some(0),
                    ..Default::default()
                }],
                open: false,
            })),
            ..Default::default()
        }],
        ..Default::default()
    };

    let generated = generate(&package).expect("generate");
    assert!(
        generated
            .proto_source
            .contains("enum Mode {\n  MODE_UNSPECIFIED = 0;\n  MODE_ON = 1;\n}"),
        "got:\n{}",
        generated.proto_source
    );
    assert!(
        !generated.proto_source.contains("reserved 0;"),
        "a retired zero slot filled by the synthetic member must not also be reserved:\n{}",
        generated.proto_source
    );
    compile_with_protox("veh.common.proto", &generated.proto_source);
}

#[test]
fn a_struct_field_typed_by_an_enum_projects_and_compiles() {
    let package = v2::Package {
        name: "veh.common".to_string(),
        decls: vec![
            v2::Decl {
                name: "GearPosition".to_string(),
                kind: Some(v2::decl::Kind::EnumDef(v2::EnumDef {
                    values: vec![
                        v2::EnumValue {
                            name: "PARK".to_string(),
                            value: 1,
                            doc: String::new(),
                            links: Vec::new(),
                            see: Vec::new(),
                            since: Vec::new(),
                        },
                        v2::EnumValue {
                            name: "DRIVE".to_string(),
                            value: 2,
                            doc: String::new(),
                            links: Vec::new(),
                            see: Vec::new(),
                            since: Vec::new(),
                        },
                    ],
                    reserved: Vec::new(),
                    open: false,
                })),
                ..Default::default()
            },
            v2::Decl {
                name: "Status".to_string(),
                kind: Some(v2::decl::Kind::StructDef(v2::StructDef {
                    members: vec![field_member("gear", 1, named_type("GearPosition"))],
                    fixed_layout: false,
                })),
                ..Default::default()
            },
        ],
        ..Default::default()
    };

    let generated = generate(&package).expect("generate");
    assert!(
        generated.proto_source.contains("GearPosition gear = 1;"),
        "got:\n{}",
        generated.proto_source
    );
    compile_with_protox("veh.common.proto", &generated.proto_source);
}

#[test]
fn a_const_is_not_emitted() {
    // ADR-0013 decision 5: neither proto3 nor FlatBuffers has a constant
    // declaration, and no instance of a typl constant ever crosses a wire.
    // A wire backend may emit one as a comment and must not encode it as an
    // enum, which is the mistake this test exists to catch.
    let package = v2::Package {
        name: "veh.common".to_string(),
        decls: vec![v2::Decl {
            name: "MAX_GEAR".to_string(),
            kind: Some(v2::decl::Kind::ConstDef(v2::ConstDef {
                type_ref: Some("integer".to_string()),
                value: "6".to_string(),
                regex: None,
            })),
            ..Default::default()
        }],
        ..Default::default()
    };

    let generated = generate(&package).expect("generate");
    assert!(
        !generated.proto_source.contains("enum MAX_GEAR"),
        "a const must not become an enum:\n{}",
        generated.proto_source
    );
    assert!(
        !generated.proto_source.contains("message MAX_GEAR"),
        "got:\n{}",
        generated.proto_source
    );
    compile_with_protox("veh.common.proto", &generated.proto_source);
}

#[test]
fn an_enum_set_becomes_an_integer_with_its_bits_in_a_comment() {
    // A proto enum field holds one value, so it cannot represent a
    // combination of bits. Emitting one would imply a guarantee proto3 does
    // not make (ADR-0013 decision 2).
    let package = v2::Package {
        name: "veh.common".to_string(),
        decls: vec![
            v2::Decl {
                name: "Warnings".to_string(),
                kind: Some(v2::decl::Kind::EnumSetDef(v2::EnumSetDef {
                    backing_enum: None,
                    bits: vec![
                        v2::EnumValue {
                            name: "LOW_FUEL".to_string(),
                            value: 0,
                            doc: String::new(),
                            links: Vec::new(),
                            see: Vec::new(),
                            since: Vec::new(),
                        },
                        v2::EnumValue {
                            name: "DOOR_AJAR".to_string(),
                            value: 1,
                            doc: String::new(),
                            links: Vec::new(),
                            see: Vec::new(),
                            since: Vec::new(),
                        },
                    ],
                    width: v2::IntWidth::U32 as i32,
                    open: false,
                })),
                ..Default::default()
            },
            v2::Decl {
                name: "Status".to_string(),
                kind: Some(v2::decl::Kind::StructDef(v2::StructDef {
                    members: vec![field_member("warnings", 1, named_type("Warnings"))],
                    fixed_layout: false,
                })),
                ..Default::default()
            },
        ],
        ..Default::default()
    };

    let generated = generate(&package).expect("generate");

    assert!(
        !generated.proto_source.contains("enum Warnings"),
        "an enum set must not become a proto enum:\n{}",
        generated.proto_source
    );
    assert!(
        generated.proto_source.contains("uint32 warnings = 1;"),
        "got:\n{}",
        generated.proto_source
    );
    assert!(
        generated.proto_source.contains("LOW_FUEL = bit 0"),
        "got:\n{}",
        generated.proto_source
    );

    compile_with_protox("veh.common.proto", &generated.proto_source);
}

#[test]
fn the_projection_enum_set_scalar_is_what_the_schema_emits() {
    for (width, literal) in [
        (v2::IntWidth::U8, "uint32"),
        (v2::IntWidth::U16, "uint32"),
        (v2::IntWidth::U32, "uint32"),
        (v2::IntWidth::U64, "uint64"),
    ] {
        assert_eq!(
            ridl_ir::projection::proto3::enum_set_scalar(width as i32).as_str(),
            literal
        );
        let package = v2::Package {
            name: "veh.common".to_string(),
            decls: vec![
                v2::Decl {
                    name: "Warnings".to_string(),
                    kind: Some(v2::decl::Kind::EnumSetDef(v2::EnumSetDef {
                        bits: vec![v2::EnumValue {
                            name: "LOW_FUEL".to_string(),
                            value: 0,
                            ..Default::default()
                        }],
                        width: width as i32,
                        ..Default::default()
                    })),
                    ..Default::default()
                },
                v2::Decl {
                    name: "Status".to_string(),
                    kind: Some(v2::decl::Kind::StructDef(v2::StructDef {
                        members: vec![field_member("warnings", 1, named_type("Warnings"))],
                        fixed_layout: false,
                    })),
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        let generated = generate(&package).expect("generate enum set");
        assert!(
            generated
                .proto_source
                .contains(&format!("{literal} warnings = 1;")),
            "{width:?}: {}",
            generated.proto_source
        );
        compile_with_protox("veh.common.proto", &generated.proto_source);
    }
}

#[test]
fn a_struct_field_number_in_the_protobuf_reserved_span_is_refused() {
    // The 19,000–19,999 span and the 536,870,911 ceiling constrain message
    // field numbers, which is what a struct field becomes.
    let package = v2::Package {
        name: "veh.common".to_string(),
        decls: vec![v2::Decl {
            name: "Wide".to_string(),
            kind: Some(v2::decl::Kind::StructDef(v2::StructDef {
                members: vec![field_member("far", 19_000, float64_type())],
                fixed_layout: false,
            })),
            ..Default::default()
        }],
        ..Default::default()
    };

    let error = generate(&package).expect_err("must refuse");
    assert!(error.message.contains("19000"), "got: {}", error.message);
    assert!(
        error.message.contains("reserved by protobuf"),
        "got: {}",
        error.message
    );
}

#[test]
fn a_union_becomes_a_message_wrapping_a_oneof() {
    // "Speed" and "GearIndex" must be declared for their arms to resolve —
    // a union arm references a named type the same way a struct field does
    // (typl §10.1, TYPL-204), and `named_field_type` refuses an
    // undeclared reference. The union body itself carries no constraint
    // comment (a `oneof` arm has no line of its own to hold one), so the
    // two referenced types are given no unit or constraint here — the
    // assertion below would otherwise have to account for one.
    let package = v2::Package {
        name: "veh.common".to_string(),
        decls: vec![
            v2::Decl {
                name: "Speed".to_string(),
                kind: Some(v2::decl::Kind::TypeDef(speed_type_def())),
                ..Default::default()
            },
            v2::Decl {
                name: "GearIndex".to_string(),
                kind: Some(v2::decl::Kind::TypeDef(gear_index_type_def())),
                ..Default::default()
            },
            v2::Decl {
                name: "Payload".to_string(),
                kind: Some(v2::decl::Kind::UnionDef(v2::UnionDef {
                    arms: vec![
                        v2::UnionArm {
                            name: "speed".to_string(),
                            ordinal: 1,
                            type_ref: "Speed".to_string(),
                            doc: String::new(),
                            links: Vec::new(),
                            see: Vec::new(),
                            since: Vec::new(),
                        },
                        v2::UnionArm {
                            name: "gearIndex".to_string(),
                            ordinal: 2,
                            type_ref: "GearIndex".to_string(),
                            doc: String::new(),
                            links: Vec::new(),
                            see: Vec::new(),
                            since: Vec::new(),
                        },
                    ],
                    is_result: false,
                    reserved: vec![v2::Reserved {
                        ordinal: 3,
                        ..Default::default()
                    }],
                })),
                ..Default::default()
            },
        ],
        ..Default::default()
    };

    let generated = generate(&package).expect("generate");

    assert!(
        generated.proto_source.contains(
            "message Payload {\n  \
             oneof value {\n    \
             double speed = 1;\n    \
             sint64 gear_index = 2;\n  \
             }\n  \
             reserved 3;\n}"
        ),
        "got:\n{}",
        generated.proto_source
    );

    compile_with_protox("veh.common.proto", &generated.proto_source);
}

#[test]
fn a_struct_field_typed_by_a_named_union_projects_and_compiles() {
    // `named_field_type` must resolve a `UnionDef` reference the same way it
    // resolves a struct or an enum: a union is legal wherever data is legal
    // (typl §10), so a field typed by one must project rather than fail with
    // "a declaration kind this backend does not project yet".
    let package = v2::Package {
        name: "veh.common".to_string(),
        decls: vec![
            v2::Decl {
                name: "Speed".to_string(),
                kind: Some(v2::decl::Kind::TypeDef(speed_type_def())),
                ..Default::default()
            },
            v2::Decl {
                name: "GearIndex".to_string(),
                kind: Some(v2::decl::Kind::TypeDef(gear_index_type_def())),
                ..Default::default()
            },
            v2::Decl {
                name: "Payload".to_string(),
                kind: Some(v2::decl::Kind::UnionDef(v2::UnionDef {
                    arms: vec![
                        v2::UnionArm {
                            name: "speed".to_string(),
                            ordinal: 1,
                            type_ref: "Speed".to_string(),
                            doc: String::new(),
                            links: Vec::new(),
                            see: Vec::new(),
                            since: Vec::new(),
                        },
                        v2::UnionArm {
                            name: "gearIndex".to_string(),
                            ordinal: 2,
                            type_ref: "GearIndex".to_string(),
                            doc: String::new(),
                            links: Vec::new(),
                            see: Vec::new(),
                            since: Vec::new(),
                        },
                    ],
                    is_result: false,
                    reserved: Vec::new(),
                })),
                ..Default::default()
            },
            v2::Decl {
                name: "Reading".to_string(),
                kind: Some(v2::decl::Kind::StructDef(v2::StructDef {
                    members: vec![field_member("value", 1, named_type("Payload"))],
                    fixed_layout: false,
                })),
                ..Default::default()
            },
        ],
        ..Default::default()
    };

    let generated = generate(&package).expect("generate");

    assert!(
        generated.proto_source.contains("message Payload {"),
        "got:\n{}",
        generated.proto_source
    );
    assert!(
        generated.proto_source.contains("Payload value = 1;"),
        "got:\n{}",
        generated.proto_source
    );

    compile_with_protox("veh.common.proto", &generated.proto_source);
}

#[test]
fn an_array_field_is_repeated() {
    let package = struct_package("Trace", "samples", 1, array_of(float64_type()));
    let generated = generate(&package).expect("generate");
    assert!(
        generated
            .proto_source
            .contains("repeated double samples = 1;"),
        "got:\n{}",
        generated.proto_source
    );
    compile_with_protox("veh.common.proto", &generated.proto_source);
}

#[test]
fn a_map_field_becomes_a_proto_map() {
    let package = struct_package(
        "Index",
        "byName",
        1,
        map_of(v2::PrimitiveType::String, float64_type()),
    );
    let generated = generate(&package).expect("generate");
    assert!(
        generated
            .proto_source
            .contains("map<string, double> by_name = 1;"),
        "got:\n{}",
        generated.proto_source
    );
    compile_with_protox("veh.common.proto", &generated.proto_source);
}

#[test]
fn a_map_key_type_proto3_cannot_carry_is_refused() {
    // proto3 restricts a map key to an integral or string type. typl admits
    // a bare `float` at a map key position (TYPL-209 accepts any
    // primitive), so this is a real gap this backend must refuse rather
    // than hand `protoc` a `map<double, ...>` it rejects.
    let package = struct_package(
        "Index",
        "byReading",
        1,
        map_of(v2::PrimitiveType::Float, float64_type()),
    );
    let error = generate(&package).expect_err("must refuse");
    assert!(error.message.contains("map key"), "got: {}", error.message);
}

#[test]
fn a_named_scalar_map_key_inlines_to_its_scalar() {
    // A named scalar at a key position projects to its backing scalar, as it
    // does at a field position (ADR-0017 decision 1); `GearIndex`, an i64,
    // is `sint64`, which proto3 admits as a key.
    let mut package = struct_package(
        "Index",
        "byGear",
        1,
        map_keyed_by(named_type("GearIndex"), float64_type()),
    );
    package.decls.push(v2::Decl {
        name: "GearIndex".to_string(),
        kind: Some(v2::decl::Kind::TypeDef(gear_index_type_def())),
        ..Default::default()
    });
    let generated = generate(&package).expect("generate");
    assert!(
        generated
            .proto_source
            .contains("map<sint64, double> by_gear = 1;"),
        "got:\n{}",
        generated.proto_source
    );
    compile_with_protox("veh.common.proto", &generated.proto_source);
}

#[test]
fn a_named_scalar_map_key_outside_the_admitted_scalars_is_refused() {
    // `Speed` projects to `double`, which proto3 does not admit as a key;
    // the refusal names the scalar the key projected to.
    let mut package = struct_package(
        "Index",
        "bySpeed",
        1,
        map_keyed_by(named_type("Speed"), float64_type()),
    );
    package.decls.push(v2::Decl {
        name: "Speed".to_string(),
        kind: Some(v2::decl::Kind::TypeDef(speed_type_def())),
        ..Default::default()
    });
    let error = generate(&package).expect_err("must refuse");
    assert!(
        error.message.contains("`double` as a map key"),
        "got: {}",
        error.message
    );
}

#[test]
fn a_named_enum_set_map_key_is_the_integer_of_its_width() {
    // An enum set is the integer of its width at a field position
    // (ADR-0013 decision 2), and at a key position: a u32 set keys a
    // `map<uint32, ...>`.
    let mut package = struct_package(
        "Index",
        "byWarnings",
        1,
        map_keyed_by(named_type("Warnings"), float64_type()),
    );
    package.decls.push(v2::Decl {
        name: "Warnings".to_string(),
        kind: Some(v2::decl::Kind::EnumSetDef(v2::EnumSetDef {
            backing_enum: None,
            bits: vec![v2::EnumValue {
                name: "LOW_FUEL".to_string(),
                value: 0,
                doc: String::new(),
                links: Vec::new(),
                see: Vec::new(),
                since: Vec::new(),
            }],
            width: v2::IntWidth::U32 as i32,
            open: false,
        })),
        ..Default::default()
    });
    let generated = generate(&package).expect("generate");
    assert!(
        generated
            .proto_source
            .contains("map<uint32, double> by_warnings = 1;"),
        "got:\n{}",
        generated.proto_source
    );
    compile_with_protox("veh.common.proto", &generated.proto_source);
}

#[test]
fn a_named_struct_map_key_is_refused() {
    // A struct is a message name, which proto3 never admits as a key; the
    // refusal names the message rather than a scalar.
    let mut package = struct_package(
        "Index",
        "byPosition",
        1,
        map_keyed_by(named_type("Position"), float64_type()),
    );
    package.decls.push(v2::Decl {
        name: "Position".to_string(),
        kind: Some(v2::decl::Kind::StructDef(v2::StructDef {
            members: vec![field_member("x", 1, float64_type())],
            fixed_layout: false,
        })),
        ..Default::default()
    });
    let error = generate(&package).expect_err("must refuse");
    assert!(
        error.message.contains("`Position` as a map key"),
        "got: {}",
        error.message
    );
}

#[test]
fn a_map_value_that_is_itself_repeated_is_refused() {
    // proto3 does not admit a `repeated` map value.
    let package = struct_package(
        "Index",
        "byName",
        1,
        map_of(v2::PrimitiveType::String, array_of(float64_type())),
    );
    let error = generate(&package).expect_err("must refuse");
    assert!(error.message.contains("repeated"), "got: {}", error.message);
}

#[test]
fn a_map_value_that_is_itself_a_map_is_refused() {
    // proto3 forbids a map value from being another map (the language
    // guide, "Maps": the value type "can be any type except another map").
    let package = struct_package(
        "Index",
        "byName",
        1,
        map_of(
            v2::PrimitiveType::String,
            map_of(v2::PrimitiveType::String, float64_type()),
        ),
    );
    let error = generate(&package).expect_err("must refuse");
    assert!(
        error.message.contains("another map"),
        "got: {}",
        error.message
    );
}

#[test]
fn an_array_of_arrays_is_refused() {
    // proto3 has no nested `repeated`: `repeated repeated double rows = 1;`
    // is a syntax error (`protoc`: "expected '=', but found 'rows'"), not
    // merely unusual. Nested arrays are legal typl (the checker accepts
    // them, and `ridlc/tests/cli.rs` exercises a 60-level nested-array
    // package through other backends), so this is a real gap to close
    // rather than a theoretical one.
    let package = struct_package("Grid", "rows", 1, array_of(array_of(float64_type())));
    let error = generate(&package).expect_err("must refuse");
    assert!(
        error.message.contains("array of arrays"),
        "got: {}",
        error.message
    );
}

#[test]
fn an_array_of_maps_is_refused() {
    // A map field is already implicitly repeated on the wire, so applying
    // `repeated` to it is a field-label conflict `protoc` rejects ("Field
    // labels are not allowed on map fields"), not merely unusual.
    let package = struct_package(
        "Index",
        "byName",
        1,
        array_of(map_of(v2::PrimitiveType::String, float64_type())),
    );
    let error = generate(&package).expect_err("must refuse");
    assert!(
        error.message.contains("array of maps"),
        "got: {}",
        error.message
    );
}

// A named scalar inlines whether it is local or foreign — Task 3 already
// established that for the local case (`!contains("message Speed {")` in
// `a_named_scalar_inlines_and_leaves_its_constraint_in_a_comment`), and a
// foreign one is no different: a field never names a declaration of it, so
// no field needs another file's import for it. `veh.common` here holds the
// `Speed` named scalar — never a `message Speed`, only its root box
// `message SpeedBox`, which no field names — so an import naming
// `veh.common.proto` would point at a file that does not declare the type it
// was imported for, which `protoc` rejects. `compile_with_protox` is run on every test below
// except the unresolvable-reference case, so that defect cannot hide behind
// a skipped check the way it did before this rework.

#[test]
fn a_foreign_named_scalar_inlines_with_no_import() {
    let common = typedef_package("veh.common", "Speed", speed_type_def());
    let package = struct_package_in(
        "veh.cluster",
        "Reading",
        "value",
        1,
        named_type("veh.common.Speed"),
    );
    let generated = generate_with(&package, &[&common]).expect("generate");
    assert!(
        !generated.proto_source.contains("import"),
        "a field never names a named scalar's declaration or its root box message, \
         so it needs no import, local or foreign:\n{}",
        generated.proto_source
    );
    assert!(
        generated
            .proto_source
            .contains("// veh.common.Speed — km/h [0.0..250.0]"),
        "got:\n{}",
        generated.proto_source
    );
    assert!(
        generated.proto_source.contains("double value = 1;"),
        "got:\n{}",
        generated.proto_source
    );
    compile_with_protox("veh.cluster.proto", &generated.proto_source);
}

#[test]
fn a_foreign_enum_set_inlines_with_no_import() {
    // An enum set, like a named scalar, has a root box message in its own
    // file, and a field never names it, so a foreign enum set field inlines
    // to its width's scalar and needs no import.
    let common = v2::Package {
        name: "veh.common".to_string(),
        decls: vec![v2::Decl {
            name: "Warnings".to_string(),
            kind: Some(v2::decl::Kind::EnumSetDef(v2::EnumSetDef {
                backing_enum: None,
                bits: vec![v2::EnumValue {
                    name: "LOW_FUEL".to_string(),
                    value: 0,
                    doc: String::new(),
                    links: Vec::new(),
                    see: Vec::new(),
                    since: Vec::new(),
                }],
                width: v2::IntWidth::U32 as i32,
                open: false,
            })),
            ..Default::default()
        }],
        ..Default::default()
    };
    let common_source = generate(&common).expect("generate common").proto_source;
    assert!(
        common_source.contains("message WarningsBox {"),
        "got:\n{common_source}"
    );
    let package = struct_package_in(
        "veh.cluster",
        "Status",
        "warnings",
        1,
        named_type("veh.common.Warnings"),
    );
    let generated = generate_with(&package, &[&common]).expect("generate");
    assert!(
        !generated.proto_source.contains("import"),
        "a field never names an enum set's root box message, so it needs no \
         import:\n{}",
        generated.proto_source
    );
    assert!(
        generated.proto_source.contains("uint32 warnings = 1;"),
        "got:\n{}",
        generated.proto_source
    );
    compile_with_protox("veh.cluster.proto", &generated.proto_source);
}

#[test]
fn a_foreign_struct_reference_emits_an_import_and_the_qualified_name() {
    let common = v2::Package {
        name: "veh.common".to_string(),
        decls: vec![v2::Decl {
            name: "Speed".to_string(),
            kind: Some(v2::decl::Kind::StructDef(v2::StructDef {
                members: vec![field_member("value", 1, float64_type())],
                fixed_layout: false,
            })),
            ..Default::default()
        }],
        ..Default::default()
    };
    // `veh.common`'s own schema, generated the same way `ridlc` would, so the
    // sibling file the assertion below writes actually declares `Speed` —
    // the gap that let the pre-rework version of this test hide FINDING 1.
    let common_generated = generate(&common).expect("generate veh.common");

    let package = struct_package_in(
        "veh.cluster",
        "Reading",
        "speed",
        1,
        named_type("veh.common.Speed"),
    );
    let generated = generate_with(&package, &[&common]).expect("generate");

    assert!(
        generated
            .proto_source
            .contains("import \"veh.common.proto\";"),
        "got:\n{}",
        generated.proto_source
    );
    assert!(
        generated
            .proto_source
            .contains("veh.common.Speed speed = 1;"),
        "got:\n{}",
        generated.proto_source
    );

    compile_with_protox_and_siblings(
        "veh.cluster.proto",
        &generated.proto_source,
        &[("veh.common.proto", &common_generated.proto_source)],
    );
}

#[test]
fn ridl_std_uuid_inlines_to_string_with_no_import() {
    let std = ridl_std_package();
    let package = struct_package_in(
        "veh.cluster",
        "Reading",
        "id",
        1,
        named_type("ridl.std.Uuid"),
    );
    let generated = generate_with(&package, &[&std]).expect("generate");
    assert!(
        !generated.proto_source.contains("import"),
        "got:\n{}",
        generated.proto_source
    );
    assert!(
        generated.proto_source.contains("string id = 1;"),
        "got:\n{}",
        generated.proto_source
    );
    compile_with_protox("veh.cluster.proto", &generated.proto_source);
}

#[test]
fn ridl_std_duration_and_timestamp_inline_to_their_backing_scalars() {
    // Both are typl scalars (typl reference Appendix A: `type Duration : ms
    // [...]`, `type Timestamp : integer [...]`), not messages, so mapping
    // either onto `google.protobuf.Duration`/`Timestamp` — a seconds+nanos
    // MESSAGE — would change the wire encoding relative to the typl
    // declaration. Neither `google.protobuf` nor an `import` may appear.
    let std = ridl_std_package();
    let package = v2::Package {
        name: "veh.cluster".to_string(),
        decls: vec![v2::Decl {
            name: "Window".to_string(),
            kind: Some(v2::decl::Kind::StructDef(v2::StructDef {
                members: vec![
                    field_member("span", 1, named_type("ridl.std.Duration")),
                    field_member("recordedAt", 2, named_type("ridl.std.Timestamp")),
                ],
                fixed_layout: false,
            })),
            ..Default::default()
        }],
        ..Default::default()
    };
    let generated = generate_with(&package, &[&std]).expect("generate");
    assert!(
        !generated.proto_source.contains("google.protobuf"),
        "got:\n{}",
        generated.proto_source
    );
    assert!(
        !generated.proto_source.contains("import"),
        "got:\n{}",
        generated.proto_source
    );
    assert!(
        generated.proto_source.contains("double span = 1;"),
        "got:\n{}",
        generated.proto_source
    );
    assert!(
        generated.proto_source.contains("uint64 recorded_at = 2;"),
        "got:\n{}",
        generated.proto_source
    );
    compile_with_protox("veh.cluster.proto", &generated.proto_source);
}

#[test]
fn an_unresolvable_foreign_reference_is_refused() {
    // No other package is given, so `veh.other.Missing` cannot be resolved —
    // the one case here that must not fall back to emitting a name `protoc`
    // would then fail to resolve, so it is the one case not run through
    // `compile_with_protox`.
    let package = struct_package_in(
        "veh.cluster",
        "Reading",
        "value",
        1,
        named_type("veh.other.Missing"),
    );
    let error = generate_with(&package, &[]).expect_err("must refuse");
    assert!(
        error.message.contains("veh.other.Missing"),
        "got: {}",
        error.message
    );
}

#[test]
fn a_tuple_field_induces_a_positional_message() {
    // proto3 has no tuple, so one is generated, named for its owner and field.
    let package = struct_package(
        "Reading",
        "bounds",
        1,
        tuple_of(vec![float64_type(), float64_type()]),
    );
    let generated = generate(&package).expect("generate");

    assert!(
        generated.proto_source.contains(
            "message ReadingBounds {\n  \
             double field_1 = 1;\n  \
             double field_2 = 2;\n}"
        ),
        "got:\n{}",
        generated.proto_source
    );
    assert!(
        generated.proto_source.contains("ReadingBounds bounds = 1;"),
        "got:\n{}",
        generated.proto_source
    );

    compile_with_protox("veh.common.proto", &generated.proto_source);
}

fn optional(mut ty: v2::FieldType) -> v2::FieldType {
    ty.optional = true;
    ty
}

#[test]
fn an_optional_tuple_field_takes_the_proto3_optional_keyword() {
    // A tuple field may carry `?` (typl §11). The schema must state explicit
    // presence, so that `Some(0)` and `None` stay distinct on the wire.
    let gear_value = |name: &str, value: i64| v2::EnumValue {
        name: name.to_string(),
        value,
        doc: String::new(),
        links: Vec::new(),
        see: Vec::new(),
        since: Vec::new(),
    };
    let package = v2::Package {
        name: "veh.common".to_string(),
        decls: vec![
            v2::Decl {
                name: "Speed".to_string(),
                kind: Some(v2::decl::Kind::TypeDef(speed_type_def())),
                ..Default::default()
            },
            v2::Decl {
                name: "Gear".to_string(),
                kind: Some(v2::decl::Kind::EnumDef(v2::EnumDef {
                    values: vec![gear_value("PARK", 1), gear_value("DRIVE", 2)],
                    reserved: Vec::new(),
                    open: false,
                })),
                ..Default::default()
            },
            v2::Decl {
                name: "S".to_string(),
                kind: Some(v2::decl::Kind::StructDef(v2::StructDef {
                    members: vec![field_member(
                        "t",
                        1,
                        tuple_of(vec![
                            optional(named_type("Speed")),
                            optional(named_type("Gear")),
                        ]),
                    )],
                    fixed_layout: false,
                })),
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let generated = generate(&package).expect("generate");
    assert!(
        generated.proto_source.contains(
            "message ST {\n  \
             // Speed — km/h [0.0..250.0]\n  \
             optional double field_1 = 1;\n  \
             optional Gear field_2 = 2;\n}"
        ),
        "got:\n{}",
        generated.proto_source
    );
    compile_with_protox("veh.common.proto", &generated.proto_source);
}

#[test]
fn an_optional_tuple_field_of_array_or_map_type_is_refused() {
    let array = struct_package(
        "S",
        "t",
        1,
        tuple_of(vec![optional(array_of(float64_type()))]),
    );
    let error = generate(&array).expect_err("must refuse");
    // The message names the source path `S.t.f0`, not the generated
    // `ST.field_1`, and its advice is for a tuple field.
    assert!(
        error.message.contains("S.t.f0 is an optional array")
            && !error.message.contains("ST.field_1")
            && error.message.contains("from the tuple field")
            && error.message.contains("ADR-0013 decision 7"),
        "got: {}",
        error.message
    );

    let map = struct_package(
        "S",
        "t",
        1,
        tuple_of(vec![optional(map_of(
            v2::PrimitiveType::String,
            float64_type(),
        ))]),
    );
    let error = generate(&map).expect_err("must refuse");
    assert!(
        error.message.contains("S.t.f0 is an optional map")
            && !error.message.contains("ST.field_1")
            && error.message.contains("from the tuple field")
            && error.message.contains("ADR-0013 decision 7"),
        "got: {}",
        error.message
    );
}

#[test]
fn the_backend_refuses_an_optional_collection_exactly_where_the_sizer_gives_no_bound() {
    // The optional array or map rule is read by two callers: this backend,
    // which refuses the field, and the proto3 sizer in `ridl-ir`, which gives
    // the payload no bound. A payload the backend will not emit must have no
    // proto3 row in the catalog. Over the shapes below, which hold no other
    // member the sizer leaves unbounded, the backend emits exactly the
    // payloads the sizer bounds: an array, a map and a scalar, optional and
    // required, as a struct field, a tuple field, and a field of a tuple
    // nested in a tuple.
    use ridl_ir::projection::size::{Ctx, Encoding, PayloadShape, SizeState, size_state};

    let shapes = [
        ("array", array_of(float64_type())),
        ("map", map_of(v2::PrimitiveType::Integer, float64_type())),
        ("scalar", float64_type()),
    ];
    for (kind, ty) in shapes {
        for is_optional in [false, true] {
            let ty = if is_optional {
                optional(ty.clone())
            } else {
                ty.clone()
            };
            for depth in 0..3 {
                let mut field = ty.clone();
                for _ in 0..depth {
                    field = tuple_of(vec![field]);
                }
                let package = struct_package("S", "t", 1, field);
                let emitted = generate(&package).is_ok();
                let others: [&v2::Package; 0] = [];
                let ctx = Ctx::new(&package, &others);
                let state = size_state(&package, &PayloadShape::Named("S"), &ctx, Encoding::Proto3);
                assert_eq!(
                    emitted,
                    matches!(state, SizeState::Bounded(_)),
                    "{kind}, optional {is_optional}, tuple depth {depth}: \
                     the backend emits {emitted}, the sizer answers {state:?}"
                );
                assert_eq!(
                    emitted,
                    !(is_optional && kind != "scalar"),
                    "{kind}, optional {is_optional}, tuple depth {depth}"
                );
            }
        }
    }
}

#[test]
fn an_induced_tuple_message_colliding_with_a_root_box_message_is_refused() {
    // `Wheel.speedBox` induces a message named `WheelSpeedBox`, and the named
    // scalar `WheelSpeed` generates its root box message of that same name.
    let package = v2::Package {
        name: "veh.common".to_string(),
        decls: vec![
            v2::Decl {
                name: "WheelSpeed".to_string(),
                kind: Some(v2::decl::Kind::TypeDef(speed_type_def())),
                ..Default::default()
            },
            v2::Decl {
                name: "Wheel".to_string(),
                kind: Some(v2::decl::Kind::StructDef(v2::StructDef {
                    members: vec![field_member("speedBox", 1, tuple_of(vec![float64_type()]))],
                    fixed_layout: false,
                })),
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let error = generate(&package).expect_err("must refuse");
    assert!(
        error.message.contains("`WheelSpeedBox` is claimed twice"),
        "got: {}",
        error.message
    );
    assert!(
        error.message.contains("the proto3 root of `WheelSpeed`"),
        "got: {}",
        error.message
    );
    assert!(error.message.contains("tuple"), "got: {}", error.message);
}

#[test]
fn a_bare_integer_field_projects_to_sint64() {
    // A named scalar over `integer` is `sint64`; the bare spelling must agree
    // (ADR-0013 decision 4, typl Appendix D).
    let package = struct_package("S", "a", 1, int64_type());
    let generated = generate(&package).expect("generate");
    assert!(
        generated.proto_source.contains("sint64 a = 1;"),
        "got:\n{}",
        generated.proto_source
    );
    compile_with_protox("veh.common.proto", &generated.proto_source);
}

// ==========================================================================
// Name totality (final whole-branch review): every input below used to
// return Ok carrying a schema protox rejects. ADR-0016 decision 6's totality
// property covers names the same as numbers, so each is now either refused
// with a GenerateError or emitted in a form protox accepts.
// ==========================================================================

#[test]
fn an_optional_array_field_is_refused() {
    // `optional repeated` does not parse, and proto3 cannot mark a repeated
    // field absent in any other way (ADR-0013 decision 7's last clause).
    let mut ty = array_of(float64_type());
    ty.optional = true;
    let package = struct_package("Trace", "samples", 1, ty);
    let error = generate(&package).expect_err("must refuse");
    assert!(
        error.message.contains("Trace.samples is an optional array")
            && error
                .message
                .contains("cannot mark a repeated field absent")
            && error.message.contains("wrap the array in a struct"),
        "got: {}",
        error.message
    );
}

#[test]
fn an_optional_map_field_is_refused() {
    // A map field takes no label in proto3, so `?` has no realisation there
    // either (ADR-0013 decision 7's last clause).
    let mut ty = map_of(v2::PrimitiveType::String, float64_type());
    ty.optional = true;
    let package = struct_package("Index", "byName", 1, ty);
    let error = generate(&package).expect_err("must refuse");
    assert!(
        error.message.contains("Index.byName is an optional map")
            && error.message.contains("cannot mark a map field absent")
            && error.message.contains("wrap the map in a struct"),
        "got: {}",
        error.message
    );
}

#[test]
fn a_refusal_inside_a_nested_tuple_names_the_source_path() {
    // `S.t` holds a tuple whose field `f0` is a tuple whose field `f0` is an
    // optional array. The refusal names that source path, not the generated
    // `STField1.field_1`.
    let package = struct_package(
        "S",
        "t",
        1,
        tuple_of(vec![tuple_of(vec![optional(array_of(float64_type()))])]),
    );
    let error = generate(&package).expect_err("must refuse");
    assert!(
        error.message.contains("S.t.f0.f0 is an optional array")
            && error
                .message
                .contains("cannot mark a repeated field absent")
            && error.message.contains("from the tuple field"),
        "got: {}",
        error.message
    );
}

#[test]
fn an_array_of_arrays_in_a_tuple_field_names_the_source_path() {
    // A refusal raised while resolving a tuple field's type names the tuple
    // field's source path, `S.t.f0`, not the generated `ST.field_1`.
    let package = struct_package(
        "S",
        "t",
        1,
        tuple_of(vec![array_of(array_of(float64_type()))]),
    );
    let error = generate(&package).expect_err("must refuse");
    assert!(
        error.message.contains("S.t.f0 is an array of arrays"),
        "got: {}",
        error.message
    );
}

#[test]
fn a_union_arm_projecting_to_value_collides_with_the_oneof_wrapper() {
    // An oneof's name shares the enclosing message's symbol table with its
    // fields, and every union message wraps its arms in `oneof value`.
    let package = v2::Package {
        name: "veh.common".to_string(),
        decls: vec![
            v2::Decl {
                name: "Speed".to_string(),
                kind: Some(v2::decl::Kind::TypeDef(speed_type_def())),
                ..Default::default()
            },
            v2::Decl {
                name: "Resp".to_string(),
                kind: Some(v2::decl::Kind::UnionDef(v2::UnionDef {
                    arms: vec![v2::UnionArm {
                        name: "value".to_string(),
                        ordinal: 1,
                        type_ref: "Speed".to_string(),
                        doc: String::new(),
                        links: Vec::new(),
                        see: Vec::new(),
                        since: Vec::new(),
                    }],
                    is_result: false,
                    reserved: Vec::new(),
                })),
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let error = generate(&package).expect_err("must refuse");
    assert!(
        error.message.contains("`value` is claimed twice"),
        "got: {}",
        error.message
    );
    assert!(error.message.contains("oneof"), "got: {}", error.message);
}

#[test]
fn a_union_with_every_arm_retired_emits_reserved_and_no_oneof() {
    // Retiring the last live arm is an ordinary evolution state, and proto3
    // requires a oneof to hold at least one field — so the message keeps its
    // `reserved` statements and carries no `oneof` block at all.
    let package = v2::Package {
        name: "veh.common".to_string(),
        decls: vec![v2::Decl {
            name: "Legacy".to_string(),
            kind: Some(v2::decl::Kind::UnionDef(v2::UnionDef {
                arms: Vec::new(),
                is_result: false,
                reserved: vec![
                    v2::Reserved {
                        ordinal: 1,
                        ..Default::default()
                    },
                    v2::Reserved {
                        ordinal: 2,
                        ..Default::default()
                    },
                ],
            })),
            ..Default::default()
        }],
        ..Default::default()
    };
    let generated = generate(&package).expect("generate");
    assert!(
        generated
            .proto_source
            .contains("message Legacy {\n  reserved 1;\n  reserved 2;\n}"),
        "got:\n{}",
        generated.proto_source
    );
    assert!(
        !generated.proto_source.contains("oneof"),
        "got:\n{}",
        generated.proto_source
    );
    compile_with_protox("veh.common.proto", &generated.proto_source);
}

#[test]
fn an_enum_value_named_unspecified_collides_with_the_synthesized_zero() {
    // No declared zero, so `STATUS_UNSPECIFIED = 0` is synthesized — and the
    // declared value `unspecified` projects to the same name at value 1.
    let package = v2::Package {
        name: "veh.common".to_string(),
        decls: vec![v2::Decl {
            name: "Status".to_string(),
            kind: Some(v2::decl::Kind::EnumDef(v2::EnumDef {
                values: vec![
                    v2::EnumValue {
                        name: "unspecified".to_string(),
                        value: 1,
                        doc: String::new(),
                        links: Vec::new(),
                        see: Vec::new(),
                        since: Vec::new(),
                    },
                    v2::EnumValue {
                        name: "active".to_string(),
                        value: 2,
                        doc: String::new(),
                        links: Vec::new(),
                        see: Vec::new(),
                        since: Vec::new(),
                    },
                ],
                reserved: Vec::new(),
                open: false,
            })),
            ..Default::default()
        }],
        ..Default::default()
    };
    let error = generate(&package).expect_err("must refuse");
    assert!(
        error
            .message
            .contains("`STATUS_UNSPECIFIED` is claimed twice"),
        "got: {}",
        error.message
    );
    assert!(
        error.message.contains("synthesized"),
        "got: {}",
        error.message
    );
}

#[test]
fn an_interaction_named_unspecified_collides_with_the_synthesized_zero() {
    // The identity table synthesizes `<PREFIX>_UNSPECIFIED = 0` because ridl
    // ordinals are 1-based — an interaction named `unspecified` projects to
    // the same member name.
    let package = v2::Package {
        name: "veh.cluster".to_string(),
        interfaces: vec![v2::Interface {
            name: "Status".to_string(),
            interactions: vec![signal_decl("unspecified", 1)],
            ..Default::default()
        }],
        ..Default::default()
    };
    let error = generate(&package).expect_err("must refuse");
    assert!(
        error
            .message
            .contains("`STATUS_ORDINAL_UNSPECIFIED` is claimed twice"),
        "got: {}",
        error.message
    );
}

#[test]
fn a_name_based_enum_tombstone_reserves_the_projected_name_not_zero() {
    // `reserved retired` in an enum body carries a name and no value
    // (`lower_reserved` leaves `value` unset), and no value may be invented
    // for it: a fabricated `reserved 0;` claims the live declared zero a
    // second time, which protox rejects. proto3's own name reservation
    // carries the retired name instead.
    let package = v2::Package {
        name: "veh.common".to_string(),
        decls: vec![v2::Decl {
            name: "Mode".to_string(),
            kind: Some(v2::decl::Kind::EnumDef(v2::EnumDef {
                values: vec![
                    v2::EnumValue {
                        name: "OFF".to_string(),
                        value: 0,
                        doc: String::new(),
                        links: Vec::new(),
                        see: Vec::new(),
                        since: Vec::new(),
                    },
                    v2::EnumValue {
                        name: "ON".to_string(),
                        value: 1,
                        doc: String::new(),
                        links: Vec::new(),
                        see: Vec::new(),
                        since: Vec::new(),
                    },
                ],
                reserved: vec![v2::Reserved {
                    ordinal: 0,
                    name: Some("retired".to_string()),
                    value: None,
                }],
                open: false,
            })),
            ..Default::default()
        }],
        ..Default::default()
    };
    let generated = generate(&package).expect("generate");
    assert!(
        generated
            .proto_source
            .contains("reserved \"MODE_RETIRED\";"),
        "got:\n{}",
        generated.proto_source
    );
    assert!(
        !generated.proto_source.contains("reserved 0;"),
        "a name-based tombstone must not fabricate value 0:\n{}",
        generated.proto_source
    );
    compile_with_protox("veh.common.proto", &generated.proto_source);
}

#[test]
fn a_name_based_enum_tombstone_colliding_with_a_live_value_is_refused() {
    // `protoc` rejects an enum value that uses a reserved name, so a
    // tombstone and a live value projecting to one name is refused rather
    // than emitted.
    let package = v2::Package {
        name: "veh.common".to_string(),
        decls: vec![v2::Decl {
            name: "Mode".to_string(),
            kind: Some(v2::decl::Kind::EnumDef(v2::EnumDef {
                values: vec![v2::EnumValue {
                    name: "fooBar".to_string(),
                    value: 0,
                    doc: String::new(),
                    links: Vec::new(),
                    see: Vec::new(),
                    since: Vec::new(),
                }],
                reserved: vec![v2::Reserved {
                    ordinal: 0,
                    name: Some("foo_bar".to_string()),
                    value: None,
                }],
                open: false,
            })),
            ..Default::default()
        }],
        ..Default::default()
    };
    let error = generate(&package).expect_err("must refuse");
    assert!(
        error
            .message
            .contains("both a live value and a reserved name"),
        "got: {}",
        error.message
    );
    assert!(
        error.message.contains("MODE_FOO_BAR"),
        "got: {}",
        error.message
    );
}

#[test]
fn two_enum_values_colliding_after_the_transform_are_refused() {
    // proto3 scopes enum values as siblings of the enum, and the pinned
    // transform maps `fooBar` and `foo_bar` to one SCREAMING_SNAKE name.
    let package = v2::Package {
        name: "veh.common".to_string(),
        decls: vec![v2::Decl {
            name: "E".to_string(),
            kind: Some(v2::decl::Kind::EnumDef(v2::EnumDef {
                values: vec![
                    v2::EnumValue {
                        name: "fooBar".to_string(),
                        value: 1,
                        doc: String::new(),
                        links: Vec::new(),
                        see: Vec::new(),
                        since: Vec::new(),
                    },
                    v2::EnumValue {
                        name: "foo_bar".to_string(),
                        value: 2,
                        doc: String::new(),
                        links: Vec::new(),
                        see: Vec::new(),
                        since: Vec::new(),
                    },
                ],
                reserved: Vec::new(),
                open: false,
            })),
            ..Default::default()
        }],
        ..Default::default()
    };
    let error = generate(&package).expect_err("must refuse");
    assert!(
        error.message.contains("`E_FOO_BAR` is claimed twice"),
        "got: {}",
        error.message
    );
}

#[test]
fn two_union_arms_colliding_after_the_transform_are_refused() {
    let package = v2::Package {
        name: "veh.common".to_string(),
        decls: vec![
            v2::Decl {
                name: "Speed".to_string(),
                kind: Some(v2::decl::Kind::TypeDef(speed_type_def())),
                ..Default::default()
            },
            v2::Decl {
                name: "GearIndex".to_string(),
                kind: Some(v2::decl::Kind::TypeDef(gear_index_type_def())),
                ..Default::default()
            },
            v2::Decl {
                name: "U".to_string(),
                kind: Some(v2::decl::Kind::UnionDef(v2::UnionDef {
                    arms: vec![
                        v2::UnionArm {
                            name: "fooBar".to_string(),
                            ordinal: 1,
                            type_ref: "Speed".to_string(),
                            doc: String::new(),
                            links: Vec::new(),
                            see: Vec::new(),
                            since: Vec::new(),
                        },
                        v2::UnionArm {
                            name: "foo_bar".to_string(),
                            ordinal: 2,
                            type_ref: "GearIndex".to_string(),
                            doc: String::new(),
                            links: Vec::new(),
                            see: Vec::new(),
                            since: Vec::new(),
                        },
                    ],
                    is_result: false,
                    reserved: Vec::new(),
                })),
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let error = generate(&package).expect_err("must refuse");
    assert!(
        error.message.contains("`foo_bar` is claimed twice"),
        "got: {}",
        error.message
    );
}

#[test]
fn two_struct_fields_colliding_after_the_transform_are_refused() {
    // RIDL-149 refuses this for a compiled package; the backend refuses it
    // for IR handed to `generate` directly, so totality does not depend on
    // the caller having run the semantic pass.
    let package = v2::Package {
        name: "veh.common".to_string(),
        decls: vec![v2::Decl {
            name: "S".to_string(),
            kind: Some(v2::decl::Kind::StructDef(v2::StructDef {
                members: vec![
                    field_member("fooBar", 1, float64_type()),
                    field_member("foo_bar", 2, int64_type()),
                ],
                fixed_layout: false,
            })),
            ..Default::default()
        }],
        ..Default::default()
    };
    let error = generate(&package).expect_err("must refuse");
    assert!(
        error.message.contains("`foo_bar` is claimed twice"),
        "got: {}",
        error.message
    );
}

fn accessor_package(members: Vec<v2::StructMember>) -> v2::Package {
    v2::Package {
        name: "veh.common".to_string(),
        decls: vec![v2::Decl {
            name: "S".to_string(),
            kind: Some(v2::decl::Kind::StructDef(v2::StructDef {
                members,
                fixed_layout: false,
            })),
            ..Default::default()
        }],
        ..Default::default()
    }
}

fn assert_cpp_accessor_collision(
    members: Vec<v2::StructMember>,
    field: &str,
    other: &str,
    accessor: &str,
    previous_kind: &str,
) {
    let error =
        generate(&accessor_package(members)).expect_err("must refuse a C++ accessor collision");
    assert_cpp_accessor_message(&error.message, field, other, accessor, previous_kind);
}

fn assert_cpp_accessor_message(
    message: &str,
    field: &str,
    other: &str,
    accessor: &str,
    previous_kind: &str,
) {
    let expected = format!(
        "protoc's C++ accessor `{accessor}` for {field} of struct `S` collides with \
         the {previous_kind} for {other} of struct `S` in message `S`"
    );
    assert!(
        message.contains(&expected),
        "missing {expected:?}: {message}"
    );
    let unexpected_kind = match previous_kind {
        "getter" => "accessor",
        "accessor" => "getter",
        _ => panic!("unknown previous accessor kind: {previous_kind}"),
    };
    assert!(
        !message.contains(&format!("the {unexpected_kind} for")),
        "got: {message}"
    );
    assert!(
        !message.contains("proto3 rejects a name defined twice"),
        "got: {message}"
    );
}

#[test]
fn an_optional_field_before_its_has_getter_is_refused() {
    assert_cpp_accessor_collision(
        vec![
            field_member("x", 1, optional(float64_type())),
            field_member("hasX", 2, int64_type()),
        ],
        "field `x`",
        "field `hasX`",
        "has_x()",
        "accessor",
    );
}

#[test]
fn an_optional_field_after_its_has_getter_is_refused() {
    assert_cpp_accessor_collision(
        vec![
            field_member("hasX", 1, int64_type()),
            field_member("x", 2, optional(float64_type())),
        ],
        "field `x`",
        "field `hasX`",
        "has_x()",
        "accessor",
    );
}

#[test]
fn an_array_field_before_its_size_getter_is_refused() {
    assert_cpp_accessor_collision(
        vec![
            field_member("x", 1, array_of(float64_type())),
            field_member("xSize", 2, int64_type()),
        ],
        "field `x`",
        "field `xSize`",
        "x_size()",
        "accessor",
    );
}

#[test]
fn an_array_field_after_its_size_getter_is_refused() {
    assert_cpp_accessor_collision(
        vec![
            field_member("xSize", 1, int64_type()),
            field_member("x", 2, array_of(float64_type())),
        ],
        "field `x`",
        "field `xSize`",
        "x_size()",
        "accessor",
    );
}

#[test]
fn a_map_field_before_its_size_getter_is_refused() {
    assert_cpp_accessor_collision(
        vec![
            field_member("x", 1, map_of(v2::PrimitiveType::String, float64_type())),
            field_member("xSize", 2, int64_type()),
        ],
        "field `x`",
        "field `xSize`",
        "x_size()",
        "accessor",
    );
}

#[test]
fn a_map_field_after_its_size_getter_is_refused() {
    assert_cpp_accessor_collision(
        vec![
            field_member("xSize", 1, int64_type()),
            field_member("x", 2, map_of(v2::PrimitiveType::String, float64_type())),
        ],
        "field `x`",
        "field `xSize`",
        "x_size()",
        "accessor",
    );
}

#[test]
fn two_derived_cpp_accessors_colliding_are_refused() {
    for reverse in [false, true] {
        let mut members = vec![
            field_member("a_size", 1, optional(float64_type())),
            field_member("has_a", 2, array_of(float64_type())),
        ];
        if reverse {
            members.reverse();
        }
        let (field, other) = if reverse {
            ("field `a_size`", "field `has_a`")
        } else {
            ("field `has_a`", "field `a_size`")
        };
        assert_cpp_accessor_collision(members, field, other, "has_a_size()", "accessor");
    }
}

#[test]
fn a_map_and_an_optional_field_with_colliding_derived_cpp_accessors_are_refused() {
    for reverse in [false, true] {
        let mut members = vec![
            field_member("a_size", 1, optional(float64_type())),
            field_member(
                "has_a",
                2,
                map_of(v2::PrimitiveType::String, float64_type()),
            ),
        ];
        let (field, other) = if reverse {
            members.reverse();
            ("field `a_size`", "field `has_a`")
        } else {
            ("field `has_a`", "field `a_size`")
        };
        assert_cpp_accessor_collision(members, field, other, "has_a_size()", "accessor");
    }
}

#[test]
fn an_optional_multi_word_field_beside_its_has_getter_is_refused() {
    for reverse in [false, true] {
        let mut members = vec![
            field_member("fooBar", 1, optional(float64_type())),
            field_member("hasFooBar", 2, int64_type()),
        ];
        if reverse {
            members.reverse();
        }
        assert_cpp_accessor_collision(
            members,
            "field `fooBar`",
            "field `hasFooBar`",
            "has_foo_bar()",
            "accessor",
        );
    }
}

#[test]
fn cpp_keywords_beside_their_escaped_getters_are_refused() {
    // Keep this list equal to cpp_field_name's keyword list in lib.rs, excluding
    // NULL, which cannot match a snake_case field name.
    const KEYWORDS: [&str; 93] = [
        "alignas",
        "alignof",
        "and",
        "and_eq",
        "asm",
        "assert",
        "auto",
        "bitand",
        "bitor",
        "bool",
        "break",
        "case",
        "catch",
        "char",
        "class",
        "compl",
        "const",
        "constexpr",
        "const_cast",
        "continue",
        "decltype",
        "default",
        "delete",
        "do",
        "double",
        "dynamic_cast",
        "else",
        "enum",
        "explicit",
        "export",
        "extern",
        "false",
        "float",
        "for",
        "friend",
        "goto",
        "if",
        "inline",
        "int",
        "long",
        "mutable",
        "namespace",
        "new",
        "noexcept",
        "not",
        "not_eq",
        "nullptr",
        "operator",
        "or",
        "or_eq",
        "private",
        "protected",
        "public",
        "register",
        "reinterpret_cast",
        "return",
        "short",
        "signed",
        "sizeof",
        "static",
        "static_assert",
        "static_cast",
        "struct",
        "switch",
        "template",
        "this",
        "thread_local",
        "throw",
        "true",
        "try",
        "typedef",
        "typeid",
        "typename",
        "union",
        "unsigned",
        "using",
        "virtual",
        "void",
        "volatile",
        "wchar_t",
        "while",
        "xor",
        "xor_eq",
        "char8_t",
        "char16_t",
        "char32_t",
        "concept",
        "consteval",
        "constinit",
        "co_await",
        "co_return",
        "co_yield",
        "requires",
    ];
    let unique: std::collections::BTreeSet<_> = KEYWORDS.iter().collect();
    assert_eq!(unique.len(), KEYWORDS.len(), "duplicate C++ keyword");
    for keyword in KEYWORDS {
        let escaped = format!("{keyword}_");
        for reverse in [false, true] {
            let mut members = vec![
                field_member(keyword, 1, float64_type()),
                field_member(&escaped, 2, int64_type()),
            ];
            let (field, other) = if reverse {
                members.reverse();
                (keyword, escaped.as_str())
            } else {
                (escaped.as_str(), keyword)
            };
            assert_cpp_accessor_collision(
                members,
                &format!("field `{field}`"),
                &format!("field `{other}`"),
                &format!("{escaped}()"),
                "getter",
            );
        }
    }
}

#[test]
fn an_optional_cpp_keyword_beside_an_unescaped_has_getter_still_generates() {
    for reverse in [false, true] {
        let mut members = vec![
            field_member("class", 1, optional(float64_type())),
            field_member("hasClass", 2, int64_type()),
        ];
        if reverse {
            members.reverse();
        }
        let generated = generate(&accessor_package(members))
            .expect("class has has_class_(), distinct from has_class()");
        assert!(
            generated
                .proto_source
                .contains("optional double class = 1;")
        );
        assert!(generated.proto_source.contains("sint64 has_class = 2;"));
        compile_with_protox("veh.common.proto", &generated.proto_source);
    }
}

#[test]
fn an_optional_cpp_keyword_beside_its_escaped_has_getter_is_refused() {
    for reverse in [false, true] {
        let mut members = vec![
            field_member("class", 1, optional(float64_type())),
            field_member("hasClass_", 2, int64_type()),
        ];
        if reverse {
            members.reverse();
        }
        let error = generate(&accessor_package(members))
            .expect_err("class and hasClass_ both give has_class_()");
        for text in [
            "field `class`",
            "field `hasClass_`",
            "has_class_()",
            "C++ accessor",
        ] {
            assert!(error.message.contains(text), "got: {}", error.message);
        }
    }
}

#[test]
fn a_repeated_cpp_keyword_beside_an_unescaped_size_getter_still_generates() {
    for ty in [
        array_of(float64_type()),
        map_of(v2::PrimitiveType::String, float64_type()),
    ] {
        for other in ["classSize", "class_size", "class_Size"] {
            for reverse in [false, true] {
                let mut members = vec![
                    field_member("class", 1, ty.clone()),
                    field_member(other, 2, int64_type()),
                ];
                if reverse {
                    members.reverse();
                }
                let generated = generate(&accessor_package(members))
                    .expect("class has class__size(), distinct from class_size()");
                assert!(generated.proto_source.contains("sint64 class_size = 2;"));
                compile_with_protox("veh.common.proto", &generated.proto_source);
            }
        }
    }
}

#[test]
fn a_repeated_cpp_keyword_beside_its_escaped_size_getter_is_refused() {
    for ty in [
        array_of(float64_type()),
        map_of(v2::PrimitiveType::String, float64_type()),
    ] {
        for reverse in [false, true] {
            let mut members = vec![
                field_member("class", 1, ty.clone()),
                field_member("class__size", 2, int64_type()),
            ];
            if reverse {
                members.reverse();
            }
            let error = generate(&accessor_package(members))
                .expect_err("class and class__size both give class__size()");
            for text in [
                "field `class`",
                "field `class__size`",
                "class__size()",
                "C++ accessor",
            ] {
                assert!(error.message.contains(text), "got: {}", error.message);
            }
        }
    }
}

#[test]
fn a_double_underscore_size_getter_collision_is_reachable_from_source() {
    let compiled = ridlc::compile(
        "accessors.typl",
        "package veh.common
        /// A bounded value.
        type Number : integer [0..100]
        /// A message with colliding C++ accessors.
        struct S {
            /// Repeated values.
            class : [Number; 2]
            /// A scalar with the repeated field's size accessor name.
            class__size : Number
        }",
    );
    assert!(
        compiled.diagnostics.is_empty(),
        "{:?}",
        compiled.diagnostics
    );
    let error = generate(&compiled.package).expect_err("must refuse class__size() collision");
    assert!(error.message.contains("class__size()"), "{}", error.message);
}

#[test]
fn accessor_names_without_a_colliding_field_still_generate() {
    for (name, ty, emitted) in [
        ("x", optional(float64_type()), "optional double x = 1;"),
        ("hasX", int64_type(), "sint64 has_x = 1;"),
        ("x", array_of(float64_type()), "repeated double x = 1;"),
        (
            "x",
            map_of(v2::PrimitiveType::String, float64_type()),
            "map<string, double> x = 1;",
        ),
        ("xSize", int64_type(), "sint64 x_size = 1;"),
    ] {
        let generated =
            generate(&accessor_package(vec![field_member(name, 1, ty)])).expect("generate");
        assert!(
            generated.proto_source.contains(emitted),
            "got: {}",
            generated.proto_source
        );
        compile_with_protox("veh.common.proto", &generated.proto_source);
    }
}

#[test]
fn a_non_optional_scalar_beside_has_x_still_generates() {
    for reverse in [false, true] {
        let mut members = vec![
            field_member("x", 1, float64_type()),
            field_member("hasX", 2, int64_type()),
        ];
        if reverse {
            members.reverse();
        }
        let generated = generate(&accessor_package(members)).expect("generate without presence");
        assert!(generated.proto_source.contains("double x = 1;"));
        assert!(generated.proto_source.contains("sint64 has_x = 2;"));
        compile_with_protox("veh.common.proto", &generated.proto_source);
    }
}

#[test]
fn a_singular_message_field_beside_has_x_still_generates() {
    for reverse in [false, true] {
        let mut members = vec![
            field_member("x", 1, named_type("SomeStruct")),
            field_member("hasX", 2, int64_type()),
        ];
        if reverse {
            members.reverse();
        }
        let mut package = accessor_package(members);
        package.decls.push(v2::Decl {
            name: "SomeStruct".to_string(),
            kind: Some(v2::decl::Kind::StructDef(v2::StructDef::default())),
            ..Default::default()
        });
        let generated = generate(&package).expect("implicit message presence is outside the check");
        assert!(generated.proto_source.contains("SomeStruct x = 1;"));
        assert!(generated.proto_source.contains("sint64 has_x = 2;"));
        compile_with_protox("veh.common.proto", &generated.proto_source);
    }
}

#[test]
fn a_union_typed_field_beside_has_x_still_generates() {
    for reverse in [false, true] {
        let mut members = vec![
            field_member("x", 1, named_type("SomeUnion")),
            field_member("hasX", 2, int64_type()),
        ];
        if reverse {
            members.reverse();
        }
        let mut package = accessor_package(members);
        package.decls.push(v2::Decl {
            name: "SomeUnion".to_string(),
            kind: Some(v2::decl::Kind::UnionDef(v2::UnionDef::default())),
            ..Default::default()
        });
        let generated = generate(&package).expect("union presence is outside the accessor check");
        assert!(generated.proto_source.contains("SomeUnion x = 1;"));
        assert!(generated.proto_source.contains("sint64 has_x = 2;"));
        assert!(generated.proto_source.contains("message SomeUnion {\n}"));
        compile_with_protox("veh.common.proto", &generated.proto_source);
    }
}

#[test]
fn a_tuple_typed_field_beside_has_x_still_generates() {
    for reverse in [false, true] {
        let mut members = vec![
            field_member("x", 1, tuple_of(vec![float64_type(), int64_type()])),
            field_member("hasX", 2, int64_type()),
        ];
        if reverse {
            members.reverse();
        }
        let generated = generate(&accessor_package(members))
            .expect("tuple presence is outside the accessor check");
        assert!(generated.proto_source.contains("SX x = 1;"));
        assert!(generated.proto_source.contains("sint64 has_x = 2;"));
        assert!(
            generated
                .proto_source
                .contains("message SX {\n  double field_1 = 1;\n  sint64 field_2 = 2;\n}")
        );
        compile_with_protox("veh.common.proto", &generated.proto_source);
    }
}

#[test]
fn a_foreign_message_field_beside_has_x_still_generates() {
    let foreign = v2::Package {
        name: "veh.other".to_string(),
        decls: vec![v2::Decl {
            name: "SomeStruct".to_string(),
            kind: Some(v2::decl::Kind::StructDef(v2::StructDef::default())),
            ..Default::default()
        }],
        ..Default::default()
    };
    let foreign_generated = generate(&foreign).expect("generate foreign message");
    assert!(
        foreign_generated
            .proto_source
            .contains("message SomeStruct {\n}")
    );
    compile_with_protox("veh.other.proto", &foreign_generated.proto_source);
    for reverse in [false, true] {
        let mut members = vec![
            field_member("x", 1, named_type("veh.other.SomeStruct")),
            field_member("hasX", 2, int64_type()),
        ];
        if reverse {
            members.reverse();
        }
        let generated = generate_with(&accessor_package(members), &[&foreign])
            .expect("foreign message presence is outside the accessor check");
        assert!(
            generated
                .proto_source
                .contains("import \"veh.other.proto\";")
        );
        assert!(
            generated
                .proto_source
                .contains("veh.other.SomeStruct x = 1;")
        );
        assert!(generated.proto_source.contains("sint64 has_x = 2;"));
        compile_with_protox_and_siblings(
            "veh.common.proto",
            &generated.proto_source,
            &[("veh.other.proto", &foreign_generated.proto_source)],
        );
    }
}

#[test]
fn an_optional_message_field_beside_its_has_getter_is_refused() {
    for reverse in [false, true] {
        let mut members = vec![
            field_member("x", 1, optional(named_type("SomeStruct"))),
            field_member("hasX", 2, int64_type()),
        ];
        if reverse {
            members.reverse();
        }
        let mut package = accessor_package(members);
        package.decls.push(v2::Decl {
            name: "SomeStruct".to_string(),
            kind: Some(v2::decl::Kind::StructDef(v2::StructDef::default())),
            ..Default::default()
        });
        let error = generate(&package).expect_err("must refuse explicit optional message presence");
        assert_cpp_accessor_message(
            &error.message,
            "field `x`",
            "field `hasX`",
            "has_x()",
            "accessor",
        );
    }
}

#[test]
fn scalar_union_arms_x_and_has_x_still_generate() {
    for reverse in [false, true] {
        let mut arms = vec![
            v2::UnionArm {
                name: "x".to_string(),
                ordinal: 1,
                type_ref: "Speed".to_string(),
                ..Default::default()
            },
            v2::UnionArm {
                name: "hasX".to_string(),
                ordinal: 2,
                type_ref: "Speed".to_string(),
                ..Default::default()
            },
        ];
        if reverse {
            arms.reverse();
        }
        let package = v2::Package {
            name: "veh.common".to_string(),
            decls: vec![
                v2::Decl {
                    name: "Speed".to_string(),
                    kind: Some(v2::decl::Kind::TypeDef(speed_type_def())),
                    ..Default::default()
                },
                v2::Decl {
                    name: "U".to_string(),
                    kind: Some(v2::decl::Kind::UnionDef(v2::UnionDef {
                        arms,
                        ..Default::default()
                    })),
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        let generated =
            generate(&package).expect("scalar union arms are outside the accessor check");
        assert!(
            generated
                .proto_source
                .contains("message U {\n  oneof value {")
        );
        assert!(generated.proto_source.contains("double x = 1;"));
        assert!(generated.proto_source.contains("double has_x = 2;"));
        compile_with_protox("veh.common.proto", &generated.proto_source);
    }
}

#[test]
fn union_arms_x_and_has_x_still_generate() {
    for reverse in [false, true] {
        let mut arms = vec![
            v2::UnionArm {
                name: "x".to_string(),
                ordinal: 1,
                type_ref: "SomeStruct".to_string(),
                ..Default::default()
            },
            v2::UnionArm {
                name: "hasX".to_string(),
                ordinal: 2,
                type_ref: "SomeStruct".to_string(),
                ..Default::default()
            },
        ];
        if reverse {
            arms.reverse();
        }
        let package = v2::Package {
            name: "veh.common".to_string(),
            decls: vec![
                v2::Decl {
                    name: "SomeStruct".to_string(),
                    kind: Some(v2::decl::Kind::StructDef(v2::StructDef::default())),
                    ..Default::default()
                },
                v2::Decl {
                    name: "U".to_string(),
                    kind: Some(v2::decl::Kind::UnionDef(v2::UnionDef {
                        arms,
                        ..Default::default()
                    })),
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        let generated = generate(&package).expect("union arms are outside the accessor check");
        assert!(generated.proto_source.contains("SomeStruct x = 1;"));
        assert!(generated.proto_source.contains("SomeStruct has_x = 2;"));
        compile_with_protox("veh.common.proto", &generated.proto_source);
    }
}

#[test]
fn a_non_repeated_field_beside_x_size_still_generates() {
    for ty in [float64_type(), optional(float64_type())] {
        for reverse in [false, true] {
            let mut members = vec![
                field_member("x", 1, ty.clone()),
                field_member("xSize", 2, int64_type()),
            ];
            if reverse {
                members.reverse();
            }
            let generated =
                generate(&accessor_package(members)).expect("generate without repetition");
            assert!(generated.proto_source.contains("double x = 1;"));
            assert!(generated.proto_source.contains("sint64 x_size = 2;"));
            compile_with_protox("veh.common.proto", &generated.proto_source);
        }
    }
}

#[test]
fn a_declared_type_colliding_with_a_generated_ordinal_table_is_refused() {
    // The identity table for interface `Foo` is a package-level enum named
    // `FooOrdinal` — a declared type of that name is a redefinition.
    let package = v2::Package {
        name: "veh.cluster".to_string(),
        decls: vec![v2::Decl {
            name: "FooOrdinal".to_string(),
            kind: Some(v2::decl::Kind::EnumDef(v2::EnumDef {
                values: vec![v2::EnumValue {
                    name: "A".to_string(),
                    value: 0,
                    doc: String::new(),
                    links: Vec::new(),
                    see: Vec::new(),
                    since: Vec::new(),
                }],
                reserved: Vec::new(),
                open: false,
            })),
            ..Default::default()
        }],
        interfaces: vec![v2::Interface {
            name: "Foo".to_string(),
            interactions: vec![signal_decl("currentSpeed", 1)],
            ..Default::default()
        }],
        ..Default::default()
    };
    let error = generate(&package).expect_err("must refuse");
    assert!(
        error.message.contains("`FooOrdinal` is claimed twice"),
        "got: {}",
        error.message
    );
    assert!(
        error.message.contains("ordinal table"),
        "got: {}",
        error.message
    );
}

#[test]
fn an_induced_tuple_message_colliding_with_a_declared_type_is_refused() {
    // `Point.pair` induces a message named `PointPair`, and nothing keeps a
    // package from also declaring a struct of that name.
    let package = v2::Package {
        name: "veh.common".to_string(),
        decls: vec![
            v2::Decl {
                name: "PointPair".to_string(),
                kind: Some(v2::decl::Kind::StructDef(v2::StructDef {
                    members: vec![field_member("x", 1, float64_type())],
                    fixed_layout: false,
                })),
                ..Default::default()
            },
            v2::Decl {
                name: "Point".to_string(),
                kind: Some(v2::decl::Kind::StructDef(v2::StructDef {
                    members: vec![field_member(
                        "pair",
                        1,
                        tuple_of(vec![float64_type(), float64_type()]),
                    )],
                    fixed_layout: false,
                })),
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let error = generate(&package).expect_err("must refuse");
    assert!(
        error.message.contains("`PointPair` is claimed twice"),
        "got: {}",
        error.message
    );
    assert!(error.message.contains("tuple"), "got: {}", error.message);
}

#[test]
fn two_enums_sharing_a_prefix_collide_on_the_synthesized_zero() {
    // `HTTPServer` and `HttpServer` are distinct type names, but both take
    // the prefix `HTTP_SERVER` under the pinned transform, so both would
    // synthesize `HTTP_SERVER_UNSPECIFIED = 0` as package-scope siblings.
    let enum_with_one_value = |value_name: &str| v2::EnumDef {
        values: vec![v2::EnumValue {
            name: value_name.to_string(),
            value: 1,
            doc: String::new(),
            links: Vec::new(),
            see: Vec::new(),
            since: Vec::new(),
        }],
        reserved: Vec::new(),
        open: false,
    };
    let package = v2::Package {
        name: "veh.common".to_string(),
        decls: vec![
            v2::Decl {
                name: "HTTPServer".to_string(),
                kind: Some(v2::decl::Kind::EnumDef(enum_with_one_value("OK"))),
                ..Default::default()
            },
            v2::Decl {
                name: "HttpServer".to_string(),
                kind: Some(v2::decl::Kind::EnumDef(enum_with_one_value("BUSY"))),
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let error = generate(&package).expect_err("must refuse");
    assert!(
        error
            .message
            .contains("`HTTP_SERVER_UNSPECIFIED` is claimed twice"),
        "got: {}",
        error.message
    );
}

/// A signal interaction at `ordinal`. The kind is immaterial to tier 2: the
/// table is interface-wide and kind-blind (ridl §11, ADR-0013 decision 3).
fn signal_decl(name: &str, ordinal: u32) -> v2::Decl {
    v2::Decl {
        name: name.to_string(),
        ordinal,
        kind: Some(v2::decl::Kind::SignalDef(v2::SignalDef::default())),
        ..Default::default()
    }
}

fn reserved_decl(ordinal: u32) -> v2::Decl {
    v2::Decl {
        ordinal,
        kind: Some(v2::decl::Kind::ReservedSlot(v2::Reserved {
            ordinal,
            ..Default::default()
        })),
        ..Default::default()
    }
}

fn field_member(name: &str, ordinal: u32, r#type: v2::FieldType) -> v2::StructMember {
    v2::StructMember {
        member: Some(v2::struct_member::Member::Field(Box::new(v2::Field {
            name: name.to_string(),
            ordinal,
            r#type: Some(r#type),
            ..Default::default()
        }))),
    }
}

fn reserved_member(ordinal: u32) -> v2::StructMember {
    v2::StructMember {
        member: Some(v2::struct_member::Member::Reserved(v2::Reserved {
            ordinal,
            ..Default::default()
        })),
    }
}

/// A bare `float` field type — a direct primitive use, whose domain is
/// float64 (typl §4).
fn float64_type() -> v2::FieldType {
    v2::FieldType {
        optional: false,
        kind: Some(v2::field_type::Kind::Primitive(
            v2::PrimitiveType::Float as i32,
        )),
    }
}

/// A bare `integer` field type — a direct primitive use, whose domain is
/// int64 (typl §4).
fn int64_type() -> v2::FieldType {
    v2::FieldType {
        optional: false,
        kind: Some(v2::field_type::Kind::Primitive(
            v2::PrimitiveType::Integer as i32,
        )),
    }
}

fn named_type(name: &str) -> v2::FieldType {
    v2::FieldType {
        optional: false,
        kind: Some(v2::field_type::Kind::Named(name.to_string())),
    }
}

/// `type Speed : km/h [0.0..250.0]` as the checker lowers it: a unit backing
/// (which implies the float primitive, typl §5.1), the canonical constraint
/// strings, and the derived f64 width — no step is declared, and
/// `scalar::derive_float_width` gives f32 only when one is.
fn speed_type_def() -> v2::TypeDef {
    v2::TypeDef {
        backing: Some(v2::Backing {
            kind: Some(v2::backing::Kind::Unit("km/h".to_string())),
        }),
        constraint: Some(v2::Constraint {
            min: Some("0.0".to_string()),
            max: Some("250.0".to_string()),
            ..Default::default()
        }),
        width: Some(v2::type_def::Width::FloatWidth(v2::FloatWidth::F64 as i32)),
        ..Default::default()
    }
}

/// A signed 64-bit named scalar with no unit or constraint — enough to
/// resolve to proto3's `sint64` (typl Appendix D) without leaving a
/// constraint comment worth checking.
fn gear_index_type_def() -> v2::TypeDef {
    v2::TypeDef {
        width: Some(v2::type_def::Width::IntWidth(v2::IntWidth::I64 as i32)),
        ..Default::default()
    }
}

/// A package holding one struct `name` with one field `field_name`, at
/// `ordinal`, typed `r#type`.
fn struct_package(
    name: &str,
    field_name: &str,
    ordinal: u32,
    r#type: v2::FieldType,
) -> v2::Package {
    struct_package_in("veh.common", name, field_name, ordinal, r#type)
}

/// [`struct_package`], with the package name given explicitly rather than
/// fixed to `veh.common` — for a test that must control the referencing
/// package's own name, such as a cross-package reference.
fn struct_package_in(
    package_name: &str,
    name: &str,
    field_name: &str,
    ordinal: u32,
    r#type: v2::FieldType,
) -> v2::Package {
    v2::Package {
        name: package_name.to_string(),
        decls: vec![v2::Decl {
            name: name.to_string(),
            kind: Some(v2::decl::Kind::StructDef(v2::StructDef {
                members: vec![field_member(field_name, ordinal, r#type)],
                fixed_layout: false,
            })),
            ..Default::default()
        }],
        ..Default::default()
    }
}

/// A package holding one named scalar `decl_name`, typed `td` — a foreign
/// package a cross-package reference test resolves against, standing in for
/// a package another test compiled through [`generate`] into its own
/// `.proto` file.
fn typedef_package(package_name: &str, decl_name: &str, td: v2::TypeDef) -> v2::Package {
    v2::Package {
        name: package_name.to_string(),
        decls: vec![v2::Decl {
            name: decl_name.to_string(),
            kind: Some(v2::decl::Kind::TypeDef(td)),
            ..Default::default()
        }],
        ..Default::default()
    }
}

/// A stand-in for `ridl.std` (typl reference Appendix A): every one of its
/// members is a named scalar, never a struct, enum or union, so a
/// representative few — the identity type `Uuid`, and the two time types
/// `Duration` and `Timestamp` the pre-rework version of this backend wrongly
/// mapped onto a protobuf well-known type — are enough to exercise the
/// inlining path the ruling on Task 6 established. Hand-built IR, like every
/// other fixture in this file, rather than the real embedded asset: this
/// crate does not depend on `ridl-core`, and does not need to for a
/// structural fixture.
#[allow(deprecated)]
fn ridl_std_package() -> v2::Package {
    v2::Package {
        name: "ridl.std".to_string(),
        decls: vec![
            // type Uuid : string [36 matches UUID_PATTERN]
            v2::Decl {
                name: "Uuid".to_string(),
                kind: Some(v2::decl::Kind::TypeDef(v2::TypeDef {
                    backing: Some(v2::Backing {
                        kind: Some(v2::backing::Kind::Primitive(
                            v2::PrimitiveType::String as i32,
                        )),
                    }),
                    constraint: Some(v2::Constraint {
                        len_min: Some(36),
                        len_max: Some(36),
                        pattern_const: Some("UUID_PATTERN".to_string()),
                        ..Default::default()
                    }),
                    ..Default::default()
                })),
                ..Default::default()
            },
            // type Duration : ms [0.0..9223372036854775807] — no step, so
            // f64 (matching speed_type_def's derivation).
            v2::Decl {
                name: "Duration".to_string(),
                kind: Some(v2::decl::Kind::TypeDef(v2::TypeDef {
                    backing: Some(v2::Backing {
                        kind: Some(v2::backing::Kind::Unit("ms".to_string())),
                    }),
                    constraint: Some(v2::Constraint {
                        min: Some("0.0".to_string()),
                        max: Some("9223372036854775807".to_string()),
                        ..Default::default()
                    }),
                    width: Some(v2::type_def::Width::FloatWidth(v2::FloatWidth::F64 as i32)),
                    ..Default::default()
                })),
                ..Default::default()
            },
            // type Timestamp : integer [0..9223372036854775807] — the range
            // never goes negative, so an unsigned width.
            v2::Decl {
                name: "Timestamp".to_string(),
                kind: Some(v2::decl::Kind::TypeDef(v2::TypeDef {
                    constraint: Some(v2::Constraint {
                        min: Some("0".to_string()),
                        max: Some("9223372036854775807".to_string()),
                        ..Default::default()
                    }),
                    width: Some(v2::type_def::Width::IntWidth(v2::IntWidth::U64 as i32)),
                    ..Default::default()
                })),
                ..Default::default()
            },
        ],
        ..Default::default()
    }
}

/// A bounded array of `element` (typl §12.1). The bound is immaterial to
/// this backend — proto3's `repeated` carries no bound — so an arbitrary
/// non-degenerate one is used.
fn array_of(element: v2::FieldType) -> v2::FieldType {
    v2::FieldType {
        optional: false,
        kind: Some(v2::field_type::Kind::Array(Box::new(v2::ArrayType {
            element: Some(Box::new(element)),
            min: 0,
            max: 8,
        }))),
    }
}

/// A bounded map from a bare `key` primitive to `value` (typl §12.2). The
/// bound is immaterial here for the same reason as [`array_of`].
fn map_of(key: v2::PrimitiveType, value: v2::FieldType) -> v2::FieldType {
    map_keyed_by(
        v2::FieldType {
            optional: false,
            kind: Some(v2::field_type::Kind::Primitive(key as i32)),
        },
        value,
    )
}

/// [`map_of`], with the key given as any field type — for a key that is a
/// named declaration rather than a bare primitive.
fn map_keyed_by(key: v2::FieldType, value: v2::FieldType) -> v2::FieldType {
    v2::FieldType {
        optional: false,
        kind: Some(v2::field_type::Kind::Map(Box::new(v2::MapType {
            key: Some(Box::new(key)),
            value: Some(Box::new(value)),
            min: 0,
            max: 8,
        }))),
    }
}

/// An anonymous tuple of `fields`, in order (typl §11). Each tuple field
/// needs a source name of its own (typl §11 — positional access is not
/// permitted), but this backend generates positional `field_N` names
/// regardless of it, so the source name here is arbitrary.
fn tuple_of(fields: Vec<v2::FieldType>) -> v2::FieldType {
    v2::FieldType {
        optional: false,
        kind: Some(v2::field_type::Kind::Tuple(v2::TupleType {
            fields: fields
                .into_iter()
                .enumerate()
                .map(|(index, r#type)| v2::TupleField {
                    name: format!("f{index}"),
                    r#type: Some(r#type),
                })
                .collect(),
        })),
    }
}

#[test]
fn a_named_scalar_an_enum_and_an_enum_set_each_get_a_root_box_message() {
    // A payload of a named scalar, an enum or an enum set needs a message a
    // codec can encode, as FlatBuffers' box table gives one (ADR-0019
    // decision 8). The box holds one field `value = 1` of exactly the type and
    // comment a struct field of that type gets; a struct has a message of its
    // own and gets no box.
    let package = v2::Package {
        name: "veh.common".to_string(),
        decls: vec![
            v2::Decl {
                name: "Speed".to_string(),
                kind: Some(v2::decl::Kind::TypeDef(speed_type_def())),
                ..Default::default()
            },
            v2::Decl {
                name: "GearPosition".to_string(),
                kind: Some(v2::decl::Kind::EnumDef(v2::EnumDef {
                    values: vec![v2::EnumValue {
                        name: "PARK".to_string(),
                        value: 1,
                        doc: String::new(),
                        links: Vec::new(),
                        see: Vec::new(),
                        since: Vec::new(),
                    }],
                    reserved: Vec::new(),
                    open: false,
                })),
                ..Default::default()
            },
            v2::Decl {
                name: "Warnings".to_string(),
                kind: Some(v2::decl::Kind::EnumSetDef(v2::EnumSetDef {
                    backing_enum: None,
                    bits: vec![
                        v2::EnumValue {
                            name: "LOW_FUEL".to_string(),
                            value: 0,
                            doc: String::new(),
                            links: Vec::new(),
                            see: Vec::new(),
                            since: Vec::new(),
                        },
                        v2::EnumValue {
                            name: "DOOR_AJAR".to_string(),
                            value: 1,
                            doc: String::new(),
                            links: Vec::new(),
                            see: Vec::new(),
                            since: Vec::new(),
                        },
                    ],
                    width: v2::IntWidth::U32 as i32,
                    open: false,
                })),
                ..Default::default()
            },
            v2::Decl {
                name: "Reading".to_string(),
                kind: Some(v2::decl::Kind::StructDef(v2::StructDef {
                    members: vec![
                        field_member("speed", 1, named_type("Speed")),
                        field_member("pair", 2, tuple_of(vec![float64_type(), float64_type()])),
                    ],
                    fixed_layout: false,
                })),
                ..Default::default()
            },
        ],
        ..Default::default()
    };

    let generated = generate(&package).expect("generate");
    let source = &generated.proto_source;

    let speed_box = "\nmessage SpeedBox {\n  \
                     // Speed — km/h [0.0..250.0]\n  \
                     double value = 1;\n}\n";
    let gear_box = "\nmessage GearPositionBox {\n  GearPosition value = 1;\n}\n";
    let warnings_box = "\nmessage WarningsBox {\n  \
                        // LOW_FUEL = bit 0\n  \
                        // DOOR_AJAR = bit 1\n  \
                        uint32 value = 1;\n}\n";
    for expected in [speed_box, gear_box, warnings_box] {
        assert_eq!(
            source.matches(expected).count(),
            1,
            "expected exactly one of {expected:?}, got:\n{source}"
        );
    }
    assert!(!source.contains("ReadingBox"), "got:\n{source}");

    // Declared messages and enums first, then the boxes in declaration
    // order, then the induced tuple messages.
    let position = |needle: &str| {
        source
            .find(needle)
            .unwrap_or_else(|| panic!("{needle:?} is missing from:\n{source}"))
    };
    assert!(position("message Reading {") < position("message SpeedBox {"));
    assert!(position("message SpeedBox {") < position("message GearPositionBox {"));
    assert!(position("message GearPositionBox {") < position("message WarningsBox {"));
    assert!(position("message WarningsBox {") < position("message ReadingPair {"));

    compile_with_protox("veh.common.proto", source);
}

#[test]
fn a_declared_type_colliding_with_a_root_box_message_is_refused() {
    // `type Speed` generates `message SpeedBox`, and nothing keeps a package
    // from also declaring a struct of that name.
    let package = v2::Package {
        name: "veh.common".to_string(),
        decls: vec![
            v2::Decl {
                name: "Speed".to_string(),
                kind: Some(v2::decl::Kind::TypeDef(speed_type_def())),
                ..Default::default()
            },
            v2::Decl {
                name: "SpeedBox".to_string(),
                kind: Some(v2::decl::Kind::StructDef(v2::StructDef {
                    members: vec![field_member("x", 1, float64_type())],
                    fixed_layout: false,
                })),
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let error = generate(&package).expect_err("must refuse");
    assert!(
        error.message.contains("`SpeedBox` is claimed twice"),
        "got: {}",
        error.message
    );
    assert!(
        error.message.contains("struct `SpeedBox`"),
        "got: {}",
        error.message
    );
    assert!(
        error.message.contains("the proto3 root of `Speed`"),
        "got: {}",
        error.message
    );
}

#[test]
fn an_enum_states_whether_it_is_strict_or_open() {
    for (open, comment) in [
        (
            false,
            "// strict: a value outside this list is not valid\nenum Gear {",
        ),
        (
            true,
            "// open: a value outside this list is valid and is kept\nenum Gear {",
        ),
    ] {
        let package = v2::Package {
            name: "veh.common".to_string(),
            decls: vec![v2::Decl {
                name: "Gear".to_string(),
                kind: Some(v2::decl::Kind::EnumDef(v2::EnumDef {
                    values: vec![v2::EnumValue {
                        name: "PARK".to_string(),
                        value: 0,
                        doc: String::new(),
                        links: Vec::new(),
                        see: Vec::new(),
                        since: Vec::new(),
                    }],
                    reserved: Vec::new(),
                    open,
                })),
                ..Default::default()
            }],
            ..Default::default()
        };
        let generated = generate(&package).expect("generate");
        assert!(
            generated.proto_source.contains(comment),
            "got:\n{}",
            generated.proto_source
        );
        compile_with_protox("veh.common.proto", &generated.proto_source);
    }
}

#[test]
fn proto_backend_refuses_enum_values_outside_int32() {
    // Source admits retired int64 values; live values outside int32 require hand-built IR.
    for value in [-2147483649_i64, -2147483648, 2147483647, 2147483648] {
        for retired in [true, false] {
            let source = if retired {
                format!("package app\nenum E {{ reserved {value}, A = 0 }}\n")
            } else {
                "package app\nenum E { A = 0 }\n".to_string()
            };
            let output = ridlc::compile("enum.typl", &source);
            assert!(
                !output
                    .diagnostics
                    .iter()
                    .any(|d| d.severity == ridl_core::diag::Severity::Error),
                "{:?}",
                output.diagnostics
            );
            let mut package = output.package;
            if !retired {
                let def = package
                    .decls
                    .iter_mut()
                    .find_map(|decl| match decl.kind.as_mut() {
                        Some(v2::decl::Kind::EnumDef(def)) => Some(def),
                        _ => None,
                    })
                    .expect("enum");
                def.values[0].value = value;
            }
            if i32::try_from(value).is_ok() {
                let generated = generate(&package).expect("int32 boundaries must be accepted");
                assert!(generated.proto_source.contains(&value.to_string()));
                compile_with_protox("app.proto", &generated.proto_source);
                continue;
            }
            let error = generate(&package).expect_err("outside int32 must be refused");
            assert!(
                error.message.contains("int32"),
                "retired={retired}, value={value}: {}",
                error.message
            );
            assert!(
                error.message.contains(&value.to_string()),
                "{}",
                error.message
            );
        }
    }
}

fn inline_package(package: &str, service: &str) -> v2::Package {
    v2::Package {
        name: package.to_owned(),
        services: vec![v2::Service {
            name: service.to_owned(),
            shapes: vec![v2::ServiceShape {
                kind: Some(v2::service_shape::Kind::Inline(v2::Interface {
                    interactions: vec![signal_decl("cabinTemp", 1)],
                    ..Default::default()
                })),
            }],
            ..Default::default()
        }],
        ..Default::default()
    }
}

#[test]
fn a_global_name_outside_its_old_prefix_moves_the_identifiers() {
    // ADR-0034: veh.hvac.cabin in veh.cluster becomes HvacCabin.
    let before = generate(&inline_package("veh.cluster", "veh.hvac.cabin")).unwrap();
    let after = generate(&inline_package("veh.cluster", "veh.cluster.HvacCabin")).unwrap();
    assert!(before.proto_source.contains("enum VehHvacCabinOrdinal {"));
    assert!(
        after
            .proto_source
            .contains("enum VehClusterHvacCabinOrdinal {")
    );
    assert!(!after.proto_source.contains("enum VehHvacCabinOrdinal {"));
}

#[test]
fn a_package_prefixed_rename_keeps_the_generated_identifiers() {
    let before = generate(&inline_package("veh.cluster", "veh.cluster.wheels")).unwrap();
    let after = generate(&inline_package("veh.cluster", "veh.cluster.Wheels")).unwrap();
    assert!(
        after
            .proto_source
            .contains("enum VehClusterWheelsOrdinal {")
    );
    assert_eq!(before.proto_source, after.proto_source);
}

#[test]
fn match_clauses_render_every_clause_in_order() {
    let c = v2::Constraint {
        len_min: Some(0),
        len_max: Some(8),
        matches: vec![
            v2::Match {
                pattern: Some("/a/".into()),
                pattern_const: None,
            },
            v2::Match {
                pattern: Some("/b/".into()),
                pattern_const: Some("P".into()),
            },
        ],
        ..Default::default()
    };
    assert_eq!(super::render_constraint(&c), "[0..8] match /a/ match P");
}

/// A collision whose site no walk reaches refuses the package all the same.
#[test]
fn a_refusal_the_walks_did_not_reach_is_returned() {
    use super::Names;
    use ridl_ir::codegen::proto3_names::{self, Site};

    let names = Names(Some(proto3_names::Refusal {
        at: Site::Declaration(99),
        message: "a collision".to_string(),
    }));
    names
        .at(Site::Declaration(0))
        .expect("the site is another one");
    assert_eq!(names.finish().unwrap_err().message, "a collision");
}

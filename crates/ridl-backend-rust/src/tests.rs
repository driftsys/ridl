//! Backend tests: per-construct snapshots, the Appendix B rustc-compile proof,
//! Default derivation behaviour (the leaf-recursion rule), and the C header
//! snapshot.

use super::{
    Ctx, Generated, WireEncoding, check_flatbuffers_bound, generate, generate_face_with,
    generate_pipeline,
};
use ridl_ir::v2;

// ---------------------------------------------------------------------------
// Fixture builders.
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

/// A `string`-backed named scalar carrying typl §4.4's default `[0..256]`
/// length bound.
///
/// The checker always materializes that bound (TYPL-103), so IR that reaches
/// a backend always has one; a hand-built fixture without one has no finite
/// FlatBuffers bound and the codec refuses it (design note D-7, §4a).
fn bounded_string_type(init: v2::InitValue) -> v2::decl::Kind {
    v2::decl::Kind::TypeDef(v2::TypeDef {
        backing: Some(v2::Backing {
            kind: Some(v2::backing::Kind::Primitive(
                v2::PrimitiveType::String as i32,
            )),
        }),
        constraint: Some(v2::Constraint {
            len_max: Some(256),
            ..Default::default()
        }),
        declared_init: None,
        init: Some(init),
        width: None,
    })
}

/// A `bytes`-backed named scalar carrying typl §4.5's default `[0..256]`
/// length bound, the `bytes` counterpart of [`bounded_string_type`].
fn bounded_bytes_type(init: v2::InitValue) -> v2::decl::Kind {
    v2::decl::Kind::TypeDef(v2::TypeDef {
        backing: Some(v2::Backing {
            kind: Some(v2::backing::Kind::Primitive(
                v2::PrimitiveType::Bytes as i32,
            )),
        }),
        constraint: Some(v2::Constraint {
            len_max: Some(256),
            ..Default::default()
        }),
        declared_init: None,
        init: Some(init),
        width: None,
    })
}

/// The `integer` width the checker derives for a named scalar with no
/// range — typl Appendix D's `long`, which every backend sees on IR the
/// compiler produced. ADR-0019 decision 8 roots such a declaration in a box,
/// so a hand-built fixture with no width has no finite FlatBuffers bound and
/// the codec refuses it.
fn derived_int_width() -> Option<v2::type_def::Width> {
    Some(v2::type_def::Width::IntWidth(v2::IntWidth::I64 as i32))
}

/// The `float` width the checker derives for a named scalar with no unit —
/// `double`. The `integer` counterpart is [`derived_int_width`].
fn derived_float_width() -> Option<v2::type_def::Width> {
    Some(v2::type_def::Width::FloatWidth(v2::FloatWidth::F64 as i32))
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

/// A `GearPosition`-like enum declaration used by the raw-discriminant
/// conversion tests.
///
/// The discriminants are deliberately not contiguous from zero, which is what
/// the `enum_with_discriminants` snapshot fixture uses. A conversion built
/// from each variant's position rather than its declared value emits the same
/// source for a contiguous fixture, so a gap is what makes the arm mapping
/// observable.
fn gear_position_decl() -> v2::Decl {
    public_decl(
        "GearPosition",
        v2::decl::Kind::EnumDef(v2::EnumDef {
            values: vec![
                enum_value("PARK", 0),
                enum_value("DRIVE", 1),
                enum_value("REVERSE", 7),
                enum_value("NEUTRAL", 9),
            ],
            reserved: Vec::new(),
            open: false,
        }),
    )
}

/// A `Features`-like enum set declaration used by the raw bit-pattern
/// conversion tests.
fn features_decl() -> v2::Decl {
    public_decl(
        "Features",
        v2::decl::Kind::EnumSetDef(v2::EnumSetDef {
            backing_enum: None,
            bits: warning_bits(),
            width: v2::IntWidth::U8 as i32,
            open: false,
        }),
    )
}

/// A `Speed`-like unit type declaration used across the small fixtures.
fn speed_decl() -> v2::Decl {
    v2::Decl {
        doc: "Vehicle speed over ground".to_string(),
        ..public_decl("Speed", unit_type("km/h", "0.0", "250.0", "0.5", "0.0"))
    }
}

/// A `string`-backed type carrying a positive length bound and a literal
/// pattern, used to pin that the pattern check is gated behind
/// `validate-pattern` while the length check is not. `len_min` and `len_max`
/// are both 17 so the minimum branch is emitted (a `len_min` of 0 emits no
/// branch at all).
#[allow(deprecated)]
fn vin_decl() -> v2::Decl {
    public_decl(
        "Vin",
        v2::decl::Kind::TypeDef(v2::TypeDef {
            backing: Some(v2::Backing {
                kind: Some(v2::backing::Kind::Primitive(
                    v2::PrimitiveType::String as i32,
                )),
            }),
            constraint: Some(v2::Constraint {
                len_min: Some(17),
                len_max: Some(17),
                pattern: Some("/[A-HJ-NPR-Z0-9]{17}/".to_string()),
                ..constraint(None, None, None)
            }),
            declared_init: None,
            init: Some(init_value(false, None)),
            width: None,
        }),
    )
}

/// A `bytes`-backed type carrying a positive length bound and a literal
/// pattern.
///
/// **No typl source produces this.** The reference gives bytes no `matches`
/// (§4.5, §5.4), and `lower_scalar` passes `allow_pattern: false` for that
/// backing, so a `matches` written on a bytes type is dropped and the IR
/// carries `{len_min, len_max}` and nothing else. The fixture is built by
/// hand to exercise the backend's totality over an IR it did not lower
/// itself, which is the same thing `a_range_on_a_non_numeric_backing_emits_no_range_check`
/// does for `min`/`max` — `lower_len_scalar` always leaves those absent too.
///
/// What it pins: `newtype_inner` gives such a type a `Vec<u8>`, against which
/// `regex::Regex::is_match` (which takes `&str`) does not type-check, so
/// `constraint_checks` must emit no pattern branch while still emitting its
/// length checks.
#[allow(deprecated)]
fn bytes_pattern_decl() -> v2::Decl {
    public_decl(
        "Sig",
        v2::decl::Kind::TypeDef(v2::TypeDef {
            backing: Some(v2::Backing {
                kind: Some(v2::backing::Kind::Primitive(
                    v2::PrimitiveType::Bytes as i32,
                )),
            }),
            constraint: Some(v2::Constraint {
                len_min: Some(1),
                len_max: Some(8),
                pattern: Some("/^[A-Z]+$/".to_string()),
                ..constraint(None, None, None)
            }),
            declared_init: None,
            init: Some(init_value(false, None)),
            width: None,
        }),
    )
}

/// A `string`-backed type whose pattern is a literal the stand-in `regex`
/// can decide, with `len_min` and `len_max` both 3 so a matching and a
/// non-matching value are the same length and the length checks cannot be
/// what separates them. Used by the executed proof of the pattern check.
#[allow(deprecated)]
fn literal_pattern_decl() -> v2::Decl {
    public_decl(
        "Code",
        v2::decl::Kind::TypeDef(v2::TypeDef {
            backing: Some(v2::Backing {
                kind: Some(v2::backing::Kind::Primitive(
                    v2::PrimitiveType::String as i32,
                )),
            }),
            constraint: Some(v2::Constraint {
                len_min: Some(3),
                len_max: Some(3),
                pattern: Some("/ABC/".to_string()),
                ..constraint(None, None, None)
            }),
            declared_init: None,
            init: Some(init_value(false, None)),
            width: None,
        }),
    )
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

// ---------------------------------------------------------------------------
// A declaration named `Wire`, which the retired alias collided with (#476,
// #588).
// ---------------------------------------------------------------------------

/// A declaration named `Wire`, the collision #476 reported.
///
/// The **width** is load-bearing, not a range: a named scalar with no declared
/// width has no finite FlatBuffers bound, and the entry points that size a type then refuse it
/// for that reason (the D-7 refusal), which would make the face test below
/// pass for the wrong reason. This carries `Counter`'s width for that reason.
fn wire_named_decl() -> v2::Decl {
    public_decl(
        "Wire",
        primitive_type(
            v2::PrimitiveType::Integer,
            init_value(true, Some("0")),
            Some(v2::type_def::Width::IntWidth(v2::IntWidth::U16 as i32)),
        ),
    )
}

/// A package declaring `Wire` is accepted by the face entry point, and its
/// output holds no `pub type Wire`.
///
/// `generate_face_with` used to emit that alias at package scope, where a typl
/// declaration named `Wire` emits `pub struct Wire`, and interaction-face design rule 5
/// refused the package over the pair. The alias is gone (`docs/technotes/rust-backend-name-collisions.md`, decision 5, driftsys/ridl#588): every site that named it
/// writes `::ridl_rt::encoding::FlatBuffers`, so `Wire` is an ordinary
/// declaration in a package with a face as it always was in one without.
#[test]
fn a_declaration_named_wire_generates_a_face_with_no_alias() {
    let source = generate_face_with(
        &package("veh.common", vec![wire_named_decl()]),
        &[WireEncoding::FlatBuffers],
    )
    .expect("a declaration named `Wire` collides with nothing")
    .rust_source;
    assert!(source.contains("pub struct Wire("), "got:\n{source}");
    assert!(!source.contains("pub type Wire"), "got:\n{source}");
}

/// The plain entry point never emitted the alias, so `Wire` was an ordinary
/// declaration there before the alias was removed, and still is.
#[test]
fn a_declaration_named_wire_generates_without_a_face() {
    let source = generate(&package("veh.common", vec![wire_named_decl()]))
        .expect("the plain entry point emits no alias")
        .rust_source;
    assert!(source.contains("pub struct Wire("), "got:\n{source}");
    assert!(!source.contains("pub type Wire"), "got:\n{source}");
}

// ---------------------------------------------------------------------------
// Per-construct snapshots.
// ---------------------------------------------------------------------------

/// The domain types and the FlatBuffers codec over them, for a test about
/// what the codec emits — what [`rust_for`] gave before the codec became
/// something a package asks for.
fn rust_with_codec(decls: Vec<v2::Decl>) -> String {
    generate_codec(&package("veh.common", decls))
        .expect("generates")
        .rust_source
}

/// [`generate`] with the FlatBuffers codec: the pipeline over one package.
fn generate_codec(package: &v2::Package) -> Result<Generated, super::GenerateError> {
    generate_pipeline(package, &[WireEncoding::FlatBuffers], false, &[])
}

fn rust_for(decls: Vec<v2::Decl>) -> String {
    generate(&package("veh.common", decls))
        .expect("generation succeeds")
        .rust_source
}

/// The proto3 codec refuses a field number proto3 reserves (19000 to 19999)
/// or does not admit (0, or above 2^29 - 1), in a struct and in a union arm, as the
/// proto backend does, and admits the highest number. The sizer answers
/// `RefusedMember` for each, which the codec would refuse with the sizer's
/// generic cause; its own check runs first, so the refusal names the field.
#[test]
fn the_proto3_codec_refuses_a_field_number_the_proto_backend_refuses() {
    let struct_at = |name: &str, ordinal: u32| {
        public_decl(
            name,
            v2::decl::Kind::StructDef(v2::StructDef {
                members: vec![field_member(named_field(
                    "x",
                    ordinal,
                    "Speed",
                    false,
                    init_value(true, None),
                ))],
                fixed_layout: false,
            }),
        )
    };
    let union_at = |name: &str, ordinal: u32| {
        public_decl(
            name,
            v2::decl::Kind::UnionDef(v2::UnionDef {
                arms: vec![v2::UnionArm {
                    name: "a".to_string(),
                    ordinal,
                    type_ref: "Speed".to_string(),
                    doc: String::new(),
                    links: Vec::new(),
                    see: Vec::new(),
                    since: Vec::new(),
                }],
                is_result: false,
                reserved: Vec::new(),
            }),
        )
    };
    let generate = |decl: v2::Decl| {
        let package = package("veh.common", vec![speed_decl(), decl]);
        super::generate_pipeline(&package, &[WireEncoding::Proto3], false, &[])
            .map(|generated| generated.rust_source)
            .map_err(|error| error.message)
    };
    for (decl, what) in [
        (struct_at("Zero", 0), "`Zero.x` has field number 0"),
        (
            struct_at("Reserved", 19_000),
            "`Reserved.x` has field number 19000",
        ),
        (
            struct_at("Reserved2", 19_999),
            "`Reserved2.x` has field number 19999",
        ),
        (
            struct_at("TooHigh", 536_870_912),
            "`TooHigh.x` has field number 536870912",
        ),
        (
            union_at("ArmReserved", 19_500),
            "`ArmReserved.a` has field number 19500",
        ),
    ] {
        let error = generate(decl).expect_err(what);
        assert!(
            error.starts_with(what) && error.contains("proto3 reserves or does not admit"),
            "the refusal names the position and the cause, got: {error}"
        );
    }
    let highest = generate(struct_at("Highest", 536_870_911)).expect("the highest number");
    assert!(
        highest
            .contains("impl ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3> for Highest"),
        "`Highest` gets a proto3 codec"
    );
}

/// An optional array or map field of a struct, and an optional array field
/// of a tuple, are refused by the proto3 codec as the `.proto` emitter
/// refuses them (ADR-0013 decision 7), naming the field; the types alone
/// generate. The sizer gives each payload `RefusedMember`, so a codec that
/// read only the size state would refuse with the sizer's generic cause
/// rather than name the field.
#[test]
fn the_proto3_codec_refuses_an_optional_array_or_map_field() {
    // `integer [0..10]` and `string [0..8]`, inline.
    let scalar = |backing: v2::PrimitiveType, constraint: v2::Constraint| v2::FieldType {
        optional: false,
        kind: Some(v2::field_type::Kind::InlineScalar(Box::new(v2::TypeDef {
            backing: Some(v2::Backing {
                kind: Some(v2::backing::Kind::Primitive(backing as i32)),
            }),
            constraint: Some(constraint),
            declared_init: None,
            init: None,
            width: None,
        }))),
    };
    let small = || {
        scalar(
            v2::PrimitiveType::Integer,
            v2::Constraint {
                min: Some("0".to_string()),
                max: Some("10".to_string()),
                ..Default::default()
            },
        )
    };
    let mut items = array_type(small(), 4);
    items.optional = true;
    let by_name = v2::FieldType {
        optional: true,
        kind: Some(v2::field_type::Kind::Map(Box::new(v2::MapType {
            key: Some(Box::new(scalar(
                v2::PrimitiveType::String,
                v2::Constraint {
                    len_max: Some(8),
                    ..Default::default()
                },
            ))),
            value: Some(Box::new(small())),
            min: 0,
            max: 4,
        }))),
    };
    let mut xs = array_type(small(), 4);
    xs.optional = true;
    let pair = v2::FieldType {
        optional: false,
        kind: Some(v2::field_type::Kind::Tuple(v2::TupleType {
            fields: vec![v2::TupleField {
                name: "xs".to_string(),
                r#type: Some(xs),
            }],
        })),
    };
    for (field, ty, expected) in [
        (
            "items",
            items,
            "`Holder.items` is an optional array, and proto3 cannot mark a repeated field absent",
        ),
        (
            "byName",
            by_name,
            "`Holder.byName` is an optional map, and proto3 cannot mark a map field absent",
        ),
        (
            "pair",
            pair,
            "`HolderPair.xs` is an optional array, and proto3 cannot mark a repeated field \
             absent",
        ),
    ] {
        let package = holder_over(vec![(field, ty)]);
        let error = super::generate_pipeline(&package, &[WireEncoding::Proto3], false, &[])
            .expect_err(expected)
            .message;
        assert!(
            error.starts_with(expected) && error.contains("ADR-0013 decision 7"),
            "the refusal names the field and the rule, got: {error}"
        );
        super::generate_pipeline(&package, &[], false, &[]).expect("the types alone generate");
    }
}

/// `bound_state` gives a codec only to a `Bounded` state: every absent
/// cause, the unbounded state and a missing state are refusals, each naming
/// its cause. The match over the causes names every variant, so a variant
/// added to the protocol fails this test to compile until it is placed.
#[test]
fn bound_state_gives_a_codec_only_to_a_bounded_type() {
    use ridl_ir::codegen::v1::{self, AbsentCause, SizeAbsent, SizeState, size_state::State};
    let absent = |cause: AbsentCause| SizeState {
        state: Some(State::Absent(SizeAbsent {
            cause: cause as i32,
            detail: None,
        })),
    };
    let every_cause = [
        AbsentCause::Unspecified,
        AbsentCause::EncodingUndefined,
        AbsentCause::NoMessage,
        AbsentCause::RefusedMember,
        AbsentCause::NoBound,
        AbsentCause::Overflow,
        AbsentCause::Unresolved,
    ];
    for cause in every_cause {
        let verdict = super::codec_proto3::bound_state(Some(&absent(cause)));
        // Exhaustive: a new cause must be placed here, and is a refusal.
        let named = match cause {
            AbsentCause::Unspecified => "Unspecified",
            AbsentCause::EncodingUndefined => "EncodingUndefined",
            AbsentCause::NoMessage => "NoMessage",
            AbsentCause::RefusedMember => "RefusedMember",
            AbsentCause::NoBound => "NoBound",
            AbsentCause::Overflow => "Overflow",
            AbsentCause::Unresolved => "Unresolved",
        };
        let refusal = verdict.expect_err("every absent cause is a refusal");
        assert!(
            refusal.contains(&format!("({named})")),
            "{cause:?}: the refusal names its cause, got: {refusal}"
        );
    }
    let bounded = SizeState {
        state: Some(State::Bounded(12)),
    };
    assert_eq!(super::codec_proto3::bound_state(Some(&bounded)), Ok(12));
    assert!(super::codec_proto3::bound_state(None).is_err());
    let unbounded = SizeState {
        state: Some(State::Unbounded(v1::FbUnbounded::default())),
    };
    assert!(super::codec_proto3::bound_state(Some(&unbounded)).is_err());
}

/// The contract accepts `proto3`, alone and beside `flatbuffers`, and
/// `podbuf`, whose encoder is emitted beside the domain types.
#[test]
fn the_contract_accepts_proto3() {
    use ridl_ir::codegen::v1::{BackendOption, CodegenRequest};

    let package = package("veh.common", vec![speed_decl()]);
    let respond = |value: &str| {
        let request = CodegenRequest {
            model: Some(ridl_ir::codegen::lower(&package, &[])),
            options: vec![BackendOption {
                key: super::ENCODINGS_OPTION.to_string(),
                value: value.to_string(),
            }],
            artifact_base: "veh.common".to_string(),
            ..Default::default()
        };
        ridl_ir::codegen::Backend::generate(&crate::Backend, &request)
    };
    for value in ["proto3", "flatbuffers,proto3"] {
        let response = respond(value);
        assert!(
            response.diagnostics.is_empty(),
            "`{value}` builds, got: {:?}",
            response.diagnostics
        );
        let text = response
            .files
            .iter()
            .find_map(|file| match &file.content {
                Some(ridl_ir::codegen::v1::generated_file::Content::Text(text)) => {
                    Some(text.clone())
                }
                _ => None,
            })
            .expect("one text file");
        assert!(
            text.contains(
                "impl ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3> for Speed"
            ),
            "`{value}` carries the proto3 codec, got:\n{text}"
        );
        assert_eq!(
            text.contains(
                "impl ::ridl_rt::payload::Payload<::ridl_rt::encoding::FlatBuffers> for Speed"
            ),
            value.contains("flatbuffers"),
            "`{value}` carries the FlatBuffers codec exactly when it names it"
        );
    }
    let response = respond("podbuf");
    assert!(
        response.diagnostics.is_empty(),
        "`podbuf` builds, got: {:?}",
        response.diagnostics
    );
}

// ---------------------------------------------------------------------------
// The podbuf head struct and encoder.
// ---------------------------------------------------------------------------

/// The podbuf encoder fixture of `tests/fixtures/`, generated with the
/// podbuf codec alone.
fn generate_podbuf_fixture() -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/podbuf_roundtrip.ridl");
    let text = std::fs::read_to_string(&path).expect("read the fixture");
    let output = ridlc::compile(&path.display().to_string(), &text);
    generate_pipeline(&output.package, &[WireEncoding::Podbuf], false, &[])
        .expect("the fixture generates")
        .rust_source
}

/// Every read and write of the generated podbuf code is a bounds-checked
/// little-endian store through `ridl_rt::podbuf`; no emitted line holds
/// `unsafe`.
#[test]
fn the_emitted_podbuf_items_hold_no_unsafe() {
    let src = generate_podbuf_fixture();
    assert!(src.contains("FaultEventPodbufHead"), "got:\n{src}");
    assert!(!src.contains("unsafe"), "got:\n{src}");
}

/// The head struct is `#[repr(C, align(8))]`, lists its fields and pads by
/// offset, and carries one `const` assertion per size and offset, so that
/// rustc checks the law's numbers on every target.
#[test]
fn the_podbuf_head_struct_is_repr_c_with_pads_and_assertions() {
    let src = generate_podbuf_fixture();
    let head = src
        .split("pub struct FaultEventPodbufHead {")
        .nth(1)
        .expect("the head struct")
        .split('}')
        .next()
        .expect("the body");
    let members: Vec<&str> = head
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with("pub "))
        .collect();
    assert_eq!(
        members,
        [
            "pub code: ::core::primitive::u16,",
            "pub _pad2: [::core::primitive::u8; 2],",
            "pub message: ::ridl_rt::podbuf::Desc,",
            "pub _pad12: [::core::primitive::u8; 4],",
            "pub timestamp: ::core::primitive::i64,",
        ]
    );
    let dense: String = src.chars().filter(|c| !c.is_whitespace()).collect();
    assert!(
        dense.contains("#[repr(C,align(8))]pubstructFaultEventPodbufHead"),
        "got:\n{src}"
    );
    assert!(
        dense.contains("assert!(::core::mem::size_of::<FaultEventPodbufHead>()==24usize)"),
        "got:\n{src}"
    );
    assert!(
        dense.contains("assert!(::core::mem::offset_of!(FaultEventPodbufHead,timestamp)==16usize)"),
        "got:\n{src}"
    );
    assert!(
        dense.contains("assert!(::core::mem::offset_of!(FaultEventPodbufHead,_pad12)==12usize)"),
        "got:\n{src}"
    );
}

/// The read side of the codec is emitted beside the head struct: the view
/// with its `View` implementation and one accessor per field, the verifier
/// in its root and `_at` forms, the decoder, and for a union the enum of arm
/// views, with a lifetime when an arm borrows the buffer.
#[test]
fn the_podbuf_view_verifier_decoder_and_arm_enum_are_emitted() {
    let src = generate_podbuf_fixture();
    let dense: String = src.chars().filter(|c| !c.is_whitespace()).collect();
    for expected in [
        "pubstructFaultEventPodbufView<'a>{",
        "impl<'a>::ridl_rt::payload::View<'a>forFaultEventPodbufView<'a>{",
        "pubfncode(&self)->::core::primitive::i64{",
        "pubfnmessage(&self)->&'a::core::primitive::str{",
        "pubfncategory(&self)->::core::option::Option<&'a::core::primitive::str>{",
        "pubfnfaults(&self,)->impl::core::iter::Iterator<Item=FaultEventPodbufView<'a>>+'a{",
        "pubfnby_name(&self,)->impl::core::iter::Iterator<Item=(&'a::core::primitive::str,Weight)>+'a{",
        "pubfndoor(&self)->DoorPayloadPodbufView<'a>{",
        "pubenumOutcomePodbufArm<'a>{",
        "Ok(DoorPayloadPodbufView<'a>),",
        "Bad(Health),",
        "pubfnarm(&self)->OutcomePodbufArm<'a>{",
        "pub(crate)fn__ridl_podbuf_verify(buf:&[::core::primitive::u8],)->::core::result::Result<FaultEventPodbufView<'_>,::ridl_rt::payload::VerifyError,>{",
        "pub(crate)fn__ridl_podbuf_verify_at(buf:&[::core::primitive::u8],at:::core::primitive::usize,size:::core::primitive::usize,__tail:::core::primitive::usize,)",
        "pub(crate)fn__ridl_podbuf_decode(view:FaultEventPodbufView<'_>)->Self{",
        "FaultEvent::__ridl_podbuf_verify_at(buf,__es,__ez,__tail)?;",
    ] {
        assert!(dense.contains(expected), "missing `{expected}` in:\n{src}");
    }
    // A head with no field reads nothing: its verifier names no parameter.
    assert!(
        dense.contains("pub(crate)fn__ridl_podbuf_verify_at(_buf:&[::core::primitive::u8],_at:::core::primitive::usize,_size:::core::primitive::usize,_tail:::core::primitive::usize,)"),
        "got:\n{src}"
    );
}

/// The layout the codec emitted from, as the drift test reads it: one entry
/// per head struct, with the numbers the `const` assertions carry.
#[test]
fn podbuf_layout_lists_each_head_with_its_offsets() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/podbuf_roundtrip.ridl");
    let text = std::fs::read_to_string(&path).expect("read the fixture");
    let output = ridlc::compile(&path.display().to_string(), &text);
    let layouts = super::podbuf_layout(&output.package, &[]).expect("the fixture lays out");
    let fault = layouts
        .iter()
        .find(|layout| layout.name == "FaultEventPodbufHead")
        .expect("FaultEvent has a head");
    assert_eq!(fault.size, 24);
    assert_eq!(
        fault.fields,
        vec![
            ("code".to_string(), 0, 2),
            ("_pad2".to_string(), 2, 2),
            ("message".to_string(), 4, 8),
            ("_pad12".to_string(), 12, 4),
            ("timestamp".to_string(), 16, 8),
        ]
    );
    let names: Vec<&str> = layouts.iter().map(|layout| layout.name.as_str()).collect();
    assert!(names.contains(&"NestedSpanPodbufHead"), "got {names:?}");
    assert!(names.contains(&"OutcomePodbufHead"), "got {names:?}");
}

/// The range and step table is `ridl_ir::zero`'s; this pins only that the
/// codecs hand the constraint's three texts to it, and that no constraint
/// holds 0.
#[test]
fn zero_is_legal_reads_the_shared_predicate() {
    use ridl_ir::codegen::v1;

    let constraint = |min: &str, max: &str, step: Option<&str>| v1::Constraint {
        min: Some(min.to_string()),
        max: Some(max.to_string()),
        step: step.map(String::from),
        ..Default::default()
    };
    assert!(super::zero_is_legal(None), "no constraint holds 0");
    assert!(super::zero_is_legal(Some(&constraint("0", "10", None))));
    assert!(!super::zero_is_legal(Some(&constraint("1", "10", None))));
    assert!(!super::zero_is_legal(Some(&constraint(
        "-1.5",
        "1.5",
        Some("1.0")
    ))));
}

#[test]
fn scalar_unit_type_with_doc() {
    insta::assert_snapshot!(rust_with_codec(vec![speed_decl()]));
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
        public_decl("Label", bounded_string_type(init_value(true, Some("")))),
        public_decl("Blob", bounded_bytes_type(init_value(true, Some("")))),
    ];
    insta::assert_snapshot!(rust_with_codec(decls));
}

#[test]
fn constrained_scalar_is_a_value_object() {
    let source = rust_for(vec![speed_decl()]);
    // The field is private: no `pub` inside the tuple struct.
    assert!(
        source.contains("pub struct Speed(::core::primitive::f64)"),
        "inner field must be private, got:\n{source}"
    );
    // The plan's Task 3 spells `Result`, `TryFrom` and `From` unqualified.
    // The generated code names them by absolute path instead, because a
    // package may declare a type of the same name in the same module
    // (`prelude_names_declared_by_the_package_compile`); these assertions
    // follow the generated code, not the plan's text. The signature is
    // checked in two parts because prettyplease wraps it at its own width.
    assert!(source.contains("pub fn new("));
    assert!(source.contains(") -> ::core::result::Result<Self, ::ridl_rt::payload::Violation> {"));
    assert!(source.contains("pub const fn new_unchecked(value: ::core::primitive::f64) -> Self"));
    assert!(source.contains("pub const fn get(self) -> ::core::primitive::f64"));
    assert!(source.contains("impl ::core::convert::TryFrom<::core::primitive::f64> for Speed"));
    assert!(source.contains("impl ::core::convert::From<Speed> for ::core::primitive::f64"));
    // The infallible inbound conversion must never appear on a constrained type.
    assert!(
        !source.contains("impl ::core::convert::From<::core::primitive::f64> for Speed")
            && !source.contains("impl From<::core::primitive::f64> for Speed"),
        "From<Inner> reintroduces unchecked construction"
    );
}

#[test]
fn vacuous_scalar_constructs_infallibly() {
    let decls = vec![public_decl(
        "Enabled",
        primitive_type(
            v2::PrimitiveType::Boolean,
            init_value(true, Some("false")),
            None,
        ),
    )];
    let source = rust_for(decls);
    assert!(source.contains("pub const fn new(value: ::core::primitive::bool) -> Self"));
    assert!(source.contains("impl ::core::convert::From<::core::primitive::bool> for Enabled"));
    assert!(source.contains("impl ::core::convert::From<Enabled> for ::core::primitive::bool"));
    // No escape hatch is emitted: `new` already is one.
    assert!(
        !source.contains("Enabled::new_unchecked")
            && !source.contains("fn new_unchecked(value: ::core::primitive::bool)"),
        "new_unchecked would duplicate new on a vacuous type, got:\n{source}"
    );
    // And no manual TryFrom, which would collide with core's blanket impl.
    assert!(
        !source.contains("impl ::core::convert::TryFrom<::core::primitive::bool> for Enabled")
            && !source.contains("impl TryFrom<::core::primitive::bool> for Enabled"),
        "a manual TryFrom collides with core's blanket impl, got:\n{source}"
    );
}

/// A step alone is a constraint, anchored at zero.
#[test]
fn step_only_scalar_has_a_fallible_constructor_and_check() {
    let source = rust_for(vec![public_decl(
        "Rounded",
        v2::decl::Kind::TypeDef(v2::TypeDef {
            backing: Some(v2::Backing {
                kind: Some(v2::backing::Kind::Primitive(
                    v2::PrimitiveType::Float as i32,
                )),
            }),
            constraint: Some(constraint(None, None, Some("0.5"))),
            declared_init: None,
            init: Some(init_value(true, Some("0.0"))),
            width: derived_float_width(),
        }),
    )]);
    assert!(source.contains("fn check("));
    assert!(source.contains("fn new_unchecked("));
    assert!(source.contains("impl ::core::convert::TryFrom<::core::primitive::f64> for Rounded"));
    assert!(source.contains("::ridl_rt::payload::Rule::Step"));
    assert!(!source.contains("Quantization (`step`) is not checked"));
}

/// The step check of a scalar carried as `f64` does not cast its rounding
/// gaps to `f64`: a cast from `f64` to itself draws `clippy::unnecessary_cast`
/// in the consumer's build. Only a gap computed in `f32` is widened.
#[test]
fn the_f64_step_check_does_not_cast_its_gaps_to_f64() {
    let source = rust_for(vec![public_decl(
        "Rounded",
        v2::decl::Kind::TypeDef(v2::TypeDef {
            backing: Some(v2::Backing {
                kind: Some(v2::backing::Kind::Primitive(
                    v2::PrimitiveType::Float as i32,
                )),
            }),
            constraint: Some(constraint(None, None, Some("0.5"))),
            declared_init: None,
            init: Some(init_value(true, Some("0.0"))),
            width: derived_float_width(),
        }),
    )]);
    assert!(
        source.contains("let __checked: ::core::primitive::f64 = value;"),
        "the fixture must check an `f64` value, got:\n{source}"
    );
    assert!(
        source.contains("let __lower_gap = __represented - __below;")
            && source.contains("__above - __represented\n"),
        "the `f64` gaps must not be cast, got:\n{source}"
    );
    assert!(
        !source.contains("__represented - __below)"),
        "no `f64` gap may be cast to `f64`, got:\n{source}"
    );
}

/// The float step check binds its verdict with a `let` and tests the binding.
/// An `if { ... } {` condition draws `clippy::blocks_in_conditions` in the
/// consumer's build.
#[test]
fn the_float_step_check_binds_its_verdict_before_the_condition() {
    let source = rust_for(vec![speed_decl()]);
    assert!(
        source.contains("::ridl_rt::payload::Rule::Step"),
        "the fixture must emit a step check, got:\n{source}"
    );
    assert!(
        !source.contains("if {"),
        "no `if` condition may be a block, got:\n{source}"
    );
    assert!(
        source.contains("let __step_invalid: ::core::primitive::bool = {"),
        "the verdict must be bound by a `let`, got:\n{source}"
    );
    assert!(
        source.contains("if __step_invalid {"),
        "the `if` must test the binding, got:\n{source}"
    );
}

/// The codec passes the text or bytes of a named field without taking a
/// reference to the result of `get`, `as_str` or `as_slice`, which already
/// returns one. A leading `&` draws `clippy::needless_borrow` in the
/// consumer's build.
#[test]
fn the_codec_borrows_nothing_twice() {
    let source = rust_with_codec(vec![
        public_decl("Label", bounded_string_type(init_value(false, None))),
        struct_with_field("Holder", "name", "Label"),
        bytes_pattern_decl(),
        struct_with_field("Frame", "sig", "Sig"),
    ]);
    assert!(
        source.contains("builder.push_string(value.name.get())?"),
        "a named string field is passed as the `&str` that `get` returns, got:\n{source}"
    );
    assert!(
        source.contains("builder.push_vector(value.sig.get(), 1usize)?"),
        "a named bytes field is passed as the slice that `get` returns, got:\n{source}"
    );
    assert!(
        !source.contains("push_string(&")
            && !source.lines().any(|l| l.contains("push_vector(&")
                && (l.contains(".get()") || l.contains(".as_slice()"))),
        "no text or bytes operand may borrow the reference that `get`, `as_str` or `as_slice` returns, got:\n{source}"
    );
}

#[test]
fn constant_of_a_constrained_type_uses_new_unchecked() {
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
    ];
    let source = rust_for(decls);
    assert!(source.contains("Speed::new_unchecked(250.0)"));
}

/// A string- or bytes-backed named scalar with a length bound and no range.
/// A type whose minimum length is positive has no derivable init (typl §5.8).
fn bounded_text_type(prim: v2::PrimitiveType, len_min: u64, len_max: u64) -> v2::decl::Kind {
    v2::decl::Kind::TypeDef(v2::TypeDef {
        backing: Some(v2::Backing {
            kind: Some(v2::backing::Kind::Primitive(prim as i32)),
        }),
        constraint: Some(v2::Constraint {
            len_min: Some(len_min),
            len_max: Some(len_max),
            ..constraint(None, None, None)
        }),
        declared_init: None,
        init: Some(if len_min == 0 {
            init_value(true, Some(""))
        } else {
            init_value(false, None)
        }),
        width: None,
    })
}

/// A float named scalar with a range and no `step`.
fn ratio_decl() -> v2::Decl {
    public_decl(
        "Ratio",
        v2::decl::Kind::TypeDef(v2::TypeDef {
            backing: Some(v2::Backing {
                kind: Some(v2::backing::Kind::Primitive(
                    v2::PrimitiveType::Float as i32,
                )),
            }),
            constraint: Some(constraint(Some("0.0"), Some("1.0"), None)),
            declared_init: None,
            init: Some(init_value(true, Some("0.0"))),
            width: derived_float_width(),
        }),
    )
}

/// The constraint branches `named_scalar_backings` does not reach: a string
/// length bound, a bytes length bound, and a range without a `step`.
#[test]
fn constrained_scalar_backings() {
    let decls = vec![
        public_decl("Name", bounded_text_type(v2::PrimitiveType::String, 1, 64)),
        public_decl("Digest", bounded_text_type(v2::PrimitiveType::Bytes, 0, 32)),
        ratio_decl(),
    ];
    insta::assert_snapshot!(rust_with_codec(decls));
}

#[test]
fn a_string_length_bound_counts_characters() {
    let source = rust_for(vec![public_decl(
        "Name",
        bounded_text_type(v2::PrimitiveType::String, 1, 64),
    )]);
    for check in [
        "if (value.chars().count() as ::core::primitive::u64) < 1 {",
        "if (value.chars().count() as ::core::primitive::u64) > 64 {",
        "rule: ::ridl_rt::payload::Rule::Length,",
    ] {
        assert!(source.contains(check), "expected `{check}` in:\n{source}");
    }
}

#[test]
fn a_bytes_length_bound_counts_bytes() {
    let source = rust_for(vec![public_decl(
        "Digest",
        bounded_text_type(v2::PrimitiveType::Bytes, 4, 32),
    )]);
    for check in [
        "if (value.len() as ::core::primitive::u64) < 4 {",
        "if (value.len() as ::core::primitive::u64) > 32 {",
    ] {
        assert!(source.contains(check), "expected `{check}` in:\n{source}");
    }
}

/// `[0..256]` is the default length bound of string and bytes (typl §4.4,
/// §4.5), so a minimum of 0 is the common case. `(… as ::core::primitive::u64) < 0` is never
/// true and draws rustc's `unused_comparisons` warning in the consumer's
/// build, so the branch is not emitted.
#[test]
fn a_zero_length_minimum_emits_no_check() {
    for (name, prim) in [
        ("Text", v2::PrimitiveType::String),
        ("Blob", v2::PrimitiveType::Bytes),
    ] {
        let source = rust_for(vec![public_decl(name, bounded_text_type(prim, 0, 256))]);
        assert!(
            !source.contains("< 0"),
            "a zero minimum must emit no comparison, got:\n{source}"
        );
        assert!(
            source.contains("> 256"),
            "the maximum is still checked, got:\n{source}"
        );
    }
}

/// The newtype backing an integer named scalar is always `i64`
/// (`newtype_inner`). A maximum equal to `i64::MAX` (9223372036854775807)
/// makes `value > 9223372036854775807` never true: rustc draws its
/// `unused_comparisons` warning on it in the consumer's build, so the branch
/// is not emitted when the declared maximum equals the inner type's maximum.
#[test]
fn a_maximum_at_the_inner_types_maximum_emits_no_check() {
    let source = rust_for(vec![public_decl(
        "Timestamp",
        v2::decl::Kind::TypeDef(v2::TypeDef {
            backing: Some(v2::Backing {
                kind: Some(v2::backing::Kind::Primitive(
                    v2::PrimitiveType::Integer as i32,
                )),
            }),
            constraint: Some(constraint(Some("0"), Some("9223372036854775807"), None)),
            declared_init: None,
            init: Some(init_value(true, Some("0"))),
            width: derived_int_width(),
        }),
    )]);
    assert!(
        !source.contains("> 9223372036854775807"),
        "a maximum at i64::MAX must emit no comparison, got:\n{source}"
    );
    assert!(
        source.contains("if value < 0 {"),
        "the minimum is still checked, got:\n{source}"
    );
}

/// The suppression above is an exact equality, not a threshold: a maximum one
/// below `i64::MAX` is a comparison rustc cannot fold, so the branch is still
/// emitted. Without this test a guard that suppressed a range of large maxima
/// would pass the suite.
#[test]
fn a_maximum_below_the_inner_types_maximum_still_emits_a_check() {
    let source = rust_for(vec![public_decl(
        "Timestamp",
        v2::decl::Kind::TypeDef(v2::TypeDef {
            backing: Some(v2::Backing {
                kind: Some(v2::backing::Kind::Primitive(
                    v2::PrimitiveType::Integer as i32,
                )),
            }),
            constraint: Some(constraint(Some("0"), Some("9223372036854775806"), None)),
            declared_init: None,
            init: Some(init_value(true, Some("0"))),
            width: derived_int_width(),
        }),
    )]);
    assert!(
        source.contains("> 9223372036854775806"),
        "a maximum below i64::MAX must still be checked, got:\n{source}"
    );
}

/// The suppression applies to an integer backing only. A float backing is
/// never asked whether its maximum looks like `i64::MAX`, because the float
/// newtype is not backed by `i64` and the comparison is not a tautology there.
/// This pins that short circuit: without it, a float maximum that happens to
/// spell `i64::MAX` would lose its check.
#[test]
fn a_float_maximum_spelling_the_integer_maximum_still_emits_a_check() {
    let source = rust_for(vec![public_decl(
        "Ratio",
        v2::decl::Kind::TypeDef(v2::TypeDef {
            backing: Some(v2::Backing {
                kind: Some(v2::backing::Kind::Primitive(
                    v2::PrimitiveType::Float as i32,
                )),
            }),
            constraint: Some(constraint(Some("0.0"), Some("9223372036854775807"), None)),
            declared_init: None,
            init: Some(init_value(true, Some("0.0"))),
            width: derived_float_width(),
        }),
    )]);
    assert!(
        source.contains("> 9223372036854775807"),
        "a float maximum must be checked whatever it spells, got:\n{source}"
    );
}

/// A `min` or `max` on a non-numeric backing is not something `ridl-sem`
/// produces, but the IR is an artifact other tools write (ADR-0014), so the
/// backend ignores the two rather than rendering a numeric comparison against
/// a `String`.
#[test]
fn a_range_on_a_non_numeric_backing_emits_no_range_check() {
    let source = rust_for(vec![public_decl(
        "Handle",
        v2::decl::Kind::TypeDef(v2::TypeDef {
            backing: Some(v2::Backing {
                kind: Some(v2::backing::Kind::Primitive(
                    v2::PrimitiveType::String as i32,
                )),
            }),
            constraint: Some(v2::Constraint {
                len_min: Some(1),
                len_max: Some(8),
                ..constraint(Some("0"), Some("10"), None)
            }),
            declared_init: None,
            init: Some(init_value(false, None)),
            width: None,
        }),
    )]);
    assert!(
        !source.contains("Rule::Range")
            && !source.contains("if value <")
            && !source.contains("if value >"),
        "a range on a string backing must emit no range check, got:\n{source}"
    );
    assert!(
        source.contains("Rule::Length"),
        "the length bound is still checked, got:\n{source}"
    );
}

#[test]
fn a_range_without_a_step_names_nothing_unchecked() {
    let source = rust_for(vec![ratio_decl()]);
    assert!(
        !source.contains("is not checked by `new`"),
        "a constraint with no step and no pattern has nothing unchecked to name, got:\n{source}"
    );
    assert!(
        source.contains("if value > 1.0 {"),
        "the range is still checked, got:\n{source}"
    );
}

/// A type's doc states its contract, not what `new` checks (the generated-code
/// documentation design, D-3): an unresolved `pattern_const`, for which no
/// check is emitted, adds no doc line saying so. The book's chapter on
/// generated code records which rules the Rust backend checks.
#[test]
#[allow(deprecated)]
fn an_unresolved_pattern_const_adds_no_enforcement_doc() {
    let with_pattern = |pattern_const: Option<&str>| {
        rust_for(vec![public_decl(
            "Handle",
            v2::decl::Kind::TypeDef(v2::TypeDef {
                backing: Some(v2::Backing {
                    kind: Some(v2::backing::Kind::Primitive(
                        v2::PrimitiveType::String as i32,
                    )),
                }),
                constraint: Some(v2::Constraint {
                    len_min: Some(3),
                    len_max: Some(8),
                    pattern: None,
                    pattern_const: pattern_const.map(str::to_string),
                    ..constraint(None, None, None)
                }),
                declared_init: None,
                init: Some(init_value(false, None)),
                width: None,
            }),
        )])
    };
    for source in [with_pattern(Some("HANDLE_PATTERN")), with_pattern(None)] {
        assert!(
            !source.contains("checked by `new`"),
            "a type's doc must not state what `new` checks, got:\n{source}"
        );
        assert!(
            source.contains("Rule::Length"),
            "the length bound is still checked, got:\n{source}"
        );
    }
}

/// A literal pattern is checked by `new` under `validate-pattern`, and the
/// type's doc does not say so (D-3): the check is emitted, the enforcement
/// sentence is not.
#[test]
#[allow(deprecated)]
fn a_literal_pattern_check_carries_no_enforcement_doc() {
    let source = rust_for(vec![public_decl(
        "Handle",
        v2::decl::Kind::TypeDef(v2::TypeDef {
            backing: Some(v2::Backing {
                kind: Some(v2::backing::Kind::Primitive(
                    v2::PrimitiveType::String as i32,
                )),
            }),
            constraint: Some(v2::Constraint {
                len_min: Some(3),
                len_max: Some(8),
                pattern: Some("/[a-z]+/".to_string()),
                pattern_const: None,
                ..constraint(None, None, None)
            }),
            declared_init: None,
            init: Some(init_value(false, None)),
            width: None,
        }),
    )]);
    assert!(
        !source.contains("checked by `new`"),
        "a type's doc must not state what `new` checks, got:\n{source}"
    );
    assert!(
        source.contains("#[cfg(feature = \"validate-pattern\")]"),
        "the pattern check is still emitted under the feature, got:\n{source}"
    );
}

/// A pattern on a string adds no enforcement sentence to the type's doc
/// (D-3). A malformed numeric step on a string in hand-built IR cannot emit a
/// numeric check.
#[test]
#[allow(deprecated)]
fn a_string_pattern_adds_no_enforcement_doc() {
    let source = rust_for(vec![public_decl(
        "Stepped",
        v2::decl::Kind::TypeDef(v2::TypeDef {
            backing: Some(v2::Backing {
                kind: Some(v2::backing::Kind::Primitive(
                    v2::PrimitiveType::String as i32,
                )),
            }),
            constraint: Some(v2::Constraint {
                pattern: Some("/x/".to_string()),
                // typl §4.4's default length bound, which the checker always
                // materializes and the box root needs to be sizable.
                len_max: Some(256),
                ..constraint(None, None, Some("0.5"))
            }),
            declared_init: None,
            init: Some(init_value(true, Some("0.0"))),
            width: None,
        }),
    )]);
    assert!(!source.contains("Quantization (`step`) is not checked"));
    assert!(!source.contains("checked by `new`"));
}

/// The pattern check is emitted only under `validate-pattern`; the range and
/// length checks above it are not gated, since they need no dependency.
#[test]
fn pattern_check_is_feature_gated() {
    let source = rust_for(vec![vin_decl()]);
    assert!(source.contains("#[cfg(feature = \"validate-pattern\")]"));
    assert!(source.contains("::ridl_rt::payload::Rule::Pattern"));
    // Both crate paths are absolute, so an interface named `Std` or `Regex`
    // cannot shadow them from the module the constructor lives in.
    assert!(source.contains("::std::sync::LazyLock"));
    // The regex source is the pattern with its `/` delimiters stripped. The
    // IR stores them (`ridl-sem` keeps the literal as written), and emitting
    // them would compile into a regex that never matches, so every `new`
    // would reject every value. Asserting only on `Regex::new` leaves that
    // undetected, so the argument is pinned too.
    assert!(
        source.contains(r#"::regex::Regex::new("[A-HJ-NPR-Z0-9]{17}")"#),
        "the emitted regex source must have its delimiters stripped, got:\n{source}"
    );
    // The length check is not gated - it needs no dependency. This is the
    // text before the first gate, so the name says ungated, not gated.
    let ungated = source
        .split("#[cfg(feature = \"validate-pattern\")]")
        .next()
        .unwrap();
    assert!(ungated.contains("::ridl_rt::payload::Rule::Length"));
}

/// Outside this test and [`the_generated_pattern_check_runs`], no proof in
/// this repository compiles the `#[cfg(feature = "validate-pattern")]` block:
/// every other `rustc` compile proof, here and in
/// `crates/ridlc/tests/rust_crate_emit.rs`, drives bare `rustc` with no
/// `--cfg` for that feature, so the block is compiled out. `regex` is not a
/// dependency of this crate (only `ridl-sem` depends on it, for TYPL-220), so
/// a bare `rustc` proof here has no path to the real crate's rlib; both link
/// [`regex_stub_rlib`], a hand-written stand-in built the
/// same way [`ridl_rt_rlib`] builds `ridl-rt` (see its doc comment for why one
/// `rustc` call is the whole build).
///
/// The two are not redundant. This one uses `vin_decl` and is the only test
/// asserting that the gate attribute is emitted at all, so it alone catches
/// the gate being dropped. [`the_generated_pattern_check_runs`] uses a fixture
/// whose pattern its stand-in can decide, and runs the result, so it catches
/// what compiling cannot see.
#[test]
fn pattern_check_compiles_under_validate_pattern_against_a_regex_stand_in() {
    let source = rust_for(vec![vin_decl()]);
    assert!(
        source.contains("#[cfg(feature = \"validate-pattern\")]"),
        "the fixture must actually exercise the gated block, got:\n{source}"
    );

    let dir = tempfile::tempdir().expect("a temp dir is created");
    let source_path = dir.path().join("pattern_gated.rs");
    std::fs::write(&source_path, &source).expect("the generated source is written");
    let ridl_rt = ridl_rt_rlib(dir.path());
    let regex = regex_stub_rlib(dir.path());

    let status = std::process::Command::new("rustc")
        .args([
            "--edition",
            "2024",
            "--crate-type",
            "lib",
            "--emit",
            "metadata",
        ])
        .arg("-o")
        .arg(dir.path().join("pattern_gated.rmeta"))
        .arg("--cfg")
        .arg(r#"feature="validate-pattern""#)
        .arg("--extern")
        .arg(format!("ridl_rt={}", ridl_rt.display()))
        .arg("--extern")
        .arg(format!("regex={}", regex.display()))
        .arg(&source_path)
        .status()
        .expect("rustc must be installed and runnable for this test to be meaningful");
    assert!(
        status.success(),
        "the validate-pattern block must compile against the regex stand-in, source:\n{source}"
    );
}

/// The unnamed `string` and `bytes` arms of the codec call `as_str` and
/// `as_slice` on the field, bind the result for its length check, and pass it unchanged.
#[test]
fn the_codec_passes_an_unnamed_string_and_bytes_field_without_a_borrow() {
    // Inline scalars are unnamed, so the codec reaches the `None` arms.
    let inline = |backing: v2::PrimitiveType| {
        v2::field_type::Kind::InlineScalar(Box::new(v2::TypeDef {
            backing: Some(v2::Backing {
                kind: Some(v2::backing::Kind::Primitive(backing as i32)),
            }),
            constraint: Some(v2::Constraint {
                len_max: Some(256),
                ..Default::default()
            }),
            declared_init: None,
            init: None,
            width: None,
        }))
    };
    let source = rust_with_codec(vec![public_decl(
        "Holder",
        v2::decl::Kind::StructDef(v2::StructDef {
            members: vec![
                field_member(shaped_field("s", 1, inline(v2::PrimitiveType::String))),
                field_member(shaped_field("b", 2, inline(v2::PrimitiveType::Bytes))),
            ],
            fixed_layout: false,
        }),
    )]);
    assert!(
        source.contains("let __s = value.s.as_str();")
            && source.contains("builder.push_string(__s)?"),
        "an unnamed string field is passed as the `&str` that `as_str` returns, got:\n{source}"
    );
    assert!(
        source.contains("let __s = value.b.as_slice();")
            && source.contains("builder.push_vector(__s, 1usize)?"),
        "an unnamed bytes field is passed as the slice that `as_slice` returns, got:\n{source}"
    );
}

/// A map entry's key and value are positions of the entry pair, which is a
/// local binding of the loop that writes the entries. An unnamed `string` or
/// `bytes` there is an owned place, so the codec calls `as_str` and
/// `as_slice` on it directly. A leading `&` before the call draws
/// `clippy::needless_borrow` in the consumer's build.
#[test]
fn the_codec_passes_a_map_entrys_string_and_bytes_without_a_borrow() {
    let inline = |backing: v2::PrimitiveType| {
        Box::new(v2::FieldType {
            optional: false,
            kind: Some(v2::field_type::Kind::InlineScalar(Box::new(v2::TypeDef {
                backing: Some(v2::Backing {
                    kind: Some(v2::backing::Kind::Primitive(backing as i32)),
                }),
                constraint: Some(v2::Constraint {
                    len_max: Some(256),
                    ..Default::default()
                }),
                declared_init: None,
                init: None,
                width: None,
            }))),
        })
    };
    let source = rust_with_codec(vec![public_decl(
        "Holder",
        v2::decl::Kind::StructDef(v2::StructDef {
            members: vec![field_member(shaped_field(
                "byName",
                1,
                v2::field_type::Kind::Map(Box::new(v2::MapType {
                    key: Some(inline(v2::PrimitiveType::String)),
                    value: Some(inline(v2::PrimitiveType::Bytes)),
                    min: 0,
                    max: 8,
                })),
            ))],
            fixed_layout: false,
        }),
    )]);
    assert!(
        source.contains("let __s = __e.0.as_str();")
            && source.contains("builder.push_string(__s)?"),
        "a map key is passed as the `&str` that `as_str` returns, got:\n{source}"
    );
    assert!(
        source.contains("let __s = __e.1.as_slice();")
            && source.contains("builder.push_vector(__s, 1usize)?"),
        "a map value is passed as the slice that `as_slice` returns, got:\n{source}"
    );
}

/// A vector element is a binding that is already a reference, so the codec
/// calls `as_str` and `as_slice` on the binding itself. A `&` before the
/// binding makes a `&&` receiver, which draws `clippy::needless_borrow` in the
/// consumer's build.
#[test]
fn the_codec_passes_a_vector_elements_string_and_bytes_without_a_borrow() {
    let vector_of = |backing: v2::PrimitiveType| {
        v2::field_type::Kind::Array(Box::new(v2::ArrayType {
            element: Some(Box::new(v2::FieldType {
                optional: false,
                kind: Some(v2::field_type::Kind::InlineScalar(Box::new(v2::TypeDef {
                    backing: Some(v2::Backing {
                        kind: Some(v2::backing::Kind::Primitive(backing as i32)),
                    }),
                    constraint: Some(v2::Constraint {
                        len_max: Some(256),
                        ..Default::default()
                    }),
                    declared_init: None,
                    init: None,
                    width: None,
                }))),
            })),
            min: 0,
            max: 4,
        }))
    };
    let source = rust_with_codec(vec![public_decl(
        "Holder",
        v2::decl::Kind::StructDef(v2::StructDef {
            members: vec![
                field_member(shaped_field(
                    "names",
                    1,
                    vector_of(v2::PrimitiveType::String),
                )),
                field_member(shaped_field(
                    "blobs",
                    2,
                    vector_of(v2::PrimitiveType::Bytes),
                )),
            ],
            fixed_layout: false,
        }),
    )]);
    assert!(
        source.contains("let __s = __e.as_str();") && source.contains("builder.push_string(__s)?"),
        "a vector element is passed as the `&str` that `as_str` returns, got:\n{source}"
    );
    assert!(
        source.contains("let __s = __e.as_slice();")
            && source.contains("builder.push_vector(__s, 1usize)?"),
        "a vector element is passed as the slice that `as_slice` returns, got:\n{source}"
    );
}

/// The integer step check binds its verdict like the float one, and casts
/// only the value: a cast of an integer literal to `i128` draws
/// `clippy::unnecessary_cast` in the consumer's build.
#[test]
fn the_integer_step_check_binds_its_verdict_and_casts_no_literal() {
    let source = rust_for(vec![public_decl(
        "Count",
        v2::decl::Kind::TypeDef(v2::TypeDef {
            backing: Some(v2::Backing {
                kind: Some(v2::backing::Kind::Primitive(
                    v2::PrimitiveType::Integer as i32,
                )),
            }),
            constraint: Some(constraint(Some("10"), Some("100"), Some("5"))),
            declared_init: None,
            init: Some(init_value(true, Some("0"))),
            width: derived_int_width(),
        }),
    )]);
    assert!(
        source.contains("::ridl_rt::payload::Rule::Step"),
        "the fixture must emit a step check, got:\n{source}"
    );
    assert!(
        !source.contains("if {"),
        "no `if` condition may be a block, got:\n{source}"
    );
    assert!(
        source.contains("let __step_invalid: ::core::primitive::bool = {")
            && source.contains("if __step_invalid {"),
        "the verdict must be bound by a `let` and tested, got:\n{source}"
    );
    assert!(
        source.contains("let __step: ::core::primitive::i128 = 5;")
            && source.contains("let __origin: ::core::primitive::i128 = 10;"),
        "the step and the origin are bound as literals of the wide type, got:\n{source}"
    );
    assert!(
        source.contains("- __origin) % __step != 0"),
        "the condition must use the bindings, got:\n{source}"
    );
    let flat = source.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        flat.contains("__step <= 0 || ("),
        "a step that is not positive is invalid, got:\n{source}"
    );
    assert!(
        !source.contains("10 as ::core::primitive::i128")
            && !source.contains("5 as ::core::primitive::i128"),
        "no integer literal may be cast, got:\n{source}"
    );
}

/// The pattern check passes `check`'s `&str` parameter as it is. A leading
/// `&` makes a `&&str`, which draws `clippy::needless_borrow` in the
/// consumer's build.
#[test]
fn the_pattern_check_does_not_borrow_a_reference() {
    let source = rust_for(vec![literal_pattern_decl()]);
    assert!(
        source.contains("PATTERN.is_match(value)"),
        "the pattern is matched against the `&str` parameter, got:\n{source}"
    );
    assert!(
        !source.contains("is_match(&"),
        "the pattern argument must not be borrowed again, got:\n{source}"
    );
}

/// The pattern check is compiled **and run**, with the feature enabled.
///
/// `pattern_check_compiles_under_validate_pattern_against_a_regex_stand_in`
/// stops at `--emit metadata`, so it type-checks the gated block and never
/// evaluates it. Two things the emitter can get wrong survive that: the
/// polarity of the test (`if !PATTERN.is_match(…)` inverted to
/// `if PATTERN.is_match(…)` still type-checks), and the stripping of the
/// pattern's `/` delimiters (emitting `"/ABC/"` is a valid regex source that
/// simply never matches, so every `new` would reject every value). Both leave
/// every string assertion in this file green, so only an executed assertion
/// catches them.
///
/// The stand-in's `Regex::new` refuses a delimiter-carrying pattern and its
/// `is_match` compares for equality, so `Code::new("ABC")` must be accepted
/// and `Code::new("XYZ")` must be refused with `Rule::Pattern`. Both values
/// are three characters, which is exactly the declared length bound, so the
/// length checks cannot be what decides either case.
#[test]
fn the_generated_pattern_check_runs() {
    let source = format!(
        "{}\n{}",
        rust_for(vec![literal_pattern_decl()]),
        r#"
fn main() {
    // The matching value. If the emitted test were inverted, this would be
    // refused; if the delimiters were left on the pattern, the stand-in's
    // `new` would return `Err` and the `expect` in the generated code would
    // panic before this line.
    match Code::new(String::from("ABC")) {
        Ok(c) => assert_eq!(c.get(), "ABC"),
        Err(v) => panic!("ABC matches the pattern, got {:?}", v.rule),
    }
    // The non-matching value, the same length as the matching one, so the
    // length bounds cannot be what refuses it.
    match Code::new(String::from("XYZ")) {
        Err(v) => assert_eq!(v.rule, ::ridl_rt::payload::Rule::Pattern),
        Ok(_) => panic!("XYZ does not match the pattern"),
    }
    // A value outside the length bound is still refused on length, which
    // proves the ungated checks survive with the feature enabled.
    match Code::new(String::from("ABCD")) {
        Err(v) => assert_eq!(v.rule, ::ridl_rt::payload::Rule::Length),
        Ok(_) => panic!("ABCD is outside the declared length bound"),
    }
}
"#
    );

    let dir = tempfile::tempdir().expect("a temp dir is created");
    let source_path = dir.path().join("pattern_run.rs");
    let bin_path = dir.path().join("pattern_run");
    std::fs::write(&source_path, &source).expect("the generated source is written");
    let ridl_rt = ridl_rt_rlib(dir.path());
    let regex = regex_stub_rlib(dir.path());

    let status = std::process::Command::new("rustc")
        .args(["--edition", "2024", "--crate-type", "bin"])
        .arg("-o")
        .arg(&bin_path)
        .arg("--cfg")
        .arg(r#"feature="validate-pattern""#)
        .arg("--extern")
        .arg(format!("ridl_rt={}", ridl_rt.display()))
        .arg("--extern")
        .arg(format!("regex={}", regex.display()))
        .arg(&source_path)
        .status()
        .expect("rustc must be installed and runnable for this test to be meaningful");
    assert!(
        status.success(),
        "the gated pattern check must compile as a program, source:\n{source}"
    );

    let run = std::process::Command::new(&bin_path)
        .output()
        .expect("the compiled program runs");
    assert!(
        run.status.success(),
        "the generated pattern check must behave as declared, stderr:\n{}",
        String::from_utf8_lossy(&run.stderr)
    );
}

/// A literal pattern on a `bytes` backing emits no pattern check at all: a
/// `Vec<u8>` value does not type-check against `regex::Regex::is_match`
/// (`&str`). The length checks are unaffected.
#[test]
fn bytes_backed_pattern_emits_no_pattern_check() {
    let source = rust_for(vec![bytes_pattern_decl()]);
    assert!(
        !source.contains("::ridl_rt::payload::Rule::Pattern"),
        "a bytes backing must emit no pattern check, got:\n{source}"
    );
    assert!(
        !source.contains("#[cfg(feature = \"validate-pattern\")]"),
        "a bytes backing must emit no feature-gated block, got:\n{source}"
    );
    assert!(
        !source.contains("::regex::"),
        "a bytes backing must name no regex engine, got:\n{source}"
    );
    assert!(
        source.contains("::ridl_rt::payload::Rule::Length"),
        "the length bound is still checked, got:\n{source}"
    );
}

/// A pattern arriving on a bytes backing, which `constraint_checks` emits no
/// pattern branch for, is neither checked nor described: the type's doc
/// states no enforcement (D-3), and nothing names the feature.
///
/// This is about an IR the backend did not lower, not about a typl source.
/// A bytes type written with a `matches` reaches the backend with no pattern
/// at all; see [`bytes_pattern_decl`].
#[test]
fn bytes_backed_pattern_is_neither_checked_nor_described() {
    let source = rust_for(vec![bytes_pattern_decl()]);
    assert!(
        !source.contains("checked by `new`"),
        "a type's doc must not state what `new` checks, got:\n{source}"
    );
    assert!(
        !source.contains("validate-pattern"),
        "a bytes-backed pattern must not name the feature it is not gated on, got:\n{source}"
    );
}

/// A deprecated declaration's own impl blocks use the deprecated type, which
/// would draw the `deprecated` lint in the consumer's build about code the
/// consumer did not write.
#[test]
fn a_deprecated_scalar_allows_deprecated_on_its_impls() {
    let source = rust_for(vec![v2::Decl {
        deprecated: Some("use Velocity".to_string()),
        ..speed_decl()
    }]);
    // The inherent impl and the two trait impls. This is a lower bound, not an
    // exact total: `defaults.rs` emits a `Default` impl that still draws the
    // lint, and closing that gap must not fail this test.
    assert!(
        source.matches("#[allow(deprecated)]").count() >= 3,
        "each generated impl of a deprecated type allows the lint, got:\n{source}"
    );
    // The comparison is against the same declaration undeprecated, not against
    // zero: the codec allows the lint on every item it writes, deprecated or
    // not, and ADR-0019 decision 8 gave a named scalar codec items of its own.
    let plain = rust_for(vec![speed_decl()]);
    assert!(
        source.matches("#[allow(deprecated)]").count()
            >= plain.matches("#[allow(deprecated)]").count() + 3,
        "a type that is not deprecated allows the lint only where the codec does, got:\n{plain}"
    );
}

/// A `boolean` type is vacuous, so it has no `new_unchecked`; its `new` is
/// `const` and infallible, and a constant constructs through that instead
/// (`scalar_ctor`).
#[test]
fn a_boolean_constant_constructs_through_new() {
    let decls = vec![
        public_decl(
            "Flag",
            primitive_type(
                v2::PrimitiveType::Boolean,
                init_value(true, Some("false")),
                None,
            ),
        ),
        public_decl(
            "ENABLED",
            v2::decl::Kind::ConstDef(v2::ConstDef {
                type_ref: Some("Flag".to_string()),
                value: "true".to_string(),
                regex: None,
            }),
        ),
    ];
    let source = rust_for(decls);
    assert!(
        source.contains("pub const ENABLED: Flag = Flag::new(true);"),
        "a boolean constant constructs through new, got:\n{source}"
    );
}

/// A typl type name is CamelCase (typl §15.1) and `ridl-sem` reserves no
/// identifier, so a package may declare `type Result`, `type Ok`, `type Err`,
/// `type TryFrom` or `type From`. Each is a struct in the same module as the
/// generated constructors, where it shadows the prelude name; the constructors
/// must therefore name the five by absolute path. A `rustc` run is the proof:
/// with `pub struct Result(i64);` in scope, an unqualified `Result<Self, _>`
/// fails with E0107.
#[test]
fn prelude_names_declared_by_the_package_compile() {
    let mut decls: Vec<v2::Decl> = ["Result", "Ok", "Err", "TryFrom", "From"]
        .into_iter()
        .map(|name| {
            public_decl(
                name,
                primitive_type(
                    v2::PrimitiveType::Integer,
                    init_value(true, Some("0")),
                    Some(v2::type_def::Width::IntWidth(v2::IntWidth::I32 as i32)),
                ),
            )
        })
        .collect();
    decls.push(speed_decl());
    let rust_source = rust_for(decls);

    let dir = tempfile::tempdir().expect("a temp dir is created");
    let source_path = dir.path().join("prelude_names.rs");
    std::fs::write(&source_path, &rust_source).expect("the generated source is written");
    let rlib = ridl_rt_rlib(dir.path());
    let status = std::process::Command::new("rustc")
        .args([
            "--edition",
            "2024",
            "--crate-type",
            "lib",
            "--emit",
            "metadata",
        ])
        .arg("-o")
        .arg(dir.path().join("prelude_names.rmeta"))
        .arg("--extern")
        .arg(format!("ridl_rt={}", rlib.display()))
        .arg(&source_path)
        .status()
        .expect("rustc must be installed and runnable for this test to be meaningful");
    assert!(
        status.success(),
        "a package declaring the prelude's names must compile, source:\n{rust_source}"
    );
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
        public_decl("Greeting", bounded_string_type(init_value(true, Some("")))),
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
                regex: Some("^[A-HJ-NPR-Z0-9]{17}$".to_string()),
            }),
        ),
    ];
    insta::assert_snapshot!(rust_with_codec(decls));
}

#[test]
fn struct_with_optional_and_reserved() {
    // A struct that mixes a normal field, a reserved tombstone (occupies an
    // ordinal, emits no field), and an optional field.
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
            // A `matches`-constrained string is not derivable.
            bounded_string_type(init_value(false, None)),
        ),
        public_decl("DriverProfile", v2::decl::Kind::StructDef(struct_def)),
    ];
    insta::assert_snapshot!(rust_with_codec(decls));
}

/// One struct with one named field, for the name-projection tests.
fn struct_with_field(name: &str, field_name: &str, type_ref: &str) -> v2::Decl {
    public_decl(
        name,
        v2::decl::Kind::StructDef(v2::StructDef {
            members: vec![field_member(named_field(
                field_name,
                1,
                type_ref,
                false,
                init_value(true, None),
            ))],
            fixed_layout: false,
        }),
    )
}

/// typl §15.1 makes field names camelCase, so an untransformed name draws
/// `non_snake_case` at every consumer of the generated module. The field name
/// goes through the pinned transform (ADR-0016 decisions 1 and 2).
///
/// Two sites project the name, and the assertions discriminate them: the
/// struct declaration in `emit_field`, and the `Default` initializer in
/// `struct_default`. Projecting one and not the other is worse than
/// projecting neither — the initializer would name a field the struct does
/// not have, which is E0560 — so the negative assertion is that the written
/// name appears nowhere at all, rather than that one particular line is
/// absent.
#[test]
fn a_struct_field_name_is_projected_to_snake_case() {
    let source = rust_for(vec![
        speed_decl(),
        struct_with_field("Reading", "sensorId", "Speed"),
    ]);
    assert!(source.contains("pub sensor_id:"), "got:\n{source}");
    assert!(
        source.contains("sensor_id: <Speed as ::core::default::Default>::default()"),
        "the `Default` initializer must name the projected field, got:\n{source}"
    );
    assert!(
        !source.contains("sensorId"),
        "the written name must reach no generated site, got:\n{source}"
    );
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
    insta::assert_snapshot!(rust_with_codec(decls));
}

/// driftsys/ridl#506: a variant is spelled through `pascal_case`, at every
/// site that names one — the declaration, the `TryFrom` arm, and the
/// `Default` value.
#[test]
fn an_enum_variant_is_spelled_in_pascal_case() {
    let source = rust_for(vec![public_decl(
        "Warning",
        v2::decl::Kind::EnumDef(v2::EnumDef {
            values: warning_bits(),
            reserved: Vec::new(),
            open: false,
        }),
    )]);
    assert!(source.contains("CheckEngine = 1"), "{source}");
    assert!(source.contains("Ok(Self::CheckEngine)"), "{source}");
    assert!(!source.contains("CHECK_ENGINE"), "{source}");
    assert!(!source.contains("LOW_FUEL"), "{source}");
}

/// `docs/archive/2026-09-26-enum-variant-pascal-case-design.md` §4: a model
/// written by a toolchain older than `Spellings.pascal` carries it empty, and
/// the backend derives it from `snake`. The output must be the same as from a
/// current model.
#[test]
fn an_empty_pascal_spelling_is_derived_from_snake() {
    let package = package(
        "veh.common",
        vec![public_decl(
            "Warning",
            v2::decl::Kind::EnumDef(v2::EnumDef {
                values: warning_bits(),
                reserved: Vec::new(),
                open: false,
            }),
        )],
    );
    let model = ridl_ir::codegen::lower(&package, &[]);
    let mut older = model.clone();
    for decl in &mut older.declarations {
        if let Some(ridl_ir::codegen::v1::declaration::Kind::Enum(def)) = decl.kind.as_mut() {
            for value in &mut def.values {
                value
                    .name
                    .as_mut()
                    .expect("a lowered value is named")
                    .pascal
                    .clear();
            }
        }
    }
    let current = super::generate_pipeline_over(&model, &[super::WireEncoding::FlatBuffers], false)
        .expect("generation succeeds")
        .rust_source;
    let derived = super::generate_pipeline_over(&older, &[super::WireEncoding::FlatBuffers], false)
        .expect("generation succeeds")
        .rust_source;
    assert!(current.contains("CheckEngine"), "{current}");
    assert_eq!(derived, current);
}

/// Values outside the typl convention (`docs/archive/2026-09-26-enum-variant-pascal-case-plan.md`,
/// Review Focus 1). `SELF` becomes
/// `Self`, which cannot be an identifier, and `ident()` escapes it to
/// `Self_`; `checkEngine` and `HTTPServer` become `CheckEngine` and
/// `HttpServer`. The generated enum must compile with
/// `non_camel_case_types` denied.
#[test]
fn an_enum_value_outside_the_typl_convention_compiles() {
    let rust_source = rust_for(vec![public_decl(
        "Direction",
        v2::decl::Kind::EnumDef(v2::EnumDef {
            values: vec![
                enum_value("SELF", 0),
                enum_value("checkEngine", 1),
                enum_value("HTTPServer", 2),
                // `Error` and `View` are the names of the associated types the
                // generated `TryFrom` and `Payload` impls declare. A variant
                // with the same name makes `Self::Error` / `Self::View`
                // ambiguous (rustc `ambiguous_associated_items`, deny by
                // default), so every emitted path to an associated item is
                // fully qualified.
                enum_value("ERROR", 3),
                enum_value("VIEW", 4),
            ],
            reserved: Vec::new(),
            open: false,
        }),
    )]);
    assert!(rust_source.contains("Self_ = 0"), "{rust_source}");
    assert!(rust_source.contains("CheckEngine = 1"), "{rust_source}");
    assert!(rust_source.contains("HttpServer = 2"), "{rust_source}");
    assert!(rust_source.contains("Error = 3"), "{rust_source}");
    assert!(rust_source.contains("View = 4"), "{rust_source}");

    let dir = tempfile::tempdir().expect("a temp dir is created");
    let source_path = dir.path().join("outside_convention.rs");
    let meta_path = dir.path().join("outside_convention.rmeta");
    std::fs::write(&source_path, &rust_source).expect("the generated source is written");
    let rlib = ridl_rt_rlib(dir.path());
    let status = std::process::Command::new("rustc")
        .args([
            "--edition",
            "2024",
            "--crate-type",
            "lib",
            "--emit",
            "metadata",
            "-D",
            "non_camel_case_types",
        ])
        .arg("-o")
        .arg(&meta_path)
        .arg("--extern")
        .arg(format!("ridl_rt={}", rlib.display()))
        .arg(&source_path)
        .status()
        .expect("rustc must be installed and runnable for this test to be meaningful");
    assert!(
        status.success(),
        "generated Rust must compile:\n{rust_source}"
    );
}

/// A union arm named `view` becomes the variant `View`, the name of the
/// associated type the generated `Payload` impl declares. The emitted paths
/// to that type are fully qualified, so the generated crate compiles.
#[test]
fn a_union_arm_named_view_compiles() {
    let union = v2::UnionDef {
        arms: vec![v2::UnionArm {
            name: "view".to_string(),
            ordinal: 1,
            type_ref: "Speed".to_string(),
            doc: String::new(),
            links: Vec::new(),
            see: Vec::new(),
            since: Vec::new(),
        }],
        is_result: false,
        reserved: Vec::new(),
    };
    let rust_source = rust_with_codec(vec![
        speed_decl(),
        public_decl("Reading", v2::decl::Kind::UnionDef(union)),
    ]);
    assert!(rust_source.contains("View(Speed)"), "{rust_source}");

    let dir = tempfile::tempdir().expect("a temp dir is created");
    let source_path = dir.path().join("union_arm_view.rs");
    let meta_path = dir.path().join("union_arm_view.rmeta");
    std::fs::write(&source_path, &rust_source).expect("the generated source is written");
    let rlib = ridl_rt_rlib(dir.path());
    let status = std::process::Command::new("rustc")
        .args([
            "--edition",
            "2024",
            "--crate-type",
            "lib",
            "--emit",
            "metadata",
            "-D",
            "non_camel_case_types",
        ])
        .arg("-o")
        .arg(&meta_path)
        .arg("--extern")
        .arg(format!("ridl_rt={}", rlib.display()))
        .arg(&source_path)
        .status()
        .expect("rustc must be installed and runnable for this test to be meaningful");
    assert!(
        status.success(),
        "generated Rust must compile:\n{rust_source}"
    );
}

/// The lexer admits any identifier as a bit name, so a bit can have the same
/// name as a generated item: the mask, the `get` accessor the backend used to
/// emit, or the `Error` type that `TryFrom` declares. The inherent impl block
/// holds only the bit constants, so the generated crate still compiles
/// (driftsys/ridl#562).
#[test]
fn an_enumset_bit_named_like_a_generated_item_compiles() {
    let rust_source = rust_for(vec![public_decl(
        "Features",
        v2::decl::Kind::EnumSetDef(v2::EnumSetDef {
            backing_enum: None,
            bits: vec![
                enum_value("DECLARED_MASK", 0),
                enum_value("get", 1),
                enum_value("Error", 2),
            ],
            width: v2::IntWidth::U8 as i32,
            open: false,
        }),
    )]);

    // The compile alone would pass with another item whose name no bit here
    // happens to use, so the block's contents are asserted too.
    let block_start = rust_source
        .find("impl Features {")
        .expect("the inherent impl block is emitted");
    let block = &rust_source[block_start..];
    let block = &block[..block.find("\n}").expect("the block is closed")];
    let items: Vec<&str> = block.lines().skip(1).map(str::trim).collect();
    assert_eq!(
        items,
        [
            "pub const DECLARED_MASK: Features = Features(1 << 0);",
            "#[allow(non_upper_case_globals)]",
            "pub const get: Features = Features(1 << 1);",
            "#[allow(non_upper_case_globals)]",
            "pub const Error: Features = Features(1 << 2);",
        ],
        "the inherent impl block holds the bit constants and nothing else, got:\n{rust_source}"
    );

    let dir = tempfile::tempdir().expect("a temp dir is created");
    let source_path = dir.path().join("enumset_item_names.rs");
    let meta_path = dir.path().join("enumset_item_names.rmeta");
    std::fs::write(&source_path, &rust_source).expect("the generated source is written");
    let rlib = ridl_rt_rlib(dir.path());
    let status = std::process::Command::new("rustc")
        .args([
            "--edition",
            "2024",
            "--crate-type",
            "lib",
            "--emit",
            "metadata",
        ])
        .arg("-o")
        .arg(&meta_path)
        .arg("--extern")
        .arg(format!("ridl_rt={}", rlib.display()))
        .arg(&source_path)
        .status()
        .expect("rustc must be installed and runnable for this test to be meaningful");
    assert!(
        status.success(),
        "generated Rust must compile:\n{rust_source}"
    );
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
    insta::assert_snapshot!(rust_with_codec(decls));
}

#[test]
fn enum_converts_from_a_raw_discriminant() {
    let source = rust_for(vec![gear_position_decl()]);
    assert!(
        source.contains("impl ::core::convert::TryFrom<::core::primitive::i64> for GearPosition")
    );
    assert!(source.contains("impl ::core::convert::From<GearPosition> for ::core::primitive::i64"));
    assert!(source.contains("::ridl_rt::payload::Rule::Variant"));
    // Each arm carries the declared discriminant, not the variant's position.
    // Asserting one arm of the gap is what distinguishes the two: over a
    // fixture numbered contiguously from zero, arms built from the position
    // emit identical source.
    assert!(
        source.contains("7 => ::core::result::Result::Ok(Self::Reverse)"),
        "the arm maps the declared discriminant, got:\n{source}"
    );
}

#[test]
fn enum_set_rejects_bits_outside_the_declared_mask() {
    let source = rust_for(vec![features_decl()]);
    assert!(source.contains("impl ::core::convert::TryFrom<::core::primitive::i64> for Features"));
    // The declared bits are positions 0 to 3, so the mask is 0b1111. The
    // value is asserted rather than the constant's presence: a fold that
    // ORed the bit positions instead of shifting by them would still emit a
    // `DECLARED_MASK`, and would still pass a presence check.
    assert!(
        source.contains("const DECLARED_MASK: ::core::primitive::i64 = 15"),
        "the mask is the union of the declared bits, got:\n{source}"
    );
}

/// An open `DtcStatus`-like enum: two declared values and `open`.
fn open_enum_decl() -> v2::Decl {
    public_decl(
        "DtcStatus",
        v2::decl::Kind::EnumDef(v2::EnumDef {
            values: vec![enum_value("INACTIVE", 0), enum_value("ACTIVE", 1)],
            reserved: Vec::new(),
            open: true,
        }),
    )
}

/// An open `Flags`-like enum set: one declared bit and `open`.
fn open_enum_set_decl() -> v2::Decl {
    public_decl(
        "Flags",
        v2::decl::Kind::EnumSetDef(v2::EnumSetDef {
            backing_enum: None,
            bits: vec![enum_value("A", 0)],
            width: v2::IntWidth::U8 as i32,
            open: true,
        }),
    )
}

/// An open enum carries an `Unknown` variant over a generated newtype, is
/// `#[non_exhaustive]`, has no `#[repr(i64)]` and converts through `From`
/// in both directions; `TryFrom<i64>` is not emitted for it.
#[test]
fn an_open_enum_has_an_unknown_variant_and_is_non_exhaustive() {
    let source = rust_with_codec(vec![open_enum_decl()]);
    assert!(source.contains("#[non_exhaustive]"), "{source}");
    assert!(source.contains("Unknown(UnknownDtcStatus)"), "{source}");
    assert!(
        source.contains("pub struct UnknownDtcStatus(::core::primitive::i64)"),
        "{source}"
    );
    assert!(
        source.contains("pub const fn raw(self) -> ::core::primitive::i64"),
        "{source}"
    );
    assert!(
        source.contains("impl ::core::convert::From<::core::primitive::i64> for DtcStatus"),
        "{source}"
    );
    assert!(
        source.contains("impl ::core::convert::From<DtcStatus> for ::core::primitive::i64"),
        "{source}"
    );
    assert!(!source.contains("repr(i64)"), "{source}");
    assert!(
        !source.contains("TryFrom<::core::primitive::i64> for DtcStatus"),
        "{source}"
    );
    // Decode converts through `From`; encode refuses integers outside int32.
    assert!(
        source.contains("::core::primitive::i32::try_from"),
        "{source}"
    );
    insta::assert_snapshot!(source);
}

/// An open enum set converts from any integer through `From<i64>`, keeps
/// every bit, and reports the bits outside the declared mask.
#[test]
fn an_open_enumset_converts_from_any_integer() {
    let source = rust_with_codec(vec![open_enum_set_decl()]);
    assert!(
        source.contains("impl ::core::convert::From<::core::primitive::i64> for Flags"),
        "{source}"
    );
    assert!(
        source.contains("pub const fn unknown_bits(self) -> ::core::primitive::i64"),
        "{source}"
    );
    assert!(
        !source.contains("TryFrom<::core::primitive::i64> for Flags"),
        "{source}"
    );
    // The codec converts through `From`, with no value check in `verify`;
    // the one `try_from` left is the encoder's width check, over the `u8`
    // the highest declared bit infers.
    assert!(
        !source.contains("TryFrom<::core::primitive::i64>>::try_from"),
        "{source}"
    );
    assert!(
        source.contains("::core::primitive::u8::try_from(::core::primitive::i64::from(__s))"),
        "{source}"
    );
    assert!(!source.contains("non_exhaustive"), "{source}");
    insta::assert_snapshot!(source);
}

/// The generated code of an open enum and an open enum set compiles against
/// `ridl-rt`, with the FlatBuffers and the proto3 codec over them.
#[test]
fn an_open_enum_and_enum_set_compile() {
    let source = generate_pipeline(
        &package("veh.common", vec![open_enum_decl(), open_enum_set_decl()]),
        &[WireEncoding::FlatBuffers, WireEncoding::Proto3],
        false,
        &[],
    )
    .expect("generates")
    .rust_source;
    let dir = tempfile::tempdir().expect("a temp dir is created");
    let source_path = dir.path().join("open_enums.rs");
    let meta_path = dir.path().join("open_enums.rmeta");
    std::fs::write(&source_path, &source).expect("the generated source is written");
    let rlib = ridl_rt_rlib(dir.path());
    let status = std::process::Command::new("rustc")
        .args([
            "--edition",
            "2024",
            "--crate-type",
            "lib",
            "--emit",
            "metadata",
            "-D",
            "warnings",
        ])
        .arg("-o")
        .arg(&meta_path)
        .arg("--extern")
        .arg(format!("ridl_rt={}", rlib.display()))
        .arg(&source_path)
        .status()
        .expect("rustc must be installed and runnable for this test to be meaningful");
    assert!(status.success(), "generated Rust must compile:\n{source}");
}

/// An open declaration generates with podbuf among the encodings: the podbuf
/// codec reads an undeclared value of an open enum as `Unknown` and keeps an
/// undeclared bit of an open enum set (ADR-0031 decision 12), so the backend
/// refuses neither.
#[test]
fn an_open_declaration_with_podbuf_among_the_encodings_generates() {
    let source = generate_pipeline(
        &package("veh.common", vec![open_enum_decl(), open_enum_set_decl()]),
        &[WireEncoding::FlatBuffers, WireEncoding::Podbuf],
        false,
        &[],
    )
    .expect("an open declaration generates under podbuf")
    .rust_source;
    assert!(source.contains("__ridl_podbuf_verify"), "{source}");
}

#[test]
fn a_bit_position_outside_the_int64_domain_does_not_panic_codegen() {
    // `ridl-sem` reports TYPL-111 for a position outside 0..=63 and still
    // carries the bit into the IR, so codegen is handed one. Folding it into
    // the mask would shift by 64 and panic in a debug build; codegen is
    // total, so the bit contributes nothing and the checker's diagnostic is
    // what reports it.
    let source = rust_for(vec![public_decl(
        "Odd",
        v2::decl::Kind::EnumSetDef(v2::EnumSetDef {
            backing_enum: None,
            bits: vec![
                enum_value("IN_DOMAIN", 1),
                enum_value("TOO_HIGH", 64),
                enum_value("NEGATIVE", -1),
            ],
            width: v2::IntWidth::U8 as i32,
            open: false,
        }),
    )]);
    assert!(
        source.contains("const DECLARED_MASK: ::core::primitive::i64 = 2"),
        "only the in-domain bit reaches the mask, got:\n{source}"
    );
}

#[test]
fn the_highest_declared_bit_is_in_domain() {
    // Bit 63 is the highest position the int64 domain admits (typl §9.3), so
    // it belongs in the mask. The domain guard is an inclusive range for this
    // reason: an exclusive one would drop a declared bit, and `TryFrom` would
    // then refuse a value that is in contract.
    let source = rust_for(vec![public_decl(
        "Wide",
        v2::decl::Kind::EnumSetDef(v2::EnumSetDef {
            backing_enum: None,
            bits: vec![enum_value("TOP", 63)],
            width: v2::IntWidth::U64 as i32,
            open: false,
        }),
    )]);
    assert!(
        source.contains("const DECLARED_MASK: ::core::primitive::i64 = -9223372036854775808"),
        "bit 63 is in the mask, got:\n{source}"
    );
}

/// The `#[allow(deprecated)]` branch of `emit_enum` and `emit_enum_set`.
///
/// [`a_deprecated_scalar_allows_deprecated_on_its_impls`] covers
/// `emit_type_def` only. A deprecated enum or enum set reaches neither of the
/// two emitters this exercises, so without this test both branches could be
/// replaced by an empty token stream with nothing failing.
#[test]
fn a_deprecated_enum_and_enum_set_allow_deprecated_on_their_impls() {
    let source = rust_for(vec![
        v2::Decl {
            deprecated: Some("use Gear".to_string()),
            ..gear_position_decl()
        },
        v2::Decl {
            deprecated: Some("use Flags".to_string()),
            ..features_decl()
        },
    ]);
    // The enum's two trait impls, and the enum set's inherent block and two
    // trait impls. A lower bound, not an exact total: `defaults.rs` emits a
    // `Default` impl that still draws the lint, and closing that gap must not
    // fail this test.
    assert!(
        source.matches("#[allow(deprecated)]").count() >= 5,
        "each generated impl of a deprecated enum or enum set allows the lint, got:\n{source}"
    );
    // As above: the codec's own items carry the attribute whatever the
    // declaration says, and decision 8 gave an enum and an enum set some.
    let plain = rust_for(vec![gear_position_decl(), features_decl()]);
    assert!(
        source.matches("#[allow(deprecated)]").count()
            >= plain.matches("#[allow(deprecated)]").count() + 5,
        "declarations that are not deprecated allow the lint only where the codec does, \
         got:\n{plain}"
    );
}

#[test]
fn an_internal_enum_set_keeps_its_visibility_on_every_generated_item() {
    // The bit constants carry the declaration's visibility. They are the only
    // items in the enum set's inherent impl block (driftsys/ridl#562).
    //
    // No lint catches a literal `pub` here. An associated item's effective
    // visibility is capped by the impl's self type, so `pub const` inside an
    // inherent impl of a `pub(crate)` type is accepted in silence — checked
    // with rustc under `-D private-interfaces -D private-bounds`, which exits
    // 0. `private_interfaces` fires on a public field or signature that
    // exposes a private type, which is the driftsys/ridl#161 shape and not
    // this one. This assertion is the only thing that observes the
    // visibility, so do not weaken it on the assumption that the corpus
    // proof's lint flags would catch a regression.
    let source = rust_for(vec![v2::Decl {
        visibility: v2::Visibility::Internal as i32,
        ..features_decl()
    }]);
    for bit in warning_bits() {
        let name = &bit.name;
        assert!(
            source.contains(&format!("pub(crate) const {name}: Features")),
            "the bit `{name}` carries the declaration's visibility, got:\n{source}"
        );
    }
    assert!(
        !source.contains("pub const "),
        "no generated item of an internal enum set is public, got:\n{source}"
    );
}

#[test]
fn enumset_derived_form() {
    // The derived form carries a backing enum name; the checker copies the
    // backing enum's values into `bits`, so the emitted Rust is identical to
    // the standalone form.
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
    insta::assert_snapshot!(rust_with_codec(decls));
}

/// A struct whose IR `fixed_layout` flag holds carries no layout attribute.
/// The C header and the extern-C face that `#[repr(C)]` served were retired
/// (ADR-0018 decision 6), and the layout belongs to the separate layout struct
/// of ADR-0020 decision 1 and the codec between the two, so a domain type is a
/// value object and nothing more. `#[repr(transparent)]` on a scalar newtype
/// is unaffected: it constrains nothing.
#[test]
fn a_fixed_layout_struct_carries_no_layout_attribute() {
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
    let decls = vec![
        speed_decl(),
        public_decl("SensorReading", v2::decl::Kind::StructDef(reading)),
    ];
    let rust = rust_with_codec(decls);

    assert!(
        !rust.contains("repr(C)"),
        "a domain type carries no `repr(C)`, emitted:\n{rust}"
    );
    // The scalar newtype keeps its own attribute, which is a different one.
    assert!(
        rust.contains("repr(transparent)"),
        "a scalar newtype keeps `repr(transparent)`, emitted:\n{rust}"
    );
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
    insta::assert_snapshot!(rust_with_codec(decls));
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
fn tuple_field_generates_named_struct() {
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
    insta::assert_snapshot!(rust_with_codec(decls));
}

/// A tuple field name is camelCase in typl exactly as a struct field name is
/// (typl §15.1), and the struct a tuple generates carries it as a Rust field
/// name, so it goes through the same pinned transform (ADR-0016 decisions 1
/// and 2).
///
/// Two sites project it, and the assertions discriminate them: the generated
/// struct in `emit_tuple_struct`, and the `Default` initializer in
/// `tuple_default_expr`. Projecting one and not the other is E0560, so the
/// negative assertion is that the written name reaches no generated site.
///
/// Two tuple field names distinct in typl can still project to one Rust field
/// name (driftsys/ridl#449). The backend's claim table refuses that pair
/// before anything is emitted; `tests/name_collision_claims.rs` pins it.
#[test]
fn a_tuple_field_name_is_projected_to_snake_case() {
    let bounds = shaped_field("range", 1, tuple_of(&[("minSpeed", "Speed")]));
    let decls = vec![
        speed_decl(),
        public_decl(
            "SensorBounds",
            v2::decl::Kind::StructDef(v2::StructDef {
                members: vec![field_member(bounds)],
                fixed_layout: false,
            }),
        ),
    ];
    let source = rust_for(decls);
    assert!(source.contains("pub min_speed:"), "got:\n{source}");
    assert!(
        source.contains("min_speed: <Speed as ::core::default::Default>::default()"),
        "the `Default` initializer must name the projected field, got:\n{source}"
    );
    assert!(
        !source.contains("minSpeed"),
        "the written name must reach no generated site, got:\n{source}"
    );
}

/// A struct field whose type is `kind`, at `ordinal`.
fn shaped_field(name: &str, ordinal: u32, kind: v2::field_type::Kind) -> v2::Field {
    v2::Field {
        ordinal,
        r#type: Some(v2::FieldType {
            optional: false,
            kind: Some(kind),
        }),
        ..named_field(name, ordinal, "", false, init_value(true, None))
    }
}

/// A tuple type whose fields are the given `(name, type_ref)` pairs.
fn tuple_of(fields: &[(&str, &str)]) -> v2::field_type::Kind {
    v2::field_type::Kind::Tuple(v2::TupleType {
        fields: fields
            .iter()
            .map(|(name, type_ref)| tuple_field(name, type_ref))
            .collect(),
    })
}

/// A tuple under an `internal` declaration generates a **`pub(crate)`** struct,
/// in every typl position that can reach one, and the struct compiles under
/// `-D private-interfaces` (issue #167).
///
/// A tuple is anonymous in source, so the struct it generates has no visibility
/// of its own to declare; before this fix it was fixed at `pub`, which put a
/// `pub(crate)` payload type into a `pub` struct's field. `ridlc check` accepts
/// that source — an `internal` declaration may name `internal` declarations
/// freely (typl §3.3) — so the generated module was the only thing wrong with
/// it, and only rustc could say so.
///
/// **All five typl positions are exercised, not one.** Issue #161 was reported
/// as two positions and turned out to be twenty; a fix verified on the direct
/// field alone would leave the array element, the optional, the map value and
/// the nested tuple emitting `pub`, and every one of them reaches
/// `field_type_tokens` by its own branch. The nested tuple is the one that
/// cannot be found during the declaration walk at all: it is discovered only
/// while emitting the outer tuple's fields, from the flat worklist, which is
/// exactly where the inducing declaration is out of reach.
///
/// The `rustc` run is the proof rather than the string assertions: a snapshot
/// records what was emitted, not that it is valid Rust, and this defect
/// produced output that a plain `rustc` invocation accepts with a warning.
#[test]
fn a_tuple_under_an_internal_declaration_is_package_private() {
    let hidden = v2::Decl {
        visibility: v2::Visibility::Internal as i32,
        ..public_decl(
            "Hidden",
            primitive_type(
                v2::PrimitiveType::Integer,
                init_value(true, Some("0")),
                Some(v2::type_def::Width::IntWidth(v2::IntWidth::U16 as i32)),
            ),
        )
    };
    let holder = v2::StructDef {
        members: vec![
            // 1. a direct tuple field
            field_member(shaped_field("direct", 1, tuple_of(&[("a", "Hidden")]))),
            // 2. a tuple as an array element
            field_member(shaped_field(
                "arr",
                2,
                v2::field_type::Kind::Array(Box::new(v2::ArrayType {
                    element: Some(Box::new(v2::FieldType {
                        optional: false,
                        kind: Some(tuple_of(&[("b", "Hidden")])),
                    })),
                    min: 3,
                    max: 3,
                })),
            )),
            // 3. an optional tuple field
            field_member(v2::Field {
                r#type: Some(v2::FieldType {
                    optional: true,
                    kind: Some(tuple_of(&[("c", "Hidden")])),
                }),
                ..shaped_field("opt", 3, tuple_of(&[("c", "Hidden")]))
            }),
            // 4. a tuple as a map value
            field_member(shaped_field(
                "mp",
                4,
                v2::field_type::Kind::Map(Box::new(v2::MapType {
                    key: Some(Box::new(v2::FieldType {
                        optional: false,
                        // A bare `string` map key is lowered with typl
                        // §4.4's `[0..256]` default (driftsys/ridl#459), so
                        // it reaches a backend as an inline scalar.
                        kind: Some(v2::field_type::Kind::InlineScalar(Box::new(v2::TypeDef {
                            backing: Some(v2::Backing {
                                kind: Some(v2::backing::Kind::Primitive(
                                    v2::PrimitiveType::String as i32,
                                )),
                            }),
                            constraint: Some(v2::Constraint {
                                len_max: Some(256),
                                ..Default::default()
                            }),
                            declared_init: None,
                            init: None,
                            width: None,
                        }))),
                    })),
                    value: Some(Box::new(v2::FieldType {
                        optional: false,
                        kind: Some(tuple_of(&[("d", "Hidden")])),
                    })),
                    min: 0,
                    max: 4,
                })),
            )),
            // 5. a tuple nested inside a tuple — reached only by draining the
            //    worklist, after the declaration walk has finished.
            field_member(shaped_field(
                "nested",
                5,
                v2::field_type::Kind::Tuple(v2::TupleType {
                    fields: vec![v2::TupleField {
                        name: "e".to_string(),
                        r#type: Some(v2::FieldType {
                            optional: false,
                            kind: Some(tuple_of(&[("f", "Hidden")])),
                        }),
                    }],
                }),
            )),
        ],
        fixed_layout: false,
    };
    // The regression direction, in the same module: a public struct's tuple
    // stays `pub`. Its payload is the public `Counter`, because a public
    // declaration naming an `internal` one is TYPL-005 and never reaches a
    // backend.
    let shown = v2::StructDef {
        members: vec![field_member(shaped_field(
            "direct",
            1,
            tuple_of(&[("g", "Counter")]),
        ))],
        fixed_layout: false,
    };

    let rust_source = rust_for(vec![
        counter_decl(),
        hidden,
        v2::Decl {
            visibility: v2::Visibility::Internal as i32,
            ..public_decl("Holder", v2::decl::Kind::StructDef(holder))
        },
        public_decl("Shown", v2::decl::Kind::StructDef(shown)),
    ]);

    for item in [
        "pub(crate) struct HolderDirect",
        "pub(crate) struct HolderArrElement",
        "pub(crate) struct HolderOpt",
        "pub(crate) struct HolderMpValue",
        "pub(crate) struct HolderNested",
        "pub(crate) struct HolderNestedE",
    ] {
        assert!(
            rust_source.contains(item),
            "a tuple under an `internal` declaration must emit `{item}`, got:\n{rust_source}"
        );
    }
    // `pub(crate) struct X` does not contain `pub struct X`, so these are
    // genuine negatives rather than restatements of the loop above.
    for leaked in [
        "pub struct HolderDirect",
        "pub struct HolderArrElement",
        "pub struct HolderOpt",
        "pub struct HolderMpValue",
        "pub struct HolderNested",
        "pub struct HolderNestedE",
    ] {
        assert!(
            !rust_source.contains(leaked),
            "a tuple under an `internal` declaration must not emit `{leaked}`, \
             got:\n{rust_source}"
        );
    }
    assert!(
        rust_source.contains("pub struct ShownDirect"),
        "a public declaration's tuple must still be `pub`, got:\n{rust_source}"
    );

    // The proof. `private-interfaces` and `private-bounds` are denied by name
    // rather than with a blanket `-D warnings`, matching `rustc_accepts` in
    // `crates/ridlc/tests/corpus.rs`: the generated code carries dead-code
    // lints that say nothing about visibility.
    //
    // `non_snake_case` is denied beside them so that a field name reaching
    // generated Rust verbatim fails this run rather than warning in it. It is
    // inert on this fixture, whose every field name is a single word: the
    // proof that guards issue #243 is `appendix_a_compiles_with_rustc`, whose
    // IR carries `sensorId` and `isOpen`. The deny here is what makes this
    // proof stay a proof if a multi-word field name is ever added to the
    // fixture. `non_camel_case_types` is denied too, for driftsys/ridl#506; it
    // is inert on this fixture, which declares no enum.
    let dir = tempfile::tempdir().expect("a temp dir is created");
    let source_path = dir.path().join("internal_tuple.rs");
    std::fs::write(&source_path, &rust_source).expect("the generated source is written");
    let rlib = ridl_rt_rlib(dir.path());
    let status = std::process::Command::new("rustc")
        .args([
            "--edition",
            "2024",
            "--crate-type",
            "lib",
            "--emit",
            "metadata",
            "-D",
            "private-interfaces",
            "-D",
            "private-bounds",
            "-D",
            "non_snake_case",
            "-D",
            "non_camel_case_types",
        ])
        .arg("-o")
        .arg(dir.path().join("internal_tuple.rmeta"))
        .arg("--extern")
        .arg(format!("ridl_rt={}", rlib.display()))
        .arg(&source_path)
        .status()
        .expect("rustc must be installed and runnable for this test to be meaningful");
    assert!(
        status.success(),
        "a tuple under an `internal` declaration must compile under \
         `-D private-interfaces`, source:\n{rust_source}"
    );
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
    insta::assert_snapshot!(rust_with_codec(decls));
}

/// A vector of the bare `boolean` primitive, and a vector of `Engaged`, a
/// named scalar over the same backing (driftsys/ridl#518). The codec's
/// vector-of-scalar encode path widens every element to bytes with
/// `to_le_bytes`, a method `bool` does not have, so a struct with either
/// shape of a `[bool]` field did not compile. This pins the fix for both:
/// each element is widened to `u8` first, one byte, matching `boolean`'s own
/// FlatBuffers width. The fix tests `Scalar::prim`, which is `Prim::Bool`
/// for both shapes, rather than `Scalar::repr`, which is `Repr::Bool` for
/// `values` and `Repr::Named` for `engaged` — a fix keyed on `repr` instead
/// would compile `values` and still miss `engaged`, so both shapes are
/// pinned here rather than one.
///
/// Built from hand-written IR, like every other snapshot in this file,
/// rather than from `tests/fixtures/flatbuffers_bool_vector.ridl`: no other
/// snapshot test here compiles a fixture through `ridlc::compile`, so this
/// one keeps that convention; the fixture's own compile-and-round-trip proof
/// lives in `tests/flatbuffers_bool_vector.rs`, which this snapshot mirrors
/// in shape (the same two fields, the same names) rather than duplicates in
/// mechanism.
#[test]
fn bool_vector_field() {
    let struct_def = v2::StructDef {
        members: vec![
            field_member(shaped_field(
                "values",
                1,
                v2::field_type::Kind::Array(Box::new(v2::ArrayType {
                    element: Some(Box::new(v2::FieldType {
                        optional: false,
                        kind: Some(v2::field_type::Kind::Primitive(
                            v2::PrimitiveType::Boolean as i32,
                        )),
                    })),
                    min: 0,
                    max: 4,
                })),
            )),
            field_member(v2::Field {
                ordinal: 2,
                ..array_field("engaged", "Engaged", 0, 4)
            }),
        ],
        fixed_layout: false,
    };
    let decls = vec![
        public_decl(
            "Engaged",
            primitive_type(
                v2::PrimitiveType::Boolean,
                init_value(true, Some("false")),
                None,
            ),
        ),
        public_decl("Flags", v2::decl::Kind::StructDef(struct_def)),
    ];
    let source = rust_with_codec(decls);
    // `clippy::identity_op` rejects a multiplication by 1, which the encoder
    // would emit for a one-byte element if it did not skip it.
    assert!(
        !source.contains("* 1usize") && !source.contains("1usize *"),
        "a one-byte element must not be multiplied by its stride"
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
    insta::assert_snapshot!(rust_with_codec(decls));
}

/// A map whose declared count is exact is still a `Vec<(K, V)>`, so a value of
/// another length is representable and the encoder checks it. A list with an
/// exact count is `[T; N]`, whose length no sender can get wrong, and draws no
/// check; the two shapes differ, so the map is pinned here
/// (driftsys/ridl#829).
#[test]
fn fixed_map_is_checked_before_encoding() {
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
                max: 3,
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
    let rust = rust_with_codec(decls);

    // The encoder refuses a map of another length, with the rule and the owner
    // the verifier reports for the same value.
    assert!(
        rust.contains("__c.len() != 3usize"),
        "the encoder must check the exact count, emitted:\n{rust}"
    );
    assert!(
        rust.contains("EncodeError::Contract"),
        "the refusal must be a contract error, emitted:\n{rust}"
    );
    // And the verifier keeps its own check, so the two sides agree.
    assert!(
        rust.contains("__v.len != 3usize"),
        "the verifier must keep its check, emitted:\n{rust}"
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
    insta::assert_snapshot!(rust_with_codec(decls));
}

// ---------------------------------------------------------------------------
// Default derivation — the leaf-recursion rule.
// ---------------------------------------------------------------------------

#[test]
fn derivable_scalar_gets_default_with_derived_value() {
    // A numeric type whose range excludes 0 defaults to `min`, not 0.
    let ranged = v2::decl::Kind::TypeDef(v2::TypeDef {
        backing: Some(v2::Backing {
            kind: Some(v2::backing::Kind::Unit("Cel".to_string())),
        }),
        constraint: Some(constraint(Some("10.0"), Some("40.0"), Some("0.5"))),
        declared_init: None,
        init: Some(init_value(true, Some("10.0"))),
        width: Some(v2::type_def::Width::FloatWidth(v2::FloatWidth::F32 as i32)),
    });
    let source = rust_for(vec![public_decl("Warm", ranged)]);
    assert!(
        source.contains("impl ::core::default::Default for Warm"),
        "a derivable scalar must get a Default impl, got:\n{source}"
    );
    assert!(
        source.contains("Warm::new_unchecked(10.0)"),
        "the derived init must be the range minimum 10.0, got:\n{source}"
    );
}

#[test]
fn leaf_recursion_denies_default_through_a_composite_field() {
    // The trap: `Outer { inner: Inner }` where `Inner` holds a non-derivable
    // leaf. T15 marks `Outer.inner.init.derivable == true` (a one-level flag),
    // yet neither `Inner` nor `Outer` is Default-constructible, so neither may
    // receive an `impl Default`.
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
        public_decl("Vin", bounded_string_type(init_value(false, None))),
        public_decl("Inner", v2::decl::Kind::StructDef(inner)),
        public_decl("Outer", v2::decl::Kind::StructDef(outer)),
    ];
    let source = rust_for(decls);
    assert!(
        !source.contains("impl ::core::default::Default for Inner"),
        "Inner has a non-derivable leaf; it must not get a Default, got:\n{source}"
    );
    assert!(
        !source.contains("impl ::core::default::Default for Outer"),
        "Outer transitively contains a non-derivable leaf; it must not get a Default despite the one-level flag, got:\n{source}"
    );
}

#[test]
fn enumset_default_is_the_empty_set() {
    let source = rust_for(vec![public_decl(
        "WarningFlags",
        v2::decl::Kind::EnumSetDef(v2::EnumSetDef {
            backing_enum: None,
            bits: warning_bits(),
            width: v2::IntWidth::U8 as i32,
            open: false,
        }),
    )]);
    assert!(
        source.contains("WarningFlags(0)"),
        "the enumset default must be the empty-set sentinel 0, got:\n{source}"
    );
}

#[test]
fn enum_default_prefers_the_zero_discriminant() {
    // Values start at 5; none is 0, so the default is the lowest declared.
    let source = rust_for(vec![public_decl(
        "Mode",
        v2::decl::Kind::EnumDef(v2::EnumDef {
            values: vec![enum_value("SLOW", 5), enum_value("FAST", 9)],
            reserved: Vec::new(),
            open: false,
        }),
    )]);
    assert!(
        source.contains("Mode::Slow"),
        "with no zero value the default is the lowest discriminant, got:\n{source}"
    );
}

// ---------------------------------------------------------------------------
// Appendix B — the full typl example.
// ---------------------------------------------------------------------------

/// The typl reference Appendix B package `veh.common`, built as IR v2 with
/// populated init values (T15). Cross-package references to `ridl.std` are
/// fully qualified, as the resolver leaves them (typl §3.2).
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

/// The item that follows each `#[allow(dead_code)]` line of `source`.
fn items_after_dead_code_allowance(source: &str) -> Vec<&str> {
    let lines: Vec<&str> = source.lines().collect();
    lines
        .iter()
        .enumerate()
        .filter(|(_, line)| line.trim() == "#[allow(dead_code)]")
        .map(|(index, _)| lines[index + 1])
        .collect()
}

/// An `internal` declaration is emitted as `pub(crate)`, and nothing outside the
/// crate reaches it, so the type, its views and its codec draw `dead_code`
/// in a consumer that builds the crate with `-D warnings`. Each item the
/// declaration induces carries `#[allow(dead_code)]`; an item of a public
/// declaration carries none, so dead code there is still reported.
#[test]
fn an_internal_declaration_allows_dead_code_on_each_item_and_a_public_one_does_not() {
    let Generated { rust_source, .. } =
        generate_codec(&appendix_b()).expect("Appendix B generates");
    for item in [
        "pub(crate) struct RawWheelFrame {",
        "pub(crate) struct RawWheelFrameFbView<'a> {",
        "impl<'a> RawWheelFrameFbView<'a> {",
        "pub(crate) fn __ridl_fb_encode_RawWheelFrame(",
    ] {
        assert!(
            rust_source.contains(&format!("#[allow(dead_code)]\n{item}")),
            "the internal item `{item}` must carry the allowance directly, got:\n{rust_source}"
        );
    }
    // Every allowance sits on an item of the one internal declaration (or its
    // codec), never on an item of a public one.
    let items = items_after_dead_code_allowance(&rust_source);
    assert!(!items.is_empty(), "no allowance was emitted");
    for item in items {
        assert!(
            item.contains("RawWheelFrame"),
            "the allowance sits on `{item}`, which is not an item of the internal declaration"
        );
    }
}

/// An internal constant, enum and union carry the allowance as well, and the
/// public declarations beside them do not.
#[test]
fn an_internal_constant_enum_and_union_allow_dead_code() {
    let internal = |decl: v2::Decl| v2::Decl {
        visibility: v2::Visibility::Internal as i32,
        ..decl
    };
    let reading = v2::StructDef {
        members: vec![field_member(named_field(
            "value",
            1,
            "Counter",
            false,
            init_value(true, None),
        ))],
        fixed_layout: true,
    };
    let union = v2::UnionDef {
        arms: vec![v2::UnionArm {
            name: "ok".to_string(),
            ordinal: 1,
            type_ref: "Reading".to_string(),
            doc: String::new(),
            links: Vec::new(),
            see: Vec::new(),
            since: Vec::new(),
        }],
        is_result: false,
        reserved: Vec::new(),
    };
    let source = rust_for(vec![
        counter_decl(),
        public_decl("Reading", v2::decl::Kind::StructDef(reading)),
        internal(gear_position_decl()),
        internal(public_decl("HiddenUnion", v2::decl::Kind::UnionDef(union))),
        internal(public_decl(
            "HIDDEN_MAX",
            v2::decl::Kind::ConstDef(v2::ConstDef {
                type_ref: Some("Counter".to_string()),
                value: "7".to_string(),
                regex: None,
            }),
        )),
    ]);
    for item in [
        "pub(crate) enum GearPosition {",
        "pub(crate) enum HiddenUnion {",
        "pub(crate) const HIDDEN_MAX",
    ] {
        assert!(
            source.contains(&format!("#[allow(dead_code)]\n{item}")),
            "the internal item `{item}` must carry the allowance directly, got:\n{source}"
        );
    }
    for item in items_after_dead_code_allowance(&source) {
        assert!(
            ["GearPosition", "HiddenUnion", "HIDDEN_MAX"]
                .iter()
                .any(|name| item.contains(name)),
            "the allowance sits on `{item}`, which is not an item of an internal declaration"
        );
    }
}

#[test]
fn appendix_b_rust_snapshot() {
    let Generated { rust_source, .. } =
        generate_codec(&appendix_b()).expect("Appendix B generates");
    insta::assert_snapshot!(rust_source);
}

/// Builds `ridl-rt` as an rlib with plain `rustc`, so a compile proof can
/// pass `--extern ridl_rt=<path>` for the generated source that names the
/// runtime.
///
/// Every generated named scalar names `::ridl_rt::payload::Violation` from its
/// `new`, so every compile proof over generated code passes `--extern`;
/// [`the_compile_proof_harness_links_ridl_rt`] checks the helper on its own,
/// with a source that has no other way to fail.
///
/// One `rustc` call over its `lib.rs` is the whole build: `ridl-rt` is
/// `no_std` with the encoding features and has no dependency in any feature
/// combination (ADR-0021 decision 8). It is built with the same `rustc` the
/// proof itself spawns; an
/// rlib built by another toolchain is rejected with E0514, which is what
/// happens if this is hoisted to a shared location outside the repository.
///
/// **The three encoding features are enabled here**, which is the proof
/// mechanism the FlatBuffers codec settled. A generated `Payload<E>` implementation
/// names items that a feature gates — `ridl_rt::flatbuffers` is the first —
/// and this rlib is what every compile proof links, so a proof over generated
/// codec code does not compile against a bare build. One `--cfg` argument per
/// encoding is the whole mechanism; the alternative considered was a cargo
/// build of an emitted crate with path dependencies, which costs a manifest,
/// a target directory and a cargo run per proof and still does not build what
/// a consumer outside this repository builds. Enabling all three rather than
/// only `flatbuffers` is so that the other encodings inherit a working proof
/// without editing this helper again.
///
/// Edition 2021 is the edition `crates/ridl-rt/Cargo.toml` declares. The
/// generated code keeps compiling as edition 2024; the two are independent.
fn ridl_rt_rlib(dir: &std::path::Path) -> std::path::PathBuf {
    let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("ridl-rt")
        .join("src")
        .join("lib.rs");
    let rlib = dir.join("libridl_rt.rlib");
    let status = std::process::Command::new("rustc")
        .args([
            "--edition",
            "2021",
            "--crate-type",
            "rlib",
            "--crate-name",
            "ridl_rt",
        ])
        .arg("--cfg")
        .arg(r#"feature="flatbuffers""#)
        .arg("--cfg")
        .arg(r#"feature="proto3""#)
        .arg("--cfg")
        .arg(r#"feature="podbuf""#)
        .arg(&source)
        .arg("-o")
        .arg(&rlib)
        .status()
        .expect("rustc must be installed and runnable for this test to be meaningful");
    assert!(
        status.success(),
        "ridl-rt must build as an rlib for the compile proofs to see it"
    );
    // An rlib is an `ar` archive. Asserting the magic distinguishes a real
    // rlib from a metadata-only file under the same name, which a proof using
    // `--emit metadata` would accept while nothing that links could.
    let head = std::fs::read(&rlib).expect("the rlib is readable");
    assert!(
        head.starts_with(b"!<arch>\n"),
        "the helper must produce an rlib archive, not metadata under an rlib name"
    );
    rlib
}

/// A hand-written stand-in for the `regex` crate, built as an rlib with plain
/// `rustc` the same way [`ridl_rt_rlib`] builds `ridl-rt`. `regex` is not a
/// dependency of this crate (`ridl-sem` depends on it, to check patterns for
/// TYPL-220, and `validate-pattern` names it as an optional dependency of the
/// crate emitted for a consumer), so a bare `rustc` proof here has no path to
/// the real crate's rlib; this stand-in exposes just
/// enough surface for the emitted `#[cfg(feature = "validate-pattern")]`
/// block to type-check: a `Regex` with a fallible `new` and an `is_match`.
///
/// `is_match` takes `&str` and nothing more general (not `&[u8]`, not an
/// `AsRef<str>` bound), so the proof pins the emitted call's argument type
/// rather than accepting whatever the generator produces. Passing the value
/// by move instead of by reference, for instance, fails here.
///
/// It does **not** guard the backing guard in `constraint_checks`. Doing that
/// would need a compile proof over a bytes fixture with the feature on, and
/// no proof here feeds one: both proofs use a `String`-backed fixture, since
/// a bytes fixture emits no gated block to compile. Removing the backing
/// guard is caught by `bytes_backed_pattern_emits_no_pattern_check`, which
/// reads the generated text, not by anything that compiles it.
const REGEX_STAND_IN_SOURCE: &str = r#"
pub struct Regex {
    pattern: String,
}

#[derive(Debug)]
pub struct Error;

impl Regex {
    /// Refuses a pattern that still carries its `/` delimiters. The real
    /// engine accepts `"/ABC/"` — it is a valid regex whose first and last
    /// characters are literal slashes, so it simply never matches a value
    /// that has none — which is why an executed proof needs this refusal to
    /// notice that the emitter stopped stripping them.
    ///
    /// Both ends must be slashes, not either end. `strip_regex_delimiters`
    /// removes one leading and one trailing `/`, so a typl pattern written
    /// `/a\//` strips to `a\/`, which ends in a slash and is correct. A
    /// refusal keyed on either end alone would reject that.
    pub fn new(pattern: &str) -> Result<Regex, Error> {
        if pattern.len() >= 2 && pattern.starts_with('/') && pattern.ends_with('/') {
            return Err(Error);
        }
        Ok(Regex { pattern: pattern.to_string() })
    }

    /// Matches when the text equals the pattern. This is not a regex engine
    /// and does not pretend to be one: it is the smallest predicate that
    /// distinguishes a match from a non-match, which is all an executed
    /// proof of the constructor's polarity needs.
    pub fn is_match(&self, text: &str) -> bool {
        text == self.pattern
    }
}
"#;

fn regex_stub_rlib(dir: &std::path::Path) -> std::path::PathBuf {
    let source_path = dir.join("regex_stand_in.rs");
    std::fs::write(&source_path, REGEX_STAND_IN_SOURCE)
        .expect("the regex stand-in source is written");
    let rlib = dir.join("libregex.rlib");
    let status = std::process::Command::new("rustc")
        .args([
            "--edition",
            "2024",
            "--crate-type",
            "rlib",
            "--crate-name",
            "regex",
        ])
        .arg(&source_path)
        .arg("-o")
        .arg(&rlib)
        .status()
        .expect("rustc must be installed and runnable for this test to be meaningful");
    assert!(
        status.success(),
        "the regex stand-in must build as an rlib for the compile proof to link"
    );
    let head = std::fs::read(&rlib).expect("the rlib is readable");
    assert!(
        head.starts_with(b"!<arch>\n"),
        "the helper must produce an rlib archive, not metadata under an rlib name"
    );
    rlib
}

#[test]
fn the_compile_proof_harness_links_ridl_rt() {
    // The harness the compile proofs use. Source naming the runtime by its
    // absolute path must compile against the rlib this helper builds, and
    // must fail without it. Without the second half, a helper that produced
    // an unusable rlib would only be noticed through a proof failing for a
    // reason that says nothing about the generated code.
    let dir = tempfile::tempdir().expect("a temp dir is created");
    let source_path = dir.path().join("names_the_runtime.rs");
    std::fs::write(
        &source_path,
        // The shape the generated constructors use: the absolute path, no
        // `use` line, so no name enters the module's namespace.
        r#"
pub struct Speed(pub u16);

impl Speed {
    pub fn new(value: u16) -> Result<Self, ::ridl_rt::payload::Violation> {
        if value > 300 {
            return Err(::ridl_rt::payload::Violation {
                type_name: ::core::option::Option::Some("Speed"),
                rule: ::ridl_rt::payload::Rule::Range,
            });
        }
        Ok(Self(value))
    }
}
"#,
    )
    .expect("the source is written");
    let rlib = ridl_rt_rlib(dir.path());

    let with_extern = std::process::Command::new("rustc")
        .args([
            "--edition",
            "2024",
            "--crate-type",
            "lib",
            "--emit",
            "metadata",
        ])
        .arg("-o")
        .arg(dir.path().join("with_extern.rmeta"))
        .arg("--extern")
        .arg(format!("ridl_rt={}", rlib.display()))
        .arg(&source_path)
        .status()
        .expect("rustc must be installed and runnable for this test to be meaningful");
    assert!(
        with_extern.success(),
        "source naming ::ridl_rt::payload::Violation must compile against the helper's rlib"
    );
    // Where it was asked to put it. Without this, a run with no `-o` would
    // also exit zero, writing its output into the package directory instead.
    assert!(
        dir.path().join("with_extern.rmeta").exists(),
        "the proof's output must land in its own temp directory"
    );

    // Captured, so the expected failure does not print an error into an
    // otherwise passing test run.
    let without_extern = std::process::Command::new("rustc")
        .args([
            "--edition",
            "2024",
            "--crate-type",
            "lib",
            "--emit",
            "metadata",
        ])
        .arg("-o")
        .arg(dir.path().join("without_extern.rmeta"))
        .arg(&source_path)
        .output()
        .expect("rustc must be installed and runnable for this test to be meaningful");
    assert!(
        !without_extern.status.success(),
        "without --extern the same source must fail, or the proof proves nothing"
    );
    // And it must fail because `ridl_rt` is not linked, rather than because
    // the source above has a mistake in it, which would pass this test while
    // proving nothing about the rlib. The check is on the error code, not on
    // the crate name: `rustc` echoes the offending source line into its
    // diagnostic, so `ridl_rt` appears in stderr for any error whose span
    // falls on that line.
    let stderr = String::from_utf8_lossy(&without_extern.stderr);
    assert!(
        stderr.contains("E0433"),
        "the failure must be the unresolved crate, got:\n{stderr}"
    );
}

#[test]
fn the_harness_rlib_belongs_to_its_caller() {
    // Two callers must get two files, each under the directory it passed.
    // `cargo test` runs the compile proofs in parallel threads, so a helper
    // writing to one shared path would have two `rustc` processes writing one
    // file while a third read it.
    let first = tempfile::tempdir().expect("a temp dir is created");
    let second = tempfile::tempdir().expect("a temp dir is created");
    let first_rlib = ridl_rt_rlib(first.path());
    let second_rlib = ridl_rt_rlib(second.path());

    assert_ne!(first_rlib, second_rlib);
    assert!(first_rlib.starts_with(first.path()));
    assert!(second_rlib.starts_with(second.path()));
    assert!(first_rlib.exists() && second_rlib.exists());
}

/// The generated Rust for the full Appendix B package compiles with `rustc`.
/// A minimal prelude stands in for the `ridl.std` types the package imports,
/// declared in the module path the cross-package references map to. The temp
/// directory is removed on drop, closing the #102 temp-file leak.
#[test]
fn appendix_b_compiles_with_rustc() {
    let Generated { rust_source, .. } =
        generate_codec(&appendix_b()).expect("Appendix B generates");

    // The stand-in types carry the three derives every generated type carries
    // (design decision 7), because that is what the real `ridl.std` package
    // generates. Without them the proof fails on the stand-in rather than on
    // the code under test: a struct with a cross-package field still derives
    // `Debug`, `Clone` and `PartialEq`, and those three reach the field's type.
    // The conditional derives are deliberately absent here — a cross-package
    // reference disables them on this side, so the proof would not notice if
    // the stand-in had them.
    const PRELUDE: &str = "\
pub mod ridl {
    pub mod std {
        #[derive(Debug, Clone, PartialEq)]
        pub struct Name(pub String);
        #[derive(Debug, Clone, PartialEq)]
        pub struct Message(pub String);
        #[derive(Debug, Clone, PartialEq)]
        pub struct Label(pub String);
        #[derive(Debug, Clone, PartialEq)]
        pub struct Timestamp(pub i64);
        impl Default for Timestamp {
            fn default() -> Self {
                Timestamp(0)
            }
        }
    }
}
";
    let source = format!("{PRELUDE}\n{rust_source}");

    let dir = tempfile::tempdir().expect("a temp dir is created");
    let source_path = dir.path().join("appendix_b.rs");
    let meta_path = dir.path().join("appendix_b.rmeta");
    std::fs::write(&source_path, &source).expect("the generated source is written");
    let rlib = ridl_rt_rlib(dir.path());

    // `non_snake_case` is denied so that a field name reaching generated Rust
    // verbatim fails this run rather than warning in it — the assertion below
    // is on the exit status, which a warning does not change. It is inert on
    // Appendix B, whose every field name is a single word; the proof that
    // guards issue #243 is `appendix_a_compiles_with_rustc`. The deny here is
    // what makes this proof stay a proof if a multi-word field name is ever
    // added to the fixture. An enum variant is the `pascal_case` of its typl
    // name (driftsys/ridl#506), and `non_camel_case_types` is denied too.
    // Appendix B holds multi-word enum values, so this deny is the proof that
    // guards #506 on this fixture.
    let status = std::process::Command::new("rustc")
        .args([
            "--edition",
            "2024",
            "--crate-type",
            "lib",
            "--emit",
            "metadata",
            "-D",
            "non_snake_case",
            "-D",
            "non_camel_case_types",
        ])
        .arg("-o")
        .arg(&meta_path)
        .arg("--extern")
        .arg(format!("ridl_rt={}", rlib.display()))
        .arg(&source_path)
        .status()
        .expect("rustc must be installed and runnable for this test to be meaningful");

    assert!(
        status.success(),
        "generated Rust for Appendix B must compile under `-D non_snake_case`, \
         source:\n{source}"
    );
}

/// The generated conversions are compiled **and run**.
///
/// Every other proof in this file stops at `--emit metadata`, which
/// type-checks the emitted source and never evaluates it. That leaves the
/// semantics of the validating seam resting on the snapshots alone, and the
/// task's own workflow blesses a snapshot with `--accept`, so a wrong
/// emission introduced alongside a right one is written into the `.snap` in
/// the same command and never fails again. Inverting the enum set's mask test
/// to `value & DECLARED_MASK != 0` type-checks, so only an executed
/// assertion catches it.
#[test]
fn the_generated_conversions_run() {
    let source = format!(
        "{}\n{}",
        rust_for(vec![gear_position_decl(), features_decl()]),
        r#"
fn main() {
    // The declared discriminants are 0, 1, 7, 9 — not contiguous, so a
    // conversion keyed on the variant's position would map 7 to nothing.
    match GearPosition::try_from(7) {
        Ok(GearPosition::Reverse) => {}
        _ => panic!("7 is REVERSE"),
    }
    // 2 is a gap in the declared discriminants, so it is out of contract.
    match GearPosition::try_from(2) {
        Err(v) => assert_eq!(v.rule, ::ridl_rt::payload::Rule::Variant),
        Ok(_) => panic!("2 names no declared variant"),
    }
    assert_eq!(i64::from(GearPosition::Neutral), 9);

    // Bits 0 to 3 are declared, so the mask is 0b1111 and all four together
    // are accepted.
    match Features::try_from(15) {
        Ok(f) => assert_eq!(i64::from(f), 15),
        Err(_) => panic!("15 carries only declared bits"),
    }
    // Bits 0 and 2, both declared.
    match Features::try_from(5) {
        Ok(f) => assert_eq!(i64::from(f), 5),
        Err(_) => panic!("5 carries only declared bits"),
    }
    // Bit 4 is not declared. This is the assertion that fails if the mask
    // test is inverted.
    match Features::try_from(16) {
        Err(v) => assert_eq!(v.rule, ::ridl_rt::payload::Rule::Variant),
        Ok(_) => panic!("16 carries an undeclared bit"),
    }
    // A declared bit on its own is accepted, so the test above is not passing
    // because everything is refused.
    match Features::try_from(8) {
        Ok(f) => assert_eq!(i64::from(f), 8),
        Err(_) => panic!("8 is the declared bit 3"),
    }
    assert_eq!(i64::from(Features::LOW_FUEL), 1);
}
"#
    );

    let dir = tempfile::tempdir().expect("a temp dir is created");
    let source_path = dir.path().join("conversions.rs");
    let bin_path = dir.path().join("conversions");
    std::fs::write(&source_path, &source).expect("the generated source is written");
    let rlib = ridl_rt_rlib(dir.path());

    let status = std::process::Command::new("rustc")
        .args(["--edition", "2024", "--crate-type", "bin"])
        .arg("-o")
        .arg(&bin_path)
        .arg("--extern")
        .arg(format!("ridl_rt={}", rlib.display()))
        .arg(&source_path)
        .status()
        .expect("rustc must be installed and runnable for this test to be meaningful");
    assert!(
        status.success(),
        "the generated conversions must compile, source:\n{source}"
    );

    let run = std::process::Command::new(&bin_path)
        .output()
        .expect("the compiled program runs");
    assert!(
        run.status.success(),
        "the generated conversions must behave as declared, stderr:\n{}",
        String::from_utf8_lossy(&run.stderr)
    );
}

/// A package whose collection fields are Default-constructible, so the array
/// and map default forms (`core::array::from_fn`, range-map collect) are
/// emitted and compiled.
#[test]
fn constructible_collections_compile() {
    let bag = v2::StructDef {
        members: vec![
            field_member(array_field("fixed", "Speed", 3, 3)),
            field_member(v2::Field {
                ordinal: 2,
                ..array_field("bounded", "Speed", 2, 5)
            }),
            field_member(v2::Field {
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
                        min: 1,
                        max: 4,
                    }))),
                }),
                ..named_field("pairs", 3, "", false, init_value(true, None))
            }),
        ],
        fixed_layout: false,
    };
    let decls = vec![
        speed_decl(),
        counter_decl(),
        public_decl("Bag", v2::decl::Kind::StructDef(bag)),
    ];
    let Generated { rust_source, .. } = generate(&package("veh.common", decls)).expect("generates");

    assert!(
        rust_source.contains("impl ::core::default::Default for Bag"),
        "Bag with derivable collection fields must get a Default, got:\n{rust_source}"
    );

    let dir = tempfile::tempdir().expect("a temp dir is created");
    let source_path = dir.path().join("bag.rs");
    let meta_path = dir.path().join("bag.rmeta");
    std::fs::write(&source_path, &rust_source).expect("the generated source is written");
    let rlib = ridl_rt_rlib(dir.path());
    // `-D non_snake_case` is inert on this fixture, whose every field name is
    // a single word. It is denied for the same reason as in
    // `appendix_b_compiles_with_rustc`: to keep this proof a proof if a
    // multi-word field name is ever added. Issue #243 is guarded by
    // `appendix_a_compiles_with_rustc`. `-D non_camel_case_types` is inert
    // here too: this fixture declares no enum.
    let status = std::process::Command::new("rustc")
        .args([
            "--edition",
            "2024",
            "--crate-type",
            "lib",
            "--emit",
            "metadata",
            "-D",
            "non_snake_case",
            "-D",
            "non_camel_case_types",
        ])
        .arg("-o")
        .arg(&meta_path)
        .arg("--extern")
        .arg(format!("ridl_rt={}", rlib.display()))
        .arg(&source_path)
        .status()
        .expect("rustc runs");
    assert!(
        status.success(),
        "the collection default forms must compile under `-D non_snake_case`, \
         source:\n{rust_source}"
    );
}

#[test]
fn keyword_field_name_is_raw_escaped() {
    // `override` is a reserved Rust keyword; it must be emitted as a raw
    // identifier rather than panicking the emitter.
    let struct_def = v2::StructDef {
        members: vec![field_member(named_field(
            "override",
            1,
            "Speed",
            false,
            init_value(true, None),
        ))],
        fixed_layout: false,
    };
    let source = rust_for(vec![
        speed_decl(),
        public_decl("Config", v2::decl::Kind::StructDef(struct_def)),
    ]);
    assert!(
        source.contains("r#override"),
        "a keyword field name must be raw-escaped, got:\n{source}"
    );
}

// ---------------------------------------------------------------------------
// Regression fixtures from the whole-epic review of the typl toolchain.
// ---------------------------------------------------------------------------

/// C1b: a non-optional self-reference `struct S { next: S }` is a cycle. The
/// checker rejects it (TYPL-206), but the backend must not trust that gate:
/// the Default recursion must terminate rather than overflow the stack.
#[test]
fn recursive_struct_default_terminates() {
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
    .expect("a cyclic struct's Default derivation must terminate, not overflow");
    assert!(
        !generated
            .rust_source
            .contains("impl ::core::default::Default for S"),
        "a cyclic struct must get no Default, got:\n{}",
        generated.rust_source
    );
}

/// I1: `type Plate : string [8..9 matches P] = "AA-000-AA"` — the declared init
/// makes the type derivable and IS its default, so the backend emits the
/// declared value, never an empty string.
#[test]
fn declared_string_init_becomes_the_default() {
    let plate = v2::decl::Kind::TypeDef(v2::TypeDef {
        backing: Some(v2::Backing {
            kind: Some(v2::backing::Kind::Primitive(
                v2::PrimitiveType::String as i32,
            )),
        }),
        constraint: Some(v2::Constraint {
            len_min: Some(8),
            len_max: Some(9),
            ..constraint(None, None, None)
        }),
        declared_init: Some("AA-000-AA".to_string()),
        init: Some(init_value(true, Some("AA-000-AA"))),
        width: None,
    });
    let source = rust_for(vec![public_decl("Plate", plate)]);
    assert!(
        source.contains("impl ::core::default::Default for Plate"),
        "a declared-init string type gets a Default, got:\n{source}"
    );
    assert!(
        source.contains("::std::string::String::from(\"AA-000-AA\")"),
        "the Default must be the declared init, not an empty string, got:\n{source}"
    );
    assert!(
        !source.contains("String::new()"),
        "the empty-string form is only for the derived case, got:\n{source}"
    );
}

/// I2: a cross-package field with a declared init cannot be faithfully wrapped
/// without the remote backing; emitting the referenced type's own default would
/// be a wrong value, so the whole struct gets no Default.
#[test]
fn cross_package_declared_init_omits_the_default() {
    let field = v2::Field {
        declared_init: Some("1".to_string()),
        ..named_field(
            "gearIndex",
            1,
            "veh.other.GearIndex",
            false,
            init_value(true, Some("1")),
        )
    };
    let struct_def = v2::StructDef {
        members: vec![field_member(field)],
        fixed_layout: false,
    };
    let source = rust_for(vec![public_decl(
        "Selection",
        v2::decl::Kind::StructDef(struct_def),
    )]);
    assert!(
        !source.contains("impl ::core::default::Default for Selection"),
        "a struct with a cross-package declared-init field must get no Default, got:\n{source}"
    );
}

/// A `Selection` struct holding one `GearIndex` field whose declared init is
/// the value 1. The `range` argument carries the named type's constraint,
/// which decides whether the wrapping constructor is `new_unchecked` or
/// `new`.
fn selection_with_gear_index(range: Option<v2::Constraint>) -> String {
    let mut gear_kind = primitive_type(
        v2::PrimitiveType::Integer,
        init_value(true, Some("0")),
        Some(v2::type_def::Width::IntWidth(v2::IntWidth::U8 as i32)),
    );
    if let v2::decl::Kind::TypeDef(td) = &mut gear_kind {
        td.constraint = range;
    }
    let gear_index = public_decl("GearIndex", gear_kind);
    let field = v2::Field {
        declared_init: Some("1".to_string()),
        ..named_field(
            "gearIndex",
            1,
            "GearIndex",
            false,
            init_value(true, Some("1")),
        )
    };
    let struct_def = v2::StructDef {
        members: vec![field_member(field)],
        fixed_layout: false,
    };
    rust_for(vec![
        gear_index,
        public_decl("Selection", v2::decl::Kind::StructDef(struct_def)),
    ])
}

/// I2: the same-package equivalent CAN be wrapped: the backend knows
/// `GearIndex`'s integer backing, so the declared init 1 wraps to
/// `GearIndex::new_unchecked(1)`.
#[test]
fn same_package_declared_init_gets_the_correct_default() {
    let source = selection_with_gear_index(Some(constraint(Some("0"), Some("8"), None)));
    assert!(
        source.contains("impl ::core::default::Default for Selection"),
        "the same-package equivalent gets a Default, got:\n{source}"
    );
    assert!(
        source.contains("GearIndex::new_unchecked(1)"),
        "the declared init 1 must wrap to GearIndex::new_unchecked(1), got:\n{source}"
    );
}

/// The same wrapping on a vacuous named type. It has no `new_unchecked`
/// (`emit_vacuous_type_def`), so the declared init wraps through its `const
/// fn new` instead — the same substitution `emit_const` makes.
#[test]
fn same_package_declared_init_of_a_vacuous_type_wraps_through_new() {
    let source = selection_with_gear_index(None);
    assert!(
        source.contains("GearIndex::new(1)") && !source.contains("GearIndex::new_unchecked(1)"),
        "the declared init 1 must wrap to GearIndex::new(1), got:\n{source}"
    );
}

/// M1: the IR stores a regex constant's source with its `/…/` delimiters; the
/// emitted `&str` must hold the pattern only.
#[test]
fn regex_const_strips_its_delimiters() {
    let source = rust_for(vec![public_decl(
        "PLATE_PATTERN",
        v2::decl::Kind::ConstDef(v2::ConstDef {
            type_ref: None,
            value: String::new(),
            regex: Some("/^[A-Z]{2}-[0-9]{3}$/".to_string()),
        }),
    )]);
    assert!(
        source.contains("PLATE_PATTERN: &::core::primitive::str = \"^[A-Z]{2}-[0-9]{3}$\""),
        "the regex const must emit its pattern without delimiters, got:\n{source}"
    );
    assert!(
        !source.contains("/^[A-Z]"),
        "the surrounding slash delimiters must be stripped, got:\n{source}"
    );
}

// ---------------------------------------------------------------------------
// Identifier totality.
// ---------------------------------------------------------------------------

/// `ident` is total. A valid typl name can never be empty (typl §2.3), so an
/// empty string only reaches here from malformed IR — but the backend is fed
/// by `ridlc::compile`, whose documented contract is that it never panics, and
/// by the language server, which sees IR lowered from in-progress source. An
/// empty name therefore lowers to `_` instead of reaching `Ident::new_raw`,
/// which panics on the empty string.
#[test]
fn ident_is_total_on_the_empty_name() {
    assert_eq!(super::ident("").to_string(), "_");
}

/// A typl name of `_` keeps its own mangling, so the empty-name placeholder
/// can never be confused with a real declaration.
#[test]
fn ident_maps_the_underscore_name_away_from_the_placeholder() {
    assert_eq!(super::ident("_").to_string(), "__");
}

/// The limit of the `_` placeholder, pinned rather than assumed. syn accepts
/// `_` in *field* position, so the `syn::parse2` gate does not catch an
/// empty-named field. A derived `Default` usually catches it instead, because
/// the struct expression it builds has no valid `Member` — but
/// `defaults::struct_default` returns `None` for a non-constructible field (a
/// reference to a package the build does not hold, carrying a declared init),
/// and then nothing is left to catch it and `generate` returns `Ok`.
///
/// This is unreachable from source today: `Parser::block_body` announces a
/// member only on `SyntaxKind::Ident`, so a nameless `FieldDef` is never
/// built. The test exists so that a change making one reachable shows up here
/// rather than as silently emitted Rust.
#[test]
fn generate_emits_an_empty_field_name_without_a_derivable_default() {
    let field = v2::Field {
        name: String::new(),
        ordinal: 1,
        r#type: Some(v2::FieldType {
            optional: false,
            kind: Some(v2::field_type::Kind::Named("other.pkg.Thing".to_string())),
        }),
        // A declared init on a reference to a package that the build does not
        // hold makes the field non-constructible, so no `Default` is derived.
        declared_init: Some("1".to_string()),
        init: Some(init_value(false, None)),
        doc: String::new(),
        labels: Vec::new(),
        deprecated: None,
        links: Vec::new(),
        see: Vec::new(),
        since: Vec::new(),
    };
    let decls = vec![public_decl(
        "S",
        v2::decl::Kind::StructDef(v2::StructDef {
            members: vec![field_member(field)],
            fixed_layout: false,
        }),
    )];
    let generated = generate(&package("app", decls)).expect("the parse gate does not catch `_`");
    assert!(
        generated.rust_source.contains("pub _:"),
        "expected an emitted `_` field, got:\n{}",
        generated.rust_source,
    );
    assert!(
        !generated
            .rust_source
            .contains("impl ::core::default::Default for S"),
        "the struct must not derive Default, got:\n{}",
        generated.rust_source,
    );
}

/// An empty-named *declaration* is reported, not emitted. `_` is illegal in a
/// Rust declaration-name position, so the `syn::parse2` gate in `generate`
/// turns it into a `GenerateError` — the codegen totality contract
/// (ADR-0004 §5) holds without the malformed name becoming plausible-looking
/// output.
#[test]
fn generate_reports_an_empty_named_decl_instead_of_panicking() {
    let decls = vec![public_decl(
        "",
        primitive_type(
            v2::PrimitiveType::Boolean,
            init_value(true, Some("false")),
            None,
        ),
    )];
    let error = generate(&package("app", decls)).expect_err("an empty name cannot generate");
    assert!(
        error.message.contains("does not parse"),
        "expected the parse gate to reject `_`, got: {}",
        error.message,
    );
}

// ---------------------------------------------------------------------------
// Interactions and services — fixture builders.
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// Per-kind interaction snapshots.
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// Appendix A — the ridl reference corpus package `veh.cluster`.
// ---------------------------------------------------------------------------

/// The ridl reference Appendix A package `veh.cluster`, as **`ridl-sem`
/// actually lowers it**.
///
/// The IR is not rebuilt here. It is deserialized from the golden that
/// `ridl-sem` writes for its own `appendix_a_ir` test, so this backend and the
/// lowering that feeds it cannot drift: there is one artifact, and a change in
/// lowering reaches this test the moment that golden is regenerated. A
/// hand-built copy could not do that — it would keep compiling happily while
/// describing an IR the compiler no longer produces, which for the compile
/// proof of the interaction layer would make the proof about the fixture rather
/// than about the pipeline.
///
/// Cross-package references to `veh.common` and `ridl.std` stay fully
/// qualified, as the resolver leaves them (typl §3.2).
///
/// One residual is worth recording. The coupling holds as long as the golden is
/// a live artifact: if the `ridl-sem` test that writes it were deleted and the
/// `.snap` file left behind, this loader would keep reading an orphan and keep
/// passing. `cargo insta test --unreferenced` detects exactly that, and it is
/// not in the local gate — adding it is a repo-wide call for the epic
/// close-out, not this backend's to make. Deleting the file outright is caught
/// here immediately, so the gap is narrow: an orphaned snapshot, not a missing
/// one.
fn appendix_a() -> v2::Package {
    // `CARGO_MANIFEST_DIR` is `<workspace>/crates/ridl-backend-rust`.
    let golden = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../ridl-sem/src/snapshots/ridl_sem__check__tests__appendix_a_ir.snap"
    );
    let text = std::fs::read_to_string(golden).unwrap_or_else(|err| {
        panic!(
            "the ridl-sem Appendix A golden must be readable at {golden}: {err}\n\
             this test consumes that crate's lowering rather than a copy of it"
        )
    });

    // An insta snapshot is a YAML header, a `---` line, then the payload.
    let body = text
        .split_once("\n---\n")
        .map(|(_, body)| body)
        .unwrap_or(&text);
    let package = v2::from_json(body)
        .expect("the ridl-sem Appendix A golden deserializes as an IR v2 package");

    // The golden is the whole point, so its shape is asserted rather than
    // assumed: a silently empty or renamed package would turn the compile proof
    // below into a proof about nothing.
    assert_eq!(package.name, "veh.cluster");
    assert_eq!(
        package.interfaces.len(),
        1,
        "Appendix A declares exactly one interface"
    );
    assert!(
        package.services.is_empty(),
        "Appendix A declares no service — services are covered by their own tests"
    );
    package
}

/// The generated Rust for the full Appendix A package compiles with `rustc` —
/// the compile proof of the interaction layer for the Rust half. A minimal
/// prelude stands in for the `veh.common` and `ridl.std` types the package
/// imports, declared in the module path the cross-package references map to.
#[test]
fn appendix_a_compiles_with_rustc() {
    let Generated { rust_source, .. } =
        generate_codec(&appendix_a()).expect("Appendix A generates");

    // Every stand-in carries the three derives a generated type always
    // carries (design decision 7), because the real packages generate them
    // and the importing package's own derives reach these types through its
    // fields. The conditional ones are left off: a cross-package reference
    // disables them on the importing side, so the proof cannot observe them.
    const PRELUDE: &str = "\
pub mod ridl {
    pub mod std {
        #[derive(Debug, Clone, PartialEq)]
        pub struct Message(pub String);
        #[derive(Debug, Clone, PartialEq)]
        pub struct Label(pub String);
        #[derive(Debug, Clone, PartialEq)]
        pub struct Version(pub String);
        #[derive(Debug, Clone, PartialEq)]
        pub struct Duration(pub i64);
        #[derive(Debug, Clone, PartialEq, Default)]
        pub struct Timestamp(pub i64);
    }
}
pub mod veh {
    pub mod common {
        #[derive(Debug, Clone, PartialEq)]
        pub struct Speed(pub f64);
        #[derive(Debug, Clone, PartialEq)]
        pub struct Temperature(pub f64);
        #[derive(Debug, Clone, PartialEq)]
        pub struct WarningFlags(pub i64);
        #[derive(Debug, Clone, PartialEq)]
        pub enum GearPosition {
            PARK = 0,
            DRIVE = 1,
        }
    }
}
";
    let source = format!("{PRELUDE}\n{rust_source}");

    let dir = tempfile::tempdir().expect("a temp dir is created");
    let source_path = dir.path().join("appendix_a.rs");
    let meta_path = dir.path().join("appendix_a.rmeta");
    std::fs::write(&source_path, &source).expect("the generated source is written");
    let rlib = ridl_rt_rlib(dir.path());

    // `non_snake_case` is denied by name, and this is the proof that guards
    // issue #243: the Appendix A IR carries the field names `sensorId` and
    // `isOpen`, so a field name reaching generated Rust verbatim fails this
    // run. The assertion is otherwise on the exit status, which a warning
    // does not change. `non_camel_case_types` is denied too, for
    // driftsys/ridl#506. Appendix A's `DiagError` holds multi-word values
    // (`FILTER_INVALID`, `STORAGE_BUSY`, `ACCESS_DENIED`), so the deny fails
    // the proof if a generated variant keeps a typl SCREAMING_SNAKE spelling
    // with an underscore, as `FILTER_INVALID` does. It does not by itself
    // check the full `pascal_case` spelling, which the backend's unit tests
    // pin.
    let status = std::process::Command::new("rustc")
        .args([
            "--edition",
            "2024",
            "--crate-type",
            "lib",
            "--emit",
            "metadata",
            "-D",
            "non_snake_case",
            "-D",
            "non_camel_case_types",
        ])
        .arg("-o")
        .arg(&meta_path)
        .arg("--extern")
        .arg(format!("ridl_rt={}", rlib.display()))
        .arg(&source_path)
        .status()
        .expect("rustc must be installed and runnable for this test to be meaningful");

    assert!(
        status.success(),
        "generated Rust for Appendix A must compile under `-D non_snake_case`, \
         source:\n{source}"
    );
}

// ---------------------------------------------------------------------------
// Transport identity inside an inline service shape.
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// Contract data.
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// Streams, services, and vocabulary collisions.
// ---------------------------------------------------------------------------

/// A package with no interactions is unaffected by the collision check: the
/// vocabulary is not emitted, so the name is free.
#[test]
fn a_typl_only_package_may_declare_a_vocabulary_name() {
    let source = rust_for(vec![public_decl(
        "Provenance",
        primitive_type(
            v2::PrimitiveType::Integer,
            init_value(true, Some("0")),
            derived_int_width(),
        ),
    )]);
    assert!(source.contains("struct Provenance"), "got:\n{source}");
    assert!(
        !source.contains("enum Provenance"),
        "the vocabulary is not emitted for a typl-only package, got:\n{source}"
    );
}

// ---------------------------------------------------------------------------
// The generated-name classes a package must not collide with.
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// What the check must NOT reject: Rust's namespaces genuinely separate these.
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// Nested tuple names.
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// Generated names colliding with each other.
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// `internal` visibility on the interaction layer (ADR-0008 decision 7).
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// The package-segment spelling shared with `ridlc`'s module tree.
// ---------------------------------------------------------------------------

/// `module_segment` exists so that the module tree `ridlc` writes for
/// `--emit rust` and the paths `type_path` emits cannot drift apart: a tree
/// that spells a segment differently from the reference emits a module the
/// reference cannot name. Nothing pinned that agreement at the definition
/// site, so a change to either side that kept both internally consistent went
/// unnoticed here.
///
/// The segments are the ones that force a spelling. `is_valid_name_segment`
/// accepts any lowercase ASCII segment, so `veh.mod`, `veh.type`, `veh.fn`,
/// `veh.crate`, `veh.self` and `veh.super` are all legal typl package names.
/// `mod`, `type` and `fn` become raw identifiers; `crate`, `self` and `super`
/// cannot be raw identifiers at all and take a trailing underscore instead.
#[test]
fn module_segment_spells_a_segment_the_way_type_path_does() {
    for segment in ["mod", "type", "fn", "crate", "self", "super", "speed"] {
        let rendered = super::type_path(&format!("{segment}.T")).to_string();
        let expected = format!("crate :: {} :: T", super::module_segment(segment));
        assert_eq!(
            rendered, expected,
            "a cross-package reference into `{segment}` and the module tree's spelling of \
             `{segment}` must agree, or the crate root emits a module the reference cannot name"
        );
    }
}

/// A reference to a type that a child package's module hides is written
/// through `__ridl_package` (driftsys/ridl#416, X-18), and only such a
/// reference. `ridlc`'s crate tree declares a module `veh::common` for a
/// package `veh.common` and also for a package under it, `veh.common.x`,
/// with no `veh.common` itself; a package `veh.commonx` declares
/// `veh::commonx`, which hides nothing. The list is the one the innermost
/// live `Ctx` installed, and it is restored when that context is dropped.
#[test]
fn type_path_writes_a_reference_a_child_package_hides_through_ridl_package() {
    use ridl_ir::codegen::v1;
    fn model(package: &str, others: &[&str]) -> v1::Model {
        v1::Model {
            scope: Some(v1::Scope {
                package: package.to_owned(),
                others: others.iter().map(|other| (*other).to_owned()).collect(),
            }),
            ..Default::default()
        }
    }
    let through = "crate :: veh :: __ridl_package :: common";
    let direct = "crate :: veh :: common";
    let render = || super::type_path("veh.common").to_string();

    assert_eq!(render(), direct, "no context, no package list");

    let child = model("veh.common", &["veh"]);
    let ctx = Ctx::over(&child);
    assert_eq!(
        render(),
        through,
        "the scope's own package is a child package"
    );
    {
        let grandchild = model("other", &["veh", "veh.common.x"]);
        let _inner = Ctx::over(&grandchild);
        assert_eq!(
            render(),
            through,
            "a package under `veh.common` declares `veh::common`"
        );
        let sibling = model("other", &["veh", "veh.commonx"]);
        let _innermost = Ctx::over(&sibling);
        assert_eq!(
            render(),
            direct,
            "`veh.commonx` declares `veh::commonx`, not `veh::common`"
        );
    }
    assert_eq!(
        render(),
        through,
        "the inner contexts restore the outer list"
    );
    drop(ctx);
    assert_eq!(
        render(),
        direct,
        "the outer context restores the empty list"
    );
    assert_eq!(
        super::type_path("common").to_string(),
        "common",
        "a same-package reference stays bare"
    );

    // The comparison is between Rust spellings: a type `loop` is `r#loop`
    // and a type `self` is `self_`, and the child package segments `loop`
    // and `self` are spelled the same way by `module_segment`, so each type
    // is hidden and goes through `__ridl_package`.
    let keywords = model("veh.loop", &["veh", "veh.self"]);
    let _keywords = Ctx::over(&keywords);
    assert_eq!(
        super::type_path("veh.loop").to_string(),
        "crate :: veh :: __ridl_package :: r#loop",
        "a type `loop` beside a package `veh.loop` is hidden"
    );
    assert_eq!(
        super::type_path("veh.self").to_string(),
        "crate :: veh :: __ridl_package :: self_",
        "a type `self` beside a package `veh.self` is hidden"
    );
}

/// The escape of the four keywords that cannot be raw identifiers is
/// injective (`docs/technotes/rust-backend-name-collisions.md`, decision 7,
/// driftsys/ridl#583): a name that is one of them followed by zero or more
/// underscores gets one more, so `self` and `self_` are `self_` and `self__`
/// rather than `self_` twice. It holds in `ident`, which every emitted name
/// passes through, and so in `module_segment`, which is `ident`.
/// `is_valid_name_segment` restricts the manifest's `[package] name` to
/// `[a-z][a-z0-9]*`, but MANI-006 checks only that name, not a later package
/// segment; a source directory or a package declaration's own segments can
/// end in an underscore, so the crate tree meets both rows of each pair too
/// (X-1f), the same as a declaration, a field or an enum set bit.
#[test]
fn the_keyword_escape_is_injective() {
    for (name, expected) in [
        ("crate", "crate_"),
        ("crate_", "crate__"),
        ("self", "self_"),
        ("self_", "self__"),
        ("self__", "self___"),
        ("Self", "Self_"),
        ("Self_", "Self__"),
        ("super", "super_"),
        ("super_", "super__"),
        // A name that only starts with one of the four is not escaped.
        ("selfie", "selfie"),
        ("self_check", "self_check"),
    ] {
        assert_eq!(super::ident(name).to_string(), expected, "ident({name:?})");
        assert_eq!(
            super::module_segment(name),
            expected,
            "module_segment({name:?})"
        );
    }
}

// ---------------------------------------------------------------------------
// Derives (design decision 7, Task 6).
// ---------------------------------------------------------------------------

/// The trait names inside the `#[derive(...)]` attribute that belongs to the
/// item whose rendered header is `header` (for example `pub struct Bag {`).
///
/// The attribute is found by scanning backwards from the header to the nearest
/// `#[derive(`, and the text between that attribute and the header is required
/// to hold nothing but further attributes and doc comments. Without that guard
/// the helper would silently report the *previous* item's derive for an item
/// that carries none, which is exactly the failure mode a negative assertion
/// has to rule out. prettyplease may wrap a long trait list over several
/// lines, so the list is split on commas and each name trimmed rather than
/// compared as one string.
fn derives_of(source: &str, header: &str) -> Vec<String> {
    let header_at = source
        .find(header)
        .unwrap_or_else(|| panic!("`{header}` must be emitted, got:\n{source}"));
    let open = "#[derive(";
    let attr_at = source[..header_at]
        .rfind(open)
        .unwrap_or_else(|| panic!("`{header}` must carry a derive attribute, got:\n{source}"));
    let list_at = attr_at + open.len();
    let close = source[list_at..header_at]
        .find(")]")
        .unwrap_or_else(|| panic!("the derive attribute must close, got:\n{source}"));
    let list = &source[list_at..list_at + close];
    let gap = &source[list_at + close + ")]".len()..header_at];
    for line in gap.lines().map(str::trim).filter(|line| !line.is_empty()) {
        assert!(
            line.starts_with("#[") || line.starts_with("///") || line.starts_with("//"),
            "the derive attribute found for `{header}` belongs to another item; \
             the text between them is:\n{gap}"
        );
    }
    list.split(',')
        .map(|name| name.trim().to_string())
        .filter(|name| !name.is_empty())
        .collect()
}

/// Every generated type carries `Debug`, `Clone` and `PartialEq` — the three
/// that are sound on every backing (design decision 7). Asserted as the
/// positive companion of each negative assertion below.
fn assert_always_derived(derived: &[String], header: &str) {
    for name in ["Debug", "Clone", "PartialEq"] {
        assert!(
            derived.iter().any(|d| d == name),
            "`{header}` must derive {name}, got {derived:?}"
        );
    }
}

#[test]
fn float_backed_scalar_derives_partial_ord_but_not_ord() {
    let source = rust_for(vec![speed_decl()]);
    let derived = derives_of(&source, "pub struct Speed(::core::primitive::f64);");
    assert_always_derived(&derived, "Speed");
    // Ord requires Eq, and f64 is neither Eq nor Hash.
    assert_eq!(
        derived,
        ["Debug", "Clone", "Copy", "PartialEq", "PartialOrd"]
    );
}

#[test]
fn integer_backed_scalar_derives_the_full_ordering_set() {
    let source = rust_for(vec![counter_decl()]);
    let derived = derives_of(&source, "pub struct Counter(::core::primitive::i64);");
    assert_always_derived(&derived, "Counter");
    assert_eq!(
        derived,
        [
            "Debug",
            "Clone",
            "Copy",
            "PartialEq",
            "Eq",
            "Hash",
            "PartialOrd",
            "Ord"
        ]
    );
}

#[test]
fn string_backed_scalar_is_not_copy() {
    let decls = vec![public_decl(
        "Label",
        bounded_string_type(init_value(true, Some(""))),
    )];
    let source = rust_for(decls);
    let derived = derives_of(&source, "pub struct Label(::std::string::String);");
    assert_always_derived(&derived, "Label");
    // A String is Eq and Hash but not Copy, and a string backing is not
    // numeric, so it takes no ordering.
    assert_eq!(derived, ["Debug", "Clone", "PartialEq", "Eq", "Hash"]);
}

/// A struct whose transitive closure reaches a float is neither `Eq` nor
/// `Hash`, but is still `Copy` — the two conditions are independent.
#[test]
fn struct_with_a_float_field_is_not_eq() {
    let speed_field = named_field("speed", 1, "Speed", false, init_value(true, None));
    let telemetry = public_decl(
        "Telemetry",
        v2::decl::Kind::StructDef(v2::StructDef {
            members: vec![field_member(speed_field)],
            fixed_layout: false,
        }),
    );
    let source = rust_for(vec![speed_decl(), telemetry]);
    let derived = derives_of(&source, "pub struct Telemetry {");
    assert_always_derived(&derived, "Telemetry");
    assert_eq!(derived, ["Debug", "Clone", "Copy", "PartialEq"]);
}

/// A struct whose closure holds no float is `Eq` and `Hash`. This is the
/// positive companion of [`struct_with_a_float_field_is_not_eq`]: without it,
/// a rule that never emits `Eq` would pass that test.
#[test]
fn struct_over_integers_only_is_eq_and_hash() {
    let count_field = named_field("count", 1, "Counter", false, init_value(true, None));
    let tally = public_decl(
        "Tally",
        v2::decl::Kind::StructDef(v2::StructDef {
            members: vec![field_member(count_field)],
            fixed_layout: false,
        }),
    );
    let source = rust_for(vec![counter_decl(), tally]);
    let derived = derives_of(&source, "pub struct Tally {");
    assert_always_derived(&derived, "Tally");
    assert_eq!(
        derived,
        ["Debug", "Clone", "Copy", "PartialEq", "Eq", "Hash"]
    );
}

/// Ordering is a named-scalar property. A struct takes none of it, because
/// ordering a struct's fields lexicographically is not something typl states
/// (design decision 7).
#[test]
fn a_struct_takes_no_ordering() {
    let count_field = named_field("count", 1, "Counter", false, init_value(true, None));
    let tally = public_decl(
        "Tally",
        v2::decl::Kind::StructDef(v2::StructDef {
            members: vec![field_member(count_field)],
            fixed_layout: false,
        }),
    );
    let source = rust_for(vec![counter_decl(), tally]);
    let derived = derives_of(&source, "pub struct Tally {");
    // The positive companion: the numeric named scalar in the same package
    // does take both, so an emitter that never emits ordering at all cannot
    // pass this pair.
    let scalar = derives_of(&source, "pub struct Counter(::core::primitive::i64);");
    assert!(
        scalar.iter().any(|d| d == "PartialOrd") && scalar.iter().any(|d| d == "Ord"),
        "the numeric named scalar must take both, got {scalar:?}"
    );
    assert!(
        !derived.iter().any(|d| d == "PartialOrd" || d == "Ord"),
        "a struct must take no ordering, got {derived:?}"
    );
}

/// A union takes no ordering either, for the same reason: arm declaration
/// order is not a contract typl states.
#[test]
fn a_union_takes_no_ordering() {
    let arm_struct = |name: &str, field: &str| {
        public_decl(
            name,
            v2::decl::Kind::StructDef(v2::StructDef {
                members: vec![field_member(named_field(
                    field,
                    1,
                    "Counter",
                    false,
                    init_value(true, None),
                ))],
                fixed_layout: false,
            }),
        )
    };
    let union = public_decl(
        "Outcome",
        v2::decl::Kind::UnionDef(v2::UnionDef {
            arms: vec![
                v2::UnionArm {
                    name: "ok".to_string(),
                    ordinal: 1,
                    type_ref: "Reading".to_string(),
                    doc: String::new(),
                    links: Vec::new(),
                    see: Vec::new(),
                    since: Vec::new(),
                },
                v2::UnionArm {
                    name: "err".to_string(),
                    ordinal: 2,
                    type_ref: "Fault".to_string(),
                    doc: String::new(),
                    links: Vec::new(),
                    see: Vec::new(),
                    since: Vec::new(),
                },
            ],
            is_result: true,
            reserved: Vec::new(),
        }),
    );
    let source = rust_for(vec![
        counter_decl(),
        arm_struct("Reading", "value"),
        arm_struct("Fault", "code"),
        union,
    ]);
    let derived = derives_of(&source, "pub enum Outcome {");
    assert_always_derived(&derived, "Outcome");
    assert_eq!(
        derived,
        ["Debug", "Clone", "Copy", "PartialEq", "Eq", "Hash"]
    );
}

/// A union whose arm reaches a float loses `Eq` and `Hash` through the arm,
/// which is the recursion working through a union rather than a struct.
#[test]
fn a_union_arm_reaching_a_float_loses_eq() {
    let reading = public_decl(
        "Reading",
        v2::decl::Kind::StructDef(v2::StructDef {
            members: vec![field_member(named_field(
                "value",
                1,
                "Speed",
                false,
                init_value(true, None),
            ))],
            fixed_layout: false,
        }),
    );
    let union = public_decl(
        "Outcome",
        v2::decl::Kind::UnionDef(v2::UnionDef {
            arms: vec![v2::UnionArm {
                name: "ok".to_string(),
                ordinal: 1,
                type_ref: "Reading".to_string(),
                doc: String::new(),
                links: Vec::new(),
                see: Vec::new(),
                since: Vec::new(),
            }],
            is_result: false,
            reserved: Vec::new(),
        }),
    );
    let source = rust_for(vec![speed_decl(), reading, union]);
    let derived = derives_of(&source, "pub enum Outcome {");
    assert_always_derived(&derived, "Outcome");
    assert_eq!(derived, ["Debug", "Clone", "Copy", "PartialEq"]);
}

/// An unresolvable cross-package reference disables every conditional derive.
/// An unsound `#[derive(Copy)]` is a hard error in the consumer's build, so
/// the backend cannot be optimistic the way `defaults.rs` is.
#[test]
fn struct_with_a_cross_package_field_drops_conditional_derives() {
    let field = named_field("speed", 1, "veh.other.Speed", false, init_value(true, None));
    let telemetry = public_decl(
        "Telemetry",
        v2::decl::Kind::StructDef(v2::StructDef {
            members: vec![field_member(field)],
            fixed_layout: false,
        }),
    );
    let source = rust_for(vec![telemetry]);
    let derived = derives_of(&source, "pub struct Telemetry {");
    assert_always_derived(&derived, "Telemetry");
    assert_eq!(derived, ["Debug", "Clone", "PartialEq"]);
}

/// A collection field keeps `Eq` but never `Copy`: the emitted Rust is a
/// `Vec`, which is not `Copy`.
#[test]
fn a_collection_field_keeps_eq_and_loses_copy() {
    let bag = public_decl(
        "Bag",
        v2::decl::Kind::StructDef(v2::StructDef {
            members: vec![field_member(array_field("counts", "Counter", 2, 8))],
            fixed_layout: false,
        }),
    );
    let source = rust_for(vec![counter_decl(), bag]);
    let derived = derives_of(&source, "pub struct Bag {");
    assert_always_derived(&derived, "Bag");
    assert_eq!(derived, ["Debug", "Clone", "PartialEq", "Eq", "Hash"]);
}

/// A reserved tombstone emits no field (typl §7.4), so it constrains nothing.
///
/// The fixture is integer-only on purpose. `struct_with_optional_and_reserved`
/// also holds a tombstone, but it holds a `String` leaf and an `f64` leaf as
/// well, so its struct already meets to no conditional derive and a tombstone
/// that contributed `Eligibility::NONE` would change nothing there. Here the
/// fields alone permit `Copy`, `Eq` and `Hash`, so the tombstone is the only
/// thing that could take them away.
#[test]
fn a_reserved_tombstone_does_not_constrain_the_derives() {
    let ledger = public_decl(
        "Ledger",
        v2::decl::Kind::StructDef(v2::StructDef {
            members: vec![
                field_member(named_field(
                    "count",
                    1,
                    "Counter",
                    false,
                    init_value(true, None),
                )),
                reserved_member(2, "legacyChecksum"),
                field_member(named_field(
                    "total",
                    3,
                    "Counter",
                    false,
                    init_value(true, None),
                )),
            ],
            fixed_layout: false,
        }),
    );
    let source = rust_for(vec![counter_decl(), ledger]);
    let derived = derives_of(&source, "pub struct Ledger {");
    assert_always_derived(&derived, "Ledger");
    assert_eq!(
        derived,
        ["Debug", "Clone", "Copy", "PartialEq", "Eq", "Hash"],
        "a reserved tombstone must not take a conditional derive away"
    );
}

/// A map field at the given key and value type, holding up to 32 entries.
fn map_field(name: &str, key: &str, value: &str) -> v2::Field {
    let named = |type_ref: &str| {
        Some(Box::new(v2::FieldType {
            optional: false,
            kind: Some(v2::field_type::Kind::Named(type_ref.to_string())),
        }))
    };
    v2::Field {
        r#type: Some(v2::FieldType {
            optional: false,
            kind: Some(v2::field_type::Kind::Map(Box::new(v2::MapType {
                key: named(key),
                value: named(value),
                min: 0,
                max: 32,
            }))),
        }),
        ..named_field(name, 1, "", false, init_value(true, None))
    }
}

/// A map emits `Vec<(K, V)>`, which is not `Copy` however `Copy` its halves
/// are. The fixture's key and value are both integer-backed, so the leaves
/// alone would permit `Copy`; the map position is what refuses it.
#[test]
fn a_map_field_loses_copy() {
    let table = public_decl(
        "Table",
        v2::decl::Kind::StructDef(v2::StructDef {
            members: vec![field_member(map_field("meta", "Counter", "Counter"))],
            fixed_layout: false,
        }),
    );
    let source = rust_for(vec![counter_decl(), table]);
    assert!(
        source.contains("::std::vec::Vec<(Counter, Counter)>"),
        "the map must emit the Vec form this test reasons about, got:\n{source}"
    );
    let derived = derives_of(&source, "pub struct Table {");
    assert_always_derived(&derived, "Table");
    assert_eq!(
        derived,
        ["Debug", "Clone", "PartialEq", "Eq", "Hash"],
        "a map field must lose Copy and keep the equality pair"
    );
}

/// A map whose value reaches a float loses `Eq` and `Hash`: `f64` has neither,
/// and `Vec<(K, V)>` has them only when both halves do. The key is
/// integer-backed, so the float reaches the struct through the value half
/// alone.
#[test]
fn a_map_whose_value_reaches_a_float_loses_eq() {
    let table = public_decl(
        "Table",
        v2::decl::Kind::StructDef(v2::StructDef {
            members: vec![field_member(map_field("meta", "Counter", "Speed"))],
            fixed_layout: false,
        }),
    );
    let source = rust_for(vec![speed_decl(), counter_decl(), table]);
    let derived = derives_of(&source, "pub struct Table {");
    assert_always_derived(&derived, "Table");
    assert_eq!(
        derived,
        ["Debug", "Clone", "PartialEq"],
        "a map whose value reaches a float must lose Eq and Hash"
    );
}

/// A map whose **key** reaches a float loses `Eq` and `Hash`, for the same
/// reason the value half does. This is the mirror of
/// [`a_map_whose_value_reaches_a_float_loses_eq`], and it is a separate test
/// because both halves of `eq: key.eq && value.eq` need pinning: with only
/// the value case covered, dropping `key.eq` passes the whole suite.
///
/// The shape is reachable from a typl source. `Checker::lower_map_key`
/// accepts a bare primitive key under TYPL-209, so a float key lowers with no
/// diagnostic, and deriving `Eq` on the resulting `Vec<(f64, Counter)>` would
/// not compile.
#[test]
fn a_map_whose_key_reaches_a_float_loses_eq() {
    let table = public_decl(
        "KeyTable",
        v2::decl::Kind::StructDef(v2::StructDef {
            members: vec![field_member(map_field("meta", "Speed", "Counter"))],
            fixed_layout: false,
        }),
    );
    let source = rust_for(vec![speed_decl(), counter_decl(), table]);
    assert!(
        source.contains("::std::vec::Vec<(Speed, Counter)>"),
        "the fixture must emit the map shape it reasons about, got:\n{source}"
    );
    let derived = derives_of(&source, "pub struct KeyTable {");
    assert_always_derived(&derived, "KeyTable");
    assert_eq!(
        derived,
        ["Debug", "Clone", "PartialEq"],
        "a map whose key reaches a float must lose Eq and Hash"
    );
}

/// A cyclic IR takes no conditional derive.
///
/// A cycle is TYPL-206 upstream, but this pass does not trust that gate: on a
/// repeat visit it returns `Eligibility::NONE` rather than recursing forever.
/// [`recursive_struct_default_terminates`] pins that the recursion terminates;
/// this pins what it terminates *with*, which a guard returning
/// `Eligibility::ALL` would also satisfy.
#[test]
fn a_cyclic_struct_takes_no_conditional_derives() {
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
    let source = rust_for(vec![public_decl("S", v2::decl::Kind::StructDef(recursive))]);
    let derived = derives_of(&source, "pub struct S {");
    assert_always_derived(&derived, "S");
    assert_eq!(
        derived,
        ["Debug", "Clone", "PartialEq"],
        "a cycle must refuse every conditional derive"
    );
}

/// A `Stream` position refuses every conditional derive.
///
/// A stream is an interaction-position type (ridl §12.3) and never reaches a
/// struct field in checked IR. The fixture is built by hand to exercise the
/// backend's totality over an IR it did not lower itself: the field emits
/// `()`, and the conservative answer is what the arm returns.
#[test]
fn a_stream_field_takes_no_conditional_derives() {
    let feed = public_decl(
        "Feed",
        v2::decl::Kind::StructDef(v2::StructDef {
            members: vec![field_member(shaped_field(
                "items",
                1,
                v2::field_type::Kind::Stream(v2::StreamType {
                    element: Some(v2::stream_type::Element::Primitive(
                        v2::PrimitiveType::String as i32,
                    )),
                }),
            ))],
            fixed_layout: false,
        }),
    );
    let source = rust_for(vec![feed]);
    let derived = derives_of(&source, "pub struct Feed {");
    assert_always_derived(&derived, "Feed");
    assert_eq!(
        derived,
        ["Debug", "Clone", "PartialEq"],
        "a stream position must refuse every conditional derive"
    );
}

/// An `Unspecified` field primitive refuses every conditional derive.
///
/// This is the field-primitive path only. An `Unspecified` *backing* never
/// reaches it: `backing_scalar` maps an unspecified primitive backing to
/// [`ScalarBacking::Bytes`], so such a type emits `Vec<u8>` and is
/// `Eq` and `Hash` without being `Copy` — which is what
/// [`string_backed_scalar_is_not_copy`] already covers for the other
/// allocating backing.
///
/// [`ScalarBacking::Bytes`]: super::ScalarBacking::Bytes
#[test]
fn an_unspecified_field_primitive_takes_no_conditional_derives() {
    let hole = public_decl(
        "Hole",
        v2::decl::Kind::StructDef(v2::StructDef {
            members: vec![field_member(shaped_field(
                "nothing",
                1,
                v2::field_type::Kind::Primitive(v2::PrimitiveType::Unspecified as i32),
            ))],
            fixed_layout: false,
        }),
    );
    let source = rust_for(vec![hole]);
    let derived = derives_of(&source, "pub struct Hole {");
    assert_always_derived(&derived, "Hole");
    assert_eq!(
        derived,
        ["Debug", "Clone", "PartialEq"],
        "an Unspecified field primitive must refuse every conditional derive"
    );
}

/// A **fixed** array refuses `Copy` too, and that is a policy rather than a
/// soundness rule: `[Counter; 4]` is `Copy` in Rust, so deriving it would
/// compile. The backend refuses it anyway, so that `Copy` never depends on the
/// array bounds being equal — a rule no reader of the generated crate could
/// predict from the declaration.
///
/// [`a_collection_field_keeps_eq_and_loses_copy`] covers the bounded form,
/// where `Vec<T>` makes the refusal a soundness rule instead.
#[test]
fn a_fixed_array_field_loses_copy_by_policy() {
    let readings = public_decl(
        "Readings",
        v2::decl::Kind::StructDef(v2::StructDef {
            members: vec![field_member(array_field("counts", "Counter", 4, 4))],
            fixed_layout: false,
        }),
    );
    let source = rust_for(vec![counter_decl(), readings]);
    assert!(
        source.contains("[Counter; 4]"),
        "the array must emit the fixed form this test reasons about, got:\n{source}"
    );
    let derived = derives_of(&source, "pub struct Readings {");
    assert_always_derived(&derived, "Readings");
    assert_eq!(
        derived,
        ["Debug", "Clone", "PartialEq", "Eq", "Hash"],
        "a fixed array must lose Copy even though [T; N] would permit it"
    );
}

/// `Default` is never derived (design decision 8): it comes from the typl init
/// value through `defaults.rs`, which may be a declared `= 0.5` that
/// `#[derive(Default)]` would silently replace with the backing's zero.
///
/// The fixture covers every declaration kind that receives a derive attribute
/// — `type`, `struct`, `enum`, `enum set` and `union` — not just the scalars.
/// `defaults.rs` emits an `impl Default` for several of them, so a rule that
/// derived `Default` on the composites while sparing the scalars would be an
/// easy thing to write and would otherwise go unnoticed here.
#[test]
fn default_is_never_derived() {
    let tally = public_decl(
        "Tally",
        v2::decl::Kind::StructDef(v2::StructDef {
            members: vec![field_member(named_field(
                "count",
                1,
                "Counter",
                false,
                init_value(true, None),
            ))],
            fixed_layout: false,
        }),
    );
    let outcome = public_decl(
        "Outcome",
        v2::decl::Kind::UnionDef(v2::UnionDef {
            arms: vec![v2::UnionArm {
                name: "ok".to_string(),
                ordinal: 1,
                type_ref: "Tally".to_string(),
                doc: String::new(),
                links: Vec::new(),
                see: Vec::new(),
                since: Vec::new(),
            }],
            is_result: false,
            reserved: Vec::new(),
        }),
    );
    let source = rust_for(vec![
        speed_decl(),
        counter_decl(),
        features_decl(),
        gear_position_decl(),
        tally,
        outcome,
    ]);
    for header in [
        "pub struct Speed(::core::primitive::f64);",
        "pub struct Counter(::core::primitive::i64);",
        "pub struct Features(::core::primitive::i64);",
        "pub enum GearPosition {",
        "pub struct Tally {",
        "pub enum Outcome {",
    ] {
        let derived = derives_of(&source, header);
        assert!(
            !derived.iter().any(|d| d == "Default"),
            "`{header}` must not derive Default, got {derived:?}"
        );
    }
    // The positive companion: the Default the backend does emit is an impl
    // built from the init value, not a derive.
    for emitted in [
        "impl ::core::default::Default for Speed",
        "impl ::core::default::Default for GearPosition",
        "impl ::core::default::Default for Tally",
    ] {
        assert!(
            source.contains(emitted),
            "the init-value Default is still emitted (`{emitted}`), got:\n{source}"
        );
    }
}

/// An induced tuple struct carries its own derive attribute. It has to: the
/// struct that holds it derives `Debug`, `Clone` and `PartialEq`
/// unconditionally, and those derives do not compile unless the tuple struct
/// has them too.
///
/// The fixture is deliberately heterogeneous, and the tuple's answer is
/// deliberately different from its holder's. The tuple is an integer and a
/// float, so it is `Copy` and not `Eq` — neither `Eligibility::ALL` nor
/// `Eligibility::NONE`, so a `tuple_derive_attr` that ignored the eligibility
/// computation and returned a fixed answer could not pass. The holder adds a
/// `String`-backed field, so it is neither `Copy` nor `Eq`, and the two
/// attributes cannot be each other's.
#[test]
fn an_induced_tuple_struct_carries_its_derives() {
    let range = v2::Field {
        r#type: Some(v2::FieldType {
            optional: false,
            kind: Some(v2::field_type::Kind::Tuple(v2::TupleType {
                fields: vec![tuple_field("min", "Counter"), tuple_field("max", "Speed")],
            })),
        }),
        ..named_field("range", 1, "", false, init_value(true, None))
    };
    let label = public_decl("Label", bounded_string_type(init_value(true, Some(""))));
    let bounds = public_decl(
        "Bounds",
        v2::decl::Kind::StructDef(v2::StructDef {
            members: vec![
                field_member(range),
                field_member(named_field(
                    "name",
                    2,
                    "Label",
                    false,
                    init_value(true, None),
                )),
            ],
            fixed_layout: false,
        }),
    );
    let source = rust_for(vec![speed_decl(), counter_decl(), label, bounds]);
    let tuple = derives_of(&source, "pub struct BoundsRange {");
    assert_always_derived(&tuple, "BoundsRange");
    assert_eq!(
        tuple,
        ["Debug", "Clone", "Copy", "PartialEq"],
        "the tuple's own closure is an integer and a float: Copy, not Eq"
    );
    let outer = derives_of(&source, "pub struct Bounds {");
    assert_always_derived(&outer, "Bounds");
    assert_eq!(
        outer,
        ["Debug", "Clone", "PartialEq"],
        "the holder reaches a String as well as a float, so it takes neither"
    );
}

/// An enum set is `Copy`, and that is what lets a struct field holding one be
/// read through a shared reference.
///
/// `i64::from` takes the enum set by value, as the removed `get` did
/// (driftsys/ridl#433, #562), so `i64::from(warnings.flags)` behind a
/// `&Warnings` moves out of the borrow and rustc reports E0507
/// unless the enum set is `Copy`. #433 declined to fix that and recorded it as
/// this task's to cover, so the proof is a `rustc` run rather than a string
/// assertion: the string says `Copy` is in the list, the compile says the list
/// is enough.
#[test]
fn an_enum_set_in_a_struct_field_is_readable_through_a_shared_reference() {
    let warnings = public_decl(
        "Warnings",
        v2::decl::Kind::StructDef(v2::StructDef {
            members: vec![field_member(named_field(
                "flags",
                1,
                "Features",
                false,
                init_value(true, None),
            ))],
            fixed_layout: false,
        }),
    );
    let generated = rust_for(vec![features_decl(), warnings]);
    let derived = derives_of(&generated, "pub struct Features(::core::primitive::i64);");
    assert_always_derived(&derived, "Features");
    assert!(
        derived.iter().any(|d| d == "Copy"),
        "an enum set must be Copy, got {derived:?}"
    );

    let source = format!(
        "{generated}\n{}",
        r#"
pub fn read_through_a_shared_reference(warnings: &Warnings) -> i64 {
    i64::from(warnings.flags)
}
"#
    );

    let dir = tempfile::tempdir().expect("a temp dir is created");
    let source_path = dir.path().join("enum_set_read.rs");
    let meta_path = dir.path().join("enum_set_read.rmeta");
    std::fs::write(&source_path, &source).expect("the generated source is written");
    let rlib = ridl_rt_rlib(dir.path());
    let status = std::process::Command::new("rustc")
        .args([
            "--edition",
            "2024",
            "--crate-type",
            "lib",
            "--emit",
            "metadata",
        ])
        .arg("-o")
        .arg(&meta_path)
        .arg("--extern")
        .arg(format!("ridl_rt={}", rlib.display()))
        .arg(&source_path)
        .status()
        .expect("rustc must be installed and runnable for this test to be meaningful");
    assert!(
        status.success(),
        "an enum set held in a struct field must be readable through a shared \
         reference, source:\n{source}"
    );
}

/// The derive attribute is placed under the declaration's doc comment, not
/// above it. A naive prepend in `emit_decl` renders it above, which is
/// backwards from how Rust is written everywhere else.
#[test]
fn the_derive_attribute_sits_under_the_doc_comment() {
    let source = rust_for(vec![speed_decl()]);
    let doc_at = source
        .find("/// Vehicle speed over ground")
        .expect("the doc comment is emitted");
    let derive_at = source.find("#[derive(").expect("the derive is emitted");
    assert!(
        doc_at < derive_at,
        "the doc comment must come first, got:\n{source}"
    );
    let repr_at = source
        .find("#[repr(transparent)]")
        .expect("the repr is emitted");
    assert!(
        derive_at < repr_at,
        "the derive must precede the repr, got:\n{source}"
    );
}

// ---------------------------------------------------------------------------
// The FlatBuffers size bound's refusal (design note D-7).
//
// `check_flatbuffers_bound` is called per type by the codec emitter. These
// tests call it directly over hand-built IR, because no typl source reaches an
// unbounded type — D-7's diagnostic is totality over the IR, not a case a user
// meets.
// ---------------------------------------------------------------------------

/// Runs the per-type refusal over every declaration of `package`, which is
/// what the codec emitter does one declaration at a time, and returns the
/// first refusal.
fn check_flatbuffers_bounds(package: &v2::Package) -> Result<(), super::GenerateError> {
    let model = ridl_ir::codegen::lower(package, &[]);
    let ctx = Ctx::new(package, &model);
    for index in 0..package.decls.len() {
        check_flatbuffers_bound(&ctx, index as u32)?;
    }
    Ok(())
}

/// A struct whose only field is a bounded named scalar sizes to a finite
/// buffer: this is the shape the corpus proves after driftsys/ridl#459, and
/// the refusal must not fire on it.
#[test]
fn flatbuffers_bound_accepts_a_bounded_struct() {
    let holder = v2::StructDef {
        members: vec![field_member(named_field(
            "speed",
            1,
            "Speed",
            false,
            init_value(true, None),
        ))],
        fixed_layout: false,
    };
    let pkg = package(
        "veh.common",
        vec![
            speed_decl(),
            public_decl("Holder", v2::decl::Kind::StructDef(holder)),
        ],
    );
    assert_eq!(
        check_flatbuffers_bounds(&pkg),
        Ok(()),
        "a struct with only bounded fields must not be refused"
    );
}

/// A bare `string` map key with no length bound has no finite FlatBuffers
/// size — [`ridl_ir::projection::flatbuffers::max_size`]'s own doc lists it
/// first among the `None` cases, and
/// `ridl_ir::projection::flatbuffers::tests::a_bare_string_map_key_has_no_bound`
/// pins the fact this test pins the refusal over. typl never hands the
/// compiler one: §4.4–§4.5 default a bare `string` or `bytes` at a map key to
/// `[0..256]` (TYPL-103, driftsys/ridl#459), so this is IR built directly,
/// the same as every other fixture in this module that documents "the
/// checker rejects this, but the backend must not trust that gate".
#[test]
fn flatbuffers_bound_refuses_a_bare_string_map_key() {
    let holder = v2::StructDef {
        members: vec![field_member(shaped_field(
            "byId",
            1,
            v2::field_type::Kind::Map(Box::new(v2::MapType {
                key: Some(Box::new(v2::FieldType {
                    optional: false,
                    kind: Some(v2::field_type::Kind::Primitive(
                        v2::PrimitiveType::String as i32,
                    )),
                })),
                value: Some(Box::new(v2::FieldType {
                    optional: false,
                    kind: Some(v2::field_type::Kind::Primitive(
                        v2::PrimitiveType::Boolean as i32,
                    )),
                })),
                min: 0,
                max: 8,
            })),
        ))],
        fixed_layout: false,
    };
    let pkg = package(
        "veh.cruise",
        vec![public_decl("Holder", v2::decl::Kind::StructDef(holder))],
    );
    let err = check_flatbuffers_bounds(&pkg).expect_err("a bare string map key has no bound");
    assert_eq!(
        err.message, "`veh.cruise.Holder.byId` has no finite FlatBuffers bound",
        "the refusal must name the package, the declaration, and the member"
    );
}

/// The unbounded member is named even when a sibling member is one this
/// backend cannot judge: the cross-package exemption is per-member, not
/// per-declaration, so it must not swallow a genuine refusal over another
/// member of the same struct.
#[test]
fn flatbuffers_bound_names_the_unbounded_member_beside_an_exempt_one() {
    let holder = v2::StructDef {
        members: vec![
            field_member(shaped_field(
                "byId",
                1,
                v2::field_type::Kind::Map(Box::new(v2::MapType {
                    key: Some(Box::new(v2::FieldType {
                        optional: false,
                        kind: Some(v2::field_type::Kind::Primitive(
                            v2::PrimitiveType::String as i32,
                        )),
                    })),
                    value: Some(Box::new(v2::FieldType {
                        optional: false,
                        kind: Some(v2::field_type::Kind::Primitive(
                            v2::PrimitiveType::Boolean as i32,
                        )),
                    })),
                    min: 0,
                    max: 8,
                })),
            )),
            field_member(named_field(
                "speed",
                2,
                "veh.other.Speed",
                false,
                init_value(true, None),
            )),
        ],
        fixed_layout: false,
    };
    let pkg = package(
        "veh.cruise",
        vec![public_decl("Holder", v2::decl::Kind::StructDef(holder))],
    );
    let err = check_flatbuffers_bounds(&pkg)
        .expect_err("the unbounded member must still be refused beside an exempt one");
    assert_eq!(
        err.message, "`veh.cruise.Holder.byId` has no finite FlatBuffers bound",
        "the cross-package field must not exempt the whole declaration"
    );
}

/// The reverse order: the exempt member comes first in declaration order,
/// which must not short-circuit the walk before the unbounded member is
/// reached.
#[test]
fn flatbuffers_bound_names_the_unbounded_member_after_an_exempt_one() {
    let holder = v2::StructDef {
        members: vec![
            field_member(named_field(
                "speed",
                1,
                "veh.other.Speed",
                false,
                init_value(true, None),
            )),
            field_member(shaped_field(
                "byId",
                2,
                v2::field_type::Kind::Map(Box::new(v2::MapType {
                    key: Some(Box::new(v2::FieldType {
                        optional: false,
                        kind: Some(v2::field_type::Kind::Primitive(
                            v2::PrimitiveType::String as i32,
                        )),
                    })),
                    value: Some(Box::new(v2::FieldType {
                        optional: false,
                        kind: Some(v2::field_type::Kind::Primitive(
                            v2::PrimitiveType::Boolean as i32,
                        )),
                    })),
                    min: 0,
                    max: 8,
                })),
            )),
        ],
        fixed_layout: false,
    };
    let pkg = package(
        "veh.cruise",
        vec![public_decl("Holder", v2::decl::Kind::StructDef(holder))],
    );
    let err = check_flatbuffers_bounds(&pkg)
        .expect_err("the unbounded member must still be refused after an exempt one");
    assert_eq!(
        err.message, "`veh.cruise.Holder.byId` has no finite FlatBuffers bound",
        "declaration order must not change the attribution"
    );
}

/// A union arm that is individually unbounded is named the same way a
/// struct field is.
#[test]
fn flatbuffers_bound_names_the_unbounded_union_arm() {
    // `Reading` is a named scalar, and ADR-0019 decision 8 gives one a box
    // root of its own, so the outer walk in `check_flatbuffers_bounds` now
    // refuses it in its own right too — over the box's `value` field, which
    // `flatbuffers_bound_names_an_unbounded_box_root` covers. What this test
    // isolates is the arm, so the union is declared first and the walk reaches
    // it before the scalar.
    let bad_arm = v2::UnionArm {
        name: "reading".to_string(),
        ordinal: 1,
        type_ref: "Reading".to_string(),
        doc: String::new(),
        links: Vec::new(),
        see: Vec::new(),
        since: Vec::new(),
    };
    let union_def = v2::UnionDef {
        arms: vec![bad_arm],
        is_result: false,
        reserved: Vec::new(),
    };
    let pkg = package(
        "veh.cruise",
        vec![
            public_decl("Outcome", v2::decl::Kind::UnionDef(union_def)),
            public_decl(
                "Reading",
                primitive_type(v2::PrimitiveType::String, init_value(false, None), None),
            ),
        ],
    );
    let err = check_flatbuffers_bounds(&pkg).expect_err("an unbounded union arm has no bound");
    assert_eq!(
        err.message, "`veh.cruise.Outcome.reading` has no finite FlatBuffers bound",
        "the refusal must name the union's arm"
    );
}

/// A named scalar with **no backing at all** is malformed IR, not an
/// unbounded shape, and the refusal says so.
///
/// This is what the front end leaves behind after a parse error such as
/// `type X:`, and `ridlc::compile` runs the backend even when the front end
/// already reported one — so the message a reader meets beside their parse
/// error should not tell them a length bound is missing. The review of
/// 2026-09-21 found the box branch attributing it as unbounded.
#[test]
fn flatbuffers_bound_names_a_box_root_with_no_backing_as_untyped() {
    let pkg = package(
        "veh.cruise",
        vec![public_decl(
            "X",
            v2::decl::Kind::TypeDef(v2::TypeDef::default()),
        )],
    );

    let err = check_flatbuffers_bounds(&pkg).expect_err("a backing-less named scalar has no bound");
    assert_eq!(
        err.message,
        "`veh.cruise.X.value` carries no type, so `veh.cruise.X` has no FlatBuffers bound",
        "the refusal must say the declaration carries no type, not that it is unbounded"
    );
}

/// A named scalar with no finite bound is refused in its own right, over the
/// `value` field of the box ADR-0019 decision 8 roots it in.
#[test]
fn flatbuffers_bound_names_an_unbounded_box_root() {
    // A bare `string` with no length bound is the one shape `max_size` cannot
    // charge, and the compiler never hands one over (typl §4.4 defaults it to
    // `[0..256]`), so this is totality over IR handed in directly — the same
    // standing every other case of this refusal has.
    let pkg = package(
        "veh.cruise",
        vec![public_decl(
            "Reading",
            primitive_type(v2::PrimitiveType::String, init_value(false, None), None),
        )],
    );

    let err = check_flatbuffers_bounds(&pkg).expect_err("an unbounded box root has no bound");
    assert_eq!(
        err.message, "`veh.cruise.Reading.value` has no finite FlatBuffers bound",
        "the refusal must name the box's own field"
    );
}

/// A same-package cycle is left alone even beside an unrelated bounded
/// member: the cycle exemption is per-member, and it must not stop the walk
/// from checking the rest of the struct's own fields (there are none of
/// concern here, so this pins that the walk does not error over the cycle
/// alone).
///
/// The cycle exemption beside an *unbounded* member is pinned separately, by
/// [`flatbuffers_bound_names_the_unbounded_member_beside_a_cycle`] — the
/// third gap that design note §4a left open.
#[test]
fn flatbuffers_bound_leaves_a_cycle_alone_beside_a_bounded_member() {
    let recursive = v2::StructDef {
        members: vec![
            field_member(named_field("next", 1, "S", false, init_value(true, None))),
            field_member(named_field(
                "speed",
                2,
                "Speed",
                false,
                init_value(true, None),
            )),
        ],
        fixed_layout: false,
    };
    let pkg = package(
        "veh.common",
        vec![
            speed_decl(),
            public_decl("S", v2::decl::Kind::StructDef(recursive)),
        ],
    );
    assert_eq!(
        check_flatbuffers_bounds(&pkg),
        Ok(()),
        "a cycle beside a bounded member must not be refused"
    );
}

/// A same-package cycle beside a genuinely unbounded member refuses over the
/// unbounded one and names it. The cycle is exempted, the sibling is not.
///
/// This is the third gap design note §4a carried forward: the path was
/// believed correct and was covered by no test.
#[test]
fn flatbuffers_bound_names_the_unbounded_member_beside_a_cycle() {
    let recursive = v2::StructDef {
        members: vec![
            field_member(named_field("next", 1, "S", false, init_value(true, None))),
            // A bare `string` at a map key, with no length bound: the one
            // shape this module already uses for "unbounded".
            field_member(shaped_field(
                "byId",
                2,
                v2::field_type::Kind::Map(Box::new(v2::MapType {
                    key: Some(Box::new(v2::FieldType {
                        optional: false,
                        kind: Some(v2::field_type::Kind::Primitive(
                            v2::PrimitiveType::String as i32,
                        )),
                    })),
                    value: Some(Box::new(v2::FieldType {
                        optional: false,
                        kind: Some(v2::field_type::Kind::Primitive(
                            v2::PrimitiveType::Boolean as i32,
                        )),
                    })),
                    min: 0,
                    max: 8,
                })),
            )),
        ],
        fixed_layout: false,
    };
    let pkg = package(
        "veh.common",
        vec![public_decl("S", v2::decl::Kind::StructDef(recursive))],
    );
    let err = check_flatbuffers_bounds(&pkg).expect_err("the map key has no bound");
    assert_eq!(
        err.message, "`veh.common.S.byId` has no finite FlatBuffers bound",
        "the cycle is exempted and the unbounded sibling is still named"
    );
}

/// An anonymous composite that mixes a leaf this backend cannot judge with
/// one that is genuinely unbounded is refused over the unbounded leaf.
///
/// This is the first gap design note §4a carried forward. The exemption used
/// to answer for the whole member: `member_resolves_locally` reached the
/// cross-package key, said `false`, and the bare `string` value inside the
/// same map was never probed. `judge` now descends into an array, a map and a
/// tuple rather than exempting one whole.
#[test]
fn flatbuffers_bound_names_an_unbounded_leaf_beside_an_unjudgeable_one() {
    let holder = v2::StructDef {
        members: vec![field_member(shaped_field(
            "byId",
            1,
            v2::field_type::Kind::Map(Box::new(v2::MapType {
                // Cross-package: this backend resolves none, so it cannot
                // judge the key.
                key: Some(Box::new(v2::FieldType {
                    optional: false,
                    kind: Some(v2::field_type::Kind::Named("veh.other.Speed".to_string())),
                })),
                // Bare `string`, no length bound: genuinely unbounded.
                value: Some(Box::new(v2::FieldType {
                    optional: false,
                    kind: Some(v2::field_type::Kind::Primitive(
                        v2::PrimitiveType::String as i32,
                    )),
                })),
                min: 0,
                max: 8,
            })),
        ))],
        fixed_layout: false,
    };
    let pkg = package(
        "veh.cruise",
        vec![public_decl("Holder", v2::decl::Kind::StructDef(holder))],
    );
    let err = check_flatbuffers_bounds(&pkg)
        .expect_err("an unbounded leaf beside an unjudgeable one is still unbounded");
    assert_eq!(
        err.message, "`veh.cruise.Holder.byId` has no finite FlatBuffers bound",
        "the member is named over its unbounded leaf, not exempted over its unjudgeable one"
    );
}

/// A collection whose **count alone** is unbounded is refused, even when its
/// element is one this backend cannot judge.
///
/// `judge` descends into an anonymous composite, but a collection carries a
/// bound of its own that its elements have nothing to do with:
/// `fb_projection::max_size` charges `count × element` and answers `None`
/// when the total overflows `u64` or exceeds `MAX_ENCODABLE`. A count of
/// 2^40 is over the ceiling at one byte an element, so it is over it
/// whatever the element turns out to be. Answering `Unjudgeable` for the
/// whole position would exempt this silently, while the same field over a
/// local element is refused.
#[test]
fn flatbuffers_bound_names_a_collection_whose_count_alone_is_unbounded() {
    let holder = v2::StructDef {
        members: vec![field_member(shaped_field(
            "readings",
            1,
            v2::field_type::Kind::Array(Box::new(v2::ArrayType {
                element: Some(Box::new(v2::FieldType {
                    optional: false,
                    kind: Some(v2::field_type::Kind::Named("veh.other.Speed".to_string())),
                })),
                min: 0,
                // Over `fb_projection::MAX_ENCODABLE` at one byte an element.
                max: 1 << 40,
            })),
        ))],
        fixed_layout: false,
    };
    let pkg = package(
        "veh.cruise",
        vec![public_decl("Holder", v2::decl::Kind::StructDef(holder))],
    );
    let err = check_flatbuffers_bounds(&pkg).expect_err("the count alone is over the ceiling");
    assert_eq!(
        err.message, "`veh.cruise.Holder.readings` has no finite FlatBuffers bound",
        "the count is judged even though the element is not"
    );
}

/// The same, one level down: an unbounded count inside a collection whose own
/// count is fine. The whole position is probed once over a `boolean` in the
/// element's place, so the inner count is charged through the outer one.
#[test]
fn flatbuffers_bound_names_a_nested_collection_whose_count_alone_is_unbounded() {
    let inner = v2::FieldType {
        optional: false,
        kind: Some(v2::field_type::Kind::Array(Box::new(v2::ArrayType {
            element: Some(Box::new(v2::FieldType {
                optional: false,
                kind: Some(v2::field_type::Kind::Named("veh.other.Speed".to_string())),
            })),
            min: 0,
            max: 1 << 40,
        }))),
    };
    let holder = v2::StructDef {
        members: vec![field_member(shaped_field(
            "grid",
            1,
            v2::field_type::Kind::Array(Box::new(v2::ArrayType {
                element: Some(Box::new(inner)),
                min: 0,
                max: 2,
            })),
        ))],
        fixed_layout: false,
    };
    let pkg = package(
        "veh.cruise",
        vec![public_decl("Holder", v2::decl::Kind::StructDef(holder))],
    );
    let err = check_flatbuffers_bounds(&pkg).expect_err("the inner count is over the ceiling");
    assert_eq!(
        err.message, "`veh.cruise.Holder.grid` has no finite FlatBuffers bound",
        "a nested count is judged the same way"
    );
}

/// A map's entry count is judged on the same footing as an array's.
#[test]
fn flatbuffers_bound_names_a_map_whose_entry_count_alone_is_unbounded() {
    let holder = v2::StructDef {
        members: vec![field_member(shaped_field(
            "byId",
            1,
            v2::field_type::Kind::Map(Box::new(v2::MapType {
                key: Some(Box::new(v2::FieldType {
                    optional: false,
                    kind: Some(v2::field_type::Kind::Named("veh.other.Key".to_string())),
                })),
                value: Some(Box::new(v2::FieldType {
                    optional: false,
                    kind: Some(v2::field_type::Kind::Named("veh.other.Speed".to_string())),
                })),
                min: 0,
                max: 1 << 40,
            })),
        ))],
        fixed_layout: false,
    };
    let pkg = package(
        "veh.cruise",
        vec![public_decl("Holder", v2::decl::Kind::StructDef(holder))],
    );
    let err = check_flatbuffers_bounds(&pkg).expect_err("the entry count is over the ceiling");
    assert_eq!(
        err.message, "`veh.cruise.Holder.byId` has no finite FlatBuffers bound",
        "a map's entry count is judged even though neither half is"
    );
}

/// The control for the three above: a collection with a count that fits and
/// an element this backend cannot judge stays exempt. Without it, the three
/// would pass for a `judge` that simply stopped exempting a collection.
#[test]
fn flatbuffers_bound_leaves_a_collection_with_a_bounded_count_alone() {
    let holder = v2::StructDef {
        members: vec![field_member(shaped_field(
            "readings",
            1,
            v2::field_type::Kind::Array(Box::new(v2::ArrayType {
                element: Some(Box::new(v2::FieldType {
                    optional: false,
                    kind: Some(v2::field_type::Kind::Named("veh.other.Speed".to_string())),
                })),
                min: 0,
                max: 4,
            })),
        ))],
        fixed_layout: false,
    };
    let pkg = package(
        "veh.cruise",
        vec![public_decl("Holder", v2::decl::Kind::StructDef(holder))],
    );
    assert_eq!(
        check_flatbuffers_bounds(&pkg),
        Ok(()),
        "a count that fits leaves the verdict to the element, which is unjudgeable"
    );
}

// The four shapes the review of 2026-09-21's second pass found still exempt:
// each is unbounded by a product of counts, or by a count over a locally
// known element, that a probe of one nesting level at a time never charged.
// `judge` now replaces every unjudgeable leaf by a `boolean` and probes the
// whole position once, so the product is charged (design note §4b).

/// A `boolean`-typed position.
fn boolean_type() -> v2::FieldType {
    v2::FieldType {
        optional: false,
        kind: Some(v2::field_type::Kind::Primitive(
            v2::PrimitiveType::Boolean as i32,
        )),
    }
}

/// A position typed by a reference this backend does not resolve.
fn foreign_type(reference: &str) -> v2::FieldType {
    v2::FieldType {
        optional: false,
        kind: Some(v2::field_type::Kind::Named(reference.to_string())),
    }
}

fn array_type(element: v2::FieldType, max: u64) -> v2::FieldType {
    v2::FieldType {
        optional: false,
        kind: Some(v2::field_type::Kind::Array(Box::new(v2::ArrayType {
            element: Some(Box::new(element)),
            min: 0,
            max,
        }))),
    }
}

/// A struct `veh.cruise.Holder` over the given fields, ordinals in order.
fn holder_over(fields: Vec<(&str, v2::FieldType)>) -> v2::Package {
    let holder = v2::StructDef {
        members: fields
            .into_iter()
            .enumerate()
            .map(|(index, (name, ty))| {
                field_member(v2::Field {
                    ordinal: index as u32 + 1,
                    r#type: Some(ty),
                    name: name.to_string(),
                    ..Default::default()
                })
            })
            .collect(),
        fixed_layout: false,
    };
    package(
        "veh.cruise",
        vec![public_decl("Holder", v2::decl::Kind::StructDef(holder))],
    )
}

/// `[[veh.other.Speed; 0..2^20]; 0..2^20]`: each count fits on its own and
/// their product does not. Its purely local twin, `[[boolean; 0..2^20];
/// 0..2^20]`, is refused, and this one must be too.
#[test]
fn flatbuffers_bound_names_a_nested_collection_whose_counts_multiply_over_the_ceiling() {
    let pkg = holder_over(vec![(
        "grid",
        array_type(
            array_type(foreign_type("veh.other.Speed"), 1 << 20),
            1 << 20,
        ),
    )]);
    let err = check_flatbuffers_bounds(&pkg).expect_err("the product of the counts is over");
    assert_eq!(
        err.message, "`veh.cruise.Holder.grid` has no finite FlatBuffers bound",
        "the product of two counts is charged even though the element is not judged"
    );
    let local = holder_over(vec![(
        "grid",
        array_type(array_type(boolean_type(), 1 << 20), 1 << 20),
    )]);
    assert_eq!(
        check_flatbuffers_bounds(&local).map_err(|err| err.message),
        Err("`veh.cruise.Holder.grid` has no finite FlatBuffers bound".to_string()),
        "the local twin is refused the same way"
    );
}

/// `map<veh.other.Key, [boolean; 0..2^20]; 0..2^20>`: an unjudgeable key
/// beside a local value whose count, times the entry count, is over.
#[test]
fn flatbuffers_bound_names_a_map_whose_entry_count_times_its_value_count_is_over_the_ceiling() {
    let pkg = holder_over(vec![(
        "byId",
        v2::FieldType {
            optional: false,
            kind: Some(v2::field_type::Kind::Map(Box::new(v2::MapType {
                key: Some(Box::new(foreign_type("veh.other.Key"))),
                value: Some(Box::new(array_type(boolean_type(), 1 << 20))),
                min: 0,
                max: 1 << 20,
            }))),
        },
    )]);
    let err = check_flatbuffers_bounds(&pkg).expect_err("the entry count times the value is over");
    assert_eq!(
        err.message, "`veh.cruise.Holder.byId` has no finite FlatBuffers bound",
        "a map's entry count is multiplied into its value's own count"
    );
}

/// `[(veh.other.Speed, [boolean; 0..2^31]); 0..4]`: the inner array fits on
/// its own, and four of them exceed `MAX_ENCODABLE`.
#[test]
fn flatbuffers_bound_names_an_array_of_tuples_whose_local_half_is_over_the_ceiling_in_total() {
    let pkg = holder_over(vec![(
        "rows",
        array_type(
            v2::FieldType {
                optional: false,
                kind: Some(v2::field_type::Kind::Tuple(v2::TupleType {
                    fields: vec![
                        v2::TupleField {
                            name: "speed".to_string(),
                            r#type: Some(foreign_type("veh.other.Speed")),
                        },
                        v2::TupleField {
                            name: "flags".to_string(),
                            r#type: Some(array_type(boolean_type(), 1 << 31)),
                        },
                    ],
                })),
            },
            4,
        ),
    )]);
    let err = check_flatbuffers_bounds(&pkg).expect_err("four inner arrays exceed the ceiling");
    assert_eq!(
        err.message, "`veh.cruise.Holder.rows` has no finite FlatBuffers bound",
        "the outer count is charged over the tuple's locally known half"
    );
}

/// Two local `[boolean; 0..2^31]` members beside one foreign field: each
/// member is bounded on its own, the two together are over the ceiling, and
/// the foreign field must not shield that sum. Without it the pair is
/// refused as an aggregate cause, and with it the pair is refused the same
/// way.
#[test]
fn flatbuffers_bound_names_the_declaration_when_the_aggregate_is_over_beside_a_foreign_member() {
    let aggregate = "`veh.cruise.Holder` has no finite FlatBuffers bound: every member is bounded \
                     on its own and the total is not";
    let with_foreign = holder_over(vec![
        ("a", array_type(boolean_type(), 1 << 31)),
        ("b", array_type(boolean_type(), 1 << 31)),
        ("speed", foreign_type("veh.other.Speed")),
    ]);
    assert_eq!(
        check_flatbuffers_bounds(&with_foreign).map_err(|err| err.message),
        Err(aggregate.to_string()),
        "a foreign member does not shield an aggregate over the ceiling"
    );
    let without = holder_over(vec![
        ("a", array_type(boolean_type(), 1 << 31)),
        ("b", array_type(boolean_type(), 1 << 31)),
    ]);
    assert_eq!(
        check_flatbuffers_bounds(&without).map_err(|err| err.message),
        Err(aggregate.to_string()),
        "the same pair without the foreign member is the aggregate case"
    );
}

/// The control for the four above, in the shape of the first: a nested
/// collection whose counts multiply to something that fits, over the same
/// unjudgeable element, stays exempt. Without it the four would pass for a
/// `judge` that refused every nested collection over a foreign leaf.
#[test]
fn flatbuffers_bound_leaves_a_nested_collection_whose_counts_multiply_under_the_ceiling_alone() {
    let pkg = holder_over(vec![(
        "grid",
        array_type(
            array_type(foreign_type("veh.other.Speed"), 1 << 10),
            1 << 10,
        ),
    )]);
    assert_eq!(
        check_flatbuffers_bounds(&pkg),
        Ok(()),
        "a product of counts that fits at one byte an element leaves the element unjudged"
    );
}

/// `[veh.other.Speed; 0..2^31]` stays exempt, and that is an honest limit
/// rather than a hole: at one byte an element the count fits, and this
/// backend cannot learn the foreign element's width to say more. It is what
/// the stand-in being a lower bound means — it can prove a position
/// unbounded and never prove one bounded.
#[test]
fn flatbuffers_bound_leaves_a_large_count_over_a_foreign_element_alone_when_one_byte_each_fits() {
    let pkg = holder_over(vec![(
        "readings",
        array_type(foreign_type("veh.other.Speed"), 1 << 31),
    )]);
    assert_eq!(
        check_flatbuffers_bounds(&pkg),
        Ok(()),
        "a count that fits at one byte an element says nothing about the real element"
    );
}

/// The same shape with **no** unbounded leaf beside the unjudgeable one is
/// still exempt. Without this, the test above would pass for a `judge` that
/// simply stopped exempting anything.
#[test]
fn flatbuffers_bound_leaves_an_unjudgeable_leaf_alone_when_nothing_beside_it_is_unbounded() {
    let holder = v2::StructDef {
        members: vec![field_member(shaped_field(
            "byId",
            1,
            v2::field_type::Kind::Map(Box::new(v2::MapType {
                key: Some(Box::new(v2::FieldType {
                    optional: false,
                    kind: Some(v2::field_type::Kind::Named("veh.other.Speed".to_string())),
                })),
                value: Some(Box::new(v2::FieldType {
                    optional: false,
                    kind: Some(v2::field_type::Kind::Primitive(
                        v2::PrimitiveType::Boolean as i32,
                    )),
                })),
                min: 0,
                max: 8,
            })),
        ))],
        fixed_layout: false,
    };
    let pkg = package(
        "veh.cruise",
        vec![public_decl("Holder", v2::decl::Kind::StructDef(holder))],
    );
    assert_eq!(
        check_flatbuffers_bounds(&pkg),
        Ok(()),
        "a cross-package leaf with nothing unbounded beside it is exempt"
    );
}

/// Two members on one ordinal is a layout error over the whole declaration,
/// and it is reported as one: every member probes as bounded, so an
/// attribution that only looked at members would call it an aggregate
/// overflow. The second gap design note §4a carried forward.
#[test]
fn flatbuffers_bound_reports_a_layout_error_over_the_declaration() {
    let holder = v2::StructDef {
        members: vec![
            field_member(named_field("a", 1, "Speed", false, init_value(true, None))),
            field_member(named_field("b", 1, "Speed", false, init_value(true, None))),
        ],
        fixed_layout: false,
    };
    let pkg = package(
        "veh.common",
        vec![
            speed_decl(),
            public_decl("Holder", v2::decl::Kind::StructDef(holder)),
        ],
    );
    let err = check_flatbuffers_bounds(&pkg).expect_err("two members on one ordinal");
    assert!(
        err.message
            .starts_with("`veh.common.Holder` has no FlatBuffers table layout:"),
        "a layout error is told apart from an aggregate overflow, got: {}",
        err.message
    );
    assert!(
        err.message.contains("two struct members with ordinal 1"),
        "the projection's own message is carried through, got: {}",
        err.message
    );
}

/// A member with no type at all is named as such rather than folded into the
/// aggregate case. The second gap design note §4a carried forward, second
/// cause.
#[test]
fn flatbuffers_bound_names_a_member_with_no_type() {
    let holder = v2::StructDef {
        members: vec![field_member(v2::Field {
            r#type: None,
            ..named_field("mystery", 1, "Speed", false, init_value(true, None))
        })],
        fixed_layout: false,
    };
    let pkg = package(
        "veh.common",
        vec![public_decl("Holder", v2::decl::Kind::StructDef(holder))],
    );
    let err = check_flatbuffers_bounds(&pkg).expect_err("a member with no type has no bound");
    assert_eq!(
        err.message,
        "`veh.common.Holder.mystery` carries no type, so `veh.common.Holder` has no FlatBuffers \
         bound",
        "an untyped member is named, and told apart from an aggregate overflow"
    );
}

/// An `Unspecified` field primitive is exempted rather than refused, on the
/// same footing as a `Stream`: both emit `()`, both are charged nothing, and
/// `derives` lists the two side by side among its refusing positions.
#[test]
fn flatbuffers_bound_leaves_an_unspecified_primitive_alone() {
    let hole = v2::StructDef {
        members: vec![field_member(shaped_field(
            "nothing",
            1,
            v2::field_type::Kind::Primitive(v2::PrimitiveType::Unspecified as i32),
        ))],
        fixed_layout: false,
    };
    let pkg = package(
        "veh.common",
        vec![public_decl("Hole", v2::decl::Kind::StructDef(hole))],
    );
    assert_eq!(
        check_flatbuffers_bounds(&pkg),
        Ok(()),
        "an unspecified field primitive must not be refused"
    );
}

/// A `Stream` field position is left alone, the same as an unresolved
/// reference: it never reaches a struct field in checked IR, and
/// `fb_projection::max_size` charges nothing for it, so a probe would answer
/// `None` for a case this backend does not consider a bound failure.
#[test]
fn flatbuffers_bound_leaves_a_stream_field_alone() {
    let feed = v2::StructDef {
        members: vec![field_member(shaped_field(
            "items",
            1,
            v2::field_type::Kind::Stream(v2::StreamType {
                element: Some(v2::stream_type::Element::Primitive(
                    v2::PrimitiveType::String as i32,
                )),
            }),
        ))],
        fixed_layout: false,
    };
    let pkg = package(
        "veh.common",
        vec![public_decl("Feed", v2::decl::Kind::StructDef(feed))],
    );
    assert_eq!(
        check_flatbuffers_bounds(&pkg),
        Ok(()),
        "a Stream field position must not be refused"
    );
}

/// When every individual member is bounded but their sum exceeds
/// `fb_projection::MAX_ENCODABLE`, the refusal names the declaration alone:
/// there is no single member to attribute an aggregate overflow to.
#[test]
fn flatbuffers_bound_names_the_declaration_when_the_cause_is_aggregate() {
    fn huge_integer_array(name: &str, ordinal: u32) -> v2::StructMember {
        field_member(shaped_field(
            name,
            ordinal,
            v2::field_type::Kind::Array(Box::new(v2::ArrayType {
                element: Some(Box::new(v2::FieldType {
                    optional: false,
                    kind: Some(v2::field_type::Kind::Primitive(
                        v2::PrimitiveType::Integer as i32,
                    )),
                })),
                min: 0,
                max: 300_000_000,
            })),
        ))
    }
    // Each array alone charges roughly 2.4 GB, well under
    // `fb_projection::MAX_ENCODABLE` (`u32::MAX`, ~4.29 GB); the two together
    // charge roughly 4.8 GB, over it.
    let holder = v2::StructDef {
        members: vec![huge_integer_array("a", 1), huge_integer_array("b", 2)],
        fixed_layout: false,
    };
    let pkg = package(
        "veh.cruise",
        vec![public_decl("Holder", v2::decl::Kind::StructDef(holder))],
    );
    let err = check_flatbuffers_bounds(&pkg).expect_err("the summed size exceeds MAX_ENCODABLE");
    assert_eq!(
        err.message,
        "`veh.cruise.Holder` has no finite FlatBuffers bound: every member is bounded on its own \
         and the total is not",
        "an aggregate cause must name the declaration alone, with no member"
    );
}

/// A struct that reaches a cross-package reference is left alone: this
/// backend resolves no cross-package reference itself
/// (`struct_with_a_cross_package_field_drops_conditional_derives` already
/// pins that `generate` still emits one), so `fb_projection::max_size` cannot
/// tell "unresolved here" from "unbounded", and `decl_resolves_locally`
/// answers `false` rather than letting it guess.
#[test]
fn flatbuffers_bound_leaves_a_cross_package_reference_alone() {
    let holder = v2::StructDef {
        members: vec![field_member(named_field(
            "speed",
            1,
            "veh.other.Speed",
            false,
            init_value(true, None),
        ))],
        fixed_layout: false,
    };
    let pkg = package(
        "veh.common",
        vec![public_decl("Holder", v2::decl::Kind::StructDef(holder))],
    );
    assert_eq!(
        check_flatbuffers_bounds(&pkg),
        Ok(()),
        "a cross-package reference must not be refused: this backend cannot judge it"
    );
}

/// A same-package struct that reaches itself is left alone, the same as a
/// cross-package reference: `recursive_struct_default_terminates` and
/// `a_cyclic_struct_takes_no_conditional_derives` already pin that `generate`
/// still emits `S`'s domain type over exactly this shape, and this refusal
/// must not take that away where the codec emitter can withhold the codec
/// instead.
#[test]
fn flatbuffers_bound_leaves_a_cycle_alone() {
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
    let pkg = package(
        "veh.common",
        vec![public_decl("S", v2::decl::Kind::StructDef(recursive))],
    );
    assert_eq!(
        check_flatbuffers_bounds(&pkg),
        Ok(()),
        "a same-package cycle must not be refused where the codec emitter can withhold the codec"
    );
}

/// The pipeline handed the other packages of the build resolves a reference
/// into one of them, and the pipeline handed none — the relation `generate`
/// has to `generate_with` — does not (driftsys/ridl#467). The codec is where
/// the difference shows, which is why this goes through the pipeline with the
/// FlatBuffers codec and not through `generate_with`, which emits the types
/// only.
///
/// This is the entry point's own guard. Every other test of cross-package
/// resolution goes through the pipeline or through a corpus fixture that
/// happens to name a standard type, so a change to the standard package's
/// shape could take the only coverage away without anything here failing.
///
/// The two halves matter together: the withheld note is what a consumer used
/// to get for every such type, and the point of the story is that it is gone
/// when the other package is in hand.
#[test]
fn the_pipeline_resolves_a_reference_into_another_package() {
    let foreign = package(
        "px.a",
        vec![public_decl(
            "Point",
            v2::decl::Kind::StructDef(v2::StructDef {
                members: vec![field_member(named_field(
                    "x",
                    1,
                    "Level",
                    false,
                    init_value(true, None),
                ))],
                fixed_layout: false,
            }),
        )],
    );
    // `Level` is the foreign package's own named scalar, so `Point` is a
    // type that only resolves once `px.a` is in hand.
    let mut foreign = foreign;
    foreign.decls.push(public_decl(
        "Level",
        primitive_type(
            v2::PrimitiveType::Integer,
            init_value(true, Some("0")),
            Some(v2::type_def::Width::IntWidth(v2::IntWidth::U16 as i32)),
        ),
    ));

    let local = package(
        "px.b",
        vec![struct_with_field("Line", "from", "px.a.Point")],
    );

    let alone = generate_codec(&local)
        .expect("the package generates")
        .rust_source;
    assert!(
        alone.contains("__RIDL_FB_NO_CODEC_Line"),
        "without the other package the type is withheld a codec, got:\n{alone}"
    );

    let with_others = generate_pipeline(&local, &[WireEncoding::FlatBuffers], false, &[&foreign])
        .expect("the package generates against the build")
        .rust_source;
    assert!(
        !with_others.contains("__RIDL_FB_NO_CODEC"),
        "with the other package in hand nothing is withheld, got:\n{with_others}"
    );
    assert!(
        with_others.contains("crate :: px :: a :: PointFbView")
            || with_others.contains("crate::px::a::PointFbView"),
        "the foreign view is named by a path through the module tree, got:\n{with_others}"
    );
}

/// A declaration whose codec is withheld gets no view, so the claim table
/// claims no view name for it (`codec::view_owners` keeps only roots with a
/// finite bound). Here `Line` reaches a package `generate` is not handed, so
/// its codec is withheld, and a declaration named `LineFbView`, which would
/// meet `Line`'s view if one were emitted, builds.
#[test]
fn a_withheld_declaration_claims_no_view_name() {
    let local = package(
        "px.b",
        vec![
            struct_with_field("Line", "from", "px.a.Point"),
            struct_with_field("LineFbView", "to", "px.a.Point"),
        ],
    );
    let source = generate_codec(&local)
        .expect("a withheld declaration claims no view, so the package builds")
        .rust_source;
    assert!(
        source.contains("__RIDL_FB_NO_CODEC_Line"),
        "the codec of `Line` must be withheld, or this test proves nothing:\n{source}"
    );
}

/// The owner line of a skipped-interface note for a refusal that no owner
/// claims points to the reason and mentions no tracking issue, and cites
/// neither of the two issues that own the other gaps.
#[test]
fn a_skipped_interface_note_without_an_owner_names_no_issue() {
    use crate::{Ctx, GenerateError, skipped_interface_note};
    use ridl_ir::codegen::v1;

    let model = v1::Model::default();
    let interface = v1::Interface {
        identity: Some(v1::interface::Identity::Declared(v1::Spellings {
            declared: "Cabin".to_string(),
            snake: "cabin".to_string(),
            ..Default::default()
        })),
        ..Default::default()
    };
    let note = skipped_interface_note(
        &Ctx::over(&model),
        &interface,
        &GenerateError {
            message: "a refusal nobody owns".to_string(),
        },
    )
    .expect("a declared interface is named")
    .to_string();
    assert!(
        note.contains("The reason above is the whole of it."),
        "got: {note}"
    );
    assert!(!note.contains("tracking issue"), "got: {note}");
    assert!(
        !note.contains("driftsys/ridl#713") && !note.contains("driftsys/ridl#704"),
        "got: {note}"
    );
}

/// A face refused for an interface that the doc links already treat as faced
/// is an internal error that refuses the model, not a skip note: the links
/// would point at a face module the output does not hold. A face refused for
/// an interface the links do not treat as faced is skipped as before.
#[test]
fn a_face_refused_after_linking_is_an_internal_error() {
    use crate::{GenerateError, face_refused_after_linking};
    use ridl_ir::codegen::v1;
    use std::collections::BTreeSet;

    let interface = v1::Interface {
        identity: Some(v1::interface::Identity::Declared(v1::Spellings {
            declared: "Cabin".to_string(),
            snake: "cabin".to_string(),
            ..Default::default()
        })),
        ..Default::default()
    };
    let err = GenerateError {
        message: "a refusal".to_string(),
    };
    let faced = BTreeSet::from([2_u32]);
    let refused = face_refused_after_linking(&faced, 2, &v1::Model::default(), &interface, &err)
        .expect_err("a linked interface whose face is refused must refuse the model");
    assert!(
        refused.message.starts_with("internal error:")
            && refused.message.contains("`Cabin`")
            && refused.message.ends_with("a refusal"),
        "got: {}",
        refused.message
    );
    assert!(
        face_refused_after_linking(&faced, 1, &v1::Model::default(), &interface, &err).is_ok(),
        "an interface no link treats as faced is skipped, not refused"
    );
}

/// Each owner line and each trailer of a skip note is its own string literal,
/// so each is checked for a run of literal spaces, the mark of a lost `\`
/// continuation. The integration tests reach the clause and internal notes;
/// this reaches the call-shape and the unowned (`FaceGap::Other`) notes, and
/// pins which trailer each side gets.
mod skipped_interface_note {
    use super::super::{Ctx, GenerateError, skipped_interface_note};
    use ridl_ir::codegen::v1;

    fn interface(slots: Vec<v1::InteractionSlot>, internal: bool) -> v1::Interface {
        let visibility = if internal {
            v1::Visibility::Internal
        } else {
            v1::Visibility::Public
        };
        v1::Interface {
            identity: Some(v1::interface::Identity::Declared(v1::Spellings {
                declared: "Cabin".to_string(),
                snake: "cabin".to_string(),
                ..Default::default()
            })),
            visibility: visibility as i32,
            slots,
            ..Default::default()
        }
    }

    /// A command with no parameter: not exactly one named parameter, so the
    /// call-shape owner.
    fn bare_command() -> v1::InteractionSlot {
        v1::InteractionSlot {
            ordinal: 1,
            occupant: Some(v1::interaction_slot::Occupant::Interaction(Box::new(
                v1::Interaction {
                    name: Some(v1::Spellings {
                        declared: "set".to_string(),
                        ..Default::default()
                    }),
                    shape: Some(v1::interaction::Shape::Command(Default::default())),
                    ..Default::default()
                },
            ))),
        }
    }

    fn note(interface: &v1::Interface) -> String {
        let err = GenerateError {
            message: "a refusal".to_string(),
        };
        let model = v1::Model::default();
        skipped_interface_note(&Ctx::over(&model), interface, &err)
            .expect("a declared interface is named")
            .to_string()
    }

    /// The doc lines of a note, in order.
    fn doc_lines(interface: &v1::Interface) -> Vec<String> {
        let err = GenerateError {
            message: "a refusal".to_string(),
        };
        let model = v1::Model::default();
        let item: syn::ItemConst =
            syn::parse2(skipped_interface_note(&Ctx::over(&model), interface, &err).unwrap())
                .expect("the note is a const");
        item.attrs
            .iter()
            .filter(|attr| attr.path().is_ident("doc"))
            .map(|attr| match &attr.meta {
                syn::Meta::NameValue(syn::MetaNameValue {
                    value:
                        syn::Expr::Lit(syn::ExprLit {
                            lit: syn::Lit::Str(text),
                            ..
                        }),
                    ..
                }) => text.value(),
                _ => panic!("a doc attribute that is not a string"),
            })
            .collect()
    }

    /// The trailer of each note, line for line and in order: the public one
    /// keeps the lines it had before the tail was shared, and the internal one
    /// names no face and cites "The consumer face".
    #[test]
    fn each_note_ends_with_its_own_trailer() {
        let tail = [
            " rest of this package — its domain types, its codec, and every",
            " other interface — is unaffected, which is why the build succeeded",
        ];
        let public = doc_lines(&interface(Vec::new(), false));
        let mut expected = vec![
            " Its descriptors are absent for the reason above: the refusal is",
            " raised by the descriptor emitter, which the face is built on. The",
        ];
        expected.extend(tail);
        expected.push(" (interaction-face design rule 2).");
        assert_eq!(public[public.len() - expected.len()..], expected);
        assert_eq!(public[public.len() - expected.len() - 1], "", "{public:#?}");

        let internal = doc_lines(&interface(Vec::new(), true));
        let mut expected = vec![" Nothing else is refused: the"];
        expected.extend(tail);
        expected.push(" (interaction-face design, \"The consumer face\").");
        assert_eq!(internal[internal.len() - expected.len()..], expected);
        assert_eq!(
            internal[internal.len() - expected.len() - 1],
            "",
            "{internal:#?}"
        );
    }

    #[test]
    fn the_call_shape_and_unowned_notes_carry_no_run_of_spaces() {
        let call_shape = note(&interface(vec![bare_command()], false));
        let other = note(&interface(Vec::new(), false));
        let internal = note(&interface(Vec::new(), true));
        assert!(call_shape.contains("to get a face"), "{call_shape}");
        assert!(!call_shape.contains("driftsys/ridl"), "{call_shape}");
        assert!(
            other.contains("The reason above is the whole of it."),
            "{other}"
        );
        assert!(!other.contains("tracking issue"), "{other}");
        assert!(!other.contains("driftsys/ridl"), "{other}");
        for text in [&call_shape, &other] {
            assert!(text.contains("which the face is built on"), "{text}");
            assert!(text.contains("design rule 2"), "{text}");
        }
        assert!(
            !internal.contains("which the face is built on"),
            "{internal}"
        );
        assert!(internal.contains("The consumer face"), "{internal}");
        for text in [&call_shape, &other, &internal] {
            assert!(!text.contains("     "), "a run of spaces:\n{text}");
        }
    }
}

// ---------------------------------------------------------------------------
// Doc blocks: links, rules, `see` and `since` on generated types.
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

/// The declarations the doc-block tests share: `Speed` (range, step and
/// unit), `Vin` (length and pattern), an internal `Hidden`, and a struct
/// `Reading` whose doc links a local type, a type member, a type of a package
/// outside the output and the internal type, and whose fields carry the rules
/// of their types and a collection bound.
fn documented_decls() -> Vec<v2::Decl> {
    let reading_doc = "Combines [Speed] and [Reading.speed], \
        from [other.pkg.Thing] and [Hidden].";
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
        vin_decl(),
        v2::Decl {
            visibility: v2::Visibility::Internal as i32,
            ..public_decl(
                "Hidden",
                primitive_type(
                    v2::PrimitiveType::Integer,
                    init_value(true, Some("0")),
                    derived_int_width(),
                ),
            )
        },
        v2::Decl {
            doc: reading_doc.to_string(),
            links: vec![
                doc_link(reading_doc, "[Speed]", "veh.common.Speed"),
                doc_link(reading_doc, "[Reading.speed]", "veh.common.Reading.speed"),
                doc_link(reading_doc, "[other.pkg.Thing]", "other.pkg.Thing"),
                doc_link(reading_doc, "[Hidden]", "veh.common.Hidden"),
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

#[test]
fn doc_block_on_declarations_and_fields() {
    insta::assert_snapshot!(rust_for(documented_decls()));
}

#[test]
fn doc_block_on_enum_values_and_union_arms() {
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
    insta::assert_snapshot!(rust_for(vec![
        speed_decl(),
        counter_decl(),
        gear,
        public_decl("Measurement", v2::decl::Kind::UnionDef(measurement)),
    ]));
}

/// A link after a multi-byte character: the offsets are bytes, so a
/// replacement that counted characters would land one byte early.
#[test]
fn doc_link_after_multibyte_text() {
    let doc = "Measured in °C, see [veh.common.Speed].";
    let source = rust_for(vec![
        speed_decl(),
        v2::Decl {
            doc: doc.to_string(),
            links: vec![doc_link(doc, "[veh.common.Speed]", "veh.common.Speed")],
            ..public_decl("Celsius", unit_type("Cel", "-40.0", "125.0", "0.5", "0.0"))
        },
    ]);
    assert!(
        source.contains("Measured in °C, see [veh.common.Speed](crate::veh::common::Speed)."),
        "got:\n{source}"
    );
}

/// A link to an internal type and a link to a type of a package outside the
/// output render as code spans of the qualified name, never as a link.
#[test]
fn doc_link_to_internal_or_absent_target_is_a_code_span() {
    let source = rust_for(documented_decls());
    for target in ["veh.common.Hidden", "other.pkg.Thing"] {
        assert!(source.contains(&format!("`{target}`")), "got:\n{source}");
        assert!(!source.contains(&format!("`{target}`](")), "got:\n{source}");
    }
    for written in ["[Hidden](", "[other.pkg.Thing]("] {
        assert!(!source.contains(written), "got:\n{source}");
    }
}

/// A constant declaration of `type_ref` holding `value`.
fn const_decl(name: &str, type_ref: &str, value: &str) -> v2::Decl {
    public_decl(
        name,
        v2::decl::Kind::ConstDef(v2::ConstDef {
            type_ref: Some(type_ref.to_string()),
            value: value.to_string(),
            regex: None,
        }),
    )
}

/// The two packages of the foreign-link tests. `other.pkg` declares a struct
/// `Thing`, a ranged scalar `Speed`, a `bytes` constant `BLOB`, which the
/// backend does not emit, and a string constant `GREETING`, which it does.
/// `veh.common` declares the same two constants and a struct `Holder` with a
/// field of each foreign item, so that the model's foreign declarations
/// hold all four, and a doc that links each constant and `Thing`.
fn foreign_link_packages() -> (v2::Package, v2::Package) {
    let other = package(
        "other.pkg",
        vec![
            struct_with_field("Thing", "level", "Speed"),
            speed_decl(),
            const_decl("BLOB", "bytes", "00"),
            const_decl("GREETING", "string", "hello"),
        ],
    );
    let doc = "Not [BLOB] nor [other.pkg.BLOB], but [GREETING], \
        [other.pkg.GREETING] and [other.pkg.Thing].";
    let field = |name: &str, ordinal: u32, type_ref: &str| {
        field_member(named_field(
            name,
            ordinal,
            type_ref,
            false,
            init_value(false, None),
        ))
    };
    let holder = v2::StructDef {
        members: vec![
            field("thing", 1, "other.pkg.Thing"),
            field("speed", 2, "other.pkg.Speed"),
            field("blob", 3, "other.pkg.BLOB"),
            field("greeting", 4, "other.pkg.GREETING"),
        ],
        fixed_layout: false,
    };
    let local = package(
        "veh.common",
        vec![
            const_decl("BLOB", "bytes", "00"),
            const_decl("GREETING", "string", "hi"),
            v2::Decl {
                doc: doc.to_string(),
                links: vec![
                    doc_link(doc, "[BLOB]", "veh.common.BLOB"),
                    doc_link(doc, "[other.pkg.BLOB]", "other.pkg.BLOB"),
                    doc_link(doc, "[GREETING]", "veh.common.GREETING"),
                    doc_link(doc, "[other.pkg.GREETING]", "other.pkg.GREETING"),
                    doc_link(doc, "[other.pkg.Thing]", "other.pkg.Thing"),
                ],
                ..public_decl("Holder", v2::decl::Kind::StructDef(holder))
            },
        ],
    );
    (local, other)
}

/// A link to a foreign declaration is its path through the module tree; a
/// link to a constant the backend does not emit, local or foreign, is a
/// code span, as rustdoc could not resolve a path to it.
#[test]
fn doc_links_to_foreign_items_and_to_skipped_constants() {
    let (local, other) = foreign_link_packages();
    let source = super::generate_with(&local, &[&other])
        .expect("generation succeeds")
        .rust_source;
    assert!(
        !source.contains("const BLOB"),
        "the bytes constant must not be emitted, or this test proves nothing:\n{source}"
    );
    assert!(
        source.contains(
            "Not `veh.common.BLOB` nor `other.pkg.BLOB`, but \
             [GREETING],"
        ),
        "got:\n{source}"
    );
    assert!(
        source.contains(
            "[other.pkg.GREETING](crate::other::pkg::GREETING) and \
             [other.pkg.Thing](crate::other::pkg::Thing)."
        ),
        "got:\n{source}"
    );
}

/// A doc link to a constant is a path link only when the backend emits the
/// constant ([`super::declaration_emitted`]): a constant of a named scalar of
/// its own package or of another package, backed by anything but `bytes`,
/// and a regex constant. It is a code span for a constant of a
/// `bytes`-backed named scalar and one of a type no package declares.
#[test]
fn doc_links_to_constants_follow_how_each_is_typed() {
    let other = package("other.pkg", vec![speed_decl()]);
    let consts = [
        ("OWN_SPEED", Some("Speed"), "10.0", None),
        ("OWN_BLOB", Some("Blob"), "", None),
        ("OTHER_SPEED", Some("other.pkg.Speed"), "10.0", None),
        ("MISSING", Some("nowhere.Missing"), "1", None),
        ("PATTERN", None, "", Some("/^[A-Z]{2}$/")),
    ];
    let doc = "See [OWN_SPEED], [OWN_BLOB], [OTHER_SPEED], [MISSING] and [PATTERN].";
    let mut decls = vec![
        speed_decl(),
        public_decl("Blob", bounded_bytes_type(init_value(true, Some("")))),
        struct_with_field("Foreign", "speed", "other.pkg.Speed"),
        v2::Decl {
            doc: doc.to_string(),
            links: consts
                .iter()
                .map(|(name, ..)| {
                    doc_link(doc, &format!("[{name}]"), &format!("veh.common.{name}"))
                })
                .collect(),
            ..struct_with_field("Holder", "speed", "Speed")
        },
    ];
    for (name, type_ref, value, regex) in consts {
        decls.push(public_decl(
            name,
            v2::decl::Kind::ConstDef(v2::ConstDef {
                type_ref: type_ref.map(str::to_string),
                value: value.to_string(),
                regex: regex.map(str::to_string),
            }),
        ));
    }
    let source = super::generate_with(&package("veh.common", decls), &[&other])
        .expect("generation succeeds")
        .rust_source;
    assert!(
        source.contains("const OWN_SPEED")
            && source.contains("const OTHER_SPEED")
            && source.contains("const PATTERN"),
        "the two scalar constants and the regex constant are emitted:\n{source}"
    );
    assert!(
        !source.contains("const OWN_BLOB") && !source.contains("const MISSING"),
        "the other two constants are not emitted:\n{source}"
    );
    assert!(
        source.contains(
            "See [OWN_SPEED], `veh.common.OWN_BLOB`, \
             [OTHER_SPEED], `veh.common.MISSING` and [PATTERN]."
        ),
        "got:\n{source}"
    );
}

/// A doc link to a constant another package declares follows the same rule
/// as one to a local constant, read through the model's foreign
/// declarations: a constant of a scalar of that package is a path link, and
/// one of a `bytes`-backed scalar of that package stays a code span.
#[test]
fn doc_links_to_foreign_constants_follow_how_each_is_typed() {
    let other = package(
        "other.pkg",
        vec![
            speed_decl(),
            public_decl("Blob", bounded_bytes_type(init_value(true, Some("")))),
            const_decl("LIMIT", "Speed", "10.0"),
            const_decl("RAW", "Blob", ""),
        ],
    );
    let doc = "See [other.pkg.LIMIT] and [other.pkg.RAW].";
    let holder = v2::StructDef {
        members: ["LIMIT", "RAW"]
            .iter()
            .zip(1..)
            .map(|(name, ordinal)| {
                field_member(named_field(
                    &name.to_lowercase(),
                    ordinal,
                    &format!("other.pkg.{name}"),
                    false,
                    init_value(false, None),
                ))
            })
            .collect(),
        fixed_layout: false,
    };
    let local = package(
        "veh.common",
        vec![v2::Decl {
            doc: doc.to_string(),
            links: vec![
                doc_link(doc, "[other.pkg.LIMIT]", "other.pkg.LIMIT"),
                doc_link(doc, "[other.pkg.RAW]", "other.pkg.RAW"),
            ],
            ..public_decl("Holder", v2::decl::Kind::StructDef(holder))
        }],
    );
    let source = super::generate_with(&local, &[&other])
        .expect("generation succeeds")
        .rust_source;
    assert!(
        source.contains("See [other.pkg.LIMIT](crate::other::pkg::LIMIT) and `other.pkg.RAW`."),
        "got:\n{source}"
    );
}

/// Through the backend contract, over a model that this test lowers with the
/// other packages itself, a field of a foreign type carries that type's
/// rules. That the build lowers with the other packages is pinned in
/// `crates/ridlc/tests/rust_crate_emit.rs`, by
/// `a_field_of_a_ranged_type_of_another_package_carries_its_rules_in_the_emitted_rust`.
#[test]
fn a_field_of_a_foreign_type_carries_its_rules_through_the_contract() {
    use ridl_ir::codegen::{Backend as _, v1};

    let (local, other) = foreign_link_packages();
    let request = v1::CodegenRequest {
        model: Some(ridl_ir::codegen::lower(&local, &[&other])),
        artifact_base: "veh.common".to_string(),
        ..Default::default()
    };
    let response = crate::Backend.generate(&request);
    assert!(
        response.diagnostics.is_empty(),
        "{:?}",
        response.diagnostics
    );
    let source = response
        .files
        .iter()
        .find_map(|file| match &file.content {
            Some(v1::generated_file::Content::Text(text)) => Some(text.clone()),
            _ => None,
        })
        .expect("the backend writes one text file");
    let field = source
        .split_once("pub struct Holder")
        .map(|(_, rest)| rest)
        .and_then(|rest| rest.split_once("pub speed:"))
        .map(|(doc, _)| doc.rsplit_once("pub thing:").map_or(doc, |(_, doc)| doc))
        .expect("`Holder.speed` is generated");
    assert!(
        field.contains("/// # Rules") && field.contains("/// - range 0.0 ..= 250.0"),
        "the field's rules, got:\n{field}"
    );
}

/// A link to an item whose name a child package's module takes is a code
/// span: the item is reached only through `__ridl_package`, which is
/// `#[doc(hidden)]`, so rustdoc writes no page for it.
#[test]
fn doc_link_to_an_item_a_child_package_hides_is_a_code_span() {
    let child = package("veh.common.gauge", vec![speed_decl()]);
    let doc = "Shown on [gauge], next to [Speed].";
    let local = package(
        "veh.common",
        vec![
            speed_decl(),
            struct_with_field("gauge", "speed", "Speed"),
            v2::Decl {
                doc: doc.to_string(),
                links: vec![
                    doc_link(doc, "[gauge]", "veh.common.gauge"),
                    doc_link(doc, "[Speed]", "veh.common.Speed"),
                ],
                ..struct_with_field("Dial", "speed", "Speed")
            },
        ],
    );
    let source = super::generate_with(&local, &[&child])
        .expect("generation succeeds")
        .rust_source;
    assert!(
        source.contains("Shown on `veh.common.gauge`, next to [Speed]."),
        "got:\n{source}"
    );
    assert!(!source.contains("__ridl_package::gauge)"), "got:\n{source}");
}

/// An enum set bit carries its doc on its constant.
#[test]
fn an_enum_set_bit_carries_its_doc() {
    let mut bits = warning_bits();
    bits[1].doc = "The engine needs a check.".to_string();
    bits[1].since = vec!["0.2".to_string()];
    let source = rust_for(vec![public_decl(
        "Warnings",
        v2::decl::Kind::EnumSetDef(v2::EnumSetDef {
            backing_enum: None,
            bits,
            width: v2::IntWidth::U8 as i32,
            open: false,
        }),
    )]);
    assert!(
        source.contains(
            "    /// The engine needs a check.\n    ///\n    /// Available since 0.2.\n    \
             pub const CHECK_ENGINE: Warnings"
        ),
        "got:\n{source}"
    );
}

/// This crate does not depend on `ridl-core` in its library, and `ridl-rt`
/// does not depend on it at all, so each spells the encoding names itself.
/// This test ties to the table in `ridl-core`: the option key, the
/// `ridl-rt` names, the names `WireEncoding` reads, the no-codec arms of the
/// option parser, and the list of names in the refusal text.
#[test]
fn encoding_names_agree_with_the_manifest_table() {
    use ridl_core::manifest::{ENCODING_NAMES, ENCODINGS_KEY};
    use ridl_ir::codegen::v1::{BackendOption, CodegenRequest};
    use ridl_rt::encoding::{Encoding, FlatBuffers, Podbuf, Proto3};

    assert_eq!(super::ENCODINGS_OPTION, ENCODINGS_KEY);
    assert_eq!(
        [FlatBuffers::NAME, Proto3::NAME, Podbuf::NAME],
        ENCODING_NAMES
    );
    for name in ENCODING_NAMES {
        let parsed = super::WireEncoding::parse(name);
        assert!(
            parsed.is_none_or(|encoding| encoding.name() == name),
            "`{name}` does not round trip through WireEncoding"
        );
    }
    assert_eq!(
        super::WireEncoding::parse("flatbuffers"),
        Some(super::WireEncoding::FlatBuffers)
    );
    assert_eq!(super::WireEncoding::parse("fb"), None);

    let refuse = |value: &str| {
        let request = CodegenRequest {
            options: vec![BackendOption {
                key: ENCODINGS_KEY.to_string(),
                value: value.to_string(),
            }],
            ..Default::default()
        };
        let response = ridl_ir::codegen::Backend::generate(&crate::Backend, &request);
        response.diagnostics[0].message.clone()
    };

    // Every name of the table is accepted or refused for its own reason, never
    // as an unknown name.
    for name in ENCODING_NAMES {
        let message = refuse(name);
        assert!(
            !message.contains("which is not an encoding"),
            "`{name}` is refused as unknown: {message}"
        );
    }

    // A name outside the table is refused as unknown, and that refusal is
    // the text the loop above looks for.
    assert!(refuse("fb").contains("which is not an encoding"));

    // The refusals that list the names list exactly the table, in the form
    // "`a`, `b` and `c`".
    let quoted: Vec<String> = ENCODING_NAMES.iter().map(|n| format!("`{n}`")).collect();
    let (last, rest) = quoted.split_last().unwrap();
    let listed = format!("{} and {last}", rest.join(", "));
    for message in [refuse(""), refuse("bogus")] {
        assert!(message.ends_with(&listed), "got: {message}");
    }
}

#[test]
fn a_simple_foreign_link_keeps_its_explicit_module_path() {
    let (mut local, other) = foreign_link_packages();
    let holder = local
        .decls
        .iter_mut()
        .find(|decl| decl.name == "Holder")
        .unwrap();
    holder.doc = "Foreign [Thing].".to_string();
    holder.links = vec![doc_link(&holder.doc, "[Thing]", "other.pkg.Thing")];
    let source = super::generate_with(&local, &[&other])
        .expect("generation succeeds")
        .rust_source;
    assert!(
        source.contains("Foreign [Thing](crate::other::pkg::Thing)."),
        "{source}"
    );
}

/// The tag length the proto3 codec computes at generation time is the one
/// `ridl_rt::proto3::tag_len` computes at run time, at every width boundary
/// of the shifted field number and at the highest number proto3 admits.
#[test]
fn the_generation_time_tag_length_is_the_runtime_one() {
    for number in [1, 15, 16, 2047, 2048, 262_143, 262_144, 536_870_911] {
        assert_eq!(
            super::codec_proto3::tag_len(number),
            ridl_rt::proto3::tag_len(number),
            "field number {number}"
        );
    }
}

// ---------------------------------------------------------------------------
// The transcode functions.
// ---------------------------------------------------------------------------

mod transcode {
    use super::*;
    use ridl_ir::codegen::v1;

    const BOTH: [WireEncoding; 2] = [WireEncoding::FlatBuffers, WireEncoding::Proto3];

    /// A package with `Speed`, a named scalar both codecs root, and `Holder`,
    /// a struct over it.
    fn model() -> v1::Model {
        let holder = public_decl(
            "Holder",
            v2::decl::Kind::StructDef(v2::StructDef {
                members: vec![field_member(named_field(
                    "speed",
                    1,
                    "Speed",
                    false,
                    init_value(true, None),
                ))],
                fixed_layout: false,
            }),
        );
        ridl_ir::codegen::lower(&package("veh.common", vec![speed_decl(), holder]), &[])
    }

    fn source(model: &v1::Model, encodings: &[WireEncoding], transcode: bool) -> String {
        super::super::generate_pipeline_over(model, encodings, transcode)
            .expect("generation succeeds")
            .rust_source
    }

    /// The text of each `impl <name> {` block, joined.
    fn blocks(source: &str, name: &str) -> String {
        let marker = format!("impl {name} {{");
        source
            .split(&marker)
            .skip(1)
            .map(|rest| rest.split("\nimpl ").next().expect("a block"))
            .collect()
    }

    /// The source with every run of whitespace collapsed to one space.
    fn squeezed(source: &str) -> String {
        source.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn transcode_emits_both_directions() {
        let source = source(&model(), &BOTH, true);
        for name in ["Speed", "Holder"] {
            let block = blocks(&source, name);
            assert!(
                block.contains("fn transcode_flatbuffers_to_proto3<'o>"),
                "{name}"
            );
            assert!(
                block.contains("fn transcode_proto3_to_flatbuffers<'o>"),
                "{name}"
            );
        }
        let squeezed = squeezed(&source);
        assert!(
            squeezed.contains(
                "::ridl_rt::payload::transcode::< Self, ::ridl_rt::encoding::FlatBuffers, \
                 ::ridl_rt::encoding::Proto3, >(bytes, out)"
            ) || squeezed.contains(
                "::ridl_rt::payload::transcode::<Self, ::ridl_rt::encoding::FlatBuffers, \
                 ::ridl_rt::encoding::Proto3>(bytes, out)"
            ),
            "the body calls the reference transcode, got:\n{source}"
        );
        assert!(
            squeezed.contains(
                "-> ::core::result::Result< ::ridl_rt::payload::Ref<'o, Self, \
                 ::ridl_rt::encoding::Proto3>, ::ridl_rt::payload::TranscodeError, >"
            ),
            "the result type is a Ref in the target encoding, got:\n{source}"
        );
        assert!(
            source.contains("[`::ridl_rt::payload::transcode`]"),
            "the doc comment links the reference transcode"
        );
        // One `#[doc]` attribute per line: no doc string holds a newline.
        for line in source.lines().filter(|line| line.contains("#[doc")) {
            assert!(
                line.trim_end().ends_with("\"]") && !line.contains("\\n"),
                "a doc attribute with an embedded newline: {line}"
            );
        }
        assert!(source.contains("Re-encodes a flatbuffers payload as a proto3 payload."));
        assert!(source.contains("Re-encodes a proto3 payload as a flatbuffers payload."));
    }

    #[test]
    fn transcode_skips_a_type_with_one_encoding() {
        // `Holder` is left without a FlatBuffers root, so only the proto3 codec
        // writes a `Payload` implementation for it.
        let mut model = model();
        let holder = model
            .declarations
            .iter()
            .position(|decl| {
                decl.name
                    .as_ref()
                    .is_some_and(|name| name.declared == "Holder")
            })
            .expect("Holder is declared") as u32;
        model
            .flatbuffers
            .as_mut()
            .expect("a lowered model carries the projection")
            .roots
            .retain(|root| root.tuple.is_some() || root.declaration != holder);
        let source = source(&model, &BOTH, true);
        assert!(
            !source.contains("Payload<::ridl_rt::encoding::FlatBuffers> for Holder"),
            "Holder has no FlatBuffers implementation, got:\n{source}"
        );
        assert!(source.contains("Payload<::ridl_rt::encoding::Proto3> for Holder"));
        assert!(
            !blocks(&source, "Holder").contains("transcode_"),
            "got:\n{source}"
        );
        assert!(
            blocks(&source, "Speed").contains("transcode_"),
            "got:\n{source}"
        );
    }

    /// An induced argument struct that only the FlatBuffers codec roots gets
    /// no transcode function. A declaration cannot be built that way at unit
    /// level, but the proto3 root of an induced tuple follows the call's
    /// request size, so removing that size leaves the tuple FlatBuffers-only.
    #[test]
    fn transcode_skips_an_induced_tuple_with_one_encoding() {
        let path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/transcode.ridl");
        let text = std::fs::read_to_string(&path).expect("read the fixture");
        let output = ridlc::compile(&path.display().to_string(), &text);
        let mut model = ridl_ir::codegen::lower(&output.package, &[]);
        let with_both = source(&model, &BOTH, true);
        assert!(
            blocks(&with_both, "GaugeSetParams").contains("transcode_"),
            "the induced tuple has both roots first, got:\n{with_both}"
        );
        let mut cleared = false;
        for interface in &mut model.interfaces {
            for slot in &mut interface.slots {
                if let Some(v1::interaction_slot::Occupant::Interaction(interaction)) =
                    slot.occupant.as_mut()
                    && let Some(v1::interaction::Shape::Command(command)) =
                        interaction.shape.as_mut()
                {
                    command
                        .request_sizes
                        .as_mut()
                        .expect("sizes are written")
                        .proto3 = None;
                    cleared = true;
                }
            }
        }
        assert!(cleared, "the Gauge command was found");
        let source = source(&model, &BOTH, true);
        assert!(
            source.contains("Payload<::ridl_rt::encoding::FlatBuffers> for GaugeSetParams"),
            "got:\n{source}"
        );
        assert!(
            !source.contains("Payload<::ridl_rt::encoding::Proto3> for GaugeSetParams"),
            "got:\n{source}"
        );
        assert!(
            !blocks(&source, "GaugeSetParams").contains("transcode_"),
            "got:\n{source}"
        );
    }

    #[test]
    fn transcode_of_a_deprecated_type_allows_deprecated() {
        // The impl block names the deprecated type, so without the allow the
        // consumer's build draws the `deprecated` lint on generated code.
        let deprecated = ridl_ir::codegen::lower(
            &package(
                "veh.common",
                vec![v2::Decl {
                    deprecated: Some("use Velocity".to_string()),
                    ..speed_decl()
                }],
            ),
            &[],
        );
        let source = source(&deprecated, &BOTH, true);
        // The impl block that holds the transcode functions, not the codec's
        // own inherent impl of the same type.
        let squeezed = squeezed(&source);
        let function = squeezed
            .find("fn transcode_")
            .expect("a transcode function is emitted");
        let head = &squeezed[..squeezed[..function].rfind("impl Speed {").expect("an impl")];
        assert!(
            head.trim_end().ends_with("#[allow(deprecated)]"),
            "the transcode impl allows the lint, got:\n{source}"
        );
    }

    #[test]
    fn transcode_off_emits_nothing() {
        let source = source(&model(), &BOTH, false);
        assert!(!source.contains("transcode_"), "got:\n{source}");
    }

    #[test]
    fn transcode_with_one_encoding_emits_nothing() {
        for encodings in [
            &[WireEncoding::FlatBuffers][..],
            &[WireEncoding::Proto3][..],
            &[][..],
        ] {
            let source = source(&model(), encodings, true);
            assert!(!source.contains("transcode_"), "{encodings:?}:\n{source}");
        }
    }

    #[test]
    fn the_contract_reads_the_transcode_option() {
        let respond = |value: &str| {
            let request = v1::CodegenRequest {
                model: Some(model()),
                options: vec![
                    v1::BackendOption {
                        key: super::super::ENCODINGS_OPTION.to_string(),
                        value: "flatbuffers,proto3".to_string(),
                    },
                    v1::BackendOption {
                        key: super::super::TRANSCODE_OPTION.to_string(),
                        value: value.to_string(),
                    },
                ],
                artifact_base: "veh.common".to_string(),
                ..Default::default()
            };
            ridl_ir::codegen::Backend::generate(&crate::Backend, &request)
        };
        let text = |response: &v1::CodegenResponse| {
            response
                .files
                .iter()
                .find_map(|file| match &file.content {
                    Some(v1::generated_file::Content::Text(text)) => Some(text.clone()),
                    _ => None,
                })
                .expect("one text file")
        };
        let on = respond("true");
        assert!(on.diagnostics.is_empty(), "{:?}", on.diagnostics);
        assert!(text(&on).contains("fn transcode_proto3_to_flatbuffers"));
        let off = respond("false");
        assert!(off.diagnostics.is_empty(), "{:?}", off.diagnostics);
        assert!(!text(&off).contains("transcode_"));
    }

    #[test]
    fn transcode_option_value_not_boolean_is_refused() {
        let request = v1::CodegenRequest {
            model: Some(model()),
            options: vec![v1::BackendOption {
                key: super::super::TRANSCODE_OPTION.to_string(),
                value: "yes".to_string(),
            }],
            artifact_base: "veh.common".to_string(),
            ..Default::default()
        };
        let response = ridl_ir::codegen::Backend::generate(&crate::Backend, &request);
        assert!(response.files.is_empty());
        assert_eq!(response.diagnostics.len(), 1);
        assert!(
            response.diagnostics[0]
                .message
                .contains("`transcode` is `yes`; the value is `true` or `false`"),
            "got: {}",
            response.diagnostics[0].message
        );
    }
}

// ---------------------------------------------------------------------------
// Doc comment rendering.
// ---------------------------------------------------------------------------

/// A doc string that holds a line break renders as one `///` line per line of
/// text, never as one `/** */` block, and a blank line of the text renders as
/// a bare `///`.
#[test]
fn multi_line_doc_renders_as_line_comments() {
    let text = "First paragraph.\n\nSecond paragraph,\n    indented.";
    let items = vec![quote::quote! {
        #[doc = #text]
        pub struct Item;
    }];
    let source = super::render(items).unwrap().rust_source;
    assert!(!source.contains("/**"), "got:\n{source}");
    assert!(
        source.contains(
            "/// First paragraph.\n///\n/// Second paragraph,\n///     indented.\npub struct Item;"
        ),
        "got:\n{source}"
    );
}

/// A doc string with no line break is left as it is.
#[test]
fn single_line_doc_is_unchanged() {
    let items = vec![quote::quote! {
        #[doc = " One line."]
        pub struct Item;
    }];
    let source = super::render(items).unwrap().rust_source;
    assert!(
        source.contains("/// One line.\npub struct Item;"),
        "got:\n{source}"
    );
}

/// The doc attributes nested in an item, here on a method of an `impl`, are
/// split too.
#[test]
fn nested_multi_line_doc_renders_as_line_comments() {
    let text = "a\nb";
    let items = vec![quote::quote! {
        pub struct Item;
        impl Item {
            #[doc = #text]
            pub fn method(&self) {}
        }
    }];
    let source = super::render(items).unwrap().rust_source;
    assert!(!source.contains("/**"), "got:\n{source}");
    assert!(source.contains("/// a\n    /// b\n"), "got:\n{source}");
}

/// A doc inside parentheses, here on a tuple-struct field, is split too, and
/// an attribute that is not `doc` keeps its string as it is.
#[test]
fn doc_in_parentheses_is_split_and_other_attributes_are_kept() {
    let text = "a\nb";
    let items = vec![quote::quote! {
        #[foo = #text]
        pub struct Item(#[doc = #text] pub u8);
    }];
    let source = super::render(items).unwrap().rust_source;
    assert!(!source.contains("/**"), "got:\n{source}");
    assert!(source.contains("/// a\n    /// b\n"), "got:\n{source}");
    assert!(source.contains("#[foo = \"a\\nb\"]"), "got:\n{source}");
}

#[test]
fn the_proto3_codec_refuses_enum_values_outside_int32() {
    // Source admits retired int64 values; live values outside int32 require hand-built IR.
    for value in [-2147483649_i64, 2147483648] {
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
            let error = generate_pipeline(&package, &[WireEncoding::Proto3], false, &[])
                .expect_err("outside int32 must be refused");
            assert!(
                error
                    .message
                    .contains("outside int32, which the proto backend refuses"),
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

#[test]
fn match_clauses_emit_two_whole_value_regexes_in_order() {
    use ridl_ir::codegen::v1;
    let sc = v1::Scalar {
        class: v1::ScalarClass::String as i32,
        constraint: Some(v1::Constraint {
            matches: vec![
                v1::Match {
                    pattern: Some("[0-9]+".into()),
                    pattern_const: None,
                },
                v1::Match {
                    pattern: Some("second".into()),
                    pattern_const: None,
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let tokens = super::constraint_checks(&sc, "Code", quote::quote! { value }).to_string();
    assert_eq!(tokens.matches("Regex :: new").count(), 2, "{tokens}");
    assert!(
        tokens.contains(r#"Regex :: new ("\\A(?:[0-9]+)\\z")"#),
        "{tokens}"
    );
    assert!(tokens.find("[0-9]+").unwrap() < tokens.find("second").unwrap());
    assert!(
        tokens.contains(r#"Regex :: new ("\\A(?:second)\\z")"#),
        "{tokens}"
    );
}

#[test]
#[allow(deprecated)]
fn match_clauses_legacy_model_emits_the_original_search() {
    use ridl_ir::codegen::v1;
    let sc = v1::Scalar {
        class: v1::ScalarClass::String as i32,
        constraint: Some(v1::Constraint {
            pattern: Some("a.b".into()),
            ..Default::default()
        }),
        ..Default::default()
    };
    let tokens = super::constraint_checks(&sc, "Code", quote::quote! { value }).to_string();
    assert_eq!(
        tokens.matches("Regex :: new (\"a.b\")").count(),
        1,
        "{tokens}"
    );
    assert!(tokens.contains("PATTERN . is_match (value)"), "{tokens}");
}

/// A member whose type lives in another package of the build is judged
/// through that package. `px.a.Big` is over the FlatBuffers ceiling on its
/// own, so a struct of `px.b` that holds it has no finite bound, and the
/// build fails as it does for the same shape in one package.
#[test]
fn a_cross_package_member_over_the_ceiling_is_refused_like_a_local_one() {
    let foreign = package(
        "px.a",
        vec![public_decl(
            "Big",
            v2::decl::Kind::StructDef(v2::StructDef {
                members: vec![field_member(shaped_field(
                    "readings",
                    1,
                    v2::field_type::Kind::Array(Box::new(v2::ArrayType {
                        element: Some(Box::new(v2::FieldType {
                            optional: false,
                            kind: Some(v2::field_type::Kind::Primitive(
                                v2::PrimitiveType::Boolean as i32,
                            )),
                        })),
                        min: 0,
                        // Over `fb_projection::MAX_ENCODABLE` at one byte an element.
                        max: 1 << 40,
                    })),
                ))],
                fixed_layout: false,
            }),
        )],
    );
    let local = package(
        "px.b",
        vec![struct_with_field("Holder", "from", "px.a.Big")],
    );
    let err = generate_pipeline(&local, &[WireEncoding::FlatBuffers], false, &[&foreign])
        .expect_err("a member over the ceiling must fail the build, not withhold the codec");
    assert_eq!(
        err.message, "`px.b.Holder.from` has no finite FlatBuffers bound",
        "the member from the other package is the named cause"
    );
}

/// A constant typed by a named scalar of another package is emitted with the
/// foreign type's path and constructor. Two foreign scalars are declared, and
/// the constant names the second one, so a lookup that always takes the first
/// foreign declaration would render the wrong backing.
#[test]
fn a_constant_typed_by_a_scalar_of_another_package_is_emitted() {
    let other = package(
        "other.pkg",
        vec![
            public_decl(
                "Flag",
                primitive_type(
                    v2::PrimitiveType::Boolean,
                    init_value(true, Some("false")),
                    None,
                ),
            ),
            speed_decl(),
        ],
    );
    let local = package(
        "veh.common",
        vec![
            const_decl("ON", "other.pkg.Flag", "true"),
            const_decl("LIMIT", "other.pkg.Speed", "50.5"),
        ],
    );
    let source = generate_pipeline(&local, &[], false, &[&other])
        .expect("the package generates against the build")
        .rust_source;
    let flat: String = source.split_whitespace().collect();
    assert!(
        flat.contains(
            "pubconstLIMIT:crate::other::pkg::Speed=crate::other::pkg::Speed::new_unchecked(50.5"
        ),
        "got:\n{source}"
    );
    assert!(
        flat.contains("pubconstON:crate::other::pkg::Flag=crate::other::pkg::Flag::new(true);"),
        "got:\n{source}"
    );
}

/// Without the package that declares the scalar, the same constant is not
/// emitted: the lowering cannot resolve its type, so it is `Unresolved`. A doc
/// link to it stays a code span rather than a path to a missing item.
#[test]
fn a_constant_typed_by_a_scalar_of_a_package_not_given_is_not_emitted() {
    let doc = "See [LIMIT].";
    let local = package(
        "veh.common",
        vec![
            const_decl("LIMIT", "other.pkg.Speed", "50.5"),
            v2::Decl {
                doc: doc.to_string(),
                links: vec![doc_link(doc, "[LIMIT]", "veh.common.LIMIT")],
                ..struct_with_field("Holder", "level", "u8")
            },
        ],
    );
    let source = generate_pipeline(&local, &[], false, &[])
        .expect("the package generates")
        .rust_source;
    assert!(!source.contains("const LIMIT"), "got:\n{source}");
    assert!(source.contains("See `veh.common.LIMIT`."), "got:\n{source}");
}

/// A constant whose scalar's package is not given is not emitted, even when
/// the model holds a foreign declaration at index 0. The lowering builds such
/// a reference with index 0, and only the lowering's `resolved` guard keeps
/// it from being typed by that unrelated declaration.
#[test]
fn a_constant_of_a_package_not_given_is_not_typed_by_another_foreign_declaration() {
    let third = package(
        "third.pkg",
        vec![public_decl(
            "Flag",
            primitive_type(
                v2::PrimitiveType::Boolean,
                init_value(true, Some("false")),
                None,
            ),
        )],
    );
    let local = package(
        "veh.common",
        vec![
            const_decl("ON", "third.pkg.Flag", "true"),
            const_decl("LIMIT", "other.pkg.Speed", "50.5"),
        ],
    );
    let source = generate_pipeline(&local, &[], false, &[&third])
        .expect("the package generates against the build")
        .rust_source;
    let flat: String = source.split_whitespace().collect();
    assert!(
        flat.contains("pubconstON:crate::third::pkg::Flag="),
        "got:\n{source}"
    );
    assert!(!source.contains("const LIMIT"), "got:\n{source}");
}

/// A model whose inline service shape does not carry its name is refused with
/// the malformed-model error, not turned into a skip note: the walk builds
/// the descriptors of the shape, and `skipped_interface_note` reads the name
/// through `shape_name` again, so the error propagates from there.
#[test]
fn a_service_without_declared_spellings_refuses_the_pipeline() {
    let package = v2::Package {
        name: "veh.cluster".to_owned(),
        services: vec![v2::Service {
            name: "veh.cluster.HvacCabin".to_owned(),
            shapes: vec![v2::ServiceShape {
                kind: Some(v2::service_shape::Kind::Inline(v2::Interface::default())),
            }],
            ..Default::default()
        }],
        ..Default::default()
    };
    let mut model = ridl_ir::codegen::lower(&package, &[]);
    assert!(
        super::generate_pipeline_over(&model, &[super::WireEncoding::FlatBuffers], false).is_ok(),
        "the lowered model is accepted"
    );
    model.services[0].declared = None;
    let err = super::generate_pipeline_over(&model, &[super::WireEncoding::FlatBuffers], false)
        .expect_err("a service with no declared spellings must refuse the model");
    assert_eq!(
        err.message, "malformed codegen model: an interface shape has no `declared` spelling",
        "got: {}",
        err.message
    );
}

#[test]
fn naming_predicates_match_compiler() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("names.rs");
    let mut declarations = String::new();
    let mut expected = Vec::new();
    for name in [
        "kind",
        "my_struct",
        "UPPER_T",
        "UPPER",
        "Abc",
        "A_b",
        "A1_2",
        "A_1",
        "_Abc",
        "Abc_",
        "A__B",
        "aB",
        "maxSpeed",
        "Max_Speed",
        "MAX",
        "MAX_1",
        "A1__2",
        "r#type",
        "r#Selfish",
        "AB",
        "ABC",
        "AB1",
        "A_BC",
        "d_e",
        "d__e",
        "h__",
        "__h",
        "r#move",
    ] {
        for (lint, declaration, predicted) in [
            (
                "non_camel_case_types",
                format!("pub struct {name};"),
                super::non_camel_case_types(name),
            ),
            (
                "non_upper_case_globals",
                format!("pub const {name}: i32 = 0;"),
                super::non_upper_case_globals(name),
            ),
            (
                "clippy::upper_case_acronyms",
                format!("pub(crate) struct {name};"),
                super::upper_case_acronyms(name),
            ),
            (
                "non_snake_case",
                format!("pub fn {name}() {{}}"),
                super::non_snake_case(name),
            ),
        ] {
            let line = expected.len() + 1;
            // Each declaration has its own module and source line.
            declarations.push_str(&format!("pub mod m{line} {{ {declaration} }}\n"));
            expected.push((name, lint, predicted, line));
        }
    }
    std::fs::write(&source, declarations).unwrap();
    let output = std::process::Command::new("clippy-driver")
        .current_dir(dir.path())
        .args([
            "--crate-type=lib",
            "--emit=metadata",
            "--error-format=json",
            "-A",
            "dead_code",
            "-W",
            "non_camel_case_types",
            "-W",
            "non_upper_case_globals",
            "-W",
            "clippy::upper_case_acronyms",
            "-W",
            "non_snake_case",
        ])
        .arg(&source)
        .output()
        .unwrap();
    let diagnostics = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{diagnostics}");
    for (name, lint, predicted, line) in expected {
        let reported = diagnostics.lines().any(|diagnostic| {
            diagnostic.contains(&format!(r#""code":"{lint}""#))
                && diagnostic.contains(&format!(r#""line_start":{line},"#))
        });
        assert_eq!(predicted, reported, "{name}: {lint}: {diagnostics}");
    }
}

// This test uses the half of the crate that builds a descriptor, which the
// `std` feature carries.
#![cfg(feature = "std")]

//! Spec D-4: what the catalog descriptor contains, checked through `verify`.

use ridl_descriptor::lower::LowerError;
use ridl_descriptor::{
    CatalogRef, Encoding, InterfaceRef, Kind, MaxSizeRef, MemberRef, SCHEMA_VERSION, SizeStateTag,
    StreamForm, UnboundedCause, lower, lower_with_history, verify,
};
use ridl_ir::catalog_hash::CompatibleHashes;
use ridl_ir::projection::flatbuffers::{Packages, max_size};
use ridl_ir::projection::podbuf;
use ridl_ir::v2::{
    ArrayType, Backing, CommandDef, Constraint, Decl, EventDef, Field, FieldType, FixedDef,
    IntWidth, Interface, MapType, NestedInstance, NestedMember, Package, Param, PrimitiveType,
    QueryDef, Reserved, RetiredInterface, ReturnType, Service, ServiceShape, SignalDef, StreamType,
    StructDef, StructMember, Timing, TimingMode, TupleField, TupleType, TypeDef, backing, decl,
    field_type, return_type, service_shape, stream_type, struct_member, type_def, unit_of,
};

/// Lowers the unit of `package` when `package` is its only member.
fn lower_one(package: &Package) -> Result<Vec<u8>, LowerError> {
    lower(unit_of(package), &[package], &[])
}

#[test]
fn a_declaration_without_a_kind_is_an_internal_error() {
    let package = Package {
        name: "u".to_owned(),
        interfaces: vec![Interface {
            name: "Vehicle".to_owned(),
            number: 1,
            interactions: vec![Decl {
                name: "missing".to_owned(),
                ordinal: 1,
                kind: None,
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    };
    let expected = LowerError::MissingKind {
        interface: "Vehicle".to_owned(),
        declaration: "missing".to_owned(),
    };
    assert_eq!(lower_one(&package), Err(expected.clone()));
    assert_eq!(
        expected.to_string(),
        "internal error: declaration `missing` of interface `Vehicle` has no kind"
    );
}

#[test]
fn the_compatible_catalogs_are_written_in_order() {
    let package = Package {
        name: "u".to_owned(),
        ..Default::default()
    };
    // A descending list, so sorting it would fail the test.
    let bytes = lower(unit_of(&package), &[&package], &[[2; 32], [1; 32]]).unwrap();
    let catalog = verify(&bytes).unwrap();
    let listed: Vec<Vec<u8>> = catalog
        .compatible()
        .unwrap()
        .unwrap()
        .iter()
        .map(|entry| entry.unwrap().hash().unwrap().to_vec())
        .collect();
    assert_eq!(listed, vec![vec![2; 32], vec![1; 32]]);
}

/// An interface row: its number, its hash and its earlier hashes.
type HistoryRow = (u32, Option<Vec<u8>>, Option<Vec<Vec<u8>>>);

/// The earlier hashes of each interface are written in order on its own row
/// only, and move neither hash. Without them the file is what `lower` writes.
#[test]
fn the_earlier_interface_hashes_are_written_on_their_row_and_not_hashed() {
    let interface = |name: &str, number: u32| Interface {
        name: name.to_owned(),
        number,
        ..Default::default()
    };
    let nested = Decl {
        name: "inner".to_owned(),
        ordinal: 1,
        kind: Some(decl::Kind::NestedMember(NestedMember {
            interface_ref: "Inner".to_owned(),
            instances: vec![NestedInstance {
                number: 9,
                ..Default::default()
            }],
            ..Default::default()
        })),
        ..Default::default()
    };
    let mut outer = interface("Outer", 2);
    outer.interactions = vec![nested];
    let package = Package {
        name: "u".to_owned(),
        interfaces: vec![outer, interface("Inner", 4)],
        ..Default::default()
    };
    let earlier = CompatibleHashes {
        catalogs: vec![[5; 32]],
        // A nested instance has no history, even under a number with one.
        interfaces: [(4, vec![[3; 32], [2; 32]]), (2, vec![]), (9, vec![[1; 32]])].into(),
    };
    let listed = lower_with_history("u", &[&package], &earlier).unwrap();
    let plain = lower("u", &[&package], &[[5; 32]]).unwrap();
    let rows = |bytes: &[u8]| -> Vec<HistoryRow> {
        let catalog = verify(bytes).unwrap();
        let rows = catalog.interfaces().unwrap();
        rows.iter()
            .map(|row| {
                let row = row.unwrap();
                let earlier = row.compatible().unwrap().map(|earlier| {
                    let hashes = earlier.iter();
                    hashes
                        .map(|entry| entry.unwrap().hash().unwrap().to_vec())
                        .collect()
                });
                let hash = row.hash().unwrap().map(<[u8]>::to_vec);
                (row.number().unwrap(), hash, earlier)
            })
            .collect()
    };
    let (with, without) = (rows(&listed), rows(&plain));
    let lists: Vec<_> = with.iter().map(|row| (row.0, row.2.clone())).collect();
    assert_eq!(
        lists,
        [
            (2, None),
            (4, Some(vec![vec![3; 32], vec![2; 32]])),
            (9, None)
        ]
    );
    for (a, b) in with.iter().zip(&without) {
        assert_eq!((a.0, &a.1), (b.0, &b.1), "the interface hash");
        assert_eq!(b.2, None);
    }
    assert_eq!(
        verify(&listed).unwrap().hash().unwrap(),
        verify(&plain).unwrap().hash().unwrap()
    );
    let catalogs = CompatibleHashes::of_catalogs(&[[5; 32]]);
    assert_eq!(
        lower_with_history("u", &[&package], &catalogs).unwrap(),
        plain
    );
}

#[test]
fn an_empty_list_is_written_as_an_empty_vector() {
    let package = Package {
        name: "u".to_owned(),
        ..Default::default()
    };
    let bytes = lower_one(&package).unwrap();
    let catalog = verify(&bytes).unwrap();
    assert_eq!(catalog.compatible().unwrap().unwrap().len(), 0);
}

fn i16_def() -> TypeDef {
    TypeDef {
        backing: Some(Backing {
            kind: Some(backing::Kind::Primitive(PrimitiveType::Integer as i32)),
        }),
        width: Some(type_def::Width::IntWidth(IntWidth::I16 as i32)),
        ..Default::default()
    }
}

fn named(name: &str) -> FieldType {
    FieldType {
        optional: false,
        kind: Some(field_type::Kind::Named(name.to_owned())),
    }
}

/// A `Range` timing with the given bounds, in microseconds.
fn range(min_us: Option<&str>, max_us: Option<&str>) -> Timing {
    Timing {
        mode: TimingMode::Range as i32,
        min_us: min_us.map(str::to_owned),
        max_us: max_us.map(str::to_owned),
        default_applied: false,
    }
}

fn interaction(name: &str, ordinal: u32, kind: decl::Kind) -> Decl {
    Decl {
        name: name.to_owned(),
        ordinal,
        kind: Some(kind),
        ..Default::default()
    }
}

/// Coord = integer i16; Point { x: Coord, y: Coord }; interface Vehicle,
/// locked (not provisional), with one member of every kind and one reserved
/// slot. The event, the command and the query `nearest` declare a `Range`
/// timing, so every kind that carries timing carries one here.
fn package() -> Package {
    let field = |name: &str, ordinal: u32| StructMember {
        member: Some(struct_member::Member::Field(Box::new(Field {
            name: name.to_owned(),
            ordinal,
            r#type: Some(named("Coord")),
            ..Default::default()
        }))),
    };
    Package {
        name: "veh.cluster".to_owned(),
        decls: vec![
            Decl {
                name: "Coord".to_owned(),
                kind: Some(decl::Kind::TypeDef(i16_def())),
                ..Default::default()
            },
            Decl {
                name: "Point".to_owned(),
                kind: Some(decl::Kind::StructDef(StructDef {
                    members: vec![field("x", 1), field("y", 2)],
                    fixed_layout: false,
                })),
                ..Default::default()
            },
        ],
        interfaces: vec![Interface {
            name: "Vehicle".to_owned(),
            number: 1,
            provisional: false,
            interactions: vec![
                interaction(
                    "position",
                    1,
                    decl::Kind::SignalDef(SignalDef {
                        payload: "Point".to_owned(),
                        timing: Some(Timing {
                            mode: TimingMode::StrictPeriodic as i32,
                            min_us: Some("100000".to_owned()),
                            max_us: None,
                            default_applied: false,
                        }),
                        ..Default::default()
                    }),
                ),
                interaction(
                    "doorOpened",
                    2,
                    decl::Kind::EventDef(EventDef {
                        payload: "Point".to_owned(),
                        timing: Some(range(Some("100000"), Some("1000000"))),
                        family: ridl_ir::v2::Family::Dispatch as i32,
                    }),
                ),
                interaction(
                    "moveTo",
                    3,
                    decl::Kind::CommandDef(CommandDef {
                        params: vec![Param {
                            name: "to".to_owned(),
                            r#type: Some(named("Point")),
                            ..Default::default()
                        }],
                        timing: Some(range(None, Some("50000"))),
                        ..Default::default()
                    }),
                ),
                interaction(
                    "nearest",
                    4,
                    decl::Kind::QueryDef(QueryDef {
                        params: vec![Param {
                            name: "from".to_owned(),
                            r#type: Some(named("Point")),
                            ..Default::default()
                        }],
                        return_type: Some(ReturnType {
                            kind: Some(return_type::Kind::Value(named("Point"))),
                        }),
                        timing: Some(range(Some("20000"), Some("200000"))),
                        ..Default::default()
                    }),
                ),
                interaction(
                    "legacyWheelPhase",
                    5,
                    decl::Kind::ReservedSlot(Reserved {
                        ordinal: 5,
                        ..Default::default()
                    }),
                ),
                interaction(
                    "vin",
                    6,
                    decl::Kind::FixedDef(FixedDef {
                        payload: Some(named("Coord")),
                    }),
                ),
                interaction(
                    "trace",
                    7,
                    decl::Kind::QueryDef(QueryDef {
                        params: vec![],
                        return_type: Some(ReturnType {
                            kind: Some(return_type::Kind::Value(FieldType {
                                optional: false,
                                kind: Some(field_type::Kind::Stream(StreamType {
                                    element: Some(stream_type::Element::Named("Point".to_owned())),
                                })),
                            })),
                        }),
                        ..Default::default()
                    }),
                ),
                interaction(
                    "moveBoth",
                    8,
                    decl::Kind::CommandDef(CommandDef {
                        params: vec![
                            Param {
                                name: "a".to_owned(),
                                r#type: Some(named("Point")),
                                ..Default::default()
                            },
                            Param {
                                name: "b".to_owned(),
                                r#type: Some(named("Point")),
                                ..Default::default()
                            },
                        ],
                        ..Default::default()
                    }),
                ),
                interaction(
                    "tryNearest",
                    9,
                    decl::Kind::QueryDef(QueryDef {
                        params: vec![Param {
                            name: "from".to_owned(),
                            r#type: Some(named("Point")),
                            ..Default::default()
                        }],
                        return_type: Some(ReturnType {
                            kind: Some(return_type::Kind::Fallible(ridl_ir::v2::FallibleType {
                                ok: "Point".to_owned(),
                                err: "Coord".to_owned(),
                            })),
                        }),
                        ..Default::default()
                    }),
                ),
            ],
            ..Default::default()
        }],
        ..Default::default()
    }
}

/// The FlatBuffers bound the projection gives `Point`, which the descriptor
/// must advertise unchanged (Task 7).
fn point_fb_bound(package: &Package) -> u32 {
    let decl = package.decls.iter().find(|d| d.name == "Point").unwrap();
    u32::try_from(
        max_size(
            Packages {
                package,
                others: &[],
            },
            decl,
        )
        .unwrap(),
    )
    .unwrap()
}

/// The podbuf bound of `Point`, from the podbuf projection.
fn point_podbuf_bound(package: &Package) -> u32 {
    let decl = package.decls.iter().find(|d| d.name == "Point").unwrap();
    u32::try_from(
        podbuf::max_size(
            Packages {
                package,
                others: &[],
            },
            decl,
        )
        .unwrap(),
    )
    .unwrap()
}

#[test]
fn the_descriptor_carries_every_member_of_every_kind() {
    let bytes = lower_one(&package()).unwrap();
    let catalog = verify(&bytes).expect("the lowering writes a valid descriptor");
    assert_eq!(catalog.version().unwrap(), SCHEMA_VERSION);
    assert_eq!(catalog.name().unwrap(), "veh.cluster");
    assert_eq!(catalog.hash().unwrap().len(), 32);
    assert_eq!(catalog.toolchain().unwrap(), env!("CARGO_PKG_VERSION"));
    assert_eq!(catalog.retired().unwrap().len(), 0);

    let interface = vehicle(catalog);
    assert_eq!(interface.name().unwrap(), "Vehicle");
    assert_eq!(interface.number().unwrap(), 1);
    // The fixture's interface is locked; the inline shape in
    // `an_inline_service_shape_is_an_interface_under_the_service_name` is
    // provisional, so each value of the flag is read back once.
    assert!(!interface.provisional().unwrap());
    assert_eq!(
        interface
            .reserved_ordinals()
            .unwrap()
            .iter()
            .collect::<Vec<u32>>(),
        vec![5]
    );

    let members = interface.members().unwrap();
    let summary: Vec<(String, u32, Kind, Vec<String>)> = members
        .iter()
        .map(|m| {
            let m = m.unwrap();
            let roles = m
                .payloads()
                .unwrap()
                .iter()
                .map(|p| p.unwrap().role().unwrap().to_owned())
                .collect();
            (
                m.name().unwrap().to_owned(),
                m.ordinal().unwrap(),
                m.kind().unwrap(),
                roles,
            )
        })
        .collect();
    assert_eq!(
        summary,
        vec![
            (
                "position".to_owned(),
                1,
                Kind::Signal,
                vec!["value".to_owned()]
            ),
            (
                "doorOpened".to_owned(),
                2,
                Kind::Event,
                vec!["occurrence".to_owned()]
            ),
            (
                "moveTo".to_owned(),
                3,
                Kind::Command,
                vec!["request".to_owned()]
            ),
            (
                "nearest".to_owned(),
                4,
                Kind::Query,
                vec!["request".to_owned(), "response".to_owned()]
            ),
            ("vin".to_owned(), 6, Kind::Fixed, vec!["value".to_owned()]),
            (
                "trace".to_owned(),
                7,
                Kind::Query,
                vec!["request".to_owned(), "response".to_owned()]
            ),
            (
                "moveBoth".to_owned(),
                8,
                Kind::Command,
                vec!["request".to_owned()]
            ),
            (
                "tryNearest".to_owned(),
                9,
                Kind::Query,
                vec!["request".to_owned(), "response".to_owned()]
            ),
        ]
    );
}

/// The descriptor's first interface: `Vehicle` in most fixtures here.
fn vehicle(catalog: CatalogRef<'_>) -> InterfaceRef<'_> {
    catalog.interfaces().unwrap().get(0).unwrap().unwrap()
}

/// The whole of every row of one payload: (encoding, state, bytes, cause).
/// Every field the schema carries, so a row that changed any one of them
/// fails the assertion.
fn rows(
    payload: ridl_descriptor::PayloadRef<'_>,
) -> Vec<(Encoding, SizeStateTag, u32, UnboundedCause)> {
    payload
        .max_sizes()
        .unwrap()
        .iter()
        .map(|s| {
            let s = s.unwrap();
            (
                s.encoding().unwrap(),
                s.state().unwrap(),
                s.bytes().unwrap(),
                s.cause().unwrap(),
            )
        })
        .collect()
}

#[test]
fn a_named_type_payload_has_a_row_per_sized_encoding() {
    let package = package();
    let bytes = lower_one(&package).unwrap();
    let catalog = verify(&bytes).unwrap();
    let position = vehicle(catalog).members().unwrap().get(0).unwrap().unwrap();
    let payload = position.payloads().unwrap().get(0).unwrap().unwrap();
    assert_eq!(payload.type_name().unwrap(), "Point");
    assert_eq!(
        rows(payload),
        vec![
            // ADR-0017: i16 projects to sint32, at most 5 bytes; (1-byte tag + 5) x 2 fields = 12.
            (
                Encoding::Proto3,
                SizeStateTag::Bounded,
                12,
                UnboundedCause::Unspecified
            ),
            (
                Encoding::FlatBuffers,
                SizeStateTag::Bounded,
                point_fb_bound(&package),
                UnboundedCause::Unspecified
            ),
            (
                Encoding::Podbuf,
                SizeStateTag::Bounded,
                point_podbuf_bound(&package),
                UnboundedCause::Unspecified
            ),
        ]
    );
}

#[test]
fn a_request_of_one_named_parameter_is_sized_and_of_several_is_absent() {
    let package = package();
    let bytes = lower_one(&package).unwrap();
    let catalog = verify(&bytes).unwrap();
    let members = vehicle(catalog).members().unwrap();
    let move_to = members
        .get(2)
        .unwrap()
        .unwrap()
        .payloads()
        .unwrap()
        .get(0)
        .unwrap()
        .unwrap();
    assert_eq!(move_to.type_name().unwrap(), "Point");
    // Which encodings and which byte counts, not how many rows: the request
    // of one named parameter carries that type's own two rows.
    assert_eq!(
        rows(move_to),
        vec![
            (
                Encoding::Proto3,
                SizeStateTag::Bounded,
                12,
                UnboundedCause::Unspecified
            ),
            (
                Encoding::FlatBuffers,
                SizeStateTag::Bounded,
                point_fb_bound(&package),
                UnboundedCause::Unspecified
            ),
            (
                Encoding::Podbuf,
                SizeStateTag::Bounded,
                point_podbuf_bound(&package),
                UnboundedCause::Unspecified
            ),
        ]
    );
    let move_both = members
        .get(6)
        .unwrap()
        .unwrap()
        .payloads()
        .unwrap()
        .get(0)
        .unwrap()
        .unwrap();
    assert_eq!(move_both.type_name().unwrap(), "(a: Point, b: Point)");
    assert!(
        rows(move_both).is_empty(),
        "several parameters: `docs/design/catalog-descriptor.md`"
    );
}

#[test]
fn a_fallible_reply_is_absent() {
    let bytes = lower_one(&package()).unwrap();
    let catalog = verify(&bytes).unwrap();
    let members = vehicle(catalog).members().unwrap();
    let reply = members
        .get(7)
        .unwrap()
        .unwrap()
        .payloads()
        .unwrap()
        .get(1)
        .unwrap()
        .unwrap();
    assert_eq!(reply.type_name().unwrap(), "Point | Coord");
    assert!(
        rows(reply).is_empty(),
        "an inline `T | E`: `docs/design/catalog-descriptor.md`"
    );
}

/// `Open { text: string }` with no length bound on the string, behind the one
/// event of one interface. The FlatBuffers projection cannot bound that
/// member, so this is the package that reaches the lowering's unbounded arm.
fn unbounded_payload_package() -> Package {
    Package {
        name: "veh.open".to_owned(),
        decls: vec![Decl {
            name: "Open".to_owned(),
            kind: Some(decl::Kind::StructDef(StructDef {
                members: vec![StructMember {
                    member: Some(struct_member::Member::Field(Box::new(Field {
                        name: "text".to_owned(),
                        ordinal: 1,
                        r#type: Some(FieldType {
                            optional: false,
                            kind: Some(field_type::Kind::Primitive(PrimitiveType::String as i32)),
                        }),
                        ..Default::default()
                    }))),
                }],
                fixed_layout: false,
            })),
            ..Default::default()
        }],
        interfaces: vec![Interface {
            name: "Opener".to_owned(),
            number: 1,
            provisional: false,
            interactions: vec![interaction(
                "opened",
                1,
                decl::Kind::EventDef(EventDef {
                    payload: "Open".to_owned(),
                    timing: None,
                    family: ridl_ir::v2::Family::Dispatch as i32,
                }),
            )],
            ..Default::default()
        }],
        ..Default::default()
    }
}

#[test]
fn an_unbounded_payload_lowers_to_one_unbounded_flatbuffers_row() {
    // The lowering's unbounded arm, end to end through `lower`: the state,
    // the cause and the byte count of the row it writes. A lowering that
    // wrote `Bounded`, the unspecified cause, or any byte count other than 0
    // fails here. proto3 refuses a member no leaf bounds, so its state is
    // absent and writes no row at all.
    let bytes = lower_one(&unbounded_payload_package()).unwrap();
    let catalog = verify(&bytes).unwrap();
    let payload = payload_at(catalog, 0, 0);
    assert_eq!(payload.type_name().unwrap(), "Open");
    assert_eq!(
        rows(payload),
        vec![(
            Encoding::FlatBuffers,
            SizeStateTag::Unbounded,
            0,
            UnboundedCause::Member
        )]
    );
}

/// A member's lowered timing as `(mode, min_us, max_us)`, `None` when the
/// member carries none.
fn timing_of(
    member: ridl_descriptor::MemberRef<'_>,
) -> Option<(ridl_descriptor::TimingMode, Option<String>, Option<String>)> {
    member.timing().unwrap().map(|t| {
        (
            t.mode().unwrap(),
            t.min_us().unwrap().map(str::to_owned),
            t.max_us().unwrap().map(str::to_owned),
        )
    })
}

#[test]
fn timing_is_carried_when_declared_and_absent_otherwise() {
    use ridl_descriptor::TimingMode::{Range, StrictPeriodic};
    let bytes = lower_one(&package()).unwrap();
    let catalog = verify(&bytes).unwrap();
    let members = vehicle(catalog).members().unwrap();
    let us = |v: &str| Some(v.to_owned());
    let timings: Vec<_> = members
        .iter()
        .map(|m| {
            let m = m.unwrap();
            (m.name().unwrap().to_owned(), timing_of(m))
        })
        .collect();
    assert_eq!(
        timings,
        vec![
            (
                "position".to_owned(),
                Some((StrictPeriodic, us("100000"), None))
            ),
            (
                "doorOpened".to_owned(),
                Some((Range, us("100000"), us("1000000")))
            ),
            ("moveTo".to_owned(), Some((Range, None, us("50000")))),
            (
                "nearest".to_owned(),
                Some((Range, us("20000"), us("200000")))
            ),
            // A fixed never carries timing.
            ("vin".to_owned(), None),
            ("trace".to_owned(), None),
            ("moveBoth".to_owned(), None),
            ("tryNearest".to_owned(), None),
        ]
    );
}

/// The limit of the member `name` of the `Vehicle` interface, as the reader
/// returns it.
fn limit_of(bytes: &[u8], name: &str) -> Option<u32> {
    let catalog = verify(bytes).unwrap();
    let member = vehicle(catalog)
        .members()
        .unwrap()
        .iter()
        .map(Result::unwrap)
        .find(|m| m.name().unwrap() == name)
        .unwrap();
    member.limit().unwrap()
}

#[test]
fn a_declared_limit_reaches_the_member() {
    let mut package = package();
    let command = package.interfaces[0]
        .interactions
        .iter_mut()
        .find(|d| d.name == "moveTo")
        .unwrap();
    command.limit = Some(64);
    let bytes = lower_one(&package).unwrap();
    assert_eq!(limit_of(&bytes, "moveTo"), Some(64));
    // Only the member the limit was given to carries one.
    assert_eq!(limit_of(&bytes, "nearest"), None);
}

#[test]
fn an_unset_limit_is_absent() {
    let bytes = lower_one(&package()).unwrap();
    assert_eq!(limit_of(&bytes, "moveTo"), None);
}

#[test]
fn a_stream_response_has_absent_sizes_and_a_spelled_type_name() {
    // The payload row of a streamed reply carries no sizes: the stream's
    // entry in `Member.streams` carries the element's bound.
    let bytes = lower_one(&package()).unwrap();
    let catalog = verify(&bytes).unwrap();
    let trace = vehicle(catalog).members().unwrap().get(5).unwrap().unwrap();
    let response = trace.payloads().unwrap().get(1).unwrap().unwrap();
    assert_eq!(response.type_name().unwrap(), "<Point>");
    assert!(rows(response).is_empty());
}

#[test]
fn an_inline_service_shape_is_an_interface_under_the_service_name() {
    let mut package = package();
    package.services.push(Service {
        name: "veh.cluster.Hvac".to_owned(),
        shapes: vec![ServiceShape {
            kind: Some(service_shape::Kind::Inline(Interface {
                number: 2,
                provisional: true,
                interactions: vec![interaction(
                    "cabinTemp",
                    1,
                    decl::Kind::SignalDef(SignalDef {
                        payload: "Coord".to_owned(),
                        ..Default::default()
                    }),
                )],
                ..Default::default()
            })),
        }],
        ..Default::default()
    });
    let catalog_bytes = lower_one(&package).unwrap();
    let catalog = verify(&catalog_bytes).expect("the lowering writes a valid descriptor");
    let interfaces = catalog.interfaces().unwrap();
    assert_eq!(interfaces.len(), 2);
    let hvac = interfaces.get(1).unwrap().unwrap();
    assert_eq!(hvac.name().unwrap(), "veh.cluster.Hvac");
    assert_eq!(hvac.number().unwrap(), 2);
    assert!(hvac.provisional().unwrap());
    assert_eq!(hvac.members().unwrap().len(), 1);
    let model = ridl_ir::codegen::lower(&package, &[]);
    let json = ridl_descriptor::describe::to_json(catalog).unwrap();
    assert_eq!(model.interfaces.len(), 2);
    for (index, shape) in package.shapes().enumerate() {
        let expected = ridl_ir::catalog_hash::interface_hash(&package, &shape, &[]);
        let row = interfaces.get(index).unwrap().unwrap();
        assert_eq!(row.hash().unwrap(), Some(expected.as_slice()));
        assert!(row.compatible().unwrap().is_none());
        assert_eq!(model.interfaces[index].hash, expected);
        assert!(model.interfaces[index].compatible.is_empty());
        assert_eq!(
            json["interfaces"][index]["hash"],
            serde_json::json!(expected)
        );
    }
}

#[test]
fn the_retired_list_is_copied_from_the_ir() {
    let mut package = package();
    package.retired.push(RetiredInterface {
        name: "LaneAssist".to_owned(),
        number: 9,
    });
    let bytes = lower_one(&package).unwrap();
    let catalog = verify(&bytes).unwrap();
    let retired = catalog.retired().unwrap().get(0).unwrap().unwrap();
    assert_eq!(retired.name().unwrap(), "LaneAssist");
    assert_eq!(retired.number().unwrap(), 9);
}

#[test]
fn a_zero_number_is_an_internal_error() {
    let mut package = package();
    package.interfaces[0].number = 0;
    assert_eq!(
        lower_one(&package),
        Err(LowerError::ZeroNumber("Vehicle".to_owned()))
    );
}

#[test]
fn a_fixed_member_without_a_payload_is_an_internal_error() {
    let root = Package {
        name: "u".to_owned(),
        interfaces: vec![Interface {
            name: "Vehicle".to_owned(),
            number: 2,
            ..Default::default()
        }],
        ..Default::default()
    };
    let mut package = package();
    package.name = "u.sub".to_owned();
    package.unit = "u".to_owned();
    let member = package.interfaces[0]
        .interactions
        .iter_mut()
        .find(|member| member.name == "vin")
        .unwrap();
    let Some(decl::Kind::FixedDef(def)) = &mut member.kind else {
        panic!("vin must be a fixed member");
    };
    def.payload = None;
    let expected = LowerError::MissingFixedPayload {
        interface: "sub.Vehicle".to_owned(),
        member: "vin".to_owned(),
    };
    assert_eq!(lower("u", &[&root, &package], &[]), Err(expected.clone()));
    assert_eq!(
        expected.to_string(),
        "internal error: fixed member `vin` of interface `sub.Vehicle` has no payload"
    );
}

#[test]
fn the_bytes_are_stable_across_runs() {
    assert_eq!(
        lower_one(&package()).unwrap(),
        lower_one(&package()).unwrap()
    );
}

/// One payload of the member at `index` of the fixture's interface.
fn payload_at(
    catalog: CatalogRef<'_>,
    index: usize,
    payload: usize,
) -> ridl_descriptor::PayloadRef<'_> {
    vehicle(catalog)
        .members()
        .unwrap()
        .get(index)
        .unwrap()
        .unwrap()
        .payloads()
        .unwrap()
        .get(payload)
        .unwrap()
        .unwrap()
}

#[test]
fn a_query_response_of_one_named_type_is_sized() {
    let package = package();
    let bytes = lower_one(&package).unwrap();
    let catalog = verify(&bytes).unwrap();
    let response = payload_at(catalog, 3, 1);
    assert_eq!(response.role().unwrap(), "response");
    assert_eq!(response.type_name().unwrap(), "Point");
    assert_eq!(
        rows(response),
        vec![
            (
                Encoding::Proto3,
                SizeStateTag::Bounded,
                12,
                UnboundedCause::Unspecified
            ),
            (
                Encoding::FlatBuffers,
                SizeStateTag::Bounded,
                point_fb_bound(&package),
                UnboundedCause::Unspecified
            ),
            (
                Encoding::Podbuf,
                SizeStateTag::Bounded,
                point_podbuf_bound(&package),
                UnboundedCause::Unspecified
            ),
        ]
    );
}

#[test]
fn the_event_and_the_fixed_payloads_name_their_types() {
    let bytes = lower_one(&package()).unwrap();
    let catalog = verify(&bytes).unwrap();
    assert_eq!(payload_at(catalog, 1, 0).type_name().unwrap(), "Point");
    assert_eq!(payload_at(catalog, 4, 0).type_name().unwrap(), "Coord");
}

/// `veh.geo` declares `Coord` and `Point`; `veh.cluster` declares no type and
/// names `veh.geo.Point` as its one signal's payload, so sizing the payload
/// and hashing the catalog both need `veh.geo` among `others`.
fn importing_and_imported() -> (Package, Package) {
    let geo = Package {
        name: "veh.geo".to_owned(),
        decls: package().decls,
        ..Default::default()
    };
    let cluster = Package {
        name: "veh.cluster".to_owned(),
        interfaces: vec![Interface {
            name: "Vehicle".to_owned(),
            number: 1,
            interactions: vec![interaction(
                "position",
                1,
                decl::Kind::SignalDef(SignalDef {
                    payload: "veh.geo.Point".to_owned(),
                    ..Default::default()
                }),
            )],
            ..Default::default()
        }],
        ..Default::default()
    };
    (cluster, geo)
}

/// The interface hash covers a type of another package, in the descriptor and
/// in the codegen model, and both give the same value.
#[test]
fn an_interface_hash_covers_a_type_of_another_package() {
    let (cluster, mut geo) = importing_and_imported();
    let hashes = |geo: &Package| {
        let bytes = lower("veh.cluster", &[&cluster, geo], &[]).unwrap();
        let row = verify(&bytes).unwrap().interfaces().unwrap().get(0);
        let descriptor = row.unwrap().unwrap().hash().unwrap().unwrap().to_vec();
        let model = ridl_ir::codegen::lower(&cluster, &[geo]);
        assert_eq!(model.interfaces[0].hash, descriptor);
        descriptor
    };
    let before = hashes(&geo);
    let point = geo.decls.iter_mut().find(|d| d.name == "Point").unwrap();
    let Some(decl::Kind::StructDef(def)) = &mut point.kind else {
        unreachable!()
    };
    def.members.pop().unwrap();
    assert_ne!(before, hashes(&geo));
}

/// Two packages of one unit declare an interface and a type with the same short
/// names. The hash of each row covers the type of its own package, in both
/// package orders, and equals the hash in the model of that package.
#[test]
fn an_interface_hash_reads_the_package_that_declares_the_interface() {
    let package = |name: &str, number, fields: usize| Package {
        name: name.to_owned(),
        unit: "u".to_owned(),
        decls: vec![
            Decl {
                name: "State".to_owned(),
                kind: Some(decl::Kind::StructDef(StructDef {
                    members: (1..=fields)
                        .map(|ordinal| StructMember {
                            member: Some(struct_member::Member::Field(Box::new(Field {
                                name: format!("f{ordinal}"),
                                ordinal: ordinal as u32,
                                r#type: Some(named("Coord")),
                                ..Default::default()
                            }))),
                        })
                        .collect(),
                    fixed_layout: false,
                })),
                ..Default::default()
            },
            coord(),
        ],
        interfaces: vec![Interface {
            name: "Status".to_owned(),
            number,
            interactions: vec![interaction(
                "v",
                1,
                decl::Kind::SignalDef(SignalDef {
                    payload: "State".to_owned(),
                    ..Default::default()
                }),
            )],
            ..Default::default()
        }],
        ..Default::default()
    };
    let hashes = |packages: &[&Package]| -> Vec<Vec<u8>> {
        let bytes = lower("u", packages, &[]).unwrap();
        let rows = verify(&bytes).unwrap().interfaces().unwrap();
        rows.iter()
            .map(|row| row.unwrap().hash().unwrap().unwrap().to_vec())
            .collect()
    };
    let (a, b) = (package("u.a", 1, 1), package("u.b", 2, 2));
    let before = hashes(&[&a, &b]);
    assert_eq!(before, hashes(&[&b, &a]));
    for (own, other, hash) in [(&a, &b, &before[0]), (&b, &a, &before[1])] {
        let model = ridl_ir::codegen::lower(own, &[other]);
        assert_eq!(&model.interfaces[0].hash, hash);
    }
    for after in [
        hashes(&[&a, &package("u.b", 2, 3)]),
        hashes(&[&package("u.b", 2, 3), &a]),
    ] {
        assert_eq!(after[0], before[0]);
        assert_ne!(after[1], before[1]);
    }
}

#[test]
fn a_payload_from_another_package_is_sized_and_hashed_through_others() {
    let (cluster, geo) = importing_and_imported();
    let with = lower("veh.cluster", &[&cluster, &geo], &[]).unwrap();
    let without = lower_one(&cluster).unwrap();

    let catalog = verify(&with).unwrap();
    let payload = payload_at(catalog, 0, 0);
    assert_eq!(payload.type_name().unwrap(), "veh.geo.Point");
    assert_eq!(
        rows(payload),
        vec![
            (
                Encoding::Proto3,
                SizeStateTag::Bounded,
                12,
                UnboundedCause::Unspecified
            ),
            (
                Encoding::FlatBuffers,
                SizeStateTag::Bounded,
                point_fb_bound(&geo),
                UnboundedCause::Unspecified
            ),
            (
                Encoding::Podbuf,
                SizeStateTag::Bounded,
                point_podbuf_bound(&geo),
                UnboundedCause::Unspecified
            ),
        ]
    );

    // Without `others` the name resolves nowhere: no row is sized, and the
    // hash closure loses `Point`, so the two hashes differ.
    let alone = verify(&without).unwrap();
    assert!(rows(payload_at(alone, 0, 0)).is_empty());
    assert_ne!(catalog.hash().unwrap(), alone.hash().unwrap());
}

/// A field type of `kind`, required.
fn ty(kind: field_type::Kind) -> FieldType {
    FieldType {
        optional: false,
        kind: Some(kind),
    }
}

/// An inline scalar over `backing` with `constraint`.
fn inline(backing: backing::Kind, constraint: Constraint) -> FieldType {
    ty(field_type::Kind::InlineScalar(Box::new(TypeDef {
        backing: Some(Backing {
            kind: Some(backing),
        }),
        constraint: Some(constraint),
        ..Default::default()
    })))
}

#[test]
#[allow(deprecated)]
fn a_structural_type_name_is_spelled_in_the_typl_syntax_over_the_canonical_values() {
    let integer = || ty(field_type::Kind::Primitive(PrimitiveType::Integer as i32));
    let cases: Vec<(FieldType, &str)> = vec![
        (integer(), "integer"),
        (
            ty(field_type::Kind::Primitive(PrimitiveType::Boolean as i32)),
            "boolean",
        ),
        (
            FieldType {
                optional: true,
                kind: Some(field_type::Kind::Named("Coord".to_owned())),
            },
            "Coord?",
        ),
        (
            ty(field_type::Kind::Tuple(TupleType {
                fields: vec![
                    TupleField {
                        name: "lo".to_owned(),
                        r#type: Some(named("Coord")),
                    },
                    TupleField {
                        name: "hi".to_owned(),
                        r#type: Some(named("Coord")),
                    },
                ],
            })),
            "(lo: Coord, hi: Coord)",
        ),
        (
            ty(field_type::Kind::Array(Box::new(ArrayType {
                element: Some(Box::new(named("Coord"))),
                min: 8,
                max: 8,
            }))),
            "[Coord; 8]",
        ),
        (
            ty(field_type::Kind::Array(Box::new(ArrayType {
                element: Some(Box::new(named("Coord"))),
                min: 0,
                max: 32,
            }))),
            "[Coord; 0..32]",
        ),
        (
            ty(field_type::Kind::Map(Box::new(MapType {
                key: Some(Box::new(ty(field_type::Kind::Primitive(
                    PrimitiveType::String as i32,
                )))),
                value: Some(Box::new(named("Coord"))),
                min: 1,
                max: 8,
            }))),
            "[string: Coord; 1..8]",
        ),
        (
            inline(
                backing::Kind::Unit("km/h".to_owned()),
                Constraint {
                    min: Some("0".to_owned()),
                    max: Some("250".to_owned()),
                    step: Some("0.5".to_owned()),
                    ..Default::default()
                },
            ),
            "km/h [0..250 step 0.5]",
        ),
        (
            inline(
                backing::Kind::Primitive(PrimitiveType::Integer as i32),
                Constraint {
                    max: Some("100".to_owned()),
                    ..Default::default()
                },
            ),
            "integer [..100]",
        ),
        (
            inline(
                backing::Kind::Primitive(PrimitiveType::String as i32),
                Constraint {
                    len_min: Some(17),
                    len_max: Some(17),
                    pattern: Some("/^[A-Z]+$/".to_owned()),
                    pattern_const: Some("VIN_PATTERN".to_owned()),
                    ..Default::default()
                },
            ),
            "string [17 match VIN_PATTERN]",
        ),
        (
            inline(
                backing::Kind::Primitive(PrimitiveType::String as i32),
                Constraint {
                    len_min: Some(0),
                    len_max: Some(8),
                    matches: vec![
                        ridl_ir::v2::Match {
                            pattern: Some("/a/".into()),
                            pattern_const: None,
                        },
                        ridl_ir::v2::Match {
                            pattern: Some("/b/".into()),
                            pattern_const: Some("P".into()),
                        },
                    ],
                    ..Default::default()
                },
            ),
            "string [0..8 match /a/ match P]",
        ),
        (
            inline(
                backing::Kind::Primitive(PrimitiveType::Bytes as i32),
                Constraint {
                    len_min: Some(0),
                    len_max: Some(64),
                    pattern: Some("/^ab/".to_owned()),
                    ..Default::default()
                },
            ),
            "bytes [0..64 match /^ab/]",
        ),
    ];
    let members = cases
        .iter()
        .zip(1..)
        .map(|((field, _), ordinal)| {
            interaction(
                &format!("m{ordinal}"),
                ordinal,
                decl::Kind::FixedDef(FixedDef {
                    payload: Some(field.clone()),
                }),
            )
        })
        .collect();
    let package = Package {
        name: "veh.cluster".to_owned(),
        decls: package().decls,
        interfaces: vec![Interface {
            name: "Vehicle".to_owned(),
            number: 1,
            interactions: members,
            ..Default::default()
        }],
        ..Default::default()
    };
    let bytes = lower_one(&package).unwrap();
    let catalog = verify(&bytes).unwrap();
    let spelled: Vec<String> = (0..cases.len())
        .map(|index| {
            payload_at(catalog, index, 0)
                .type_name()
                .unwrap()
                .to_owned()
        })
        .collect();
    let expected: Vec<&str> = cases.iter().map(|(_, spelling)| *spelling).collect();
    assert_eq!(spelled, expected);
}

/// The payload of each shape of a unit is sized in the shape's own package:
/// the root package `u` and its subpackage `u.cluster` each declare a
/// `Point`, with different members, and `Session` in `u` and `Speed` in
/// `u.cluster` each name `Point` bare. The root rows are the root `Point`'s
/// and the subpackage rows are the subpackage `Point`'s, so sizing every
/// shape in one of the two packages fails one of the two assertions.
#[test]
fn a_subpackage_payload_is_sized_in_its_own_package() {
    let point_signal = || {
        vec![interaction(
            "position",
            1,
            decl::Kind::SignalDef(SignalDef {
                payload: "Point".to_owned(),
                ..Default::default()
            }),
        )]
    };
    let root = Package {
        name: "u".to_owned(),
        decls: vec![Decl {
            name: "Point".to_owned(),
            kind: Some(decl::Kind::StructDef(StructDef {
                members: vec![StructMember {
                    member: Some(struct_member::Member::Field(Box::new(Field {
                        name: "x".to_owned(),
                        ordinal: 1,
                        r#type: Some(ty(field_type::Kind::Primitive(
                            PrimitiveType::Integer as i32,
                        ))),
                        ..Default::default()
                    }))),
                }],
                fixed_layout: false,
            })),
            ..Default::default()
        }],
        interfaces: vec![Interface {
            name: "Session".to_owned(),
            number: 1,
            interactions: point_signal(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let cluster = Package {
        name: "u.cluster".to_owned(),
        unit: "u".to_owned(),
        decls: package().decls,
        interfaces: vec![Interface {
            name: "Speed".to_owned(),
            number: 2,
            interactions: point_signal(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let bytes = lower("u", &[&root, &cluster], &[]).unwrap();
    let catalog = verify(&bytes).unwrap();
    let payload_of = |index: usize, name: &str| {
        let interface = catalog.interfaces().unwrap().get(index).unwrap().unwrap();
        assert_eq!(interface.name().unwrap(), name);
        let payload = interface
            .members()
            .unwrap()
            .get(0)
            .unwrap()
            .unwrap()
            .payloads()
            .unwrap()
            .get(0)
            .unwrap()
            .unwrap();
        assert_eq!(payload.type_name().unwrap(), "Point");
        rows(payload)
    };
    let root_rows = payload_of(0, "Session");
    let cluster_rows = payload_of(1, "cluster.Speed");
    assert_eq!(
        root_rows,
        vec![
            (
                Encoding::Proto3,
                SizeStateTag::Bounded,
                11,
                UnboundedCause::Unspecified
            ),
            (
                Encoding::FlatBuffers,
                SizeStateTag::Bounded,
                point_fb_bound(&root),
                UnboundedCause::Unspecified
            ),
            (
                Encoding::Podbuf,
                SizeStateTag::Bounded,
                point_podbuf_bound(&root),
                UnboundedCause::Unspecified
            ),
        ],
        "the root row is sized in `u`"
    );
    assert_eq!(
        cluster_rows,
        vec![
            (
                Encoding::Proto3,
                SizeStateTag::Bounded,
                12,
                UnboundedCause::Unspecified
            ),
            (
                Encoding::FlatBuffers,
                SizeStateTag::Bounded,
                point_fb_bound(&cluster),
                UnboundedCause::Unspecified
            ),
            (
                Encoding::Podbuf,
                SizeStateTag::Bounded,
                point_podbuf_bound(&cluster),
                UnboundedCause::Unspecified
            ),
        ],
        "the subpackage row is sized in `u.cluster`"
    );
}

/// Unit `u` has the root package `u` (interface `Session`, number 2) and the
/// package `u.cluster` (interface `Speed`, number 1, retired `Old` 3, spelled
/// as its lock key).
#[test]
fn a_unit_of_two_packages_lowers_to_one_descriptor_with_qualified_names() {
    let interface = |name: &str, number: u32| Interface {
        name: name.to_owned(),
        number,
        interactions: vec![interaction(
            "v",
            1,
            decl::Kind::SignalDef(SignalDef {
                payload: "integer".to_owned(),
                ..Default::default()
            }),
        )],
        ..Default::default()
    };
    let root = Package {
        name: "u".to_owned(),
        interfaces: vec![interface("Session", 2)],
        ..Default::default()
    };
    let cluster = Package {
        name: "u.cluster".to_owned(),
        unit: "u".to_owned(),
        interfaces: vec![interface("Speed", 1)],
        retired: vec![RetiredInterface {
            name: "cluster.Old".to_owned(),
            number: 3,
        }],
        ..Default::default()
    };
    let bytes = lower("u", &[&root, &cluster], &[]).unwrap();
    let catalog = verify(&bytes).unwrap();
    assert_eq!(catalog.name().unwrap(), "u");
    let interfaces = catalog.interfaces().unwrap();
    let names: Vec<&str> = interfaces
        .iter()
        .map(|i| i.unwrap().name().unwrap())
        .collect();
    assert_eq!(names, ["cluster.Speed", "Session"]);
    let retired = catalog.retired().unwrap();
    assert_eq!(retired.len(), 1);
    let old = retired.get(0).unwrap().unwrap();
    assert_eq!(
        (old.name().unwrap(), old.number().unwrap()),
        ("cluster.Old", 3)
    );
    // A package of another unit is not part of the descriptor, whether its
    // name is unrelated or extends the unit's (`u.sib` is not in `u`).
    let other = Package {
        name: "w".to_owned(),
        interfaces: vec![interface("Other", 1)],
        ..Default::default()
    };
    let sibling = Package {
        name: "u.sib".to_owned(),
        unit: "u.sib".to_owned(),
        interfaces: vec![interface("Sib", 4)],
        ..Default::default()
    };
    assert_eq!(
        lower("u", &[&root, &cluster, &other, &sibling], &[]).unwrap(),
        bytes
    );
}

/// A field type that is a stream of `element`.
fn stream_of(element: stream_type::Element) -> FieldType {
    ty(field_type::Kind::Stream(StreamType {
        element: Some(element),
    }))
}

fn param(name: &str, r#type: FieldType) -> Param {
    Param {
        name: name.to_owned(),
        r#type: Some(r#type),
        ..Default::default()
    }
}

fn streamed_reply(element: &str) -> Option<ReturnType> {
    Some(ReturnType {
        kind: Some(return_type::Kind::Value(stream_of(
            stream_type::Element::Named(element.to_owned()),
        ))),
    })
}

/// A struct declaration with one `Coord` field.
fn one_field_struct(name: &str) -> Decl {
    Decl {
        name: name.to_owned(),
        kind: Some(decl::Kind::StructDef(StructDef {
            members: vec![StructMember {
                member: Some(struct_member::Member::Field(Box::new(Field {
                    name: "x".to_owned(),
                    ordinal: 1,
                    r#type: Some(named("Coord")),
                    ..Default::default()
                }))),
            }],
            fixed_layout: false,
        })),
        ..Default::default()
    }
}

fn coord() -> Decl {
    Decl {
        name: "Coord".to_owned(),
        kind: Some(decl::Kind::TypeDef(i16_def())),
        ..Default::default()
    }
}

/// `veh.cluster` with one member per stream position, beside `veh.hvac`,
/// which declares the element `FilterState`. The signals `faults`, `filter`
/// and `doc` carry the element types alone, so a test can compare a stream
/// entry's rows with the rows of the same type as a payload.
fn streams_packages() -> (Package, Package) {
    let hvac = Package {
        name: "veh.hvac".to_owned(),
        decls: vec![coord(), one_field_struct("FilterState")],
        ..Default::default()
    };
    let filter_state = || stream_type::Element::Named("veh.hvac.FilterState".to_owned());
    let bytes = || stream_type::Element::Primitive(PrimitiveType::Bytes as i32);
    let text = || stream_type::Element::Primitive(PrimitiveType::String as i32);
    let signal = |name: &str, ordinal: u32, payload: &str| {
        interaction(
            name,
            ordinal,
            decl::Kind::SignalDef(SignalDef {
                payload: payload.to_owned(),
                ..Default::default()
            }),
        )
    };
    let cluster = Package {
        name: "veh.cluster".to_owned(),
        decls: vec![
            coord(),
            one_field_struct("FaultEvent"),
            one_field_struct("DocInfo"),
        ],
        interfaces: vec![Interface {
            name: "Vehicle".to_owned(),
            number: 1,
            interactions: vec![
                interaction(
                    "replayTrace",
                    1,
                    decl::Kind::CommandDef(CommandDef {
                        params: vec![param("samples", stream_of(filter_state()))],
                        ..Default::default()
                    }),
                ),
                interaction(
                    "put",
                    2,
                    decl::Kind::CommandDef(CommandDef {
                        params: vec![
                            param("info", named("DocInfo")),
                            param("data", stream_of(bytes())),
                        ],
                        ..Default::default()
                    }),
                ),
                interaction(
                    "streamFaults",
                    3,
                    decl::Kind::QueryDef(QueryDef {
                        params: vec![param("filter", named("DocInfo"))],
                        return_type: streamed_reply("FaultEvent"),
                        ..Default::default()
                    }),
                ),
                interaction(
                    "rebalance",
                    4,
                    decl::Kind::QueryDef(QueryDef {
                        params: vec![param("samples", stream_of(filter_state()))],
                        return_type: streamed_reply("FaultEvent"),
                        ..Default::default()
                    }),
                ),
                interaction(
                    "log",
                    5,
                    decl::Kind::CommandDef(CommandDef {
                        params: vec![param("lines", stream_of(text()))],
                        ..Default::default()
                    }),
                ),
                interaction(
                    "upload",
                    6,
                    decl::Kind::CommandDef(CommandDef {
                        params: vec![
                            param("data", stream_of(bytes())),
                            param("info", named("DocInfo")),
                            param("notes", stream_of(text())),
                            param("size", named("Coord")),
                        ],
                        ..Default::default()
                    }),
                ),
                interaction("stop", 7, decl::Kind::CommandDef(CommandDef::default())),
                signal("faults", 8, "FaultEvent"),
                signal("filter", 9, "veh.hvac.FilterState"),
                signal("doc", 10, "DocInfo"),
            ],
            ..Default::default()
        }],
        ..Default::default()
    };
    (cluster, hvac)
}

fn lower_streams() -> Vec<u8> {
    let (cluster, hvac) = streams_packages();
    lower("veh.cluster", &[&cluster, &hvac], &[]).unwrap()
}

fn member_named<'a>(catalog: CatalogRef<'a>, name: &str) -> MemberRef<'a> {
    vehicle(catalog)
        .members()
        .unwrap()
        .iter()
        .map(Result::unwrap)
        .find(|m| m.name().unwrap() == name)
        .unwrap_or_else(|| panic!("no member `{name}`"))
}

type Row = (Encoding, SizeStateTag, u32, UnboundedCause);

fn size_rows<'a>(sizes: impl IntoIterator<Item = planus::Result<MaxSizeRef<'a>>>) -> Vec<Row> {
    sizes
        .into_iter()
        .map(|s| {
            let s = s.unwrap();
            (
                s.encoding().unwrap(),
                s.state().unwrap(),
                s.bytes().unwrap(),
                s.cause().unwrap(),
            )
        })
        .collect()
}

/// Every field of every stream entry of `member`: (no, form, element, rows).
fn streams_of(member: MemberRef<'_>) -> Vec<(u8, StreamForm, Option<String>, Vec<Row>)> {
    member
        .streams()
        .unwrap()
        .expect("the lowering writes the list")
        .iter()
        .map(|entry| {
            let entry = entry.unwrap();
            (
                entry.no().unwrap(),
                entry.form().unwrap(),
                entry.element().unwrap().map(str::to_owned),
                size_rows(entry.max_sizes().unwrap()),
            )
        })
        .collect()
}

/// The rows of the one payload of the signal `name`.
fn signal_rows(catalog: CatalogRef<'_>, name: &str) -> Vec<Row> {
    rows(
        member_named(catalog, name)
            .payloads()
            .unwrap()
            .get(0)
            .unwrap()
            .unwrap(),
    )
}

fn type_names(member: MemberRef<'_>) -> Vec<String> {
    member
        .payloads()
        .unwrap()
        .iter()
        .map(|p| p.unwrap().type_name().unwrap().to_owned())
        .collect()
}

#[test]
fn a_stream_parameter_is_an_entry_and_the_request_spells_the_other_parameters() {
    let bytes = lower_streams();
    let catalog = verify(&bytes).unwrap();
    let filter_rows = signal_rows(catalog, "filter");
    assert!(!filter_rows.is_empty(), "FilterState is sized");

    let replay = member_named(catalog, "replayTrace");
    assert_eq!(type_names(replay), vec!["()".to_owned()]);
    assert!(rows(replay.payloads().unwrap().get(0).unwrap().unwrap()).is_empty());
    assert_eq!(
        streams_of(replay),
        vec![(
            1,
            StreamForm::Elements,
            Some("veh.hvac.FilterState".to_owned()),
            filter_rows
        )]
    );

    // The one non-stream parameter is the request, spelled and sized as its
    // type.
    let put = member_named(catalog, "put");
    assert_eq!(type_names(put), vec!["DocInfo".to_owned()]);
    let doc_rows = signal_rows(catalog, "doc");
    assert!(!doc_rows.is_empty(), "DocInfo is sized");
    assert_eq!(
        rows(put.payloads().unwrap().get(0).unwrap().unwrap()),
        doc_rows
    );
    assert_eq!(streams_of(put), vec![(1, StreamForm::Bytes, None, vec![])]);

    // Several non-stream parameters are spelled as a list without the
    // streams; the streams are numbered from 1, counting only streams.
    let upload = member_named(catalog, "upload");
    assert_eq!(
        type_names(upload),
        vec!["(info: DocInfo, size: Coord)".to_owned()]
    );
    assert_eq!(
        streams_of(upload),
        vec![
            (1, StreamForm::Bytes, None, vec![]),
            (2, StreamForm::Text, None, vec![]),
        ]
    );
}

#[test]
fn a_streamed_reply_is_entry_zero_and_the_response_keeps_its_spelling() {
    let bytes = lower_streams();
    let catalog = verify(&bytes).unwrap();
    let faults = member_named(catalog, "streamFaults");
    assert_eq!(
        type_names(faults),
        vec!["DocInfo".to_owned(), "<FaultEvent>".to_owned()]
    );
    // The response of a streamed reply keeps no row; the entry carries the
    // element's rows.
    assert!(rows(faults.payloads().unwrap().get(1).unwrap().unwrap()).is_empty());
    let fault_rows = signal_rows(catalog, "faults");
    assert!(!fault_rows.is_empty(), "FaultEvent is sized");
    assert_eq!(
        streams_of(faults),
        vec![(
            0,
            StreamForm::Elements,
            Some("veh.cluster.FaultEvent".to_owned()),
            fault_rows
        )]
    );
}

#[test]
fn a_bidirectional_query_has_entries_zero_then_one() {
    let bytes = lower_streams();
    let catalog = verify(&bytes).unwrap();
    let rebalance = member_named(catalog, "rebalance");
    assert_eq!(
        type_names(rebalance),
        vec!["()".to_owned(), "<FaultEvent>".to_owned()]
    );
    assert_eq!(
        streams_of(rebalance),
        vec![
            (
                0,
                StreamForm::Elements,
                Some("veh.cluster.FaultEvent".to_owned()),
                signal_rows(catalog, "faults")
            ),
            (
                1,
                StreamForm::Elements,
                Some("veh.hvac.FilterState".to_owned()),
                signal_rows(catalog, "filter")
            ),
        ]
    );
}

#[test]
fn a_text_stream_is_text_with_no_size_row() {
    let bytes = lower_streams();
    let catalog = verify(&bytes).unwrap();
    let log = member_named(catalog, "log");
    assert_eq!(type_names(log), vec!["()".to_owned()]);
    assert_eq!(streams_of(log), vec![(1, StreamForm::Text, None, vec![])]);
}

#[test]
fn a_member_with_no_stream_has_an_empty_list() {
    let bytes = lower_streams();
    let catalog = verify(&bytes).unwrap();
    for name in ["stop", "faults", "filter", "doc"] {
        assert_eq!(streams_of(member_named(catalog, name)), vec![], "{name}");
    }
    // Every member of the fixture without streams, of every kind.
    let bytes = lower_one(&package()).unwrap();
    let catalog = verify(&bytes).unwrap();
    for member in vehicle(catalog).members().unwrap().iter() {
        let member = member.unwrap();
        let name = member.name().unwrap().to_owned();
        if name == "trace" {
            continue;
        }
        assert_eq!(streams_of(member), vec![], "{name}");
    }
}

/// A nested member of `ordinal` and `name` over `target`: the indexed form
/// `[target; N]` when `count` is `Some(N)`, the named form otherwise, with
/// one instance per number of `numbers`.
fn nested(ordinal: u32, name: &str, target: &str, count: Option<u32>, numbers: &[u32]) -> Decl {
    interaction(
        name,
        ordinal,
        decl::Kind::NestedMember(NestedMember {
            interface_ref: target.to_owned(),
            count,
            instances: numbers
                .iter()
                .map(|&number| NestedInstance {
                    number,
                    provisional: false,
                })
                .collect(),
        }),
    )
}

/// Unit and package `app`: the scalar `Coord`; the interface `Widget`,
/// number 1, with the signal `level` (ordinal 1), the command `set`
/// (ordinal 2) and a reserved ordinal 3; the interface `Screen`, number 3,
/// with the signal `brightness` (ordinal 1), the member `slot0 : Widget`
/// (ordinal 2, number 5), the member `slots : [Widget; 2]` (ordinal 3,
/// numbers 7 and 8) and the command `go` (ordinal 4).
fn nested_packages() -> Vec<Package> {
    let signal = |name: &str, ordinal: u32| {
        interaction(
            name,
            ordinal,
            decl::Kind::SignalDef(SignalDef {
                payload: "Coord".to_owned(),
                ..Default::default()
            }),
        )
    };
    let widget = Interface {
        name: "Widget".to_owned(),
        number: 1,
        interactions: vec![
            signal("level", 1),
            interaction(
                "set",
                2,
                decl::Kind::CommandDef(CommandDef {
                    params: vec![param("v", named("Coord"))],
                    ..Default::default()
                }),
            ),
            interaction(
                "old",
                3,
                decl::Kind::ReservedSlot(Reserved {
                    ordinal: 3,
                    ..Default::default()
                }),
            ),
        ],
        ..Default::default()
    };
    let screen = Interface {
        name: "Screen".to_owned(),
        number: 3,
        interactions: vec![
            signal("brightness", 1),
            nested(2, "slot0", "Widget", None, &[5]),
            nested(3, "slots", "Widget", Some(2), &[7, 8]),
            interaction("go", 4, decl::Kind::CommandDef(CommandDef::default())),
        ],
        ..Default::default()
    };
    vec![Package {
        name: "app".to_owned(),
        unit: "app".to_owned(),
        decls: vec![Decl {
            name: "Coord".to_owned(),
            kind: Some(decl::Kind::TypeDef(i16_def())),
            ..Default::default()
        }],
        interfaces: vec![widget, screen],
        ..Default::default()
    }]
}

/// Lowers the unit `app` of `packages`.
fn lower_app(packages: &[Package]) -> Result<Vec<u8>, LowerError> {
    let refs: Vec<&Package> = packages.iter().collect();
    lower("app", &refs, &[])
}

type NestedIn = Option<(u32, String, Option<u32>)>;

/// The name, the number and the back reference of every row, in file order.
fn row_list(catalog: CatalogRef<'_>) -> Vec<(String, u32, NestedIn)> {
    catalog
        .interfaces()
        .unwrap()
        .iter()
        .map(|row| {
            let row = row.unwrap();
            let nested_in = row.nested_in().unwrap().map(|of| {
                (
                    of.outer().unwrap(),
                    of.member().unwrap().to_owned(),
                    of.index().unwrap(),
                )
            });
            (
                row.name().unwrap().to_owned(),
                row.number().unwrap(),
                nested_in,
            )
        })
        .collect()
}

/// The row named `name`, as an owned value.
fn owned_row(catalog: CatalogRef<'_>, name: &str) -> ridl_descriptor::Interface {
    let row = catalog
        .interfaces()
        .unwrap()
        .iter()
        .map(Result::unwrap)
        .find(|row| row.name().unwrap() == name)
        .unwrap_or_else(|| panic!("no row `{name}`"));
    ridl_descriptor::Interface::try_from(row).unwrap()
}

#[test]
fn each_instance_is_a_row_in_number_order() {
    let bytes = lower_app(&nested_packages()).unwrap();
    let catalog = verify(&bytes).unwrap();
    assert_eq!(
        row_list(catalog),
        [
            ("Widget".to_owned(), 1, None),
            ("Screen".to_owned(), 3, None),
            (
                "Screen.slot0".to_owned(),
                5,
                Some((3, "slot0".to_owned(), None))
            ),
            (
                "Screen.slots.0".to_owned(),
                7,
                Some((3, "slots".to_owned(), Some(0)))
            ),
            (
                "Screen.slots.1".to_owned(),
                8,
                Some((3, "slots".to_owned(), Some(1)))
            ),
        ]
    );
}

#[test]
fn an_instance_row_keeps_the_provisional_flag_of_its_instance() {
    let mut packages = nested_packages();
    let Some(decl::Kind::NestedMember(slots)) = &mut packages[0].interfaces[1].interactions[2].kind
    else {
        panic!("ordinal 3 of Screen is the nested member `slots`");
    };
    slots.instances[1].provisional = true;
    let bytes = lower_app(&packages).unwrap();
    let catalog = verify(&bytes).unwrap();
    assert!(!owned_row(catalog, "Screen.slots.0").provisional);
    assert!(owned_row(catalog, "Screen.slots.1").provisional);
}

#[test]
fn an_instance_row_has_the_members_of_the_nested_interface() {
    let bytes = lower_app(&nested_packages()).unwrap();
    let catalog = verify(&bytes).unwrap();
    let widget = owned_row(catalog, "Widget");
    assert!(widget.hash.is_some());
    assert_eq!(widget.members.len(), 2);
    assert_eq!(widget.reserved_ordinals, [3]);
    for name in ["Screen.slot0", "Screen.slots.0", "Screen.slots.1"] {
        let instance = owned_row(catalog, name);
        assert!(instance.hash.is_none());
        assert_eq!(instance.members, widget.members, "{name}");
        assert_eq!(
            instance.reserved_ordinals, widget.reserved_ordinals,
            "{name}"
        );
    }
}

#[test]
fn the_outer_row_lists_no_member_for_the_nested_ordinal() {
    let bytes = lower_app(&nested_packages()).unwrap();
    let catalog = verify(&bytes).unwrap();
    let screen = owned_row(catalog, "Screen");
    let ordinals: Vec<u32> = screen.members.iter().map(|m| m.ordinal).collect();
    assert_eq!(ordinals, [1, 4]);
    assert!(screen.reserved_ordinals.is_empty());
}

#[test]
fn an_instance_numbered_zero_is_refused() {
    let mut packages = nested_packages();
    let Some(decl::Kind::NestedMember(slots)) = &mut packages[0].interfaces[1].interactions[2].kind
    else {
        panic!("ordinal 3 of Screen is the nested member `slots`");
    };
    slots.instances[0].number = 0;
    assert_eq!(
        lower_app(&packages),
        Err(LowerError::ZeroNumber("Screen.slots.0".to_owned()))
    );
}

#[test]
fn a_nested_target_in_another_package_of_the_unit_is_resolved_there() {
    let mut packages = nested_packages();
    // Move `Widget` and `Coord` to the package `app.ui` of the same unit, so
    // the members of an instance are sized against `app.ui`, where `Coord`
    // is declared.
    let mut ui = Package {
        name: "app.ui".to_owned(),
        unit: "app".to_owned(),
        ..Default::default()
    };
    ui.decls = std::mem::take(&mut packages[0].decls);
    ui.interfaces.push(packages[0].interfaces.remove(0));
    for decl in &mut packages[0].interfaces[0].interactions {
        if let Some(decl::Kind::NestedMember(member)) = &mut decl.kind {
            member.interface_ref = "app.ui.Widget".to_owned();
        }
    }
    packages.push(ui);
    let bytes = lower_app(&packages).unwrap();
    let catalog = verify(&bytes).unwrap();
    let widget = owned_row(catalog, "ui.Widget");
    assert_eq!(owned_row(catalog, "Screen.slots.1").members, widget.members);
}

#[test]
fn a_nested_member_that_names_no_interface_is_an_internal_error() {
    let mut packages = nested_packages();
    let Some(decl::Kind::NestedMember(slots)) = &mut packages[0].interfaces[1].interactions[2].kind
    else {
        panic!("ordinal 3 of Screen is the nested member `slots`");
    };
    slots.interface_ref = "Missing".to_owned();
    let expected = LowerError::MissingNestedTarget {
        interface: "Screen".to_owned(),
        member: "slots".to_owned(),
    };
    assert_eq!(lower_app(&packages), Err(expected.clone()));
    assert_eq!(
        expected.to_string(),
        "internal error: nested member `slots` of interface `Screen` names no interface"
    );
}

#[test]
fn a_contract_without_nested_members_has_no_back_reference() {
    let interface = |name: &str, number: u32| Interface {
        name: name.to_owned(),
        number,
        ..Default::default()
    };
    let mut root = package();
    root.name = "u".to_owned();
    root.interfaces.push(interface("Session", 4));
    root.interfaces.push(interface("Alpha", 4));
    let cluster = Package {
        name: "u.cluster".to_owned(),
        unit: "u".to_owned(),
        interfaces: vec![interface("Speed", 2)],
        ..Default::default()
    };
    let bytes = lower("u", &[&root, &cluster], &[]).unwrap();
    let catalog = verify(&bytes).unwrap();
    assert_eq!(
        row_list(catalog),
        [
            ("Vehicle".to_owned(), 1, None),
            ("cluster.Speed".to_owned(), 2, None),
            ("Alpha".to_owned(), 4, None),
            ("Session".to_owned(), 4, None),
        ]
    );
}

#[test]
fn the_hash_of_a_nested_contract_is_the_catalog_hash() {
    let packages = nested_packages();
    let bytes = lower_app(&packages).unwrap();
    let catalog = verify(&bytes).unwrap();
    assert_eq!(
        catalog.hash().unwrap(),
        ridl_descriptor::hash::catalog_hash("app", &[&packages[0]])
    );
}

#[test]
fn an_instance_row_sorts_before_an_interface_of_a_higher_number() {
    let mut packages = nested_packages();
    let Some(decl::Kind::NestedMember(slot0)) = &mut packages[0].interfaces[1].interactions[1].kind
    else {
        panic!("ordinal 2 of Screen is the nested member `slot0`");
    };
    slot0.instances[0].number = 2;
    let bytes = lower_app(&packages).unwrap();
    let catalog = verify(&bytes).unwrap();
    let names: Vec<String> = row_list(catalog).into_iter().map(|row| row.0).collect();
    assert_eq!(
        names,
        [
            "Widget",
            "Screen.slot0",
            "Screen",
            "Screen.slots.0",
            "Screen.slots.1"
        ]
    );
}

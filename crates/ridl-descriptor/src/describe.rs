//! `ridl describe`'s view of a descriptor (the runtime descriptors design,
//! `docs/archive/2026-09-13-runtime-descriptors-design.md`, D-9): strict JSON
//! built by walking the checked accessors. There is no JSON emit; this is a
//! rendering of the binary. `flatc --json --strict-json --defaults-json` gives
//! the same view with three differences. First, `flatc`
//! omits an absent `timing`, `min_us`, `max_us`, `limit` or stream `element`,
//! which is `null` here, and an absent `streams` or `compatible` of the
//! catalog, which is `[]` here.
//! Second, `flatc` prints keys in schema order, and this view prints them in
//! alphabetical order (the workspace's `serde_json` stores an object's keys
//! sorted). Third, `flatc` prints an entry of `compatible` as a table with the
//! key `hash`, and this view prints its bytes alone.

use serde_json::{Value, json};

use crate::{
    CatalogRef, Encoding, Kind, MaxSizeRef, SizeStateTag, StreamForm, TimingMode, UnboundedCause,
};

/// Renders `catalog` as JSON: the schema's field names as keys, enums by
/// member name, `hash` as an array of bytes, an absent `timing`, `min_us`,
/// `max_us` or `limit` as `null`, and every field of a `MaxSize` row, defaults
/// included. A member's `streams` is an array of `no`, `form`, `element` and
/// `max_sizes` objects, with an absent `element` as `null`; it is `[]` for a
/// member with no stream and for a file written before the field existed.
/// An instance row of a nested member has a `nested_in` object of `outer`,
/// `member` and, for the indexed form, `index`; another row has no
/// `nested_in` key, and the named form has no `index` key, as in `flatc`.
/// The serialized object prints its keys in alphabetical order.
/// A payload's `type_name` is printed as it is stored.
pub fn to_json(catalog: CatalogRef<'_>) -> planus::Result<Value> {
    let mut interfaces = Vec::new();
    for interface in catalog.interfaces()? {
        let interface = interface?;
        let mut members = Vec::new();
        for member in interface.members()? {
            let member = member?;
            let mut payloads = Vec::new();
            for payload in member.payloads()? {
                let payload = payload?;
                payloads.push(json!({
                    "role": payload.role()?,
                    "type_name": payload.type_name()?,
                    "max_sizes": size_rows(payload.max_sizes()?)?,
                }));
            }
            let mut streams = Vec::new();
            if let Some(entries) = member.streams()? {
                for stream in entries {
                    let stream = stream?;
                    streams.push(json!({
                        "no": stream.no()?,
                        "form": stream_form_name(stream.form()?),
                        "element": stream.element()?,
                        "max_sizes": size_rows(stream.max_sizes()?)?,
                    }));
                }
            }
            let timing = match member.timing()? {
                Some(t) => json!({
                    "mode": timing_mode_name(t.mode()?),
                    "min_us": t.min_us()?,
                    "max_us": t.max_us()?,
                }),
                None => Value::Null,
            };
            members.push(json!({
                "name": member.name()?,
                "ordinal": member.ordinal()?,
                "kind": kind_name(member.kind()?),
                "payloads": payloads,
                "timing": timing,
                "limit": member.limit()?,
                "streams": streams,
            }));
        }
        let mut row = json!({
            "name": interface.name()?,
            "number": interface.number()?,
            "provisional": interface.provisional()?,
            "members": members,
            "reserved_ordinals": interface.reserved_ordinals()?.iter().collect::<Vec<u32>>(),
        });
        // Absent for an instance row and in a file written before the field.
        if let Some(hash) = interface.hash()? {
            row["hash"] = json!(hash);
        }
        if let Some(earlier) = interface.compatible()? {
            let mut hashes = Vec::new();
            for entry in earlier {
                hashes.push(entry?.hash()?);
            }
            row["compatible"] = json!(hashes);
        }
        // Present only for an instance row, and `index` only for the
        // indexed form, as `flatc` prints the table.
        if let Some(of) = interface.nested_in()? {
            let mut nested_in = json!({ "outer": of.outer()?, "member": of.member()? });
            if let Some(index) = of.index()? {
                nested_in["index"] = json!(index);
            }
            row["nested_in"] = nested_in;
        }
        interfaces.push(row);
    }
    let mut retired = Vec::new();
    for entry in catalog.retired()? {
        let entry = entry?;
        retired.push(json!({ "name": entry.name()?, "number": entry.number()? }));
    }
    let mut compatible = Vec::new();
    if let Some(earlier) = catalog.compatible()? {
        for entry in earlier {
            compatible.push(entry?.hash()?);
        }
    }
    Ok(json!({
        "version": catalog.version()?,
        "name": catalog.name()?,
        "hash": catalog.hash()?,
        "toolchain": catalog.toolchain()?,
        "interfaces": interfaces,
        "retired": retired,
        "compatible": compatible,
    }))
}

/// Every row of one `max_sizes` list, every field included.
fn size_rows<'a>(
    sizes: impl IntoIterator<Item = planus::Result<MaxSizeRef<'a>>>,
) -> planus::Result<Vec<Value>> {
    let mut rows = Vec::new();
    for size in sizes {
        let size = size?;
        rows.push(json!({
            "encoding": encoding_name(size.encoding()?),
            "bytes": size.bytes()?,
            "state": state_name(size.state()?),
            "cause": cause_name(size.cause()?),
        }));
    }
    Ok(rows)
}

fn stream_form_name(form: StreamForm) -> &'static str {
    match form {
        StreamForm::Elements => "Elements",
        StreamForm::Bytes => "Bytes",
        StreamForm::Text => "Text",
    }
}

fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Signal => "Signal",
        Kind::Event => "Event",
        Kind::Command => "Command",
        Kind::Query => "Query",
        Kind::Fixed => "Fixed",
    }
}

fn encoding_name(encoding: Encoding) -> &'static str {
    match encoding {
        Encoding::Proto3 => "Proto3",
        Encoding::FlatBuffers => "FlatBuffers",
        Encoding::Podbuf => "Podbuf",
    }
}

fn timing_mode_name(mode: TimingMode) -> &'static str {
    match mode {
        TimingMode::Unspecified => "Unspecified",
        TimingMode::StrictPeriodic => "StrictPeriodic",
        TimingMode::Range => "Range",
    }
}

fn state_name(state: SizeStateTag) -> &'static str {
    match state {
        SizeStateTag::Bounded => "Bounded",
        SizeStateTag::Unbounded => "Unbounded",
    }
}

fn cause_name(cause: UnboundedCause) -> &'static str {
    match cause {
        UnboundedCause::Unspecified => "Unspecified",
        UnboundedCause::Member => "Member",
        UnboundedCause::Untyped => "Untyped",
        UnboundedCause::Layout => "Layout",
        UnboundedCause::Aggregate => "Aggregate",
        UnboundedCause::Exempt => "Exempt",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Catalog, EarlierCatalog, Interface, MaxSize, Member, NestedOf, Payload, RetiredInterface,
        SCHEMA_VERSION, StreamPayload, Timing, verify,
    };

    #[test]
    fn the_view_uses_schema_names_and_enum_members() {
        let catalog = Catalog {
            version: SCHEMA_VERSION,
            name: "p".to_owned(),
            hash: vec![1, 2],
            toolchain: "0.0.0".to_owned(),
            interfaces: vec![Interface {
                name: "I".to_owned(),
                number: 1,
                provisional: true,
                members: vec![Member {
                    name: "m".to_owned(),
                    ordinal: 1,
                    kind: Kind::Query,
                    payloads: vec![Payload {
                        role: "request".to_owned(),
                        type_name: "Point".to_owned(),
                        max_sizes: vec![
                            MaxSize {
                                encoding: Encoding::Proto3,
                                bytes: 12,
                                state: SizeStateTag::Bounded,
                                cause: UnboundedCause::Unspecified,
                            },
                            MaxSize {
                                encoding: Encoding::FlatBuffers,
                                bytes: 0,
                                state: SizeStateTag::Unbounded,
                                cause: UnboundedCause::Layout,
                            },
                        ],
                    }],
                    timing: None,
                    limit: None,
                    streams: None,
                }],
                reserved_ordinals: vec![],
                hash: None,
                compatible: None,
                nested_in: None,
            }],
            retired: vec![],
            compatible: None,
        };
        let bytes = crate::finish(&catalog);
        let json = to_json(verify(&bytes).unwrap()).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "version": 1,
                "name": "p",
                "hash": [1, 2],
                "toolchain": "0.0.0",
                "interfaces": [{
                    "name": "I",
                    "number": 1,
                    "provisional": true,
                    "members": [{
                        "name": "m",
                        "ordinal": 1,
                        "kind": "Query",
                        "payloads": [{
                            "role": "request",
                            "type_name": "Point",
                            "max_sizes": [
                                { "encoding": "Proto3", "bytes": 12, "state": "Bounded", "cause": "Unspecified" },
                                { "encoding": "FlatBuffers", "bytes": 0, "state": "Unbounded", "cause": "Layout" }
                            ]
                        }],
                        "timing": null,
                        "limit": null,
                        "streams": []
                    }],
                    "reserved_ordinals": []
                }],
                "retired": [],
                "compatible": []
            })
        );
    }

    #[test]
    fn the_view_writes_a_present_timing_and_the_retired_list() {
        let catalog = Catalog {
            version: SCHEMA_VERSION,
            name: "p".to_owned(),
            hash: vec![],
            toolchain: "0.0.0".to_owned(),
            interfaces: vec![Interface {
                name: "I".to_owned(),
                number: 2,
                provisional: false,
                members: vec![Member {
                    name: "tick".to_owned(),
                    ordinal: 3,
                    kind: Kind::Signal,
                    payloads: vec![],
                    timing: Some(Box::new(Timing {
                        mode: TimingMode::Range,
                        min_us: Some("100".to_owned()),
                        max_us: None,
                    })),
                    limit: None,
                    streams: None,
                }],
                reserved_ordinals: vec![1, 2],
                hash: None,
                compatible: None,
                nested_in: None,
            }],
            retired: vec![RetiredInterface {
                name: "Old".to_owned(),
                number: 1,
            }],
            compatible: None,
        };
        let bytes = crate::finish(&catalog);
        let json = to_json(verify(&bytes).unwrap()).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "version": 1,
                "name": "p",
                "hash": [],
                "toolchain": "0.0.0",
                "interfaces": [{
                    "name": "I",
                    "number": 2,
                    "provisional": false,
                    "members": [{
                        "name": "tick",
                        "ordinal": 3,
                        "kind": "Signal",
                        "payloads": [],
                        "timing": { "mode": "Range", "min_us": "100", "max_us": null },
                        "limit": null,
                        "streams": []
                    }],
                    "reserved_ordinals": [1, 2]
                }],
                "retired": [{ "name": "Old", "number": 1 }],
                "compatible": []
            })
        );
    }

    #[test]
    fn the_view_writes_the_back_reference_of_an_instance_row() {
        let row = |name: &str, number: u32, nested_in: Option<NestedOf>| Interface {
            name: name.to_owned(),
            number,
            provisional: false,
            members: vec![],
            reserved_ordinals: vec![],
            hash: None,
            compatible: None,
            nested_in: nested_in.map(Box::new),
        };
        let catalog = Catalog {
            version: SCHEMA_VERSION,
            name: "p".to_owned(),
            hash: vec![],
            toolchain: "0.0.0".to_owned(),
            interfaces: vec![
                row("Screen", 3, None),
                row(
                    "Screen.slot0",
                    5,
                    Some(NestedOf {
                        outer: 3,
                        member: "slot0".to_owned(),
                        index: None,
                    }),
                ),
                row(
                    "Screen.slots.1",
                    8,
                    Some(NestedOf {
                        outer: 3,
                        member: "slots".to_owned(),
                        index: Some(1),
                    }),
                ),
            ],
            retired: vec![],
            compatible: None,
        };
        let bytes = crate::finish(&catalog);
        let json = to_json(verify(&bytes).unwrap()).unwrap();
        let row_json = |name: &str, number: u32| {
            serde_json::json!({
                "name": name,
                "number": number,
                "provisional": false,
                "members": [],
                "reserved_ordinals": []
            })
        };
        let mut slot0 = row_json("Screen.slot0", 5);
        slot0["nested_in"] = serde_json::json!({ "outer": 3, "member": "slot0" });
        let mut slots1 = row_json("Screen.slots.1", 8);
        slots1["nested_in"] = serde_json::json!({ "outer": 3, "member": "slots", "index": 1 });
        assert_eq!(
            json["interfaces"],
            serde_json::json!([row_json("Screen", 3), slot0, slots1])
        );
    }

    #[test]
    fn the_view_writes_the_limit_or_null() {
        let member = |name: &str, ordinal: u32, limit: Option<u32>| Member {
            name: name.to_owned(),
            ordinal,
            kind: Kind::Command,
            payloads: vec![],
            timing: None,
            limit,
            streams: None,
        };
        let catalog = Catalog {
            version: SCHEMA_VERSION,
            name: "p".to_owned(),
            hash: vec![],
            toolchain: "0.0.0".to_owned(),
            interfaces: vec![Interface {
                name: "I".to_owned(),
                number: 1,
                provisional: false,
                members: vec![member("set", 1, Some(64)), member("reset", 2, None)],
                reserved_ordinals: vec![],
                hash: None,
                compatible: None,
                nested_in: None,
            }],
            retired: vec![],
            compatible: None,
        };
        let bytes = crate::finish(&catalog);
        let json = to_json(verify(&bytes).unwrap()).unwrap();
        let members = &json["interfaces"][0]["members"];
        assert_eq!(members[0]["limit"], serde_json::json!(64));
        assert_eq!(members[1]["limit"], Value::Null);
        // A missing key also indexes as null, so check that the key is there.
        assert!(members[1].as_object().unwrap().contains_key("limit"));
    }

    #[test]
    fn the_view_writes_each_stream_entry_and_a_null_element() {
        let catalog = Catalog {
            version: SCHEMA_VERSION,
            name: "p".to_owned(),
            hash: vec![],
            toolchain: "0.0.0".to_owned(),
            interfaces: vec![Interface {
                name: "I".to_owned(),
                number: 1,
                provisional: false,
                members: vec![Member {
                    name: "rebalance".to_owned(),
                    ordinal: 1,
                    kind: Kind::Query,
                    payloads: vec![],
                    timing: None,
                    limit: None,
                    streams: Some(vec![
                        StreamPayload {
                            no: 0,
                            form: StreamForm::Elements,
                            element: Some("veh.cluster.FaultEvent".to_owned()),
                            max_sizes: vec![MaxSize {
                                encoding: Encoding::Proto3,
                                bytes: 6,
                                state: SizeStateTag::Bounded,
                                cause: UnboundedCause::Unspecified,
                            }],
                        },
                        StreamPayload {
                            no: 1,
                            form: StreamForm::Bytes,
                            element: None,
                            max_sizes: vec![],
                        },
                    ]),
                }],
                reserved_ordinals: vec![],
                hash: None,
                compatible: None,
                nested_in: None,
            }],
            retired: vec![],
            compatible: None,
        };
        let bytes = crate::finish(&catalog);
        let json = to_json(verify(&bytes).unwrap()).unwrap();
        assert_eq!(
            json["interfaces"][0]["members"][0]["streams"],
            serde_json::json!([
                {
                    "no": 0,
                    "form": "Elements",
                    "element": "veh.cluster.FaultEvent",
                    "max_sizes": [
                        { "encoding": "Proto3", "bytes": 6, "state": "Bounded", "cause": "Unspecified" }
                    ]
                },
                { "no": 1, "form": "Bytes", "element": null, "max_sizes": [] }
            ])
        );
        // A missing key also indexes as null, so check that the key is there.
        let entry = json["interfaces"][0]["members"][0]["streams"][1].as_object();
        assert!(entry.unwrap().contains_key("element"));
    }

    #[test]
    fn the_view_lists_the_compatible_hashes_in_order() {
        let catalog = Catalog {
            version: SCHEMA_VERSION,
            name: "p".to_owned(),
            hash: vec![],
            toolchain: "0.0.0".to_owned(),
            interfaces: vec![],
            retired: vec![],
            // A descending list, so sorting it would fail the test.
            compatible: Some(vec![
                EarlierCatalog { hash: vec![2, 2] },
                EarlierCatalog { hash: vec![1, 1] },
            ]),
        };
        let bytes = crate::finish(&catalog);
        let json = to_json(verify(&bytes).unwrap()).unwrap();
        assert_eq!(json["compatible"], serde_json::json!([[2, 2], [1, 1]]));
    }

    /// Every value of each enum the view renders, against the member name
    /// the schema gives it. planus generates `ENUM_VALUES` and a derived
    /// `Debug` from the schema, so the `Debug` text is the schema member
    /// name and is not computed by the functions under test: two swapped
    /// arms in one of them make this test fail.
    #[test]
    fn every_enum_value_renders_as_its_schema_member_name() {
        for value in Kind::ENUM_VALUES {
            assert_eq!(kind_name(value), format!("{value:?}"));
        }
        for value in Encoding::ENUM_VALUES {
            assert_eq!(encoding_name(value), format!("{value:?}"));
        }
        for value in TimingMode::ENUM_VALUES {
            assert_eq!(timing_mode_name(value), format!("{value:?}"));
        }
        for value in SizeStateTag::ENUM_VALUES {
            assert_eq!(state_name(value), format!("{value:?}"));
        }
        for value in UnboundedCause::ENUM_VALUES {
            assert_eq!(cause_name(value), format!("{value:?}"));
        }
        for value in StreamForm::ENUM_VALUES {
            assert_eq!(stream_form_name(value), format!("{value:?}"));
        }
    }
}

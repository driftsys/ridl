//! Spec D-8: every reader checks the identifier and the version first, then
//! walks the whole buffer through checked accessors; a buffer that fails is
//! rejected as a whole.

use planus::ReadAsRoot;
use ridl_descriptor::{
    Catalog, CatalogRef, EarlierCatalog, Encoding, FILE_IDENTIFIER, Interface, Kind, MaxSize,
    Member, NestedOf, Payload, RetiredInterface, SCHEMA_VERSION, SizeStateTag, StreamForm,
    StreamPayload, Timing, TimingMode, UnboundedCause, VerifyError, finish, verify,
};

fn minimal(version: u32) -> Vec<u8> {
    let catalog = Catalog {
        version,
        name: "p".to_owned(),
        hash: vec![0u8; 32],
        toolchain: "0.0.0".to_owned(),
        interfaces: vec![],
        retired: vec![],
        compatible: None,
    };
    finish(&catalog)
}

#[test]
fn verify_is_total_over_arbitrary_bytes() {
    fn probe(bytes: &[u8]) {
        if let Ok(view) = verify(bytes) {
            // Conversion reads every field, including all nested tables.
            let catalog = Catalog::try_from(view).expect("a verified catalog decodes");
            let encoded = finish(&catalog);
            assert!(verify(&encoded).is_ok(), "re-encoding verifies: {bytes:?}");
        }
    }

    for len in 0..=2 {
        for n in 0..(1usize << (8 * len)) {
            probe(&n.to_le_bytes()[..len]);
        }
    }
    for len in [3, 4, 7, 8, 15, 16, 31, 32, 63, 64, 127, 256] {
        for byte in [0, 0xff, 0x80, 0x55, 0xaa] {
            let mut bytes = vec![byte; len];
            probe(&bytes);
            if len >= 8 {
                // Preserve the identifier so the body reader is also reached.
                bytes[4..8].copy_from_slice(&FILE_IDENTIFIER);
                probe(&bytes);
            }
        }
        let mut bytes: Vec<_> = (0..len).map(|i| i as u8).collect();
        probe(&bytes);
        if len >= 8 {
            bytes[4..8].copy_from_slice(&FILE_IDENTIFIER);
            probe(&bytes);
        }
    }
    for mut bytes in [
        minimal(SCHEMA_VERSION),
        nested(),
        full(),
        full_with(Shape {
            provisional: false,
            timing: false,
            ..Shape::FULL
        }),
    ] {
        verify(&bytes).expect("the seed verifies");
        probe(&bytes);
        for end in 0..bytes.len() {
            probe(&bytes[..end]);
        }
        for at in 0..bytes.len() {
            let original = bytes[at];
            // Boundary values and bit flips bound the owned conversion work.
            let replacements = [
                0, 1, 2, 3, 4, 7, 8, 15, 16, 31, 32, 63, 64, 127, 128, 254, 255,
            ];
            for replacement in replacements
                .into_iter()
                .chain((0..8).map(|bit| original ^ (1 << bit)))
            {
                bytes[at] = replacement;
                probe(&bytes);
            }
            bytes[at] = original;
        }
    }
}

#[test]
fn a_finished_buffer_verifies() {
    let bytes = minimal(SCHEMA_VERSION);
    let catalog = verify(&bytes).expect("verifies");
    assert_eq!(catalog.name().unwrap(), "p");
}

#[test]
fn finish_writes_the_root_offset_then_the_identifier() {
    let bytes = minimal(SCHEMA_VERSION);
    assert_eq!(&bytes[4..8], &FILE_IDENTIFIER);
    // The root offset at 0..4 is relative to byte 0 and points at the root
    // table, whose first 4 bytes are a signed offset back to its vtable.
    let root = u32::from_le_bytes(bytes[0..4].try_into().unwrap()) as usize;
    assert!(root >= 8 && root + 4 <= bytes.len(), "root offset {root}");
    let to_vtable = i32::from_le_bytes(bytes[root..root + 4].try_into().unwrap());
    let vtable = (root as i64 - i64::from(to_vtable)) as usize;
    assert!(vtable + 4 <= bytes.len(), "vtable at {vtable}");
    let table_size = u16::from_le_bytes(bytes[vtable + 2..vtable + 4].try_into().unwrap());
    assert!(table_size >= 4 && root + usize::from(table_size) <= bytes.len());
    assert!(verify(&bytes).is_ok());
}

#[test]
fn a_buffer_shorter_than_the_header_is_too_short() {
    assert!(matches!(verify(&[0, 0, 0]), Err(VerifyError::TooShort(3))));
    // 4 to 7 bytes hold a root offset but not the whole identifier.
    for len in 4..8 {
        let bytes = vec![0u8; len];
        assert!(
            matches!(verify(&bytes), Err(VerifyError::TooShort(n)) if n == len),
            "{len} bytes"
        );
    }
}

#[test]
fn a_foreign_identifier_is_rejected_before_any_read() {
    let mut bytes = minimal(SCHEMA_VERSION);
    bytes[4..8].copy_from_slice(b"RDLS");
    assert!(matches!(verify(&bytes), Err(VerifyError::WrongIdentifier(id)) if &id == b"RDLS"));
}

#[test]
fn version_zero_is_rejected() {
    // 0 is what a missing `version` field reads as.
    let bytes = minimal(0);
    assert!(matches!(verify(&bytes), Err(VerifyError::WrongVersion(0))));
}

#[test]
fn the_identifier_is_checked_before_the_body() {
    let mut bytes = minimal(SCHEMA_VERSION);
    bytes[4..8].copy_from_slice(b"RDLS");
    let past_the_end = bytes.len() as u32 + 64;
    bytes[0..4].copy_from_slice(&past_the_end.to_le_bytes());
    assert!(matches!(verify(&bytes), Err(VerifyError::WrongIdentifier(id)) if &id == b"RDLS"));
}

#[test]
fn the_version_is_checked_before_the_walk() {
    let mut bytes = minimal(SCHEMA_VERSION + 1);
    let name = field(&bytes, root(&bytes), CATALOG_NAME);
    point_past_the_end(&mut bytes, name);
    assert!(matches!(verify(&bytes), Err(VerifyError::WrongVersion(v)) if v == SCHEMA_VERSION + 1));
}

#[test]
fn an_unknown_version_is_rejected() {
    let bytes = minimal(SCHEMA_VERSION + 1);
    assert!(matches!(verify(&bytes), Err(VerifyError::WrongVersion(v)) if v == SCHEMA_VERSION + 1));
}

#[test]
fn a_truncated_buffer_is_rejected() {
    let bytes = minimal(SCHEMA_VERSION);
    let cut = &bytes[..bytes.len() - 6];
    assert!(matches!(verify(cut), Err(VerifyError::Invalid(_))));
}

/// A catalog with one table at every nesting level, whose deepest string,
/// the payload's type name, is the marker [`DEEP`].
fn nested() -> Vec<u8> {
    finish(&Catalog {
        version: SCHEMA_VERSION,
        name: "p".to_owned(),
        hash: vec![0u8; 32],
        toolchain: "0.0.0".to_owned(),
        interfaces: vec![Interface {
            name: "I".to_owned(),
            number: 1,
            provisional: false,
            members: vec![Member {
                name: "m".to_owned(),
                ordinal: 1,
                kind: Kind::Signal,
                payloads: vec![Payload {
                    role: "value".to_owned(),
                    type_name: DEEP.to_owned(),
                    max_sizes: vec![MaxSize {
                        encoding: Encoding::FlatBuffers,
                        bytes: 4,
                        state: SizeStateTag::Bounded,
                        cause: UnboundedCause::Unspecified,
                    }],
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
    })
}

const DEEP: &str = "DeepTypeNameMarker";

#[test]
fn a_damaged_nested_string_is_rejected_although_the_root_reads() {
    let mut bytes = nested();
    assert!(verify(&bytes).is_ok());
    // A FlatBuffers string is a u32 length followed by the bytes; give the
    // payload's type name a length that runs past the end of the buffer.
    let at = bytes
        .windows(DEEP.len())
        .position(|w| w == DEEP.as_bytes())
        .expect("the marker is in the buffer");
    let past_the_end = bytes.len() as u32;
    bytes[at - 4..at].copy_from_slice(&past_the_end.to_le_bytes());
    // The root table and every root-level field still read: only the walk
    // over the nested tables finds the damage.
    let root = CatalogRef::read_as_root(&bytes).expect("the root still reads");
    assert_eq!(root.version().unwrap(), SCHEMA_VERSION);
    assert_eq!(root.name().unwrap(), "p");
    assert_eq!(root.toolchain().unwrap(), "0.0.0");
    assert!(matches!(verify(&bytes), Err(VerifyError::Invalid(_))));
}

#[test]
fn a_flipped_offset_is_rejected_as_a_whole() {
    let mut bytes = minimal(SCHEMA_VERSION);
    // The root uoffset at 0..4 points at the table; send it past the end.
    let past_the_end = bytes.len() as u32 + 64;
    bytes[0..4].copy_from_slice(&past_the_end.to_le_bytes());
    assert!(matches!(verify(&bytes), Err(VerifyError::Invalid(_))));
}

#[test]
fn the_error_names_its_cause() {
    assert_eq!(
        VerifyError::WrongIdentifier(*b"RDLS").to_string(),
        r#"not a catalog descriptor: file identifier "RDLS", expected "RDLC""#
    );
    assert_eq!(
        VerifyError::WrongVersion(9).to_string(),
        format!("catalog descriptor version 9; this toolchain reads version {SCHEMA_VERSION}")
    );
    assert_eq!(
        VerifyError::TooShort(3).to_string(),
        "3 bytes is shorter than a catalog descriptor header"
    );
}

// Field-by-field damage. Each case below damages exactly one field that
// `walk` reads, in a buffer whose root table and version still read, so
// only the walk's read of that one field can reject it.

/// A catalog in which every vector of tables holds two elements, and the
/// last element of each has every field `walk` reads present, the
/// interface's `nested_in` back reference included: every enum
/// there holds a value other than its default, because planus leaves a field
/// that holds its default out of the table. [`full_with`] varies the fields
/// of [`Shape`]; see [`Fixture`].
fn full() -> Vec<u8> {
    full_with(Shape::FULL)
}

/// The fields [`full_with`] can leave out. planus leaves a scalar that holds
/// its default (`false`, 0) out of the table, and an absent option too.
#[derive(Clone, Copy)]
struct Shape {
    /// The last interface's `provisional`.
    provisional: bool,
    /// Whether the last member has a timing.
    timing: bool,
    /// The back reference's `outer`.
    outer: u32,
    /// The back reference's `index`.
    index: Option<u32>,
    /// The `number` of each retired interface.
    retired_number: u32,
}

impl Shape {
    const FULL: Self = Self {
        provisional: true,
        timing: true,
        outer: 3,
        index: Some(1),
        retired_number: 2,
    };
}

fn full_with(shape: Shape) -> Vec<u8> {
    let Shape {
        provisional,
        timing,
        outer,
        index,
        retired_number,
    } = shape;
    finish(&Catalog {
        version: SCHEMA_VERSION,
        name: "p".to_owned(),
        hash: vec![0u8; 32],
        toolchain: "0.0.0".to_owned(),
        interfaces: vec![
            Interface {
                name: "I0".to_owned(),
                number: 3,
                provisional: false,
                members: vec![],
                reserved_ordinals: vec![],
                hash: None,
                compatible: None,
                nested_in: None,
            },
            Interface {
                name: "I".to_owned(),
                number: 1,
                provisional,
                members: vec![
                    Member {
                        name: "m0".to_owned(),
                        ordinal: 2,
                        kind: Kind::Signal,
                        payloads: vec![],
                        timing: None,
                        limit: None,
                        streams: None,
                    },
                    Member {
                        name: "m".to_owned(),
                        ordinal: 1,
                        kind: Kind::Event,
                        payloads: vec![
                            Payload {
                                role: "r0".to_owned(),
                                type_name: "T0".to_owned(),
                                max_sizes: vec![],
                            },
                            Payload {
                                role: "value".to_owned(),
                                type_name: "T".to_owned(),
                                max_sizes: vec![
                                    MaxSize {
                                        encoding: Encoding::Proto3,
                                        bytes: 0,
                                        state: SizeStateTag::Bounded,
                                        cause: UnboundedCause::Unspecified,
                                    },
                                    MaxSize {
                                        encoding: Encoding::FlatBuffers,
                                        bytes: 4,
                                        state: SizeStateTag::Unbounded,
                                        cause: UnboundedCause::Member,
                                    },
                                ],
                            },
                        ],
                        timing: timing.then(|| {
                            Box::new(Timing {
                                mode: TimingMode::StrictPeriodic,
                                min_us: Some("1".to_owned()),
                                max_us: Some("2".to_owned()),
                            })
                        }),
                        limit: Some(7),
                        // The walk checks structure, not meaning: the last
                        // entry holds a non-default `no` and `form` and an
                        // `element`, so every one of its fields is written
                        // and a case can damage it.
                        streams: Some(vec![
                            StreamPayload {
                                no: 0,
                                form: StreamForm::Elements,
                                element: Some("E0".to_owned()),
                                max_sizes: vec![],
                            },
                            StreamPayload {
                                no: 2,
                                form: StreamForm::Text,
                                element: Some("E".to_owned()),
                                max_sizes: vec![
                                    MaxSize {
                                        encoding: Encoding::Proto3,
                                        bytes: 8,
                                        state: SizeStateTag::Bounded,
                                        cause: UnboundedCause::Unspecified,
                                    },
                                    MaxSize {
                                        encoding: Encoding::Podbuf,
                                        bytes: 9,
                                        state: SizeStateTag::Bounded,
                                        cause: UnboundedCause::Unspecified,
                                    },
                                ],
                            },
                        ]),
                    },
                ],
                reserved_ordinals: vec![5, 6],
                hash: Some(vec![3; 32]),
                compatible: Some(vec![
                    EarlierCatalog { hash: vec![4; 32] },
                    EarlierCatalog { hash: vec![5; 32] },
                ]),
                nested_in: Some(Box::new(NestedOf {
                    outer,
                    member: "slots".to_owned(),
                    index,
                })),
            },
        ],
        retired: vec![
            RetiredInterface {
                name: "R0".to_owned(),
                number: retired_number,
            },
            RetiredInterface {
                name: "R".to_owned(),
                number: retired_number,
            },
        ],
        compatible: Some(vec![
            EarlierCatalog { hash: vec![1; 32] },
            EarlierCatalog { hash: vec![2; 32] },
        ]),
    })
}

// Field slots, in schema order (`schema/catalog.fbs`).
const CATALOG_NAME: usize = 1;
const CATALOG_HASH: usize = 2;
const CATALOG_TOOLCHAIN: usize = 3;
const CATALOG_INTERFACES: usize = 4;
const CATALOG_RETIRED: usize = 5;
const INTERFACE_NAME: usize = 0;
const INTERFACE_NUMBER: usize = 1;
const INTERFACE_PROVISIONAL: usize = 2;
const INTERFACE_MEMBERS: usize = 3;
const INTERFACE_RESERVED: usize = 4;
const INTERFACE_NESTED_IN: usize = 5;
const INTERFACE_HASH: usize = 6;
const INTERFACE_COMPATIBLE: usize = 7;
const NESTED_OUTER: usize = 0;
const NESTED_MEMBER: usize = 1;
const NESTED_INDEX: usize = 2;
const MEMBER_NAME: usize = 0;
const MEMBER_ORDINAL: usize = 1;
const MEMBER_KIND: usize = 2;
const MEMBER_PAYLOADS: usize = 3;
const MEMBER_TIMING: usize = 4;
const MEMBER_LIMIT: usize = 5;
const MEMBER_STREAMS: usize = 6;
const STREAM_NO: usize = 0;
const STREAM_FORM: usize = 1;
const STREAM_ELEMENT: usize = 2;
const STREAM_MAX_SIZES: usize = 3;
const TIMING_MODE: usize = 0;
const TIMING_MIN_US: usize = 1;
const TIMING_MAX_US: usize = 2;
const PAYLOAD_ROLE: usize = 0;
const PAYLOAD_TYPE_NAME: usize = 1;
const PAYLOAD_MAX_SIZES: usize = 2;
const SIZE_ENCODING: usize = 0;
const SIZE_BYTES: usize = 1;
const SIZE_STATE: usize = 2;
const SIZE_CAUSE: usize = 3;
const RETIRED_NAME: usize = 0;
const RETIRED_NUMBER: usize = 1;
const CATALOG_COMPATIBLE: usize = 6;
const EARLIER_HASH: usize = 0;

fn u32_at(bytes: &[u8], at: usize) -> usize {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize
}

/// The position of the root table.
fn root(bytes: &[u8]) -> usize {
    u32_at(bytes, 0)
}

/// The position of the vtable entry for `slot` of the table at `table`, or
/// `None` when the vtable ends before it.
fn try_vtable_entry(bytes: &[u8], table: usize, slot: usize) -> Option<usize> {
    let back = i32::from_le_bytes(bytes[table..table + 4].try_into().unwrap());
    let vtable = (table as i64 - i64::from(back)) as usize;
    let size = u16::from_le_bytes(bytes[vtable..vtable + 2].try_into().unwrap()) as usize;
    let entry = vtable + 4 + 2 * slot;
    (entry + 2 <= vtable + size).then_some(entry)
}

/// The position of the vtable entry for `slot` of the table at `table`.
fn vtable_entry(bytes: &[u8], table: usize, slot: usize) -> usize {
    try_vtable_entry(bytes, table, slot).unwrap_or_else(|| panic!("slot {slot} is past the vtable"))
}

/// Whether field `slot` of the table at `table` is present.
fn has_field(bytes: &[u8], table: usize, slot: usize) -> bool {
    try_vtable_entry(bytes, table, slot)
        .is_some_and(|entry| u16::from_le_bytes(bytes[entry..entry + 2].try_into().unwrap()) != 0)
}

/// The position of field `slot` of the table at `table`.
fn field(bytes: &[u8], table: usize, slot: usize) -> usize {
    let entry = vtable_entry(bytes, table, slot);
    let offset = u16::from_le_bytes(bytes[entry..entry + 2].try_into().unwrap()) as usize;
    assert_ne!(offset, 0, "slot {slot} is absent from the table");
    table + offset
}

/// The position an offset field at `at` points to.
fn follow(bytes: &[u8], at: usize) -> usize {
    at + u32_at(bytes, at)
}

/// The position of the last table in the vector field `slot`. The cases
/// damage the last of two or more elements, so a walk that stops after the
/// first element of a vector misses the damage.
fn last_in(bytes: &[u8], table: usize, slot: usize) -> usize {
    let vector = follow(bytes, field(bytes, table, slot));
    let len = u32_at(bytes, vector);
    assert!(len >= 2, "slot {slot}: the fixture has {len} elements");
    follow(bytes, vector + 4 * len)
}

/// Makes the offset field at `at` point past the end of the buffer.
fn point_past_the_end(bytes: &mut [u8], at: usize) {
    let past_the_end = bytes.len() as u32;
    bytes[at..at + 4].copy_from_slice(&past_the_end.to_le_bytes());
}

/// One way to damage one field.
enum Damage {
    /// An offset field (a string, a vector or a table) points past the end.
    Offset,
    /// An enum field holds a tag its enum does not define.
    Tag,
    /// The vtable places a scalar field past the end of the buffer.
    Scalar,
}

fn damage(bytes: &mut [u8], table: usize, slot: usize, how: Damage) {
    match how {
        Damage::Offset => {
            let at = field(bytes, table, slot);
            point_past_the_end(bytes, at);
        }
        Damage::Tag => {
            let at = field(bytes, table, slot);
            bytes[at] = 200;
        }
        Damage::Scalar => {
            field(bytes, table, slot);
            let entry = vtable_entry(bytes, table, slot);
            bytes[entry..entry + 2].copy_from_slice(&u16::MAX.to_le_bytes());
        }
    }
}

/// Which buffer a case damages.
///
/// planus writes one vtable for every table whose vtable bytes are equal,
/// so a scalar case, which damages a vtable entry, damages every table that
/// shares that vtable, and the case would not show which read rejected the
/// buffer. Measured on these fixtures: a `NestedOf` with its three fields
/// shares its vtable with a `Payload`, and one with `outer` and `member` only
/// shares it with a `RetiredInterface` whose `number` is present. A scalar
/// case on the back reference therefore uses a buffer in which its vtable is
/// its own: `OuterZero` for `index`, and `NoIndex`, whose retired interfaces
/// have no `number`, for `outer`. An `Interface` (eight fields) and a `Member`
/// (seven fields) have vtables of different lengths and share none; the
/// scalar cases on them use `NoTiming` and `NotProvisional`, which date from
/// when the two had equal vtables.
#[derive(Clone, Copy)]
enum Fixture {
    /// Every field `walk` reads is present.
    Full,
    /// The member has no timing: its vtable keeps its length, and the timing
    /// entry holds 0.
    NoTiming,
    /// The interface is not provisional: its vtable keeps its length, and
    /// the provisional entry holds 0.
    NotProvisional,
    /// The back reference has no `index`, so its vtable is shorter, and the
    /// retired interfaces have no `number`.
    NoIndex,
    /// The back reference's `outer` is 0, so its vtable entry holds 0.
    OuterZero,
}

/// The positions of the tables a case can damage.
struct Tables {
    catalog: usize,
    interface: usize,
    member: usize,
    timing: Option<usize>,
    payload: usize,
    size: usize,
    stream: usize,
    stream_size: usize,
    retired: usize,
    earlier: usize,
    earlier_interface: usize,
    nested_in: usize,
}

fn locate(bytes: &[u8]) -> Tables {
    let catalog = root(bytes);
    let interface = last_in(bytes, catalog, CATALOG_INTERFACES);
    let member = last_in(bytes, interface, INTERFACE_MEMBERS);
    let timing = has_field(bytes, member, MEMBER_TIMING)
        .then(|| follow(bytes, field(bytes, member, MEMBER_TIMING)));
    let payload = last_in(bytes, member, MEMBER_PAYLOADS);
    let size = last_in(bytes, payload, PAYLOAD_MAX_SIZES);
    let stream = last_in(bytes, member, MEMBER_STREAMS);
    let stream_size = last_in(bytes, stream, STREAM_MAX_SIZES);
    let retired = last_in(bytes, catalog, CATALOG_RETIRED);
    let earlier = last_in(bytes, catalog, CATALOG_COMPATIBLE);
    let earlier_interface = last_in(bytes, interface, INTERFACE_COMPATIBLE);
    let nested_in = follow(bytes, field(bytes, interface, INTERFACE_NESTED_IN));
    Tables {
        catalog,
        interface,
        member,
        timing,
        payload,
        size,
        stream,
        stream_size,
        retired,
        earlier,
        earlier_interface,
        nested_in,
    }
}

#[test]
fn every_field_the_walk_reads_is_checked() {
    use Damage::{Offset, Scalar, Tag};
    use Fixture::{Full, NoIndex, NoTiming, NotProvisional, OuterZero};

    type Pick = fn(&Tables) -> usize;
    let catalog: Pick = |t| t.catalog;
    let interface: Pick = |t| t.interface;
    let member: Pick = |t| t.member;
    let timing: Pick = |t| t.timing.expect("this fixture has timing");
    let payload: Pick = |t| t.payload;
    let size: Pick = |t| t.size;
    let stream: Pick = |t| t.stream;
    let stream_size: Pick = |t| t.stream_size;
    let retired: Pick = |t| t.retired;
    let earlier: Pick = |t| t.earlier;
    let earlier_interface: Pick = |t| t.earlier_interface;
    let nested_in: Pick = |t| t.nested_in;

    let cases = [
        ("catalog.name", Full, catalog, CATALOG_NAME, Offset),
        ("catalog.hash", Full, catalog, CATALOG_HASH, Offset),
        (
            "catalog.toolchain",
            Full,
            catalog,
            CATALOG_TOOLCHAIN,
            Offset,
        ),
        (
            "catalog.interfaces",
            Full,
            catalog,
            CATALOG_INTERFACES,
            Offset,
        ),
        ("catalog.retired", Full, catalog, CATALOG_RETIRED, Offset),
        ("interface.name", Full, interface, INTERFACE_NAME, Offset),
        (
            "interface.number",
            NoTiming,
            interface,
            INTERFACE_NUMBER,
            Scalar,
        ),
        (
            "interface.provisional",
            NoTiming,
            interface,
            INTERFACE_PROVISIONAL,
            Scalar,
        ),
        (
            "interface.members",
            Full,
            interface,
            INTERFACE_MEMBERS,
            Offset,
        ),
        (
            "interface.reserved_ordinals",
            Full,
            interface,
            INTERFACE_RESERVED,
            Offset,
        ),
        ("member.name", Full, member, MEMBER_NAME, Offset),
        (
            "member.ordinal",
            NotProvisional,
            member,
            MEMBER_ORDINAL,
            Scalar,
        ),
        ("member.kind", Full, member, MEMBER_KIND, Tag),
        ("member.payloads", Full, member, MEMBER_PAYLOADS, Offset),
        ("member.timing", Full, member, MEMBER_TIMING, Offset),
        ("member.limit", Full, member, MEMBER_LIMIT, Scalar),
        ("timing.mode", Full, timing, TIMING_MODE, Tag),
        ("timing.min_us", Full, timing, TIMING_MIN_US, Offset),
        ("timing.max_us", Full, timing, TIMING_MAX_US, Offset),
        ("payload.role", Full, payload, PAYLOAD_ROLE, Offset),
        (
            "payload.type_name",
            Full,
            payload,
            PAYLOAD_TYPE_NAME,
            Offset,
        ),
        (
            "payload.max_sizes",
            Full,
            payload,
            PAYLOAD_MAX_SIZES,
            Offset,
        ),
        ("size.encoding", Full, size, SIZE_ENCODING, Tag),
        ("size.bytes", Full, size, SIZE_BYTES, Scalar),
        ("size.state", Full, size, SIZE_STATE, Tag),
        ("size.cause", Full, size, SIZE_CAUSE, Tag),
        ("member.streams", Full, member, MEMBER_STREAMS, Offset),
        ("stream.no", Full, stream, STREAM_NO, Scalar),
        ("stream.form", Full, stream, STREAM_FORM, Tag),
        ("stream.element", Full, stream, STREAM_ELEMENT, Offset),
        ("stream.max_sizes", Full, stream, STREAM_MAX_SIZES, Offset),
        (
            "stream.size.encoding",
            Full,
            stream_size,
            SIZE_ENCODING,
            Tag,
        ),
        ("retired.name", Full, retired, RETIRED_NAME, Offset),
        ("retired.number", Full, retired, RETIRED_NUMBER, Scalar),
        (
            "catalog.compatible",
            Full,
            catalog,
            CATALOG_COMPATIBLE,
            Offset,
        ),
        ("earlier.hash", Full, earlier, EARLIER_HASH, Offset),
        (
            "interface.nested_in",
            Full,
            interface,
            INTERFACE_NESTED_IN,
            Offset,
        ),
        ("interface.hash", Full, interface, INTERFACE_HASH, Offset),
        (
            "interface.compatible",
            Full,
            interface,
            INTERFACE_COMPATIBLE,
            Offset,
        ),
        (
            "interface.compatible.hash",
            Full,
            earlier_interface,
            EARLIER_HASH,
            Offset,
        ),
        ("nested_in.outer", NoIndex, nested_in, NESTED_OUTER, Scalar),
        ("nested_in.member", Full, nested_in, NESTED_MEMBER, Offset),
        (
            "nested_in.index",
            OuterZero,
            nested_in,
            NESTED_INDEX,
            Scalar,
        ),
    ];
    let mut accepted = Vec::new();
    for (name, fixture, pick, slot, how) in cases {
        let mut bytes = match fixture {
            Full => full(),
            NoTiming => full_with(Shape {
                timing: false,
                ..Shape::FULL
            }),
            NotProvisional => full_with(Shape {
                provisional: false,
                ..Shape::FULL
            }),
            NoIndex => full_with(Shape {
                index: None,
                retired_number: 0,
                ..Shape::FULL
            }),
            OuterZero => full_with(Shape {
                outer: 0,
                ..Shape::FULL
            }),
        };
        assert!(verify(&bytes).is_ok(), "{name}: the clean buffer verifies");
        let table = pick(&locate(&bytes));
        damage(&mut bytes, table, slot, how);
        // The root and the version still read: the damage is below them.
        let view = CatalogRef::read_as_root(&bytes).expect("the root still reads");
        assert_eq!(view.version().unwrap(), SCHEMA_VERSION, "{name}");
        if !matches!(verify(&bytes), Err(VerifyError::Invalid(_))) {
            accepted.push(name);
        }
    }
    assert!(
        accepted.is_empty(),
        "verify accepted a buffer with one damaged field: {accepted:?}"
    );
}

/// A descriptor laid out as a toolchain wrote it before the `compatible`
/// field existed: the root table's vtable ends at `retired`.
fn buffer_without_compatible() -> Vec<u8> {
    let bytes = finish(&Catalog {
        version: SCHEMA_VERSION,
        name: "p".to_owned(),
        hash: vec![0u8; 32],
        toolchain: "0.0.0".to_owned(),
        interfaces: vec![],
        retired: vec![],
        compatible: None,
    });
    assert!(
        try_vtable_entry(&bytes, root(&bytes), CATALOG_COMPATIBLE).is_none(),
        "the vtable must end before the compatible slot"
    );
    bytes
}

#[test]
fn a_file_without_the_compatible_field_still_verifies() {
    let bytes = buffer_without_compatible();
    let catalog = verify(&bytes).unwrap();
    assert!(catalog.compatible().unwrap().is_none());
}

/// A descriptor laid out as a toolchain wrote it before a member's `limit`
/// field existed: the member's vtable ends at `timing`.
fn buffer_without_limit() -> Vec<u8> {
    let bytes = finish(&Catalog {
        version: SCHEMA_VERSION,
        name: "p".to_owned(),
        hash: vec![0u8; 32],
        toolchain: "0.0.0".to_owned(),
        interfaces: vec![Interface {
            name: "I".to_owned(),
            number: 1,
            provisional: false,
            members: vec![Member {
                name: "m".to_owned(),
                ordinal: 1,
                kind: Kind::Signal,
                payloads: vec![],
                timing: Some(Box::new(Timing {
                    mode: TimingMode::StrictPeriodic,
                    min_us: Some("1".to_owned()),
                    max_us: Some("1".to_owned()),
                })),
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
    });
    let interface = follow(
        &bytes,
        follow(&bytes, field(&bytes, root(&bytes), CATALOG_INTERFACES)) + 4,
    );
    let member = follow(
        &bytes,
        follow(&bytes, field(&bytes, interface, INTERFACE_MEMBERS)) + 4,
    );
    assert!(
        has_field(&bytes, member, MEMBER_TIMING),
        "the member must hold its timing"
    );
    assert!(
        try_vtable_entry(&bytes, member, MEMBER_LIMIT).is_none(),
        "the member's vtable must end before the limit slot"
    );
    bytes
}

#[test]
fn a_file_without_the_limit_field_still_verifies() {
    let bytes = buffer_without_limit();
    let catalog = verify(&bytes).unwrap();
    let interface = catalog.interfaces().unwrap().get(0).unwrap().unwrap();
    let member = interface.members().unwrap().get(0).unwrap().unwrap();
    assert_eq!(member.limit().unwrap(), None);
}

/// The veh-cluster corpus's catalog as the toolchain wrote it before a
/// member's `streams` field existed (`tests/fixtures/pre-streams.catalog.binfb`).
fn pre_streams() -> Vec<u8> {
    std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/pre-streams.catalog.binfb"),
    )
    .expect("the fixture is checked in")
}

#[test]
fn a_descriptor_written_before_streams_verifies_and_reads_no_streams() {
    let bytes = pre_streams();
    let catalog = verify(&bytes).expect("a file written before the field verifies");
    let mut members = 0;
    for interface in catalog.interfaces().unwrap() {
        let interface = interface.unwrap();
        assert!(interface.hash().unwrap().is_none());
        assert!(interface.compatible().unwrap().is_none());
        for member in interface.members().unwrap() {
            let member = member.unwrap();
            assert!(
                member.streams().unwrap().is_none(),
                "{}",
                member.name().unwrap()
            );
            members += 1;
        }
    }
    // The corpus declares stream members (`replayTrace`, `streamFaults`),
    // so a file of no members would prove nothing.
    assert!(members > 10, "{members} members");
}

/// With `std` off the crate still implements `core::error::Error` for
/// `VerifyError` and keeps its constants. This test runs in both feature
/// configurations (`just test` runs the crate with `std` off as well).
#[test]
fn the_error_type_and_the_constants_are_present_without_std() {
    let error: &dyn core::error::Error = &ridl_descriptor::VerifyError::TooShort(3);
    assert_eq!(
        error.to_string(),
        "3 bytes is shorter than a catalog descriptor header"
    );
    assert_eq!(ridl_descriptor::FILE_SUFFIX, ".catalog.binfb");
    assert_eq!(ridl_descriptor::FILE_IDENTIFIER, *b"RDLC");
    assert_eq!(ridl_descriptor::SCHEMA_VERSION, 1);
}

/// Asserts that `verify` accepts a hash of 32 bytes and names the place of any
/// other one. `hash` is not the content of another field of the buffer.
fn assert_hash_length_is_checked(bytes: &[u8], hash: &[u8], table: &str) {
    let result = verify(bytes);
    if hash.len() == 32 {
        assert!(result.is_ok());
        return;
    }
    let Err(VerifyError::Invalid(error)) = result else {
        panic!("a hash of {} bytes is refused", hash.len());
    };
    assert!(matches!(
        error.error_kind,
        planus::errors::ErrorKind::InvalidLength
    ));
    assert_eq!(error.source_location.type_, table);
    assert_eq!(error.source_location.method, "hash");
    let offset = error.source_location.byte_offset;
    assert_eq!(&bytes[offset..offset + hash.len()], hash);
}

#[test]
fn interface_hash_lengths_are_checked_when_present() {
    let bytes = nested();
    let mut catalog = Catalog::try_from(verify(&bytes).unwrap()).unwrap();
    assert!(catalog.interfaces[0].hash.is_none());
    for length in [32, 0, 31, 33] {
        let hash = vec![0xa5; length];
        catalog.interfaces[0].hash = Some(hash.clone());
        assert_hash_length_is_checked(&finish(&catalog), &hash, "Interface");
    }
}

#[cfg(feature = "std")]
#[test]
fn describe_prints_the_earlier_interface_hashes_when_present() {
    let bytes = nested();
    let mut catalog = Catalog::try_from(verify(&bytes).unwrap()).unwrap();
    let json = ridl_descriptor::describe::to_json(verify(&bytes).unwrap()).unwrap();
    assert!(json["interfaces"][0].get("compatible").is_none());
    catalog.interfaces[0].compatible = Some(vec![EarlierCatalog { hash: vec![7; 32] }]);
    let bytes = finish(&catalog);
    let json = ridl_descriptor::describe::to_json(verify(&bytes).unwrap()).unwrap();
    assert_eq!(
        json["interfaces"][0]["compatible"],
        serde_json::json!([vec![7; 32]])
    );
}

#[test]
fn earlier_interface_hash_lengths_are_checked_when_present() {
    let bytes = nested();
    let mut catalog = Catalog::try_from(verify(&bytes).unwrap()).unwrap();
    for length in [32, 0, 31, 33] {
        let hash = vec![0xa5; length];
        catalog.interfaces[0].compatible = Some(vec![
            EarlierCatalog { hash: vec![0; 32] },
            EarlierCatalog { hash: hash.clone() },
        ]);
        assert_hash_length_is_checked(&finish(&catalog), &hash, "EarlierCatalog");
    }
}

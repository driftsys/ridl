//! The FlatBuffers codec round trip — the codec's own `Done when`
//! (`docs/archive/2026-09-20-flatbuffers-codec-plan.md`).
//!
//! `generate` emits a `Payload<FlatBuffers>` implementation per root table
//! (design note D-1 as amended). This target compiles that output as a
//! program and runs it, because a compile proof shows only that the codec
//! type-checks: whether the bytes `encode` writes are the bytes `verify`
//! accepts and `decode` reads back is something only a run can say.
//!
//! What one round trip over `Report` runs: every scalar width, a string,
//! bytes, an enum, an enum set, a nested struct, a union's boxed arm, an
//! induced tuple, a fixed array, a bounded array of scalars, a map, a vector
//! of strings, a vector of tables, a vector of unions, a vector of tuples, a
//! reserved tombstone, an optional composite, an optional string and an
//! optional scalar — the last two once present and once absent.
//! [`a_union_round_trips_as_its_own_payload`] runs the union as a root
//! payload and decodes its table arm, which the `Report` round trip does not
//! reach on its own.

#[path = "support/ir.rs"]
mod ir;
#[path = "support/rustc.rs"]
mod rustc;

/// The generated source for the fixture, with a harness `main` appended.
fn program(main: &str) -> String {
    let package = ir::compile_fixture("flatbuffers_roundtrip.ridl");
    let generated = ridl_backend_rust::generate_pipeline(
        &package,
        &[ridl_backend_rust::WireEncoding::FlatBuffers],
        false,
        &[],
    )
    .expect("the fixture generates")
    .rust_source;
    format!(
        // A program's unused `pub` items are dead code, and a view's
        // accessors are read by a consumer rather than by this harness.
        "#![allow(dead_code)]\n{generated}\n{main}"
    )
}

#[test]
fn verify_is_total_over_arbitrary_bytes() {
    let main = format!(
        "{VALUE}{}",
        r#"
use ridl_rt::encoding::FlatBuffers;
use ridl_rt::payload::{Payload, Ref};

fn probe<T: Payload<FlatBuffers>>(buf: &[u8]) {
    if let Ok(proof) = Ref::<'_, T, FlatBuffers>::verify(buf) {
        let value = proof.decode();
        let mut out = vec![0; T::MAX_SIZE];
        let encoded = value.encode(&mut out).expect("an accepted value re-encodes");
        assert!(T::verify(encoded.bytes).is_ok(), "re-encoding verifies: {buf:?}");
    }
}

fn probe_roots(buf: &[u8]) {
    probe::<Report>(buf);
    probe::<Inner>(buf);
    probe::<Outcome>(buf);
    probe::<Count>(buf);
    probe::<Label>(buf);
    probe::<Health>(buf);
}

fn damage<T: Payload<FlatBuffers>>(value: &T) {
    let mut out = vec![0; T::MAX_SIZE];
    let mut bytes = value.encode(&mut out).expect("the seed encodes").bytes.to_vec();
    T::verify(&bytes).expect("the seed verifies");
    probe::<T>(&bytes);
    for end in 0..bytes.len() {
        probe::<T>(&bytes[..end]);
    }
    for at in 0..bytes.len() {
        let original = bytes[at];
        // Boundary values and each bit flip bound the nested re-encoding work.
        let replacements = [0, 1, 2, 3, 4, 7, 8, 15, 16, 31, 32, 63, 64, 127, 128, 254, 255];
        for replacement in replacements
            .into_iter()
            .chain((0..8).map(|bit| original ^ (1 << bit)))
        {
            bytes[at] = replacement;
            probe::<T>(&bytes);
        }
        bytes[at] = original;
    }
}

fn main() {
    for len in 0..=2 {
        for n in 0..(1usize << (8 * len)) {
            probe_roots(&n.to_le_bytes()[..len]);
        }
    }
    // Repeated bytes and ascending bytes exercise offsets, lengths and tags.
    for len in [3, 4, 7, 8, 15, 16, 31, 32, 63, 64, 127, 256] {
        for byte in [0, 0xff, 0x80, 0x55, 0xaa] {
            probe_roots(&vec![byte; len]);
        }
        probe_roots(&(0..len).map(|i| i as u8).collect::<Vec<_>>());
    }
    // A root at byte four, with missing, backward or oversized vtable offsets.
    for bytes in [
        &[4, 0, 0, 0][..],
        &[4, 0, 0, 0, 0, 0, 0, 0][..],
        &[4, 0, 0, 0, 0xff, 0xff, 0xff, 0x7f][..],
        &[4, 0, 0, 0, 0, 0, 0, 0x80][..],
    ] {
        probe_roots(bytes);
    }
    damage(&sample());
    damage(&defaults());
    damage(&inner(300, "inner"));
    damage(&Outcome::Ok(inner(1, "arm")));
    damage(&Outcome::Bad(Health::Fail));
    damage(&Count::new_unchecked(200));
    damage(&Label::new_unchecked(String::from("label")));
    damage(&Health::Warn);
}
"#
    );
    rustc::run_program("fb_total", &program(&main));
}

/// The two values every case below draws on.
///
/// `sample()` populates every field, with `pair` and `note` present and
/// `spare` absent. `defaults()` is the D-9 case: every field whose value
/// equals its FlatBuffers default, including the two optionals, which a
/// FlatBuffers writer omits by default and this encoder must not.
const VALUE: &str = r#"
fn inner(speed: i64, label: &str) -> Inner {
    Inner {
        speed: Speed::new_unchecked(speed),
        label: Label::new_unchecked(String::from(label)),
    }
}

fn sample() -> Report {
    Report {
        id: Count::new_unchecked(7),
        name: Label::new_unchecked(String::from("cabin")),
        blob: Blob::new_unchecked(vec![1, 2, 3]),
        ratio: Ratio::new_unchecked(0.25),
        engaged: Engaged::new(true),
        health: Health::Warn,
        flags: WarningFlags::HIGH,
        inner: inner(120, "inner"),
        outcome: Outcome::Bad(Health::Fail),
        range: ReportRange {
            min: Speed::new_unchecked(0),
            max: Speed::new_unchecked(300),
        },
        readings: [
            Speed::new_unchecked(1),
            Speed::new_unchecked(2),
            Speed::new_unchecked(3),
        ],
        faults: vec![Health::Ok, Health::Fail],
        meta: vec![
            (Label::new_unchecked(String::from("a")), Count::new_unchecked(1)),
            (Label::new_unchecked(String::from("bb")), Count::new_unchecked(2)),
        ],
        names: vec![
            Label::new_unchecked(String::from("first")),
            Label::new_unchecked(String::from("second")),
        ],
        inners: vec![inner(1, "one"), inner(2, "two")],
        outcomes: vec![Outcome::Ok(inner(3, "three")), Outcome::Bad(Health::Warn)],
        points: vec![
            ReportPointsElement {
                x: Speed::new_unchecked(10),
                y: Speed::new_unchecked(20),
            },
            ReportPointsElement {
                x: Speed::new_unchecked(30),
                y: Speed::new_unchecked(40),
            },
        ],
        pair: Some(ReportPair {
            lo: Speed::new_unchecked(5),
            inner: inner(6, "six"),
        }),
        note: Some(Label::new_unchecked(String::from("note"))),
        spare: None,
    }
}

/// Every field at the value a FlatBuffers writer would omit: zero for every
/// scalar, `false`, the empty string, the empty collection — and the two
/// optionals **present** at those values rather than absent.
fn defaults() -> Report {
    Report {
        id: Count::new_unchecked(0),
        name: Label::new_unchecked(String::new()),
        blob: Blob::new_unchecked(Vec::new()),
        ratio: Ratio::new_unchecked(0.0),
        engaged: Engaged::new(false),
        health: Health::Ok,
        flags: WarningFlags::LOW,
        inner: inner(0, ""),
        outcome: Outcome::Bad(Health::Ok),
        range: ReportRange {
            min: Speed::new_unchecked(0),
            max: Speed::new_unchecked(0),
        },
        readings: [
            Speed::new_unchecked(0),
            Speed::new_unchecked(0),
            Speed::new_unchecked(0),
        ],
        faults: Vec::new(),
        meta: Vec::new(),
        names: Vec::new(),
        inners: Vec::new(),
        outcomes: Vec::new(),
        points: Vec::new(),
        pair: Some(ReportPair {
            lo: Speed::new_unchecked(0),
            inner: inner(0, ""),
        }),
        note: Some(Label::new_unchecked(String::new())),
        spare: Some(Speed::new_unchecked(0)),
    }
}
"#;

/// A value encodes, verifies and decodes back to itself, and the accessors
/// read the same fields in place without decoding (design note D-3).
#[test]
fn a_report_round_trips_through_the_generated_codec() {
    let main = format!(
        "{VALUE}{}",
        r#"
use ridl_rt::encoding::FlatBuffers;
use ridl_rt::payload::{Payload, Ref};

fn main() {
    let value = sample();
    let capacity = <Report as Payload<FlatBuffers>>::MAX_SIZE;
    let mut out = vec![0u8; capacity];
    let bytes = value.encode(&mut out).expect("encode").bytes.to_vec();

    // The buffer is a subslice of `out` ending at its end, not a prefix of
    // it (design note D-2).
    assert!(bytes.len() <= capacity, "the encoding is inside MAX_SIZE");

    let proof: Ref<'_, Report, FlatBuffers> = Ref::verify(&bytes).expect("verify");

    // Read in place, before any decode.
    let view = proof.view();
    assert_eq!(view.id(), value.id, "a scalar reads in place");
    assert_eq!(view.name(), value.name.get(), "a string reads in place");
    assert_eq!(view.blob(), value.blob.get(), "bytes read in place");
    assert_eq!(
        view.inner().speed(),
        value.inner.speed,
        "a nested table reads in place"
    );
    assert_eq!(
        view.note(),
        Some(value.note.as_ref().unwrap().get()),
        "a present optional reads in place"
    );
    assert_eq!(view.spare(), None, "an absent optional reads as absent");
    assert_eq!(view.outcome().value(), value.outcome, "a union reads back");
    assert_eq!(view.names(), value.names, "a vector of strings reads back");
    assert_eq!(view.inners(), value.inners, "a vector of tables reads back");
    assert_eq!(view.outcomes(), value.outcomes, "a vector of unions reads back");
    assert_eq!(view.points(), value.points, "a vector of tuples reads back");
    // An optional composite reads back as a nested view, not as the domain
    // value: a table is what a view hands over in place.
    let pair = view.pair().expect("the optional composite is present");
    assert_eq!(pair.lo(), value.pair.as_ref().unwrap().lo);
    assert_eq!(pair.inner().speed(), value.pair.as_ref().unwrap().inner.speed);

    let back = proof.decode();
    assert_eq!(back, value, "the value survives the round trip");
}
"#
    );
    rustc::run_program("fb_round_trip", &program(&main));
}

/// **D-9's headline hazard.** A present field whose value equals its
/// FlatBuffers default is written explicitly, so a reader can tell it from an
/// absent one. Omitting it is what a FlatBuffers writer does by default, and
/// it is what the design note warns of: "a round trip that looks correct on a
/// non-default value silently loses information on a default one."
///
/// The two optionals carry the whole force of this: `note` is `Some("")` and
/// `spare` is `Some(0)`, and both are indistinguishable from `None` unless
/// the encoder writes them. The non-optional fields carry none of it: an
/// omitted one reads as its FlatBuffers default (driftsys/ridl#472), so this
/// case cannot tell whether the encoder wrote them.
/// `this_codec_writes_a_non_optional_field_at_its_default`, in the
/// conformance test, reads the vtable to pin that.
#[test]
fn a_present_default_valued_field_survives_the_round_trip() {
    let main = format!(
        "{VALUE}{}",
        r#"
use ridl_rt::encoding::FlatBuffers;
use ridl_rt::payload::{Payload, Ref};

fn main() {
    let value = defaults();
    let mut out = vec![0u8; <Report as Payload<FlatBuffers>>::MAX_SIZE];
    let bytes = value.encode(&mut out).expect("encode").bytes.to_vec();

    let proof: Ref<'_, Report, FlatBuffers> =
        Ref::verify(&bytes).expect("a value of all defaults still verifies");

    // Read in place first: an omitted optional reads as `None` here, which
    // is the loss this case exists to catch.
    let view = proof.view();
    assert_eq!(
        view.spare(),
        Some(Speed::new_unchecked(0)),
        "a present optional scalar equal to the FlatBuffers default must be written",
    );
    assert_eq!(
        view.note(),
        Some(""),
        "a present optional string equal to the FlatBuffers default must be written",
    );
    assert!(
        view.pair().is_some(),
        "a present optional composite must be written",
    );

    let back = proof.decode();
    assert_eq!(back.spare, Some(Speed::new_unchecked(0)), "Some(0) is not None");
    assert_eq!(
        back.note,
        Some(Label::new_unchecked(String::new())),
        "a present empty string is not an absent one",
    );
    assert_eq!(back, value, "a value of all defaults survives the round trip");

    // And the distinction is real in both directions: the same value with the
    // two optionals absent must encode to different bytes and decode to
    // `None`.
    let mut absent = defaults();
    absent.spare = None;
    absent.note = None;
    absent.pair = None;
    let mut other = vec![0u8; <Report as Payload<FlatBuffers>>::MAX_SIZE];
    let other_bytes = absent.encode(&mut other).expect("encode").bytes.to_vec();
    assert_ne!(
        bytes, other_bytes,
        "a present default-valued optional and an absent one are different buffers",
    );
    let back_absent = Ref::<'_, Report, FlatBuffers>::verify(&other_bytes)
        .expect("verify")
        .decode();
    assert_eq!(back_absent, absent, "the absent form round-trips as absent");
}
"#
    );
    rustc::run_program("fb_defaults", &program(&main));
}

/// A union is a root table of its own, so it is a payload of its own. This is
/// a targeted case that asserts the union's **table** arm's decoded fields:
/// the `Report` round trip carries `Outcome::Bad`, the boxed arm.
#[test]
fn a_union_round_trips_as_its_own_payload() {
    let main = format!(
        "{VALUE}{}",
        r#"
use ridl_rt::encoding::FlatBuffers;
use ridl_rt::payload::{Payload, Ref};

fn main() {
    for value in [Outcome::Ok(inner(42, "table arm")), Outcome::Bad(Health::Fail)] {
        let mut out = vec![0u8; <Outcome as Payload<FlatBuffers>>::MAX_SIZE];
        let bytes = value.encode(&mut out).expect("encode").bytes.to_vec();
        let proof: Ref<'_, Outcome, FlatBuffers> = Ref::verify(&bytes).expect("verify");
        assert_eq!(proof.view().value(), value, "the view decodes the arm");
        assert_eq!(proof.decode(), value, "the union survives the round trip");
    }

    // A struct is a payload of its own too, and the table arm above is one.
    let nested = inner(7, "seven");
    let mut out = vec![0u8; <Inner as Payload<FlatBuffers>>::MAX_SIZE];
    let bytes = nested.encode(&mut out).expect("encode").bytes.to_vec();
    let proof: Ref<'_, Inner, FlatBuffers> = Ref::verify(&bytes).expect("verify");
    assert_eq!(proof.decode(), nested);
}
"#
    );
    rustc::run_program("fb_union_payload", &program(&main));
}

/// `MAX_SIZE` is the largest buffer any legal value encodes to, and this
/// pins it as a number rather than as an inequality.
///
/// An inequality cannot do the job: the bound charges seven bytes of
/// alignment slack per vtable slot, so a bound short by one still holds every
/// value the fixture can build, and `bound.saturating_sub(1)` passes every
/// other case in this file. The constant is wire-visible — a consumer sizes a
/// stack buffer from it, and the face sizes real buffers from the maximum
/// over these — so pinning the number is what the constant deserves. A
/// deliberate change to the projection's charges changes these two literals
/// in the same commit.
///
/// The second half is what keeps the pinned numbers honest: the largest legal
/// `Inner` — a sixteen-character label at four UTF-8 bytes a character, the
/// widest typl §5.3 admits — is encoded and must fit.
#[test]
fn max_size_is_pinned_and_holds_the_largest_legal_value() {
    let main = format!(
        "{VALUE}{}",
        r#"
use ridl_rt::encoding::FlatBuffers;
use ridl_rt::payload::Payload;

fn main() {
    assert_eq!(
        <Inner as Payload<FlatBuffers>>::MAX_SIZE,
        INNER_MAX_SIZE,
        "the bound of `Inner` changed; change this literal deliberately",
    );
    assert_eq!(
        <Report as Payload<FlatBuffers>>::MAX_SIZE,
        REPORT_MAX_SIZE,
        "the bound of `Report` changed; change this literal deliberately",
    );

    // Sixteen characters, each four UTF-8 bytes: the largest `Label` typl
    // §5.3 admits, which is what the bound charges four bytes a character
    // for.
    let widest = "\u{10348}".repeat(16);
    assert_eq!(widest.len(), 64, "the fixture value really is four bytes a character");
    let value = Inner {
        speed: Speed::new_unchecked(300),
        label: Label::new_unchecked(widest),
    };
    let mut out = vec![0u8; INNER_MAX_SIZE];
    let written = value.encode(&mut out).expect("the bound holds the largest value").bytes.len();
    assert!(
        written <= INNER_MAX_SIZE,
        "the largest legal value encodes to {written} bytes, over the bound",
    );
}
"#
    );
    rustc::run_program("fb_max_size", &program(&format!("{MAX_SIZE_PINS}{main}")));
}

/// A fully populated report with maximum-length collections and UTF-8 labels
/// measures the gap between an encoded value and the conservative bound.
#[test]
fn a_maximum_length_report_has_a_measured_encoded_size() {
    let main = format!(
        "{VALUE}{MAX_SIZE_PINS}{}",
        r#"
use ridl_rt::payload::Payload;
fn main() {
    let widest = "\u{10348}".repeat(16);
    let mut largest = 0;
    for boxed in [false, true] {
        let mut value = sample();
        value.name = Label::new_unchecked(widest.clone());
        value.blob = Blob::new_unchecked(vec![255; 8]);
        value.inner = inner(300, &widest);
        value.outcome = if boxed { Outcome::Bad(Health::Maximum) } else { Outcome::Ok(inner(300, &widest)) };
        value.faults = vec![Health::Maximum; 4];
        value.meta = (0..3).map(|index| {
            let key = char::from_u32(0x10348 + index).unwrap().to_string().repeat(16);
            (Label::new_unchecked(key), Count::new_unchecked(200))
        }).collect();
        value.names = (0..3).map(|_| Label::new_unchecked(widest.clone())).collect();
        value.inners = (0..2).map(|_| inner(300, &widest)).collect();
        value.outcomes = (0..2).map(|_| if boxed { Outcome::Bad(Health::Maximum) } else { Outcome::Ok(inner(300, &widest)) }).collect();
        value.pair = Some(ReportPair { lo: Speed::new_unchecked(300), inner: inner(300, &widest) });
        value.note = Some(Label::new_unchecked(widest.clone()));
        value.spare = Some(Speed::new_unchecked(300));
        let mut out = vec![0; REPORT_MAX_SIZE];
        let bytes = value.encode(&mut out).unwrap().bytes;
        let proof = ridl_rt::payload::Ref::<Report, ridl_rt::encoding::FlatBuffers>::verify(bytes).unwrap();
        assert_eq!(proof.decode(), value);
        largest = largest.max(bytes.len());
    }
    println!("{largest}");
}
"#
    );
    let measured = rustc::run_program_capturing_stdout("fb_report_size_probe", &program(&main));
    println!("maximum-length Report: {} bytes", measured.trim());
    assert_eq!(measured.trim(), "1656");
}

/// The two pinned bounds, read by
/// [`max_size_is_pinned_and_holds_the_largest_legal_value`].
const MAX_SIZE_PINS: &str = r#"
const INNER_MAX_SIZE: usize = 133;
const REPORT_MAX_SIZE: usize = 2368;
"#;

/// The encoder is deterministic: the same value encodes to the same bytes on
/// every run (design note D-8). A map's entries keep the order of the
/// generated `Vec<(K, V)>`, so nothing here depends on a hash order.
#[test]
fn the_encoding_is_deterministic() {
    let main = format!(
        "{VALUE}{}",
        r#"
use ridl_rt::encoding::FlatBuffers;
use ridl_rt::payload::Payload;

fn main() {
    let value = sample();
    let capacity = <Report as Payload<FlatBuffers>>::MAX_SIZE;
    let mut first = vec![0u8; capacity];
    let a = value.encode(&mut first).expect("encode").bytes.to_vec();
    // A second buffer, dirty rather than zeroed, so that a byte the encoder
    // leaves untouched cannot make two encodes agree by accident.
    let mut second = vec![0xABu8; capacity];
    let b = value.encode(&mut second).expect("encode").bytes.to_vec();
    assert_eq!(a, b, "one value encodes to one byte sequence");
}
"#
    );
    rustc::run_program("fb_deterministic", &program(&main));
}

/// The bytes one value encodes to are pinned, which is the half of D-8's
/// determinism claim that [`the_encoding_is_deterministic`] cannot reach.
///
/// That case encodes twice inside one process, so it holds under anything
/// that is stable within a process and unstable across processes — a
/// `HashMap` iteration order, which Rust randomizes per process, is the
/// standing example, and field write order, vtable layout and vtable sharing
/// are all decided by the emitter over collections. D-8 claims the same
/// value encodes to the same bytes "on every run and every target"; this is
/// what measures it. Every write in the codec and in
/// `crates/ridl-rt/src/flatbuffers.rs` is little-endian by construction —
/// `to_le_bytes` and `from_le_bytes` with no native-endian write anywhere —
/// so the pin is a fact about the encoding rather than about this host.
///
/// A deliberate change to the write order, to the vtable layout or to what
/// the encoder writes changes this literal in the same commit, the way
/// [`max_size_is_pinned_and_holds_the_largest_legal_value`] pins the bound.
#[test]
fn the_encoding_of_one_value_is_pinned_across_runs() {
    let transcript = rustc::run_program_capturing_stdout(
        "fb_pinned",
        &program(&format!(
            "{VALUE}{}",
            r#"
use ridl_rt::encoding::FlatBuffers;
use ridl_rt::payload::Payload;

fn main() {
    let mut out = vec![0u8; <Report as Payload<FlatBuffers>>::MAX_SIZE];
    let bytes = sample().encode(&mut out).expect("encode").bytes;
    let mut text = String::new();
    for byte in bytes {
        text.push_str(&format!("{byte:02x}"));
    }
    println!("{text}");
}
"#
        )),
    );
    assert_eq!(
        transcript.trim(),
        SAMPLE_ENCODING,
        "the bytes one value encodes to are pinned; a deliberate change to the \
         encoder updates this literal in the same commit"
    );
}

/// The encoding of `sample()`, read by
/// [`the_encoding_of_one_value_is_pinned_across_runs`].
const SAMPLE_ENCODING: &str = concat!(
    "3400000000002e005200040008000c001000140018001c002000240028002c0030003400",
    "38003c0040004400000048004c0000002e00000007000000380200002c0200000000803e",
    "01000000010000000200000000020000d8010000c4010000ac0100009c01000054010000",
    "2c010000e40000007c0000004c000000200000000800000000000000040000006e6f7465",
    "0000000008000c000400080008000000050000000c00000008000c000400080008000000",
    "0600000004000000030000007369780002000000200000000c0000000800080004000600",
    "080000001e0028000800080004000600080000000a00140002000000340000000c000000",
    "08000c000400080008000000020000000c00000000000600080004000600000001000000",
    "08000c000400080008000000010000000c00000008000c00040008000800000003000000",
    "04000000050000007468726565000000020000002c0000000c00000008000c0004000800",
    "0800000002000000040000000300000074776f0008000c00040008000800000001000000",
    "04000000030000006f6e6500020000001400000004000000060000007365636f6e640000",
    "050000006669727374000000020000002c0000000c000000080009000400080008000000",
    "080000000200000002000000626200000800090004000800080000000800000001000000",
    "010000006100000002000000000000000200000003000000010002000300000008000800",
    "040006000800000000002c0108000c000400080008000000020000000c00000000000600",
    "08000400060000000200000008000c000400080008000000780000000400000005000000",
    "696e6e6572000000030000000102030005000000636162696e000000",
);

/// A buffer too small for the value is a `Capacity` error rather than a
/// panic or a truncated encoding, and a buffer of `MAX_SIZE` always suffices.
#[test]
fn a_short_buffer_reports_capacity() {
    let main = format!(
        "{VALUE}{}",
        r#"
use ridl_rt::encoding::FlatBuffers;
use ridl_rt::payload::{EncodeError, Payload};

fn main() {
    let value = sample();
    let mut tiny = [0u8; 8];
    match value.encode(&mut tiny) {
        Err(EncodeError::Capacity { available, .. }) => assert_eq!(available, 8),
        Err(other) => panic!("expected a capacity error, got {other:?}"),
        Ok(_) => panic!("a value larger than the buffer must not encode"),
    }
    let mut exact = vec![0u8; <Report as Payload<FlatBuffers>>::MAX_SIZE];
    value.encode(&mut exact).expect("MAX_SIZE always suffices");
}
"#
    );
    rustc::run_program("fb_capacity", &program(&main));
}

/// `verify` refuses bytes that are not this type's encoding. It applies no
/// length check (ADR-0030 decision 19): a buffer longer than `MAX_SIZE` is
/// read like any other, and refused only for its structure.
#[test]
fn verify_refuses_bytes_it_did_not_write() {
    let main = format!(
        "{VALUE}{}",
        r#"
use ridl_rt::encoding::FlatBuffers;
use ridl_rt::payload::{Malformed, Payload, Ref, VerifyError};

fn main() {
    let value = sample();
    let capacity = <Report as Payload<FlatBuffers>>::MAX_SIZE;
    let mut out = vec![0u8; capacity];
    let bytes = value.encode(&mut out).expect("encode").bytes.to_vec();

    // A truncated buffer: the root offset points past its end.
    let short = &bytes[..bytes.len() / 2];
    assert!(
        matches!(
            Ref::<'_, Report, FlatBuffers>::verify(short),
            Err(VerifyError::Structure(_))
        ),
        "a truncated buffer is malformed"
    );

    // Nothing at all.
    assert!(
        matches!(
            Ref::<'_, Report, FlatBuffers>::verify(&[]),
            Err(VerifyError::Structure(Malformed::OutOfBounds))
        ),
        "an empty buffer is out of bounds"
    );

    // Larger than the bound and all zero: the root names a table whose vtable
    // is shorter than its header, so the walk refuses it; the length does not.
    let oversized = vec![0u8; capacity + 1];
    assert!(
        matches!(
            Ref::<'_, Report, FlatBuffers>::verify(&oversized),
            Err(VerifyError::Structure(Malformed::OutOfBounds))
        ),
        "a malformed buffer larger than MAX_SIZE is refused for its structure"
    );
}
"#
    );
    rustc::run_program("fb_verify_refuses", &program(&main));
}

/// A union discriminant naming no arm is `Malformed::Union`, checked by
/// corrupting **only** that byte.
///
/// [`a_byte_flip_reaches_the_contract_half_of_verify`] flips every byte in
/// turn and asserts that the contract half is reached at least once, which
/// other fields satisfy on their own: accepting any discriminant in the
/// union's wildcard arm leaves that case passing. This one writes one byte, at the
/// position the union's own wrapper table puts its discriminant, and asserts
/// the specific refusal.
#[test]
fn verify_refuses_a_union_discriminant_that_names_no_arm() {
    let main = format!(
        "{VALUE}{}",
        r#"
use ridl_rt::encoding::FlatBuffers;
use ridl_rt::flatbuffers::{field, root};
use ridl_rt::payload::{Malformed, Payload, Ref, VerifyError};

fn main() {
    // A union as the root payload, so the root table *is* the wrapper table
    // and its discriminant is reachable through the public helpers alone.
    let value = Outcome::Ok(inner(11, "arm"));
    let mut out = vec![0u8; <Outcome as Payload<FlatBuffers>>::MAX_SIZE];
    let mut bytes = value.encode(&mut out).expect("encode").bytes.to_vec();

    Ref::<'_, Outcome, FlatBuffers>::verify(&bytes)
        .expect("the untouched buffer verifies, so the mutation below is the only difference");

    // The wrapper's discriminant sits at the implicit id 0, one byte wide
    // (ADR-0019 decision 1).
    let table = root(&bytes).expect("a buffer this encoder wrote has a root");
    let at = field(&bytes, table, 0u16, 1usize)
        .expect("the wrapper's vtable is well formed")
        .expect("the discriminant is always written");

    let declared = bytes[at];
    assert_ne!(declared, 0u8, "an arm's ordinal is 1-based, so zero names none");

    for wrong in [0u8, declared.wrapping_add(100), u8::MAX] {
        bytes[at] = wrong;
        match Ref::<'_, Outcome, FlatBuffers>::verify(&bytes).err() {
            Some(VerifyError::Structure(Malformed::Union)) => {}
            other => panic!("discriminant {wrong} names no arm, got {other:?}"),
        }
    }

    // Restored, the same buffer verifies again: nothing else was disturbed.
    bytes[at] = declared;
    Ref::<'_, Outcome, FlatBuffers>::verify(&bytes).expect("the restored buffer verifies");
}
"#
    );
    rustc::run_program("fb_union_discriminant", &program(&main));
}

/// The hazard design note §4b records: before the fix, `verify` checked the
/// structural walk, an enum and an enum-set discriminant and a collection's
/// declared element count, but not a named scalar's own range, length or
/// pattern — a `Speed` of 9000 or a `Label` of sixty-four characters passed
/// `verify`, and `Ref::decode()`, a safe call, returned a value outside its
/// declared typl bound.
///
/// `Speed::new_unchecked` and `Label::new_unchecked` bypass `new`'s own
/// checks by design — they are how `decode` itself builds a value over bytes
/// `verify` has already accepted — so a value built with them here, and
/// handed to `encode` (which never rechecks a constraint either), is exactly
/// the hostile buffer the design note describes. If `verify`'s call to
/// `check` were removed, this test is the one that catches it: every other
/// case in this file uses a value within every typl bound.
#[test]
fn verify_refuses_a_named_scalar_outside_its_declared_bound() {
    let main = format!(
        "{VALUE}{}",
        r#"
use ridl_rt::encoding::FlatBuffers;
use ridl_rt::payload::{Payload, Ref, Rule, VerifyError};

fn main() {
    // A `Speed` past its declared [0..300] range.
    let mut over_range = sample();
    over_range.range.min = Speed::new_unchecked(9000);
    let mut out = vec![0u8; <Report as Payload<FlatBuffers>>::MAX_SIZE];
    let bytes = over_range
        .encode(&mut out)
        .expect("encode does not check constraints")
        .bytes
        .to_vec();
    match Ref::<'_, Report, FlatBuffers>::verify(&bytes).err() {
        Some(VerifyError::Contract(violation)) => {
            assert_eq!(violation.rule, Rule::Range);
            assert_eq!(violation.type_name, Some("Speed"));
        }
        other => panic!("a Speed of 9000 is outside [0..300], got {other:?}"),
    }

    // A `Label` past its declared [0..16] length.
    let mut over_length = sample();
    over_length.name = Label::new_unchecked("x".repeat(20));
    let mut out2 = vec![0u8; <Report as Payload<FlatBuffers>>::MAX_SIZE];
    let bytes2 = over_length
        .encode(&mut out2)
        .expect("encode does not check constraints")
        .bytes
        .to_vec();
    match Ref::<'_, Report, FlatBuffers>::verify(&bytes2).err() {
        Some(VerifyError::Contract(violation)) => {
            assert_eq!(violation.rule, Rule::Length);
            assert_eq!(violation.type_name, Some("Label"));
        }
        other => panic!("a Label of 20 characters is outside [0..16], got {other:?}"),
    }

    // And a value within every bound still verifies, so the checks above
    // are not vacuously refusing everything.
    let ok = sample();
    let mut out3 = vec![0u8; <Report as Payload<FlatBuffers>>::MAX_SIZE];
    let bytes3 = ok.encode(&mut out3).expect("encode").bytes.to_vec();
    Ref::<'_, Report, FlatBuffers>::verify(&bytes3)
        .expect("a value within every declared bound verifies");
}
"#
    );
    rustc::run_program("fb_named_scalar_bound", &program(&main));
}

/// A representative subset of the positions `check` (called from `verify`)
/// reaches: a map key, a map value, an array element, a union table arm's
/// own field, a nested struct's field, an optional field, and a `bytes`
/// backing, the one arm nothing else in this file exercised. Named-scalar
/// coverage is total across every position the projection admits (design
/// note §4c); this pins a representative slice as a permanent regression
/// guard rather than the throwaway nineteen-position probe the review that
/// found this coverage ran once.
///
/// `Count` is `[0..200]`, width-projected to `u8` because 200 fits in one
/// byte. A probe value of 9000 would truncate to 40 on encode — an in-bound
/// byte that looks like a false pass — so the map-value case below uses 250,
/// which does not truncate into range.
#[test]
fn verify_refuses_out_of_bound_values_at_representative_positions() {
    let main = format!(
        "{VALUE}{}",
        r#"
use ridl_rt::encoding::FlatBuffers;
use ridl_rt::payload::{Payload, Ref, Rule, VerifyError};

fn refutes(value: &Report, rule: Rule, type_name: &str, case: &str) {
    let mut out = vec![0u8; <Report as Payload<FlatBuffers>>::MAX_SIZE];
    let bytes = value
        .encode(&mut out)
        .expect("encode does not check constraints")
        .bytes
        .to_vec();
    match Ref::<'_, Report, FlatBuffers>::verify(&bytes).err() {
        Some(VerifyError::Contract(violation)) => {
            assert_eq!(violation.rule, rule, "{case}: wrong rule");
            assert_eq!(violation.type_name, Some(type_name), "{case}: wrong type");
        }
        other => panic!("{case}: expected a Contract violation, got {other:?}"),
    }
}

fn main() {
    // A map key past its declared [0..16] length.
    let mut map_key = sample();
    map_key.meta = vec![(Label::new_unchecked("x".repeat(20)), Count::new_unchecked(1))];
    refutes(&map_key, Rule::Length, "Label", "map key");

    // A map value past its declared [0..200] range (250, not 9000 — see the
    // doc comment above).
    let mut map_value = sample();
    map_value.meta = vec![(Label::new_unchecked(String::from("a")), Count::new_unchecked(250))];
    refutes(&map_value, Rule::Range, "Count", "map value");

    // An array element past its declared [0..300] range.
    let mut array_element = sample();
    array_element.readings = [
        Speed::new_unchecked(1),
        Speed::new_unchecked(9000),
        Speed::new_unchecked(3),
    ];
    refutes(&array_element, Rule::Range, "Speed", "array element");

    // A union table arm's own field past its declared bound.
    let mut union_arm = sample();
    union_arm.outcome = Outcome::Ok(inner(9000, "ok"));
    refutes(&union_arm, Rule::Range, "Speed", "union table arm");

    // A nested struct's field past its declared bound.
    let mut nested_struct = sample();
    nested_struct.inner = inner(9000, "inner");
    refutes(&nested_struct, Rule::Range, "Speed", "nested struct");

    // An optional field past its declared bound, present rather than absent.
    let mut optional = sample();
    optional.spare = Some(Speed::new_unchecked(9000));
    refutes(&optional, Rule::Range, "Speed", "optional scalar");

    // A `bytes` backing past its declared [0..8] length — the arm nothing
    // else in this file exercised.
    let mut bytes_backed = sample();
    bytes_backed.blob = Blob::new_unchecked(vec![0u8; 20]);
    refutes(&bytes_backed, Rule::Length, "Blob", "bytes-backed");

    // A value within every bound still verifies, so the checks above are
    // not vacuously refusing everything.
    let ok = sample();
    let mut out = vec![0u8; <Report as Payload<FlatBuffers>>::MAX_SIZE];
    let bytes = ok.encode(&mut out).expect("encode").bytes.to_vec();
    Ref::<'_, Report, FlatBuffers>::verify(&bytes)
        .expect("a value within every declared bound verifies");
}
"#
    );
    rustc::run_program("fb_representative_positions", &program(&main));
}

/// Flipping any one byte of a valid buffer reaches the contract half of
/// `verify` at least once: `Rule::Variant` from an enum discriminant no variant
/// carries, `Rule::Length` from a collection count, or `Rule::Range` from a
/// named scalar's own inline bytes.
///
/// **That is all this case establishes, and its name says so.** It was
/// called `verify_refuses_an_undeclared_discriminant`, which claimed
/// something it cannot show: the fixture carries an enum, so a flip
/// somewhere else in the buffer satisfies `hits > 0` on its own, and the
/// case still passes with the union `verify`'s wildcard arm changed from
/// `_ => return #union_malformed` to `_ => {}` — measured by applying that
/// mutation, in the review of 2026-09-21 and again in a later review. Counting
/// per rule would not repair it either, for the same reason: a `Variant`
/// hit can come from the enum. The isolated
/// [`verify_refuses_a_union_discriminant_that_names_no_arm`] above is the
/// detector for that defence, and this case is the breadth guard beside it.
///
/// `Rule::Pattern` is deliberately not in the accepted set: this fixture
/// declares no `matches` pattern (`Label` is length-only), so `Rule::Pattern`
/// is unreachable here and accepting it would widen the set for no
/// corruption this fixture can produce.
#[test]
fn a_byte_flip_reaches_the_contract_half_of_verify() {
    let main = format!(
        "{VALUE}{}",
        r#"
use ridl_rt::encoding::FlatBuffers;
use ridl_rt::payload::{Payload, Ref, Rule, VerifyError};

fn main() {
    // A union whose table arm is present verifies, so that the mutation
    // below is the only difference between the two runs.
    let mut value = sample();
    value.outcome = Outcome::Ok(Inner {
        speed: Speed::new_unchecked(9),
        label: Label::new_unchecked(String::from("x")),
    });
    let mut out = vec![0u8; <Report as Payload<FlatBuffers>>::MAX_SIZE];
    let bytes = value.encode(&mut out).expect("encode").bytes.to_vec();
    Ref::<'_, Report, FlatBuffers>::verify(&bytes).expect("the arm is declared");

    // An enum value outside the declared set, written through the wire
    // rather than through the generated `TryFrom`, is a contract violation.
    let mut broken = bytes.clone();
    let mut hits = 0usize;
    for index in 0..broken.len() {
        let original = broken[index];
        broken[index] = 0x7F;
        if let Err(VerifyError::Contract(violation)) =
            Ref::<'_, Report, FlatBuffers>::verify(&broken)
        {
            assert!(
                matches!(violation.rule, Rule::Variant | Rule::Length | Rule::Range | Rule::Step | Rule::Unique),
                "a wire-level corruption shows up as a contract violation, got {:?}",
                violation.rule
            );
            hits += 1;
        }
        broken[index] = original;
    }
    assert!(
        hits > 0,
        "corrupting the buffer must reach the contract half of verify at least once"
    );
}
"#
    );
    rustc::run_program("fb_undeclared", &program(&main));
}

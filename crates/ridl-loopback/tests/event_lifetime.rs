//! The lifetime of an event occurrence (ridl §5.2): `EventSource::next` drops
//! an occurrence whose age is greater than the `max` of the member's timing.
//! A member with no timing, or a timing with no `max`, keeps every occurrence.

use ridl_loopback::Loopback;
use ridl_rt::contract::{
    CatalogHash, CatalogRef, Interface, InterfaceNo, Kind, Member, Ordinal, Timing, TimingMode,
};
use ridl_rt::port::{EventSink, EventSource, ReadError};
use ridl_rt::sample::Duration;

const CAT: CatalogRef = CatalogRef {
    name: "event-lifetime-test",
    hash: CatalogHash([9; 32]),
};

const NO: InterfaceNo = InterfaceNo(3);
/// `event timed @[..100ms]`
const TIMED: Ordinal = Ordinal(1);
/// `event untimed`
const UNTIMED: Ordinal = Ordinal(2);
/// `event open @[20ms..]`: a rate floor and no `max`
const OPEN: Ordinal = Ordinal(3);

struct Events;

const fn event(ordinal: Ordinal, timing: Option<Timing>) -> Member {
    Member {
        ordinal,
        kind: Kind::Event,
        name: "e",
        timing,
        payloads: &[],
        streams: &[],
    }
}

impl Interface for Events {
    const CATALOG: &'static CatalogRef = &CAT;
    const NUMBER: InterfaceNo = NO;
    const PROVISIONAL: bool = false;
    const NAME: &'static str = "Events";
    const MEMBERS: &'static [Member] = &[
        event(
            TIMED,
            Some(Timing {
                mode: TimingMode::Range,
                min: None,
                max: Some(Duration(100_000)),
            }),
        ),
        event(UNTIMED, None),
        event(
            OPEN,
            Some(Timing {
                mode: TimingMode::Range,
                min: Some(Duration(20_000)),
                max: None,
            }),
        ),
    ];
}

fn runtime() -> (Loopback, ridl_loopback::SourceHandle) {
    let rt = Loopback::new(CAT);
    rt.register::<Events>();
    let mut source = rt.source();
    source.subscribe(NO, &[TIMED, UNTIMED, OPEN]).unwrap();
    (rt, source)
}

#[test]
fn an_occurrence_is_kept_at_exactly_max_and_dropped_past_it() {
    let (mut rt, mut source) = runtime();
    rt.raise(NO, TIMED, &[1], None).unwrap();
    rt.advance(Duration(100_000));
    let mut out = [0u8; 4];
    let got = source.next(&mut out).unwrap().expect("age equals max");
    assert_eq!(&out[..got.len], &[1]);

    rt.raise(NO, TIMED, &[2], None).unwrap();
    rt.advance(Duration(100_001));
    assert_eq!(source.next(&mut out).unwrap(), None, "age is past max");
    assert_eq!(source.next(&mut out).unwrap(), None, "and it stays dropped");
}

#[test]
fn an_expired_occurrence_leaves_a_gap_in_seq() {
    let (mut rt, mut source) = runtime();
    rt.raise(NO, TIMED, &[1], None).unwrap();
    rt.advance(Duration(50_000));
    rt.raise(NO, TIMED, &[2], None).unwrap();
    rt.advance(Duration(70_000));
    let mut out = [0u8; 4];
    let got = source.next(&mut out).unwrap().expect("the second is alive");
    assert_eq!(&out[..got.len], &[2]);
    assert_eq!(got.envelope.seq, 2, "the first one's seq is the gap");
    assert_eq!(source.next(&mut out).unwrap(), None);
}

#[test]
fn an_occurrence_with_no_timing_or_no_max_is_kept_whatever_its_age() {
    let (mut rt, mut source) = runtime();
    rt.raise(NO, UNTIMED, &[1], None).unwrap();
    rt.raise(NO, OPEN, &[2], None).unwrap();
    rt.advance(Duration(10_000_000));
    let mut out = [0u8; 4];
    let first = source.next(&mut out).unwrap().expect("untimed");
    assert_eq!((first.ord, out[0]), (UNTIMED, 1));
    let second = source.next(&mut out).unwrap().expect("no max");
    assert_eq!((second.ord, out[0]), (OPEN, 2));
}

#[test]
fn an_event_of_an_unregistered_interface_is_kept() {
    let mut rt = Loopback::new(CAT);
    let mut source = rt.source();
    source.subscribe(NO, &[TIMED]).unwrap();
    rt.raise(NO, TIMED, &[1], None).unwrap();
    rt.advance(Duration(10_000_000));
    assert!(source.next(&mut [0u8; 4]).unwrap().is_some());
}

#[test]
fn short_is_sized_for_the_occurrence_that_is_returned() {
    let (mut rt, mut source) = runtime();
    rt.raise(NO, TIMED, &[1; 6], None).unwrap();
    rt.advance(Duration(50_000));
    rt.raise(NO, TIMED, &[2; 3], None).unwrap();
    rt.advance(Duration(70_000));
    let mut small = [0u8; 2];
    assert_eq!(
        source.next(&mut small),
        Err(ReadError::Short { needed: 3 }),
        "the expired six-byte occurrence does not size the buffer"
    );
    let mut out = [0u8; 4];
    let got = source.next(&mut out).unwrap().expect("not consumed");
    assert_eq!(&out[..got.len], &[2; 3]);
}

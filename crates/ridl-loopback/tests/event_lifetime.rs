//! The lifetime of an event occurrence (ridl §5.2): `EventSource::next` drops
//! an occurrence whose age is greater than the `max` of the member's timing.
//! A member with no timing, or a timing with no `max`, keeps every occurrence.

use ridl_loopback::Loopback;
use ridl_rt::contract::{
    CatalogHash, CatalogRef, Interface, InterfaceNo, Kind, Member, Ordinal, Timing, TimingMode,
};
use ridl_rt::port::{EventRaiseAt, EventSink, EventSource, Interest, ReadError, Wakeable};
use ridl_rt::sample::Duration;
use ridl_rt::sample::Timestamp;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::task::{Wake, Waker};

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
/// A hand-built strict timing on an event: its time to live is `max`, not the
/// doubled bound of a strict signal.
const STRICT: Ordinal = Ordinal(4);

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
            STRICT,
            Some(Timing {
                mode: TimingMode::StrictPeriodic,
                min: Some(Duration(100_000)),
                max: Some(Duration(100_000)),
            }),
        ),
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
    source
        .subscribe(NO, &[TIMED, UNTIMED, OPEN, STRICT])
        .unwrap();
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

#[test]
fn several_expired_occurrences_in_a_row_are_all_dropped() {
    let (mut rt, mut source) = runtime();
    for n in 1..=3 {
        rt.raise(NO, TIMED, &[n], None).unwrap();
    }
    rt.advance(Duration(60_000));
    rt.raise(NO, TIMED, &[4], None).unwrap();
    rt.advance(Duration(60_000));
    let mut out = [0u8; 4];
    let got = source.next(&mut out).unwrap().expect("the fourth is alive");
    assert_eq!((out[0], got.envelope.seq), (4, 4));
    assert_eq!(source.next(&mut out).unwrap(), None);
}

#[test]
fn the_age_is_measured_from_the_stamp_not_from_the_enqueue() {
    let (mut rt, mut source) = runtime();
    rt.advance(Duration(200_000));
    // Raised now, but stamped 150 ms ago.
    rt.raise_at(NO, TIMED, &[1], None, Timestamp(50_000))
        .unwrap();
    rt.raise_at(NO, TIMED, &[2], None, Timestamp(150_000))
        .unwrap();
    let mut out = [0u8; 4];
    let got = source.next(&mut out).unwrap().expect("the second is alive");
    assert_eq!((out[0], got.envelope.seq), (2, 2));
}

#[test]
fn every_source_subscribed_to_the_event_drops_its_expired_occurrence() {
    let (mut rt, mut first) = runtime();
    let mut second = rt.source();
    second.subscribe(NO, &[TIMED]).unwrap();
    rt.raise(NO, TIMED, &[1], None).unwrap();
    rt.advance(Duration(100_001));
    let mut out = [0u8; 4];
    assert_eq!(first.next(&mut out).unwrap(), None);
    assert_eq!(second.next(&mut out).unwrap(), None);
}

struct Count(AtomicUsize);

impl Wake for Count {
    fn wake(self: Arc<Self>) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

#[test]
fn an_expired_occurrence_does_not_wake_a_waiter_at_registration() {
    let (mut rt, source) = runtime();
    rt.raise(NO, TIMED, &[1], None).unwrap();
    rt.advance(Duration(100_001));
    let count = Arc::new(Count(AtomicUsize::new(0)));
    source.wake_on(Interest::Event(NO), &Waker::from(Arc::clone(&count)));
    assert_eq!(count.0.load(Ordering::SeqCst), 0);
    // A live occurrence wakes it.
    rt.raise(NO, TIMED, &[2], None).unwrap();
    assert_eq!(count.0.load(Ordering::SeqCst), 1);
}

#[test]
fn a_live_occurrence_waiting_wakes_a_waiter_at_registration() {
    let (mut rt, source) = runtime();
    rt.raise(NO, TIMED, &[1], None).unwrap();
    let count = Arc::new(Count(AtomicUsize::new(0)));
    source.wake_on(Interest::Event(NO), &Waker::from(Arc::clone(&count)));
    assert_eq!(count.0.load(Ordering::SeqCst), 1);
}

#[test]
fn the_time_to_live_of_a_strict_timing_is_max_not_twice_max() {
    let (mut rt, mut source) = runtime();
    rt.raise(NO, STRICT, &[1], None).unwrap();
    rt.advance(Duration(100_001));
    assert_eq!(source.next(&mut [0u8; 4]).unwrap(), None);
}

#[test]
fn a_waiter_registered_behind_an_expired_front_wakes_once_and_reads_the_live_one() {
    let (mut rt, source) = runtime();
    rt.raise(NO, TIMED, &[1], None).unwrap();
    rt.raise(NO, TIMED, &[9], None).unwrap();
    rt.advance(Duration(60_000));
    rt.raise(NO, TIMED, &[2], None).unwrap();
    rt.advance(Duration(60_000));
    let count = Arc::new(Count(AtomicUsize::new(0)));
    source.wake_on(Interest::Event(NO), &Waker::from(Arc::clone(&count)));
    assert_eq!(count.0.load(Ordering::SeqCst), 1);
    let mut source = source;
    let mut out = [0u8; 4];
    let got = source.next(&mut out).unwrap().expect("the second is alive");
    assert_eq!((out[0], got.envelope.seq), (2, 3));
}

#[test]
fn several_expired_occurrences_do_not_wake_a_waiter_at_registration() {
    let (mut rt, source) = runtime();
    rt.raise(NO, TIMED, &[1], None).unwrap();
    rt.raise(NO, TIMED, &[2], None).unwrap();
    rt.advance(Duration(100_001));
    let count = Arc::new(Count(AtomicUsize::new(0)));
    source.wake_on(Interest::Event(NO), &Waker::from(Arc::clone(&count)));
    assert_eq!(count.0.load(Ordering::SeqCst), 0);
}

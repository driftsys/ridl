//! The consumer over the loopback, on its virtual clock: the tests move the
//! clock with `advance` and call `try_next`, so none of them sleeps.

#![cfg(feature = "std")]

use ridl_loopback::Loopback;
use ridl_rt::contract::{
    CatalogHash, CatalogRef, Interface, InterfaceNo, Kind, Member, Ordinal, Timing, TimingMode,
};
use ridl_rt::encoding::FlatBuffers;
use ridl_rt::port::{EventSink, SignalWriter};
use ridl_rt::sample::Duration;
use ridl_rt_timed::{ConsumeExt, Update};

const CAT: CatalogRef = CatalogRef {
    name: "consumer-test",
    hash: CatalogHash([7; 32]),
};
const NO: InterfaceNo = InterfaceNo(1);
/// `signal a @[10ms]`, strict: the staleness bound is 20 ms.
const A: Ordinal = Ordinal(1);
/// `event e`
const E: Ordinal = Ordinal(2);
/// `signal b`, with no bound.
const B: Ordinal = Ordinal(3);

struct Disp;

const STRICT: Timing = Timing {
    mode: TimingMode::StrictPeriodic,
    min: Some(Duration(10_000)),
    max: Some(Duration(10_000)),
};

impl Interface for Disp {
    const CATALOG: &'static CatalogRef = &CAT;
    const NUMBER: InterfaceNo = NO;
    const PROVISIONAL: bool = false;
    const NAME: &'static str = "Disp";
    const MEMBERS: &'static [Member] = &[
        Member {
            ordinal: A,
            kind: Kind::Signal,
            name: "a",
            timing: Some(STRICT),
            payloads: &[],
            streams: &[],
        },
        Member {
            ordinal: E,
            kind: Kind::Event,
            name: "e",
            timing: None,
            payloads: &[],
            streams: &[],
        },
        Member {
            ordinal: B,
            kind: Kind::Signal,
            name: "b",
            timing: None,
            payloads: &[],
            streams: &[],
        },
    ];
}

fn publish(port: &mut impl SignalWriter, ord: Ordinal, value: &[u8]) {
    port.set(NO, ord, value).unwrap();
    port.commit();
}

#[test]
fn held_value_yields_sample_first() {
    let lb: Loopback<FlatBuffers> = Loopback::new(CAT);
    let mut producer = lb.attach();
    publish(&mut producer, A, &[5]);
    let mut consumer = lb.attach().consume::<Disp>().unwrap();
    match consumer.try_next() {
        Some(Update::Sample { ord, bytes, .. }) => {
            assert_eq!(ord, A);
            assert_eq!(bytes, vec![5]);
        }
        other => panic!("expected the held sample, got {other:?}"),
    }
    assert_eq!(
        consumer.try_next(),
        None,
        "a signal never published yields nothing"
    );
    assert_eq!(consumer.try_next(), None, "the held value is yielded once");
}

#[test]
fn silent_producer_goes_stale() {
    let mut lb: Loopback<FlatBuffers> = Loopback::new(CAT);
    let mut producer = lb.attach();
    let mut consumer = lb.attach().consume::<Disp>().unwrap();
    publish(&mut producer, A, &[1]);
    assert!(matches!(consumer.try_next(), Some(Update::Sample { .. })));
    lb.advance(Duration(20_000));
    assert_eq!(consumer.try_next(), None, "the bound itself is not stale");
    lb.advance(Duration(1));
    assert_eq!(consumer.try_next(), Some(Update::Stale { ord: A }));
    assert_eq!(consumer.try_next(), None, "stale is reported once");
}

#[test]
fn next_sample_yields_fresh_then_sample() {
    let mut lb: Loopback<FlatBuffers> = Loopback::new(CAT);
    let mut producer = lb.attach();
    let mut consumer = lb.attach().consume::<Disp>().unwrap();
    publish(&mut producer, A, &[1]);
    assert!(matches!(consumer.try_next(), Some(Update::Sample { .. })));
    lb.advance(Duration(20_001));
    assert_eq!(consumer.try_next(), Some(Update::Stale { ord: A }));
    publish(&mut producer, A, &[2]);
    assert_eq!(consumer.try_next(), Some(Update::Fresh { ord: A }));
    match consumer.try_next() {
        Some(Update::Sample { ord, bytes, .. }) => {
            assert_eq!(ord, A);
            assert_eq!(bytes, vec![2]);
        }
        other => panic!("expected the sample after Fresh, got {other:?}"),
    }
    assert_eq!(consumer.try_next(), None);
}

#[test]
fn event_occurrence_is_yielded() {
    let lb: Loopback<FlatBuffers> = Loopback::new(CAT);
    let mut producer = lb.attach();
    let mut consumer = lb.attach().consume::<Disp>().unwrap();
    producer.raise(NO, E, &[9, 9], None).unwrap();
    match consumer.try_next() {
        Some(Update::Occurrence { occurrence, bytes }) => {
            assert_eq!(occurrence.ord, E);
            assert_eq!(bytes, vec![9, 9]);
        }
        other => panic!("expected an occurrence, got {other:?}"),
    }
}

#[test]
fn unbounded_signal_never_goes_stale() {
    let mut lb: Loopback<FlatBuffers> = Loopback::new(CAT);
    let mut producer = lb.attach();
    let mut consumer = lb.attach().consume::<Disp>().unwrap();
    publish(&mut producer, B, &[1]);
    assert!(matches!(
        consumer.try_next(),
        Some(Update::Sample { ord: B, .. })
    ));
    lb.advance(Duration(10_000_000));
    assert_eq!(consumer.try_next(), None);
}

#[test]
fn a_payload_larger_than_the_buffer_is_read_whole() {
    let lb: Loopback<FlatBuffers> = Loopback::new(CAT);
    let mut producer = lb.attach();
    let mut consumer = lb.attach().consume::<Disp>().unwrap();
    let big = vec![3u8; 500];
    publish(&mut producer, B, &big);
    producer.raise(NO, E, &big, None).unwrap();
    let mut seen = 0;
    while let Some(update) = consumer.try_next() {
        match update {
            Update::Sample { bytes, .. } | Update::Occurrence { bytes, .. } => {
                assert_eq!(bytes, big);
                seen += 1;
            }
            other => panic!("unexpected {other:?}"),
        }
    }
    assert_eq!(seen, 2);
}

#[test]
fn next_blocking_wakes_on_a_publication_from_another_thread() {
    let lb: Loopback<FlatBuffers> = Loopback::new(CAT);
    let mut producer = lb.attach();
    let mut consumer = lb.attach().consume::<Disp>().unwrap();
    let handle = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(50));
        publish(&mut producer, B, &[4]);
    });
    match consumer.next_blocking() {
        Update::Sample { ord, bytes, .. } => {
            assert_eq!(ord, B);
            assert_eq!(bytes, vec![4]);
        }
        other => panic!("expected a sample, got {other:?}"),
    }
    handle.join().unwrap();
}

#[test]
fn next_blocking_wakes_on_an_event_from_another_thread() {
    let lb: Loopback<FlatBuffers> = Loopback::new(CAT);
    let mut producer = lb.attach();
    let mut consumer = lb.attach().consume::<Disp>().unwrap();
    let handle = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(50));
        producer.raise(NO, E, &[1], None).unwrap();
    });
    assert!(matches!(
        consumer.next_blocking(),
        Update::Occurrence { .. }
    ));
    handle.join().unwrap();
}

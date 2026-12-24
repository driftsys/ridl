//! The clock source of a loopback runtime: manual, system (read as TAI) or
//! supplied.

use std::sync::atomic::{AtomicI64, Ordering};
use std::time::{Duration as StdDuration, SystemTime, UNIX_EPOCH};

use ridl_loopback::{ClockSource, Loopback, TAI_MINUS_UTC};
use ridl_rt::contract::{
    CatalogHash, CatalogRef, Interface, InterfaceNo, Kind, Member, Ordinal, Timing, TimingMode,
    Tolerance,
};
use ridl_rt::port::{
    Caller, Clock, CoherentSignals, EventRaiseAt, EventSink, EventSource, Handler, RaiseError,
    RawSample, SignalReader, SignalWriter,
};
use ridl_rt::sample::{Duration, Envelope, Freshness, Provenance, Timestamp};
use std::sync::Arc;

const CAT: CatalogRef = CatalogRef {
    name: "clock-test",
    hash: CatalogHash([9; 32]),
};
const NO: InterfaceNo = InterfaceNo(1);
const FAST: Ordinal = Ordinal(1);

/// `signal fast @1ms`, strict: stale after two periods, 2 ms.
struct Fast;

impl Interface for Fast {
    const CATALOG: &'static CatalogRef = &CAT;
    const NUMBER: InterfaceNo = NO;
    const PROVISIONAL: bool = false;
    const NAME: &'static str = "Fast";
    const MEMBERS: &'static [Member] = &[Member {
        ordinal: FAST,
        kind: Kind::Signal,
        name: "fast",
        timing: Some(Timing {
            mode: TimingMode::StrictPeriodic,
            min: Some(Duration(1_000)),
            max: Some(Duration(1_000)),
        }),
        payloads: &[],
        streams: &[],
    }];
}

/// A clock that returns the values of a script, one per read, then the last
/// value again.
struct Script(Vec<i64>, AtomicI64);

impl Clock for Script {
    fn now(&self) -> Timestamp {
        let i = usize::try_from(self.1.fetch_add(1, Ordering::SeqCst)).expect("index");
        Timestamp(self.0[i.min(self.0.len() - 1)])
    }
}

fn supplied(values: &[i64]) -> ClockSource {
    ClockSource::Supplied(Box::new(Script(values.to_vec(), AtomicI64::new(0))))
}

#[test]
fn a_system_clock_reads_tai() {
    let rt = Loopback::with_clock(CAT, ClockSource::System);
    let utc = i64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_micros(),
    )
    .unwrap();
    let expected = utc + TAI_MINUS_UTC.0;
    assert_eq!(TAI_MINUS_UTC, Duration(37_000_000));
    assert!((rt.now().0 - expected).abs() < 1_000_000);
}

#[test]
fn a_system_clock_loopback_ages_a_signal_in_real_time() {
    let mut rt = Loopback::with_clock(CAT, ClockSource::System);
    rt.set_tolerance(Tolerance::EXACT);
    rt.register::<Fast>();
    rt.set(NO, FAST, &[1]).unwrap();
    rt.commit();
    let mut out = [0u8; 4];
    std::thread::sleep(StdDuration::from_millis(3));
    let freshness = rt.read(NO, FAST, &mut out).unwrap().freshness;
    assert!(
        matches!(freshness, Freshness::Stale { .. }),
        "{freshness:?}"
    );
}

#[test]
fn a_supplied_clock_is_read() {
    let rt = Loopback::with_clock(CAT, supplied(&[7_000]));
    assert_eq!(rt.now(), Timestamp(7_000));
}

#[test]
fn a_clock_source_that_steps_back_never_moves_now_back() {
    // The first value is the read that stamps the creation of the store, and
    // the source steps back right after it.
    let rt = Loopback::with_clock(CAT, supplied(&[9_000, 8_000, 9_500]));
    let reads = [rt.now(), rt.now(), rt.now()];
    assert_eq!(
        reads,
        [Timestamp(9_000), Timestamp(9_500), Timestamp(9_500)],
        "the floor holds a step back and follows the source past it"
    );
}

#[test]
#[should_panic(expected = "the system clock")]
fn advance_on_a_system_clock_panics() {
    Loopback::with_clock(CAT, ClockSource::System).advance(Duration(1));
}

#[test]
#[should_panic(expected = "a supplied clock")]
fn advance_on_a_supplied_clock_names_the_source() {
    Loopback::with_clock(CAT, supplied(&[0])).advance(Duration(1));
}

#[test]
fn the_manual_clock_is_the_default() {
    let mut rt = Loopback::new(CAT);
    assert_eq!(rt.now(), Timestamp(0));
    assert_eq!(rt.now(), Timestamp(0));
    rt.advance(Duration(5));
    assert_eq!(rt.now(), Timestamp(5));
}

/// A clock that reads a value the test sets.
struct Shared(Arc<AtomicI64>);

impl Clock for Shared {
    fn now(&self) -> Timestamp {
        Timestamp(self.0.load(Ordering::SeqCst))
    }
}

fn shared_at(value: i64) -> (Loopback, Arc<AtomicI64>) {
    let cell = Arc::new(AtomicI64::new(value));
    let rt = Loopback::with_clock(CAT, ClockSource::Supplied(Box::new(Shared(cell.clone()))));
    rt.set_tolerance(Tolerance::EXACT);
    (rt, cell)
}

const EVENT: Ordinal = Ordinal(2);

#[test]
fn raise_at_compares_the_stamp_with_the_supplied_clock() {
    let (mut rt, _) = shared_at(5_000);
    rt.subscribe(NO, &[EVENT]).unwrap();
    rt.raise_at(NO, EVENT, &[1], None, Timestamp(5_000))
        .expect("a stamp equal to now is accepted");
    assert_eq!(
        rt.raise_at(NO, EVENT, &[2], None, Timestamp(5_001)),
        Err(RaiseError::InvalidStamp)
    );
}

#[test]
fn raise_stamps_with_the_supplied_clock() {
    let (mut rt, _) = shared_at(5_000);
    rt.subscribe(NO, &[EVENT]).unwrap();
    rt.raise(NO, EVENT, &[1], None).unwrap();
    let mut out = [0u8; 4];
    let occurrence = rt.next(&mut out).unwrap().expect("delivered");
    assert_eq!(occurrence.envelope.stamp, Timestamp(5_000));
}

#[test]
fn a_call_is_stamped_with_the_supplied_clock() {
    let (rt, _) = shared_at(5_000);
    let mut caller = rt.caller();
    let mut handler = rt.handler();
    handler.serve(NO, &[EVENT]).unwrap();
    caller.command(NO, EVENT, &[1], None).unwrap();
    let mut out = [0u8; 4];
    let claim = handler.next_claim(&mut out).unwrap().expect("claim");
    assert_eq!(claim.envelope.stamp, Timestamp(5_000));
}

#[test]
fn a_coherent_read_ages_against_the_supplied_clock() {
    let (mut rt, cell) = shared_at(1_000);
    rt.register::<Fast>();
    rt.set(NO, FAST, &[1]).unwrap();
    rt.commit();
    cell.store(5_000, Ordering::SeqCst);
    let mut out = [0u8; 4];
    let mut samples = [RawSample {
        provenance: Provenance::Init,
        freshness: Freshness::Unbounded,
        envelope: Envelope {
            stamp: Timestamp(0),
            seq: 0,
        },
        len: 0,
    }];
    rt.read_coherent(NO, &[FAST], &mut out, &mut samples)
        .unwrap();
    // Published at 1 000, stale after two 1 000 µs periods: 5 000 is 2 000 late.
    assert_eq!(
        samples[0].freshness,
        Freshness::Stale {
            by: Duration(2_000)
        }
    );
}

/// A trace context `raise_at` carries to the source.
const TRACE: ridl_rt::trace::TraceContext = ridl_rt::trace::TraceContext {
    trace_id: [7; 16],
    span_id: [3; 8],
    flags: 1,
};

#[test]
fn raise_at_on_the_sink_handle_carries_the_trace_context() {
    let mut rt = Loopback::new(CAT);
    rt.advance(Duration(1_000));
    rt.subscribe(NO, &[EVENT]).unwrap();
    rt.sink()
        .raise_at(NO, EVENT, &[1], Some(TRACE), Timestamp(900))
        .unwrap();
    let mut out = [0u8; 4];
    let occurrence = rt.next(&mut out).unwrap().expect("delivered");
    assert_eq!(occurrence.trace, Some(TRACE));
    assert_eq!(occurrence.envelope.stamp, Timestamp(900));
}

/// The event limit of the default ceiling is 3 840 bytes; this is above it.
const OVERSIZE: [u8; 4_000] = [0; 4_000];

#[test]
fn the_stamp_is_checked_before_the_size() {
    let mut rt = Loopback::new(CAT);
    rt.advance(Duration(1_000));
    assert!(matches!(
        rt.raise_at(NO, EVENT, &OVERSIZE, None, Timestamp(900)),
        Err(RaiseError::TooLarge { .. })
    ));
    assert_eq!(
        rt.raise_at(NO, EVENT, &OVERSIZE, None, Timestamp(1_001)),
        Err(RaiseError::InvalidStamp),
        "a too-late stamp on an oversize occurrence is refused for its stamp"
    );
}

#[test]
fn a_too_large_refusal_leaves_the_last_stamp_unchanged() {
    let mut rt = Loopback::new(CAT);
    rt.advance(Duration(1_000));
    rt.subscribe(NO, &[EVENT]).unwrap();
    assert!(matches!(
        rt.raise_at(NO, EVENT, &OVERSIZE, None, Timestamp(900)),
        Err(RaiseError::TooLarge { .. })
    ));
    rt.raise_at(NO, EVENT, &[1], None, Timestamp(800))
        .expect("the refused occurrence did not set the last stamp");
}

#[test]
fn the_order_rule_spans_every_sink_handle_of_one_runtime() {
    let mut rt = Loopback::new(CAT);
    rt.advance(Duration(1_000));
    let mut first = rt.sink();
    let mut second = rt.sink();
    first
        .raise_at(NO, EVENT, &[1], None, Timestamp(900))
        .unwrap();
    assert_eq!(
        second.raise_at(NO, EVENT, &[2], None, Timestamp(800)),
        Err(RaiseError::InvalidStamp)
    );
}

#[test]
fn envelope_stamps_do_not_step_back_with_a_supplied_clock() {
    // Each `raise` reads the clock twice: once for the stamp and once for the
    // check against `now`. The source steps back, then past its first value.
    // Its first value is the read that stamps the creation of the store.
    let script = [9_000, 9_000, 9_000, 8_000, 8_000, 9_500, 9_500];
    let mut rt = Loopback::with_clock(CAT, supplied(&script));
    rt.subscribe(NO, &[EVENT]).unwrap();
    for tag in 1..=3u8 {
        let _ = rt.raise(NO, EVENT, &[tag], None);
    }
    let mut out = [0u8; 4];
    let mut stamps = Vec::new();
    while let Some(occurrence) = rt.next(&mut out).unwrap() {
        stamps.push(occurrence.envelope.stamp);
    }
    assert_eq!(
        stamps,
        [Timestamp(9_000), Timestamp(9_000), Timestamp(9_500)]
    );
}

#[test]
fn an_unpublished_signal_is_stamped_with_the_creation_time() {
    let (rt, cell) = shared_at(5_000);
    cell.store(9_000, Ordering::SeqCst);
    let init = Envelope {
        stamp: Timestamp(5_000),
        seq: 0,
    };
    let mut out = [0u8; 4];
    let raw = rt.read(NO, FAST, &mut out).unwrap();
    assert_eq!(raw.envelope, init, "read");

    let mut samples = [RawSample {
        provenance: Provenance::Init,
        freshness: Freshness::Unbounded,
        envelope: Envelope {
            stamp: Timestamp(0),
            seq: 0,
        },
        len: 0,
    }];
    rt.read_coherent(NO, &[FAST], &mut out, &mut samples)
        .unwrap();
    assert_eq!(samples[0].envelope, init, "read_coherent");
}

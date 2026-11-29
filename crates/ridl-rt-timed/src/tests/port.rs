//! The timed port wrapper over the loopback runtime and over a scripted port.
//!
//! The tests set the clock of the wrapper by hand (`set_now`) and drive the
//! timer with `step`, so no test depends on the time it takes to run.

use std::sync::{Arc, Mutex};
use std::{vec, vec::Vec};

use crate::plan::Micros;
use crate::{DeferredError, Timed, TimedExt, Timer};
use ridl_loopback::Loopback;
use ridl_rt::contract::{
    CatalogHash, CatalogRef, Interface, InterfaceNo, Kind, Member, Ordinal, Timing, TimingMode,
};
use ridl_rt::encoding::FlatBuffers;
use ridl_rt::error::Contract;
use ridl_rt::port::{
    Attached, Encoded, EventSink, EventSource, RaiseError, SignalReader, SignalWriter, WriteError,
};
use ridl_rt::sample::{Duration, Provenance};

const CAT: CatalogRef = CatalogRef {
    name: "timed-test",
    hash: CatalogHash([3; 32]),
};

const NO: InterfaceNo = InterfaceNo(1);
/// `signal a @[100ms..1s]`
const A: Ordinal = Ordinal(1);
/// `signal s @50ms`
const S: Ordinal = Ordinal(2);
/// `event e @[50ms..500ms]`
const E: Ordinal = Ordinal(3);
/// `signal b @[100ms..1s]`
const B: Ordinal = Ordinal(4);

struct T;

const fn member(ordinal: Ordinal, kind: Kind, mode: TimingMode, min: i64, max: i64) -> Member {
    Member {
        ordinal,
        kind,
        name: "m",
        timing: Some(Timing {
            mode,
            min: Some(Duration(min)),
            max: Some(Duration(max)),
        }),
        payloads: &[],
        streams: &[],
    }
}

impl Interface for T {
    const CATALOG: &'static CatalogRef = &CAT;
    const NUMBER: InterfaceNo = NO;
    const PROVISIONAL: bool = false;
    const NAME: &'static str = "T";
    const MEMBERS: &'static [Member] = &[
        member(A, Kind::Signal, TimingMode::Range, 100_000, 1_000_000),
        member(S, Kind::Signal, TimingMode::StrictPeriodic, 50_000, 50_000),
        member(E, Kind::Event, TimingMode::Range, 50_000, 500_000),
        member(B, Kind::Signal, TimingMode::Range, 100_000, 1_000_000),
    ];
}

const MS: u64 = 1_000;

type Port = Timed<T, Loopback<FlatBuffers>>;

fn wrap(lb: &Loopback<FlatBuffers>) -> (Port, Timer<Loopback<FlatBuffers>>) {
    let (port, timer) = lb.attach().timed::<T>().expect("a valid timing");
    port.set_now(Micros(0));
    (port, timer)
}

/// The bytes of the latest publication of `ord`, `None` before the first.
fn read(lb: &Loopback<FlatBuffers>, ord: Ordinal) -> Option<Vec<u8>> {
    let mut out = [0u8; 16];
    let sample = lb.reader().read(NO, ord, &mut out).expect("a read");
    match sample.provenance {
        Provenance::Init => None,
        _ => Some(out[..sample.len].to_vec()),
    }
}

fn seq_of(lb: &Loopback<FlatBuffers>, ord: Ordinal) -> u64 {
    let mut out = [0u8; 16];
    lb.reader()
        .read(NO, ord, &mut out)
        .expect("a read")
        .envelope
        .seq
}

#[derive(Default)]
struct Log {
    sets: usize,
    raises: usize,
    commits: usize,
}

/// A port that records its calls and refuses on request.
struct Probe {
    log: Arc<Mutex<Log>>,
    cap: usize,
    busy_raise: bool,
}

impl Probe {
    fn new(cap: usize, busy_raise: bool) -> (Probe, Arc<Mutex<Log>>) {
        let log = Arc::new(Mutex::new(Log::default()));
        (
            Probe {
                log: Arc::clone(&log),
                cap,
                busy_raise,
            },
            log,
        )
    }
}

impl Attached for Probe {
    fn catalog(&self) -> &CatalogRef {
        &CAT
    }
}

impl Encoded for Probe {
    type Encoding = FlatBuffers;
}

impl SignalWriter for Probe {
    fn set(&mut self, _: InterfaceNo, _: Ordinal, bytes: &[u8]) -> Result<(), WriteError> {
        self.log.lock().unwrap().sets += 1;
        if bytes.len() > self.cap {
            return Err(WriteError::TooLarge { cap: self.cap });
        }
        Ok(())
    }
    fn invalidate(&mut self, _: InterfaceNo, _: Ordinal) -> Result<(), WriteError> {
        Ok(())
    }
    fn touch(&mut self, _: InterfaceNo, _: Ordinal) -> Result<(), WriteError> {
        Ok(())
    }
    fn commit(&mut self) {
        self.log.lock().unwrap().commits += 1;
    }
}

impl EventSink for Probe {
    fn raise(
        &mut self,
        _: InterfaceNo,
        _: Ordinal,
        _: &[u8],
        _: Option<ridl_rt::trace::TraceContext>,
    ) -> Result<(), RaiseError> {
        self.log.lock().unwrap().raises += 1;
        if self.busy_raise {
            return Err(RaiseError::Busy);
        }
        Ok(())
    }
}

#[test]
fn publisher_flow_sends_through_loopback() {
    let lb = Loopback::new(CAT);
    let (mut port, _timer) = wrap(&lb);
    port.set(NO, A, &[1, 2]).unwrap();
    assert_eq!(read(&lb, A), None, "staged values are not published");
    port.commit();
    assert_eq!(read(&lb, A), Some(vec![1, 2]));
}

#[test]
fn non_member_refused() {
    let lb = Loopback::new(CAT);
    let (mut port, _timer) = wrap(&lb);
    let unknown = Err(WriteError::Contract(Contract::UnknownInteraction));
    assert_eq!(port.set(NO, Ordinal(99), &[1]), unknown);
    assert_eq!(port.set(InterfaceNo(2), A, &[1]), unknown);
    assert_eq!(port.set(NO, E, &[1]), unknown, "an event is not a signal");
    assert_eq!(port.touch(NO, Ordinal(99)), unknown);
    assert_eq!(port.invalidate(NO, Ordinal(99)), unknown);
    assert_eq!(
        port.raise(NO, Ordinal(99), &[1], None),
        Err(RaiseError::Contract(Contract::UnknownInteraction))
    );
    assert_eq!(
        port.raise(NO, A, &[1], None),
        Err(RaiseError::Contract(Contract::UnknownInteraction)),
        "a signal is not an event"
    );
}

#[test]
fn clones_stage_separately() {
    let lb = Loopback::new(CAT);
    let (mut a, _timer) = wrap(&lb);
    let mut b = a.clone();
    a.set(NO, A, &[1]).unwrap();
    b.commit();
    assert_eq!(read(&lb, A), None, "another clone's commit sends nothing");
    a.commit();
    assert_eq!(read(&lb, A), Some(vec![1]));
}

#[test]
fn last_committed_wins_across_clones() {
    let lb = Loopback::new(CAT);
    let (mut a, timer) = wrap(&lb);
    let mut b = a.clone();
    a.set(NO, A, &[0]).unwrap();
    a.commit(); // leading edge: the window of `a` is 0..100 ms

    // Inside the window: clone `b` commits first, clone `a` last.
    a.set_now(Micros(10 * MS));
    a.set(NO, A, &[2]).unwrap();
    b.set(NO, A, &[3]).unwrap();
    b.commit();
    a.commit();
    timer.step(Micros(100 * MS));
    assert_eq!(read(&lb, A), Some(vec![2]), "the last commit wins");

    // The reverse order in the next window: clone `b` commits last.
    a.set_now(Micros(110 * MS));
    a.set(NO, A, &[4]).unwrap();
    b.set(NO, A, &[5]).unwrap();
    a.commit();
    b.commit();
    timer.step(Micros(200 * MS));
    assert_eq!(read(&lb, A), Some(vec![5]), "the last commit wins");
}

#[test]
fn signal_and_event_one_cycle() {
    let lb = Loopback::new(CAT);
    let mut source = lb.source();
    source.subscribe(NO, &[E]).unwrap();
    let (mut port, timer) = wrap(&lb);

    port.set(NO, A, &[1]).unwrap();
    assert_eq!(port.raise(NO, E, &[9], None), Ok(()));
    port.commit();
    assert_eq!(read(&lb, A), Some(vec![1]));
    let mut out = [0u8; 8];
    let first = source.next(&mut out).unwrap().expect("the first event");
    assert_eq!(&out[..first.len], &[9]);

    // The next cycle, 10 ms later: the event is inside its window and waits;
    // the signal `b` is outside its window and goes at once.
    port.set_now(Micros(10 * MS));
    port.set(NO, B, &[7]).unwrap();
    assert_eq!(port.raise(NO, E, &[8], None), Ok(()));
    port.commit();
    assert_eq!(read(&lb, B), Some(vec![7]), "not delayed by the event");
    assert!(source.next(&mut out).unwrap().is_none(), "the event waits");

    timer.step(Micros(50 * MS));
    let second = source.next(&mut out).unwrap().expect("the queued event");
    assert_eq!(&out[..second.len], &[8], "not delayed by the signal");
}

#[test]
fn one_inner_commit_per_cycle() {
    let (probe, log) = Probe::new(64, false);
    let (mut port, _timer) = probe.timed::<T>().unwrap();
    port.set_now(Micros(0));
    port.set(NO, A, &[1]).unwrap();
    port.raise(NO, E, &[9], None).unwrap();
    port.commit();
    let log = log.lock().unwrap();
    assert_eq!((log.sets, log.raises, log.commits), (1, 1, 1));
}

#[test]
fn split_commit_per_signal() {
    let lb = Loopback::new(CAT);
    let (mut port, timer) = wrap(&lb);
    port.set(NO, A, &[1]).unwrap();
    port.commit();

    port.set_now(Micros(10 * MS));
    port.set(NO, A, &[2]).unwrap();
    port.set(NO, B, &[3]).unwrap();
    port.commit();
    assert_eq!(read(&lb, B), Some(vec![3]), "`b` is outside its window");
    assert_eq!(read(&lb, A), Some(vec![1]), "`a` waits for its window end");

    port.set_now(Micros(100 * MS));
    timer.step(Micros(100 * MS));
    assert_eq!(read(&lb, A), Some(vec![2]));
}

#[test]
fn send_error_not_returned_by_next_call() {
    let mut lb = Loopback::new(CAT);
    lb.set_limit(NO, A, 4);
    let (mut port, timer) = wrap(&lb);
    port.set(NO, A, &[0; 8]).unwrap();
    port.commit(); // the inner port refuses the value
    assert_eq!(read(&lb, A), None);

    assert_eq!(
        port.set(NO, A, &[1, 2]),
        Ok(()),
        "the old failure is not returned"
    );
    port.commit();
    assert_eq!(
        read(&lb, A),
        Some(vec![1, 2]),
        "a refused send opens no window"
    );
    timer.step(Micros(0));

    assert_eq!(
        port.take_error(A),
        Some(DeferredError::Write(WriteError::TooLarge { cap: 4 }))
    );
    assert_eq!(port.take_error(A), None, "the error is returned once");
}

#[test]
fn refused_first_write_opens_no_window() {
    let mut lb = Loopback::new(CAT);
    lb.set_limit(NO, A, 4);
    let (mut port, timer) = wrap(&lb);
    port.set(NO, A, &[0; 8]).unwrap();
    port.commit(); // refused at 0 ms
    port.set_now(Micros(10 * MS));
    port.set(NO, A, &[5]).unwrap();
    port.commit();
    assert_eq!(read(&lb, A), Some(vec![5]), "visible at 10 ms, not 100 ms");
    // The refused value scheduled no refresh: nothing is sent at 500 ms.
    timer.step(Micros(500 * MS));
    assert_eq!(seq_of(&lb, A), 1);
}

#[test]
fn immediate_raise_returns_inner_error() {
    let (probe, log) = Probe::new(64, true);
    let (mut port, timer) = probe.timed::<T>().unwrap();
    port.set_now(Micros(0));
    assert_eq!(port.raise(NO, E, &[1], None), Err(RaiseError::Busy));
    // Nothing is queued and no window is open: the next raise reaches the
    // inner port at once.
    assert_eq!(port.raise(NO, E, &[2], None), Err(RaiseError::Busy));
    timer.step(Micros(1_000 * MS));
    assert_eq!(log.lock().unwrap().raises, 2, "nothing was queued");
    assert_eq!(
        port.take_error(E),
        None,
        "the caller got the error directly"
    );
}

#[test]
fn cap_cached_after_first_refusal() {
    let (probe, log) = Probe::new(4, false);
    let (mut port, _timer) = probe.timed::<T>().unwrap();
    port.set_now(Micros(0));
    port.set(NO, A, &[0; 8]).unwrap(); // the wrapper cannot know the limit yet
    port.commit();
    assert_eq!(log.lock().unwrap().sets, 1);

    assert_eq!(
        port.set(NO, A, &[0; 8]),
        Err(WriteError::TooLarge { cap: 4 })
    );
    assert_eq!(
        log.lock().unwrap().sets,
        1,
        "the inner port was not reached"
    );
    assert_eq!(port.set(NO, A, &[0; 4]), Ok(()));
}

#[test]
fn take_error_is_per_member() {
    let mut lb = Loopback::new(CAT);
    lb.set_limit(NO, A, 4);
    let (mut port, _timer) = wrap(&lb);
    port.set(NO, A, &[0; 8]).unwrap();
    port.set(NO, B, &[0; 8]).unwrap();
    port.commit();
    assert_eq!(port.take_error(B), None);
    assert_eq!(
        port.take_error(A),
        Some(DeferredError::Write(WriteError::TooLarge { cap: 4 }))
    );
}

#[test]
fn dropped_timer_detaches() {
    let lb = Loopback::new(CAT);
    let (mut port, timer) = wrap(&lb);
    drop(timer);
    assert_eq!(port.set(NO, A, &[1]), Err(WriteError::Detached));
    assert_eq!(port.touch(NO, A), Err(WriteError::Detached));
    assert_eq!(port.invalidate(NO, A), Err(WriteError::Detached));
    assert_eq!(port.raise(NO, E, &[1], None), Err(RaiseError::Detached));
}

#[test]
fn never_started_timer_detaches_after_1s() {
    let lb = Loopback::new(CAT);
    let (mut port, _timer) = wrap(&lb);
    port.set(NO, A, &[1]).unwrap();
    port.commit(); // the refresh of `a` falls due at 900 ms
    port.set_now(Micros(950 * MS));
    assert_eq!(port.set(NO, A, &[2]), Ok(()), "created less than 1 s ago");
    port.set_now(Micros(1_100 * MS));
    assert_eq!(port.set(NO, A, &[3]), Err(WriteError::Detached));
    port.set_now(Micros(1_101 * MS));
    assert_eq!(port.touch(NO, A), Err(WriteError::Detached), "sticky");
}

#[test]
fn started_timer_is_not_detached_by_lateness() {
    let lb = Loopback::new(CAT);
    let (mut port, timer) = wrap(&lb);
    port.set(NO, A, &[1]).unwrap();
    port.commit();
    timer.step(Micros(10 * MS)); // the timer has started
    port.set_now(Micros(1_100 * MS));
    assert_eq!(port.set(NO, A, &[3]), Ok(()));
}

#[test]
fn notification_wake_sends_no_early_refresh() {
    let lb = Loopback::new(CAT);
    let (mut port, timer) = wrap(&lb);
    port.set(NO, A, &[1]).unwrap();
    port.commit(); // the refresh of `a` falls due at 900 ms; early window 100 ms
    port.set_now(Micros(750 * MS));
    port.set(NO, B, &[1]).unwrap();
    port.commit(); // `b` opens a window until 850 ms
    port.set_now(Micros(820 * MS));
    port.set(NO, B, &[2]).unwrap();
    port.commit(); // held: deadline 850 ms
    timer.wake_at(Micros(820 * MS));
    assert_eq!(seq_of(&lb, A), 1, "no deadline is due at 820 ms");
    assert_eq!(read(&lb, B), Some(vec![1]));
    timer.step(Micros(850 * MS));
    assert_eq!(read(&lb, B), Some(vec![2]));
    assert_eq!(
        seq_of(&lb, A),
        2,
        "the refresh is sent with the deadline at 850 ms"
    );
}

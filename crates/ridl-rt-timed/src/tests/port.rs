//! The timed port wrapper over the loopback runtime and over a scripted port.
//!
//! The tests set the clock of the wrapper by hand (`set_now`) and drive the
//! timer with `step`, so no test depends on the time it takes to run.

use std::format;
use std::string::String;
use std::sync::{Arc, Mutex};
use std::task::{Wake, Waker};
use std::{vec, vec::Vec};

use crate::plan::Micros;
use crate::{DeferredError, Timed, TimedExt, Timer, TimingOptions};
use ridl_loopback::Loopback;
use ridl_rt::contract::{
    CatalogHash, CatalogRef, Interface, InterfaceNo, Kind, Member, Ordinal, Sizes, Timing,
    TimingMode,
};
use ridl_rt::encoding::FlatBuffers;
use ridl_rt::error::Contract;
use ridl_rt::payload::{EncodeError, Encoded as PayloadEncoded, Payload, Ref, VerifyError};
use ridl_rt::port::{
    Attached, Clock, Encoded, EventRaiseAt, EventSink, EventSource, RaiseError, SignalReader,
    SignalWriter, WriteError,
};
use ridl_rt::sample::{Cause, Duration, Provenance, Timestamp};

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
        bytes: &[u8],
        _: Option<ridl_rt::trace::TraceContext>,
    ) -> Result<(), RaiseError> {
        self.log.lock().unwrap().raises += 1;
        if self.busy_raise {
            return Err(RaiseError::Busy);
        }
        if bytes.len() > self.cap {
            return Err(RaiseError::TooLarge { cap: self.cap });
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

fn provenance(lb: &Loopback<FlatBuffers>, ord: Ordinal) -> Provenance {
    let mut out = [0u8; 16];
    lb.reader()
        .read(NO, ord, &mut out)
        .expect("a read")
        .provenance
}

#[test]
fn touch_refreshes_the_published_value() {
    let lb = Loopback::new(CAT);
    let (mut port, _timer) = wrap(&lb);
    port.set(NO, A, &[1]).unwrap();
    port.commit();
    let first = seq_of(&lb, A);
    port.set_now(Micros(150 * MS));
    port.touch(NO, A).unwrap();
    port.commit();
    assert_eq!(read(&lb, A), Some(vec![1]), "the value is unchanged");
    assert_eq!(seq_of(&lb, A), first + 1, "the touch is one publication");
}

#[test]
fn invalidate_marks_the_signal_invalid() {
    let lb = Loopback::new(CAT);
    let (mut port, _timer) = wrap(&lb);
    port.set(NO, A, &[1]).unwrap();
    port.commit();
    assert_eq!(provenance(&lb, A), Provenance::Live);
    port.set_now(Micros(150 * MS));
    port.invalidate(NO, A).unwrap();
    port.commit();
    assert!(matches!(provenance(&lb, A), Provenance::Invalid(_)));
}

/// A `touch` stages only when nothing else is staged for the signal, and a
/// `set` or an `invalidate` replaces what is staged.
#[test]
fn staging_follows_the_signal_writer_rules() {
    let lb = Loopback::new(CAT);
    let (mut port, _timer) = wrap(&lb);
    port.set(NO, A, &[1]).unwrap();
    port.commit();
    let first = seq_of(&lb, A);

    // A set, then a touch: the value is kept, in one publication.
    port.set_now(Micros(150 * MS));
    port.set(NO, A, &[2]).unwrap();
    port.touch(NO, A).unwrap();
    port.commit();
    assert_eq!(read(&lb, A), Some(vec![2]), "the touch did not replace it");
    assert_eq!(seq_of(&lb, A), first + 1);

    // A touch, then a set: the set wins.
    port.set_now(Micros(300 * MS));
    port.touch(NO, A).unwrap();
    port.set(NO, A, &[3]).unwrap();
    port.commit();
    assert_eq!(read(&lb, A), Some(vec![3]));
    assert_eq!(provenance(&lb, A), Provenance::Live);

    // An invalidate, then a touch: the invalidate is kept.
    port.set_now(Micros(450 * MS));
    port.invalidate(NO, A).unwrap();
    port.touch(NO, A).unwrap();
    port.commit();
    assert!(matches!(provenance(&lb, A), Provenance::Invalid(_)));

    // A set, then an invalidate: the invalidate wins.
    port.set_now(Micros(600 * MS));
    port.set(NO, A, &[4]).unwrap();
    port.invalidate(NO, A).unwrap();
    port.commit();
    assert_eq!(provenance(&lb, A), Provenance::Invalid(Cause::Declared));
}

/// A `touch` before the first write publishes nothing and is not an error.
#[test]
fn touch_before_the_first_write_sends_nothing() {
    let lb = Loopback::new(CAT);
    let (mut port, _timer) = wrap(&lb);
    assert_eq!(port.touch(NO, A), Ok(()));
    port.commit();
    assert_eq!(read(&lb, A), None);
    assert_eq!(provenance(&lb, A), Provenance::Init);
}

/// A staged write that is committed after the timer stopped is not sent.
#[test]
fn commit_after_stop_sends_nothing() {
    let lb = Loopback::new(CAT);
    let (mut port, timer) = wrap(&lb);
    port.set(NO, A, &[1]).unwrap();
    drop(timer);
    port.commit();
    assert_eq!(read(&lb, A), None);
}

/// A port that is a `SignalWriter` and not an `EventSink` can be wrapped, and
/// its signals are timed (D-34).
struct WriterOnly(Arc<Mutex<usize>>);

impl Attached for WriterOnly {
    fn catalog(&self) -> &CatalogRef {
        &CAT
    }
}

impl Encoded for WriterOnly {
    type Encoding = FlatBuffers;
}

impl SignalWriter for WriterOnly {
    fn set(&mut self, _: InterfaceNo, _: Ordinal, _: &[u8]) -> Result<(), WriteError> {
        *self.0.lock().unwrap() += 1;
        Ok(())
    }
    fn invalidate(&mut self, _: InterfaceNo, _: Ordinal) -> Result<(), WriteError> {
        Ok(())
    }
    fn touch(&mut self, _: InterfaceNo, _: Ordinal) -> Result<(), WriteError> {
        Ok(())
    }
    fn commit(&mut self) {}
}

#[test]
fn a_port_that_only_writes_signals_can_be_wrapped() {
    let sets = Arc::new(Mutex::new(0));
    let (mut port, timer) = WriterOnly(Arc::clone(&sets)).timed::<T>().unwrap();
    port.set_now(Micros(0));
    port.set(NO, A, &[1]).unwrap();
    port.commit();
    port.set(NO, A, &[2]).unwrap();
    port.commit(); // inside the window: held
    assert_eq!(*sets.lock().unwrap(), 1);
    timer.step(Micros(100 * MS));
    assert_eq!(*sets.lock().unwrap(), 2, "the held value is sent");
}

#[test]
fn report_counts_a_refused_send() {
    let mut lb = Loopback::new(CAT);
    lb.set_limit(NO, A, 4);
    let (mut port, _timer) = wrap(&lb);
    assert_eq!(port.report().send_failed, vec![]);
    port.set(NO, A, &[0; 8]).unwrap();
    port.commit(); // the inner port refuses the value
    assert_eq!(port.report().send_failed, vec![(A, 1)]);
    assert!(port.report().nested.is_empty());
}

/// A strict signal through the wrapper and the timer: the first value goes at
/// once, the newest value goes at the tick, and a tick with no new value is a
/// touch.
#[test]
fn strict_signal_through_the_wrapper_and_the_timer() {
    let lb = Loopback::new(CAT);
    let (mut port, timer) = wrap(&lb);
    port.set(NO, S, &[1]).unwrap();
    port.commit();
    assert_eq!(read(&lb, S), Some(vec![1]), "the first write goes at once");
    port.set_now(Micros(10 * MS));
    port.set(NO, S, &[2]).unwrap();
    port.commit();
    port.set(NO, S, &[3]).unwrap();
    port.commit();
    assert_eq!(read(&lb, S), Some(vec![1]), "held for the tick");
    timer.step(Micros(50 * MS));
    assert_eq!(read(&lb, S), Some(vec![3]), "the newest value at the tick");
    let at_tick = seq_of(&lb, S);
    timer.step(Micros(100 * MS));
    assert_eq!(read(&lb, S), Some(vec![3]));
    assert_eq!(seq_of(&lb, S), at_tick + 1, "an unchanged tick is a touch");
}

/// The cap that an inner port reports for an event is cached, as it is for a
/// signal.
#[test]
fn raise_cap_cached_after_first_refusal() {
    let (probe, log) = Probe::new(4, false);
    let (mut port, _timer) = probe.timed::<T>().unwrap();
    port.set_now(Micros(0));
    assert_eq!(
        port.raise(NO, E, &[0; 8], None),
        Err(RaiseError::TooLarge { cap: 4 })
    );
    assert_eq!(log.lock().unwrap().raises, 1);
    // A short occurrence is sent and opens the window of `min`.
    assert_eq!(port.raise(NO, E, &[1], None), Ok(()));
    assert_eq!(
        port.raise(NO, E, &[0; 8], None),
        Err(RaiseError::TooLarge { cap: 4 }),
        "the wrapper refuses it, so nothing is queued"
    );
    assert_eq!(log.lock().unwrap().raises, 2);
}

/// The build warning names the interface, the member, and its bounds, one
/// line for each warning, in the order of the members.
#[test]
fn partial_timing_warning_names_the_member_and_its_bounds() {
    const fn narrow(ordinal: Ordinal, name: &'static str, min: i64, max: i64) -> Member {
        Member {
            ordinal,
            kind: Kind::Signal,
            name,
            timing: Some(Timing {
                mode: TimingMode::Range,
                min: Some(Duration(min)),
                max: Some(Duration(max)),
            }),
            payloads: &[],
            streams: &[],
        }
    }
    struct Narrow;
    impl Interface for Narrow {
        const CATALOG: &'static CatalogRef = &CAT;
        const NUMBER: InterfaceNo = NO;
        const PROVISIONAL: bool = false;
        const NAME: &'static str = "Narrow";
        const MEMBERS: &'static [Member] = &[
            narrow(A, "temperature", 6_000, 8_000),
            narrow(B, "pressure", 3_000, 9_000),
        ];
    }
    let lines = Arc::new(Mutex::new(Vec::new()));
    let subscriber = Collect(Arc::clone(&lines));
    let lb = Loopback::new(CAT);
    tracing::subscriber::with_default(subscriber, || {
        let _ = lb.attach().timed::<Narrow>().expect("a valid timing");
    });
    let lines = lines.lock().unwrap();
    assert_eq!(lines.len(), 3, "{lines:?}");
    let expected = [
        ("temperature", "6000", "8000", "MarginBelowFloor"),
        ("temperature", "6000", "8000", "MinBeyondRefresh"),
        ("pressure", "3000", "9000", "MarginBelowFloor"),
    ];
    for (line, (member, min, max, warning)) in lines.iter().zip(expected) {
        for part in [
            String::from("interface=\"Narrow\""),
            format!("member=\"{member}\""),
            format!("min=Some(Duration({min}))"),
            format!("max=Some(Duration({max}))"),
            format!("{warning} {{"),
        ] {
            assert!(line.contains(&part), "{part} is not in {line}");
        }
    }
}

/// A subscriber that keeps the fields of every event as one line.
pub(super) struct Collect(pub(super) Arc<Mutex<Vec<String>>>);

struct Fields(String);

impl tracing::field::Visit for Fields {
    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn core::fmt::Debug) {
        use core::fmt::Write;
        let _ = write!(self.0, "{}={:?} ", field.name(), value);
    }
}

impl tracing::Subscriber for Collect {
    fn enabled(&self, _: &tracing::Metadata<'_>) -> bool {
        true
    }
    fn new_span(&self, _: &tracing::span::Attributes<'_>) -> tracing::span::Id {
        tracing::span::Id::from_u64(1)
    }
    fn record(&self, _: &tracing::span::Id, _: &tracing::span::Record<'_>) {}
    fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}
    fn event(&self, event: &tracing::Event<'_>) {
        let mut fields = Fields(String::new());
        event.record(&mut fields);
        self.0.lock().unwrap().push(fields.0);
    }
    fn enter(&self, _: &tracing::span::Id) {}
    fn exit(&self, _: &tracing::span::Id) {}
}

/// A deadline in the future does not detach a timer that never started, even
/// when the wrapper is older than 1 s.
#[test]
fn never_started_timer_with_a_future_deadline_is_not_detached() {
    let lb = Loopback::new(CAT);
    let (mut port, _timer) = wrap(&lb);
    port.set_now(Micros(1_050 * MS));
    port.set(NO, A, &[1]).unwrap();
    port.commit(); // the refresh falls due at 1,950 ms
    port.set_now(Micros(1_100 * MS));
    assert_eq!(port.set(NO, A, &[2]), Ok(()), "no deadline is due");
}

/// A waker that counts its wake-ups.
struct Count(std::sync::atomic::AtomicUsize);

impl Count {
    fn woken(&self) -> usize {
        self.0.load(std::sync::atomic::Ordering::SeqCst)
    }
}

impl Wake for Count {
    fn wake(self: Arc<Self>) {
        self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }
}

/// A sink that waits for room is woken when the timer takes an occurrence out
/// of the queue, not at a wake-up that frees nothing.
#[test]
fn room_waiter_is_woken_when_a_queue_shrinks() {
    let (probe, _log) = Probe::new(64, false);
    let opts = TimingOptions::default().max_queue(1);
    let (mut port, timer) = probe.timed_with::<T>(opts).unwrap();
    port.set_now(Micros(0));
    assert_eq!(port.raise(NO, E, &[1], None), Ok(()), "sent at once");
    port.set_now(Micros(MS));
    assert_eq!(port.raise(NO, E, &[2], None), Ok(()), "queued: full now");
    let count = Arc::new(Count(Default::default()));
    let waker = Waker::from(Arc::clone(&count));
    assert_eq!(
        port.raise_waiting(NO, E, &[3], None, Some(&waker)),
        Err(RaiseError::Busy)
    );
    timer.wake_at(Micros(10 * MS));
    assert_eq!(count.woken(), 0, "nothing was sent at 10 ms");
    timer.wake_at(Micros(50 * MS));
    assert_eq!(count.woken(), 1, "the queued occurrence was sent");
}

/// A waiter for a send from the queue is not woken at a wake-up that sends
/// nothing, although the queue has room: no send can change its refusal.
#[test]
fn room_waiter_is_not_woken_without_a_send() {
    use crate::engine::Cores;
    use crate::plan::build_plan;
    use crate::shared::{lock, Shared};

    let opts = TimingOptions::default();
    let (plan, _) = build_plan(T::MEMBERS, &opts, &[]).unwrap();
    let shared = Shared::new(Cores::new(vec![(NO, plan)], &opts), (), NO, vec![(NO, E)]);
    let count = Arc::new(Count(Default::default()));
    let waker = Waker::from(Arc::clone(&count));
    let mut state = lock(&shared.state);
    state.wait_for_room((NO, E), &waker);
    assert!(state.due_wakers(Micros(MS), false).is_empty());
    let woken = state.due_wakers(Micros(MS), true);
    assert_eq!(woken.len(), 1, "a queue shrank and has room");
    assert!(state.due_wakers(Micros(MS), true).is_empty(), "taken once");
}

/// A port whose event answers come from a script; after the script, `Busy`.
struct Script {
    answers: std::collections::VecDeque<Result<(), RaiseError>>,
}

impl Attached for Script {
    fn catalog(&self) -> &CatalogRef {
        &CAT
    }
}

impl Encoded for Script {
    type Encoding = FlatBuffers;
}

impl EventSink for Script {
    fn raise(
        &mut self,
        _: InterfaceNo,
        _: Ordinal,
        _: &[u8],
        _: Option<ridl_rt::trace::TraceContext>,
    ) -> Result<(), RaiseError> {
        self.answers.pop_front().unwrap_or(Err(RaiseError::Busy))
    }
}

/// `event e @[50ms..]`: no TTL, so the drain limit bounds the drain.
struct NoTtl;

impl Interface for NoTtl {
    const CATALOG: &'static CatalogRef = &CAT;
    const NUMBER: InterfaceNo = NO;
    const PROVISIONAL: bool = false;
    const NAME: &'static str = "NoTtl";
    const MEMBERS: &'static [Member] = &[Member {
        ordinal: E,
        kind: Kind::Event,
        name: "e",
        timing: Some(Timing {
            mode: TimingMode::Range,
            min: Some(Duration(50_000)),
            max: None,
        }),
        payloads: &[],
        streams: &[],
    }];
}

/// An inner port that accepts a send between two runs of `Busy` ends the first
/// run: the drain limit counts from the first refusal of the second run.
#[test]
fn drain_limit_counts_from_the_run_of_refusals_after_an_accepted_send() {
    let script = Script {
        answers: [Ok(()), Err(RaiseError::Busy), Ok(())].into(),
    };
    let opts = TimingOptions::default().drain_limit(core::time::Duration::from_secs(1));
    let (mut port, timer) = script.timed_with::<NoTtl>(opts).unwrap();
    port.set_now(Micros(0));
    assert_eq!(port.raise(NO, E, &[1], None), Ok(()), "sent at once");
    assert_eq!(port.raise(NO, E, &[2], None), Ok(()), "queued");
    assert_eq!(port.raise(NO, E, &[3], None), Ok(()), "queued");
    timer.begin_drain(Micros(0));
    timer.step(Micros(50 * MS)); // the second occurrence: refused, retried
    timer.step(Micros(60 * MS)); // accepted: the run of refusals ends
    timer.step(Micros(110 * MS)); // the third occurrence: refused again
                                  // The limit of the first run would be 1,050 ms; the second run began at
                                  // 110 ms, so the limit is 1,110 ms.
    timer.step(Micros(1_050 * MS));
    assert_eq!(port.report().drain_dropped, vec![], "not dropped yet");
    timer.step(Micros(1_110 * MS));
    assert_eq!(port.report().drain_dropped, vec![(E, 1)]);
}

/// The same refusal through `Timer::wake_at`: the queue has room, but only a
/// send from the queue admits the raise, so a wake-up that sends nothing does
/// not wake the sink.
#[test]
fn room_waiter_with_room_is_not_woken_by_a_wake_that_sends_nothing() {
    let (probe, _log) = Probe::new(64, false);
    let (mut port, timer) = probe.timed::<T>().unwrap();
    port.set_now(Micros(0));
    assert_eq!(port.raise(NO, E, &[0], None), Ok(()), "sent at once");
    for tag in 1..=9 {
        assert_eq!(port.raise(NO, E, &[tag], None), Ok(()), "queued");
    }
    // The window of the first send ends at 50 ms. The tenth occurrence is the
    // last one the budget admits (`max` less the margin, 450 ms).
    port.set_now(Micros(50 * MS));
    assert_eq!(port.raise(NO, E, &[10], None), Ok(()), "queued");
    let count = Arc::new(Count(Default::default()));
    let waker = Waker::from(Arc::clone(&count));
    assert_eq!(
        port.raise_waiting(NO, E, &[11], None, Some(&waker)),
        Err(RaiseError::Busy),
        "the backlog alone exceeds the budget although the queue has room"
    );
    timer.wake_at(Micros(49 * MS));
    assert_eq!(count.woken(), 0, "nothing was sent at 49 ms");
    timer.wake_at(Micros(50 * MS));
    assert_eq!(count.woken(), 1, "the head of the queue was sent");
}

/// A sink that registered after an inner `Busy` is not woken by the call that
/// registered it: that call changes no deadline. A later call that queues an
/// occurrence moves the deadline of the core earlier, and its notification
/// wakes the sink before its retry time, although the inner port freed
/// nothing. The sink is polled one more time.
#[test]
fn a_notification_of_a_later_raise_wakes_a_sink_waiting_for_a_retry() {
    let script = Script {
        answers: [Err(RaiseError::Busy), Ok(())].into(),
    };
    let (mut port, _timer) = script.timed::<NoTtl>().unwrap();
    port.set_now(Micros(0));
    let count = Arc::new(Count(Default::default()));
    let waker = Waker::from(Arc::clone(&count));
    assert_eq!(
        port.raise_waiting(NO, E, &[1], None, Some(&waker)),
        Err(RaiseError::Busy),
        "the inner port is busy"
    );
    assert_eq!(
        count.woken(),
        0,
        "the call that registered does not wake it"
    );
    assert_eq!(port.raise(NO, E, &[2], None), Ok(()), "sent at once");
    assert_eq!(count.woken(), 0, "no deadline moved");
    assert_eq!(port.raise(NO, E, &[3], None), Ok(()), "queued");
    assert_eq!(
        count.woken(),
        1,
        "the queued occurrence moved the deadline: woken before its retry time"
    );
}

/// A payload for the stand-in publisher: one byte.
struct Level(u8);

impl Payload<FlatBuffers> for Level {
    const MAX_SIZE: usize = 1;
    type Buffer = [u8; 1];
    const BUFFER: [u8; 1] = [0];
    type View<'a> = &'a [u8];

    fn encode<'o>(&self, out: &'o mut [u8]) -> Result<PayloadEncoded<'o, &'o [u8]>, EncodeError> {
        let last = out.len() - 1;
        out[last] = self.0;
        let bytes: &'o [u8] = &out[last..];
        Ok(PayloadEncoded { bytes, view: bytes })
    }

    fn verify(buf: &[u8]) -> Result<&[u8], VerifyError> {
        Ok(buf)
    }

    fn decode(r: Ref<'_, Self, FlatBuffers>) -> Self {
        Level(r.bytes()[0])
    }
}

impl Sizes<FlatBuffers> for T {
    const RESERVATIONS: &'static [u64] = &[1, 1, 1, 1];
    const MAX_BUFFER_SIZE: usize = 0;
    const EVENT_SOURCE_BUFFER_SIZE: usize = 1;
    type ClaimBuffer = [u8; 0];
    type EventBuffer = [u8; 1];
    const CLAIM_BUFFER: [u8; 0] = [];
    const EVENT_BUFFER: [u8; 1] = [0];
}

/// A hand-written stand-in for the generated `Publisher`, which owns a port
/// `W` and calls `set`, `commit` and `raise` on it. It carries the bounds of
/// the generated struct (`ridl-backend-rust`, `face.rs`): `W: Encoded +
/// SignalWriter + EventSink`, the interface's `Sizes` and one `Payload` per
/// value type, all in `W::Encoding`. The generated face cannot be built in
/// these tests without a codegen step, so this one checks that `Timed`
/// satisfies the same bounds, in particular `Encoded`, and that the call
/// sequence of a publisher works through it.
struct Publisher<W: Encoded + SignalWriter + EventSink>
where
    T: Sizes<W::Encoding>,
    Level: Payload<W::Encoding>,
{
    port: W,
}

impl<W: Encoded + SignalWriter + EventSink> Publisher<W>
where
    T: Sizes<W::Encoding>,
    Level: Payload<W::Encoding>,
{
    fn publish(&mut self, value: u8) -> Result<(), RaiseError> {
        let mut buffer = <Level as Payload<W::Encoding>>::BUFFER;
        let buf: &mut [u8] = AsMut::as_mut(&mut buffer);
        let encoded = Ref::<Level, W::Encoding>::encode(&Level(value), buf).expect("an encode");
        let bytes = encoded.bytes();
        self.port.set(NO, A, bytes).expect("a signal write");
        self.port.raise(NO, E, bytes, None)?;
        self.port.commit();
        Ok(())
    }
}

#[test]
fn a_publisher_shaped_owner_works_through_the_wrapper() {
    let lb = Loopback::new(CAT);
    let mut source = lb.source();
    source.subscribe(NO, &[E]).unwrap();
    let (port, _timer) = wrap(&lb);
    let mut publisher = Publisher { port };
    assert_eq!(publisher.publish(7), Ok(()));
    assert_eq!(read(&lb, A), Some(vec![7]));
    let mut out = [0u8; 8];
    let event = source
        .next(&mut out)
        .unwrap()
        .expect("the raise is delivered");
    assert_eq!(&out[..event.len], &[7]);
}

/// What `Stamped` received: the call that reached it and the stamp of a
/// `raise_at`, `None` for a `raise`.
type Received = Arc<Mutex<Vec<Option<i64>>>>;

/// A port with a clock that the test sets, which records each event send and
/// answers `raise_at` from a script; after the script, `Ok`.
struct Stamped {
    clock: Arc<std::sync::atomic::AtomicI64>,
    received: Received,
    traces: Arc<Mutex<Vec<Option<ridl_rt::trace::TraceContext>>>>,
    answers: std::collections::VecDeque<Result<(), RaiseError>>,
}

impl Stamped {
    fn new(
        at: i64,
        answers: &[Result<(), RaiseError>],
    ) -> (Stamped, Arc<std::sync::atomic::AtomicI64>, Received) {
        let clock = Arc::new(std::sync::atomic::AtomicI64::new(at));
        let received = Received::default();
        (
            Stamped {
                clock: Arc::clone(&clock),
                received: Arc::clone(&received),
                traces: Arc::default(),
                answers: answers.iter().copied().collect(),
            },
            clock,
            received,
        )
    }
}

impl Attached for Stamped {
    fn catalog(&self) -> &CatalogRef {
        &CAT
    }
}

impl Encoded for Stamped {
    type Encoding = FlatBuffers;
}

impl Clock for Stamped {
    fn now(&self) -> Timestamp {
        Timestamp(self.clock.load(std::sync::atomic::Ordering::SeqCst))
    }
}

impl EventSink for Stamped {
    fn raise(
        &mut self,
        _: InterfaceNo,
        _: Ordinal,
        _: &[u8],
        _: Option<ridl_rt::trace::TraceContext>,
    ) -> Result<(), RaiseError> {
        self.received.lock().unwrap().push(None);
        Ok(())
    }
}

impl EventRaiseAt for Stamped {
    fn raise_at(
        &mut self,
        _: InterfaceNo,
        _: Ordinal,
        _: &[u8],
        trace: Option<ridl_rt::trace::TraceContext>,
        stamp: Timestamp,
    ) -> Result<(), RaiseError> {
        self.received.lock().unwrap().push(Some(stamp.0));
        self.traces.lock().unwrap().push(trace);
        self.answers.pop_front().unwrap_or(Ok(()))
    }
}

/// Every occurrence of a burst that the throttle spreads over `max` reaches
/// the inner port with the port time of its own raise, not the time of its send
/// and not the time of another occurrence's raise.
#[test]
fn a_throttled_burst_keeps_the_raise_stamps() {
    let (stamped, clock, received) = Stamped::new(1_000, &[]);
    let (mut port, timer) = stamped.timed::<T>().unwrap();
    port.set_now(Micros(0));
    let mut expected = Vec::new();
    for tag in 0..10u8 {
        // Each occurrence is raised at its own port time.
        let at = 1_000 + i64::from(tag) * 100;
        clock.store(at, std::sync::atomic::Ordering::SeqCst);
        if port.raise(NO, E, &[tag], None).is_ok() {
            expected.push(Some(at));
        }
    }
    assert!(expected.len() > 2, "at least two occurrences are queued");
    // The port clock moves on, so a stamp read at send time would differ.
    clock.store(400_000, std::sync::atomic::Ordering::SeqCst);
    for step in 1..=10 {
        timer.step(Micros(step * 50 * MS));
    }
    assert_eq!(*received.lock().unwrap(), expected);
}

/// A deferred send that the inner port refuses with `Busy` is queued again and
/// retried with the stamp of its raise.
#[test]
fn a_busy_deferred_send_is_retried_with_its_raise_stamp() {
    let (stamped, clock, received) = Stamped::new(1_000, &[Ok(()), Err(RaiseError::Busy)]);
    let traces = Arc::clone(&stamped.traces);
    let (mut port, timer) = stamped.timed::<T>().unwrap();
    port.set_now(Micros(0));
    assert_eq!(port.raise(NO, E, &[1], None), Ok(()), "sent at once");
    clock.store(2_000, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(
        port.raise(NO, E, &[2], Some(TRACE_QUEUED)),
        Ok(()),
        "queued"
    );
    clock.store(400_000, std::sync::atomic::Ordering::SeqCst);
    for step in 1..=20 {
        timer.step(Micros(step * 50 * MS));
    }
    assert_eq!(
        *received.lock().unwrap(),
        [Some(1_000), Some(2_000), Some(2_000)],
        "the retry carries the raise stamp"
    );
    assert_eq!(
        *traces.lock().unwrap(),
        [None, Some(TRACE_QUEUED), Some(TRACE_QUEUED)],
        "the retry carries the trace context"
    );
}

/// An occurrence sent at once goes through `raise_at` with the port time.
#[test]
fn an_immediate_send_uses_raise_at() {
    let (stamped, _clock, received) = Stamped::new(1_234, &[]);
    let (mut port, _timer) = stamped.timed::<T>().unwrap();
    port.set_now(Micros(0));
    assert_eq!(port.raise(NO, E, &[1], None), Ok(()));
    assert_eq!(*received.lock().unwrap(), [Some(1_234)]);
}

/// An occurrence sent at once and refused with `InvalidStamp` by the inner port
/// is returned to the caller, and no deferred error is recorded for it.
#[test]
fn an_immediate_send_refused_with_invalid_stamp_is_returned() {
    let (stamped, _clock, received) = Stamped::new(0, &[Err(RaiseError::InvalidStamp)]);
    let (mut port, _timer) = stamped.timed::<T>().unwrap();
    port.set_now(Micros(0));
    assert_eq!(port.raise(NO, E, &[1], None), Err(RaiseError::InvalidStamp));
    assert_eq!(
        received.lock().unwrap().len(),
        1,
        "the inner port was asked"
    );
    assert_eq!(
        port.take_error(E),
        None,
        "the caller got the error directly"
    );
}

/// A deferred send that the inner port refuses with `InvalidStamp` is reported
/// as any refused deferred send, and the occurrence is not sent again.
#[test]
fn a_refused_raise_at_drops_the_occurrence_and_reports_it() {
    let (stamped, _clock, received) = Stamped::new(0, &[Ok(()), Err(RaiseError::InvalidStamp)]);
    let (mut port, timer) = stamped.timed::<T>().unwrap();
    port.set_now(Micros(0));
    assert_eq!(port.raise(NO, E, &[1], None), Ok(()), "sent at once");
    assert_eq!(port.raise(NO, E, &[2], None), Ok(()), "queued");
    timer.step(Micros(50 * MS));
    assert_eq!(
        port.take_error(E),
        Some(DeferredError::Raise(RaiseError::InvalidStamp))
    );
    assert_eq!(port.report().send_failed, vec![(E, 1)]);
    timer.step(Micros(100 * MS));
    timer.step(Micros(500 * MS));
    assert_eq!(received.lock().unwrap().len(), 2, "not sent again");
}

impl Clock for Probe {
    fn now(&self) -> Timestamp {
        Timestamp(0)
    }
}

/// Sends as `raise`; the stamp is not checked.
impl EventRaiseAt for Probe {
    fn raise_at(
        &mut self,
        iface: InterfaceNo,
        ord: Ordinal,
        bytes: &[u8],
        trace: Option<ridl_rt::trace::TraceContext>,
        _: Timestamp,
    ) -> Result<(), RaiseError> {
        EventSink::raise(self, iface, ord, bytes, trace)
    }
}

impl Clock for Script {
    fn now(&self) -> Timestamp {
        Timestamp(0)
    }
}

/// Sends as `raise`; the stamp is not checked.
impl EventRaiseAt for Script {
    fn raise_at(
        &mut self,
        iface: InterfaceNo,
        ord: Ordinal,
        bytes: &[u8],
        trace: Option<ridl_rt::trace::TraceContext>,
        _: Timestamp,
    ) -> Result<(), RaiseError> {
        EventSink::raise(self, iface, ord, bytes, trace)
    }
}

/// Trace contexts the event tests send.
const TRACE_NOW: ridl_rt::trace::TraceContext = ridl_rt::trace::TraceContext {
    trace_id: [1; 16],
    span_id: [2; 8],
    flags: 1,
};
const TRACE_QUEUED: ridl_rt::trace::TraceContext = ridl_rt::trace::TraceContext {
    trace_id: [5; 16],
    span_id: [6; 8],
    flags: 0,
};

/// The loopback's `sink()` role handle can be wrapped, and the occurrence sent
/// at once and the one the throttle queues each reach the source with the
/// trace context and the stamp of its own raise.
#[test]
fn a_wrapped_sink_handle_carries_the_trace_and_the_stamp() {
    let mut lb = Loopback::new(CAT);
    let mut source = lb.source();
    source.subscribe(NO, &[E]).unwrap();
    let (mut port, timer) = lb.sink().timed::<T>().expect("a valid timing");
    port.set_now(Micros(0));
    lb.advance(Duration(1_000));
    assert_eq!(
        port.raise(NO, E, &[1], Some(TRACE_NOW)),
        Ok(()),
        "sent at once"
    );
    lb.advance(Duration(1_000));
    assert_eq!(
        port.raise(NO, E, &[2], Some(TRACE_QUEUED)),
        Ok(()),
        "queued"
    );
    let mut out = [0u8; 8];
    let first = source
        .next(&mut out)
        .expect("a delivery")
        .expect("sent at once");
    assert_eq!(out[0], 1);
    assert_eq!(first.envelope.stamp, Timestamp(1_000));
    assert_eq!(first.trace, Some(TRACE_NOW));
    assert!(
        source.next(&mut out).expect("a delivery").is_none(),
        "the second occurrence waits for the timer"
    );
    lb.advance(Duration(100_000));
    timer.step(Micros(50 * MS));
    let mut found = Vec::new();
    while let Some(occurrence) = source.next(&mut out).expect("a delivery") {
        found.push((out[0], occurrence.envelope.stamp, occurrence.trace));
    }
    assert_eq!(found, [(2, Timestamp(2_000), Some(TRACE_QUEUED))]);
}

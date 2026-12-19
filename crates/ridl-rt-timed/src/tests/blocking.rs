//! The blocking timer and the thread shortcut, in real time with short bounds.

use std::{vec, vec::Vec};

use crate::plan::Micros;
use crate::TimedExt;
use ridl_loopback::Loopback;
use ridl_rt::contract::{
    CatalogHash, CatalogRef, Interface, InterfaceNo, Kind, Member, Ordinal, Timing, TimingMode,
};
use ridl_rt::encoding::FlatBuffers;
use ridl_rt::port::{
    Attached, Clock, Encoded, EventRaiseAt, EventSink, RaiseError, SignalReader, SignalWriter,
    WriteError,
};
use ridl_rt::sample::{Duration, Provenance, Timestamp};

const CAT: CatalogRef = CatalogRef {
    name: "blocking-test",
    hash: CatalogHash([4; 32]),
};

const NO: InterfaceNo = InterfaceNo(1);
/// `signal a @[20ms..200ms]`
const A: Ordinal = Ordinal(1);
struct Sig;

const fn member(ordinal: Ordinal, kind: Kind, min: i64, max: Option<i64>) -> Member {
    Member {
        ordinal,
        kind,
        name: "m",
        timing: Some(Timing {
            mode: TimingMode::Range,
            min: Some(Duration(min)),
            max: match max {
                Some(max) => Some(Duration(max)),
                None => None,
            },
        }),
        payloads: &[],
        streams: &[],
    }
}

impl Interface for Sig {
    const CATALOG: &'static CatalogRef = &CAT;
    const NUMBER: InterfaceNo = NO;
    const PROVISIONAL: bool = false;
    const NAME: &'static str = "Sig";
    const MEMBERS: &'static [Member] = &[member(A, Kind::Signal, 20_000, Some(200_000))];
}

fn read(lb: &Loopback<FlatBuffers>) -> (Option<Vec<u8>>, u64) {
    let mut out = [0u8; 16];
    let sample = lb.reader().read(NO, A, &mut out).expect("a read");
    let bytes = match sample.provenance {
        Provenance::Init => None,
        _ => Some(out[..sample.len].to_vec()),
    };
    (bytes, sample.envelope.seq)
}

#[test]
fn stopped_timer_sends_nothing_and_reports_nothing() {
    let lb = Loopback::new(CAT);
    let (mut port, timer) = lb.attach().timed::<Sig>().expect("a valid timing");
    port.set_now(Micros(0));
    port.set(NO, A, &[1]).unwrap();
    port.commit();
    port.set(NO, A, &[2]).unwrap();
    port.commit(); // held until 20 ms
                   // The timer never started and a deadline is 1 s overdue: guard 3 trips.
    port.set_now(Micros(1_100_000));
    assert_eq!(port.set(NO, A, &[3]), Err(WriteError::Detached));
    drop(port);
    let report = timer.run_blocking();
    assert_eq!(read(&lb).0, Some(vec![1]), "a stopped timer sends nothing");
    assert_eq!(report, crate::DrainReport::default());
}

/// `event e @[20ms..200ms]`
const E: Ordinal = Ordinal(2);
struct Ev;

impl Interface for Ev {
    const CATALOG: &'static CatalogRef = &CAT;
    const NUMBER: InterfaceNo = NO;
    const PROVISIONAL: bool = false;
    const NAME: &'static str = "Ev";
    const MEMBERS: &'static [Member] = &[member(E, Kind::Event, 20_000, Some(200_000))];
}

/// A port whose runtime is gone.
struct Gone;

impl Attached for Gone {
    fn catalog(&self) -> &CatalogRef {
        &CAT
    }
}

impl Encoded for Gone {
    type Encoding = FlatBuffers;
}

impl EventSink for Gone {
    fn raise(
        &mut self,
        _: InterfaceNo,
        _: Ordinal,
        _: &[u8],
        _: Option<ridl_rt::trace::TraceContext>,
    ) -> Result<(), RaiseError> {
        Err(RaiseError::Detached)
    }
}

/// An inner `Detached` stops the wrapper and wakes a timer that waits with no
/// deadline, although a clone of the wrapper is still alive.
#[test]
fn inner_detached_wakes_a_waiting_timer() {
    let (mut port, timer) = Gone.timed::<Ev>().expect("a valid timing");
    let (sender, receiver) = std::sync::mpsc::channel();
    let handle = std::thread::spawn(move || sender.send(timer.run_blocking()));
    // Let the timer reach its wait: no deadline exists.
    std::thread::sleep(std::time::Duration::from_millis(100));
    assert_eq!(port.raise(NO, E, &[1], None), Err(RaiseError::Detached));
    let report = receiver
        .recv_timeout(std::time::Duration::from_secs(5))
        .expect("the timer returns although a clone of the wrapper is alive");
    assert_eq!(report, crate::DrainReport::default());
    handle.join().unwrap().unwrap();
    assert_eq!(port.raise(NO, E, &[1], None), Err(RaiseError::Detached));
}

/// `signal g @[20ms..200ms]`
const G: Ordinal = Ordinal(3);
struct Gs;

impl Interface for Gs {
    const CATALOG: &'static CatalogRef = &CAT;
    const NUMBER: InterfaceNo = NO;
    const PROVISIONAL: bool = false;
    const NAME: &'static str = "Gs";
    const MEMBERS: &'static [Member] = &[member(G, Kind::Signal, 20_000, Some(200_000))];
}

impl SignalWriter for Gone {
    fn set(&mut self, _: InterfaceNo, _: Ordinal, _: &[u8]) -> Result<(), WriteError> {
        Err(WriteError::Detached)
    }
    fn invalidate(&mut self, _: InterfaceNo, _: Ordinal) -> Result<(), WriteError> {
        Err(WriteError::Detached)
    }
    fn touch(&mut self, _: InterfaceNo, _: Ordinal) -> Result<(), WriteError> {
        Err(WriteError::Detached)
    }
    fn commit(&mut self) {}
}

/// A timer that finds the wrapper stopped in the middle of its run reports
/// what was counted: here the send that the inner port refused with
/// `Detached`.
#[test]
fn stop_during_the_run_keeps_the_counts() {
    let (mut port, timer) = Gone.timed::<Gs>().expect("a valid timing");
    let (sender, receiver) = std::sync::mpsc::channel();
    let handle = std::thread::spawn(move || sender.send(timer.run_blocking()));
    std::thread::sleep(std::time::Duration::from_millis(100));
    port.set(NO, G, &[1]).unwrap();
    port.commit(); // the leading edge is sent at once, and the port is gone
    let report = receiver
        .recv_timeout(std::time::Duration::from_secs(5))
        .expect("the timer returns although a clone of the wrapper is alive");
    assert_eq!(report.send_failed, [(G, 1)]);
    handle.join().unwrap().unwrap();
}

/// A wrapper that is stopped before the timer runs, after counts exist, gives
/// an empty report: the timer did not run.
#[test]
fn stopped_before_the_run_reports_nothing_after_a_counted_failure() {
    let (mut port, timer) = Gone.timed::<Gs>().expect("a valid timing");
    port.set(NO, G, &[1]).unwrap();
    port.commit(); // the inner port refuses with `Detached`: counted, stopped
    assert_eq!(port.report().send_failed, [(G, 1)]);
    drop(port);
    assert_eq!(timer.run_blocking(), crate::DrainReport::default());
}

/// The timer counts as started when `spawn_thread` returns, before the thread
/// runs, so a deadline that is already due does not detach the wrapper. The
/// body of the thread waits for a signal from the test, so the thread cannot
/// mark the timer started itself before the check.
#[test]
fn spawn_thread_marks_the_timer_started_before_the_thread_runs() {
    let lb = Loopback::new(CAT);
    let (mut port, timer) = lb.attach().timed::<Sig>().expect("a valid timing");
    port.set_now(Micros(0));
    port.set(NO, A, &[1]).unwrap();
    port.commit(); // the refresh falls due at 180 ms
    port.set_now(Micros(1_100_000));
    let (go, gate) = std::sync::mpsc::channel::<()>();
    let (mut port, thread) = crate::timed::spawn_thread_with((port, timer), move |timer| {
        gate.recv().expect("the test releases the thread");
        timer.run_blocking()
    });
    assert_eq!(port.set(NO, A, &[2]), Ok(()), "not detached");
    drop(port);
    go.send(()).expect("the thread waits");
    thread.join().expect("the timer does not panic");
}

/// The public `spawn_thread` marks the timer started before it returns. This
/// test is not deterministic. A correct build always passes it. A build whose
/// `spawn_thread` does not mark the timer started fails it only when the test
/// thread runs before the timer thread marks the timer, so the test repeats the
/// check to make that order likely. The test above covers the order exactly,
/// but it cannot reach the public method.
#[test]
fn public_spawn_thread_marks_the_timer_started_before_the_thread_runs() {
    use crate::TimedPairExt;
    for _ in 0..50 {
        let lb = Loopback::new(CAT);
        let (mut port, timer) = lb.attach().timed::<Sig>().expect("a valid timing");
        port.set_now(Micros(0));
        port.set(NO, A, &[1]).unwrap();
        port.commit(); // the refresh falls due at 180 ms
        port.set_now(Micros(1_100_000));
        let (mut port, thread) = (port, timer).spawn_thread();
        assert_eq!(port.set(NO, A, &[2]), Ok(()), "not detached");
        drop(port);
        thread.join().expect("the timer does not panic");
    }
}

impl Clock for Gone {
    fn now(&self) -> Timestamp {
        Timestamp(0)
    }
}

/// Sends as `raise`; the stamp is not checked.
impl EventRaiseAt for Gone {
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

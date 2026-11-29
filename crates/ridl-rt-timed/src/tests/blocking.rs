//! The blocking timer and the thread shortcut, in real time with short bounds.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration as Wall, Instant};
use std::{vec, vec::Vec};

use crate::plan::Micros;
use crate::{TimedExt, TimedPairExt, TimingOptions};
use ridl_loopback::Loopback;
use ridl_rt::contract::{
    CatalogHash, CatalogRef, Interface, InterfaceNo, Kind, Member, Ordinal, Timing, TimingMode,
};
use ridl_rt::encoding::FlatBuffers;
use ridl_rt::port::{
    Attached, Encoded, EventSink, RaiseError, SignalReader, SignalWriter, WriteError,
};
use ridl_rt::sample::{Duration, Provenance};

const CAT: CatalogRef = CatalogRef {
    name: "blocking-test",
    hash: CatalogHash([4; 32]),
};

const NO: InterfaceNo = InterfaceNo(1);
/// `signal a @[20ms..200ms]`
const A: Ordinal = Ordinal(1);
/// `event e @[10ms..]`
const E: Ordinal = Ordinal(2);

struct Sig;
struct Evt;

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

impl Interface for Evt {
    const CATALOG: &'static CatalogRef = &CAT;
    const NUMBER: InterfaceNo = NO;
    const PROVISIONAL: bool = false;
    const NAME: &'static str = "Evt";
    const MEMBERS: &'static [Member] = &[member(E, Kind::Event, 10_000, None)];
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

/// A port that refuses on request, for the timer thread.
struct Double {
    commits: Arc<AtomicUsize>,
    raises: Arc<AtomicUsize>,
    panic_on_commit: Option<usize>,
    busy_after: Option<usize>,
}

impl Double {
    fn new(panic_on_commit: Option<usize>, busy_after: Option<usize>) -> Double {
        Double {
            commits: Arc::default(),
            raises: Arc::default(),
            panic_on_commit,
            busy_after,
        }
    }
}

impl Attached for Double {
    fn catalog(&self) -> &CatalogRef {
        &CAT
    }
}

impl Encoded for Double {
    type Encoding = FlatBuffers;
}

impl SignalWriter for Double {
    fn set(&mut self, _: InterfaceNo, _: Ordinal, _: &[u8]) -> Result<(), WriteError> {
        Ok(())
    }
    fn invalidate(&mut self, _: InterfaceNo, _: Ordinal) -> Result<(), WriteError> {
        Ok(())
    }
    fn touch(&mut self, _: InterfaceNo, _: Ordinal) -> Result<(), WriteError> {
        Ok(())
    }
    fn commit(&mut self) {
        let n = self.commits.fetch_add(1, Ordering::SeqCst) + 1;
        assert!(self.panic_on_commit != Some(n), "the inner port panics");
    }
}

impl EventSink for Double {
    fn raise(
        &mut self,
        _: InterfaceNo,
        _: Ordinal,
        _: &[u8],
        _: Option<ridl_rt::trace::TraceContext>,
    ) -> Result<(), RaiseError> {
        let n = self.raises.fetch_add(1, Ordering::SeqCst) + 1;
        match self.busy_after {
            Some(after) if n > after => Err(RaiseError::Busy),
            _ => Ok(()),
        }
    }
}

#[test]
fn held_value_sent_before_return() {
    let lb = Loopback::new(CAT);
    let (mut port, timer) = lb
        .attach()
        .timed::<Sig>()
        .expect("a valid timing")
        .spawn_thread();
    port.set(NO, A, &[1]).unwrap();
    port.commit();
    port.set(NO, A, &[2]).unwrap();
    port.commit(); // inside the window: held
    drop(port);
    timer.join().expect("the timer does not panic");
    assert_eq!(read(&lb).0, Some(vec![2]), "the held value is sent first");
}

#[test]
fn refresh_happens_while_running() {
    let lb = Loopback::new(CAT);
    let (mut port, timer) = lb
        .attach()
        .timed::<Sig>()
        .expect("a valid timing")
        .spawn_thread();
    port.set(NO, A, &[1]).unwrap();
    port.commit();
    std::thread::sleep(Wall::from_millis(600));
    let (_, seq) = read(&lb);
    drop(port);
    timer.join().expect("the timer does not panic");
    assert!(seq >= 3, "one write and at least two touches, seq {seq}");
}

#[test]
fn drain_returns_with_busy_forever() {
    let double = Double::new(None, Some(1));
    let opts = TimingOptions::default().drain_limit(Wall::from_millis(100));
    let (mut port, timer) = double
        .timed_with::<Evt>(opts)
        .expect("a valid timing")
        .spawn_thread();
    assert_eq!(port.raise(NO, E, &[1], None), Ok(()));
    assert_eq!(port.raise(NO, E, &[2], None), Ok(()), "queued");
    let started = Instant::now();
    drop(port);
    let report = timer.join().expect("the timer does not panic");
    assert!(
        started.elapsed() < Wall::from_secs(1),
        "the drain is bounded"
    );
    assert_eq!(report.drain_dropped, vec![(E, 1)]);
}

#[test]
fn panic_in_timer_detaches() {
    let double = Double::new(Some(2), None);
    let (mut port, timer) = double
        .timed::<Sig>()
        .expect("a valid timing")
        .spawn_thread();
    port.set(NO, A, &[1]).unwrap();
    port.commit(); // inner commit 1, from this thread
    port.set(NO, A, &[2]).unwrap();
    port.commit(); // held; the timer sends it and its inner commit panics
    assert!(timer.join().is_err(), "the timer thread panicked");
    assert_eq!(port.set(NO, A, &[3]), Err(WriteError::Detached));
    assert_eq!(
        port.set(NO, Ordinal(99), &[3]),
        Err(WriteError::Detached),
        "the refusal is sticky"
    );
}

#[test]
fn port_clock_step_forward_does_not_detach_or_stall() {
    let mut lb = Loopback::new(CAT);
    let (mut port, timer) = lb
        .attach()
        .timed::<Sig>()
        .expect("a valid timing")
        .spawn_thread();
    port.set(NO, A, &[1]).unwrap();
    port.commit();
    // The port's clock steps forward by one hour. The loopback clock cannot
    // run backwards, so only this direction is tested.
    lb.advance(Duration(3_600_000_000));
    std::thread::sleep(Wall::from_millis(30));
    assert_eq!(port.set(NO, A, &[2]), Ok(()), "not detached");
    port.commit();
    assert_eq!(
        read(&lb).0,
        Some(vec![2]),
        "sent at once, outside the window"
    );
    std::thread::sleep(Wall::from_millis(450));
    let (_, seq) = read(&lb);
    assert!(seq >= 3, "the refreshes keep their schedule, seq {seq}");
    assert_eq!(port.set(NO, A, &[3]), Ok(()));
    drop(port);
    timer.join().expect("the timer does not panic");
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

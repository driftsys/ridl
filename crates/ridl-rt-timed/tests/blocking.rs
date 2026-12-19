//! The blocking timer and the thread shortcut, in real time with short bounds.

#![cfg(feature = "std")]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration as Wall, Instant};

use ridl_loopback::Loopback;
use ridl_rt::contract::Interaction;
use ridl_rt::contract::{
    CatalogHash, CatalogRef, Interface, InterfaceNo, Kind, Member, Ordinal, Timing, TimingMode,
};
use ridl_rt::encoding::FlatBuffers;
use ridl_rt::port::{
    Attached, Clock, Encoded, EventRaiseAt, EventSink, EventSource, RaiseError, SignalReader,
    SignalWriter, WriteError,
};
use ridl_rt::sample::{Duration, Provenance, Timestamp};
use ridl_rt_timed::{Margin, MemberMargins, TimedExt, TimedPairExt, TimingOptions};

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

/// Polls `condition` every 5 ms until it holds. A loaded machine delays the
/// timer thread, so the tests wait for an effect and fail only after 10 s
/// instead of sleeping for a fixed time and asserting a count.
fn wait_until(what: &str, mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + Wall::from_secs(10);
    while !condition() {
        assert!(Instant::now() < deadline, "no {what} within 10 s");
        std::thread::sleep(Wall::from_millis(5));
    }
}

/// A port that refuses on request, for the timer thread.
struct Double {
    commits: Arc<AtomicUsize>,
    raises: Arc<AtomicUsize>,
    panic_on_commit: Option<usize>,
    busy_after: Option<usize>,
    refuse_touch: bool,
}

impl Double {
    fn new(panic_on_commit: Option<usize>, busy_after: Option<usize>) -> Double {
        Double {
            commits: Arc::default(),
            raises: Arc::default(),
            panic_on_commit,
            busy_after,
            refuse_touch: false,
        }
    }

    /// A port that refuses every `touch` with `NotOwner`.
    fn refusing_touch() -> Double {
        Double {
            refuse_touch: true,
            ..Double::new(None, None)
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
        if self.refuse_touch {
            Err(WriteError::NotOwner)
        } else {
            Ok(())
        }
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
    wait_until("second refresh", || read(&lb).1 >= 3);
    drop(port);
    timer.join().expect("the timer does not panic");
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
    wait_until("refresh after the step", || read(&lb).1 >= 3);
    assert_eq!(port.set(NO, A, &[3]), Ok(()));
    drop(port);
    timer.join().expect("the timer does not panic");
}

/// A port that refuses every refresh does not keep the timer from returning:
/// the refused refreshes are counted, and the drain ends when the last clone
/// is dropped.
#[test]
fn run_blocking_returns_when_every_touch_is_refused() {
    let (mut port, timer) = Double::refusing_touch()
        .timed::<Sig>()
        .expect("a valid timing")
        .spawn_thread();
    port.set(NO, A, &[1]).unwrap();
    port.commit();
    // The refresh is due after 200 ms less the margin, so a refresh is
    // refused once the timer thread has run.
    wait_until("refused refresh", || {
        port.report().send_failed.iter().any(|(o, _)| *o == A)
    });
    drop(port);
    let (done, result) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = done.send(timer.join());
    });
    let report = result
        .recv_timeout(Wall::from_secs(5))
        .expect("the timer returns")
        .expect("the timer does not panic");
    assert!(
        report.send_failed.iter().any(|(o, n)| *o == A && *n >= 1),
        "the refused refreshes are counted: {report:?}"
    );
}

/// `run_blocking` needs no tokio runtime: with every feature on, it sends a
/// held value at the end of `min` on a plain thread.
/// Gated on `tokio`: it guards against `run_blocking` needing a tokio runtime
/// when the `tokio` feature is on, which the other tests here do not cover.
///
/// The wait is 20 ms. Both checks use one time: the time from `window_at`,
/// which the test reads just before the first `set` and `commit`. The window
/// of 20 ms opens inside the first commit, so the time from `window_at` is not
/// shorter than the time from the opening of the window. A loaded machine can
/// only lengthen a wait, never shorten it, and a stall of the test thread at
/// any point after `window_at` can only lengthen the measured time, so two
/// checks hold under any load.
///
/// The send never comes early. A value that the test thread sees sent less than
/// 19 ms after `window_at` was sent before the end of `min`, and the test
/// fails. A stall of the thread only delays the moment of the read. The test
/// runs all 10 trials for this check, because a timer that sends at once can
/// still look late in a trial where its own thread starts late.
///
/// The send is not late. One trial that stays under the bound shows that the
/// wait itself is short. A loaded machine can stall the test thread until the
/// timer has sent the value, so a trial whose first read does not find the
/// value held proves nothing and is not counted. The test tries up to 10
/// times and passes when one trial saw the value held and measured a time under
/// 50 ms (2.5 times the wait) from `window_at`. A timer that waits 5 times too
/// long (100 ms) fails every trial, and a stall of the thread has to hit all 10
/// trials to fail the test. Each trial waits at most 500 ms from `window_at`
/// for the send, which is 25 times the wait, so a failing run ends within
/// about 5 s.
#[cfg(feature = "tokio")]
#[test]
fn run_blocking_without_a_runtime_sends_the_held_value() {
    let bound = Wall::from_millis(50);
    let earliest = Wall::from_millis(19);
    let mut unusable = 0;
    let mut too_long = Vec::new();
    let mut on_time = false;
    for _ in 0..10 {
        let lb = Loopback::new(CAT);
        let (mut port, timer) = lb.attach().timed::<Sig>().expect("a valid timing");
        let thread = std::thread::spawn(move || timer.run_blocking());
        let window_at = Instant::now();
        port.set(NO, A, &[1]).unwrap();
        port.commit(); // sent at once: the window of 20 ms opens
        port.set(NO, A, &[2]).unwrap();
        port.commit(); // inside the window: held
        let held = read(&lb).0 == Some(vec![1]);
        let give_up = window_at + Wall::from_millis(500);
        while read(&lb).0 != Some(vec![2]) && Instant::now() < give_up {
            std::thread::sleep(Wall::from_millis(1));
        }
        let since_window = window_at.elapsed();
        let sent = read(&lb).0 == Some(vec![2]);
        drop(port);
        thread.join().expect("the timer does not panic");
        assert!(
            !sent || since_window >= earliest,
            "the held value was seen sent {since_window:?} after the window opened, \
             before the end of min"
        );
        if !held {
            unusable += 1;
        } else if sent && since_window < bound {
            on_time = true;
        } else {
            too_long.push(since_window);
        }
    }
    assert!(
        on_time,
        "no trial saw the value held and sent within {bound:?} of the window opening: \
         {unusable} trials where the value was not held at the first read, {} trials too long: \
         {too_long:?}",
        too_long.len()
    );
}

impl Clock for Double {
    fn now(&self) -> Timestamp {
        Timestamp(0)
    }
}

/// Sends as `raise`; the stamp is not checked.
impl EventRaiseAt for Double {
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

/// `event q @[500ms..5s]`
const Q: Ordinal = Ordinal(3);

struct Lifetime;

impl Interface for Lifetime {
    const CATALOG: &'static CatalogRef = &CAT;
    const NUMBER: InterfaceNo = NO;
    const PROVISIONAL: bool = false;
    const NAME: &'static str = "Lifetime";
    const MEMBERS: &'static [Member] = &[member(Q, Kind::Event, 500_000, Some(5_000_000))];
}

/// An occurrence that the throttle holds while the runtime clock passes its
/// raise time plus `max` arrives with its own raise time as its stamp, not the
/// time of its send. The test checks the stamp only. It exercises no consumer
/// discard: the loopback registers no timing here, so it keeps every
/// occurrence whatever its age.
#[test]
fn a_queued_occurrence_arrives_with_its_raise_time_past_max() {
    let mut lb = Loopback::new(CAT);
    let mut source = lb.source();
    source.subscribe(NO, &[Q]).unwrap();
    let (mut port, timer) = lb
        .attach()
        .timed::<Lifetime>()
        .expect("a valid timing")
        .spawn_thread();
    // Each occurrence is raised at its own non-zero port time.
    lb.advance(Duration(1_000_000));
    assert_eq!(port.raise(NO, Q, &[1], None), Ok(()), "sent at once");
    lb.advance(Duration(1_000));
    assert_eq!(port.raise(NO, Q, &[2], None), Ok(()), "queued for 500 ms");
    // The runtime clock passes the second occurrence's raise time plus `max`
    // before the throttle releases it.
    lb.advance(Duration(6_000_000));
    let mut out = [0u8; 8];
    let mut stamps = Vec::new();
    wait_until("second occurrence", || {
        while let Some(occurrence) = source.next(&mut out).expect("a delivery") {
            stamps.push((out[0], occurrence.envelope.stamp.0));
        }
        stamps.len() == 2
    });
    assert_eq!(
        stamps,
        [(1, 1_000_000), (2, 1_001_000)],
        "each carries its own raise time"
    );
    let max = 5_000_000;
    let (_, stamp) = stamps[1];
    assert!(
        stamp + max < lb.now().0,
        "the consumer lifetime has passed at delivery"
    );
    drop(port);
    timer.join().expect("the timer returns");
}

/// `signal x @[..1s]`
const X: Ordinal = Ordinal(1);
const X_MEMBER: Member = member(X, Kind::Signal, 0, Some(1_000_000));
/// `signal y @[..1s]`
const Y: Ordinal = Ordinal(2);
const Y_MEMBER: Member = member(Y, Kind::Signal, 0, Some(1_000_000));

struct Pair;

impl Interface for Pair {
    const CATALOG: &'static CatalogRef = &CAT;
    const NUMBER: InterfaceNo = NO;
    const PROVISIONAL: bool = false;
    const NAME: &'static str = "Pair";
    const MEMBERS: &'static [Member] = &[X_MEMBER, Y_MEMBER];
}

struct XSignal;

impl Interaction for XSignal {
    type Iface = Pair;
    const MEMBER: &'static Member = &X_MEMBER;
    const ROW: usize = 0;
}

fn seq_of(lb: &Loopback<FlatBuffers>, ordinal: Ordinal) -> u64 {
    let mut out = [0u8; 16];
    lb.reader()
        .read(NO, ordinal, &mut out)
        .expect("a read")
        .envelope
        .seq
}

#[test]
fn member_margin_sets_the_refresh_of_one_signal() {
    let lb = Loopback::new(CAT);
    let margins = MemberMargins::<Pair>::default().member::<XSignal>(Margin::new(0.5, Wall::ZERO));
    let (mut port, timer) = lb
        .attach()
        .timed_with_margins::<Pair>(TimingOptions::default(), margins)
        .expect("a valid timing")
        .spawn_thread();
    port.set(NO, X, &[1]).unwrap();
    port.set(NO, Y, &[1]).unwrap();
    port.commit();
    let (x0, y0) = (seq_of(&lb, X), seq_of(&lb, Y));
    let started = Instant::now();
    // x refreshes at 500 ms, y at 900 ms (the default margin of 100 ms).
    wait_until("refresh of x", || seq_of(&lb, X) > x0);
    let x_at = started.elapsed();
    assert_eq!(seq_of(&lb, Y), y0, "y is not refreshed with x");
    wait_until("refresh of y", || seq_of(&lb, Y) > y0);
    let y_at = started.elapsed();
    assert!(x_at >= Wall::from_millis(450), "x refreshed at {x_at:?}");
    assert!(y_at >= Wall::from_millis(850), "y refreshed at {y_at:?}");
    assert!(
        y_at - x_at >= Wall::from_millis(200),
        "the refreshes are {:?} apart, x at {x_at:?} and y at {y_at:?}",
        y_at - x_at
    );
    drop(port);
    timer.join().expect("the timer does not panic");
}

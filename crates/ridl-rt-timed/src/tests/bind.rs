//! The timed bind of a component over a source that hands out a recording
//! port.

use core::cell::{Cell, RefCell};
use core::marker::PhantomData;
use std::error::Error as _;
use std::format;
use std::sync::{Arc, Mutex};
use std::{vec, vec::Vec};

use crate::plan::Micros;
use crate::{
    DeferredError, DrainReport, Timed, TimedBindError, TimedComponent, TimedError, TimedPairExt,
    TimingOptions,
};
use ridl_rt::attach::{CatalogUse, Component, PortSource, Provides};
use ridl_rt::contract::{
    CatalogHash, CatalogRef, Interface, InterfaceNo, Kind, Member, Ordinal, Timing, TimingMode,
};
use ridl_rt::encoding::FlatBuffers;
use ridl_rt::face::{Bind, Face, ProviderFace};
use ridl_rt::port::{
    Attached, Clock, Encoded, EventRaiseAt, EventSink, RaiseError, SignalWriter, WriteError,
};
use ridl_rt::sample::{Duration, Timestamp};
use ridl_rt::trace::TraceContext;

const CAT: CatalogRef = CatalogRef {
    name: "bind-test",
    hash: CatalogHash([4; 32]),
};

const A: Ordinal = Ordinal(1);
const E: Ordinal = Ordinal(2);
const MS: u64 = 1_000;

const fn signal(timing: Option<Timing>) -> Member {
    Member {
        ordinal: A,
        kind: Kind::Signal,
        name: "current",
        timing,
        payloads: &[],
        streams: &[],
    }
}

/// `signal current @[100ms..1s]`
struct Speed;

impl Interface for Speed {
    const CATALOG: &'static CatalogRef = &CAT;
    const NUMBER: InterfaceNo = InterfaceNo(1);
    const PROVISIONAL: bool = false;
    const NAME: &'static str = "Speed";
    const MEMBERS: &'static [Member] = &[signal(Some(Timing {
        mode: TimingMode::Range,
        min: Some(Duration(100_000)),
        max: Some(Duration(1_000_000)),
    }))];
}

/// `signal current`, with no timing.
struct Plain;

impl Interface for Plain {
    const CATALOG: &'static CatalogRef = &CAT;
    const NUMBER: InterfaceNo = InterfaceNo(2);
    const PROVISIONAL: bool = false;
    const NAME: &'static str = "Plain";
    const MEMBERS: &'static [Member] = &[signal(None)];
}

/// `signal current @500us`, a strict period the wrapper cannot meet.
struct Fast;

impl Interface for Fast {
    const CATALOG: &'static CatalogRef = &CAT;
    const NUMBER: InterfaceNo = InterfaceNo(3);
    const PROVISIONAL: bool = false;
    const NAME: &'static str = "Fast";
    const MEMBERS: &'static [Member] = &[signal(Some(Timing {
        mode: TimingMode::StrictPeriodic,
        min: Some(Duration(500)),
        max: Some(Duration(500)),
    }))];
}

/// `signal current` and `event alarm`, with no timing.
struct Both;

impl Interface for Both {
    const CATALOG: &'static CatalogRef = &CAT;
    const NUMBER: InterfaceNo = InterfaceNo(4);
    const PROVISIONAL: bool = false;
    const NAME: &'static str = "Both";
    const MEMBERS: &'static [Member] = &[
        signal(None),
        Member {
            ordinal: E,
            kind: Kind::Event,
            name: "alarm",
            timing: None,
            payloads: &[],
            streams: &[],
        },
    ];
}

/// `signal current @[10ms..50ms]`: the margin of 5 ms that the ratio gives is
/// below the margin floor of 10 ms, so the floor sets the margin.
struct Tight;

impl Interface for Tight {
    const CATALOG: &'static CatalogRef = &CAT;
    const NUMBER: InterfaceNo = InterfaceNo(5);
    const PROVISIONAL: bool = false;
    const NAME: &'static str = "Tight";
    const MEMBERS: &'static [Member] = &[signal(Some(Timing {
        mode: TimingMode::Range,
        min: Some(Duration(10_000)),
        max: Some(Duration(50_000)),
    }))];
}

/// `signal current @[500ms..5s]`: a `min` window long enough to check inside
/// it on a thread.
struct Slow;

impl Interface for Slow {
    const CATALOG: &'static CatalogRef = &CAT;
    const NUMBER: InterfaceNo = InterfaceNo(6);
    const PROVISIONAL: bool = false;
    const NAME: &'static str = "Slow";
    const MEMBERS: &'static [Member] = &[signal(Some(Timing {
        mode: TimingMode::Range,
        min: Some(Duration(500_000)),
        max: Some(Duration(5_000_000)),
    }))];
}

/// `event alarm @[10ms..]`: a throttled event with no TTL.
struct Throttled;

impl Interface for Throttled {
    const CATALOG: &'static CatalogRef = &CAT;
    const NUMBER: InterfaceNo = InterfaceNo(7);
    const PROVISIONAL: bool = false;
    const NAME: &'static str = "Throttled";
    const MEMBERS: &'static [Member] = &[Member {
        ordinal: E,
        kind: Kind::Event,
        name: "alarm",
        timing: Some(Timing {
            mode: TimingMode::Range,
            min: Some(Duration(10_000)),
            max: None,
        }),
        payloads: &[],
        streams: &[],
    }];
}

/// What the inner port received.
#[derive(Default)]
struct Rec {
    sets: Vec<Vec<u8>>,
    raises: Vec<Vec<u8>>,
    /// The interface, the ordinal and the timestamp of each `raise_at`.
    stamps: Vec<(InterfaceNo, Ordinal, Timestamp)>,
    touches: usize,
    commits: usize,
    refuse: bool,
    /// Whether an event raise answers `Busy`.
    busy: bool,
    /// What the clock of the port reads.
    clock: i64,
}

#[derive(Clone)]
struct RecPort(Arc<Mutex<Rec>>);

impl Attached for RecPort {
    fn catalog(&self) -> &CatalogRef {
        &CAT
    }
}

impl Encoded for RecPort {
    type Encoding = FlatBuffers;
}

impl SignalWriter for RecPort {
    fn set(&mut self, _: InterfaceNo, _: Ordinal, bytes: &[u8]) -> Result<(), WriteError> {
        let mut rec = self.0.lock().unwrap();
        if rec.refuse {
            return Err(WriteError::TooLarge { cap: 0 });
        }
        rec.sets.push(bytes.to_vec());
        Ok(())
    }
    fn invalidate(&mut self, _: InterfaceNo, _: Ordinal) -> Result<(), WriteError> {
        Ok(())
    }
    fn touch(&mut self, _: InterfaceNo, _: Ordinal) -> Result<(), WriteError> {
        self.0.lock().unwrap().touches += 1;
        Ok(())
    }
    fn commit(&mut self) {
        self.0.lock().unwrap().commits += 1;
    }
}

impl EventSink for RecPort {
    fn raise(
        &mut self,
        _: InterfaceNo,
        _: Ordinal,
        bytes: &[u8],
        _: Option<TraceContext>,
    ) -> Result<(), RaiseError> {
        let mut rec = self.0.lock().unwrap();
        if rec.busy {
            return Err(RaiseError::Busy);
        }
        rec.raises.push(bytes.to_vec());
        Ok(())
    }
}

impl EventRaiseAt for RecPort {
    fn raise_at(
        &mut self,
        iface: InterfaceNo,
        ord: Ordinal,
        bytes: &[u8],
        trace: Option<TraceContext>,
        at: Timestamp,
    ) -> Result<(), RaiseError> {
        self.0.lock().unwrap().stamps.push((iface, ord, at));
        EventSink::raise(self, iface, ord, bytes, trace)
    }
}

impl Clock for RecPort {
    fn now(&self) -> Timestamp {
        Timestamp(self.0.lock().unwrap().clock)
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Failed;

impl core::fmt::Display for Failed {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("no port")
    }
}

impl std::error::Error for Failed {}

/// A source that counts its calls and keeps what each producer port records.
#[derive(Default)]
struct Source {
    producers: Cell<u32>,
    consumers: Cell<u32>,
    fail: bool,
    asked: RefCell<Vec<(&'static str, InterfaceNo)>>,
    recs: RefCell<Vec<Arc<Mutex<Rec>>>>,
}

impl Source {
    fn rec(&self, n: usize) -> Arc<Mutex<Rec>> {
        Arc::clone(&self.recs.borrow()[n])
    }
}

impl PortSource for Source {
    type Port = RecPort;
    type Error = Failed;

    fn producer<I: Interface>(&self) -> Result<RecPort, Failed> {
        self.producers.set(self.producers.get() + 1);
        self.asked.borrow_mut().push((I::NAME, I::NUMBER));
        if self.fail {
            return Err(Failed);
        }
        let rec = Arc::new(Mutex::new(Rec::default()));
        self.recs.borrow_mut().push(Arc::clone(&rec));
        Ok(RecPort(rec))
    }

    fn consumer(&self, _: &CatalogRef) -> Result<RecPort, Failed> {
        self.consumers.set(self.consumers.get() + 1);
        Err(Failed)
    }
}

/// A hand-written publisher face of interface `I`.
struct Publisher<I, W>(W, PhantomData<fn() -> I>);

impl<I, W> Bind for Publisher<I, W> {
    type Port = W;
    fn new(port: W) -> Self {
        Publisher(port, PhantomData)
    }
}

impl<I: Interface, W> Face for Publisher<I, W> {
    type Interface = I;
}

impl<I: Interface, W> ProviderFace for Publisher<I, W> {}

/// A hand-written publisher face of an interface with a signal and an event:
/// the bounds that a generated `Publisher` of such an interface requires.
struct EventPublisher<I, W>(W, PhantomData<fn() -> I>);

impl<I, W: Encoded + SignalWriter + EventSink> Bind for EventPublisher<I, W> {
    type Port = W;
    fn new(port: W) -> Self {
        EventPublisher(port, PhantomData)
    }
}

impl<I: Interface, W: Encoded + SignalWriter + EventSink> Face for EventPublisher<I, W> {
    type Interface = I;
}

impl<I: Interface, W: Encoded + SignalWriter + EventSink> ProviderFace for EventPublisher<I, W> {}

impl<I: Interface, W: Encoded + SignalWriter + EventSink> EventPublisher<I, W> {
    fn raise(&mut self, bytes: &[u8]) -> Result<(), RaiseError> {
        self.0.raise(I::NUMBER, E, bytes, None)
    }
}

impl<I, W: SignalWriter> Publisher<I, W> {
    fn commit(&mut self) {
        self.0.commit();
    }
}

struct Cruise;

impl Component for Cruise {
    const CATALOGS: &'static [CatalogUse] = &[];
}
impl Provides<Speed> for Cruise {}
impl Provides<Plain> for Cruise {}
impl Provides<Fast> for Cruise {}
impl Provides<Both> for Cruise {}
impl Provides<Tight> for Cruise {}
impl Provides<Slow> for Cruise {}
impl Provides<Throttled> for Cruise {}

type Pub<I> = Publisher<I, Timed<I, RecPort>>;

/// Stages `bytes` for the signal of the interface through the face.
fn set_signal<I: Interface>(face: &mut Pub<I>, bytes: &[u8]) {
    face.0.set(I::NUMBER, A, bytes).unwrap();
}

#[test]
fn the_bind_asks_the_source_for_the_producer_port_once() {
    let s = Source::default();
    assert!(Cruise::timed_publisher::<Pub<Speed>, _>(&s).is_ok());
    assert_eq!(s.producers.get(), 1);
    assert_eq!(s.consumers.get(), 0);
    assert_eq!(
        *s.asked.borrow(),
        [("Speed", InterfaceNo(1))],
        "the bind asks for the interface of the face"
    );
}

#[test]
fn a_source_error_is_returned_as_source() {
    let s = Source {
        fail: true,
        ..Source::default()
    };
    match Cruise::timed_publisher::<Pub<Speed>, _>(&s) {
        Err(e) => assert_eq!(e, TimedBindError::Source(Failed)),
        Ok(_) => panic!("the bind must fail"),
    }
}

#[test]
fn an_unmeetable_timing_is_returned_as_timing() {
    let s = Source::default();
    match Cruise::timed_publisher::<Pub<Fast>, _>(&s) {
        Err(e) => assert_eq!(
            e,
            TimedBindError::Timing(TimedError::PeriodTooShort { ordinal: A })
        ),
        Ok(_) => panic!("the bind must fail"),
    }
    assert_eq!(s.producers.get(), 1);
}

#[test]
fn a_write_through_the_face_reaches_the_inner_port_through_the_timer() {
    let s = Source::default();
    let (mut face, port, timer) = Cruise::timed_publisher::<Pub<Speed>, _>(&s).unwrap();
    port.set_now(Micros(0));
    set_signal(&mut face, &[1]);
    face.commit();
    assert_eq!(s.rec(0).lock().unwrap().sets, vec![vec![1]], "sent at once");
    set_signal(&mut face, &[2]);
    face.commit();
    set_signal(&mut face, &[3]);
    face.commit();
    assert_eq!(
        s.rec(0).lock().unwrap().sets,
        vec![vec![1]],
        "held inside the window of `min`"
    );
    port.set_now(Micros(100 * MS));
    timer.step(Micros(100 * MS));
    assert_eq!(
        s.rec(0).lock().unwrap().sets,
        vec![vec![1], vec![3]],
        "the last committed value is sent when the window ends"
    );
}

#[test]
fn the_returned_port_reports_a_failed_deferred_send() {
    let s = Source::default();
    let (mut face, port, timer) = Cruise::timed_publisher::<Pub<Speed>, _>(&s).unwrap();
    port.set_now(Micros(0));
    set_signal(&mut face, &[1]);
    face.commit();
    set_signal(&mut face, &[2]);
    face.commit();
    s.rec(0).lock().unwrap().refuse = true;
    port.set_now(Micros(100 * MS));
    timer.step(Micros(100 * MS));
    assert_eq!(
        port.take_error(A),
        Some(DeferredError::Write(WriteError::TooLarge { cap: 0 }))
    );
    assert_eq!(port.take_error(A), None, "the error is returned once");
}

#[test]
fn a_commit_on_the_returned_port_does_not_publish_what_the_face_staged() {
    let s = Source::default();
    let (mut face, mut port, _timer) = Cruise::timed_publisher::<Pub<Speed>, _>(&s).unwrap();
    port.set_now(Micros(0));
    set_signal(&mut face, &[1]);
    port.commit();
    assert!(s.rec(0).lock().unwrap().sets.is_empty());
    face.commit();
    assert_eq!(s.rec(0).lock().unwrap().sets, vec![vec![1]]);
}

#[test]
fn dropping_the_returned_port_leaves_the_face_working() {
    let s = Source::default();
    let (mut face, port, _timer) = Cruise::timed_publisher::<Pub<Speed>, _>(&s).unwrap();
    port.set_now(Micros(0));
    drop(port);
    set_signal(&mut face, &[1]);
    face.commit();
    assert_eq!(s.rec(0).lock().unwrap().sets, vec![vec![1]]);
}

#[test]
fn an_interface_without_timing_binds_and_writes_at_once() {
    let s = Source::default();
    let (mut face, port, _timer) = Cruise::timed_publisher::<Pub<Plain>, _>(&s).unwrap();
    port.set_now(Micros(0));
    set_signal(&mut face, &[1]);
    face.commit();
    set_signal(&mut face, &[2]);
    face.commit();
    assert_eq!(s.rec(0).lock().unwrap().sets, vec![vec![1], vec![2]]);
}

#[test]
fn two_binds_ask_the_source_twice() {
    let s = Source::default();
    let (mut first, port_a, _ta) = Cruise::timed_publisher::<Pub<Speed>, _>(&s).unwrap();
    let (_second, port_b, _tb) = Cruise::timed_publisher::<Pub<Speed>, _>(&s).unwrap();
    assert_eq!(s.producers.get(), 2);
    port_a.set_now(Micros(0));
    set_signal(&mut first, &[1]);
    first.commit();
    assert_eq!(s.rec(0).lock().unwrap().sets, vec![vec![1]]);
    assert!(s.rec(1).lock().unwrap().sets.is_empty());
    assert_eq!(port_b.report(), DrainReport::default());
}

/// The interaction of `current` in `Speed`.
struct SpeedCurrent;

impl ridl_rt::contract::Interaction for SpeedCurrent {
    type Iface = Speed;
    const MEMBER: &'static Member = &Speed::MEMBERS[0];
    const ROW: usize = 0;
}

#[test]
fn the_member_margins_reach_the_wrapper() {
    let s = Source::default();
    let margins = crate::MemberMargins::<Speed>::default()
        .member::<SpeedCurrent>(crate::Margin::new(0.9995, core::time::Duration::ZERO));
    match Cruise::timed_publisher_with_margins::<Pub<Speed>, _>(
        &s,
        TimingOptions::default(),
        margins,
    ) {
        Err(e) => assert_eq!(
            e,
            TimedBindError::Timing(TimedError::RefreshUnmeetable { ordinal: A })
        ),
        Ok(_) => panic!("the margins must reach the wrapper"),
    }
    let none = crate::MemberMargins::<Speed>::default();
    assert!(Cruise::timed_publisher_with_margins::<Pub<Speed>, _>(
        &s,
        TimingOptions::default(),
        none
    )
    .is_ok());
}

#[test]
fn the_options_reach_the_wrapper() {
    let opts = TimingOptions::default().margin_ratio(0.9995);
    let s = Source::default();
    assert!(Cruise::timed_publisher::<Pub<Speed>, _>(&s).is_ok());
    match Cruise::timed_publisher_with::<Pub<Speed>, _>(&s, opts) {
        Err(e) => assert_eq!(
            e,
            TimedBindError::Timing(TimedError::RefreshUnmeetable { ordinal: A })
        ),
        Ok(_) => panic!("the options must reach the wrapper"),
    }
}

/// A cause with `Debug` only, so that formatting a `TimedBindError` over it
/// compiles only while the `Display` impl puts no bound on the cause.
#[derive(Debug)]
struct Undisplayed;

#[test]
fn the_display_needs_no_display_of_the_cause() {
    let source: TimedBindError<Undisplayed> = TimedBindError::Source(Undisplayed);
    assert_eq!(format!("{source}"), "the port source returned no port");
    let timing: TimedBindError<Undisplayed> =
        TimedBindError::Timing(TimedError::PeriodTooShort { ordinal: A });
    assert_eq!(format!("{timing}"), "a timing cannot be met");
}

#[test]
fn the_display_of_each_variant_leaves_the_cause_to_source() {
    let source: TimedBindError<Failed> = TimedBindError::Source(Failed);
    assert_eq!(format!("{source}"), "the port source returned no port");
    assert_eq!(
        source.source().map(|e| format!("{e}")),
        Some("no port".into())
    );

    let timing: TimedBindError<Failed> =
        TimedBindError::Timing(TimedError::PeriodTooShort { ordinal: A });
    assert_eq!(format!("{timing}"), "a timing cannot be met");
    assert_eq!(
        timing.source().map(|e| format!("{e}")),
        Some(format!("{}", TimedError::PeriodTooShort { ordinal: A }))
    );
    let from: TimedBindError<Failed> = TimedError::PeriodTooShort { ordinal: A }.into();
    assert_eq!(from, timing);
}

#[test]
fn an_event_face_raises_through_the_wrapper_to_the_inner_port() {
    let s = Source::default();
    let (mut face, _port, _timer) = Cruise::timed_publisher::<EventPublisher<Both, _>, _>(&s)
        .ok()
        .unwrap();
    s.rec(0).lock().unwrap().clock = 4_321;
    face.raise(&[7]).unwrap();
    let rec = s.rec(0);
    let rec = rec.lock().unwrap();
    assert_eq!(rec.raises, vec![vec![7]]);
    assert_eq!(
        rec.stamps,
        [(Both::NUMBER, E, Timestamp(4_321))],
        "the interface, the ordinal and the clock of the port at the raise"
    );
}

/// Binds `Pub<I>`, sends a first value at 0 and steps the timer to `before`
/// and then to `at`. Returns the touches that the inner port saw after each.
fn touches_around<I: Interface>(before: u64, at: u64) -> (usize, usize)
where
    Cruise: Provides<I>,
{
    let s = Source::default();
    let (mut face, port, timer) = Cruise::timed_publisher::<Pub<I>, _>(&s).unwrap();
    port.set_now(Micros(0));
    set_signal(&mut face, &[1]);
    face.commit();
    port.set_now(Micros(before));
    timer.step(Micros(before));
    let first = s.rec(0).lock().unwrap().touches;
    port.set_now(Micros(at));
    timer.step(Micros(at));
    let second = s.rec(0).lock().unwrap().touches;
    (first, second)
}

/// With the default margin ratio of 0.10 the margin of `Speed` is 100 ms, and
/// the refresh is sent from 800 ms: 900 ms is the deadline, and the early
/// window of 100 ms starts the send one wake-up early.
#[test]
fn timed_publisher_uses_the_default_margin_ratio() {
    assert_eq!(
        touches_around::<Speed>(800 * MS - 1, 800 * MS),
        (0, 1),
        "no refresh 1 us before 800 ms, and a refresh at 800 ms"
    );
}

/// With the default margin floor of 10 ms the margin of `Tight` is 10 ms, and
/// the refresh is sent from 30 ms.
#[test]
fn timed_publisher_uses_the_default_margin_floor() {
    assert_eq!(
        touches_around::<Tight>(30 * MS - 1, 30 * MS),
        (0, 1),
        "no refresh 1 us before 30 ms, and a refresh at 30 ms"
    );
}

/// With the default `max_queue` of 64, the queue of a throttled event holds 64
/// occurrences behind the one that is sent at once.
#[test]
fn timed_publisher_uses_the_default_queue_size() {
    let s = Source::default();
    let (mut face, port, _timer) = Cruise::timed_publisher::<EventPublisher<Throttled, _>, _>(&s)
        .ok()
        .unwrap();
    port.set_now(Micros(0));
    assert_eq!(face.raise(&[0]), Ok(()), "sent at once");
    for tag in 1..=64u8 {
        assert_eq!(face.raise(&[tag]), Ok(()), "queued, place {tag}");
    }
    assert_eq!(
        face.raise(&[65]),
        Err(RaiseError::Busy),
        "the queue is full"
    );
    assert_eq!(s.rec(0).lock().unwrap().raises, vec![vec![0]]);
}

/// With the default `drain_limit` of 5 s, an event that the inner port keeps
/// refusing is dropped 5 s after the first refusal of the run.
#[test]
fn timed_publisher_uses_the_default_drain_limit() {
    let s = Source::default();
    let (mut face, port, timer) = Cruise::timed_publisher::<EventPublisher<Throttled, _>, _>(&s)
        .ok()
        .unwrap();
    port.set_now(Micros(0));
    assert_eq!(face.raise(&[1]), Ok(()), "sent at once");
    assert_eq!(face.raise(&[2]), Ok(()), "queued");
    s.rec(0).lock().unwrap().busy = true;
    timer.begin_drain(Micros(0));
    let dropped = || {
        port.report()
            .drain_dropped
            .iter()
            .map(|(_, n)| *n)
            .sum::<usize>()
    };
    // The inner port refuses the queued occurrence at 10 ms.
    timer.step(Micros(10 * MS));
    assert_eq!(dropped(), 0);
    timer.step(Micros(5_009 * MS));
    assert_eq!(dropped(), 0, "not dropped 1 ms before 5 s after 10 ms");
    timer.step(Micros(5_010 * MS));
    assert_eq!(dropped(), 1, "dropped 5 s after the first refusal");
}

#[test]
fn the_pair_of_the_bind_runs_on_a_thread_and_sends_a_deferred_value() {
    let s = Source::default();
    let (mut face, port, timer) = Cruise::timed_publisher::<Pub<Slow>, _>(&s).unwrap();
    let (port, thread) = (port, timer).spawn_thread();
    set_signal(&mut face, &[1]);
    face.commit();
    set_signal(&mut face, &[2]);
    face.commit();
    let rec = s.rec(0);
    // The `min` of `Slow` is 500 ms, so this check runs well inside the
    // window: the second value is held and only the first was sent.
    assert_eq!(rec.lock().unwrap().sets, vec![vec![1]], "held inside `min`");
    let start = std::time::Instant::now();
    while rec.lock().unwrap().sets.len() < 2 {
        assert!(
            start.elapsed() < std::time::Duration::from_secs(5),
            "the deferred value was not sent"
        );
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(rec.lock().unwrap().sets[..2], [vec![1], vec![2]]);
    drop(face);
    drop(port);
    thread.join().expect("the timer does not panic");
}

#[cfg(feature = "tokio")]
#[tokio::test(start_paused = true)]
async fn the_pair_of_the_bind_runs_as_a_task_and_sends_a_deferred_value() {
    let s = Source::default();
    let (mut face, port, timer) = Cruise::timed_publisher::<Pub<Slow>, _>(&s).unwrap();
    let (port, task) = (port, timer).spawn();
    set_signal(&mut face, &[1]);
    face.commit();
    set_signal(&mut face, &[2]);
    face.commit();
    let rec = s.rec(0);
    // The `min` of `Slow` is 500 ms and the clock is paused, so the second
    // value is held and only the first was sent.
    assert_eq!(rec.lock().unwrap().sets, vec![vec![1]], "held inside `min`");
    // The window starts at the first send, which happened at the paused
    // instant of the test start, so the held value is due 500 ms after it.
    tokio::time::advance(std::time::Duration::from_millis(499)).await;
    tokio::task::yield_now().await;
    assert_eq!(
        rec.lock().unwrap().sets,
        vec![vec![1]],
        "held until the end of `min`"
    );
    tokio::time::advance(std::time::Duration::from_millis(1)).await;
    tokio::task::yield_now().await;
    assert_eq!(rec.lock().unwrap().sets[..2], [vec![1], vec![2]]);
    drop(face);
    drop(port);
    task.join().await.expect("the timer does not panic");
}

#[test]
fn a_dropped_timer_of_the_bind_detaches_the_face() {
    let s = Source::default();
    let (mut face, _port, timer) = Cruise::timed_publisher::<Pub<Speed>, _>(&s).unwrap();
    drop(timer);
    assert_eq!(
        face.0.set(Speed::NUMBER, A, &[1]),
        Err(WriteError::Detached)
    );
}

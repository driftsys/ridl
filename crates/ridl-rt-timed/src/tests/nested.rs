//! The timed port wrapper over an interface that has nested instances.
//!
//! One `Outer` interface (number 1) lists two instances of the same `Widget`
//! member list (numbers 2 and 3). Its signal `A` and the signal `W` of each
//! instance share the ordinal 1 on purpose, so that a test shows the timing
//! state is keyed by the interface number as well as by the ordinal.

use core::marker::PhantomData;
use std::sync::{Arc, Mutex};
use std::{vec, vec::Vec};

use crate::engine::{DeferredError, DrainReport};
use crate::plan::Micros;
use crate::{
    ConsumeExt, ConsumeOptions, Timed, TimedComponent, TimedError, TimedExt, Timer, TimingOptions,
    Update,
};
use ridl_loopback::Loopback;
use ridl_rt::attach::{CatalogUse, Component, PortSource, Provides};
use ridl_rt::contract::{
    CatalogHash, CatalogRef, Instance, Interaction, Interface, InterfaceNo, Kind, Member,
    NestedInstance, NestedMember, Ordinal, Signal, Timing, TimingMode, Tolerance,
};
use ridl_rt::encoding::FlatBuffers;
use ridl_rt::error::Contract;
use ridl_rt::face::{Bind, Face, ProviderFace};
use ridl_rt::port::{
    Attached, Clock, Encoded, EventRaiseAt, EventSink, EventSource, Interest, RaiseError,
    RawOccurrence, RawSample, ReadError, SignalReader, SignalWake, SignalWriter, SubscribeError,
    Wakeable, WriteError,
};
use ridl_rt::sample::{Duration, Provenance, Timestamp};

const CAT: CatalogRef = CatalogRef {
    name: "timed-nested-test",
    hash: CatalogHash([5; 32]),
};

const OUTER: InterfaceNo = InterfaceNo(1);
const SLOT0: InterfaceNo = InterfaceNo(2);
const SLOT1: InterfaceNo = InterfaceNo(3);
/// `signal a @[100ms..1s]` of the outer interface.
const A: Ordinal = Ordinal(1);
/// `signal w @[100ms..1s]` of a widget; the ordinal of `A` on purpose.
const W: Ordinal = Ordinal(1);
/// `event we @[50ms..500ms]` of a widget.
const WE: Ordinal = Ordinal(2);

const MS: u64 = 1_000;

const fn member(ordinal: Ordinal, kind: Kind, min: Option<i64>, max: Option<i64>) -> Member {
    Member {
        ordinal,
        kind,
        name: "m",
        timing: Some(Timing {
            mode: TimingMode::Range,
            min: match min {
                Some(min) => Some(Duration(min)),
                None => None,
            },
            max: match max {
                Some(max) => Some(Duration(max)),
                None => None,
            },
        }),
        payloads: &[],
        streams: &[],
    }
}

const WIDGET: &[Member] = &[
    member(W, Kind::Signal, Some(100_000), Some(1_000_000)),
    member(WE, Kind::Event, Some(50_000), Some(500_000)),
];

/// A widget whose signal cannot meet its timing.
const BROKEN_WIDGET: &[Member] = &[member(W, Kind::Signal, None, Some(500))];

/// A member list that has a signal with no timing.
const UNTIMED_WIDGET: &[Member] = &[Member {
    ordinal: W,
    kind: Kind::Signal,
    name: "m",
    timing: None,
    payloads: &[],
    streams: &[],
}];

const OUTER_MEMBERS: &[Member] = &[member(A, Kind::Signal, Some(100_000), Some(1_000_000))];

struct Outer;

impl Interface for Outer {
    const CATALOG: &'static CatalogRef = &CAT;
    const NUMBER: InterfaceNo = OUTER;
    const PROVISIONAL: bool = false;
    const NAME: &'static str = "Outer";
    const MEMBERS: &'static [Member] = OUTER_MEMBERS;
    const NESTED: &'static [NestedInstance] = &[
        NestedInstance::new(SLOT0, "Outer.slots.0", WIDGET),
        NestedInstance::new(SLOT1, "Outer.slots.1", WIDGET),
    ];
}

/// An outer interface whose second instance (`SLOT1`) has a signal that
/// cannot be timed.
struct BrokenOuter;

impl Interface for BrokenOuter {
    const CATALOG: &'static CatalogRef = &CAT;
    const NUMBER: InterfaceNo = OUTER;
    const PROVISIONAL: bool = false;
    const NAME: &'static str = "BrokenOuter";
    const MEMBERS: &'static [Member] = OUTER_MEMBERS;
    const NESTED: &'static [NestedInstance] = &[
        NestedInstance::new(SLOT0, "BrokenOuter.slots.0", WIDGET),
        NestedInstance::new(SLOT1, "BrokenOuter.slots.1", BROKEN_WIDGET),
    ];
}

/// An outer interface whose `NESTED` repeats `SLOT0` and lists `OUTER`.
struct Repeating;

impl Interface for Repeating {
    const CATALOG: &'static CatalogRef = &CAT;
    const NUMBER: InterfaceNo = OUTER;
    const PROVISIONAL: bool = false;
    const NAME: &'static str = "Repeating";
    const MEMBERS: &'static [Member] = OUTER_MEMBERS;
    const NESTED: &'static [NestedInstance] = &[
        NestedInstance::new(SLOT0, "Repeating.slots.0", WIDGET),
        NestedInstance::new(SLOT0, "Repeating.slots.0.again", UNTIMED_WIDGET),
        NestedInstance::new(OUTER, "Repeating.outer", WIDGET),
    ];
}

/// A widget whose event has no TTL, so the drain limit bounds the drain.
const NO_TTL_WIDGET: &[Member] = &[member(WE, Kind::Event, Some(50_000), None)];

/// A widget whose signal has a strict period below 1 ms.
const SHORT_WIDGET: &[Member] = &[Member {
    ordinal: W,
    kind: Kind::Signal,
    name: "m",
    timing: Some(Timing {
        mode: TimingMode::StrictPeriodic,
        min: Some(Duration(500)),
        max: Some(Duration(500)),
    }),
    payloads: &[],
    streams: &[],
}];

/// A widget whose signal meets its timing in part: the margin floor of 10 ms
/// is capped at half of `max`.
/// Its member has a name of its own, which the outer interface does not use.
const LOW_WIDGET: &[Member] = &[Member {
    name: "low",
    ..member(W, Kind::Signal, None, Some(8_000))
}];

/// An outer interface whose instances have an event with no TTL.
struct NoTtlOuter;

impl Interface for NoTtlOuter {
    const CATALOG: &'static CatalogRef = &CAT;
    const NUMBER: InterfaceNo = OUTER;
    const PROVISIONAL: bool = false;
    const NAME: &'static str = "NoTtlOuter";
    const MEMBERS: &'static [Member] = OUTER_MEMBERS;
    const NESTED: &'static [NestedInstance] = &[
        NestedInstance::new(SLOT0, "NoTtlOuter.slots.0", NO_TTL_WIDGET),
        NestedInstance::new(SLOT1, "NoTtlOuter.slots.1", NO_TTL_WIDGET),
    ];
}

/// An outer interface whose second instance has a strict period below 1 ms.
struct ShortOuter;

impl Interface for ShortOuter {
    const CATALOG: &'static CatalogRef = &CAT;
    const NUMBER: InterfaceNo = OUTER;
    const PROVISIONAL: bool = false;
    const NAME: &'static str = "ShortOuter";
    const MEMBERS: &'static [Member] = OUTER_MEMBERS;
    const NESTED: &'static [NestedInstance] = &[
        NestedInstance::new(SLOT0, "ShortOuter.slots.0", WIDGET),
        NestedInstance::new(SLOT1, "ShortOuter.slots.1", SHORT_WIDGET),
    ];
}

/// An outer interface whose only instance draws a build warning.
struct LowOuter;

impl Interface for LowOuter {
    const CATALOG: &'static CatalogRef = &CAT;
    const NUMBER: InterfaceNo = OUTER;
    const PROVISIONAL: bool = false;
    const NAME: &'static str = "LowOuter";
    const MEMBERS: &'static [Member] = OUTER_MEMBERS;
    const NESTED: &'static [NestedInstance] =
        &[NestedInstance::new(SLOT0, "LowOuter.slots.0", LOW_WIDGET)];
}

type Port = Timed<Outer, Loopback<FlatBuffers>>;

fn wrap(lb: &Loopback<FlatBuffers>) -> (Port, Timer<Loopback<FlatBuffers>>) {
    let (port, timer) = lb.attach().timed::<Outer>().expect("a valid timing");
    port.set_now(Micros(0));
    (port, timer)
}

/// The bytes of the latest publication of `(iface, ord)`, `None` before the
/// first.
fn read(lb: &Loopback<FlatBuffers>, iface: InterfaceNo, ord: Ordinal) -> Option<Vec<u8>> {
    let mut out = [0u8; 16];
    let sample = lb.reader().read(iface, ord, &mut out).expect("a read");
    match sample.provenance {
        Provenance::Init => None,
        _ => Some(out[..sample.len].to_vec()),
    }
}

#[derive(Default)]
struct Log {
    sent: Vec<(InterfaceNo, Ordinal)>,
    commits: usize,
    /// The `invalidate` and `touch` calls, by name, in order.
    marks: Vec<(&'static str, InterfaceNo, Ordinal)>,
    /// Every call of `raise_at`, whether the port accepted it or not.
    attempts: Vec<(InterfaceNo, Ordinal)>,
    /// The answers of the next calls of `raise_at`, in order.
    answers: std::collections::VecDeque<Result<(), RaiseError>>,
    /// The answer of every call of `raise_at` after `answers` is empty, when
    /// it is set. Otherwise the port accepts the occurrence.
    refuse_all: Option<RaiseError>,
}

/// A port that records the number and the ordinal of each send.
struct Probe {
    log: Arc<Mutex<Log>>,
    cap: usize,
}

impl Probe {
    fn new(cap: usize) -> (Probe, Arc<Mutex<Log>>) {
        let log = Arc::new(Mutex::new(Log::default()));
        (
            Probe {
                log: Arc::clone(&log),
                cap,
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
    fn set(&mut self, iface: InterfaceNo, ord: Ordinal, bytes: &[u8]) -> Result<(), WriteError> {
        self.log.lock().unwrap().sent.push((iface, ord));
        if bytes.len() > self.cap {
            return Err(WriteError::TooLarge { cap: self.cap });
        }
        Ok(())
    }
    fn invalidate(&mut self, iface: InterfaceNo, ord: Ordinal) -> Result<(), WriteError> {
        self.log
            .lock()
            .unwrap()
            .marks
            .push(("invalidate", iface, ord));
        Ok(())
    }
    fn touch(&mut self, iface: InterfaceNo, ord: Ordinal) -> Result<(), WriteError> {
        self.log.lock().unwrap().marks.push(("touch", iface, ord));
        Ok(())
    }
    fn commit(&mut self) {
        self.log.lock().unwrap().commits += 1;
    }
}

impl EventSink for Probe {
    fn raise(
        &mut self,
        iface: InterfaceNo,
        ord: Ordinal,
        _: &[u8],
        _: Option<ridl_rt::trace::TraceContext>,
    ) -> Result<(), RaiseError> {
        self.log.lock().unwrap().sent.push((iface, ord));
        Ok(())
    }
}

impl Clock for Probe {
    fn now(&self) -> Timestamp {
        Timestamp(0)
    }
}

impl EventRaiseAt for Probe {
    fn raise_at(
        &mut self,
        iface: InterfaceNo,
        ord: Ordinal,
        bytes: &[u8],
        trace: Option<ridl_rt::trace::TraceContext>,
        _: Timestamp,
    ) -> Result<(), RaiseError> {
        let answer = {
            let mut log = self.log.lock().unwrap();
            log.attempts.push((iface, ord));
            let fallback = log.refuse_all.map_or(Ok(()), Err);
            log.answers.pop_front().unwrap_or(fallback)
        };
        answer?;
        EventSink::raise(self, iface, ord, bytes, trace)
    }
}

/// A wrapper of interface `I` over a `Probe`, on the real clock.
fn probe_timed<I: Interface>(
    cap: usize,
    opts: TimingOptions,
) -> (Timed<I, Probe>, Timer<Probe>, Arc<Mutex<Log>>) {
    let (probe, log) = Probe::new(cap);
    let (port, timer) = probe.timed_with::<I>(opts).expect("a valid timing");
    (port, timer, log)
}

/// A wrapper of interface `I` over a `Probe`, on a clock that the test sets,
/// at 0.
fn probe_wrap_for<I: Interface>(cap: usize) -> (Timed<I, Probe>, Timer<Probe>, Arc<Mutex<Log>>) {
    let (port, timer, log) = probe_timed::<I>(cap, TimingOptions::default());
    port.set_now(Micros(0));
    (port, timer, log)
}

fn probe_wrap(cap: usize) -> (Timed<Outer, Probe>, Timer<Probe>, Arc<Mutex<Log>>) {
    probe_wrap_for::<Outer>(cap)
}

#[test]
fn nested_write_reaches_inner_port_with_instance_number() {
    let lb = Loopback::new(CAT);
    let (mut port, _timer) = wrap(&lb);
    assert_eq!(port.set(SLOT1, W, &[7]), Ok(()));
    port.commit();
    assert_eq!(read(&lb, SLOT1, W), Some(vec![7]));
    assert_eq!(read(&lb, OUTER, A), None, "the outer signal is untouched");
    assert_eq!(read(&lb, SLOT0, W), None, "the other instance is untouched");
}

#[test]
fn unknown_number_refused() {
    let lb = Loopback::new(CAT);
    let (mut port, _timer) = wrap(&lb);
    let unknown = Err(WriteError::Contract(Contract::UnknownInteraction));
    assert_eq!(port.set(InterfaceNo(4), W, &[1]), unknown);
    assert_eq!(port.invalidate(InterfaceNo(4), W), unknown);
    assert_eq!(port.touch(InterfaceNo(4), W), unknown);
    assert_eq!(
        port.raise(InterfaceNo(4), WE, &[1], None),
        Err(RaiseError::Contract(Contract::UnknownInteraction))
    );
    assert_eq!(
        port.set(SLOT0, WE, &[1]),
        unknown,
        "an event is not a signal"
    );
    assert_eq!(port.set(SLOT0, Ordinal(9), &[1]), unknown);
    assert_eq!(
        port.raise(SLOT0, W, &[1], None),
        Err(RaiseError::Contract(Contract::UnknownInteraction)),
        "a signal is not an event"
    );
    assert_eq!(
        port.set(OUTER, WE, &[1]),
        unknown,
        "a member of an instance is not a member of the outer number"
    );
}

#[test]
fn nested_window_is_independent_of_outer_ordinal() {
    let lb = Loopback::new(CAT);
    let (mut port, _timer) = wrap(&lb);
    port.set(OUTER, A, &[1]).unwrap();
    port.commit();
    assert_eq!(read(&lb, OUTER, A), Some(vec![1]));

    // The window of `A` is open until 100 ms; the same ordinal of an instance
    // has a window of its own.
    port.set_now(Micros(10 * MS));
    port.set(SLOT0, W, &[2]).unwrap();
    port.commit();
    assert_eq!(read(&lb, SLOT0, W), Some(vec![2]), "published at once");
}

#[test]
fn one_commit_sends_each_number_and_commits_once() {
    let (mut port, _timer, log) = probe_wrap(16);
    port.set(OUTER, A, &[1]).unwrap();
    port.set(SLOT0, W, &[2]).unwrap();
    port.set(SLOT1, W, &[3]).unwrap();
    port.commit();
    let log = log.lock().unwrap();
    assert_eq!(log.sent, vec![(OUTER, A), (SLOT0, W), (SLOT1, W)]);
    assert_eq!(log.commits, 1);
}

#[test]
fn nested_event_is_throttled_per_instance() {
    let (mut port, timer, log) = probe_wrap(16);
    assert_eq!(port.raise(SLOT0, WE, &[1], None), Ok(()));
    port.set_now(Micros(10 * MS));
    assert_eq!(port.raise(SLOT0, WE, &[2], None), Ok(()));
    assert_eq!(port.raise(SLOT1, WE, &[3], None), Ok(()));
    assert_eq!(
        log.lock().unwrap().sent,
        vec![(SLOT0, WE), (SLOT1, WE)],
        "the second raise of the first instance waits for its window"
    );
    timer.step(Micros(50 * MS));
    assert_eq!(
        log.lock().unwrap().sent,
        vec![(SLOT0, WE), (SLOT1, WE), (SLOT0, WE)]
    );
}

#[test]
fn nested_cap_is_per_number() {
    let (mut port, _timer, _log) = probe_wrap(1);
    port.set(SLOT0, W, &[1, 2]).unwrap();
    port.commit();
    assert_eq!(
        port.set(SLOT0, W, &[1, 2]),
        Err(WriteError::TooLarge { cap: 1 }),
        "the inner port's refusal is cached for the instance member"
    );
    assert_eq!(
        port.set(OUTER, A, &[1, 2]),
        Ok(()),
        "the cap of (SLOT0, W) does not apply to (OUTER, A)"
    );
    assert_eq!(port.set(SLOT1, W, &[1, 2]), Ok(()), "nor to another number");
}

#[test]
fn instance_timing_error_names_the_instance() {
    let lb = Loopback::new(CAT);
    let result = lb.attach().timed::<BrokenOuter>();
    assert!(matches!(
        result,
        Err(TimedError::InstanceRefreshUnmeetable {
            iface: SLOT1,
            ordinal: W
        })
    ));
    let message = match result {
        Err(err) => std::format!("{err}"),
        Ok(_) => unreachable!(),
    };
    assert_eq!(
        message,
        "interface 3 member 1: the refresh would fall due less than 1 ms after the last \
         publication"
    );
}

#[test]
fn repeated_number_keeps_first_entry() {
    let lb = Loopback::new(CAT);
    let (mut port, _timer) = lb.attach().timed::<Repeating>().expect("a valid timing");
    port.set_now(Micros(0));
    port.set(SLOT0, W, &[1]).unwrap();
    port.commit();
    port.set_now(Micros(10 * MS));
    port.set(SLOT0, W, &[2]).unwrap();
    port.commit();
    assert_eq!(
        read(&lb, SLOT0, W),
        Some(vec![1]),
        "the first entry times (SLOT0, W), so the second write is held"
    );
    assert_eq!(
        port.set(OUTER, WE, &[1]),
        Err(WriteError::Contract(Contract::UnknownInteraction)),
        "the outer number keeps its own member list"
    );
}

#[test]
fn cores_follow_subtree_order() {
    use crate::engine::Cores;
    use crate::options::TimingOptions;
    use crate::plan::build_plan;

    let opts = TimingOptions::default();
    let planned = [SLOT1, OUTER, SLOT0]
        .into_iter()
        .map(|number| (number, build_plan(WIDGET, &opts, &[]).unwrap().0))
        .collect();
    let cores = Cores::new(planned, &opts);
    assert_eq!(
        cores.numbers().collect::<Vec<_>>(),
        vec![SLOT1, OUTER, SLOT0]
    );
}

/// The cores of an outer interface and one instance, both planned from
/// `WIDGET`, so that the two numbers have the same ordinals.
fn twin_cores(opts: &TimingOptions) -> crate::engine::Cores {
    twin_cores_of(WIDGET, opts)
}

/// Like `twin_cores`, planned from `members`.
fn twin_cores_of(members: &[Member], opts: &TimingOptions) -> crate::engine::Cores {
    use crate::plan::build_plan;
    let planned = [OUTER, SLOT0]
        .into_iter()
        .map(|number| (number, build_plan(members, opts, &[]).unwrap().0))
        .collect();
    crate::engine::Cores::new(planned, opts)
}

#[test]
fn deadline_spans_the_instance_cores() {
    use crate::engine::Write;
    let mut cores = twin_cores(&TimingOptions::default());
    // The first write of the instance is sent at once and opens a window of
    // 100 ms; the second, inside the window, is held. The outer core is idle.
    cores.on_commit(vec![((SLOT0, W), Write::Set(vec![1]))], Micros(0));
    // The refresh of the sent value falls due at 900 ms.
    assert_eq!(cores.next_deadline(), Some(Micros(900 * MS)));
    cores.on_commit(vec![((SLOT0, W), Write::Set(vec![2]))], Micros(10 * MS));
    assert_eq!(cores.next_deadline(), Some(Micros(100 * MS)));
    assert!(cores.has_pending());
}

#[test]
fn lookups_use_the_core_of_the_number() {
    use crate::engine::Admit;
    let mut cores = twin_cores(&TimingOptions::default());
    let raise = |cores: &mut crate::engine::Cores, at: u64, tag: u8| {
        cores.on_raise(SLOT0, WE, &[tag], None, Timestamp(0), Micros(at * MS))
    };
    assert_eq!(raise(&mut cores, 0, 0), Ok(Admit::SendNow));
    for tag in 1..=9 {
        assert_eq!(raise(&mut cores, 1, tag), Ok(Admit::Queued));
    }
    assert_eq!(raise(&mut cores, 1, 10), Err(RaiseError::Busy));
    // The outer core has the same ordinals and an empty queue, so a lookup
    // that used it would answer differently.
    assert_eq!(
        cores.admit_after(SLOT0, WE, Micros(MS)),
        Some(Micros(50 * MS))
    );
    assert_eq!(cores.admit_after(OUTER, WE, Micros(MS)), None);
    assert!(cores.room_freed(SLOT0, WE));
    assert!(cores.inner_retry(SLOT0, WE).is_some());
    assert_eq!(
        cores.admit_after(InterfaceNo(9), WE, Micros(MS)),
        None,
        "an unknown number has no core"
    );
    assert!(!cores.room_freed(InterfaceNo(9), WE));
    assert_eq!(cores.inner_retry(InterfaceNo(9), WE), None);
}

/// A waker that counts its wake-ups.
struct Count(std::sync::atomic::AtomicUsize);

impl Count {
    fn waker() -> (Arc<Count>, std::task::Waker) {
        let count = Arc::new(Count(Default::default()));
        let waker = std::task::Waker::from(Arc::clone(&count));
        (count, waker)
    }

    fn woken(&self) -> usize {
        self.0.load(std::sync::atomic::Ordering::SeqCst)
    }
}

impl std::task::Wake for Count {
    fn wake(self: Arc<Self>) {
        self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }
}

fn wake_all(wakers: Vec<std::task::Waker>) {
    wakers.into_iter().for_each(std::task::Waker::wake);
}

#[test]
fn time_wakers_are_keyed_by_number() {
    use crate::shared::{lock, Shared};
    let opts = TimingOptions::default();
    let shared = Shared::new(twin_cores(&opts), (), OUTER, vec![]);
    let (outer, outer_waker) = Count::waker();
    let (slot, slot_waker) = Count::waker();
    let mut state = lock(&shared.state);
    state.wait_until((OUTER, WE), &outer_waker);
    state.wait_until((SLOT0, WE), &slot_waker);
    // The two share an ordinal and have their own retry times.
    state.admit_wake((SLOT0, WE), Micros(10 * MS));
    state.admit_wake((OUTER, WE), Micros(100 * MS));

    wake_all(state.due_wakers(Micros(10 * MS), false));
    assert_eq!((outer.woken(), slot.woken()), (0, 1), "only the due number");
    assert_eq!(state.next_wake(), Some(Micros(100 * MS)));
    wake_all(state.due_wakers(Micros(100 * MS), false));
    assert_eq!((outer.woken(), slot.woken()), (1, 1));
}

#[test]
fn room_wakers_ask_the_core_of_their_number() {
    use crate::engine::Admit;
    use crate::shared::{lock, Shared};
    let opts = TimingOptions::default().max_queue(1);
    let mut cores = twin_cores(&opts);
    // The queue of the outer event is full; the instance's queue is empty.
    let stamp = Timestamp(0);
    assert_eq!(
        cores.on_raise(OUTER, WE, &[0], None, stamp, Micros(0)),
        Ok(Admit::SendNow)
    );
    assert_eq!(
        cores.on_raise(OUTER, WE, &[1], None, stamp, Micros(MS)),
        Ok(Admit::Queued)
    );
    let shared = Shared::new(cores, (), OUTER, vec![]);
    let (outer, outer_waker) = Count::waker();
    let (slot, slot_waker) = Count::waker();
    let mut state = lock(&shared.state);
    state.wait_for_room((OUTER, WE), &outer_waker);
    state.wait_for_room((SLOT0, WE), &slot_waker);
    wake_all(state.due_wakers(Micros(MS), true));
    assert_eq!(
        (outer.woken(), slot.woken()),
        (0, 1),
        "only the number whose queue has room"
    );
}

/// Commits a 2-byte value of `(SLOT0, W)` that the inner port (cap 1)
/// refuses.
fn refused_instance_write() -> Timed<Outer, Probe> {
    let (mut port, _timer, _log) = probe_wrap(1);
    port.set(SLOT0, W, &[1, 2]).unwrap();
    port.commit();
    port
}

#[test]
fn nested_deferred_error_is_not_an_outer_error() {
    let port = refused_instance_write();
    assert_eq!(port.take_error(W), None);
    assert_eq!(
        port.take_error_of(SLOT0, W),
        Some(DeferredError::Write(WriteError::TooLarge { cap: 1 }))
    );
    assert_eq!(port.take_error_of(SLOT0, W), None);
}

#[test]
fn report_counts_instances_in_nested() {
    let port = refused_instance_write();
    let report = port.report();
    assert!(report.send_failed.is_empty());
    assert_eq!(
        report.nested,
        vec![(
            SLOT0,
            DrainReport {
                send_failed: vec![(W, 1)],
                ..Default::default()
            }
        )]
    );
}

#[test]
fn report_lists_instances_in_subtree_order() {
    let (mut port, _timer, _log) = probe_wrap(1);
    port.set(SLOT1, W, &[1, 2]).unwrap();
    port.set(SLOT0, W, &[1, 2]).unwrap();
    port.commit();
    let numbers: Vec<InterfaceNo> = port.report().nested.iter().map(|(n, _)| *n).collect();
    assert_eq!(numbers, vec![SLOT0, SLOT1]);
}

#[test]
fn timer_report_carries_nested() {
    let (mut port, timer, _log) = probe_wrap(1);
    port.set(SLOT0, W, &[1, 2]).unwrap();
    port.commit();
    drop(port);
    let report = timer.run_blocking();
    assert_eq!(
        report.nested,
        vec![(
            SLOT0,
            DrainReport {
                send_failed: vec![(W, 1)],
                ..Default::default()
            }
        )]
    );
}

/// The interaction of the signal `a` of `Outer`.
struct OuterA;

impl ridl_rt::contract::Interaction for OuterA {
    type Iface = Outer;
    const MEMBER: &'static Member = &Outer::MEMBERS[0];
    const ROW: usize = 0;
}

/// The widget interface of `OuterSlots`: the member list of the instances.
struct Widget;

impl Interface for Widget {
    const CATALOG: &'static CatalogRef = &CAT;
    const NUMBER: InterfaceNo = SLOT0;
    const PROVISIONAL: bool = false;
    const NAME: &'static str = "Widget";
    const MEMBERS: &'static [Member] = WIDGET;
}

/// The nested member `slots` of `Outer`, which has the instances `SLOT0` and
/// `SLOT1` of one member list.
struct OuterSlots;

impl NestedMember for OuterSlots {
    type Outer = Outer;
    type Iface = Widget;
    const INSTANCES: &'static [InterfaceNo] = &[SLOT0, SLOT1];
}

/// The marker of signal `w` of a widget.
struct WidgetW;

impl Interaction for WidgetW {
    type Iface = Widget;
    const MEMBER: &'static Member = &WIDGET[0];
    const ROW: usize = 0;
}

impl Signal for WidgetW {
    type Payload = ();
    fn init() {}
}

/// The marker of event `we` of a widget.
struct WidgetWe;

impl Interaction for WidgetWe {
    type Iface = Widget;
    const MEMBER: &'static Member = &WIDGET[1];
    const ROW: usize = 1;
}

fn seq(lb: &Loopback<FlatBuffers>, iface: InterfaceNo, ord: Ordinal) -> u64 {
    let mut out = [0u8; 16];
    lb.reader()
        .read(iface, ord, &mut out)
        .expect("a read")
        .envelope
        .seq
}

#[test]
fn outer_member_margin_does_not_reach_an_instance() {
    use crate::{Margin, MemberMargins};
    let lb = Loopback::new(CAT);
    // A margin of half of `max` for `A` would move the refresh of `(SLOT0, W)`,
    // which has the same ordinal, from 900 ms to 500 ms.
    let margins = MemberMargins::<Outer>::default()
        .member::<OuterA>(Margin::new(0.5, core::time::Duration::ZERO));
    let (mut port, timer) = lb
        .attach()
        .timed_with_margins::<Outer>(TimingOptions::default(), margins)
        .expect("a valid timing");
    port.set_now(Micros(0));
    port.set(SLOT0, W, &[1]).unwrap();
    port.commit();
    let sent = seq(&lb, SLOT0, W);
    timer.step(Micros(600 * MS));
    assert_eq!(seq(&lb, SLOT0, W), sent, "no refresh before 900 ms");
    timer.step(Micros(900 * MS));
    assert_ne!(seq(&lb, SLOT0, W), sent, "refreshed at 900 ms");
}

#[test]
fn an_instance_member_margin_moves_the_refresh_of_that_instance_only() {
    use crate::{Margin, MemberMargins};
    let lb = Loopback::new(CAT);
    // `w @[100ms..1s]`: the default refresh is at 900 ms. A ratio of 0.5 moves
    // it to 500 ms.
    let slot0 = Instance::<OuterSlots>::new(0).unwrap();
    let margins = MemberMargins::<Outer>::default()
        .member_in::<WidgetW, _>(slot0, Margin::new(0.5, core::time::Duration::ZERO));
    let (mut port, timer) = lb
        .attach()
        .timed_with_margins::<Outer>(TimingOptions::default(), margins)
        .expect("a valid timing");
    port.set_now(Micros(0));
    port.set(OUTER, A, &[1]).unwrap();
    port.set(SLOT0, W, &[1]).unwrap();
    port.set(SLOT1, W, &[1]).unwrap();
    port.commit();
    let sent = (seq(&lb, OUTER, A), seq(&lb, SLOT0, W), seq(&lb, SLOT1, W));
    timer.step(Micros(600 * MS));
    assert_ne!(
        seq(&lb, SLOT0, W),
        sent.1,
        "the instance refreshed at 500 ms"
    );
    assert_eq!(seq(&lb, SLOT1, W), sent.2, "another instance keeps 900 ms");
    assert_eq!(seq(&lb, OUTER, A), sent.0, "the outer member keeps 900 ms");
    timer.step(Micros(900 * MS));
    assert_ne!(seq(&lb, SLOT1, W), sent.2, "refreshed at 900 ms");
    assert_ne!(seq(&lb, OUTER, A), sent.0, "refreshed at 900 ms");
}

#[test]
fn a_margin_for_the_second_instance_moves_the_refresh_of_that_instance_only() {
    use crate::{Margin, MemberMargins};
    let lb = Loopback::new(CAT);
    // The entry names the instance at index 1, so it is keyed by `SLOT1`: a
    // key taken from the first instance would move `SLOT0` instead.
    let slot1 = Instance::<OuterSlots>::new(1).unwrap();
    let margins = MemberMargins::<Outer>::default()
        .member_in::<WidgetW, _>(slot1, Margin::new(0.5, core::time::Duration::ZERO));
    let (mut port, timer) = lb
        .attach()
        .timed_with_margins::<Outer>(TimingOptions::default(), margins)
        .expect("a valid timing");
    port.set_now(Micros(0));
    port.set(OUTER, A, &[1]).unwrap();
    port.set(SLOT0, W, &[1]).unwrap();
    port.set(SLOT1, W, &[1]).unwrap();
    port.commit();
    let sent = (seq(&lb, OUTER, A), seq(&lb, SLOT0, W), seq(&lb, SLOT1, W));
    timer.step(Micros(600 * MS));
    assert_ne!(
        seq(&lb, SLOT1, W),
        sent.2,
        "the second instance refreshed at 500 ms"
    );
    assert_eq!(
        seq(&lb, SLOT0, W),
        sent.1,
        "the first instance keeps 900 ms"
    );
    assert_eq!(seq(&lb, OUTER, A), sent.0, "the outer member keeps 900 ms");
    timer.step(Micros(900 * MS));
    assert_ne!(seq(&lb, SLOT0, W), sent.1, "refreshed at 900 ms");
    assert_ne!(seq(&lb, OUTER, A), sent.0, "refreshed at 900 ms");
}

#[test]
fn an_entry_for_a_second_instance_keeps_the_entry_of_the_first() {
    use crate::{Margin, MemberMargins};
    let lb = Loopback::new(CAT);
    // A larger ratio moves the refresh earlier: the first instance refreshes
    // before 550 ms, the second one between 550 ms and 900 ms, and a member with
    // no entry refreshes at 900 ms.
    let slot0 = Instance::<OuterSlots>::new(0).unwrap();
    let slot1 = Instance::<OuterSlots>::new(1).unwrap();
    let margins = MemberMargins::<Outer>::default()
        .member_in::<WidgetW, _>(slot0, Margin::new(0.5, core::time::Duration::ZERO))
        .member_in::<WidgetW, _>(slot1, Margin::new(0.2, core::time::Duration::ZERO));
    let (mut port, timer) = lb
        .attach()
        .timed_with_margins::<Outer>(TimingOptions::default(), margins)
        .expect("a valid timing");
    port.set_now(Micros(0));
    port.set(SLOT0, W, &[1]).unwrap();
    port.set(SLOT1, W, &[1]).unwrap();
    port.commit();
    let sent = (seq(&lb, SLOT0, W), seq(&lb, SLOT1, W));
    timer.step(Micros(550 * MS));
    assert_ne!(
        seq(&lb, SLOT0, W),
        sent.0,
        "the first instance keeps its own entry"
    );
    assert_eq!(
        seq(&lb, SLOT1, W),
        sent.1,
        "the second instance has not refreshed yet"
    );
    timer.step(Micros(900 * MS));
    assert_ne!(
        seq(&lb, SLOT1, W),
        sent.1,
        "the second instance refreshed by 900 ms"
    );
}

#[test]
fn a_second_entry_for_one_instance_member_replaces_the_first() {
    use crate::{Margin, MemberMargins};
    let lb = Loopback::new(CAT);
    let slot0 = Instance::<OuterSlots>::new(0).unwrap();
    let margins = MemberMargins::<Outer>::default()
        .member_in::<WidgetW, _>(slot0, Margin::new(0.5, core::time::Duration::ZERO))
        .member_in::<WidgetW, _>(slot0, Margin::new(0.1, core::time::Duration::ZERO));
    let (mut port, timer) = lb
        .attach()
        .timed_with_margins::<Outer>(TimingOptions::default(), margins)
        .expect("a valid timing");
    port.set_now(Micros(0));
    port.set(SLOT0, W, &[1]).unwrap();
    port.commit();
    let sent = seq(&lb, SLOT0, W);
    timer.step(Micros(600 * MS));
    assert_eq!(seq(&lb, SLOT0, W), sent, "the first entry is gone");
    timer.step(Micros(900 * MS));
    assert_ne!(seq(&lb, SLOT0, W), sent, "refreshed at 900 ms");
}

/// An entry of an outer member and an entry of an instance member that have
/// the same ordinal are two entries: each applies to its own member, whichever
/// the application sets first.
#[test]
fn an_outer_and_an_instance_entry_of_one_ordinal_are_kept_side_by_side() {
    use crate::{Margin, MemberMargins};
    let slot0 = Instance::<OuterSlots>::new(0).unwrap();
    let outer = Margin::new(0.5, core::time::Duration::ZERO);
    let instance = Margin::new(0.05, core::time::Duration::ZERO);
    let outer_first = MemberMargins::<Outer>::default()
        .member::<OuterA>(outer)
        .member_in::<WidgetW, _>(slot0, instance);
    let instance_first = MemberMargins::<Outer>::default()
        .member_in::<WidgetW, _>(slot0, instance)
        .member::<OuterA>(outer);
    for (i, margins) in [outer_first, instance_first].into_iter().enumerate() {
        let lb = Loopback::new(CAT);
        let (mut port, timer) = lb
            .attach()
            .timed_with_margins::<Outer>(TimingOptions::default(), margins)
            .expect("a valid timing");
        port.set_now(Micros(0));
        port.set(OUTER, A, &[1]).unwrap();
        port.set(SLOT0, W, &[1]).unwrap();
        port.commit();
        let sent = (seq(&lb, OUTER, A), seq(&lb, SLOT0, W));
        // `a` refreshes at 500 ms. `(SLOT0, W)` is due at 950 ms and may be
        // sent 50 ms early, so from 900 ms. Without its entry, the default
        // margin of 100 ms makes it due at 900 ms and sendable from 800 ms.
        timer.step(Micros(600 * MS));
        assert_ne!(seq(&lb, OUTER, A), sent.0, "the outer member: 500 ms");
        assert_eq!(
            seq(&lb, SLOT0, W),
            sent.1,
            "the instance member: not yet, order {i}"
        );
        // An entry that was dropped would have sent it by now.
        timer.step(Micros(850 * MS));
        assert_eq!(
            seq(&lb, SLOT0, W),
            sent.1,
            "the instance member: not at 850 ms, order {i}"
        );
        timer.step(Micros(960 * MS));
        assert_ne!(
            seq(&lb, SLOT0, W),
            sent.1,
            "the instance member: 960 ms, order {i}"
        );
    }
}

/// The floor of an entry for an event of one instance sets the delay of the
/// retry after `Busy` for that instance only: 3 ms instead of 10 ms.
#[test]
fn an_instance_member_floor_sets_the_retry_delay_of_its_event() {
    use crate::{Margin, MemberMargins};
    let slot0 = Instance::<OuterSlots>::new(0).unwrap();
    let margins = MemberMargins::<Outer>::default().member_in::<WidgetWe, _>(
        slot0,
        Margin::new(0.0, core::time::Duration::from_millis(3)),
    );
    let (probe, log) = Probe::new(16);
    let (mut port, timer) = probe
        .timed_with_margins::<Outer>(TimingOptions::default(), margins)
        .expect("a valid timing");
    port.set_now(Micros(0));
    log.lock()
        .unwrap()
        .answers
        .extend([Ok(()), Err(RaiseError::Busy)]);
    assert_eq!(port.raise(SLOT0, WE, &[1], None), Ok(()));
    port.set_now(Micros(10 * MS));
    assert_eq!(port.raise(SLOT0, WE, &[2], None), Ok(()));
    timer.step(Micros(50 * MS)); // refused with `Busy`
    assert_eq!(log.lock().unwrap().attempts.len(), 2);
    timer.step(Micros(52 * MS)); // before the retry delay of 3 ms ends
    assert_eq!(log.lock().unwrap().attempts.len(), 2);
    timer.step(Micros(53 * MS));
    assert_eq!(log.lock().unwrap().attempts.len(), 3, "retried after 3 ms");
}

// The consumer of an interface that has nested instances.

#[test]
fn consumer_yields_instance_sample() {
    let lb: Loopback<FlatBuffers> = Loopback::new(CAT);
    let mut producer = lb.attach();
    let mut consumer = lb.attach().consume::<Outer>().unwrap();
    producer.set(SLOT1, W, &[4]).unwrap();
    producer.commit();
    assert!(matches!(
        consumer.try_next(),
        Some(Update::InstanceSample { iface: SLOT1, ord: W, ref bytes, .. }) if bytes == &[4]
    ));
    assert_eq!(consumer.try_next(), None, "the outer signal has no sample");
}

#[test]
fn consumer_reports_instance_stale_then_fresh() {
    let mut lb: Loopback<FlatBuffers> = Loopback::new(CAT);
    lb.set_tolerance(Tolerance::EXACT);
    let mut producer = lb.attach();
    let mut consumer = lb.attach().consume::<Outer>().unwrap();
    producer.set(SLOT1, W, &[4]).unwrap();
    producer.commit();
    assert!(matches!(
        consumer.try_next(),
        Some(Update::InstanceSample { .. })
    ));
    lb.advance(Duration(1_000_001));
    assert_eq!(
        consumer.try_next(),
        Some(Update::InstanceStale {
            iface: SLOT1,
            ord: W
        })
    );
    assert_eq!(consumer.try_next(), None, "reported once");
    producer.set(SLOT1, W, &[5]).unwrap();
    producer.commit();
    assert_eq!(
        consumer.try_next(),
        Some(Update::InstanceFresh {
            iface: SLOT1,
            ord: W
        })
    );
    assert!(matches!(
        consumer.try_next(),
        Some(Update::InstanceSample {
            iface: SLOT1,
            ord: W,
            ..
        })
    ));
}

#[test]
fn consumer_receives_instance_occurrence() {
    let lb: Loopback<FlatBuffers> = Loopback::new(CAT);
    let mut producer = lb.attach();
    let mut consumer = lb.attach().consume::<Outer>().unwrap();
    producer.raise(SLOT0, WE, &[7], None).unwrap();
    match consumer.try_next() {
        Some(Update::Occurrence { occurrence, bytes }) => {
            assert_eq!(occurrence.iface, SLOT0);
            assert_eq!(occurrence.ord, WE);
            assert_eq!(bytes, vec![7]);
        }
        other => panic!("expected an occurrence, got {other:?}"),
    }
}

#[test]
fn consumer_outer_items_unchanged() {
    let mut lb: Loopback<FlatBuffers> = Loopback::new(CAT);
    lb.set_tolerance(Tolerance::EXACT);
    let mut producer = lb.attach();
    let mut consumer = lb.attach().consume::<Outer>().unwrap();
    producer.set(OUTER, A, &[1]).unwrap();
    producer.commit();
    assert!(matches!(
        consumer.try_next(),
        Some(Update::Sample { ord: A, .. })
    ));
    lb.advance(Duration(1_000_001));
    assert_eq!(consumer.try_next(), Some(Update::Stale { ord: A }));
}

#[test]
fn consumer_staleness_is_per_number_and_ordinal() {
    let mut lb: Loopback<FlatBuffers> = Loopback::new(CAT);
    lb.set_tolerance(Tolerance::EXACT);
    let mut producer = lb.attach();
    let mut consumer = lb.attach().consume::<Outer>().unwrap();
    producer.set(SLOT0, W, &[1]).unwrap();
    producer.commit();
    lb.advance(Duration(600_000));
    producer.set(SLOT1, W, &[2]).unwrap();
    producer.set(OUTER, A, &[3]).unwrap();
    producer.commit();
    let mut seen = Vec::new();
    while let Some(update) = consumer.try_next() {
        seen.push(update);
    }
    assert_eq!(seen.len(), 3, "three samples: {seen:?}");
    assert!(seen
        .iter()
        .all(|u| !matches!(u, Update::Stale { .. } | Update::InstanceStale { .. })));
    // Only the first write passes its bound; the two later ones do not.
    lb.advance(Duration(400_001));
    assert_eq!(
        consumer.try_next(),
        Some(Update::InstanceStale {
            iface: SLOT0,
            ord: W
        })
    );
    assert_eq!(consumer.try_next(), None);
    // A new sample of the outer signal does not clear the stale flag of the
    // instance signal that has the same ordinal.
    producer.set(OUTER, A, &[4]).unwrap();
    producer.commit();
    assert!(matches!(
        consumer.try_next(),
        Some(Update::Sample { ord: A, .. })
    ));
    assert_eq!(consumer.try_next(), None, "no fresh for the instance");
    producer.set(SLOT0, W, &[5]).unwrap();
    producer.commit();
    assert_eq!(
        consumer.try_next(),
        Some(Update::InstanceFresh {
            iface: SLOT0,
            ord: W
        })
    );
}

/// What a recording port saw of the registrations of a consumer.
#[derive(Default)]
struct Registrations {
    subscribed: Vec<(InterfaceNo, Vec<Ordinal>)>,
    event_wakes: Vec<InterfaceNo>,
    publish_wakes: Vec<InterfaceNo>,
    cancelled: Vec<InterfaceNo>,
    unsubscribed: Vec<InterfaceNo>,
    /// The number whose `subscribe` the port refuses.
    refuse: Option<InterfaceNo>,
}

/// A loopback attachment that records the registrations.
struct Rec {
    inner: Loopback<FlatBuffers>,
    log: Arc<Mutex<Registrations>>,
}

impl Attached for Rec {
    fn catalog(&self) -> &CatalogRef {
        self.inner.catalog()
    }
}

impl Clock for Rec {
    fn now(&self) -> Timestamp {
        self.inner.now()
    }
}

impl SignalReader for Rec {
    fn check_with(&self, iface: InterfaceNo, ord: Ordinal, check: ridl_rt::port::Check) {
        self.inner.check_with(iface, ord, check);
    }

    fn read(
        &self,
        iface: InterfaceNo,
        ord: Ordinal,
        out: &mut [u8],
    ) -> Result<RawSample, ReadError> {
        self.inner.read(iface, ord, out)
    }
}

impl EventSource for Rec {
    fn subscribe(&mut self, iface: InterfaceNo, ords: &[Ordinal]) -> Result<(), SubscribeError> {
        let mut log = self.log.lock().unwrap();
        if log.refuse == Some(iface) {
            return Err(SubscribeError::Detached);
        }
        log.subscribed.push((iface, ords.to_vec()));
        drop(log);
        self.inner.subscribe(iface, ords)
    }

    fn unsubscribe(&mut self, iface: InterfaceNo, ords: &[Ordinal]) {
        self.log.lock().unwrap().unsubscribed.push(iface);
        self.inner.unsubscribe(iface, ords);
    }

    fn next(&mut self, out: &mut [u8]) -> Result<Option<RawOccurrence>, ReadError> {
        self.inner.next(out)
    }
}

impl Wakeable for Rec {
    fn wake_on(&self, what: Interest, waker: &std::task::Waker) {
        if let Interest::Event(iface) = what {
            self.log.lock().unwrap().event_wakes.push(iface);
        }
        self.inner.wake_on(what, waker);
    }
}

impl SignalWake for Rec {
    fn wake_on_publish(&self, iface: InterfaceNo, waker: &std::task::Waker) {
        self.log.lock().unwrap().publish_wakes.push(iface);
        self.inner.wake_on_publish(iface, waker);
    }

    fn cancel_publish_wake(&self, iface: InterfaceNo, waker: &std::task::Waker) {
        self.log.lock().unwrap().cancelled.push(iface);
        self.inner.cancel_publish_wake(iface, waker);
    }
}

fn rec_consumer(
    lb: &Loopback<FlatBuffers>,
) -> (crate::TimedConsumer<Outer, Rec>, Arc<Mutex<Registrations>>) {
    let log = Arc::new(Mutex::new(Registrations::default()));
    let port = Rec {
        inner: lb.attach(),
        log: Arc::clone(&log),
    };
    (port.consume::<Outer>().unwrap(), log)
}

#[test]
fn consumer_subscribes_the_events_of_every_number() {
    let lb: Loopback<FlatBuffers> = Loopback::new(CAT);
    let (consumer, log) = rec_consumer(&lb);
    let subscribed = log.lock().unwrap().subscribed.clone();
    drop(consumer);
    assert_eq!(
        subscribed,
        vec![(SLOT0, vec![WE]), (SLOT1, vec![WE])],
        "the outer interface has no event"
    );
}

#[test]
fn consumer_registers_wakers_for_every_number() {
    let lb: Loopback<FlatBuffers> = Loopback::new(CAT);
    let mut producer = lb.attach();
    let (mut consumer, log) = rec_consumer(&lb);
    producer.set(OUTER, A, &[1]).unwrap();
    producer.commit();
    // The value is ready, so the call returns after it registers.
    assert!(matches!(
        consumer.next_blocking(),
        Update::Sample { ord: A, .. }
    ));
    let (event_wakes, publish_wakes) = {
        let log = log.lock().unwrap();
        (log.event_wakes.clone(), log.publish_wakes.clone())
    };
    drop(consumer);
    assert_eq!(event_wakes, vec![OUTER, SLOT0, SLOT1]);
    assert_eq!(publish_wakes, vec![OUTER, SLOT0, SLOT1]);
}

#[test]
fn consumer_drop_cancels_every_publish_waker() {
    let lb: Loopback<FlatBuffers> = Loopback::new(CAT);
    let (mut consumer, log) = rec_consumer(&lb);
    assert_eq!(consumer.try_next(), None);
    drop(consumer);
    let mut cancelled = log.lock().unwrap().cancelled.clone();
    cancelled.sort_by_key(|n| n.0);
    assert_eq!(cancelled, vec![OUTER, SLOT0, SLOT1]);
}

#[test]
fn consume_keeps_the_subscriptions_made_before_a_refusal() {
    let lb: Loopback<FlatBuffers> = Loopback::new(CAT);
    let log = Arc::new(Mutex::new(Registrations {
        refuse: Some(SLOT1),
        ..Registrations::default()
    }));
    let mut port = Rec {
        inner: lb.attach(),
        log: Arc::clone(&log),
    };
    // The only number with an event that precedes `SLOT1` is `SLOT0`.
    let result = (&mut port).consume::<Outer>();
    assert!(matches!(result, Err(SubscribeError::Detached)));
    let log = log.lock().unwrap();
    assert_eq!(log.subscribed, vec![(SLOT0, vec![WE])]);
    assert!(log.unsubscribed.is_empty(), "consume does not unsubscribe");
}

/// A hand-written provider face of `Outer`, as a generated `Publisher` of an
/// interface with nested members is: it holds the port it was bound over.
struct OuterPub<P>(P, PhantomData<fn() -> Outer>);

impl<P> Bind for OuterPub<P> {
    type Port = P;
    fn new(port: P) -> Self {
        OuterPub(port, PhantomData)
    }
}

impl<P> Face for OuterPub<P> {
    type Interface = Outer;
}

impl<P> ProviderFace for OuterPub<P> {}

struct Comp;

impl Component for Comp {
    const CATALOGS: &'static [CatalogUse] = &[];
}
impl Provides<Outer> for Comp {}

#[derive(Debug)]
struct NoConsumer;

impl core::fmt::Display for NoConsumer {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("no consumer port")
    }
}

impl std::error::Error for NoConsumer {}

/// A source whose producer port is a `Probe` that shares one log.
struct ProbeSource(Arc<Mutex<Log>>);

impl PortSource for ProbeSource {
    type Port = Probe;
    type Error = NoConsumer;

    fn producer<I: Interface>(&self) -> Result<Probe, NoConsumer> {
        Ok(Probe {
            log: Arc::clone(&self.0),
            cap: 1024,
        })
    }

    fn consumer(&self, _: &CatalogRef) -> Result<Probe, NoConsumer> {
        Err(NoConsumer)
    }
}

#[test]
fn timed_publisher_admits_instance_writes() {
    let (_, log) = Probe::new(1024);
    let source = ProbeSource(Arc::clone(&log));
    let Ok((mut face, port, _timer)) =
        Comp::timed_publisher::<OuterPub<Timed<Outer, Probe>>, _>(&source)
    else {
        panic!("a bind of an outer face fails");
    };
    port.set_now(Micros(0));
    assert_eq!(face.0.set(SLOT0, W, &[1]), Ok(()));
    face.0.commit();
    assert_eq!(log.lock().unwrap().sent, vec![(SLOT0, W)]);
}

/// The commit of a view is the shared commit of ADR-0038 decision 5: `Timed`
/// keeps the default `SignalWriter::commit_interface`, which calls `commit`,
/// so the writes staged under every number reach the inner port, followed by
/// one inner `commit`.
#[test]
fn commit_interface_commits_every_staged_number() {
    let (mut port, _timer, log) = probe_wrap(1024);
    assert_eq!(port.set(OUTER, A, &[1]), Ok(()));
    assert_eq!(port.set(SLOT0, W, &[2]), Ok(()));
    port.commit_interface(SLOT0);
    let log = log.lock().unwrap();
    assert_eq!(log.sent, vec![(OUTER, A), (SLOT0, W)]);
    assert_eq!(log.commits, 1);
}

// The tolerance of a signal of a nested instance.

/// The marker of signal `a` of `Outer`. A signal of an instance has no marker
/// that `ConsumeOptions::signal` accepts.
struct MarkA;

impl Interaction for MarkA {
    type Iface = Outer;
    const MEMBER: &'static Member = &OUTER_MEMBERS[0];
    const ROW: usize = 0;
}

impl Signal for MarkA {
    type Payload = ();
    fn init() {}
}

/// A tolerance with an allowance of `micros` and no ratio.
fn allowance(micros: i64) -> Tolerance {
    Tolerance::EXACT.allowance_floor(Duration(micros)).unwrap()
}

/// A loopback with one sample of each signal of `Outer`, all stamped 0, whose
/// default tolerance is exact.
fn outer_loopback() -> Loopback<FlatBuffers> {
    let lb: Loopback<FlatBuffers> = Loopback::new(CAT);
    lb.set_tolerance(Tolerance::EXACT);
    let mut producer = lb.attach();
    producer.set(OUTER, A, &[1]).unwrap();
    producer.set(SLOT0, W, &[2]).unwrap();
    producer.set(SLOT1, W, &[3]).unwrap();
    producer.commit();
    lb
}

fn drain<F: FnMut() -> Option<Update>>(next: &mut F) -> Vec<Update> {
    core::iter::from_fn(next).collect()
}

const STALE_OUTER: Update = Update::Stale { ord: A };
const STALE_SLOT0: Update = Update::InstanceStale {
    iface: SLOT0,
    ord: W,
};
const STALE_SLOT1: Update = Update::InstanceStale {
    iface: SLOT1,
    ord: W,
};

#[test]
fn a_signal_entry_applies_to_the_outer_signal_only() {
    let mut lb = outer_loopback();
    let options = ConsumeOptions::<Outer>::default().signal::<MarkA>(allowance(500_000));
    let mut consumer = lb.attach().consume_with::<Outer>(options).unwrap();
    assert_eq!(drain(&mut || consumer.try_next()).len(), 3);
    lb.advance(Duration(1_000_001));
    assert_eq!(
        drain(&mut || consumer.try_next()),
        [STALE_SLOT0, STALE_SLOT1],
        "the instance signals have the ordinal of `a` and take no entry"
    );
    lb.advance(Duration(500_000));
    assert_eq!(drain(&mut || consumer.try_next()), [STALE_OUTER]);
}

#[test]
fn the_interface_tolerance_applies_to_every_signal_of_the_subtree() {
    let mut lb = outer_loopback();
    let options = ConsumeOptions::<Outer>::default().tolerance(allowance(500_000));
    let mut consumer = lb.attach().consume_with::<Outer>(options).unwrap();
    assert_eq!(drain(&mut || consumer.try_next()).len(), 3);
    lb.advance(Duration(1_500_000));
    assert!(drain(&mut || consumer.try_next()).is_empty());
    lb.advance(Duration(1));
    assert_eq!(
        drain(&mut || consumer.try_next()),
        [STALE_OUTER, STALE_SLOT0, STALE_SLOT1]
    );
}

#[test]
fn the_port_tolerance_is_read_for_the_number_of_each_signal() {
    let mut lb = outer_loopback();
    lb.set_signal_tolerance_at(OUTER, A, allowance(100_000));
    lb.set_signal_tolerance_at(SLOT0, W, allowance(300_000));
    lb.set_signal_tolerance_at(SLOT1, W, allowance(600_000));
    let mut consumer = lb.attach().consume::<Outer>().unwrap();
    assert_eq!(drain(&mut || consumer.try_next()).len(), 3);
    lb.advance(Duration(1_100_001));
    assert_eq!(drain(&mut || consumer.try_next()), [STALE_OUTER]);
    lb.advance(Duration(200_000));
    assert_eq!(drain(&mut || consumer.try_next()), [STALE_SLOT0]);
    lb.advance(Duration(300_000));
    assert_eq!(drain(&mut || consumer.try_next()), [STALE_SLOT1]);
}

#[test]
fn a_later_interface_tolerance_replaces_the_earlier_one() {
    let mut lb = outer_loopback();
    let options = ConsumeOptions::<Outer>::default()
        .tolerance(allowance(100_000))
        .tolerance(allowance(500_000));
    let mut consumer = lb.attach().consume_with::<Outer>(options).unwrap();
    assert_eq!(drain(&mut || consumer.try_next()).len(), 3);
    lb.advance(Duration(1_100_001));
    assert!(drain(&mut || consumer.try_next()).is_empty());
    lb.advance(Duration(400_000));
    assert_eq!(
        drain(&mut || consumer.try_next()),
        [STALE_OUTER, STALE_SLOT0, STALE_SLOT1]
    );
}

/// An interface with two signals, `a` (ordinal 1) and `b` (ordinal 2).
struct Pair;

const PAIR_MEMBERS: &[Member] = &[
    member(Ordinal(1), Kind::Signal, Some(100_000), Some(1_000_000)),
    member(Ordinal(2), Kind::Signal, Some(100_000), Some(1_000_000)),
];

impl Interface for Pair {
    const CATALOG: &'static CatalogRef = &CAT;
    const NUMBER: InterfaceNo = OUTER;
    const PROVISIONAL: bool = false;
    const NAME: &'static str = "Pair";
    const MEMBERS: &'static [Member] = PAIR_MEMBERS;
}

#[test]
fn the_port_tolerance_is_read_for_the_ordinal_of_each_signal() {
    let mut lb: Loopback<FlatBuffers> = Loopback::new(CAT);
    lb.set_tolerance(Tolerance::EXACT);
    let mut producer = lb.attach();
    producer.set(OUTER, Ordinal(1), &[1]).unwrap();
    producer.set(OUTER, Ordinal(2), &[2]).unwrap();
    producer.commit();
    lb.set_signal_tolerance_at(OUTER, Ordinal(1), allowance(100_000));
    lb.set_signal_tolerance_at(OUTER, Ordinal(2), allowance(300_000));
    let mut consumer = lb.attach().consume::<Pair>().unwrap();
    assert_eq!(drain(&mut || consumer.try_next()).len(), 2);
    lb.advance(Duration(1_100_001));
    assert_eq!(
        drain(&mut || consumer.try_next()),
        [Update::Stale { ord: Ordinal(1) }]
    );
    lb.advance(Duration(200_000));
    assert_eq!(
        drain(&mut || consumer.try_next()),
        [Update::Stale { ord: Ordinal(2) }]
    );
}

// The tests that follow pin the wiring of the cores: each routes a call to the
// core of the right number, or keeps a key whole, and fails if it does not.

/// The deadline of the cores is the earliest one, whichever core holds it.
#[test]
fn the_deadline_is_the_earliest_of_the_cores_in_either_order() {
    use crate::engine::Write;
    for (holder, other) in [(OUTER, SLOT0), (SLOT0, OUTER)] {
        let mut cores = twin_cores(&TimingOptions::default());
        // `other` sends one value at 0 ms: its refresh falls due at 900 ms.
        cores.on_commit(vec![((other, W), Write::Set(vec![1]))], Micros(0));
        // `holder` sends one value at 0 ms and holds a second one: its
        // deadline is the end of the window, 100 ms.
        cores.on_commit(vec![((holder, W), Write::Set(vec![1]))], Micros(0));
        cores.on_commit(vec![((holder, W), Write::Set(vec![2]))], Micros(10 * MS));
        assert_eq!(
            cores.next_deadline(),
            Some(Micros(100 * MS)),
            "the deadline of {holder:?}, the earlier one"
        );
    }
}

/// An outer number that `NESTED` lists is not an instance: the subtree has
/// one entry for it, and one outer write reaches the inner port once.
#[test]
fn an_outer_number_listed_in_nested_is_timed_once() {
    let numbers: Vec<InterfaceNo> = crate::plan::subtree::<Repeating>()
        .iter()
        .map(|(number, ..)| *number)
        .collect();
    assert_eq!(numbers, vec![OUTER, SLOT0]);
    let (mut port, _timer, log) = probe_wrap_for::<Repeating>(16);
    port.set(OUTER, A, &[1]).unwrap();
    port.commit();
    assert_eq!(log.lock().unwrap().sent, vec![(OUTER, A)]);
}

/// The lookup that `admit` uses gives the answer of `subtree` for each
/// number, on a table that repeats a number and lists the outer number.
#[test]
fn members_of_agrees_with_subtree() {
    use crate::plan::{members_of, subtree};
    let entries = subtree::<Repeating>();
    for number in (0..=5).map(InterfaceNo) {
        let expected = entries
            .iter()
            .find(|(n, ..)| *n == number)
            .map(|(.., members)| *members);
        let found = members_of::<Repeating>(number);
        assert_eq!(
            found.map(|members| members.as_ptr()),
            expected.map(|members| members.as_ptr()),
            "{number:?}"
        );
    }
    // The first entry of `SLOT0` has two members; the repeated one has one. The
    // outer number has the one member of the outer interface, not the two of
    // the entry that lists it.
    assert_eq!(members_of::<Repeating>(SLOT0).unwrap().len(), WIDGET.len());
    assert_eq!(members_of::<Repeating>(OUTER).unwrap().len(), 1);
}

/// An admitted `touch` and `invalidate` of an instance reach the inner port
/// under the number of the instance.
#[test]
fn an_instance_touch_and_invalidate_keep_their_number() {
    let (mut port, _timer, log) = probe_wrap(16);
    port.set(SLOT0, W, &[1]).unwrap();
    port.commit();
    port.set_now(Micros(150 * MS));
    port.touch(SLOT0, W).unwrap();
    port.commit();
    port.set_now(Micros(300 * MS));
    port.invalidate(SLOT0, W).unwrap();
    port.commit();
    assert_eq!(
        log.lock().unwrap().marks,
        vec![("touch", SLOT0, W), ("invalidate", SLOT0, W)]
    );
}

/// A staged `set` of the outer signal does not replace the staged `touch` of
/// an instance signal that has the same ordinal.
#[test]
fn a_staged_outer_set_keeps_the_touch_of_an_instance_member() {
    let (mut port, _timer, log) = probe_wrap(16);
    port.set(SLOT0, W, &[1]).unwrap();
    port.commit();
    port.set_now(Micros(150 * MS));
    port.set(OUTER, A, &[2]).unwrap();
    port.touch(SLOT0, W).unwrap();
    port.commit();
    let log = log.lock().unwrap();
    assert_eq!(log.sent, vec![(SLOT0, W), (OUTER, A)]);
    assert_eq!(log.marks, vec![("touch", SLOT0, W)]);
}

/// The inner port refuses the send of an instance signal, and the inner
/// `commit` is still called.
#[test]
fn the_inner_commit_follows_a_refused_instance_send() {
    let (mut port, _timer, log) = probe_wrap(1);
    port.set(SLOT0, W, &[1, 2]).unwrap();
    port.commit();
    let log = log.lock().unwrap();
    assert_eq!(log.sent, vec![(SLOT0, W)]);
    assert_eq!(log.commits, 1);
}

// The events of an instance, over an inner port that refuses.

/// The inner port refuses an occurrence that is sent at once: it opens no
/// window of `min`, so the next occurrence is sent at once as well.
#[test]
fn a_refused_instance_raise_opens_no_window() {
    let (mut port, _timer, log) = probe_wrap(16);
    log.lock().unwrap().answers.push_back(Err(RaiseError::Busy));
    assert_eq!(port.raise(SLOT0, WE, &[1], None), Err(RaiseError::Busy));
    port.set_now(Micros(10 * MS));
    assert_eq!(port.raise(SLOT0, WE, &[2], None), Ok(()));
    let log = log.lock().unwrap();
    assert_eq!(log.attempts, vec![(SLOT0, WE), (SLOT0, WE)]);
    assert_eq!(
        log.sent,
        vec![(SLOT0, WE)],
        "the second one is sent at once"
    );
}

/// A queued occurrence that the inner port answers with `Busy` returns to the
/// queue of its own instance, and is sent after the retry delay of 10 ms.
#[test]
fn a_busy_instance_send_is_retried_by_its_own_core() {
    let (mut port, timer, log) = probe_wrap(16);
    log.lock()
        .unwrap()
        .answers
        .extend([Ok(()), Err(RaiseError::Busy)]);
    assert_eq!(port.raise(SLOT0, WE, &[1], None), Ok(()));
    port.set_now(Micros(10 * MS));
    assert_eq!(port.raise(SLOT0, WE, &[2], None), Ok(()));
    timer.step(Micros(50 * MS)); // refused with `Busy`
    assert_eq!(log.lock().unwrap().attempts.len(), 2);
    timer.step(Micros(55 * MS)); // before the retry delay ends
    assert_eq!(log.lock().unwrap().attempts.len(), 2);
    timer.step(Micros(60 * MS));
    let log = log.lock().unwrap();
    assert_eq!(log.attempts.len(), 3);
    assert_eq!(log.sent, vec![(SLOT0, WE), (SLOT0, WE)]);
}

/// An accepted send of an instance ends its run of refusals, so the drain
/// limit counts from the first refusal of the next run. The numbers are those
/// of the same test of an interface without instances.
#[test]
fn an_accepted_instance_send_ends_its_run_of_refusals() {
    let opts = TimingOptions::default().drain_limit(core::time::Duration::from_secs(1));
    let (mut port, timer, log) = probe_timed::<NoTtlOuter>(16, opts);
    port.set_now(Micros(0));
    {
        let mut log = log.lock().unwrap();
        log.answers.extend([Ok(()), Err(RaiseError::Busy), Ok(())]);
        log.refuse_all = Some(RaiseError::Busy);
    }
    for tag in 1..=3 {
        assert_eq!(port.raise(SLOT0, WE, &[tag], None), Ok(()));
    }
    timer.begin_drain(Micros(0));
    timer.step(Micros(50 * MS)); // the second occurrence: refused, retried
    timer.step(Micros(60 * MS)); // accepted: the run of refusals ends
    timer.step(Micros(110 * MS)); // the third occurrence: refused again
                                  // The limit of the first run would be 1,050 ms; the second run began at
                                  // 110 ms, so the limit is 1,110 ms.
    timer.step(Micros(1_050 * MS));
    assert_eq!(port.report().nested, vec![], "not dropped yet");
    timer.step(Micros(1_110 * MS));
    assert_eq!(
        port.report().nested,
        vec![(
            SLOT0,
            DrainReport {
                drain_dropped: vec![(WE, 1)],
                ..Default::default()
            }
        )]
    );
}

/// The cap that the inner port reports for an event of an instance is kept for
/// that instance and that ordinal.
#[test]
fn an_instance_event_cap_is_kept_for_its_number() {
    let (mut port, _timer, log) = probe_wrap(16);
    let too_large = RaiseError::TooLarge { cap: 1 };
    log.lock().unwrap().answers.push_back(Err(too_large));
    assert_eq!(port.raise(SLOT0, WE, &[1, 2], None), Err(too_large));
    assert_eq!(
        port.raise(SLOT0, WE, &[1, 2], None),
        Err(too_large),
        "the wrapper refuses it without a call of the inner port"
    );
    assert_eq!(log.lock().unwrap().attempts, vec![(SLOT0, WE)]);
    assert_eq!(
        port.raise(SLOT1, WE, &[1, 2], None),
        Ok(()),
        "the other instance has no cap"
    );
    assert_eq!(log.lock().unwrap().sent, vec![(SLOT1, WE)]);
}

// The staleness bound of an instance signal wakes the consumer.

/// A loopback that holds one sample of the signal of `SLOT1`, stamped 0. The
/// outer signal has no sample, so a deadline can come from the instance only.
fn instance_only_loopback() -> Loopback<FlatBuffers> {
    let lb: Loopback<FlatBuffers> = Loopback::new(CAT);
    lb.set_tolerance(Tolerance::EXACT);
    let mut producer = lb.attach();
    producer.set(SLOT1, W, &[4]).unwrap();
    producer.commit();
    lb
}

const STALE: Update = Update::InstanceStale {
    iface: SLOT1,
    ord: W,
};

#[test]
fn next_wait_counts_down_to_the_bound_of_an_instance_signal() {
    let mut lb = instance_only_loopback();
    let mut consumer = lb.attach().consume::<Outer>().unwrap();
    assert_eq!(consumer.next_wait(), None, "no sample, no deadline");
    assert!(matches!(
        consumer.try_next(),
        Some(Update::InstanceSample { .. })
    ));
    assert_eq!(consumer.next_wait(), Some((1_000_000, 1_000_001)));
    lb.advance(Duration(999_990));
    assert_eq!(consumer.next_wait(), Some((1_000_000, 11)));
}

/// The earliest deadline is the one of the signal that was sampled first, not
/// the one of the first signal in the list.
#[test]
fn next_wait_takes_the_earliest_deadline_of_the_signals() {
    let mut lb: Loopback<FlatBuffers> = Loopback::new(CAT);
    lb.set_tolerance(Tolerance::EXACT);
    let mut producer = lb.attach();
    producer.set(SLOT1, W, &[1]).unwrap();
    producer.commit();
    lb.advance(Duration(100_000));
    producer.set(OUTER, A, &[2]).unwrap();
    producer.commit();
    let mut consumer = lb.attach().consume::<Outer>().unwrap();
    assert_eq!(drain(&mut || consumer.try_next()).len(), 2);
    // The signal of the outer interface comes first in the list and falls due
    // at 1,100,000; the instance signal falls due at 1,000,000.
    assert_eq!(consumer.next_wait(), Some((1_000_000, 900_001)));
}

#[test]
fn next_blocking_wakes_for_the_bound_of_an_instance_signal() {
    let mut lb = instance_only_loopback();
    let mut consumer = lb.attach().consume::<Outer>().unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    let waiter = std::thread::spawn(move || {
        for _ in 0..2 {
            tx.send(consumer.next_blocking()).unwrap();
        }
    });
    let limit = std::time::Duration::from_secs(5);
    let first = rx.recv_timeout(limit).expect("the sample arrives");
    assert!(matches!(first, Update::InstanceSample { .. }), "{first:?}");
    // The bound passes 11 microseconds from now, on the clock of the port. The
    // consumer is waiting for it, and nothing else wakes it.
    lb.advance(Duration(999_990));
    std::thread::sleep(std::time::Duration::from_millis(50));
    lb.advance(Duration(20));
    let second = rx
        .recv_timeout(limit)
        .expect("the wait ends at the bound of the instance signal");
    assert_eq!(second, STALE);
    waiter.join().unwrap();
}

#[cfg(feature = "tokio")]
#[tokio::test(start_paused = true)]
async fn the_stream_wakes_for_the_bound_of_an_instance_signal() {
    use futures::StreamExt;
    use std::time::Duration as Wall;
    let mut lb = instance_only_loopback();
    let mut consumer = lb.attach().consume::<Outer>().unwrap();
    let first = consumer.next().await;
    assert!(matches!(first, Some(Update::InstanceSample { .. })));
    lb.advance(Duration(999_990));
    // The clock of the test is paused, so the time that passes is the time of
    // the timers that the stream and the test arm. The stream runs in a task
    // of its own, so that only its own sleep wakes it. `timeout` polls the
    // stream once more when it expires, so the time of the answer tells a wake
    // at the bound from a late poll.
    let stream = tokio::spawn(async move {
        let start = tokio::time::Instant::now();
        let update = tokio::time::timeout(Wall::from_secs(5), consumer.next()).await;
        (update, start.elapsed())
    });
    tokio::time::sleep(Wall::from_millis(1)).await;
    lb.advance(Duration(20));
    let (update, waited) = stream.await.unwrap();
    assert_eq!(update.expect("the stream answers"), Some(STALE));
    assert!(
        waited < Wall::from_millis(100),
        "the stream woke for the bound after {waited:?}"
    );
}

// The drain of a wrapper that has several cores.

/// The drain begins in every core: the queue of the event of the last instance
/// is dropped at the drain limit, which counts from the later of the start of
/// the drain and the first refusal of the inner port, here the refusal. The
/// test steps the timer on the clock of the test, so that no delay of the
/// thread changes the result.
#[test]
fn the_drain_begins_in_every_core() {
    let opts = TimingOptions::default().drain_limit(core::time::Duration::from_millis(100));
    let (mut port, timer, log) = probe_timed::<NoTtlOuter>(16, opts);
    port.set_now(Micros(0));
    assert_eq!(port.raise(SLOT1, WE, &[1], None), Ok(()), "sent at once");
    log.lock().unwrap().refuse_all = Some(RaiseError::Busy);
    assert_eq!(port.raise(SLOT1, WE, &[2], None), Ok(()), "queued");
    timer.begin_drain(Micros(0));
    timer.step(Micros(50 * MS)); // refused with `Busy`: the run of refusals begins
    timer.step(Micros(149 * MS));
    assert_eq!(port.report().nested, vec![], "the limit ends at 150 ms");
    timer.step(Micros(150 * MS));
    assert_eq!(
        port.report().nested,
        vec![(
            SLOT1,
            DrainReport {
                drain_dropped: vec![(WE, 1)],
                ..Default::default()
            }
        )]
    );
}

/// Work that waits in one core keeps the drain open, whichever core it is.
#[test]
fn pending_work_in_any_core_keeps_the_drain_open() {
    for holder in [OUTER, SLOT0] {
        let mut cores = twin_cores(&TimingOptions::default());
        assert!(!cores.has_pending());
        let stamp = Timestamp(0);
        for at in [0, 1] {
            let _ = cores.on_raise(holder, WE, &[0], None, stamp, Micros(at * MS));
        }
        assert!(cores.has_pending(), "an occurrence waits in {holder:?}");
    }
}

/// The queue count is the sum over every core.
#[test]
fn queued_counts_every_core() {
    for holder in [OUTER, SLOT0] {
        let mut cores = twin_cores(&TimingOptions::default());
        let stamp = Timestamp(0);
        for at in [0, 1] {
            let _ = cores.on_raise(holder, WE, &[0], None, stamp, Micros(at * MS));
        }
        assert_eq!(cores.queued(), 1, "one occurrence waits in {holder:?}");
    }
    let mut cores = twin_cores(&TimingOptions::default());
    for holder in [OUTER, SLOT0] {
        for at in [0, 1] {
            let _ = cores.on_raise(holder, WE, &[0], None, Timestamp(0), Micros(at * MS));
        }
    }
    assert_eq!(cores.queued(), 2, "one occurrence waits in each core");
}

/// When the queue of a core shrinks, the sink that waits for room in that core
/// is woken.
#[test]
fn a_send_from_any_core_wakes_its_room_waiter() {
    use crate::shared::{lock, Shared};
    for holder in [OUTER, SLOT0] {
        let opts = TimingOptions::default().max_queue(1);
        let mut cores = twin_cores(&opts);
        let stamp = Timestamp(0);
        for at in [0, 1] {
            let _ = cores.on_raise(holder, WE, &[0], None, stamp, Micros(at * MS));
        }
        let shared = Arc::new(Shared::new(cores, (), OUTER, vec![]));
        let (count, waker) = Count::waker();
        lock(&shared.state).wait_for_room((holder, WE), &waker);
        // The queue is full. The wake-up at 50 ms takes the occurrence out of
        // the queue, which frees the place. The port is `()`, so nothing is
        // sent to a port.
        // The timer stays alive: dropping it stops the wrapper and wakes every
        // waiter, which the test must not see.
        let timer = Timer::new(Arc::clone(&shared));
        timer.wake_at(Micros(50 * MS));
        assert_eq!(count.woken(), 1, "the waiter of {holder:?}");
        drop(timer);
    }
}

// The report of a wrapper that has several cores.

/// The report of the cores after the outer one lists an instance for each of
/// the counts.
#[test]
fn an_instance_with_only_refused_counts_is_reported() {
    let opts = TimingOptions::default().max_queue(1);
    let mut cores = twin_cores(&opts);
    let stamp = Timestamp(0);
    let mut raise = |at: u64| cores.on_raise(SLOT0, WE, &[0], None, stamp, Micros(at * MS));
    assert_eq!(raise(0), Ok(crate::engine::Admit::SendNow));
    assert_eq!(raise(1), Ok(crate::engine::Admit::Queued));
    assert_eq!(raise(2), Err(RaiseError::Busy), "the queue is full");
    assert_eq!(
        cores.report().nested,
        vec![(
            SLOT0,
            DrainReport {
                refused: vec![(WE, 1)],
                ..Default::default()
            }
        )]
    );
}

#[test]
fn an_instance_with_only_ttl_dropped_counts_is_reported() {
    let mut cores = twin_cores(&TimingOptions::default());
    let stamp = Timestamp(0);
    cores
        .on_raise(SLOT0, WE, &[0], None, stamp, Micros(0))
        .unwrap();
    cores
        .on_raise(SLOT0, WE, &[1], None, stamp, Micros(MS))
        .unwrap();
    // The occurrence has waited 599 ms, and the TTL is 500 ms.
    assert_eq!(cores.due(Micros(600 * MS)), vec![]);
    assert_eq!(
        cores.report().nested,
        vec![(
            SLOT0,
            DrainReport {
                ttl_dropped: vec![(WE, 1)],
                ..Default::default()
            }
        )]
    );
}

#[test]
fn an_instance_with_only_drain_dropped_counts_is_reported() {
    let opts = TimingOptions::default().drain_limit(core::time::Duration::from_secs(1));
    let mut cores = twin_cores_of(NO_TTL_WIDGET, &opts);
    let stamp = Timestamp(0);
    for _ in 0..2 {
        cores
            .on_raise(SLOT0, WE, &[0], None, stamp, Micros(0))
            .unwrap();
    }
    let sends = cores.due(Micros(50 * MS));
    let [(SLOT0, send)] = sends.as_slice() else {
        panic!("one send of the first instance: {sends:?}");
    };
    cores.on_inner_busy(SLOT0, WE, send.clone(), Micros(50 * MS));
    cores.begin_drain(Micros(50 * MS));
    cores.due(Micros(1_050 * MS));
    assert_eq!(
        cores.report().nested,
        vec![(
            SLOT0,
            DrainReport {
                drain_dropped: vec![(WE, 1)],
                ..Default::default()
            }
        )]
    );
}

// The errors and the warnings of building the wrapper.

#[test]
fn a_short_strict_period_of_an_instance_names_the_instance() {
    let lb = Loopback::new(CAT);
    let Err(err) = lb.attach().timed::<ShortOuter>() else {
        panic!("a strict period of 0.5 ms is refused");
    };
    assert_eq!(
        err,
        TimedError::InstancePeriodTooShort {
            iface: SLOT1,
            ordinal: W
        }
    );
    assert_eq!(
        std::format!("{err}"),
        "interface 3 member 1: the strict period is below 1 ms"
    );
}

/// The warning of a member of an instance names the instance by the name of
/// its catalog row, and the member by its own name, not by the outer member of
/// the same ordinal. The line holds these fields and no other, so the warning
/// carries no interface number.
#[test]
fn the_build_warning_of_an_instance_names_the_instance() {
    let lines = Arc::new(Mutex::new(Vec::new()));
    let lb = Loopback::new(CAT);
    tracing::subscriber::with_default(super::port::Collect(Arc::clone(&lines)), || {
        let _ = lb.attach().timed::<LowOuter>().expect("a valid timing");
    });
    let lines = lines.lock().unwrap();
    assert_eq!(
        lines.as_slice(),
        [
            "message=a timing is met only in part interface=\"LowOuter.slots.0\" \
          member=\"low\" min=None max=Some(Duration(8000)) \
          warning=MarginBelowFloor { ordinal: Ordinal(1) } "
        ]
    );
}

fn slot(index: usize) -> Instance<OuterSlots> {
    Instance::<OuterSlots>::new(index).expect("an instance of `slots`")
}

#[test]
fn an_instance_signal_tolerance_delays_stale_for_that_instance_only() {
    let mut lb = outer_loopback();
    let options =
        ConsumeOptions::<Outer>::default().signal_in::<WidgetW, _>(slot(0), allowance(400_000));
    let mut consumer = lb.attach().consume_with::<Outer>(options).unwrap();
    assert_eq!(drain(&mut || consumer.try_next()).len(), 3);
    lb.advance(Duration(1_000_001));
    assert_eq!(
        drain(&mut || consumer.try_next()),
        [STALE_OUTER, STALE_SLOT1],
        "the other instance and the outer signal take the tolerance of the port"
    );
    lb.advance(Duration(400_000));
    assert_eq!(drain(&mut || consumer.try_next()), [STALE_SLOT0]);
}

#[test]
fn an_entry_for_the_second_instance_applies_to_that_instance_only() {
    let mut lb = outer_loopback();
    let options =
        ConsumeOptions::<Outer>::default().signal_in::<WidgetW, _>(slot(1), allowance(400_000));
    let mut consumer = lb.attach().consume_with::<Outer>(options).unwrap();
    assert_eq!(drain(&mut || consumer.try_next()).len(), 3);
    lb.advance(Duration(1_000_001));
    assert_eq!(
        drain(&mut || consumer.try_next()),
        [STALE_OUTER, STALE_SLOT0]
    );
    lb.advance(Duration(400_000));
    assert_eq!(drain(&mut || consumer.try_next()), [STALE_SLOT1]);
}

/// The entry of the outer signal `a` and the entry of the signal `w` of the
/// first instance have the same ordinal and different tolerances.
fn assert_entries_apply_to_their_own_signal(options: ConsumeOptions<Outer>) {
    let mut lb = outer_loopback();
    let mut consumer = lb.attach().consume_with::<Outer>(options).unwrap();
    assert_eq!(drain(&mut || consumer.try_next()).len(), 3);
    lb.advance(Duration(1_000_001));
    assert_eq!(
        drain(&mut || consumer.try_next()),
        [STALE_SLOT1],
        "the second instance takes the tolerance of the port"
    );
    lb.advance(Duration(200_000));
    assert_eq!(drain(&mut || consumer.try_next()), [STALE_SLOT0]);
    lb.advance(Duration(300_000));
    assert_eq!(drain(&mut || consumer.try_next()), [STALE_OUTER]);
}

#[test]
fn an_outer_entry_and_an_instance_entry_of_one_ordinal_stay_apart() {
    assert_entries_apply_to_their_own_signal(
        ConsumeOptions::<Outer>::default()
            .signal::<MarkA>(allowance(500_000))
            .signal_in::<WidgetW, _>(slot(0), allowance(200_000)),
    );
    assert_entries_apply_to_their_own_signal(
        ConsumeOptions::<Outer>::default()
            .signal_in::<WidgetW, _>(slot(0), allowance(200_000))
            .signal::<MarkA>(allowance(500_000)),
    );
}

#[test]
fn a_second_instance_entry_replaces_the_first() {
    let mut lb = outer_loopback();
    let options = ConsumeOptions::<Outer>::default()
        .signal_in::<WidgetW, _>(slot(0), allowance(200_000))
        .signal_in::<WidgetW, _>(slot(0), allowance(500_000));
    let mut consumer = lb.attach().consume_with::<Outer>(options).unwrap();
    assert_eq!(drain(&mut || consumer.try_next()).len(), 3);
    lb.advance(Duration(1_200_001));
    assert_eq!(
        drain(&mut || consumer.try_next()),
        [STALE_OUTER, STALE_SLOT1],
        "the first entry of 200 ms is gone"
    );
    lb.advance(Duration(300_000));
    assert_eq!(drain(&mut || consumer.try_next()), [STALE_SLOT0]);
}

#[test]
fn an_instance_entry_takes_precedence_over_the_interface_tolerance() {
    for first_is_all in [true, false] {
        let mut lb = outer_loopback();
        let all = allowance(100_000);
        let entry = allowance(400_000);
        let options = ConsumeOptions::<Outer>::default();
        let options = if first_is_all {
            options
                .tolerance(all)
                .signal_in::<WidgetW, _>(slot(0), entry)
        } else {
            options
                .signal_in::<WidgetW, _>(slot(0), entry)
                .tolerance(all)
        };
        let mut consumer = lb.attach().consume_with::<Outer>(options).unwrap();
        assert_eq!(drain(&mut || consumer.try_next()).len(), 3);
        lb.advance(Duration(1_100_001));
        assert_eq!(
            drain(&mut || consumer.try_next()),
            [STALE_OUTER, STALE_SLOT1],
            "the interface tolerance of 100 ms applies to the rest"
        );
        lb.advance(Duration(300_000));
        assert_eq!(drain(&mut || consumer.try_next()), [STALE_SLOT0]);
    }
}

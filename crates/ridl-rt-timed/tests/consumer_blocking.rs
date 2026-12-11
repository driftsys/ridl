//! The consumer over the loopback, on its virtual clock: most tests move the
//! clock with `advance` and call `try_next`, so they do not wait. The tests of
//! `next_blocking` that wait run it on a helper thread and give the result a
//! bound of 10 s, so a missing wake fails the test instead of hanging it. They
//! sleep for about 50 ms, so that the helper thread is waiting when the
//! producer acts. A test that calls `next_blocking` on its own thread does so
//! only with a value already published, so the call returns at once.

#![cfg(feature = "std")]

mod support;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::task::Waker;

use ridl_loopback::Loopback;
use ridl_rt::contract::{
    CatalogHash, CatalogRef, Interaction, Interface, InterfaceNo, Kind, Member, Ordinal, Signal,
    Timing, TimingMode, Tolerance,
};
use ridl_rt::encoding::FlatBuffers;
use ridl_rt::port::{
    Attached, Clock, EventSink, EventSource, Interest, RawOccurrence, RawSample, ReadError,
    SignalReader, SignalWake, SignalWriter, SubscribeError, Wakeable,
};
use ridl_rt::sample::{Duration, Freshness, Timestamp};
use ridl_rt_timed::{ConsumeExt, ConsumeOptions, TimedConsumer, Update};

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
/// `event f @[..1ms]`: a lifetime of 1 ms.
const F: Ordinal = Ordinal(4);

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
        Member {
            ordinal: F,
            kind: Kind::Event,
            name: "f",
            timing: Some(Timing {
                mode: TimingMode::Range,
                min: None,
                max: Some(Duration(1_000)),
            }),
            payloads: &[],
            streams: &[],
        },
    ];
}

/// A loopback that applies the exact rule, so a test can assert the contract
/// bound itself.
fn exact_loopback() -> Loopback<FlatBuffers> {
    let lb: Loopback<FlatBuffers> = Loopback::new(CAT);
    lb.set_tolerance(Tolerance::EXACT);
    lb
}

fn publish(port: &mut impl SignalWriter, ord: Ordinal, value: &[u8]) {
    port.set(NO, ord, value).unwrap();
    port.commit();
}

#[test]
fn held_value_yields_sample_first() {
    let lb: Loopback<FlatBuffers> = exact_loopback();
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
    let mut lb: Loopback<FlatBuffers> = exact_loopback();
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
    let mut lb: Loopback<FlatBuffers> = exact_loopback();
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
    let lb: Loopback<FlatBuffers> = exact_loopback();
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

/// The loopback, which knows the member's timing, drops an occurrence whose
/// stamp plus `max` has passed, so the consumer does not yield it.
#[test]
fn an_occurrence_past_its_lifetime_is_not_yielded() {
    let mut lb: Loopback<FlatBuffers> = exact_loopback();
    lb.register::<Disp>();
    let mut producer = lb.attach();
    let mut consumer = lb.attach().consume::<Disp>().unwrap();
    producer.raise(NO, F, &[3], None).unwrap();
    // The lifetime is 1 ms: an age of 1 ms and 1 us is past it.
    lb.advance(Duration(1_001));
    assert_eq!(consumer.try_next(), None);
    producer.raise(NO, F, &[4], None).unwrap();
    match consumer.try_next() {
        Some(Update::Occurrence { occurrence, bytes }) => {
            assert_eq!(occurrence.envelope.seq, 2, "the dropped one is the gap");
            assert_eq!(bytes, vec![4]);
        }
        other => panic!("expected the live occurrence, got {other:?}"),
    }
}

#[test]
fn unbounded_signal_never_goes_stale() {
    let mut lb: Loopback<FlatBuffers> = exact_loopback();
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

/// Runs `next_blocking` on a helper thread and returns its receiver.
fn blocking_in_a_thread<P>(
    mut consumer: TimedConsumer<Disp, P>,
) -> mpsc::Receiver<(Update, TimedConsumer<Disp, P>)>
where
    P: SignalReader + SignalWake + EventSource + Wakeable + Clock + Send + 'static,
{
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let update = consumer.next_blocking();
        let _ = tx.send((update, consumer));
    });
    rx
}

/// The update of a helper thread, or a failure after 10 s.
fn within_ten_seconds<P: SignalWake>(
    rx: &mpsc::Receiver<(Update, TimedConsumer<Disp, P>)>,
    what: &str,
) -> (Update, TimedConsumer<Disp, P>) {
    rx.recv_timeout(std::time::Duration::from_secs(10))
        .unwrap_or_else(|_| panic!("{what}: next_blocking did not return within 10 s"))
}

fn pause() {
    std::thread::sleep(std::time::Duration::from_millis(50));
}

#[test]
fn a_held_sample_larger_than_the_buffer_is_read_whole() {
    let lb: Loopback<FlatBuffers> = exact_loopback();
    let mut producer = lb.attach();
    let mut consumer = lb.attach().consume::<Disp>().unwrap();
    let big = vec![3u8; 500];
    publish(&mut producer, B, &big);
    match consumer.try_next() {
        Some(Update::Sample { bytes, .. }) => assert_eq!(bytes, big),
        other => panic!("expected the sample, got {other:?}"),
    }
    assert_eq!(consumer.try_next(), None);
}

#[test]
fn an_event_larger_than_the_buffer_is_read_whole() {
    let lb: Loopback<FlatBuffers> = exact_loopback();
    let mut producer = lb.attach();
    let mut consumer = lb.attach().consume::<Disp>().unwrap();
    let big = vec![3u8; 500];
    producer.raise(NO, E, &big, None).unwrap();
    match consumer.try_next() {
        Some(Update::Occurrence { bytes, .. }) => assert_eq!(bytes, big),
        other => panic!("expected the occurrence, got {other:?}"),
    }
    assert_eq!(consumer.try_next(), None);
}

#[test]
fn an_occurrence_comes_before_a_sample_in_one_scan() {
    let lb: Loopback<FlatBuffers> = exact_loopback();
    let mut producer = lb.attach();
    let mut consumer = lb.attach().consume::<Disp>().unwrap();
    publish(&mut producer, B, &[1]);
    producer.raise(NO, E, &[2], None).unwrap();
    assert!(matches!(
        consumer.try_next(),
        Some(Update::Occurrence { .. })
    ));
    assert!(matches!(
        consumer.try_next(),
        Some(Update::Sample { ord: B, .. })
    ));
    assert_eq!(consumer.try_next(), None);
}

#[test]
fn a_publication_after_the_read_of_a_wait_still_ends_it() {
    // The commit lands right after the read that found nothing, and before
    // the wait starts. The registration made before the read turns it into a
    // wake; a registration made after it would miss the commit and the wait
    // would not end.
    let lb: Loopback<FlatBuffers> = exact_loopback();
    let mut producer = lb.attach();
    let port = support::AfterRead::new(lb.attach(), B, move || publish(&mut producer, B, &[9]));
    let consumer = port.consume::<Disp>().unwrap();
    let rx = blocking_in_a_thread(consumer);
    match within_ten_seconds(&rx, "a commit after the read").0 {
        Update::Sample { ord, bytes, .. } => {
            assert_eq!(ord, B);
            assert_eq!(bytes, vec![9]);
        }
        other => panic!("expected the sample, got {other:?}"),
    }
}

#[test]
fn next_blocking_wakes_on_a_publication_from_another_thread() {
    let lb: Loopback<FlatBuffers> = exact_loopback();
    let mut producer = lb.attach();
    let consumer = lb.attach().consume::<Disp>().unwrap();
    let rx = blocking_in_a_thread(consumer);
    pause();
    publish(&mut producer, B, &[4]);
    match within_ten_seconds(&rx, "a publication").0 {
        Update::Sample { ord, bytes, .. } => {
            assert_eq!(ord, B);
            assert_eq!(bytes, vec![4]);
        }
        other => panic!("expected a sample, got {other:?}"),
    }
}

#[test]
fn next_blocking_wakes_on_an_event_from_another_thread() {
    let lb: Loopback<FlatBuffers> = exact_loopback();
    let mut producer = lb.attach();
    let consumer = lb.attach().consume::<Disp>().unwrap();
    let rx = blocking_in_a_thread(consumer);
    pause();
    producer.raise(NO, E, &[1], None).unwrap();
    assert!(matches!(
        within_ten_seconds(&rx, "an event").0,
        Update::Occurrence { .. }
    ));
}

#[test]
fn next_blocking_wakes_for_each_of_two_successive_publications() {
    // The second wait needs the registration of the second call: a gate that
    // is still marked as registered after its wake would skip it.
    let lb: Loopback<FlatBuffers> = exact_loopback();
    let mut producer = lb.attach();
    let consumer = lb.attach().consume::<Disp>().unwrap();
    let rx = blocking_in_a_thread(consumer);
    pause();
    publish(&mut producer, B, &[1]);
    let (first, consumer) = within_ten_seconds(&rx, "the first publication");
    assert!(matches!(first, Update::Sample { ord: B, .. }));
    let rx = blocking_in_a_thread(consumer);
    pause();
    publish(&mut producer, B, &[2]);
    let (second, _) = within_ten_seconds(&rx, "the second publication");
    assert!(matches!(second, Update::Sample { ord: B, .. }));
}

#[test]
fn next_blocking_returns_stale_when_the_port_clock_passes_the_bound() {
    // The loopback clock is virtual, so only the deadline timer of the wait
    // makes the thread look at the clock again after `advance`.
    let mut lb: Loopback<FlatBuffers> = exact_loopback();
    let mut producer = lb.attach();
    let mut consumer = lb.attach().consume::<Disp>().unwrap();
    publish(&mut producer, A, &[1]);
    assert!(matches!(consumer.try_next(), Some(Update::Sample { .. })));
    let rx = blocking_in_a_thread(consumer);
    pause();
    lb.advance(Duration(20_001));
    let (update, _) = within_ten_seconds(&rx, "the deadline");
    assert_eq!(update, Update::Stale { ord: A });
}

#[test]
fn a_late_read_of_a_healthy_signal_yields_the_sample_and_no_staleness() {
    // The clock passed the deadline of the sample that the consumer holds
    // before it read the next one. The newer sample is processed first, so
    // the signal never shows `Stale` and then `Fresh`.
    let mut lb: Loopback<FlatBuffers> = exact_loopback();
    let mut producer = lb.attach();
    let mut consumer = lb.attach().consume::<Disp>().unwrap();
    publish(&mut producer, A, &[1]);
    assert!(matches!(consumer.try_next(), Some(Update::Sample { .. })));
    lb.advance(Duration(25_000));
    publish(&mut producer, A, &[2]);
    assert!(matches!(
        consumer.try_next(),
        Some(Update::Sample { ord: A, .. })
    ));
    assert_eq!(consumer.try_next(), None);
}

#[test]
fn a_sample_that_is_already_late_yields_the_sample_and_then_stale() {
    let mut lb: Loopback<FlatBuffers> = exact_loopback();
    let mut producer = lb.attach();
    let mut consumer = lb.attach().consume::<Disp>().unwrap();
    publish(&mut producer, A, &[1]);
    lb.advance(Duration(20_001));
    assert!(matches!(
        consumer.try_next(),
        Some(Update::Sample { ord: A, .. })
    ));
    assert_eq!(consumer.try_next(), Some(Update::Stale { ord: A }));
}

#[test]
fn a_touch_yields_a_sample_and_moves_the_deadline() {
    let mut lb: Loopback<FlatBuffers> = exact_loopback();
    let mut producer = lb.attach();
    let mut consumer = lb.attach().consume::<Disp>().unwrap();
    publish(&mut producer, A, &[1]);
    assert!(matches!(consumer.try_next(), Some(Update::Sample { .. })));
    lb.advance(Duration(15_000));
    producer.touch(NO, A).unwrap();
    producer.commit();
    match consumer.try_next() {
        Some(Update::Sample { ord, bytes, .. }) => {
            assert_eq!(ord, A);
            assert_eq!(bytes, vec![1], "a touch keeps the value");
        }
        other => panic!("expected the touched sample, got {other:?}"),
    }
    lb.advance(Duration(15_000));
    assert_eq!(
        consumer.try_next(),
        None,
        "30 ms after the first sample, 15 ms after the touch: not stale"
    );
    lb.advance(Duration(5_001));
    assert_eq!(consumer.try_next(), Some(Update::Stale { ord: A }));
}

#[test]
fn an_invalidation_yields_a_sample_and_moves_the_deadline() {
    let mut lb: Loopback<FlatBuffers> = exact_loopback();
    let mut producer = lb.attach();
    let mut consumer = lb.attach().consume::<Disp>().unwrap();
    publish(&mut producer, A, &[1]);
    assert!(matches!(consumer.try_next(), Some(Update::Sample { .. })));
    lb.advance(Duration(15_000));
    producer.invalidate(NO, A).unwrap();
    producer.commit();
    assert!(matches!(
        consumer.try_next(),
        Some(Update::Sample { ord: A, .. })
    ));
    lb.advance(Duration(15_000));
    assert_eq!(consumer.try_next(), None);
    lb.advance(Duration(5_001));
    assert_eq!(consumer.try_next(), Some(Update::Stale { ord: A }));
}

#[test]
fn a_second_publication_at_the_same_time_is_a_new_sample() {
    // The hand-driven clock gives both publications one stamp; the sequence
    // number tells them apart.
    let lb: Loopback<FlatBuffers> = exact_loopback();
    let mut producer = lb.attach();
    let mut consumer = lb.attach().consume::<Disp>().unwrap();
    publish(&mut producer, B, &[1]);
    assert!(matches!(consumer.try_next(), Some(Update::Sample { .. })));
    publish(&mut producer, B, &[2]);
    match consumer.try_next() {
        Some(Update::Sample { bytes, .. }) => assert_eq!(bytes, vec![2]),
        other => panic!("expected the second sample, got {other:?}"),
    }
}

#[test]
fn a_publication_with_a_repeated_sequence_number_and_a_new_stamp_is_a_new_sample() {
    // A new producer numbers its publications from the start again, so its
    // first publication repeats the sequence number of the earlier producer's
    // first one. The stamp tells them apart; a key of the sequence number
    // alone would drop the second sample.
    let mut lb: Loopback<FlatBuffers> = exact_loopback();
    let mut consumer = lb.attach().consume::<Disp>().unwrap();
    let mut first = lb.attach();
    publish(&mut first, B, &[1]);
    drop(first);
    assert!(matches!(consumer.try_next(), Some(Update::Sample { .. })));
    lb.advance(Duration(1_000));
    let mut second = lb.attach();
    publish(&mut second, B, &[2]);
    match consumer.try_next() {
        Some(Update::Sample { bytes, .. }) => assert_eq!(bytes, vec![2]),
        other => panic!("expected the second producer's sample, got {other:?}"),
    }
}

/// A port that forwards to a loopback attachment and records what the
/// consumer registers and cancels with `SignalWake`.
struct Spy {
    inner: Loopback<FlatBuffers>,
    registrations: Arc<AtomicUsize>,
    live: Live,
}

impl Attached for Spy {
    fn catalog(&self) -> &CatalogRef {
        self.inner.catalog()
    }
}

impl Clock for Spy {
    fn now(&self) -> Timestamp {
        self.inner.now()
    }
}

impl SignalReader for Spy {
    fn check_with(&self, iface: InterfaceNo, ord: Ordinal, check: ridl_rt::port::Check) {
        self.inner.check_with(iface, ord, check);
    }

    fn tolerance(&self, iface: InterfaceNo, ord: Ordinal) -> Tolerance {
        self.inner.tolerance(iface, ord)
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

impl EventSource for Spy {
    fn subscribe(&mut self, iface: InterfaceNo, ords: &[Ordinal]) -> Result<(), SubscribeError> {
        self.inner.subscribe(iface, ords)
    }

    fn unsubscribe(&mut self, iface: InterfaceNo, ords: &[Ordinal]) {
        self.inner.unsubscribe(iface, ords);
    }

    fn next(&mut self, out: &mut [u8]) -> Result<Option<RawOccurrence>, ReadError> {
        self.inner.next(out)
    }
}

impl Wakeable for Spy {
    fn wake_on(&self, what: Interest, waker: &Waker) {
        self.inner.wake_on(what, waker);
    }
}

impl SignalWake for Spy {
    fn wake_on_publish(&self, iface: InterfaceNo, waker: &Waker) {
        self.registrations.fetch_add(1, Ordering::SeqCst);
        let mut live = self.live.lock().unwrap();
        if !live.iter().any(|(i, w)| *i == iface && w.will_wake(waker)) {
            live.push((iface, waker.clone()));
        }
        self.inner.wake_on_publish(iface, waker);
    }

    fn cancel_publish_wake(&self, iface: InterfaceNo, waker: &Waker) {
        self.live
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .retain(|(i, w)| !(*i == iface && w.will_wake(waker)));
        self.inner.cancel_publish_wake(iface, waker);
    }
}

type Live = Arc<Mutex<Vec<(InterfaceNo, Waker)>>>;

fn spy(lb: &Loopback<FlatBuffers>) -> (Spy, Arc<AtomicUsize>, Live) {
    let registrations = Arc::new(AtomicUsize::new(0));
    let live = Arc::new(Mutex::new(Vec::new()));
    let port = Spy {
        inner: lb.attach(),
        registrations: Arc::clone(&registrations),
        live: Arc::clone(&live),
    };
    (port, registrations, live)
}

#[test]
fn a_dropped_consumer_leaves_no_publish_waker() {
    let lb: Loopback<FlatBuffers> = exact_loopback();
    let mut producer = lb.attach();
    let (port, _, live) = spy(&lb);
    let mut consumer = port.consume::<Disp>().unwrap();
    publish(&mut producer, B, &[1]);
    assert!(matches!(consumer.next_blocking(), Update::Sample { .. }));
    assert_eq!(live.lock().unwrap().len(), 1, "the consumer registered");
    drop(consumer);
    assert!(live.lock().unwrap().is_empty());
}

#[test]
fn events_alone_add_no_publish_registration_and_a_publication_adds_one() {
    let lb: Loopback<FlatBuffers> = exact_loopback();
    let mut producer = lb.attach();
    let (port, registrations, live) = spy(&lb);
    let mut consumer = port.consume::<Disp>().unwrap();
    for n in 0..3 {
        producer.raise(NO, E, &[n], None).unwrap();
        assert!(matches!(
            consumer.next_blocking(),
            Update::Occurrence { .. }
        ));
    }
    assert_eq!(
        registrations.load(Ordering::SeqCst),
        1,
        "the registration is not used up by an event"
    );
    assert_eq!(live.lock().unwrap().len(), 1);
    // A commit uses the registration up, so the next wait registers again.
    publish(&mut producer, B, &[1]);
    assert!(matches!(consumer.next_blocking(), Update::Sample { .. }));
    assert_eq!(registrations.load(Ordering::SeqCst), 2);
    let rx = blocking_in_a_thread(consumer);
    pause();
    publish(&mut producer, B, &[2]);
    let (update, _) = within_ten_seconds(&rx, "a publication after a used registration");
    assert!(matches!(update, Update::Sample { .. }));
    // The wake of the second publication used the registration up, and the
    // wait that it ended registered once more before it read.
    assert_eq!(registrations.load(Ordering::SeqCst), 3);
}

/// An interface of two range signals, `p` and `q`, with a `max` of 100 ms.
struct Slack;

const P: Ordinal = Ordinal(1);
const Q: Ordinal = Ordinal(2);

const SLACK_MEMBERS: &[Member] = &[
    Member {
        ordinal: P,
        kind: Kind::Signal,
        name: "p",
        timing: Some(Timing {
            mode: TimingMode::Range,
            min: None,
            max: Some(Duration(100_000)),
        }),
        payloads: &[],
        streams: &[],
    },
    Member {
        ordinal: Q,
        kind: Kind::Signal,
        name: "q",
        timing: Some(Timing {
            mode: TimingMode::Range,
            min: None,
            max: Some(Duration(100_000)),
        }),
        payloads: &[],
        streams: &[],
    },
];

impl Interface for Slack {
    const CATALOG: &'static CatalogRef = &CAT;
    const NUMBER: InterfaceNo = NO;
    const PROVISIONAL: bool = false;
    const NAME: &'static str = "Slack";
    const MEMBERS: &'static [Member] = SLACK_MEMBERS;
}

/// The marker of signal `p`.
struct MarkP;

impl Interaction for MarkP {
    type Iface = Slack;
    const MEMBER: &'static Member = &SLACK_MEMBERS[0];
    const ROW: usize = 0;
}

impl Signal for MarkP {
    type Payload = ();
    fn init() {}
}

/// A tolerance with an allowance of 50 ms and no ratio.
fn slack_50ms() -> Tolerance {
    Tolerance::EXACT.allowance_floor(Duration(50_000)).unwrap()
}

/// A loopback that holds one sample of `p` and one of `q`, both stamped 0.
fn slack_loopback(tolerance: Tolerance) -> Loopback<FlatBuffers> {
    let lb: Loopback<FlatBuffers> = Loopback::new(CAT);
    lb.register_with::<Slack>(tolerance);
    let mut producer = lb.attach();
    publish(&mut producer, P, &[1]);
    publish(&mut producer, Q, &[1]);
    lb
}

/// Drains the samples that the first scan yields.
fn drain_samples(consumer: &mut impl FnMut() -> Option<Update>) {
    let mut seen = 0;
    while let Some(update) = consumer() {
        assert!(matches!(update, Update::Sample { .. }), "{update:?}");
        seen += 1;
    }
    assert_eq!(seen, 2);
}

#[test]
fn stream_follows_the_port() {
    let mut lb = slack_loopback(slack_50ms());
    let mut consumer = lb.attach().consume::<Slack>().unwrap();
    drain_samples(&mut || consumer.try_next());
    lb.advance(Duration(150_000));
    assert_eq!(
        consumer.try_next(),
        None,
        "max plus the allowance is not stale"
    );
    lb.advance(Duration(1));
    assert_eq!(consumer.try_next(), Some(Update::Stale { ord: P }));
    assert_eq!(consumer.try_next(), Some(Update::Stale { ord: Q }));
}

#[test]
fn options_override_the_port() {
    let mut lb = slack_loopback(slack_50ms());
    let options = ConsumeOptions::<Slack>::default().tolerance(Tolerance::EXACT);
    let mut consumer = lb.attach().consume_with::<Slack>(options).unwrap();
    drain_samples(&mut || consumer.try_next());
    lb.advance(Duration(100_000));
    assert_eq!(consumer.try_next(), None, "the bound itself is not stale");
    lb.advance(Duration(1));
    assert_eq!(consumer.try_next(), Some(Update::Stale { ord: P }));
    assert_eq!(consumer.try_next(), Some(Update::Stale { ord: Q }));
}

#[test]
fn a_signal_entry_changes_only_that_signal() {
    let mut lb = slack_loopback(slack_50ms());
    let options = ConsumeOptions::<Slack>::default().signal::<MarkP>(Tolerance::EXACT);
    let mut consumer = lb.attach().consume_with::<Slack>(options).unwrap();
    drain_samples(&mut || consumer.try_next());
    lb.advance(Duration(100_001));
    assert_eq!(consumer.try_next(), Some(Update::Stale { ord: P }));
    assert_eq!(consumer.try_next(), None, "q still follows the port");
    lb.advance(Duration(50_000));
    assert_eq!(consumer.try_next(), Some(Update::Stale { ord: Q }));
}

#[test]
fn a_signal_entry_wins_over_the_interface_entry() {
    let mut lb = slack_loopback(Tolerance::EXACT);
    let options = ConsumeOptions::<Slack>::default()
        .signal::<MarkP>(slack_50ms())
        .tolerance(Tolerance::EXACT);
    let mut consumer = lb.attach().consume_with::<Slack>(options).unwrap();
    drain_samples(&mut || consumer.try_next());
    lb.advance(Duration(100_001));
    assert_eq!(consumer.try_next(), Some(Update::Stale { ord: Q }));
    assert_eq!(consumer.try_next(), None, "p has an allowance of 50 ms");
}

fn read_freshness(lb: &Loopback<FlatBuffers>, ord: Ordinal) -> Freshness {
    let mut buf = [0u8; 8];
    lb.attach().read(NO, ord, &mut buf).unwrap().freshness
}

#[test]
fn stream_agrees_with_read_at_the_bound() {
    let mut lb = slack_loopback(slack_50ms());
    let mut port = lb.attach();
    let mut consumer = (&mut port).consume::<Slack>().unwrap();
    drain_samples(&mut || consumer.try_next());
    lb.advance(Duration(150_000));
    assert_eq!(read_freshness(&lb, P), Freshness::Fresh);
    assert_eq!(consumer.try_next(), None);
    lb.advance(Duration(1));
    assert_eq!(read_freshness(&lb, P), Freshness::Stale { by: Duration(1) });
    assert_eq!(consumer.try_next(), Some(Update::Stale { ord: P }));
}

#[test]
fn an_owned_port_agrees_with_read_at_the_bound() {
    let mut lb = slack_loopback(slack_50ms());
    let mut consumer = lb.attach().consume::<Slack>().unwrap();
    drain_samples(&mut || consumer.try_next());
    lb.advance(Duration(150_000));
    assert_eq!(read_freshness(&lb, Q), Freshness::Fresh);
    assert_eq!(consumer.try_next(), None);
    lb.advance(Duration(1));
    assert_eq!(read_freshness(&lb, Q), Freshness::Stale { by: Duration(1) });
    assert!(matches!(consumer.try_next(), Some(Update::Stale { .. })));
}

#[test]
fn the_tolerance_of_the_port_is_read_once_when_the_consumer_is_built() {
    let mut lb = slack_loopback(slack_50ms());
    let mut consumer = lb.attach().consume::<Slack>().unwrap();
    drain_samples(&mut || consumer.try_next());
    // The port answers EXACT for both signals after the build; the consumer
    // keeps the 50 ms that the port answered when it was built.
    lb.register_with::<Slack>(Tolerance::EXACT);
    assert_eq!(lb.attach().tolerance(NO, P), Tolerance::EXACT);
    lb.advance(Duration(150_000));
    assert_eq!(consumer.try_next(), None);
    lb.advance(Duration(1));
    assert_eq!(consumer.try_next(), Some(Update::Stale { ord: P }));
}

#[test]
fn a_spy_forwards_the_tolerance_of_its_port() {
    let lb = slack_loopback(slack_50ms());
    let (port, _, _) = spy(&lb);
    assert_eq!(port.tolerance(NO, P), slack_50ms());
}

#[test]
fn an_after_read_port_forwards_the_tolerance_of_its_port() {
    let lb = slack_loopback(slack_50ms());
    let port = support::AfterRead::new(lb.attach(), B, || {});
    assert_eq!(port.tolerance(NO, P), slack_50ms());
}

#[test]
fn a_later_signal_entry_for_the_same_signal_replaces_the_earlier_one() {
    let mut lb = slack_loopback(Tolerance::EXACT);
    let options = ConsumeOptions::<Slack>::default()
        .signal::<MarkP>(slack_50ms())
        .signal::<MarkP>(Tolerance::EXACT);
    let mut consumer = lb.attach().consume_with::<Slack>(options).unwrap();
    drain_samples(&mut || consumer.try_next());
    lb.advance(Duration(100_001));
    assert_eq!(consumer.try_next(), Some(Update::Stale { ord: P }));
    assert_eq!(consumer.try_next(), Some(Update::Stale { ord: Q }));
}

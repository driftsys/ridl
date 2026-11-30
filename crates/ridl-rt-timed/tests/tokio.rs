//! The tokio timer, the spawn shortcut and the sinks.
//!
//! Tests that depend on timing run on a paused tokio clock, so the sleeps of
//! the timer advance without waiting. The wrapper reads the same clock.

#![cfg(feature = "tokio")]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration as Wall;

use futures::{stream, Sink, SinkExt, StreamExt};
use ridl_loopback::Loopback;
use ridl_rt::contract::{
    CatalogHash, CatalogRef, Event, Interaction, Interface, InterfaceNo, Kind, Member, Ordinal,
    Signal, Timing, TimingMode,
};
use ridl_rt::encoding::FlatBuffers;
use ridl_rt::payload::{EncodeError, Encoded, Payload, Ref, VerifyError};
use ridl_rt::port::{
    Attached, Clock, Encoded as PortEncoded, EventRaiseAt, EventSink as PortEventSink, EventSource,
    RaiseError, SignalReader, SignalWriter, WriteError,
};
use ridl_rt::sample::{Duration, Provenance, Timestamp};
use ridl_rt_timed::{SinkError, TimedExt, TimedPairExt, TimingOptions};
use std::pin::Pin;
use std::task::{Context, Poll};

const CAT: CatalogRef = CatalogRef {
    name: "tokio-test",
    hash: CatalogHash([5; 32]),
};

const NO: InterfaceNo = InterfaceNo(1);
/// `signal a @[20ms..200ms]`
const A: Ordinal = Ordinal(1);
/// `event e @[50ms..500ms]`
const E: Ordinal = Ordinal(2);

struct Tm;

const fn member(ordinal: Ordinal, kind: Kind, min: i64, max: i64) -> Member {
    Member {
        ordinal,
        kind,
        name: "m",
        timing: Some(Timing {
            mode: TimingMode::Range,
            min: Some(Duration(min)),
            max: Some(Duration(max)),
        }),
        payloads: &[],
        streams: &[],
    }
}

const MEMBERS: &[Member] = &[
    member(A, Kind::Signal, 20_000, 200_000),
    member(E, Kind::Event, 50_000, 500_000),
];

impl Interface for Tm {
    const CATALOG: &'static CatalogRef = &CAT;
    const NUMBER: InterfaceNo = NO;
    const PROVISIONAL: bool = false;
    const NAME: &'static str = "Tm";
    const MEMBERS: &'static [Member] = MEMBERS;
}

/// A payload of one byte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Byte(u8);

impl Payload<FlatBuffers> for Byte {
    const MAX_SIZE: usize = 1;
    type Buffer = [u8; 1];
    const BUFFER: [u8; 1] = [0];
    type View<'a> = &'a [u8];

    fn encode<'o>(&self, out: &'o mut [u8]) -> Result<Encoded<'o, &'o [u8]>, EncodeError> {
        out[0] = self.0;
        let bytes: &'o [u8] = &out[..1];
        Ok(Encoded { bytes, view: bytes })
    }

    fn verify(buf: &[u8]) -> Result<&[u8], VerifyError> {
        Ok(buf)
    }

    fn decode(r: Ref<'_, Self, FlatBuffers>) -> Self {
        Byte(r.bytes()[0])
    }
}

/// The marker of signal `a`.
struct MarkA;

impl Interaction for MarkA {
    type Iface = Tm;
    const MEMBER: &'static Member = &MEMBERS[0];
    const ROW: usize = 0;
}

impl Signal for MarkA {
    type Payload = Byte;
    fn init() -> Byte {
        Byte(0)
    }
}

/// The marker of event `e`.
struct MarkE;

impl Interaction for MarkE {
    type Iface = Tm;
    const MEMBER: &'static Member = &MEMBERS[1];
    const ROW: usize = 1;
}

impl Event for MarkE {
    type Payload = Byte;
}

/// The bytes of the latest publication of `a`, `None` before the first, and
/// the sequence number.
fn read(lb: &Loopback<FlatBuffers>) -> (Option<Vec<u8>>, u64) {
    let mut out = [0u8; 16];
    let sample = lb.reader().read(NO, A, &mut out).expect("a read");
    let bytes = match sample.provenance {
        Provenance::Init => None,
        _ => Some(out[..sample.len].to_vec()),
    };
    (bytes, sample.envelope.seq)
}

#[tokio::test(start_paused = true)]
async fn spawn_flow() {
    let lb = Loopback::new(CAT);
    let (mut port, task) = lb.attach().timed::<Tm>().expect("a valid timing").spawn();
    port.set(NO, A, &[1]).unwrap();
    port.commit();
    port.set(NO, A, &[2]).unwrap();
    port.commit(); // inside the window: held
    drop(port);
    let report = task.join().await.expect("the task does not panic");
    assert_eq!(read(&lb).0, Some(vec![2]), "the held value is delivered");
    assert_eq!(report, ridl_rt_timed::DrainReport::default());
}

/// Risk 3: a producer on a plain thread and the timer as a task share the
/// lock without a deadlock.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn sync_producer_with_tokio_timer() {
    let lb = Loopback::new(CAT);
    let (mut port, task) = lb.attach().timed::<Tm>().expect("a valid timing").spawn();
    let producer = std::thread::spawn(move || {
        for n in 0..1_000u32 {
            port.set(NO, A, &[(n % 251) as u8]).unwrap();
            port.commit();
        }
        port
    });
    let finished = tokio::time::timeout(
        Wall::from_secs(10),
        tokio::task::spawn_blocking(move || producer.join()),
    )
    .await
    .expect("the producer does not deadlock")
    .expect("the blocking task does not panic");
    drop(finished.expect("the producer does not panic"));
    tokio::time::timeout(Wall::from_secs(10), task.join())
        .await
        .expect("the timer returns")
        .expect("the task does not panic");
    assert_eq!(read(&lb).0, Some(vec![(999 % 251) as u8]));
}

#[tokio::test(start_paused = true)]
async fn signal_sink_forwards_stream() {
    let lb = Loopback::new(CAT);
    let (mut port, task) = lb.attach().timed::<Tm>().expect("a valid timing").spawn();
    port.set(NO, A, &[0]).unwrap();
    port.commit(); // opens the window
    let sink = port.clone().signal_sink::<MarkA>();
    drop(port);
    stream::iter((1..=10).map(|n| Ok(Byte(n))))
        .forward(sink)
        .await
        .expect("the stream is forwarded");
    task.join().await.expect("the task does not panic");
    let (value, seq) = read(&lb);
    assert_eq!(value, Some(vec![10]), "the tenth value is the last");
    assert_eq!(seq, 2, "the values inside the window are replaced");
}

#[tokio::test(start_paused = true)]
async fn event_sink_waits_for_room() {
    let lb = Loopback::new(CAT);
    let mut source = lb.source();
    source.subscribe(NO, &[E]).unwrap();
    let opts = TimingOptions::default().max_queue(3);
    let (port, task) = lb
        .attach()
        .timed_with::<Tm>(opts)
        .expect("a valid timing")
        .spawn();
    let first = port.clone().event_sink::<MarkE>();
    let second = port.event_sink::<MarkE>();
    let send = |sink, base: u8| async move {
        stream::iter((0..20).map(move |n| Ok(Byte(base + n))))
            .forward(sink)
            .await
    };
    let collect = async {
        let mut got = Vec::new();
        let mut out = [0u8; 8];
        while got.len() < 40 {
            while let Some(occurrence) = source.next(&mut out).unwrap() {
                got.push(out[..occurrence.len][0]);
            }
            tokio::time::sleep(Wall::from_millis(10)).await;
        }
        got
    };
    // Each sink runs in its own task, so that only its own waker can wake it.
    let one = tokio::spawn(send(first, 0));
    let two = tokio::spawn(send(second, 100));
    let got = collect.await;
    one.await
        .expect("the task does not panic")
        .expect("the first sink loses nothing");
    two.await
        .expect("the task does not panic")
        .expect("the second sink loses nothing");
    let report = task.join().await.expect("the task does not panic");
    assert_eq!(report.ttl_dropped, vec![]);
    assert_eq!(report.drain_dropped, vec![]);
    let low: Vec<u8> = got.iter().copied().filter(|v| *v < 100).collect();
    let high: Vec<u8> = got.iter().copied().filter(|v| *v >= 100).collect();
    assert_eq!(low, (0..20).collect::<Vec<u8>>(), "per-sink order");
    assert_eq!(high, (100..120).collect::<Vec<u8>>(), "per-sink order");
}

#[tokio::test(start_paused = true)]
async fn abort_abandons_held() {
    let lb = Loopback::new(CAT);
    let (mut port, task) = lb.attach().timed::<Tm>().expect("a valid timing").spawn();
    port.set(NO, A, &[1]).unwrap();
    port.commit();
    port.set(NO, A, &[2]).unwrap();
    port.commit(); // held
    task.abort();
    let result = task.join().await;
    assert!(result.expect_err("the task was aborted").is_cancelled());
    assert_eq!(read(&lb).0, Some(vec![1]), "the held value is abandoned");
    assert_eq!(port.set(NO, A, &[3]), Err(WriteError::Detached));
}

/// A timer that was called but not yet polled counts as started.
#[tokio::test(flavor = "current_thread")]
async fn late_poll_is_not_detached() {
    let lb = Loopback::new(CAT);
    let (mut port, task) = lb.attach().timed::<Tm>().expect("a valid timing").spawn();
    port.set(NO, A, &[1]).unwrap();
    port.commit();
    port.set(NO, A, &[2]).unwrap();
    port.commit(); // held until 20 ms
                   // The task cannot run while this thread sleeps, so the deadline is 1.2 s
                   // overdue when the next call arrives.
    std::thread::sleep(Wall::from_millis(1_200));
    assert_eq!(port.set(NO, A, &[3]), Ok(()), "not detached");
    drop(port);
    task.join().await.expect("the task does not panic");
    assert_eq!(read(&lb).0, Some(vec![2]), "the held value is delivered");
}

/// An interface with one event, `event e @[50ms..55ms]`: with the default
/// margin of 10 ms an occurrence is admitted 45 ms before its send time.
struct Tight;

const TIGHT_MEMBERS: &[Member] = &[member(E, Kind::Event, 50_000, 55_000)];

impl Interface for Tight {
    const CATALOG: &'static CatalogRef = &CAT;
    const NUMBER: InterfaceNo = NO;
    const PROVISIONAL: bool = false;
    const NAME: &'static str = "Tight";
    const MEMBERS: &'static [Member] = TIGHT_MEMBERS;
}

struct TightE;

impl Interaction for TightE {
    type Iface = Tight;
    const MEMBER: &'static Member = &TIGHT_MEMBERS[0];
    const ROW: usize = 0;
}

impl Event for TightE {
    type Payload = Byte;
}

/// A refusal for the projected send time, with an empty queue, has no queue
/// deadline that wakes the sink: the timer wakes it when admission becomes
/// possible.
#[tokio::test(start_paused = true)]
async fn event_sink_wakes_when_a_projected_time_admits() {
    let lb = Loopback::new(CAT);
    let mut source = lb.source();
    source.subscribe(NO, &[E]).unwrap();
    let (port, task) = lb
        .attach()
        .timed::<Tight>()
        .expect("a valid timing")
        .spawn();
    let sink = port.event_sink::<TightE>();
    let sent = tokio::time::timeout(
        Wall::from_secs(5),
        stream::iter((1..=3).map(|n| Ok(Byte(n)))).forward(sink),
    )
    .await;
    sent.expect("the sink is woken").expect("nothing is lost");
    task.join().await.expect("the task does not panic");
    let mut got = Vec::new();
    let mut out = [0u8; 8];
    while let Some(occurrence) = source.next(&mut out).unwrap() {
        got.push(out[..occurrence.len][0]);
    }
    assert_eq!(got, vec![1, 2, 3]);
}

/// A port that answers `Busy` to the first raises.
struct Busy {
    raises: Arc<AtomicUsize>,
    /// The raises up to this count are accepted.
    ok_first: usize,
    /// The raises after `ok_first` and up to this count answer `Busy`.
    busy_until: usize,
}

impl Attached for Busy {
    fn catalog(&self) -> &CatalogRef {
        &CAT
    }
}

impl PortEncoded for Busy {
    type Encoding = FlatBuffers;
}

impl PortEventSink for Busy {
    fn raise(
        &mut self,
        _: InterfaceNo,
        _: Ordinal,
        _: &[u8],
        _: Option<ridl_rt::trace::TraceContext>,
    ) -> Result<(), RaiseError> {
        let n = self.raises.fetch_add(1, Ordering::SeqCst) + 1;
        if n > self.ok_first && n <= self.busy_until {
            Err(RaiseError::Busy)
        } else {
            Ok(())
        }
    }
}

/// An inner `Busy` on a send made at once is retried after the retry delay,
/// `max(1 ms, min(margin_floor, min))` = 10 ms here, not in a loop.
#[tokio::test(start_paused = true)]
async fn event_sink_retries_an_inner_busy_after_the_delay() {
    let raises = Arc::new(AtomicUsize::new(0));
    let port = Busy {
        raises: Arc::clone(&raises),
        ok_first: 0,
        busy_until: 3,
    };
    let (port, task) = port.timed::<Tm>().expect("a valid timing").spawn();
    let sink = port.event_sink::<MarkE>();
    let started = tokio::time::Instant::now();
    tokio::time::timeout(
        Wall::from_secs(5),
        stream::iter([Ok(Byte(1))]).forward(sink),
    )
    .await
    .expect("the sink is woken")
    .expect("the occurrence is raised");
    assert_eq!(raises.load(Ordering::SeqCst), 4, "three refusals, one send");
    assert!(
        started.elapsed() >= Wall::from_millis(30),
        "each retry waits for the delay, {:?}",
        started.elapsed()
    );
    task.join().await.expect("the task does not panic");
}

/// An event with no TTL that the inner port keeps refusing is dropped after
/// the drain limit, so `run` returns.
#[tokio::test(start_paused = true)]
async fn run_drops_a_refused_event_after_the_drain_limit() {
    struct NoMax;
    const NO_MAX: &[Member] = &[Member {
        ordinal: E,
        kind: Kind::Event,
        name: "m",
        timing: Some(Timing {
            mode: TimingMode::Range,
            min: Some(Duration(10_000)),
            max: None,
        }),
        payloads: &[],
        streams: &[],
    }];
    impl Interface for NoMax {
        const CATALOG: &'static CatalogRef = &CAT;
        const NUMBER: InterfaceNo = NO;
        const PROVISIONAL: bool = false;
        const NAME: &'static str = "NoMax";
        const MEMBERS: &'static [Member] = NO_MAX;
    }
    let port = Busy {
        raises: Arc::default(),
        ok_first: 1,
        busy_until: usize::MAX,
    };
    let opts = TimingOptions::default().drain_limit(Wall::from_millis(100));
    let (mut port, timer) = port.timed_with::<NoMax>(opts).expect("a valid timing");
    let task = tokio::spawn(timer.run());
    assert_eq!(port.raise(NO, E, &[1], None), Ok(()), "sent at once");
    assert_eq!(port.raise(NO, E, &[2], None), Ok(()), "queued");
    drop(port);
    let report = tokio::time::timeout(Wall::from_secs(5), task)
        .await
        .expect("the drain is bounded")
        .expect("the task does not panic");
    assert_eq!(report.drain_dropped, vec![(E, 1)]);
}

/// On the paused clock, `Timer::run` sends the trailing value when the clock
/// reaches the end of `min`, and sends exactly one.
#[tokio::test(start_paused = true)]
async fn paused_clock_sends_one_trailing_value_at_the_end_of_min() {
    let lb = Loopback::new(CAT);
    let (mut port, timer) = lb.attach().timed::<Tm>().expect("a valid timing");
    let task = tokio::spawn(timer.run());
    port.set(NO, A, &[1]).unwrap();
    port.commit();
    let (_, first) = read(&lb);
    for n in [2, 3] {
        port.set(NO, A, &[n]).unwrap();
        port.commit(); // inside the 20 ms window: held, the newest wins
    }
    assert_eq!(read(&lb), (Some(vec![1]), first), "still held");
    tokio::time::advance(Wall::from_millis(20)).await;
    tokio::task::yield_now().await;
    assert_eq!(
        read(&lb),
        (Some(vec![3]), first + 1),
        "one trailing value, the newest"
    );
    drop(port);
    task.await.expect("the task does not panic");
}

/// `max_queue(0)` is treated as 1: a sink forwards a stream through the queue
/// instead of waiting for a wake-up that nothing sends.
#[tokio::test(start_paused = true)]
async fn max_queue_of_zero_behaves_as_one() {
    let lb = Loopback::new(CAT);
    let mut source = lb.source();
    source.subscribe(NO, &[E]).unwrap();
    let opts = TimingOptions::default().max_queue(0);
    let (port, task) = lb
        .attach()
        .timed_with::<Tm>(opts)
        .expect("a valid timing")
        .spawn();
    let sink = port.event_sink::<MarkE>();
    tokio::time::timeout(
        Wall::from_secs(5),
        stream::iter((1..=3).map(|n| Ok(Byte(n)))).forward(sink),
    )
    .await
    .expect("the sink is woken")
    .expect("nothing is lost");
    task.join().await.expect("the task does not panic");
    let mut got = Vec::new();
    let mut out = [0u8; 8];
    while let Some(occurrence) = source.next(&mut out).unwrap() {
        got.push(out[..occurrence.len][0]);
    }
    assert_eq!(got, vec![1, 2, 3]);
}

/// A value that is committed after a trailing send goes out at its own
/// deadline, the end of the new window, and not at the next refresh.
#[tokio::test(start_paused = true)]
async fn value_after_a_trailing_send_goes_out_at_its_own_deadline() {
    let lb = Loopback::new(CAT);
    let (mut port, timer) = lb.attach().timed::<Tm>().expect("a valid timing");
    let task = tokio::spawn(timer.run());
    port.set(NO, A, &[1]).unwrap();
    port.commit();
    port.set(NO, A, &[2]).unwrap();
    port.commit(); // held until 20 ms
    tokio::time::advance(Wall::from_millis(20)).await;
    tokio::task::yield_now().await;
    assert_eq!(read(&lb).0, Some(vec![2]), "the trailing value is sent");
    // The window of the trailing send runs to 40 ms; the refresh is at 200 ms.
    tokio::time::advance(Wall::from_millis(5)).await;
    port.set(NO, A, &[3]).unwrap();
    port.commit(); // held until 40 ms
    tokio::time::advance(Wall::from_millis(15)).await;
    tokio::task::yield_now().await;
    assert_eq!(read(&lb).0, Some(vec![3]), "sent at 40 ms, not at 200 ms");
    drop(port);
    task.await.expect("the task does not panic");
}

/// An occurrence that the sink buffered is not replaced by `start_send`.
#[tokio::test(start_paused = true)]
async fn start_send_with_a_buffered_occurrence_is_busy() {
    let lb = Loopback::new(CAT);
    let mut source = lb.source();
    source.subscribe(NO, &[E]).unwrap();
    let (port, _task) = lb.attach().timed::<Tm>().expect("a valid timing").spawn();
    let mut sink = port.event_sink::<MarkE>();
    assert_eq!(Pin::new(&mut sink).start_send(Byte(1)), Ok(()));
    assert_eq!(
        Pin::new(&mut sink).start_send(Byte(2)),
        Err(SinkError::Raise(RaiseError::Busy))
    );
    sink.flush().await.expect("the buffered occurrence is sent");
    let mut out = [0u8; 8];
    let first = source
        .next(&mut out)
        .unwrap()
        .expect("the first occurrence");
    assert_eq!(&out[..first.len], &[1], "the buffered occurrence is kept");
    assert!(
        source.next(&mut out).unwrap().is_none(),
        "the second is not"
    );
}

/// A port that refuses every occurrence for good.
struct Refuse {
    raises: Arc<AtomicUsize>,
}

impl Attached for Refuse {
    fn catalog(&self) -> &CatalogRef {
        &CAT
    }
}

impl PortEncoded for Refuse {
    type Encoding = FlatBuffers;
}

impl PortEventSink for Refuse {
    fn raise(
        &mut self,
        _: InterfaceNo,
        _: Ordinal,
        _: &[u8],
        _: Option<ridl_rt::trace::TraceContext>,
    ) -> Result<(), RaiseError> {
        self.raises.fetch_add(1, Ordering::SeqCst);
        Err(RaiseError::NotOwner)
    }
}

/// A final refusal is returned once and the occurrence is discarded, so the
/// next poll does not raise it again.
#[tokio::test(start_paused = true)]
async fn a_final_refusal_discards_the_buffered_occurrence() {
    let raises = Arc::new(AtomicUsize::new(0));
    let port = Refuse {
        raises: Arc::clone(&raises),
    };
    let (port, _timer) = port.timed::<Tm>().expect("a valid timing");
    let mut sink = port.event_sink::<MarkE>();
    let mut cx = Context::from_waker(futures::task::noop_waker_ref());
    assert_eq!(Pin::new(&mut sink).start_send(Byte(1)), Ok(()));
    assert_eq!(
        Pin::new(&mut sink).poll_ready(&mut cx),
        Poll::Ready(Err(SinkError::Raise(RaiseError::NotOwner)))
    );
    assert_eq!(Pin::new(&mut sink).poll_ready(&mut cx), Poll::Ready(Ok(())));
    assert_eq!(raises.load(Ordering::SeqCst), 1, "raised once");
}

impl Clock for Busy {
    fn now(&self) -> Timestamp {
        Timestamp(0)
    }
}

/// Sends as `raise`; the stamp is not checked.
impl EventRaiseAt for Busy {
    fn raise_at(
        &mut self,
        iface: InterfaceNo,
        ord: Ordinal,
        bytes: &[u8],
        trace: Option<ridl_rt::trace::TraceContext>,
        _: Timestamp,
    ) -> Result<(), RaiseError> {
        PortEventSink::raise(self, iface, ord, bytes, trace)
    }
}

impl Clock for Refuse {
    fn now(&self) -> Timestamp {
        Timestamp(0)
    }
}

/// Sends as `raise`; the stamp is not checked.
impl EventRaiseAt for Refuse {
    fn raise_at(
        &mut self,
        iface: InterfaceNo,
        ord: Ordinal,
        bytes: &[u8],
        trace: Option<ridl_rt::trace::TraceContext>,
        _: Timestamp,
    ) -> Result<(), RaiseError> {
        PortEventSink::raise(self, iface, ord, bytes, trace)
    }
}

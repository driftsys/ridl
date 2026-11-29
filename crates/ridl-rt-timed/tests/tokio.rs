//! The tokio timer, the spawn shortcut and the sinks.
//!
//! Tests that depend on timing run on a paused tokio clock, so the sleeps of
//! the timer advance without waiting. The wrapper reads the same clock.

#![cfg(feature = "tokio")]

use std::time::Duration as Wall;

use futures::{stream, StreamExt};
use ridl_loopback::Loopback;
use ridl_rt::contract::{
    CatalogHash, CatalogRef, Event, Interaction, Interface, InterfaceNo, Kind, Member, Ordinal,
    Signal, Timing, TimingMode,
};
use ridl_rt::encoding::FlatBuffers;
use ridl_rt::payload::{EncodeError, Encoded, Payload, Ref, VerifyError};
use ridl_rt::port::{EventSource, SignalReader, SignalWriter, WriteError};
use ridl_rt::sample::{Duration, Provenance};
use ridl_rt_timed::{TimedExt, TimedPairExt, TimingOptions};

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

/// D-46: a timer that was called but not yet polled counts as started.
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

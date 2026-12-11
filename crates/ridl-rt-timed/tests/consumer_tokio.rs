//! The consumer as a stream, on tokio with a paused clock.

#![cfg(feature = "tokio")]

mod support;

use futures::task::noop_waker;
use futures::StreamExt;
use ridl_loopback::Loopback;
use ridl_rt::contract::{
    CatalogHash, CatalogRef, Interface, InterfaceNo, Kind, Member, Ordinal, Timing, TimingMode,
    Tolerance,
};
use ridl_rt::encoding::FlatBuffers;
use ridl_rt::port::SignalWriter;
use ridl_rt::sample::Duration;
use ridl_rt_timed::{ConsumeExt, Update};
use std::future::Future;
use std::pin::{pin, Pin};
use std::task::{Context, Poll};

const CAT: CatalogRef = CatalogRef {
    name: "consumer-tokio-test",
    hash: CatalogHash([7; 32]),
};
const NO: InterfaceNo = InterfaceNo(1);
/// `signal a @[10ms]`, strict: the staleness bound is 20 ms.
const A: Ordinal = Ordinal(1);
/// `event e`
const E: Ordinal = Ordinal(2);
/// `signal b`, with no bound.
const B: Ordinal = Ordinal(3);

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

#[tokio::test(start_paused = true)]
async fn stream_yields_samples_from_a_provider_task() {
    let lb: Loopback<FlatBuffers> = exact_loopback();
    let mut producer = lb.attach();
    let mut consumer = lb.attach().consume::<Disp>().unwrap();
    let provider = tokio::spawn(async move {
        for n in 1..=3u8 {
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            publish(&mut producer, B, &[n]);
        }
    });
    let mut seen = Vec::new();
    // A regression that never wakes the stream fails here instead of hanging.
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        while seen.len() < 3 {
            match consumer.next().await.expect("the stream does not end") {
                Update::Sample { ord, bytes, .. } => {
                    assert_eq!(ord, B);
                    seen.push(bytes[0]);
                }
                other => panic!("unexpected {other:?}"),
            }
        }
    })
    .await
    .expect("three samples arrive within 5 s");
    provider.await.unwrap();
    assert_eq!(seen.last(), Some(&3), "the stream ends on the latest value");
}

#[tokio::test(start_paused = true)]
async fn stream_goes_stale_when_the_port_clock_passes_the_bound() {
    let mut lb: Loopback<FlatBuffers> = exact_loopback();
    let mut producer = lb.attach();
    let mut consumer = lb.attach().consume::<Disp>().unwrap();
    publish(&mut producer, A, &[1]);
    assert!(matches!(
        consumer.next().await,
        Some(Update::Sample { ord: A, .. })
    ));
    // The loopback clock is virtual, so the stream sleeps in tokio time and
    // decides from the port clock when it is polled again.
    let waker = noop_waker();
    let mut cx = Context::from_waker(&waker);
    {
        let mut next = pin!(consumer.next());
        assert!(next.as_mut().poll(&mut cx).is_pending());
    }
    lb.advance(Duration(20_001));
    let mut next = pin!(consumer.next());
    assert!(matches!(
        next.as_mut().poll(&mut cx),
        Poll::Ready(Some(Update::Stale { ord: A }))
    ));
}

#[tokio::test(start_paused = true)]
async fn stream_wakes_at_the_deadline_with_no_other_wake() {
    // Nothing wakes the stream but its own sleep: the task that advances the
    // port clock does not touch the port. A regression that drops the sleep,
    // or its wake after the deadline, fails at the 5 s bound.
    let mut lb: Loopback<FlatBuffers> = exact_loopback();
    let mut producer = lb.attach();
    let mut consumer = lb.attach().consume::<Disp>().unwrap();
    publish(&mut producer, A, &[1]);
    assert!(matches!(
        consumer.next().await,
        Some(Update::Sample { ord: A, .. })
    ));
    tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        lb.advance(Duration(20_001));
    });
    let update = tokio::time::timeout(std::time::Duration::from_secs(5), consumer.next())
        .await
        .expect("the deadline wakes the stream within 5 s");
    assert_eq!(update, Some(Update::Stale { ord: A }));
}

#[test]
fn a_dropped_stream_is_not_woken_by_a_later_publication() {
    // Polled with a counting waker and no runtime: with no deadline the poll
    // reads no tokio clock. The port holds the gate, and the gate holds the
    // waker, until the consumer is dropped and cancels its registration.
    use futures_core::Stream;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    use std::task::Wake;
    struct Count(AtomicUsize);
    impl Wake for Count {
        fn wake(self: Arc<Self>) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }
    let lb: Loopback<FlatBuffers> = exact_loopback();
    let mut producer = lb.attach();
    let mut consumer = lb.attach().consume::<Disp>().unwrap();
    let count = Arc::new(Count(AtomicUsize::new(0)));
    let waker = std::task::Waker::from(Arc::clone(&count));
    let mut cx = Context::from_waker(&waker);
    assert!(Pin::new(&mut consumer).poll_next(&mut cx).is_pending());
    drop(consumer);
    publish(&mut producer, B, &[1]);
    assert_eq!(
        count.0.load(Ordering::SeqCst),
        0,
        "a dropped consumer is not woken"
    );
}

#[tokio::test(start_paused = true)]
async fn a_poll_after_the_deadline_wakes_the_task_to_decide_again() {
    // The loopback clock has not moved, so the poll after the real-time
    // deadline finds nothing to yield. It must ask to be polled again, or the
    // stream would sleep with no sleep armed and no wake registered.
    use futures_core::Stream;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    use std::task::Wake;
    struct Count(AtomicUsize);
    impl Wake for Count {
        fn wake(self: Arc<Self>) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }
    let lb: Loopback<FlatBuffers> = exact_loopback();
    let mut producer = lb.attach();
    let mut consumer = lb.attach().consume::<Disp>().unwrap();
    publish(&mut producer, A, &[1]);
    assert!(matches!(
        consumer.next().await,
        Some(Update::Sample { ord: A, .. })
    ));
    let count = Arc::new(Count(AtomicUsize::new(0)));
    let waker = std::task::Waker::from(Arc::clone(&count));
    let mut cx = Context::from_waker(&waker);
    assert!(Pin::new(&mut consumer).poll_next(&mut cx).is_pending());
    tokio::time::advance(std::time::Duration::from_millis(21)).await;
    let before = count.0.load(Ordering::SeqCst);
    assert!(Pin::new(&mut consumer).poll_next(&mut cx).is_pending());
    assert_eq!(count.0.load(Ordering::SeqCst), before + 1);
    // The elapsed sleep was dropped, so the next poll arms a new one that has
    // not elapsed: a stream that kept the elapsed sleep would wake itself at
    // every poll.
    assert!(Pin::new(&mut consumer).poll_next(&mut cx).is_pending());
    assert_eq!(
        count.0.load(Ordering::SeqCst),
        before + 1,
        "a fresh sleep does not wake the task before its deadline"
    );
}

#[test]
fn a_publication_after_the_read_of_a_poll_wakes_the_task() {
    // The commit lands right after the read that found nothing. The poll
    // registered before it read, so the commit wakes the task; a registration
    // after the read would miss it and the stream would stay pending with no
    // wake.
    use futures_core::Stream;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    use std::task::Wake;
    struct Count(AtomicUsize);
    impl Wake for Count {
        fn wake(self: Arc<Self>) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }
    let lb: Loopback<FlatBuffers> = exact_loopback();
    let mut producer = lb.attach();
    let port = support::AfterRead::new(lb.attach(), B, move || publish(&mut producer, B, &[9]));
    let mut consumer = port.consume::<Disp>().unwrap();
    let count = Arc::new(Count(AtomicUsize::new(0)));
    let waker = std::task::Waker::from(Arc::clone(&count));
    let mut cx = Context::from_waker(&waker);
    assert!(Pin::new(&mut consumer).poll_next(&mut cx).is_pending());
    assert_eq!(
        count.0.load(Ordering::SeqCst),
        1,
        "the commit woke the task"
    );
    assert!(matches!(
        Pin::new(&mut consumer).poll_next(&mut cx),
        Poll::Ready(Some(Update::Sample { ord: B, .. }))
    ));
}

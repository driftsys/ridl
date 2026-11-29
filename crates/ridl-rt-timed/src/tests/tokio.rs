//! The tokio timer, the spawn shortcut and the sinks.
//!
//! Tests that depend on timing run on a paused tokio clock, so the sleeps of
//! the timer advance without waiting. The wrapper reads the same clock.

use std::time::Duration as Wall;
use std::{vec, vec::Vec};

use crate::plan::Micros;
use crate::TimedExt;
use ridl_loopback::Loopback;
use ridl_rt::contract::{
    CatalogHash, CatalogRef, Interface, InterfaceNo, Kind, Member, Ordinal, Timing, TimingMode,
};
use ridl_rt::encoding::FlatBuffers;
use ridl_rt::port::{Attached, Encoded, SignalReader, SignalWriter, WriteError};
use ridl_rt::sample::{Duration, Provenance};

const CAT: CatalogRef = CatalogRef {
    name: "tokio-test",
    hash: CatalogHash([5; 32]),
};

const NO: InterfaceNo = InterfaceNo(1);
/// `signal a @[20ms..200ms]`
const A: Ordinal = Ordinal(1);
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

const MEMBERS: &[Member] = &[member(A, Kind::Signal, 20_000, 200_000)];

impl Interface for Tm {
    const CATALOG: &'static CatalogRef = &CAT;
    const NUMBER: InterfaceNo = NO;
    const PROVISIONAL: bool = false;
    const NAME: &'static str = "Tm";
    const MEMBERS: &'static [Member] = MEMBERS;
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

/// A timer that finds the wrapper stopped returns at once and sends nothing.
#[tokio::test]
async fn run_returns_at_once_when_stopped() {
    let lb = Loopback::new(CAT);
    let (mut port, timer) = lb.attach().timed::<Tm>().expect("a valid timing");
    port.set_now(Micros(0));
    port.set(NO, A, &[1]).unwrap();
    port.commit();
    port.set(NO, A, &[2]).unwrap();
    port.commit(); // held until 20 ms
    port.set_now(Micros(1_100_000));
    assert_eq!(port.set(NO, A, &[3]), Err(WriteError::Detached));
    let report = tokio::time::timeout(Wall::from_secs(1), timer.run())
        .await
        .expect("the timer returns at once");
    assert_eq!(read(&lb).0, Some(vec![1]), "a stopped timer sends nothing");
    assert_eq!(report, crate::DrainReport::default());
    drop(port);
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
/// what was counted, and a stop by the inner port wakes it.
#[tokio::test]
async fn stop_during_the_run_keeps_the_counts() {
    let (mut port, timer) = Gone.timed::<Tm>().expect("a valid timing");
    let task = tokio::spawn(timer.run());
    tokio::task::yield_now().await; // the timer waits with no deadline
    port.set(NO, A, &[1]).unwrap();
    port.commit(); // the leading edge is sent at once, and the port is gone
    let report = tokio::time::timeout(Wall::from_secs(5), task)
        .await
        .expect("the timer returns although a clone of the wrapper is alive")
        .expect("the task does not panic");
    assert_eq!(report.send_failed, [(A, 1)]);
}

/// A wrapper that is stopped before `run` is polled, after counts exist, gives
/// an empty report.
#[tokio::test]
async fn stopped_before_the_run_reports_nothing_after_a_counted_failure() {
    let (mut port, timer) = Gone.timed::<Tm>().expect("a valid timing");
    port.set(NO, A, &[1]).unwrap();
    port.commit(); // the inner port refuses with `Detached`: counted, stopped
    assert_eq!(port.report().send_failed, [(A, 1)]);
    drop(port);
    assert_eq!(timer.run().await, crate::DrainReport::default());
}

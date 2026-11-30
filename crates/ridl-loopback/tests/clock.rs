//! The clock source of a loopback runtime: manual, system (read as TAI) or
//! supplied.

use std::sync::atomic::{AtomicI64, Ordering};
use std::time::{Duration as StdDuration, SystemTime, UNIX_EPOCH};

use ridl_loopback::{ClockSource, Loopback, TAI_MINUS_UTC};
use ridl_rt::contract::{
    CatalogHash, CatalogRef, Interface, InterfaceNo, Kind, Member, Ordinal, Timing, TimingMode,
};
use ridl_rt::port::{Clock, SignalReader, SignalWriter};
use ridl_rt::sample::{Duration, Freshness, Timestamp};

const CAT: CatalogRef = CatalogRef {
    name: "clock-test",
    hash: CatalogHash([9; 32]),
};
const NO: InterfaceNo = InterfaceNo(1);
const FAST: Ordinal = Ordinal(1);

/// `signal fast @1ms`, strict: stale after two periods, 2 ms.
struct Fast;

impl Interface for Fast {
    const CATALOG: &'static CatalogRef = &CAT;
    const NUMBER: InterfaceNo = NO;
    const PROVISIONAL: bool = false;
    const NAME: &'static str = "Fast";
    const MEMBERS: &'static [Member] = &[Member {
        ordinal: FAST,
        kind: Kind::Signal,
        name: "fast",
        timing: Some(Timing {
            mode: TimingMode::StrictPeriodic,
            min: Some(Duration(1_000)),
            max: Some(Duration(1_000)),
        }),
        payloads: &[],
        streams: &[],
    }];
}

/// A clock that returns the values of a script, one per read, then the last
/// value again.
struct Script(Vec<i64>, AtomicI64);

impl Clock for Script {
    fn now(&self) -> Timestamp {
        let i = usize::try_from(self.1.fetch_add(1, Ordering::SeqCst)).expect("index");
        Timestamp(self.0[i.min(self.0.len() - 1)])
    }
}

fn supplied(values: &[i64]) -> ClockSource {
    ClockSource::Supplied(Box::new(Script(values.to_vec(), AtomicI64::new(0))))
}

#[test]
fn a_system_clock_reads_tai() {
    let rt = Loopback::with_clock(CAT, ClockSource::System);
    let utc = i64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_micros(),
    )
    .unwrap();
    let expected = utc + TAI_MINUS_UTC.0;
    assert_eq!(TAI_MINUS_UTC, Duration(37_000_000));
    assert!((rt.now().0 - expected).abs() < 1_000_000);
}

#[test]
fn a_system_clock_loopback_ages_a_signal_in_real_time() {
    let mut rt = Loopback::with_clock(CAT, ClockSource::System);
    rt.register::<Fast>();
    rt.set(NO, FAST, &[1]).unwrap();
    rt.commit();
    let mut out = [0u8; 4];
    assert_eq!(
        rt.read(NO, FAST, &mut out).unwrap().freshness,
        Freshness::Fresh
    );
    std::thread::sleep(StdDuration::from_millis(3));
    let freshness = rt.read(NO, FAST, &mut out).unwrap().freshness;
    assert!(
        matches!(freshness, Freshness::Stale { .. }),
        "{freshness:?}"
    );
}

#[test]
fn a_supplied_clock_is_read() {
    let rt = Loopback::with_clock(CAT, supplied(&[7_000]));
    assert_eq!(rt.now(), Timestamp(7_000));
}

#[test]
fn a_clock_source_that_steps_back_never_moves_now_back() {
    let rt = Loopback::with_clock(CAT, supplied(&[9_000, 8_000]));
    assert_eq!(rt.now(), Timestamp(9_000));
    assert_eq!(rt.now(), Timestamp(9_000));
}

#[test]
#[should_panic(expected = "advance")]
fn advance_on_a_system_clock_panics() {
    Loopback::with_clock(CAT, ClockSource::System).advance(Duration(1));
}

#[test]
#[should_panic(expected = "a supplied clock")]
fn advance_on_a_supplied_clock_names_the_source() {
    Loopback::with_clock(CAT, supplied(&[0])).advance(Duration(1));
}

#[test]
fn the_manual_clock_is_the_default() {
    let mut rt = Loopback::new(CAT);
    assert_eq!(rt.now(), Timestamp(0));
    assert_eq!(rt.now(), Timestamp(0));
    rt.advance(Duration(5));
    assert_eq!(rt.now(), Timestamp(5));
}

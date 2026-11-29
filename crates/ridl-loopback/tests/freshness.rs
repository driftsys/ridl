//! Freshness on read: a runtime that holds a member's timing reports `Fresh`
//! or `Stale` for a signal, and one that holds none reports `Unbounded`.

use ridl_loopback::Loopback;
use ridl_rt::contract::{
    CatalogHash, CatalogRef, Interface, InterfaceNo, Kind, Member, Ordinal, Timing, TimingMode,
};
use ridl_rt::port::{CoherentSignals, RawSample, SignalReader, SignalWriter};
use ridl_rt::sample::{Duration, Freshness};

const CAT: CatalogRef = CatalogRef {
    name: "freshness-test",
    hash: CatalogHash([7; 32]),
};

const NO: InterfaceNo = InterfaceNo(3);
/// `signal strict @10ms`
const STRICT: Ordinal = Ordinal(1);
/// `signal range @[..500ms]`
const RANGE: Ordinal = Ordinal(2);

struct Timed;

const fn signal(ordinal: Ordinal, timing: Timing) -> Member {
    Member {
        ordinal,
        kind: Kind::Signal,
        name: "s",
        timing: Some(timing),
        payloads: &[],
        streams: &[],
    }
}

impl Interface for Timed {
    const CATALOG: &'static CatalogRef = &CAT;
    const NUMBER: InterfaceNo = NO;
    const PROVISIONAL: bool = false;
    const NAME: &'static str = "Timed";
    const MEMBERS: &'static [Member] = &[
        signal(
            STRICT,
            Timing {
                mode: TimingMode::StrictPeriodic,
                min: Some(Duration(10_000)),
                max: Some(Duration(10_000)),
            },
        ),
        signal(
            RANGE,
            Timing {
                mode: TimingMode::Range,
                min: None,
                max: Some(Duration(500_000)),
            },
        ),
    ];
}

fn publish(rt: &mut Loopback, ord: Ordinal) {
    rt.set(NO, ord, &[1]).expect("set");
    rt.commit();
}

fn read(rt: &Loopback, ord: Ordinal) -> RawSample {
    let mut out = [0u8; 8];
    rt.read(NO, ord, &mut out).expect("read")
}

#[test]
fn registered_strict_signal_is_fresh_until_two_periods() {
    let mut rt = Loopback::new(CAT);
    rt.register::<Timed>();
    publish(&mut rt, STRICT);
    rt.advance(Duration(20_000));
    assert_eq!(read(&rt, STRICT).freshness, Freshness::Fresh);
    rt.advance(Duration(1));
    assert_eq!(
        read(&rt, STRICT).freshness,
        Freshness::Stale { by: Duration(1) }
    );
}

#[test]
fn registered_range_signal_is_stale_past_max() {
    let mut rt = Loopback::new(CAT);
    rt.register::<Timed>();
    publish(&mut rt, RANGE);
    rt.advance(Duration(500_000));
    assert_eq!(read(&rt, RANGE).freshness, Freshness::Fresh);
    rt.advance(Duration(1));
    assert_eq!(
        read(&rt, RANGE).freshness,
        Freshness::Stale { by: Duration(1) }
    );
}

#[test]
fn unregistered_member_stays_unbounded() {
    let mut rt = Loopback::new(CAT);
    publish(&mut rt, RANGE);
    rt.advance(Duration(900_000));
    assert_eq!(read(&rt, RANGE).freshness, Freshness::Unbounded);
}

#[test]
fn an_unpublished_channel_stays_unbounded() {
    let mut rt = Loopback::new(CAT);
    rt.register::<Timed>();
    rt.advance(Duration(900_000));
    assert_eq!(read(&rt, RANGE).freshness, Freshness::Unbounded);
}

#[test]
fn registering_again_replaces_the_timings() {
    let mut rt = Loopback::new(CAT);
    rt.register::<Timed>();
    rt.register::<Timed>();
    publish(&mut rt, RANGE);
    rt.advance(Duration(500_001));
    assert_eq!(
        read(&rt, RANGE).freshness,
        Freshness::Stale { by: Duration(1) }
    );
}

#[test]
fn touch_refreshes_freshness() {
    let mut rt = Loopback::new(CAT);
    rt.register::<Timed>();
    publish(&mut rt, RANGE);
    rt.advance(Duration(600_000));
    assert!(matches!(
        read(&rt, RANGE).freshness,
        Freshness::Stale { .. }
    ));
    rt.touch(NO, RANGE).expect("touch");
    rt.commit();
    assert_eq!(read(&rt, RANGE).freshness, Freshness::Fresh);
}

#[test]
fn read_coherent_fills_freshness() {
    let mut rt = Loopback::new(CAT);
    rt.register::<Timed>();
    publish(&mut rt, STRICT);
    publish(&mut rt, RANGE);
    rt.advance(Duration(20_001));
    let mut out = [0u8; 8];
    let mut samples = [read(&rt, STRICT); 2];
    rt.read_coherent(NO, &[STRICT, RANGE], &mut out, &mut samples)
        .expect("read_coherent");
    assert_eq!(samples[0].freshness, Freshness::Stale { by: Duration(1) });
    assert_eq!(samples[1].freshness, Freshness::Fresh);
}

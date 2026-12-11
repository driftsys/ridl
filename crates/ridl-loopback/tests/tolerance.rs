//! The tolerance a runtime adds to the staleness bound of a signal read: the
//! default, the tolerance of an interface, the tolerance of one signal, and
//! the order in which a read resolves them.

use ridl_loopback::Loopback;
use ridl_rt::contract::{
    CatalogHash, CatalogRef, Interaction, Interface, InterfaceNo, Kind, Member, NestedInstance,
    Ordinal, Signal, Timing, TimingMode, Tolerance,
};
use ridl_rt::port::{RawSample, SignalReader, SignalWriter};
use ridl_rt::sample::{Duration, Freshness};

const CAT: CatalogRef = CatalogRef {
    name: "tolerance-test",
    hash: CatalogHash([5; 32]),
};

const NO: InterfaceNo = InterfaceNo(3);
const OTHER_NO: InterfaceNo = InterfaceNo(4);
/// `signal a @[100ms..1s]`
const A: Ordinal = Ordinal(1);
/// `signal b @[100ms..1s]`
const B: Ordinal = Ordinal(2);

const fn range() -> Member {
    Member {
        ordinal: A,
        kind: Kind::Signal,
        name: "s",
        timing: Some(Timing {
            mode: TimingMode::Range,
            min: Some(Duration(100_000)),
            max: Some(Duration(1_000_000)),
        }),
        payloads: &[],
        streams: &[],
    }
}

const fn range_at(ordinal: Ordinal) -> Member {
    let mut member = range();
    member.ordinal = ordinal;
    member
}

struct First;

impl Interface for First {
    const CATALOG: &'static CatalogRef = &CAT;
    const NUMBER: InterfaceNo = NO;
    const PROVISIONAL: bool = false;
    const NAME: &'static str = "First";
    const MEMBERS: &'static [Member] = &[range_at(A), range_at(B)];
}

struct Second;

impl Interface for Second {
    const CATALOG: &'static CatalogRef = &CAT;
    const NUMBER: InterfaceNo = OTHER_NO;
    const PROVISIONAL: bool = false;
    const NAME: &'static str = "Second";
    const MEMBERS: &'static [Member] = &[range_at(A)];
}

/// The number of the one instance of `Outer`'s nested member.
const INSTANCE_NO: InterfaceNo = InterfaceNo(7);

/// The members of the nested interface: one signal bounded by 500 ms.
const INSTANCE_MEMBERS: &[Member] = &[Member {
    ordinal: A,
    kind: Kind::Signal,
    name: "n",
    timing: Some(Timing {
        mode: TimingMode::Range,
        min: None,
        max: Some(Duration(500_000)),
    }),
    payloads: &[],
    streams: &[],
}];

/// An interface with no member of its own and one nested instance.
struct Outer;

impl Interface for Outer {
    const CATALOG: &'static CatalogRef = &CAT;
    const NUMBER: InterfaceNo = OTHER_NO;
    const PROVISIONAL: bool = false;
    const NAME: &'static str = "Outer";
    const MEMBERS: &'static [Member] = &[];
    const NESTED: &'static [NestedInstance] = &[NestedInstance::new(
        INSTANCE_NO,
        "Outer.slots.0",
        INSTANCE_MEMBERS,
    )];
}

/// The marker type of `First`'s signal `a`.
struct FirstA;

impl Interaction for FirstA {
    type Iface = First;
    const MEMBER: &'static Member = &First::MEMBERS[0];
    const ROW: usize = 0;
}

impl Signal for FirstA {
    type Payload = u8;
    fn init() -> u8 {
        0
    }
}

fn exact_with_floor(floor_us: i64) -> Tolerance {
    Tolerance::EXACT
        .allowance_floor(Duration(floor_us))
        .expect("valid floor")
}

fn publish(rt: &mut Loopback, no: InterfaceNo, ord: Ordinal) {
    rt.set(no, ord, &[1]).expect("set");
    rt.commit();
}

fn read(rt: &impl SignalReader, no: InterfaceNo, ord: Ordinal) -> RawSample {
    rt.read(no, ord, &mut [0u8; 8]).expect("read")
}

#[test]
fn default_is_applied() {
    let mut rt = Loopback::new(CAT);
    rt.register::<First>();
    publish(&mut rt, NO, A);
    rt.advance(Duration(1_100_000));
    assert_eq!(read(&rt, NO, A).freshness, Freshness::Fresh);
    rt.advance(Duration(1));
    assert_eq!(
        read(&rt, NO, A).freshness,
        Freshness::Stale { by: Duration(1) }
    );
}

#[test]
fn lookup_order() {
    let mut rt = Loopback::new(CAT);
    rt.set_tolerance(Tolerance::EXACT);
    rt.register_with::<First>(exact_with_floor(50_000));
    rt.register::<Second>();
    rt.set_signal_tolerance::<FirstA>(exact_with_floor(200_000));
    publish(&mut rt, NO, A);
    publish(&mut rt, NO, B);
    publish(&mut rt, OTHER_NO, A);

    // Fresh up to the bound of each signal, stale one microsecond after it.
    rt.advance(Duration(1_000_000 + 50_000));
    assert_eq!(read(&rt, NO, A).freshness, Freshness::Fresh);
    assert_eq!(read(&rt, NO, B).freshness, Freshness::Fresh);
    assert_eq!(
        read(&rt, OTHER_NO, A).freshness,
        Freshness::Stale {
            by: Duration(50_000)
        }
    );
    rt.advance(Duration(1));
    assert_eq!(read(&rt, NO, A).freshness, Freshness::Fresh);
    assert_eq!(
        read(&rt, NO, B).freshness,
        Freshness::Stale { by: Duration(1) }
    );
    rt.advance(Duration(150_000));
    assert_eq!(
        read(&rt, NO, A).freshness,
        Freshness::Stale { by: Duration(1) }
    );
}

#[test]
fn register_with_applies_the_tolerance_to_a_nested_instance() {
    let mut rt = Loopback::new(CAT);
    rt.set_tolerance(Tolerance::EXACT);
    rt.register_with::<Outer>(exact_with_floor(200_000));
    publish(&mut rt, INSTANCE_NO, A);
    rt.advance(Duration(500_000 + 200_000));
    assert_eq!(read(&rt, INSTANCE_NO, A).freshness, Freshness::Fresh);
    rt.advance(Duration(1));
    assert_eq!(
        read(&rt, INSTANCE_NO, A).freshness,
        Freshness::Stale { by: Duration(1) }
    );
}

#[test]
fn an_interface_tolerance_survives_a_second_register() {
    let mut rt = Loopback::new(CAT);
    rt.set_tolerance(Tolerance::EXACT);
    rt.register_with::<First>(exact_with_floor(200_000));
    rt.register::<First>();
    publish(&mut rt, NO, A);
    rt.advance(Duration(1_200_000));
    assert_eq!(read(&rt, NO, A).freshness, Freshness::Fresh);
    rt.advance(Duration(1));
    assert_eq!(
        read(&rt, NO, A).freshness,
        Freshness::Stale { by: Duration(1) }
    );
}

#[test]
fn override_survives_register() {
    let mut rt = Loopback::new(CAT);
    rt.set_tolerance(Tolerance::EXACT);
    rt.set_signal_tolerance_at(NO, A, exact_with_floor(200_000));
    rt.register::<First>();
    publish(&mut rt, NO, A);
    rt.advance(Duration(1_200_000));
    assert_eq!(read(&rt, NO, A).freshness, Freshness::Fresh);
    rt.advance(Duration(1));
    assert_eq!(
        read(&rt, NO, A).freshness,
        Freshness::Stale { by: Duration(1) }
    );
}

#[test]
fn tolerance_set_after_attach_applies_to_every_handle() {
    let mut rt = Loopback::new(CAT);
    rt.register::<First>();
    publish(&mut rt, NO, A);
    let handles = rt.attach().split();
    rt.set_tolerance(Tolerance::EXACT);
    rt.advance(Duration(1_000_000));
    assert_eq!(read(&handles.reader, NO, A).freshness, Freshness::Fresh);
    rt.advance(Duration(1));
    assert_eq!(
        read(&handles.reader, NO, A).freshness,
        Freshness::Stale { by: Duration(1) }
    );
}

#[test]
fn port_reports_its_tolerance() {
    let rt = Loopback::new(CAT);
    rt.set_tolerance(exact_with_floor(1_000));
    rt.register_with::<Second>(exact_with_floor(2_000));
    rt.set_signal_tolerance::<FirstA>(exact_with_floor(3_000));
    let handles = rt.attach().split();
    for port in [&rt as &dyn SignalReader, &handles.reader] {
        assert_eq!(port.tolerance(NO, A), exact_with_floor(3_000));
        assert_eq!(port.tolerance(OTHER_NO, A), exact_with_floor(2_000));
        assert_eq!(port.tolerance(InterfaceNo(99), A), exact_with_floor(1_000));
    }
}

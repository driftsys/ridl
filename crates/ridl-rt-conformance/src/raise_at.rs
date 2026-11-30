//! `EventRaiseAt`: the stamp of an occurrence raised at a given time, and the
//! two rules that refuse a stamp.
//!
//! The contract is the trait's own documentation: the stamp is not later than
//! the runtime's `now`, and not earlier than the previous stamp on the same
//! event. A refusal raises nothing and draws no sequence number.
//!
//! A runtime may omit the extension, so every test here requires it of
//! `F::Runtime`, and `suite!` writes these tests only when asked for
//! `raise_at`.

use ridl_rt::port::{Clock, EventRaiseAt, EventSink, EventSource, RaiseError};
use ridl_rt::sample::{Duration, Timestamp};

use ridl_rt::contract::InterfaceNo;

use crate::{runtime, Factory, IFACE, ORD, OTHER};

/// Reads every occurrence waiting for the runtime's own source, as the stamp
/// and the sequence number of each.
fn drain<R: EventSource>(rt: &mut R) -> Vec<(Timestamp, u64)> {
    let mut found = Vec::new();
    let mut out = [0u8; 8];
    while let Some(occurrence) = rt.next(&mut out).expect("next") {
        found.push((occurrence.envelope.stamp, occurrence.envelope.seq));
    }
    found
}

/// The interface of the test that the order rule is kept per interface.
const OTHER_IFACE: InterfaceNo = InterfaceNo(2);

/// The runtime with both events subscribed, and its clock advanced by
/// 1 000 µs from wherever it started. Returns the runtime and its start time:
/// the tests raise at stamps relative to the start, so they hold for a
/// runtime whose clock starts at any value.
fn subscribed<F: Factory>() -> (F::Runtime, i64) {
    let mut rt = runtime::<F>();
    rt.subscribe(IFACE, &[ORD, OTHER]).expect("subscribe");
    rt.subscribe(OTHER_IFACE, &[ORD]).expect("subscribe");
    let start = rt.now().0;
    F::advance(&mut rt, Duration(1_000));
    assert_eq!(rt.now(), Timestamp(start + 1_000));
    (rt, start)
}

/// An occurrence raised at a given stamp is delivered with that stamp.
pub fn raise_at_delivers_the_given_stamp<F: Factory>()
where
    F::Runtime: EventRaiseAt,
{
    let (mut rt, start) = subscribed::<F>();
    rt.raise_at(IFACE, ORD, &[1], None, Timestamp(start + 400))
        .expect("raise_at");
    let stamps: Vec<_> = drain(&mut rt).into_iter().map(|(stamp, _)| stamp).collect();
    assert_eq!(stamps, vec![Timestamp(start + 400)]);
}

/// A stamp later than the runtime's `now` is refused, and nothing is raised.
pub fn a_stamp_later_than_now_is_refused<F: Factory>()
where
    F::Runtime: EventRaiseAt,
{
    let (mut rt, start) = subscribed::<F>();
    let later = Timestamp(rt.now().0 + 1);
    assert_eq!(
        rt.raise_at(IFACE, ORD, &[1], None, later),
        Err(RaiseError::InvalidStamp)
    );
    assert!(drain(&mut rt).is_empty());
}

/// A stamp earlier than the previous one on the same event is refused, and
/// the first occurrence stays the only one delivered.
pub fn a_stamp_earlier_than_the_previous_is_refused<F: Factory>()
where
    F::Runtime: EventRaiseAt,
{
    let (mut rt, start) = subscribed::<F>();
    rt.raise_at(IFACE, ORD, &[1], None, Timestamp(start + 500))
        .expect("raise_at");
    assert_eq!(
        rt.raise_at(IFACE, ORD, &[2], None, Timestamp(start + 400)),
        Err(RaiseError::InvalidStamp)
    );
    let stamps: Vec<_> = drain(&mut rt).into_iter().map(|(stamp, _)| stamp).collect();
    assert_eq!(stamps, vec![Timestamp(start + 500)]);
}

/// A stamp equal to the previous one on the same event is accepted.
pub fn an_equal_stamp_is_accepted<F: Factory>()
where
    F::Runtime: EventRaiseAt,
{
    let (mut rt, start) = subscribed::<F>();
    rt.raise_at(IFACE, ORD, &[1], None, Timestamp(start + 500))
        .expect("first");
    rt.raise_at(IFACE, ORD, &[2], None, Timestamp(start + 500))
        .expect("an equal stamp");
    let stamps: Vec<_> = drain(&mut rt).into_iter().map(|(stamp, _)| stamp).collect();
    assert_eq!(stamps, vec![Timestamp(start + 500), Timestamp(start + 500)]);

    // `raise` updates the last stamp: after one at now = start + 1 200, a
    // `raise_at` with start + 600 is earlier than the last stamp.
    F::advance(&mut rt, Duration(200));
    rt.raise(IFACE, ORD, &[3], None)
        .expect("raise at start + 1 200");
    assert_eq!(
        rt.raise_at(IFACE, ORD, &[4], None, Timestamp(start + 600)),
        Err(RaiseError::InvalidStamp)
    );
}

/// The order rule applies to one event: an earlier stamp on another event of
/// the same interface, or on the same ordinal of another interface, is
/// accepted.
pub fn the_order_rule_is_per_event<F: Factory>()
where
    F::Runtime: EventRaiseAt,
{
    let (mut rt, start) = subscribed::<F>();
    rt.raise_at(IFACE, ORD, &[1], None, Timestamp(start + 500))
        .expect("first event");
    rt.raise_at(IFACE, OTHER, &[2], None, Timestamp(start + 400))
        .expect("the other event has its own previous stamp");
    rt.raise_at(OTHER_IFACE, ORD, &[3], None, Timestamp(start + 300))
        .expect("the same ordinal of another interface has its own previous stamp");
    let stamps: Vec<_> = drain(&mut rt).into_iter().map(|(stamp, _)| stamp).collect();
    assert_eq!(
        stamps,
        vec![
            Timestamp(start + 500),
            Timestamp(start + 400),
            Timestamp(start + 300)
        ]
    );
}

/// A refused stamp draws no sequence number: the next accepted occurrence has
/// the next one.
pub fn a_refused_stamp_draws_no_sequence_number<F: Factory>()
where
    F::Runtime: EventRaiseAt,
{
    let (mut rt, start) = subscribed::<F>();
    rt.raise_at(IFACE, ORD, &[1], None, Timestamp(start + 500))
        .expect("first");
    assert_eq!(
        rt.raise_at(IFACE, ORD, &[2], None, Timestamp(start + 400)),
        Err(RaiseError::InvalidStamp)
    );
    rt.raise_at(IFACE, ORD, &[3], None, Timestamp(start + 600))
        .expect("after the refusal");
    let seqs: Vec<_> = drain(&mut rt).into_iter().map(|(_, seq)| seq).collect();
    assert_eq!(seqs, vec![1, 2]);
}

/// `raise` follows the same order rule as `raise_at`: with `now` equal to the
/// previous stamp, it is accepted.
pub fn raise_follows_the_same_rule<F: Factory>()
where
    F::Runtime: EventRaiseAt,
{
    let mut rt = runtime::<F>();
    rt.subscribe(IFACE, &[ORD]).expect("subscribe");
    let start = rt.now().0;
    F::advance(&mut rt, Duration(500));
    assert_eq!(rt.now(), Timestamp(start + 500));
    rt.raise_at(IFACE, ORD, &[1], None, Timestamp(start + 500))
        .expect("raise_at");
    rt.raise(IFACE, ORD, &[2], None).expect("raise at now");
    let stamps: Vec<_> = drain(&mut rt).into_iter().map(|(stamp, _)| stamp).collect();
    assert_eq!(stamps, vec![Timestamp(start + 500), Timestamp(start + 500)]);
}

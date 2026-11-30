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

/// The runtime with both events subscribed, and its clock at 1 000 µs.
fn subscribed_at_1000<F: Factory>() -> F::Runtime {
    let mut rt = runtime::<F>();
    rt.subscribe(IFACE, &[ORD, OTHER]).expect("subscribe");
    let start = rt.now().0;
    F::advance(&mut rt, Duration(1_000 - start));
    assert_eq!(rt.now(), Timestamp(1_000));
    rt
}

/// An occurrence raised at a given stamp is delivered with that stamp.
pub fn raise_at_delivers_the_given_stamp<F: Factory>()
where
    F::Runtime: EventRaiseAt,
{
    let mut rt = subscribed_at_1000::<F>();
    rt.raise_at(IFACE, ORD, &[1], None, Timestamp(400))
        .expect("raise_at");
    let stamps: Vec<_> = drain(&mut rt).into_iter().map(|(stamp, _)| stamp).collect();
    assert_eq!(stamps, vec![Timestamp(400)]);
}

/// A stamp later than the runtime's `now` is refused, and nothing is raised.
pub fn a_stamp_later_than_now_is_refused<F: Factory>()
where
    F::Runtime: EventRaiseAt,
{
    let mut rt = subscribed_at_1000::<F>();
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
    let mut rt = subscribed_at_1000::<F>();
    rt.raise_at(IFACE, ORD, &[1], None, Timestamp(500))
        .expect("raise_at");
    assert_eq!(
        rt.raise_at(IFACE, ORD, &[2], None, Timestamp(400)),
        Err(RaiseError::InvalidStamp)
    );
    let stamps: Vec<_> = drain(&mut rt).into_iter().map(|(stamp, _)| stamp).collect();
    assert_eq!(stamps, vec![Timestamp(500)]);
}

/// A stamp equal to the previous one on the same event is accepted.
pub fn an_equal_stamp_is_accepted<F: Factory>()
where
    F::Runtime: EventRaiseAt,
{
    let mut rt = subscribed_at_1000::<F>();
    rt.raise_at(IFACE, ORD, &[1], None, Timestamp(500))
        .expect("first");
    rt.raise_at(IFACE, ORD, &[2], None, Timestamp(500))
        .expect("an equal stamp");
    let stamps: Vec<_> = drain(&mut rt).into_iter().map(|(stamp, _)| stamp).collect();
    assert_eq!(stamps, vec![Timestamp(500), Timestamp(500)]);

    // `raise` updates the last stamp: after one at now = 700, a `raise_at`
    // with 600 is earlier than the last stamp.
    F::advance(&mut rt, Duration(200));
    rt.raise(IFACE, ORD, &[3], None).expect("raise at 700");
    assert_eq!(
        rt.raise_at(IFACE, ORD, &[4], None, Timestamp(600)),
        Err(RaiseError::InvalidStamp)
    );
}

/// The order rule applies to one event: an earlier stamp on another event is
/// accepted.
pub fn the_order_rule_is_per_event<F: Factory>()
where
    F::Runtime: EventRaiseAt,
{
    let mut rt = subscribed_at_1000::<F>();
    rt.raise_at(IFACE, ORD, &[1], None, Timestamp(500))
        .expect("first event");
    rt.raise_at(IFACE, OTHER, &[2], None, Timestamp(400))
        .expect("the other event has its own previous stamp");
    let stamps: Vec<_> = drain(&mut rt).into_iter().map(|(stamp, _)| stamp).collect();
    assert_eq!(stamps, vec![Timestamp(500), Timestamp(400)]);
}

/// A refused stamp draws no sequence number: the next accepted occurrence has
/// the next one.
pub fn a_refused_stamp_draws_no_sequence_number<F: Factory>()
where
    F::Runtime: EventRaiseAt,
{
    let mut rt = subscribed_at_1000::<F>();
    rt.raise_at(IFACE, ORD, &[1], None, Timestamp(500))
        .expect("first");
    assert_eq!(
        rt.raise_at(IFACE, ORD, &[2], None, Timestamp(400)),
        Err(RaiseError::InvalidStamp)
    );
    rt.raise_at(IFACE, ORD, &[3], None, Timestamp(600))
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
    F::advance(&mut rt, Duration(500 - start));
    assert_eq!(rt.now(), Timestamp(500));
    rt.raise_at(IFACE, ORD, &[1], None, Timestamp(500))
        .expect("raise_at");
    rt.raise(IFACE, ORD, &[2], None).expect("raise at now");
    let stamps: Vec<_> = drain(&mut rt).into_iter().map(|(stamp, _)| stamp).collect();
    assert_eq!(stamps, vec![Timestamp(500), Timestamp(500)]);
}

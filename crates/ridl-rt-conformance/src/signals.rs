//! Signals: staging, the invalid state, the envelope, and a short buffer
//! (`SignalWriter` and `SignalReader`).

use ridl_rt::port::{Clock, ReadError, SignalReader, SignalWriter, WriteError};
use ridl_rt::sample::{Cause, Duration, Provenance};

use crate::{later, runtime, Factory, IFACE, ORD, OTHER, OTHER_IFACE};

/// A committed value reads back, live.
pub fn a_signal_publish_and_read_round_trips<F: Factory>() {
    let mut rt = runtime::<F>();
    rt.set(IFACE, ORD, &[42]).expect("set staged");
    rt.commit();

    let mut out = [0u8; 8];
    let raw = rt.read(IFACE, ORD, &mut out).expect("read");
    assert_eq!(raw.provenance, Provenance::Live);
    assert_eq!(&out[..raw.len], &[42]);
}

/// Before its first publication a signal reads as `Init`, copies nothing, and
/// carries sequence number 0, stamped when the channel was created (ADR-0021
/// decision 5). The consumer's binding supplies the init value (ridl §4.4).
///
/// The suite cannot observe the creation time: a factory may move the clock
/// between the creation of the channels and the return of the runtime. So the
/// stamp is only required to be no later than the clock reading taken after
/// [`Factory::runtime`] returns, not equal to it.
pub fn a_signal_with_no_publication_reads_as_init_and_copies_nothing<F: Factory>() {
    let rt = runtime::<F>();
    let start = rt.now();
    let mut out = [0u8; 8];
    let raw = rt.read(IFACE, ORD, &mut out).expect("read");
    assert_eq!(raw.provenance, Provenance::Init);
    assert_eq!(raw.len, 0);
    assert_eq!(raw.envelope.seq, 0);
    assert!(
        raw.envelope.stamp <= start,
        "the channel was created at {:?}, after the start {start:?}",
        raw.envelope.stamp
    );
}

/// Staging is private to the writer until `commit`.
pub fn a_staged_value_is_not_visible_until_commit<F: Factory>() {
    let mut rt = runtime::<F>();
    rt.set(IFACE, ORD, &[7]).expect("set staged");

    let mut out = [0u8; 8];
    assert_eq!(
        rt.read(IFACE, ORD, &mut out).expect("read").provenance,
        Provenance::Init,
        "staging is private to the writer until commit"
    );

    rt.commit();
    assert_eq!(
        rt.read(IFACE, ORD, &mut out).expect("read").provenance,
        Provenance::Live
    );
}

/// `commit_interface` publishes the changes staged under its interface and
/// leaves the changes staged under another interface staged, so a later
/// `commit` publishes them. A runtime that keeps the default body of
/// `commit_interface`, which calls `commit`, does not conform and fails this
/// test.
pub fn a_commit_of_one_interface_leaves_another_interface_staged<F: Factory>() {
    let mut rt = runtime::<F>();
    rt.set(IFACE, ORD, &[1]).expect("set staged");
    rt.set(OTHER_IFACE, ORD, &[2]).expect("set staged");
    rt.commit_interface(IFACE);

    let mut out = [0u8; 8];
    let published = rt.read(IFACE, ORD, &mut out).expect("read");
    assert_eq!(published.provenance, Provenance::Live);
    assert_eq!(&out[..published.len], &[1]);
    assert_eq!(
        rt.read(OTHER_IFACE, ORD, &mut out)
            .expect("read")
            .provenance,
        Provenance::Init,
        "a commit of one interface leaves another interface staged"
    );

    rt.commit();
    let rest = rt.read(OTHER_IFACE, ORD, &mut out).expect("read");
    assert_eq!(rest.provenance, Provenance::Live);
    assert_eq!(&out[..rest.len], &[2]);
}

/// A commit of one interface leaves an invalidation staged under another
/// interface staged, so a later `commit` publishes it.
pub fn a_commit_of_one_interface_leaves_an_invalidation_of_another_staged<F: Factory>() {
    let mut rt = runtime::<F>();
    rt.set(OTHER_IFACE, ORD, &[2]).expect("set staged");
    rt.commit();
    rt.invalidate(OTHER_IFACE, ORD).expect("invalidate staged");
    rt.set(IFACE, ORD, &[1]).expect("set staged");
    rt.commit_interface(IFACE);

    let mut out = [0u8; 8];
    assert_eq!(
        rt.read(OTHER_IFACE, ORD, &mut out)
            .expect("read")
            .provenance,
        Provenance::Live,
        "a commit of one interface does not publish an invalidation of another"
    );

    rt.commit();
    assert!(matches!(
        rt.read(OTHER_IFACE, ORD, &mut out)
            .expect("read")
            .provenance,
        Provenance::Invalid(_)
    ));
}

/// `commit_interface` and `commit` number one channel from one counter: a
/// channel published by `commit`, then by `commit_interface`, then by `commit`
/// carries sequence number 3.
pub fn a_commit_of_one_interface_continues_the_channel_sequence_number<F: Factory>() {
    let mut rt = runtime::<F>();
    rt.set(IFACE, ORD, &[1]).expect("set staged");
    rt.commit();
    rt.set(IFACE, ORD, &[2]).expect("set staged");
    rt.commit_interface(IFACE);

    let mut out = [0u8; 8];
    assert_eq!(
        rt.read(IFACE, ORD, &mut out).expect("read").envelope.seq,
        2,
        "commit_interface continues the sequence that commit started"
    );

    rt.set(IFACE, ORD, &[3]).expect("set staged");
    rt.commit();
    assert_eq!(
        rt.read(IFACE, ORD, &mut out).expect("read").envelope.seq,
        3,
        "commit continues the sequence that commit_interface advanced"
    );
}

/// `commit_interface` stamps every signal it publishes under one interface
/// with one time, read from the runtime's clock at the commit.
pub fn a_commit_of_one_interface_publishes_its_signals_under_one_timestamp<F: Factory>() {
    let mut rt = runtime::<F>();
    let start = rt.now();
    rt.set(IFACE, ORD, &[1]).expect("set staged");
    rt.set(IFACE, OTHER, &[2]).expect("set staged");
    rt.set(OTHER_IFACE, ORD, &[3]).expect("set staged");
    // The clock moves after the values are staged, so a stamp read at the
    // staging would differ from the stamp of the commit.
    F::advance(&mut rt, Duration(500));
    rt.commit_interface(IFACE);

    let mut out = [0u8; 8];
    let first = rt.read(IFACE, ORD, &mut out).expect("read");
    let second = rt.read(IFACE, OTHER, &mut out).expect("read");
    assert_eq!(first.envelope.stamp, later(start, 500));
    assert_eq!(
        first.envelope.stamp, second.envelope.stamp,
        "one commit_interface stamps every signal it publishes with one time"
    );
}

/// One commit stamps every signal it publishes with one time, read from the
/// runtime's clock.
pub fn one_commit_publishes_every_staged_signal_under_one_timestamp<F: Factory>() {
    let mut rt = runtime::<F>();
    let start = rt.now();
    rt.set(IFACE, ORD, &[1]).expect("set");
    rt.set(IFACE, OTHER, &[2]).expect("set");
    // The clock moves after the values are staged, so a stamp read at the
    // staging would differ from the stamp of the commit.
    F::advance(&mut rt, Duration(500));
    rt.commit();

    let mut out = [0u8; 8];
    let first = rt.read(IFACE, ORD, &mut out).expect("read");
    let second = rt.read(IFACE, OTHER, &mut out).expect("read");
    assert_eq!(first.envelope.stamp, later(start, 500));
    assert_eq!(
        first.envelope.stamp, second.envelope.stamp,
        "one commit stamps every signal it publishes with one time"
    );
}

/// A signal's sequence number counts the publications of that channel, not
/// the commits of the writer or the publications of its interface.
pub fn a_channel_sequence_number_counts_that_channel_publications<F: Factory>() {
    let mut rt = runtime::<F>();
    // Three commits publish `ORD`, and only the middle one also publishes
    // `OTHER`. A counter kept per writer, per commit or per interface numbers
    // `OTHER` 2, 3 or 4 rather than 1.
    for value in 1..=3u8 {
        rt.set(IFACE, ORD, &[value]).expect("set");
        if value == 2 {
            rt.set(IFACE, OTHER, &[value]).expect("set");
        }
        rt.commit();
    }

    let mut out = [0u8; 8];
    // The first publication is seq 1, because seq 0 is the envelope of a
    // channel with no publication (ADR-0021 decision 5).
    assert_eq!(rt.read(IFACE, ORD, &mut out).expect("read").envelope.seq, 3);
    assert_eq!(
        rt.read(IFACE, OTHER, &mut out).expect("read").envelope.seq,
        1,
        "the other channel has had one publication"
    );

    // A fourth commit publishes only `OTHER`. A counter that advances every
    // known channel on every commit, including the commits that leave the
    // channel alone, numbers this publication 3.
    rt.set(IFACE, OTHER, &[4]).expect("set");
    rt.commit();
    assert_eq!(rt.read(IFACE, ORD, &mut out).expect("read").envelope.seq, 3);
    assert_eq!(
        rt.read(IFACE, OTHER, &mut out).expect("read").envelope.seq,
        2,
        "the other channel has had two publications"
    );
}

/// `invalidate` publishes the invalid state with the declared cause and keeps
/// the last good value (ridl §4.5); a later `set` clears it.
pub fn invalidate_keeps_the_last_good_value_and_reports_the_declared_cause<F: Factory>() {
    let mut rt = runtime::<F>();
    rt.set(IFACE, ORD, &[9]).expect("set");
    rt.commit();
    rt.invalidate(IFACE, ORD).expect("invalidate staged");
    rt.commit();

    let mut out = [0u8; 8];
    let raw = rt.read(IFACE, ORD, &mut out).expect("read");
    assert_eq!(raw.provenance, Provenance::Invalid(Cause::Declared));
    assert_eq!(
        &out[..raw.len],
        &[9],
        "the invalid state keeps the last good value (ridl 4.5)"
    );

    rt.set(IFACE, ORD, &[10]).expect("set");
    rt.commit();
    let raw = rt.read(IFACE, ORD, &mut out).expect("read");
    assert_eq!(
        raw.provenance,
        Provenance::Live,
        "a set clears the invalid state"
    );
}

/// `touch` re-affirms the current value at the new time, as a publication of
/// the channel, without a new value.
pub fn touch_republishes_the_current_value_without_changing_it<F: Factory>() {
    let mut rt = runtime::<F>();
    let start = rt.now();
    rt.set(IFACE, ORD, &[4]).expect("set");
    rt.commit();
    F::advance(&mut rt, Duration(100));
    rt.touch(IFACE, ORD).expect("touch staged");
    rt.commit();

    let mut out = [0u8; 8];
    let raw = rt.read(IFACE, ORD, &mut out).expect("read");
    assert_eq!(&out[..raw.len], &[4], "touch carries no new value");
    assert_eq!(
        raw.envelope.stamp,
        later(start, 100),
        "touch re-affirms at the new time"
    );
    assert_eq!(raw.envelope.seq, 2, "touch is a publication of the channel");
}

/// `touch` re-affirms the current value. A `set` already staged is itself a
/// publication, so a touch after it adds nothing — and must not replace it,
/// which would discard the value this writer staged.
pub fn a_touch_does_not_discard_a_value_staged_before_it<F: Factory>() {
    let mut rt = runtime::<F>();
    rt.set(IFACE, ORD, &[7]).expect("set");
    rt.touch(IFACE, ORD).expect("touch");
    rt.commit();

    let mut out = [0u8; 8];
    let raw = rt.read(IFACE, ORD, &mut out).expect("read");
    assert_eq!(raw.provenance, Provenance::Live);
    assert_eq!(&out[..raw.len], &[7]);
}

/// The same rule for an `invalidate` staged before the touch.
pub fn a_touch_does_not_discard_an_invalidation_staged_before_it<F: Factory>() {
    let mut rt = runtime::<F>();
    rt.set(IFACE, ORD, &[1]).expect("set");
    rt.commit();
    rt.invalidate(IFACE, ORD).expect("invalidate");
    rt.touch(IFACE, ORD).expect("touch");
    rt.commit();

    let mut out = [0u8; 8];
    let raw = rt.read(IFACE, ORD, &mut out).expect("read");
    assert_eq!(raw.provenance, Provenance::Invalid(Cause::Declared));
    assert_eq!(&out[..raw.len], &[1]);
}

/// The other direction: a `set` is a newer decision about the channel than a
/// touch already staged, so it replaces it.
pub fn a_set_after_a_touch_replaces_it<F: Factory>() {
    let mut rt = runtime::<F>();
    rt.set(IFACE, ORD, &[1]).expect("set");
    rt.commit();
    rt.touch(IFACE, ORD).expect("touch");
    rt.set(IFACE, ORD, &[2]).expect("set");
    rt.commit();

    let mut out = [0u8; 8];
    let raw = rt.read(IFACE, ORD, &mut out).expect("read");
    assert_eq!(&out[..raw.len], &[2]);
}

/// A re-affirmation of nothing is nothing. Publishing here would put a
/// zero-length value on the channel as `Live`, which a consumer's binding
/// reads as a corrupt payload rather than as the init value it should see.
///
/// That such a commit also advances no generation is
/// [`a_commit_of_only_touches_on_unpublished_channels_changes_no_generation`](crate::scannable::a_commit_of_only_touches_on_unpublished_channels_changes_no_generation),
/// in the tests of the extension that has a generation.
pub fn touch_on_a_channel_with_no_publication_publishes_nothing<F: Factory>() {
    let mut rt = runtime::<F>();
    rt.touch(IFACE, ORD).expect("touch staged");
    rt.commit();

    let mut out = [0u8; 8];
    assert_eq!(
        rt.read(IFACE, ORD, &mut out).expect("read").provenance,
        Provenance::Init
    );
}

/// A read into a buffer shorter than the value reports the size it needs and
/// consumes nothing.
pub fn a_short_buffer_reports_what_the_read_needs_and_consumes_nothing<F: Factory>() {
    let mut rt = runtime::<F>();
    rt.set(IFACE, ORD, &[1, 2, 3, 4]).expect("set");
    rt.commit();

    let mut short = [0u8; 2];
    assert_eq!(
        rt.read(IFACE, ORD, &mut short),
        Err(ReadError::Short { needed: 4 })
    );

    let mut out = [0u8; 8];
    assert_eq!(rt.read(IFACE, ORD, &mut out).expect("read").len, 4);
}

/// A value longer than the signal's limit is refused with the limit, and
/// nothing is staged. The suite attaches to a catalog with no descriptor, so
/// the limit is the default ceiling of a signal, 3,840 bytes (ADR-0030
/// decision 16); a value of exactly that length is accepted.
pub fn a_value_longer_than_the_signal_limit_is_refused_and_not_staged<F: Factory>() {
    let mut rt = runtime::<F>();
    assert_eq!(
        rt.set(IFACE, ORD, &[0u8; 3_841]),
        Err(WriteError::TooLarge { cap: 3_840 }),
        "one byte above the default ceiling of a signal is refused"
    );
    rt.commit();

    let mut out = [0u8; 8];
    assert_eq!(
        rt.read(IFACE, ORD, &mut out).expect("read").provenance,
        Provenance::Init,
        "the refused value was not staged"
    );

    rt.set(IFACE, ORD, &[0u8; 3_840])
        .expect("a value of exactly the default ceiling is accepted");
}

fn reject_ff(bytes: &[u8]) -> Result<(), ridl_rt::sample::Detection> {
    if bytes.first() == Some(&0xFF) {
        Err(ridl_rt::sample::Detection::InvalidValue(
            ridl_rt::payload::Violation {
                type_name: Some("Conformance"),
                rule: ridl_rt::payload::Rule::Range,
            },
        ))
    } else {
        Ok(())
    }
}

/// A rejected publication keeps the good bytes and takes the rejected envelope;
/// a later good publication clears the detection.
pub fn a_payload_that_fails_its_check_keeps_the_last_good_value<F: Factory>() {
    let mut rt = runtime::<F>();
    rt.check_with(IFACE, ORD, reject_ff);
    rt.set(IFACE, ORD, &[7]).expect("set");
    rt.commit();
    rt.set(IFACE, ORD, &[0xFF]).expect("set");
    rt.commit();
    let mut out = [0u8; 8];
    let raw = rt.read(IFACE, ORD, &mut out).expect("read");
    assert_eq!(
        raw.provenance,
        Provenance::Invalid(Cause::Detected(reject_ff(&[0xFF]).unwrap_err()))
    );
    assert_eq!(&out[..raw.len], &[7]);
    assert_eq!(raw.envelope.seq, 2);
    rt.set(IFACE, ORD, &[8]).expect("set");
    rt.commit();
    let raw = rt.read(IFACE, ORD, &mut out).expect("read");
    assert_eq!(raw.provenance, Provenance::Live);
    assert_eq!(&out[..raw.len], &[8]);
}

/// A rejected first publication has no value to copy.
pub fn a_payload_that_fails_its_check_before_any_good_value_copies_nothing<F: Factory>() {
    let mut rt = runtime::<F>();
    rt.check_with(IFACE, ORD, reject_ff);
    rt.set(IFACE, ORD, &[0xFF]).expect("set");
    rt.commit();
    let mut out = [0u8; 8];
    let raw = rt.read(IFACE, ORD, &mut out).expect("read");
    assert_eq!(
        raw.provenance,
        Provenance::Invalid(Cause::Detected(reject_ff(&[0xFF]).unwrap_err()))
    );
    assert_eq!(raw.len, 0);
    assert_eq!(raw.envelope.seq, 1);
}

/// Registering checks a held Live value without publishing a new envelope.
pub fn a_check_registered_over_a_held_value_checks_it<F: Factory>() {
    let mut rt = runtime::<F>();
    rt.set(IFACE, ORD, &[0xFF]).expect("set");
    rt.commit();
    rt.check_with(IFACE, ORD, reject_ff);
    let mut out = [0u8; 8];
    let raw = rt.read(IFACE, ORD, &mut out).expect("read");
    assert_eq!(
        raw.provenance,
        Provenance::Invalid(Cause::Detected(reject_ff(&[0xFF]).unwrap_err()))
    );
    assert_eq!(raw.len, 0);
    assert_eq!(raw.envelope.seq, 1);
}

/// A touch keeps both the last good bytes and the detection.
pub fn a_touch_after_a_failed_check_keeps_the_detection<F: Factory>() {
    let mut rt = runtime::<F>();
    rt.check_with(IFACE, ORD, reject_ff);
    rt.set(IFACE, ORD, &[7]).expect("set");
    rt.commit();
    rt.set(IFACE, ORD, &[0xFF]).expect("set");
    rt.commit();
    rt.touch(IFACE, ORD).expect("touch");
    rt.commit();
    let mut out = [0u8; 8];
    let raw = rt.read(IFACE, ORD, &mut out).expect("read");
    assert_eq!(
        raw.provenance,
        Provenance::Invalid(Cause::Detected(reject_ff(&[0xFF]).unwrap_err()))
    );
    assert_eq!(&out[..raw.len], &[7]);
    assert_eq!(raw.envelope.seq, 3);
}

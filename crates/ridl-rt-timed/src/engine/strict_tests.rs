//! Timelines of strict periodic signals on a fake clock.

use alloc::vec;
use alloc::vec::Vec;

use ridl_rt::contract::Ordinal;
use ridl_rt::port::WriteError;

use super::*;
use crate::options::TimingOptions;
use crate::plan::{MemberPlan, Micros};

fn ms(n: u64) -> Micros {
    Micros(n * 1_000)
}

const A: Ordinal = Ordinal(1);

fn core_of(period_ms: u64) -> Core {
    Core::new(
        vec![(
            A,
            MemberPlan::Strict {
                period: ms(period_ms),
            },
        )],
        &TimingOptions::default(),
    )
}

fn set(value: &str) -> Vec<(Ordinal, Write)> {
    vec![(A, Write::Set(value.as_bytes().to_vec()))]
}

fn sent(value: &str) -> Send {
    Send::Set(A, value.as_bytes().to_vec())
}

fn commit(core: &mut Core, at_ms: u64, writes: Vec<(Ordinal, Write)>) -> Vec<Send> {
    core.on_commit(Staged(writes), ms(at_ms)).0
}

fn due(core: &mut Core, at_ms: u64) -> Vec<Send> {
    core.due(ms(at_ms)).0
}

#[test]
fn first_write_sent_in_commit_is_t0() {
    let mut core = core_of(100);
    assert_eq!(commit(&mut core, 37, set("a")), [sent("a")]);
    assert_eq!(core.next_deadline(), Some(ms(137)));
}

#[test]
fn invalidate_can_be_first() {
    let mut core = core_of(100);
    assert_eq!(
        commit(&mut core, 10, vec![(A, Write::Invalidate)]),
        [Send::Invalidate(A)]
    );
    assert_eq!(core.next_deadline(), Some(ms(110)));
}

#[test]
fn unchanged_tick_touches() {
    let mut core = core_of(100);
    commit(&mut core, 37, set("a"));
    assert_eq!(due(&mut core, 136), []);
    assert_eq!(due(&mut core, 137), [Send::Touch(A)]);
}

#[test]
fn changed_tick_sets_latest() {
    let mut core = core_of(100);
    commit(&mut core, 37, set("a"));
    assert_eq!(commit(&mut core, 50, set("b")), []);
    assert_eq!(commit(&mut core, 90, set("c")), []);
    assert!(core.has_pending());
    assert_eq!(due(&mut core, 137), [sent("c")]);
    assert_eq!(due(&mut core, 237), [Send::Touch(A)]);
}

#[test]
fn ticks_anchored() {
    let mut core = core_of(100);
    commit(&mut core, 37, set("a"));
    assert_eq!(due(&mut core, 140), [Send::Touch(A)]);
    assert_eq!(core.next_deadline(), Some(ms(237)));
}

#[test]
fn late_tick_within_half_sent() {
    let mut core = core_of(100);
    commit(&mut core, 37, set("a"));
    due(&mut core, 137);
    assert_eq!(due(&mut core, 250), [Send::Touch(A)]);
    assert_eq!(core.next_deadline(), Some(ms(337)));
}

#[test]
fn late_tick_sent_when_spacing_allows() {
    let mut core = core_of(100);
    commit(&mut core, 37, set("a"));
    assert_eq!(due(&mut core, 300), [Send::Touch(A)]);
    assert_eq!(core.next_deadline(), Some(ms(337)));
    assert_eq!(due(&mut core, 337), []);
    assert_eq!(core.next_deadline(), Some(ms(437)));
    assert_eq!(due(&mut core, 437), [Send::Touch(A)]);
}

#[test]
fn constant_lateness_still_sends() {
    let mut core = Core::new(
        vec![(A, MemberPlan::Strict { period: ms(1) })],
        &TimingOptions::default(),
    );
    core.on_commit(Staged(set("a")), Micros(0));
    core.on_commit(Staged(set("b")), Micros(100));
    let mut times = Vec::new();
    for n in 1..=100u64 {
        let now = Micros(n * 1_000 + 700);
        if !core.due(now).0.is_empty() {
            times.push(now.0);
        }
    }
    assert_eq!(times.len(), 100);
    assert!(times.windows(2).all(|w| w[1] - w[0] >= 500));
    assert!(!core.has_pending());
}

#[test]
fn first_send_refused_sets_no_t0() {
    let mut core = core_of(100);
    assert_eq!(commit(&mut core, 10, set("a")), [sent("a")]);
    core.on_send_failed(A, DeferredError::Write(WriteError::Detached), ms(10));
    assert_eq!(core.next_deadline(), None);
    assert_eq!(commit(&mut core, 40, set("b")), [sent("b")]);
    assert_eq!(core.next_deadline(), Some(ms(140)));
}

#[test]
fn no_send_before_first_write() {
    let mut core = core_of(100);
    assert_eq!(core.next_deadline(), None);
    assert_eq!(due(&mut core, 500), []);
    assert!(!core.has_pending());
}

#[test]
fn shutdown_sends_unsent_value() {
    let mut core = core_of(100);
    commit(&mut core, 0, set("a"));
    assert!(!core.has_pending());
    commit(&mut core, 20, set("b"));
    assert!(core.has_pending());
    assert_eq!(due(&mut core, 100), [sent("b")]);
    assert!(!core.has_pending());
}

#[test]
fn refused_tick_send_does_not_count_for_spacing() {
    let mut core = core_of(100);
    commit(&mut core, 0, set("a"));
    assert_eq!(due(&mut core, 170), [Send::Touch(A)]);
    core.on_send_failed(A, DeferredError::Write(WriteError::Detached), ms(170));
    assert_eq!(commit(&mut core, 180, set("b")), []);
    assert_eq!(due(&mut core, 200), [sent("b")]);
}

#[test]
fn odd_period_spacing_rounds_up() {
    let mut core = Core::new(
        vec![(
            A,
            MemberPlan::Strict {
                period: Micros(1_001),
            },
        )],
        &TimingOptions::default(),
    );
    core.on_commit(Staged(set("a")), Micros(0));
    // The tick at 1001 is served late, at 1502; the tick at 2002 is 500 us
    // after that send, below X/2 = 500.5 us, so it sends nothing.
    assert_eq!(core.due(Micros(1_502)).0, [Send::Touch(A)]);
    assert_eq!(core.due(Micros(2_002)).0, []);
    assert_eq!(core.next_deadline(), Some(Micros(3_003)));
}

/// A value that is committed before a tick that the X/2 spacing rule skips
/// stays for the next tick: the skipped tick sends nothing and takes nothing.
#[test]
fn value_committed_before_a_skipped_tick_goes_at_the_next_tick() {
    let mut core = core_of(100);
    commit(&mut core, 0, set("a"));
    // The timer is late: the tick at 100 ms is served at 199 ms.
    assert_eq!(due(&mut core, 199), [Send::Touch(A)]);
    assert_eq!(commit(&mut core, 199, set("b")), []);
    assert_eq!(core.next_deadline(), Some(ms(200)));
    // 1 ms after the last send is below X/2: the tick at 200 ms sends nothing.
    assert_eq!(due(&mut core, 200), []);
    assert!(core.has_pending(), "the newest value is still held");
    assert_eq!(due(&mut core, 300), [sent("b")]);
}

/// An interval of exactly X/2 is allowed.
#[test]
fn interval_of_exactly_half_a_period_is_sent() {
    let mut core = core_of(100);
    commit(&mut core, 0, set("a"));
    assert_eq!(due(&mut core, 150), [Send::Touch(A)]);
    commit(&mut core, 160, set("b"));
    assert_eq!(due(&mut core, 200), [sent("b")]);
}

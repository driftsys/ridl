//! Timelines of range signals on a fake clock.

use alloc::vec;
use alloc::vec::Vec;

use ridl_rt::contract::Ordinal;

use super::*;
use crate::options::TimingOptions;
use crate::plan::{MemberPlan, Micros};

fn ms(n: u64) -> Micros {
    Micros(n * 1_000)
}

fn range(min: Option<u64>, max: Option<u64>, margin: u64) -> MemberPlan {
    MemberPlan::Range {
        min: min.map(ms),
        max: max.map(ms),
        margin: ms(margin),
    }
}

fn core_of(plans: Vec<MemberPlan>) -> Core {
    let plan = plans
        .into_iter()
        .enumerate()
        .map(|(i, p)| (Ordinal(i as u32 + 1), p))
        .collect();
    Core::new(plan, &TimingOptions::default())
}

const A: Ordinal = Ordinal(1);
const B: Ordinal = Ordinal(2);

fn set(ordinal: Ordinal, value: &str) -> (Ordinal, Write) {
    (ordinal, Write::Set(value.as_bytes().to_vec()))
}

fn sent(ordinal: Ordinal, value: &str) -> Send {
    Send::Set(ordinal, value.as_bytes().to_vec())
}

fn commit(core: &mut Core, at_ms: u64, writes: Vec<(Ordinal, Write)>) -> Vec<Send> {
    core.on_commit(Staged(writes), ms(at_ms)).0
}

fn due(core: &mut Core, at_ms: u64) -> Vec<Send> {
    core.due(ms(at_ms)).0
}

/// `@[100ms..1s]` with the default margin of 100 ms.
fn standard() -> Core {
    core_of(vec![range(Some(100), Some(1_000), 100)])
}

#[test]
fn leading_edge_sent_in_commit() {
    let mut core = standard();
    assert_eq!(commit(&mut core, 0, vec![set(A, "a")]), [sent(A, "a")]);
}

#[test]
fn trailing_edge_keeps_newest() {
    let mut core = standard();
    assert_eq!(commit(&mut core, 0, vec![set(A, "a")]), [sent(A, "a")]);
    assert_eq!(core.next_deadline(), Some(ms(900)));
    assert_eq!(commit(&mut core, 30, vec![set(A, "b")]), []);
    assert_eq!(core.next_deadline(), Some(ms(100)));
    assert_eq!(commit(&mut core, 60, vec![set(A, "c")]), []);
    assert!(core.has_pending());
    assert_eq!(due(&mut core, 100), [sent(A, "c")]);
    assert!(!core.has_pending());
}

#[test]
fn write_after_quiet_is_immediate() {
    let mut core = standard();
    commit(&mut core, 0, vec![set(A, "a")]);
    commit(&mut core, 30, vec![set(A, "b")]);
    commit(&mut core, 60, vec![set(A, "c")]);
    due(&mut core, 100);
    assert_eq!(commit(&mut core, 270, vec![set(A, "d")]), [sent(A, "d")]);
}

#[test]
fn refresh_is_touch_at_max_minus_margin() {
    let mut core = standard();
    commit(&mut core, 0, vec![set(A, "a")]);
    assert_eq!(core.next_deadline(), Some(ms(900)));
    assert_eq!(due(&mut core, 900), [Send::Touch(A)]);
    assert_eq!(core.next_deadline(), Some(ms(1_800)));
}

#[test]
fn refresh_waits_for_window() {
    let mut core = core_of(vec![range(Some(950), Some(1_000), 100)]);
    commit(&mut core, 0, vec![set(A, "a")]);
    assert_eq!(core.next_deadline(), Some(ms(950)));
    assert_eq!(due(&mut core, 900), []);
    assert_eq!(due(&mut core, 950), [Send::Touch(A)]);
}

#[test]
fn held_value_is_the_refresh() {
    let mut core = core_of(vec![range(Some(950), Some(1_000), 100)]);
    commit(&mut core, 0, vec![set(A, "a")]);
    assert_eq!(commit(&mut core, 500, vec![set(A, "b")]), []);
    assert_eq!(due(&mut core, 950), [sent(A, "b")]);
    // The held send restarted the countdown: no touch follows at once.
    assert_eq!(due(&mut core, 951), []);
}

#[test]
fn touch_in_held_keeps_held() {
    let mut core = standard();
    commit(&mut core, 0, vec![set(A, "a")]);
    commit(&mut core, 30, vec![set(A, "b")]);
    assert_eq!(commit(&mut core, 50, vec![(A, Write::Touch)]), []);
    assert_eq!(due(&mut core, 100), [sent(A, "b")]);
}

#[test]
fn touch_in_window_marks_refresh() {
    let mut core = standard();
    commit(&mut core, 0, vec![set(A, "a")]);
    assert_eq!(commit(&mut core, 50, vec![(A, Write::Touch)]), []);
    assert_eq!(core.next_deadline(), Some(ms(100)));
    assert_eq!(due(&mut core, 100), [Send::Touch(A)]);
}

#[test]
fn touch_when_idle_is_a_refresh_now() {
    let mut core = standard();
    commit(&mut core, 0, vec![set(A, "a")]);
    assert_eq!(
        commit(&mut core, 300, vec![(A, Write::Touch)]),
        [Send::Touch(A)]
    );
    assert_eq!(core.next_deadline(), Some(ms(1_200)));
}

#[test]
fn touch_before_first_write_ignored() {
    let mut core = standard();
    assert_eq!(commit(&mut core, 0, vec![(A, Write::Touch)]), []);
    assert_eq!(core.next_deadline(), None);
}

#[test]
fn invalidate_is_a_write() {
    let mut core = standard();
    commit(&mut core, 0, vec![set(A, "a")]);
    assert_eq!(commit(&mut core, 30, vec![(A, Write::Invalidate)]), []);
    assert_eq!(due(&mut core, 100), [Send::Invalidate(A)]);
    assert_eq!(
        commit(&mut core, 300, vec![(A, Write::Invalidate)]),
        [Send::Invalidate(A)]
    );
}

#[test]
fn last_write_of_an_ordinal_wins_in_one_commit() {
    let mut core = standard();
    assert_eq!(
        commit(&mut core, 0, vec![set(A, "a"), set(A, "b")]),
        [sent(A, "b")]
    );
}

#[test]
fn equal_values_count() {
    let mut core = standard();
    commit(&mut core, 0, vec![set(A, "a")]);
    assert_eq!(commit(&mut core, 30, vec![set(A, "a")]), []);
    assert_eq!(due(&mut core, 100), [sent(A, "a")]);
}

#[test]
fn never_written_sends_nothing() {
    let mut core = standard();
    assert_eq!(core.next_deadline(), None);
    assert_eq!(due(&mut core, 5_000), []);
    assert!(!core.has_pending());
}

#[test]
fn refresh_drift_over_100_periods() {
    let mut core = core_of(vec![range(None, Some(1_000), 100)]);
    commit(&mut core, 0, vec![set(A, "a")]);
    let mut last = 0;
    for _ in 0..100 {
        let deadline = core.next_deadline().expect("a refresh is pending").0 / 1_000;
        let now = deadline + 2;
        assert_eq!(due(&mut core, now), [Send::Touch(A)]);
        assert!(now - last <= 1_000, "gap {} ms", now - last);
        last = now;
    }
}

#[test]
fn early_refresh_batches() {
    let mut core = core_of(vec![
        range(None, Some(1_000), 100),
        range(None, Some(1_000), 100),
    ]);
    commit(&mut core, 0, vec![set(A, "a")]);
    commit(&mut core, 50, vec![set(B, "b")]);
    assert_eq!(core.next_deadline(), Some(ms(900)));
    assert_eq!(due(&mut core, 900), [Send::Touch(A), Send::Touch(B)]);
    assert_eq!(core.next_deadline(), Some(ms(1_800)));
    assert_eq!(due(&mut core, 1_800), [Send::Touch(A), Send::Touch(B)]);
}

#[test]
fn early_refresh_never_inside_a_window() {
    let mut core = core_of(vec![
        range(None, Some(1_000), 100),
        range(Some(950), Some(1_000), 100),
    ]);
    commit(&mut core, 0, vec![set(A, "a")]);
    commit(&mut core, 0, vec![set(B, "b")]);
    // B is at 900 ms inside its 950 ms window; only A refreshes.
    assert_eq!(due(&mut core, 900), [Send::Touch(A)]);
}

#[test]
fn early_refresh_lower_bound() {
    // A strict signal at 1 ms wakes the timer every millisecond.
    let mut core = core_of(vec![
        range(None, Some(20), 10),
        MemberPlan::Strict { period: ms(1) },
    ]);
    let mut times = vec![0];
    commit(&mut core, 0, vec![set(A, "a")]);
    commit(&mut core, 0, vec![set(B, "b")]);
    while let Some(next) = core.next_deadline() {
        if next >= ms(1_000) {
            break;
        }
        let now = next.0 / 1_000;
        if due(&mut core, now).contains(&Send::Touch(A)) {
            times.push(now);
        }
    }
    assert!(times.len() <= 200, "{} publications", times.len());
    assert!(
        times.windows(2).all(|w| w[1] - w[0] >= 5),
        "two publications closer than 5 ms: {times:?}"
    );
    assert!(times.len() > 100, "the refresh still runs");
}

#[test]
fn notification_wake_sends_no_early_refresh() {
    let mut core = core_of(vec![
        range(None, Some(1_000), 100),
        range(None, Some(1_000), 100),
    ]);
    commit(&mut core, 0, vec![set(A, "a")]);
    // 50 ms before A's refresh deadline of 900 ms.
    assert_eq!(commit(&mut core, 850, vec![set(B, "b")]), [sent(B, "b")]);
}

#[test]
fn batching_estimate() {
    const SIGNALS: u64 = 200;
    let mut core = core_of(
        (0..SIGNALS)
            .map(|_| range(None, Some(1_000), 100))
            .collect(),
    );
    let mut next_write = 0;
    let mut calls = [0u32; 10];
    loop {
        let write_at = (next_write < SIGNALS).then_some(next_write * 5);
        let deadline = core.next_deadline().map(|d| d.0 / 1_000);
        let now = match (write_at, deadline) {
            (Some(w), Some(d)) if w <= d => w,
            (Some(w), None) => w,
            (_, Some(d)) => d,
            (None, None) => break,
        };
        if now >= 10_000 {
            break;
        }
        if write_at == Some(now) {
            let ordinal = Ordinal(next_write as u32 + 1);
            commit(&mut core, now, vec![set(ordinal, "v")]);
            next_write += 1;
        } else {
            due(&mut core, now);
            calls[(now / 1_000) as usize] += 1;
        }
    }
    for (second, count) in calls.iter().enumerate().skip(2) {
        assert!(*count <= 12, "{count} due calls in second {second}");
    }
}

#[test]
fn refused_first_write_opens_no_window_and_no_refresh() {
    let mut core = standard();
    assert_eq!(commit(&mut core, 0, vec![set(A, "a")]), [sent(A, "a")]);
    core.on_send_failed(
        A,
        DeferredError::Write(ridl_rt::port::WriteError::NotOwner),
        ms(0),
    );
    assert_eq!(core.next_deadline(), None, "no value, no refresh");
    assert_eq!(commit(&mut core, 10, vec![set(A, "b")]), [sent(A, "b")]);
}

#[test]
fn refused_later_write_keeps_the_earlier_window_and_refresh_countdown() {
    let mut core = standard();
    commit(&mut core, 0, vec![set(A, "a")]);
    due(&mut core, 100);
    commit(&mut core, 200, vec![set(A, "b")]);
    core.on_send_failed(
        A,
        DeferredError::Write(ridl_rt::port::WriteError::NotOwner),
        ms(200),
    );
    // The refresh of the published value keeps its time: 900 ms after the
    // publication at 0 ms.
    assert_eq!(core.next_deadline(), Some(ms(900)));
    // No window: the next write goes at once.
    assert_eq!(commit(&mut core, 210, vec![set(A, "c")]), [sent(A, "c")]);
}

/// A refused value restores the mark of a `touch` that arrived inside the
/// window, so the refresh that the touch asked for is still due.
#[test]
fn refused_value_keeps_the_mark_of_an_earlier_touch() {
    let mut core = standard();
    commit(&mut core, 0, vec![set(A, "a")]);
    assert_eq!(commit(&mut core, 50, vec![(A, Write::Touch)]), []);
    assert_eq!(core.next_deadline(), Some(ms(100)), "the touch is marked");
    // The window has ended, but no wake-up ran: the value goes at once.
    assert_eq!(commit(&mut core, 120, vec![set(A, "b")]), [sent(A, "b")]);
    core.on_send_failed(A, refused(), ms(120));
    assert_eq!(core.next_deadline(), Some(ms(100)), "the mark is back");
    assert_eq!(due(&mut core, 100), [Send::Touch(A)]);
}

fn refused() -> DeferredError {
    DeferredError::Write(ridl_rt::port::WriteError::NotOwner)
}

/// A refused value publishes nothing, so the refresh of the last published
/// value keeps its time: 900 ms for a publication at 0 on `@[100ms..1s]`.
#[test]
fn refused_value_does_not_postpone_the_refresh() {
    let mut core = standard();
    assert_eq!(commit(&mut core, 0, vec![set(A, "a")]), [sent(A, "a")]);
    assert_eq!(commit(&mut core, 800, vec![set(A, "b")]), [sent(A, "b")]);
    core.on_send_failed(A, refused(), ms(800));
    assert_eq!(core.next_deadline(), Some(ms(900)));
    assert_eq!(due(&mut core, 900), [Send::Touch(A)]);
}

/// A refused marked refresh is not retried at once: the next attempt waits for
/// the next refresh time.
#[test]
fn refused_marked_refresh_is_not_retried_at_once() {
    let mut core = standard();
    commit(&mut core, 0, vec![set(A, "a")]);
    assert_eq!(commit(&mut core, 50, vec![(A, Write::Touch)]), []);
    assert_eq!(due(&mut core, 100), [Send::Touch(A)]);
    core.on_send_failed(A, refused(), ms(100));
    assert_eq!(due(&mut core, 100), []);
    assert!(core.next_deadline().is_none_or(|d| d > ms(100)));
}

/// The owner's rule for a refused refresh: it is handled like a refused set.
/// It opens no `min` window, and the next attempt comes `max - margin` after
/// the refusal, which is 900 ms later on `@[100ms..1s]` with a margin of
/// 100 ms.
#[test]
fn refused_refresh_next_deadline() {
    let mut core = standard();
    commit(&mut core, 0, vec![set(A, "a")]);
    assert_eq!(due(&mut core, 900), [Send::Touch(A)]);
    core.on_send_failed(A, refused(), ms(900));
    assert_eq!(core.next_deadline(), Some(ms(1_800)));
    assert_eq!(due(&mut core, 1_699), [], "not before the early window");
    // No window: a write just after the refusal is sent at once.
    assert_eq!(commit(&mut core, 901, vec![set(A, "b")]), [sent(A, "b")]);
}

#[test]
fn refused_refresh_counted_and_kept() {
    let mut core = standard();
    commit(&mut core, 0, vec![set(A, "a")]);
    assert_eq!(due(&mut core, 900), [Send::Touch(A)]);
    core.on_send_failed(A, refused(), ms(900));
    assert_eq!(core.report().send_failed, vec![(A, 1)]);
    assert_eq!(core.take_error(A), Some(refused()));
    assert_eq!(core.take_error(A), None, "returned once");
}

/// A refused trailing value is not kept: the next send is a refresh, at the
/// refresh time of the last published value.
#[test]
fn refused_trailing_then_touch() {
    let mut core = standard();
    commit(&mut core, 0, vec![set(A, "a")]);
    commit(&mut core, 30, vec![set(A, "b")]);
    assert_eq!(due(&mut core, 100), [sent(A, "b")]);
    core.on_send_failed(A, refused(), ms(100));
    assert!(!core.has_pending());
    assert_eq!(core.next_deadline(), Some(ms(900)));
    assert_eq!(due(&mut core, 900), [Send::Touch(A)]);
}

/// `max - margin` (500 ms) is shorter than `min` (800 ms). After two refused
/// sends the next deadline is still in the future, so the timer does not
/// loop.
#[test]
fn refused_refresh_min_beyond() {
    let mut core = core_of(vec![range(Some(800), Some(600), 100)]);
    commit(&mut core, 0, vec![set(A, "a")]);
    commit(&mut core, 100, vec![set(A, "b")]);
    assert_eq!(due(&mut core, 800), [sent(A, "b")]);
    core.on_send_failed(A, refused(), ms(800));
    assert_eq!(due(&mut core, 800), [Send::Touch(A)]);
    core.on_send_failed(A, refused(), ms(800));
    assert_eq!(core.next_deadline(), Some(ms(1_300)));
    assert_eq!(due(&mut core, 800), []);
}

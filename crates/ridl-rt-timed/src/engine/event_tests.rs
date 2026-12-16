//! Timelines of events on a fake clock.

use alloc::vec;
use alloc::vec::Vec;
use core::time::Duration;

use ridl_rt::contract::{Kind, Member, Timing, TimingMode};
use ridl_rt::error::Contract;
use ridl_rt::port::RaiseError;
use ridl_rt::sample::Duration as Us;
use ridl_rt::trace::TraceContext;

use super::*;
use crate::error::TimedWarning;
use crate::options::TimingOptions;
use crate::plan::{build_plan, MemberPlan, Micros};

fn ms(n: u64) -> Micros {
    Micros(n * 1_000)
}

const A: Ordinal = Ordinal(1);

/// An event `@[min..ttl]` with the margin the default options give it.
fn core_with(min: Option<u64>, ttl: Option<u64>, margin: u64, opts: &TimingOptions) -> Core {
    Core::new(
        vec![(
            A,
            MemberPlan::Event {
                min: min.map(ms),
                ttl: ttl.map(ms),
                margin: ms(margin),
                floor: opts.margin_floor,
            },
        )],
        opts,
    )
}

/// `@[50ms..500ms]`, whose margin is 50 ms.
fn core_50_500() -> Core {
    core_with(Some(50), Some(500), 50, &TimingOptions::default())
}

fn raise(core: &mut Core, at_ms: u64, tag: u8) -> Result<Admit, RaiseError> {
    core.on_raise(A, &[tag], None, Timestamp(0), ms(at_ms))
}

fn due(core: &mut Core, at_ms: u64) -> Vec<Send> {
    core.due(ms(at_ms)).0
}

fn sent(tag: u8) -> Send {
    Send::Raise(A, vec![tag], None, Timestamp(0))
}

fn count(counts: &[(Ordinal, usize)]) -> usize {
    counts.iter().find(|(o, _)| *o == A).map_or(0, |(_, n)| *n)
}

#[test]
fn raise_immediate_when_no_window_and_empty() {
    let mut core = core_50_500();
    assert_eq!(raise(&mut core, 0, 1), Ok(Admit::SendNow));
    assert!(!core.has_pending());
}

#[test]
fn burst_of_11() {
    let mut core = core_50_500();
    assert_eq!(raise(&mut core, 0, 0), Ok(Admit::SendNow));
    for tag in 1..=9 {
        assert_eq!(raise(&mut core, 0, tag), Ok(Admit::Queued));
    }
    assert_eq!(raise(&mut core, 0, 10), Err(RaiseError::Busy));
    assert_eq!(count(&core.report().refused), 1);
    assert_eq!(due(&mut core, 49), []);
    for tag in 1..=9u8 {
        assert_eq!(core.next_deadline(), Some(ms(u64::from(tag) * 50)));
        assert_eq!(due(&mut core, u64::from(tag) * 50), [sent(tag)]);
    }
    assert!(!core.has_pending());
    assert_eq!(core.next_deadline(), None);
}

#[test]
fn raise_never_overtakes_queue() {
    let mut core = core_50_500();
    assert_eq!(raise(&mut core, 0, 0), Ok(Admit::SendNow));
    assert_eq!(raise(&mut core, 10, 1), Ok(Admit::Queued));
    // The window ended at 50 ms, the timer has not run yet.
    let now = Micros(50_500);
    assert_eq!(
        core.on_raise(A, &[2], None, Timestamp(0), now),
        Ok(Admit::Queued)
    );
    assert_eq!(due(&mut core, 50), [sent(1)]);
}

#[test]
fn admission_uses_projected_time() {
    let mut core = core_50_500();
    assert_eq!(raise(&mut core, 0, 0), Ok(Admit::SendNow));
    for tag in 1..=9 {
        assert_eq!(raise(&mut core, 0, tag), Ok(Admit::Queued));
    }
    // The timer has not run and is late: the head would go at 300 ms, place
    // `n` at 300 + 50 n ms, and the limit is 300 + 450 = 750 ms. Place 9 is
    // admitted, place 10 is not.
    assert_eq!(raise(&mut core, 300, 10), Ok(Admit::Queued));
    assert_eq!(raise(&mut core, 300, 11), Err(RaiseError::Busy));
}

#[test]
fn admission_projects_from_now_when_the_timer_is_late() {
    let mut core = core_50_500();
    assert_eq!(raise(&mut core, 0, 0), Ok(Admit::SendNow));
    assert_eq!(raise(&mut core, 0, 1), Ok(Admit::Queued));
    // The timer is idle until 300 ms. The head goes at 300 ms, so place `n`
    // goes at 300 + 50 n ms: places 1 to 9 meet the limit of 750 ms.
    for tag in 2..=10 {
        assert_eq!(raise(&mut core, 300, tag), Ok(Admit::Queued), "tag {tag}");
    }
    assert_eq!(raise(&mut core, 300, 11), Err(RaiseError::Busy));
    // Every admitted occurrence is delivered before its TTL.
    let mut at = 300;
    for tag in 1..=10u8 {
        assert_eq!(due(&mut core, at), [sent(tag)], "tag {tag}");
        at += 50;
    }
    assert_eq!(count(&core.report().ttl_dropped), 0);
}

#[test]
fn no_room_for_a_member_that_is_not_an_event() {
    assert!(!core_50_500().room_freed(Ordinal(9)));
}

#[test]
fn max_queue_caps_no_ttl_event() {
    let opts = TimingOptions::default().max_queue(3);
    let mut core = core_with(Some(10), None, 0, &opts);
    assert_eq!(raise(&mut core, 0, 0), Ok(Admit::SendNow));
    for tag in 1..=3 {
        assert_eq!(raise(&mut core, 0, tag), Ok(Admit::Queued));
        assert_eq!(core.room_freed(A), tag < 3);
    }
    assert_eq!(raise(&mut core, 0, 4), Err(RaiseError::Busy));
    assert_eq!(due(&mut core, 10), [sent(1)]);
    assert!(core.room_freed(A));
}

#[test]
fn no_min_goes_straight() {
    let mut core = core_with(None, Some(500), 50, &TimingOptions::default());
    for tag in 0..5 {
        assert_eq!(raise(&mut core, 0, tag), Ok(Admit::SendNow));
    }
    assert!(!core.has_pending());
    assert_eq!(core.next_deadline(), None);
}

#[test]
fn ttl_drop_at_send() {
    let mut core = core_50_500();
    assert_eq!(raise(&mut core, 0, 0), Ok(Admit::SendNow));
    assert_eq!(raise(&mut core, 0, 1), Ok(Admit::Queued));
    assert_eq!(raise(&mut core, 0, 2), Ok(Admit::Queued));
    assert_eq!(raise(&mut core, 400, 3), Ok(Admit::Queued));
    // The timer is 550 ms late: two occurrences waited longer than 500 ms.
    assert_eq!(due(&mut core, 600), [sent(3)]);
    assert_eq!(count(&core.report().ttl_dropped), 2);
    assert!(!core.has_pending());
}

#[test]
fn ttl_boundary_is_inclusive() {
    let mut core = core_50_500();
    assert_eq!(raise(&mut core, 0, 0), Ok(Admit::SendNow));
    assert_eq!(raise(&mut core, 0, 1), Ok(Admit::Queued));
    // Waited exactly 500 ms: not longer than `max`.
    assert_eq!(due(&mut core, 500), [sent(1)]);
    assert_eq!(count(&core.report().ttl_dropped), 0);
}

#[test]
fn trace_context_kept() {
    let mut core = core_50_500();
    let trace = TraceContext {
        trace_id: [7; 16],
        span_id: [9; 8],
        flags: 1,
    };
    assert_eq!(raise(&mut core, 0, 0), Ok(Admit::SendNow));
    assert_eq!(
        core.on_raise(A, &[1], Some(trace), Timestamp(0), ms(1)),
        Ok(Admit::Queued)
    );
    assert_eq!(
        due(&mut core, 50),
        [Send::Raise(A, vec![1], Some(trace), Timestamp(0))]
    );
}

#[test]
fn inner_busy_retries_in_order() {
    let mut core = core_50_500();
    assert_eq!(raise(&mut core, 0, 0), Ok(Admit::SendNow));
    assert_eq!(raise(&mut core, 0, 1), Ok(Admit::Queued));
    let first = due(&mut core, 50);
    assert_eq!(first, [sent(1)]);
    core.on_inner_busy(A, first[0].clone(), ms(50));
    assert_eq!(raise(&mut core, 51, 2), Ok(Admit::Queued));
    assert_eq!(due(&mut core, 59), []);
    assert_eq!(core.next_deadline(), Some(ms(60)));
    assert_eq!(due(&mut core, 60), [sent(1)]);
    assert_eq!(due(&mut core, 110), [sent(2)]);
}

#[test]
fn busy_retry_bounded_by_min() {
    // `@[1ms..10ms]`: margin 5 ms, retry after min(10 ms, 1 ms) = 1 ms.
    let mut core = core_with(Some(1), Some(10), 5, &TimingOptions::default());
    assert_eq!(raise(&mut core, 0, 0), Ok(Admit::SendNow));
    assert_eq!(raise(&mut core, 0, 1), Ok(Admit::Queued));
    let first = due(&mut core, 1);
    assert_eq!(first, [sent(1)]);
    core.on_inner_busy(A, first[0].clone(), ms(1));
    assert_eq!(core.next_deadline(), Some(ms(2)));
    assert_eq!(due(&mut core, 2), [sent(1)]);
    assert_eq!(count(&core.report().ttl_dropped), 0);
}

#[test]
fn busy_retry_floor_zero_waits_1ms() {
    let opts = TimingOptions::default().margin_floor(Duration::ZERO);
    let mut core = core_with(Some(50), Some(500), 50, &opts);
    assert_eq!(raise(&mut core, 0, 0), Ok(Admit::SendNow));
    core.on_inner_busy(A, sent(0), ms(0));
    assert_eq!(core.next_deadline(), Some(ms(1)));
    assert_eq!(due(&mut core, 0), []);
    assert_eq!(due(&mut core, 1), [sent(0)]);
}

#[test]
fn inner_busy_keeps_the_original_ttl_start() {
    let mut core = core_50_500();
    assert_eq!(raise(&mut core, 0, 0), Ok(Admit::SendNow));
    assert_eq!(raise(&mut core, 0, 1), Ok(Admit::Queued));
    let first = due(&mut core, 50);
    core.on_inner_busy(A, first[0].clone(), ms(50));
    // Raised at 0 ms, so it is expired at 501 ms whatever the retries did.
    assert_eq!(due(&mut core, 501), []);
    assert_eq!(count(&core.report().ttl_dropped), 1);
}

#[test]
fn admits_zero_when_max_minus_margin_below_min() {
    // `@[100ms..100ms]`: margin 10 ms, 90 ms is below `min`.
    let mut core = core_with(Some(100), Some(100), 10, &TimingOptions::default());
    assert_eq!(raise(&mut core, 0, 0), Ok(Admit::SendNow));
    assert_eq!(raise(&mut core, 5, 1), Err(RaiseError::Busy));
    assert!(!core.has_pending());
}

#[test]
fn build_warns_when_max_minus_margin_below_min() {
    let member = Member {
        ordinal: A,
        kind: Kind::Event,
        name: "e",
        timing: Some(Timing {
            mode: TimingMode::Range,
            min: Some(Us(100_000)),
            max: Some(Us(100_000)),
        }),
        payloads: &[],
        streams: &[],
    };
    let (_, warnings) = build_plan(&[member], &TimingOptions::default(), &[]).unwrap();
    assert_eq!(warnings, [TimedWarning::MinBeyondRefresh { ordinal: A }]);
}

#[test]
fn drain_limit_drops_no_ttl() {
    let mut core = core_with(Some(10), None, 0, &TimingOptions::default());
    assert_eq!(raise(&mut core, 0, 1), Ok(Admit::SendNow));
    core.on_inner_busy(A, sent(1), ms(0));
    core.begin_drain(ms(0));
    let mut steps = 0;
    while let Some(deadline) = core.next_deadline() {
        steps += 1;
        assert!(steps < 1_000, "the drain does not end");
        for send in core.due(deadline).0 {
            core.on_inner_busy(A, send, deadline);
        }
    }
    assert_eq!(count(&core.report().drain_dropped), 1);
    assert!(!core.has_pending());
}

/// The drain limit bounds persistent refusals by the inner port. An event
/// that the inner port never refused waits for its turn, however long the
/// `min` window is.
#[test]
fn drain_limit_spares_an_event_the_inner_port_never_refused() {
    let opts = TimingOptions::default().drain_limit(Duration::from_secs(1));
    let mut core = core_with(Some(10_000), None, 0, &opts);
    assert_eq!(raise(&mut core, 0, 0), Ok(Admit::SendNow));
    assert_eq!(raise(&mut core, 0, 1), Ok(Admit::Queued));
    core.begin_drain(ms(100));
    assert_eq!(core.next_deadline(), Some(ms(10_000)));
    assert_eq!(due(&mut core, 1_100), []);
    assert_eq!(count(&core.report().drain_dropped), 0);
    assert!(core.has_pending());
    assert_eq!(due(&mut core, 10_000), [sent(1)]);
}

/// The limit counts from the later of the start of the drain and the first
/// refusal of the run of refusals.
#[test]
fn drain_limit_counts_from_the_first_refusal() {
    let opts = TimingOptions::default().drain_limit(Duration::from_secs(1));
    let mut core = core_with(Some(10), None, 0, &opts);
    assert_eq!(raise(&mut core, 0, 1), Ok(Admit::SendNow));
    core.begin_drain(ms(0));
    core.on_inner_busy(A, sent(1), ms(500));
    assert_eq!(core.next_deadline(), Some(ms(510)));
    assert_eq!(due(&mut core, 1_400), [sent(1)]);
    core.on_inner_busy(A, sent(1), ms(1_400));
    assert_eq!(count(&core.report().drain_dropped), 0);
    assert_eq!(due(&mut core, 1_499), [sent(1)]);
    core.on_inner_busy(A, sent(1), ms(1_499));
    assert_eq!(count(&core.report().drain_dropped), 0);
    assert_eq!(due(&mut core, 1_500), []);
    assert_eq!(count(&core.report().drain_dropped), 1);
}

/// The limit counts from the start of the drain when the drain starts after
/// the first refusal.
#[test]
fn drain_limit_counts_from_the_start_of_the_drain_when_that_is_later() {
    let opts = TimingOptions::default().drain_limit(Duration::from_secs(1));
    let mut core = core_with(Some(10), None, 0, &opts);
    assert_eq!(raise(&mut core, 0, 1), Ok(Admit::SendNow));
    core.on_inner_busy(A, sent(1), ms(0));
    core.begin_drain(ms(800));
    assert_eq!(
        due(&mut core, 1_500),
        [sent(1)],
        "1 s after 0 ms has passed"
    );
    core.on_inner_busy(A, sent(1), ms(1_500));
    assert_eq!(due(&mut core, 1_799), [sent(1)]);
    core.on_inner_busy(A, sent(1), ms(1_799));
    assert_eq!(count(&core.report().drain_dropped), 0);
    assert_eq!(due(&mut core, 1_800), []);
    assert_eq!(count(&core.report().drain_dropped), 1);
}

/// An accepted send ends a run of refusals, so the limit counts again from
/// the next refusal.
#[test]
fn an_accepted_send_ends_the_run_of_refusals() {
    let opts = TimingOptions::default().drain_limit(Duration::from_secs(1));
    let mut core = core_with(Some(10), None, 0, &opts);
    assert_eq!(raise(&mut core, 0, 1), Ok(Admit::SendNow));
    assert_eq!(raise(&mut core, 0, 2), Ok(Admit::Queued));
    assert_eq!(raise(&mut core, 0, 3), Ok(Admit::Queued));
    core.begin_drain(ms(0));
    assert_eq!(due(&mut core, 10), [sent(2)]);
    core.on_inner_busy(A, sent(2), ms(10));
    assert_eq!(due(&mut core, 20), [sent(2)]);
    core.on_inner_sent(A);
    assert_eq!(due(&mut core, 600), [sent(3)]);
    core.on_inner_busy(A, sent(3), ms(600));
    // The first run began at 10 ms and the second began at 600 ms.
    assert_eq!(due(&mut core, 1_200), [sent(3)]);
    assert_eq!(count(&core.report().drain_dropped), 0);
}

/// `admit_after` is the time at which the projected send time of a new
/// occurrence fits the admission budget of 450 ms.
#[test]
fn admit_after_is_the_time_the_projection_fits_the_budget() {
    let mut core = core_50_500();
    assert_eq!(raise(&mut core, 0, 0), Ok(Admit::SendNow));
    for tag in 1..=9 {
        assert_eq!(raise(&mut core, 1, tag), Ok(Admit::Queued));
    }
    assert_eq!(raise(&mut core, 1, 10), Err(RaiseError::Busy));
    // Nine queued occurrences project the next send at 50 + 450 = 500 ms, which
    // is the budget from 50 ms on.
    assert_eq!(core.admit_after(A, ms(1)), Some(ms(50)));
    assert_eq!(core.admit_after(A, ms(60)), None, "already admissible");
    assert_eq!(core.admit_after(Ordinal(9), ms(1)), None, "not an event");
}

#[test]
fn drain_keeps_ttl_events_to_their_ttl() {
    let mut core = core_50_500();
    assert_eq!(raise(&mut core, 0, 0), Ok(Admit::SendNow));
    assert_eq!(raise(&mut core, 0, 1), Ok(Admit::Queued));
    core.begin_drain(ms(0));
    assert_eq!(core.next_deadline(), Some(ms(50)));
    assert_eq!(due(&mut core, 50), [sent(1)]);
    assert_eq!(count(&core.report().drain_dropped), 0);
}

#[test]
fn failed_send_opens_no_window_and_first_error_is_kept() {
    let mut core = core_50_500();
    assert_eq!(raise(&mut core, 0, 0), Ok(Admit::SendNow));
    core.on_send_failed(A, DeferredError::Raise(RaiseError::NotOwner), ms(0));
    assert_eq!(raise(&mut core, 1, 1), Ok(Admit::SendNow));
    core.on_send_failed(A, DeferredError::Raise(RaiseError::Detached), ms(1));
    assert_eq!(
        core.take_error(A),
        Some(DeferredError::Raise(RaiseError::NotOwner))
    );
    assert_eq!(core.take_error(A), None);
    assert_eq!(count(&core.report().send_failed), 2);
}

#[test]
fn raise_on_a_member_that_is_not_an_event_is_refused() {
    let mut core = core_50_500();
    assert_eq!(
        core.on_raise(Ordinal(9), &[1], None, Timestamp(0), ms(0)),
        Err(RaiseError::Contract(Contract::UnknownInteraction))
    );
}

#[test]
fn refused_immediate_raise_opens_no_window_and_queues_nothing() {
    let mut core = core_50_500();
    assert_eq!(raise(&mut core, 0, 1), Ok(Admit::SendNow));
    core.on_raise_refused(A);
    // No window applies and nothing is queued: the next raise is sent at once.
    assert_eq!(raise(&mut core, 0, 2), Ok(Admit::SendNow));
    assert!(core.take_error(A).is_none(), "the caller got the refusal");
    assert_eq!(count(&core.report().send_failed), 0);
}

/// An event `@[4ms..7ms]` with a margin of 2 ms and a member floor of 3 ms
/// under options with a floor of 10 ms: the retry after `Busy` waits 3 ms, not
/// 4 ms.
#[test]
fn busy_retry_uses_the_floor_of_the_member() {
    let opts = TimingOptions::default();
    let mut core = Core::new(
        vec![(
            A,
            MemberPlan::Event {
                min: Some(ms(4)),
                ttl: Some(ms(7)),
                margin: ms(2),
                floor: ms(3),
            },
        )],
        &opts,
    );
    assert_eq!(raise(&mut core, 0, 0), Ok(Admit::SendNow));
    core.on_inner_busy(A, sent(0), ms(0));
    assert_eq!(core.next_deadline(), Some(ms(3)));
    assert_eq!(due(&mut core, 3), [sent(0)]);
    assert_eq!(count(&core.report().ttl_dropped), 0);
}

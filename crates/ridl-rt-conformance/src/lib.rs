//! `ridl-rt-conformance` — the port contract tests, generic over a runtime.
//!
//! Each public function in this crate's modules is one test of what
//! [`ridl_rt::port`](https://docs.rs/ridl-rt) states a runtime does behind a
//! port. The functions are generic over a [`Factory`], the one thing a runtime
//! crate writes to run them: how to build a runtime, how to get a second
//! handle of three port roles on it, the size of its call table
//! ([`Factory::SLOTS`]), two required hooks the port traits do not offer, and
//! one optional item with a default ([`Factory::expiry_allowance`]). The
//! functions of the `identity` module are generic over
//! [`identity::IdentityFactory`] instead. A
//! runtime runs the whole suite from its own test suite with the [`suite!`]
//! macro, which writes one `#[test]` per function:
//!
//! ```ignore
//! struct MyFactory;
//!
//! impl ridl_rt_conformance::Factory for MyFactory {
//!     // ...
//! }
//!
//! // Every test of the ports every runtime presents, and those of the seven
//! // extension flags named here; `trace` is the flag of a runtime that
//! // carries the trace context. The `identity` and `identity_debug` flags
//! // need `IdentityFactory` as well (see the `identity` module).
//! ridl_rt_conformance::suite!(MyFactory; scannable, coherent, signal_wake, wakeable, trace, streams, claim_forget);
//! ```
//!
//! `ridl-loopback` is the first runtime to run it
//! (`crates/ridl-loopback/tests/conformance.rs`). The tests came from that
//! crate's `tests/ports.rs` (driftsys/ridl#514), which keeps
//! the tests only the loopback can express, each listed with its reason in
//! that file's module documentation.
//!
//! The opt-in `identity` flag uses [`identity::IdentityFactory`] and the packaged
//! deployment fixture instead of the base factory's descriptor-free runtime.
//! It checks the grants of a positive instance, and that an instance attached
//! twice receives through one attachment what it sends through the other.
//! `identity_debug` adds twin exclusion, reservation lifetime and listener
//! permissions; enable this crate's `debug` feature to select it. Both flags
//! leave the original [`Factory`] hooks unchanged.
//!
//! The opt-in `claim_forget` flag checks the provided claim-forget methods of
//! `StreamHandler` for runtimes that override both. It has the same port bounds
//! as `streams` and adds no factory hook. A runtime using the methods' defaults
//! omits this flag and retains its existing stream tests.
//!
//! # What the suite leaves out
//!
//! This is the one list of what the suite does not test. A runtime that
//! wants one of these pinned keeps its own test of it;
//! `crates/ridl-loopback/tests/ports.rs` names the loopback's tests and the
//! reason each one stays, which is an item of this list or a choice that is
//! the loopback's alone.
//!
//! - **What the port contract leaves to a runtime.** Where the clock starts,
//!   what [`Factory::advance`] does with a negative duration, and which error
//!   the fault of [`Factory::fail_next_settle`] reports beyond not being
//!   `UnknownClaim`.
//! - **The exact creation stamp of a signal with no publication.** The suite
//!   cannot observe when a runtime created its channels, so it only requires
//!   the stamp to be no later than the clock reading taken after
//!   [`Factory::runtime`] returns. A runtime that stamps an earlier time
//!   passes.
//! - **A participant's own messages without the `identity` flag.** The rule
//!   that a participant is not excluded from what it sends, over two separate
//!   port values of one attached instance, is tested in the `identity` group,
//!   because only [`identity::IdentityFactory`] can attach an instance twice.
//!   A runtime that omits the flag tests that itself.
//! - **A handler that has served nothing.** [`Handler::serve`] starts
//!   presentation at the members listed, and every handler in the suite calls
//!   it before it takes a claim. `ridl-loopback` deviates from that on
//!   purpose and presents every call to such a handler, because the generated
//!   `dispatch` never calls `serve`, so the suite has no test of the case.
//! - **An outcome settled between the deadline and the allowance.** A handler
//!   that settles a call after its deadline and before the runtime's
//!   [`Factory::expiry_allowance`] is not tested, because that needs a runtime
//!   whose allowance is greater than zero.
//! - **Two event sinks on one event channel.** An event channel has one
//!   provider (ridl §5). A runtime may refuse the second sink or, as
//!   `ridl-loopback` does, not police the misuse.
//! - **`FixedReader`.** How a `fixed` is provisioned into a runtime is the
//!   runtime's own API, not a port, and what an unprovisioned `fixed` reads
//!   as is not fixed by the port contract.
//! - **A member's limit other than the default ceiling of its kind.** The
//!   suite attaches to a catalog with no descriptor, so it pins the default
//!   ceiling of each kind (ADR-0030 decision 16), which every sending port
//!   refuses a longer payload against with `TooLarge { cap }`. How a runtime
//!   learns the limit a `[limits.interaction]` entry gives a member, a
//!   descriptor's limit column or its own API (`Loopback::set_limit`), is the
//!   runtime's.
//! - **Descriptor details beyond identity grants and listener permissions**:
//!   an unknown
//!   ordinal, an unowned member, a freshness of `Fresh` or `Stale` measured
//!   against a staleness bound. The suite attaches to a catalog with no
//!   descriptor in the base tests, and a runtime with none reports
//!   `Freshness::Unbounded`.
//! - **A stream number beyond the first two stream parameters, and the size
//!   of a stream's window.** The suite attaches to a catalog with no
//!   descriptor, so a runtime under test holds no table of members. Such a
//!   runtime must accept `REPLY_STREAM` on a query, and `StreamNo(1)` and
//!   `StreamNo(2)` on any call; a stream number beyond those is not tested,
//!   and neither is what a runtime with a member table answers for a stream
//!   its member does not declare. A test
//!   that needs a full window pushes until a push answers 0, at most 1,024
//!   times, and a runtime whose window does not fill in that many pushes
//!   skips the part of the test that needs it.
//! - **The threading model.** ADR-0021 decision 12 holds a runtime whose
//!   handles are used from more than one thread to `Send` and `Sync` bounds,
//!   and a single-threaded runtime to neither, so no test here moves a handle
//!   to another thread. The one test that runs on a thread of its own,
//!   `wakeable::every_wake_runs_with_the_runtime_lock_released`, builds its
//!   runtime on that thread.
//! - **A wake the contract allows but does not require.** A runtime may wake
//!   a waiter spuriously, for a change that is not its key's, so a test
//!   asserts that a change leaves a waker unwoken only where the contract
//!   rules the wake out: a refresh, which wakes nothing, a waker already woken or
//!   displaced, which the contract clears, and, for `SignalWake`, a change that
//!   is staged and not committed, and a waker that was cancelled. For `Wakeable`, whether a
//!   registration whose key already holds is woken at once is the runtime's too: the task
//!   reads the port after it registers, and finds the change either way. The
//!   claim-forget extension requires and tests an immediate wake for forgotten
//!   or unknown claims. Also left untested is
//!   what a runtime does with a registration under a kind of key its handle
//!   does not observe, or under a correlation that names no call in flight;
//!   the port contract does not say, and the suite does not test either. The
//!   tests assume a change made through a port is visible, and its waker
//!   woken, before that port call returns, on the thread that made it.
//! - **Which serving handlers a call wakes.** Each source subscribed to an
//!   occurrence is woken by it; a call is presented to one handler, and the
//!   suite asserts only that a handler serving the member is woken.
//! - **What a forget does to a call no handler has claimed.** A runtime may
//!   withdraw it, as `ridl-loopback` does, or hold it until it is presented
//!   and settled, because a transport that has already sent a request cannot
//!   recall it. The suite accepts either, and asserts only that the call's
//!   slot is back once it is withdrawn or settled. It does not assert when a
//!   forgotten call that a handler has claimed gives its slot back, only
//!   that it is back once the call is settled.
//! - **The drop of a base-port handle.** The identity extension checks
//!   reservation release; the base suite does not drop a handle to observe the
//!   effect: what becomes of a dropped handler's claims or a dropped
//!   caller's calls, and of their waiters, is not tested here.
//! - **A runtime's own API beyond the factory**, such as how it hands out all
//!   of its role handles at once (`Loopback::split`) or reports a handler's
//!   served set (`HandlerHandle::served`).

use ridl_rt::contract::{CatalogHash, CatalogRef, InterfaceNo, Ordinal};
use ridl_rt::port::{
    Attached, Caller, Changed, Clock, Correlation, EventSink, EventSource, Handler, RawSample,
    SignalReader, SignalWriter,
};
use ridl_rt::sample::{Duration, Envelope, Freshness, Provenance, Timestamp};

pub mod attached;
pub mod calls;
pub mod clock;
pub mod coherent;
pub mod events;
pub mod raise_at;
pub mod scannable;
pub mod signal_wake;
pub mod signals;
pub mod streams;
pub mod wakeable;

/// What the suite needs from a runtime beyond its port traits.
///
/// A runtime crate implements this on a type of its own test crate — a unit
/// struct is enough — because the orphan rule forbids implementing it on the
/// runtime's own type from a test crate outside the runtime. Every method is
/// an associated function: the factory holds no state, and every runtime it
/// builds is independent of every other.
pub trait Factory {
    /// The runtime the suite drives: one value implementing every port trait
    /// the suite calls. Under ADR-0021 decision 12 that is an aggregate
    /// handle, one the runtime offers or one its test crate writes over the
    /// role handles.
    ///
    /// The extensions — the three signal extensions, `Wakeable`, and the two
    /// stream extensions — are not in this bound, because a runtime may omit
    /// them; the tests of each
    /// ask for it where they need it, on this type and on the role handles
    /// below.
    type Runtime: Attached
        + Clock
        + SignalReader
        + SignalWriter
        + EventSource
        + EventSink
        + Caller
        + Handler;

    /// A second event source on a runtime, with its own subscriptions and its
    /// own queue.
    type Source: EventSource;

    /// A second caller on a runtime, with its own sequence counter.
    type Caller: Caller;

    /// A second handler on a runtime, with its own served set and its own
    /// claims.
    type Handler: Handler;

    /// The number of calls a runtime holds at once: the size of its call
    /// table. It counts the calls sent through the runtime and through every
    /// caller [`caller`](Factory::caller) makes on it, because the table is
    /// the runtime's and not a caller's. A call holds its slot from its send
    /// until it is reclaimed by [`Caller::forget`], at once for a settled
    /// call and at the settlement for a call in flight (ADR-0021 decision
    /// 15). A call with a stream parameter that its provider is not done with
    /// keeps its slot after the forget, until the provider is done with it or
    /// its handler is gone, as `ridl_rt::port::StreamHandler` states. A send
    /// with every slot held is refused with
    /// [`SendError::Busy`](ridl_rt::port::SendError::Busy). At least 1.
    ///
    /// The tests fill the table by sending this many calls, so a runtime
    /// whose bound is large runs them more slowly, and one with no bound
    /// cannot run them.
    const SLOTS: usize;

    /// A new runtime attached to `catalog`, with nothing published, raised or
    /// sent.
    ///
    /// Its clock moves only when [`advance`](Factory::advance) moves it: it
    /// never reads wall-clock time. Where it starts is the runtime's choice.
    fn runtime(catalog: CatalogRef) -> Self::Runtime;

    /// A new event source on `runtime`, attached to the same catalog. An
    /// occurrence raised through `runtime` reaches it once it subscribes.
    fn source(runtime: &Self::Runtime) -> Self::Source;

    /// A new caller on `runtime`, attached to the same catalog. Its calls are
    /// presented to the handlers of `runtime`.
    fn caller(runtime: &Self::Runtime) -> Self::Caller;

    /// A new handler on `runtime`, attached to the same catalog. It is
    /// presented the calls to the members it serves.
    fn handler(runtime: &Self::Runtime) -> Self::Handler;

    /// Advances the clock of `runtime` by `by`, which the suite never passes
    /// negative. After it, [`Clock::now`] reads exactly `by` later than
    /// before.
    fn advance(runtime: &mut Self::Runtime, by: Duration);

    /// Makes the next [`Handler::settle`] through `runtime` of a claim
    /// `runtime` holds fail, with an error other than
    /// [`SettleError::UnknownClaim`](ridl_rt::port::SettleError::UnknownClaim),
    /// and record no outcome. A `settle` of a claim `runtime` does not hold
    /// still fails with `UnknownClaim`, and does not spend the fault. The
    /// fault is injected once: the settlement after the failed one succeeds.
    fn fail_next_settle(runtime: &mut Self::Runtime);

    /// The time after a call's deadline by which the runtime has settled a
    /// sent call that got no outcome, once the deadline was given to
    /// [`Caller::expire_at`]. It is zero for a runtime that expires a call
    /// exactly after its deadline, and `None` when the runtime does not settle
    /// such a call by a time it can state. The default is `None`.
    ///
    /// With `Some(d)` the "settled after the deadline" tests advance the
    /// clock to `d + 1` past the deadline and expect the expired outcome. With
    /// `None` those tests return at once. The "not expired at the deadline"
    /// tests run for every factory.
    fn expiry_allowance() -> Option<Duration> {
        None
    }
}

/// Writes one `#[test]` for each test of the suite, over the [`Factory`]
/// named first.
///
/// `suite!(F)` writes the tests of the ports every runtime presents. Naming
/// an extension after a semicolon adds its tests: `scannable`, `coherent` and
/// `signal_wake`, the three signal extensions, `raise_at`, `wakeable`, `trace`, and
/// `streams`, the two stream extensions, in any combination, as in
/// `suite!(F; scannable, coherent, signal_wake, wakeable, trace, streams)`.
/// `claim_forget` selects the claim-forget capability for a runtime that
/// overrides both provided methods of `StreamHandler`; it requires the same
/// ports as `streams`, and leaves that existing group unchanged. A runtime
/// using the defaults omits `claim_forget`.
/// `identity` requires [`identity::IdentityFactory`]. `identity_debug` requires
/// the same hook and this crate's `debug` feature; selection uses this crate's
/// feature, regardless of features declared by the calling crate.
///
/// Each requires what that extension's tests ask for: `scannable` and
/// `coherent` that `F::Runtime` implements the extension named,
/// `signal_wake` that `F::Runtime` implements `SignalWake`,
/// `raise_at` that `F::Runtime` implements `EventRaiseAt`,
/// `wakeable` that `F::Runtime` and the three role handles `F` makes
/// implement `Wakeable`, and that `F` and those handles are `'static`,
/// because one test runs on a thread of its own, and `streams` that
/// `F::Runtime` implements `StreamCaller`, `StreamHandler` and `Wakeable`,
/// because a stream test registers stream wakers. Each test is named after
/// the function it calls, so a failure names the contract it breaks.
///
/// `trace` is not a trait. It is for a runtime that carries the trace
/// context, and asks for nothing beyond the base arm. The port traits state
/// four delivery rules for the context (ADR-0021 decision 21). The base arm
/// pins rule 4, that a sender's `None` is delivered as `None`, for every
/// runtime, because a runtime that does not carry the context passes it too.
/// The `trace` arm pins rules 1 and 2, that the context a command, a query or
/// a `raise` is sent with arrives unchanged, for a runtime that carries the
/// context. Rule 3 lets a runtime that does not carry it deliver `None`, so
/// such a runtime omits `trace`.
#[macro_export]
macro_rules! suite {
    ($factory:ty) => {
        $crate::suite!(@tests $factory;
            attached::the_catalog_is_the_one_the_runtime_was_built_with,
            clock::the_clock_is_hand_driven_not_wall_clock,
            signals::a_payload_that_fails_its_check_keeps_the_last_good_value,
            signals::a_payload_that_fails_its_check_before_any_good_value_copies_nothing,
            signals::a_check_registered_over_a_held_value_checks_it,
            signals::a_touch_after_a_failed_check_keeps_the_detection,
            signals::a_signal_publish_and_read_round_trips,
            signals::a_signal_with_no_publication_reads_as_init_and_copies_nothing,
            signals::a_staged_value_is_not_visible_until_commit,
            signals::a_commit_of_one_interface_leaves_another_interface_staged,
            signals::a_commit_of_one_interface_leaves_an_invalidation_of_another_staged,
            signals::a_commit_of_one_interface_continues_the_channel_sequence_number,
            signals::a_commit_of_one_interface_publishes_its_signals_under_one_timestamp,
            signals::one_commit_publishes_every_staged_signal_under_one_timestamp,
            signals::a_channel_sequence_number_counts_that_channel_publications,
            signals::invalidate_keeps_the_last_good_value_and_reports_the_declared_cause,
            signals::touch_republishes_the_current_value_without_changing_it,
            signals::a_touch_does_not_discard_a_value_staged_before_it,
            signals::a_touch_does_not_discard_an_invalidation_staged_before_it,
            signals::a_set_after_a_touch_replaces_it,
            signals::touch_on_a_channel_with_no_publication_publishes_nothing,
            signals::a_short_buffer_reports_what_the_read_needs_and_consumes_nothing,
            signals::a_value_longer_than_the_signal_limit_is_refused_and_not_staged,
            events::an_event_raise_and_receive_round_trips,
            events::an_occurrence_raised_before_the_subscription_is_not_delivered,
            events::unsubscribe_stops_delivery_of_what_is_already_queued,
            events::two_sources_each_receive_their_own_copy_of_one_occurrence,
            events::a_short_buffer_leaves_the_occurrence_for_the_next_call,
            events::a_sink_sequence_number_counts_one_channel_publications,
            events::an_event_raised_without_a_context_arrives_without_one,
            events::an_occurrence_longer_than_the_event_limit_is_refused_and_not_raised,
            calls::a_command_is_delivered_and_acknowledged,
            calls::a_query_is_delivered_and_replied,
            calls::settle_can_be_made_to_fail_once_then_succeed,
            calls::two_callers_on_one_provider_are_two_claims_under_one_seq,
            calls::a_caller_sequence_number_counts_that_caller_calls,
            calls::a_settled_outcome_reports_the_contract_error_the_provider_settled,
            calls::a_settled_invalid_value_reaches_the_caller_with_its_violation,
            calls::a_claim_is_presented_once_and_settled_once,
            calls::an_oversized_claim_is_reported_with_its_id_and_is_not_consumed,
            calls::an_unread_claim_is_settled_by_its_id,
            calls::the_calls_behind_an_oversized_claim_are_presented_once_it_is_settled,
            calls::arguments_longer_than_the_call_limit_are_refused_and_not_sent,
            calls::a_reply_longer_than_the_call_limit_is_refused_and_not_recorded,
            calls::forget_releases_a_settled_correlation,
            calls::a_sent_command_is_not_expired_at_its_deadline,
            calls::a_sent_query_is_not_expired_at_its_deadline,
            calls::a_sent_command_is_settled_after_its_deadline,
            calls::a_sent_query_is_settled_after_its_deadline,
            calls::forget_before_the_claim_is_presented_withdraws_or_leaves_the_call,
            calls::a_send_with_every_slot_taken_is_busy_for_every_caller,
            calls::a_reclaimed_slots_old_correlation_answers_none,
            calls::forget_between_the_claim_and_the_settlement_leaves_the_settlement_valid,
            calls::forget_between_the_offer_and_the_settlement_leaves_the_settlement_valid,
            calls::a_claim_that_was_never_presented_cannot_be_settled,
            calls::an_injected_settle_failure_is_not_spent_on_an_unknown_claim,
            calls::a_handler_cannot_settle_another_handlers_claim,
            calls::two_handlers_each_receive_only_what_they_served,
            calls::a_call_sent_without_a_context_arrives_without_one,
        );
    };
    ($factory:ty; $($extension:ident),+ $(,)?) => {
        $crate::suite!($factory);
        $( $crate::suite!(@$extension $factory); )+
    };
    (@scannable $factory:ty) => {
        $crate::suite!(@tests $factory;
            scannable::a_commit_advances_the_interface_generation_once,
            scannable::a_commit_of_only_touches_on_unpublished_channels_changes_no_generation,
            scannable::scan_reports_the_changes_since_a_mark_and_moves_it_forward,
            scannable::scan_writes_an_interface_changes_all_together_or_not_at_all,
            scannable::scan_stops_at_the_first_interface_that_does_not_fit,
        );
    };
    (@coherent $factory:ty) => {
        $crate::suite!(@tests $factory;
            coherent::a_coherent_read_answers_every_ordinal_from_one_publication,
            coherent::a_coherent_read_reports_a_short_output_and_a_short_sample_slice,
        );
    };
    (@signal_wake $factory:ty) => {
        $crate::suite!(@tests $factory;
            signal_wake::a_commit_wakes_a_publish_waker_once,
            signal_wake::the_same_wakers_second_registration_adds_nothing,
            signal_wake::a_cancelled_publish_waker_is_not_woken,
            signal_wake::one_commit_wakes_every_registered_waker,
            signal_wake::a_touch_and_an_invalidation_wake_a_publish_waker,
        );
    };
    (@raise_at $factory:ty) => {
        $crate::suite!(@tests $factory;
            raise_at::raise_at_delivers_the_given_stamp,
            raise_at::a_stamp_later_than_now_is_refused,
            raise_at::a_stamp_earlier_than_the_previous_is_refused,
            raise_at::an_equal_stamp_is_accepted,
            raise_at::the_order_rule_is_per_event,
            raise_at::a_refused_stamp_draws_no_sequence_number,
            raise_at::raise_follows_the_same_rule,
        );
    };
    (@wakeable $factory:ty) => {
        $crate::suite!(@tests $factory;
            wakeable::an_outcome_waker_is_kept_with_its_call_and_woken_once_by_the_settlement,
            wakeable::every_slot_waker_is_woken_by_a_reclaim_and_the_send_that_follows_succeeds,
            wakeable::every_subscribed_source_is_woken_once_by_a_raise,
            wakeable::a_call_to_a_served_member_wakes_the_handler_once,
            wakeable::another_tasks_registration_displaces_the_stored_waker_and_wakes_it,
            wakeable::the_same_tasks_registration_is_a_refresh_that_wakes_nothing,
            wakeable::one_waker_per_kind_is_woken_by_a_change_on_any_interface_of_that_kind,
            wakeable::every_wake_runs_with_the_runtime_lock_released,
        );
    };
    (@trace $factory:ty) => {
        $crate::suite!(@tests $factory;
            events::a_raised_events_context_arrives_on_every_subscribers_occurrence,
            events::two_occurrences_each_keep_their_own_context,
            events::a_short_buffer_keeps_the_occurrences_context,
            calls::a_commands_context_arrives_on_its_claim,
            calls::a_querys_context_arrives_on_its_claim,
            calls::two_calls_in_flight_each_keep_their_own_context,
            calls::one_callers_calls_in_flight_each_keep_their_own_context,
            calls::an_oversized_claims_context_survives_its_second_presentation,
            calls::an_oversized_querys_context_is_reported_on_the_error,
            calls::an_oversized_claims_context_is_reported_on_every_presentation,
            calls::an_oversized_querys_context_is_reported_on_every_presentation,
            calls::an_oversized_all_zero_commands_context_is_reported_on_the_error,
            calls::an_oversized_all_zero_querys_context_is_reported_on_the_error,
            calls::an_oversized_claims_context_is_the_offered_calls_not_the_latest,
            calls::a_reused_call_slot_does_not_keep_the_previous_context,
            calls::an_all_zero_commands_context_is_carried_unchanged,
            calls::an_all_zero_querys_context_is_carried_unchanged,
            events::an_all_zero_occurrence_context_is_carried_unchanged,
        );
    };
    (@streams $factory:ty) => {
        $crate::suite!(@tests $factory;
            streams::a_reply_stream_is_pulled_in_order_then_ends,
            streams::a_pull_before_the_first_chunk_is_pending,
            streams::a_streamed_query_is_settled_before_its_first_chunk_after_its_deadline,
            streams::a_zero_length_chunk_is_a_chunk,
            streams::a_short_buffer_reports_needed_and_does_not_consume,
            streams::end_claim_on_the_reply_stream_settles_the_claim,
            streams::a_settle_err_after_chunks_fails_the_stream_after_them,
            streams::a_push_into_a_full_window_answers_zero_and_a_pull_frees_it,
            streams::a_stream_waker_is_woken_by_a_chunk_an_end_and_a_freed_window,
            streams::a_parameter_streams_wakers_are_woken_by_a_chunk_and_a_freed_window,
            streams::a_settlement_and_a_forget_wake_the_stream_wakers,
            streams::forget_fails_the_providers_pull_and_push_with_interrupted,
            streams::an_abort_by_the_producer_fails_the_receivers_pull_after_the_chunks_before_it,
            streams::an_abort_or_a_push_after_the_end_is_ended_and_the_end_stands,
            streams::a_receivers_abort_of_a_parameter_stream_fails_the_producers_next_push,
            streams::a_refusal_after_the_acknowledgment_leaves_the_acknowledgment,
            streams::a_parameter_stream_pushed_before_the_claim_is_pulled_after_it,
            streams::a_parameter_stream_ends_explicitly_and_a_second_end_is_ended,
            streams::a_chunk_longer_than_the_limit_is_too_large_and_not_sent,
            streams::two_stream_parameters_are_two_streams,
            streams::a_bidirectional_call_carries_both_streams,
            streams::a_reclaimed_slots_stream_answers_unknown,
            streams::a_forget_after_a_commands_acknowledgment_keeps_an_ended_stream_and_interrupts_an_open_one,
            streams::a_callers_abort_of_a_parameter_stream_fails_the_providers_pull_after_the_chunks_before_it,
            streams::a_callers_refusal_of_the_reply_stream_fails_the_providers_push_and_end,
            streams::after_the_receivers_refusal_the_producers_end_fails_and_its_abort_is_ended,
            streams::a_providers_abort_of_an_ended_parameter_stream_lets_the_forget_free_the_slot,
            streams::a_querys_settlement_and_a_commands_refusal_release_the_parameter_streams,
            streams::a_pull_by_the_producer_and_a_push_by_the_receiver_are_unknown,
            streams::a_claim_only_offered_has_no_streams_until_it_is_taken,
            streams::a_querys_settlement_drops_the_unread_chunks_of_its_parameter_streams,
            streams::a_settlement_with_an_error_drops_the_unread_chunks_of_the_parameter_streams,
            streams::a_settle_ok_after_the_callers_refusal_leaves_the_refusal_on_the_reply_stream,
            streams::a_receivers_abort_of_an_ended_stream_drops_its_unread_chunks,
        );
    };
    (@claim_forget $factory:ty) => {
        $crate::suite!(@tests $factory;
            streams::claim_forget_reports_a_forgotten_reply_stream,
            streams::claim_forget_preserves_chunks_on_a_parameter_only_call,
            streams::claim_forget_reports_an_acknowledged_command,
            streams::claim_forget_waits_after_a_parameter_stream_ended,
            streams::claim_forget_distinguishes_ended_and_stopped_parameters,
            streams::claim_forget_reports_a_claim_only_offered,
            streams::claim_forget_registration_refreshes_displaces_and_wakes_unknown,
        );
    };
    (@identity $factory:ty) => {
        $crate::suite!(@tests $factory;
            identity::identity_positive_grants,
            identity::identity_one_instance_receives_what_it_sends,
        );
    };
    (@identity_debug $factory:ty) => {
        $crate::__identity_debug_suite!($factory);
    };
    (@tests $factory:ty; $($module:ident :: $test:ident),+ $(,)?) => {
        $(
            #[test]
            fn $test() {
                $crate::$module::$test::<$factory>();
            }
        )+
    };
}

// ---------------------------------------------------------------------------
// What every test shares.
// ---------------------------------------------------------------------------

const IFACE: InterfaceNo = InterfaceNo(1);
/// A second interface, which a runtime under test must accept for a signal.
const OTHER_IFACE: InterfaceNo = InterfaceNo(2);
const ORD: Ordinal = Ordinal(1);
const OTHER: Ordinal = Ordinal(2);

/// The catalog every test attaches to. The hash is all zeros, which is
/// enough here: the runtime carries the catalog without examining it. The
/// generated `Bind::new` and `serve` compare the catalogs (ADR-0023
/// decision 8), but these tests do not run generated code.
fn catalog() -> CatalogRef {
    CatalogRef {
        name: "face.demo",
        hash: CatalogHash([0u8; 32]),
    }
}

/// A trace context the trace cases send, and the one they tell it apart from.
///
/// Every byte differs from every other byte of this value and of
/// [`TRACE_B`], so a runtime that reverses, truncates or masks a field, or
/// that delivers one context's field in place of the other's, fails a case.
const TRACE_A: ridl_rt::trace::TraceContext = ridl_rt::trace::TraceContext {
    trace_id: [
        0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E,
        0x0F,
    ],
    span_id: [0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17],
    flags: 0x5A,
};

/// The second trace context, with different identifiers and flags than
/// [`TRACE_A`].
const TRACE_B: ridl_rt::trace::TraceContext = ridl_rt::trace::TraceContext {
    trace_id: [
        0xF0, 0xF1, 0xF2, 0xF3, 0xF4, 0xF5, 0xF6, 0xF7, 0xF8, 0xF9, 0xFA, 0xFB, 0xFC, 0xFD, 0xFE,
        0xFF,
    ],
    span_id: [0xE0, 0xE1, 0xE2, 0xE3, 0xE4, 0xE5, 0xE6, 0xE7],
    flags: 0xA5,
};

/// A trace context whose bytes are all zero. `ridl-rt` does not validate the
/// context, so a runtime does not drop it or replace it with `None`: the
/// trace cases send it to see that a runtime carries it like any other value.
const TRACE_ZERO: ridl_rt::trace::TraceContext = ridl_rt::trace::TraceContext {
    trace_id: [0; 16],
    span_id: [0; 8],
    flags: 0,
};

fn runtime<F: Factory>() -> F::Runtime {
    F::runtime(catalog())
}

/// Takes every slot of `rt`'s call table: sends [`Factory::SLOTS`] commands
/// through `rt`, and has `rt` claim and settle each one as it is sent, so
/// every slot holds a settled call that nobody has forgotten. Returns the
/// correlations in send order. `rt` must serve `IFACE`/`ORD` already.
fn fill<F: Factory>(rt: &mut F::Runtime) -> Vec<Correlation> {
    let mut buf = [0u8; 8];
    (0..F::SLOTS)
        .map(|_| {
            let c = rt.command(IFACE, ORD, &[1], None).expect("a slot is free");
            let claim = rt
                .next_claim(&mut buf)
                .expect("next_claim")
                .expect("the call just sent");
            rt.settle(claim.id, Ok(&[])).expect("settle");
            c
        })
        .collect()
}

/// `start` moved forward by `by`, for a test that compares a timestamp with
/// the clock reading it started from.
fn later(start: Timestamp, by: i64) -> Timestamp {
    Timestamp(start.0 + by)
}

// A `RawSample` and a `Changed` to fill an output slice with before a call
// writes over it. Neither type derives `Default`, so the tests write one out.
fn blank_sample() -> RawSample {
    RawSample {
        provenance: Provenance::Init,
        freshness: Freshness::Unbounded,
        envelope: Envelope {
            stamp: Timestamp(0),
            seq: 0,
        },
        len: 0,
    }
}

fn blank_change() -> Changed {
    Changed {
        iface: IFACE,
        ord: ORD,
        seq: 0,
    }
}

#[cfg(test)]
mod tests {
    /// The arm of `suite!` a test belongs in: the base arm, the arm of the
    /// one extension its signature asks `F::Runtime` for, the `streams` arm
    /// when its signature asks for a stream extension (`claim_forget_` names
    /// select the optional claim-forget capability), or the `trace` arm
    /// when it sends a trace context and asserts that the context arrives.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Arm {
        Base,
        Scannable,
        Coherent,
        SignalWake,
        RaiseAt,
        Wakeable,
        Trace,
        Streams,
        ClaimForget,
        Identity,
        IdentityDebug,
    }

    /// Whether a function's text names a trace constant (`TRACE_A`,
    /// `TRACE_B` or `TRACE_ZERO`) as a whole identifier on a line that is
    /// not a comment line. A line whose first non-blank text is `//` is
    /// ignored, so a doc comment that names a constant does not count, and
    /// neither does the doc comment of the next function. A string literal
    /// or a trailing comment that names a constant still counts.
    fn carries_trace(text: &str) -> bool {
        let is_identifier_byte = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
        text.lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .any(|line| {
                ["TRACE_A", "TRACE_B", "TRACE_ZERO"].iter().any(|name| {
                    line.match_indices(name).any(|(at, _)| {
                        let before = line[..at].bytes().next_back();
                        let after = line[at + name.len()..].bytes().next();
                        !before.is_some_and(is_identifier_byte)
                            && !after.is_some_and(is_identifier_byte)
                    })
                })
            })
    }

    /// Every public function of a test module: its path under the crate, and
    /// the arm its signature places it in.
    fn test_functions() -> Vec<(String, Arm)> {
        let modules = [
            ("attached", include_str!("attached.rs")),
            ("calls", include_str!("calls.rs")),
            ("clock", include_str!("clock.rs")),
            ("coherent", include_str!("coherent.rs")),
            ("events", include_str!("events.rs")),
            ("identity", include_str!("identity.rs")),
            ("raise_at", include_str!("raise_at.rs")),
            ("scannable", include_str!("scannable.rs")),
            ("signal_wake", include_str!("signal_wake.rs")),
            ("signals", include_str!("signals.rs")),
            ("streams", include_str!("streams.rs")),
            ("wakeable", include_str!("wakeable.rs")),
        ];
        let mut found = Vec::new();
        for (module, source) in modules {
            for (start, _) in source.match_indices("\npub fn ") {
                let rest = &source[start + "\npub fn ".len()..];
                let name = rest.split('<').next().expect("a function name");
                // The signature runs to the body's opening brace, and holds
                // the where clause that asks for an extension.
                let signature = rest.split('{').next().expect("a function body");
                // The text up to the next public function holds this one's
                // body. A test whose body names a trace constant sends that
                // context, and asserts that it arrives.
                let text = rest.split("\npub fn ").next().expect("a function");
                // A stream test asks for `Wakeable` as well, because it
                // registers stream wakers, so a signature that names a stream
                // extension places the test in `streams`, or `claim_forget`
                // for a function whose name starts with `claim_forget_`.
                let streams =
                    signature.contains("StreamCaller") || signature.contains("StreamHandler");
                let mut asked: Vec<Arm> = if streams {
                    vec![if name.starts_with("claim_forget_") {
                        Arm::ClaimForget
                    } else {
                        Arm::Streams
                    }]
                } else {
                    [
                        ("ScannableSignals", Arm::Scannable),
                        ("CoherentSignals", Arm::Coherent),
                        ("SignalWake", Arm::SignalWake),
                        ("EventRaiseAt", Arm::RaiseAt),
                        ("Wakeable", Arm::Wakeable),
                    ]
                    .into_iter()
                    .filter(|(extension, _)| signature.contains(extension))
                    .map(|(_, arm)| arm)
                    .collect()
                };
                if carries_trace(text) {
                    asked.push(Arm::Trace);
                }
                if module == "identity" {
                    asked.push(
                        if matches!(
                            name,
                            "identity_positive_grants"
                                | "identity_one_instance_receives_what_it_sends"
                        ) {
                            Arm::Identity
                        } else {
                            Arm::IdentityDebug
                        },
                    );
                }
                let arm = match asked[..] {
                    [] => Arm::Base,
                    [arm] => arm,
                    _ => panic!("`{module}::{name}` belongs in more than one extension arm"),
                };
                found.push((format!("{module}::{name}"), arm));
            }
        }
        found
    }

    /// The text of each arm of `suite!` that lists tests.
    fn macro_arms() -> [(Arm, &'static str); 11] {
        let lib = include_str!("lib.rs");
        let between = |from: &str, to: &str| {
            let start = lib.find(from).expect("the arm's opening") + from.len();
            let end = start + lib[start..].find(to).expect("the arm's end");
            &lib[start..end]
        };
        [
            (Arm::Base, between("($factory:ty) => {", "($factory:ty; $(")),
            (
                Arm::Scannable,
                between("(@scannable $factory:ty) => {", "(@coherent"),
            ),
            (
                Arm::Coherent,
                between("(@coherent $factory:ty) => {", "(@signal_wake"),
            ),
            (
                Arm::SignalWake,
                between("(@signal_wake $factory:ty) => {", "(@raise_at"),
            ),
            (
                Arm::RaiseAt,
                between("(@raise_at $factory:ty) => {", "(@wakeable"),
            ),
            (
                Arm::Wakeable,
                between("(@wakeable $factory:ty) => {", "(@trace"),
            ),
            (
                Arm::Trace,
                between("(@trace $factory:ty) => {", "(@streams"),
            ),
            (
                Arm::Streams,
                between("(@streams $factory:ty) => {", "(@claim_forget $factory:ty"),
            ),
            (
                Arm::ClaimForget,
                between("(@claim_forget $factory:ty) => {", "(@identity $factory:ty"),
            ),
            (
                Arm::Identity,
                between("(@identity $factory:ty) => {", "(@identity_debug"),
            ),
            (
                Arm::IdentityDebug,
                between(
                    "macro_rules! __identity_debug_suite {",
                    "#[cfg(not(feature = \"debug\"))]",
                ),
            ),
        ]
    }

    #[test]
    fn the_suite_macro_names_every_test_function_in_its_own_arm() {
        // A test function the macro does not name is never run by any
        // runtime, and nothing else would report it. A test that asks for an
        // extension but sits in the base arm stops `suite!(F)` compiling for
        // every runtime that omits that extension, and nothing in this
        // workspace expands `suite!` over such a runtime.
        let functions = test_functions();
        assert!(functions.len() > 40, "the scan found the test functions");
        for (function, arm) in functions {
            let entry = format!("{function},");
            for (listed, text) in macro_arms() {
                assert_eq!(
                    text.contains(&entry),
                    listed == arm,
                    "`{function}` belongs in the {arm:?} arm of `suite!`, and \
                     only there; the {listed:?} arm is wrong about it"
                );
            }
        }
    }

    #[test]
    fn a_body_that_names_a_trace_constant_carries_a_trace() {
        assert!(carries_trace("rt.command(I, O, &[1], Some(TRACE_A))"));
        assert!(carries_trace("rt.command(I, O, &[1], TRACE_A.into())"));
        assert!(carries_trace("raise(I, O, &[1], Option::from(TRACE_ZERO))"));
        assert!(carries_trace("assert_eq!(c.trace, Some(TRACE_B));"));
    }

    #[test]
    fn a_string_literal_or_a_trailing_comment_that_names_a_constant_counts() {
        assert!(carries_trace("let s = \"TRACE_A\";"));
        assert!(carries_trace("f(); // TRACE_A"));
    }

    #[test]
    fn a_body_that_names_no_trace_constant_carries_no_trace() {
        assert!(!carries_trace("rt.command(I, O, &[1], None)"));
        assert!(!carries_trace("let n = MAX_TRACE_LEN;"));
        assert!(!carries_trace("let n = TRACE_AB + XTRACE_A;"));
        assert!(!carries_trace("/// see TRACE_A\n// and TRACE_B\nNone"));
        assert!(!carries_trace("    // TRACE_A\n    None"));
    }
}

/// Descriptor fixture catalog identities for attachment tests.
pub mod identity;

// Select in this crate, so expansion does not inspect the caller's features.
#[cfg(feature = "debug")]
#[doc(hidden)]
#[macro_export]
macro_rules! __identity_debug_suite {
    ($factory:ty) => {
        $crate::suite!(@tests $factory;
            identity::identity_twin_grants,
            identity::identity_exclusion_both_orders,
            identity::identity_last_drop,
            identity::identity_listener_all_catalogs,
            identity::identity_listener_write_refusals_set,
            identity::identity_listener_write_refusals_invalidate,
            identity::identity_listener_write_refusals_touch,
            identity::identity_listener_write_refusals_raise,
            identity::identity_listener_write_refusals_serve,
            identity::identity_listener_can_call,
        );
    };
}

#[cfg(not(feature = "debug"))]
#[doc(hidden)]
#[macro_export]
macro_rules! __identity_debug_suite {
    ($factory:ty) => {
        compile_error!("identity_debug requires ridl-rt-conformance's debug feature");
    };
}

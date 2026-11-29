# Timed producer Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** A new crate `ridl-rt-timed` whose port wrapper `Timed<I, W>` applies
the producer-side timing of signals and events (throttle at `min`, refresh
before `max`, strict periods, event queue with TTL), driven by a tokio task or a
thread.

**Architecture:** A pure core (no clock, no thread; time is an argument) holds
every member's state and returns the sends that are due. `Timed<I, W>` is a port
that stages per clone and hands commits to the core under one
`std::sync::Mutex`; `Timer<W>` waits for the core's next deadline and sends
through the inner port. No change to `ridl-rt`, the generated face, or any
frozen surface.

**Tech Stack:** Rust 1.88, edition 2021; `ridl-rt` (port traits, contract
constants); `tokio` (feature `tokio`), `futures-sink`; `ridl-loopback` as the
test port.

**Spec:**
[2026-11-26-timed-producer-design.md](2026-11-26-timed-producer-design.md).
Section numbers below (§5, §6.1 …) and decision numbers (D-n) refer to it.

## Global Constraints

- Crate at `crates/ridl-rt-timed/`; `edition = "2021"`, `rust-version = "1.88"`
  as literals (same as `ridl-rt`, ADR-0021 decision 10).
- The core module compiles with `#![no_std]` + `alloc` (D-20); `std` and `tokio`
  are features. Default features: `std`.
- No edit to `crates/ridl-rt/`, the Rust backend, or anything under `freeze/`.
- Margin = `max(margin_ratio × max, min(margin_floor, max / 2))`; defaults
  `margin_ratio = 0.10`, `margin_floor = 10 ms`, `max_queue = 64`,
  `drain_limit = 5 s` (§5, §6.3, D-5).
- Guard 3 delay: 1 s after the wrapper was created (§5).
- Core time is monotonic microseconds; the port's `Clock` is never read (D-18).
- Prose (rustdoc, comments, commits) is plain literal English; no story ids in
  rustdoc (`just story-id-check`).
- Commit scope: `ridl-rt-timed` (added to `.git-std.toml` in Task 1).
- Implementers run the crate's own tests and clippy; CI runs the full gate.

## Review Focus

1. A held signal value at shutdown: dropping every port clone must still send it
   before `run`/`run_blocking` returns (D-14). Test in Task 6.
2. Two clones committing the same signal inside one window: the value sent at
   the window end is the last one committed, whichever clone (§5). Test in
   Task 5.
3. A producer that writes once and stays silent forever on a `@[..max]` signal:
   refreshes keep coming every `max − margin` for as long as the timer runs,
   with no drift past `max` over 100 periods. Test in Task 2.
4. A `@[min..]` event whose inner port returns `Busy` forever: the timer still
   returns after `drain_limit` once the clones are dropped. Test in Task 6.
5. A signal set and an event raised in the same producer cycle on a port that is
   both writer and sink: one inner `commit`, neither delayed by the other. Test
   in Task 5.

---

### Task 0: WebSocket forwards a touch-only commit (risk 1, §10)

**Files:**

- Test: `crates/ridl-transport-ws/tests/` — add `touch_reaches_client` in the
  file that already holds the server-to-client signal round trips.

**Interfaces:** none produced. This task checks an assumption; if it fails, stop
and report — §6.1 refresh rests on it.

- [ ] **Step 1: Write the test.** A loopback-backed server with one signal; the
      producer `set`s and `commit`s, the client receives frame 1; the producer
      `touch`es and `commit`s; assert the client receives frame 2 with the same
      payload bytes and a later envelope timestamp than frame 1.
- [ ] **Step 2: Run** `cargo test -p ridl-transport-ws touch_reaches_client`.
      Expected: PASS (the design reads this from the code). A FAIL is a finding
      to report, not a test to change.
- [ ] **Step 3: Commit**
      `test(ridl-transport-ws): a touch-only commit reaches
      a websocket client`.

### Task 1: Crate, options and build checks

**Files:**

- Create: `crates/ridl-rt-timed/Cargo.toml`, `src/lib.rs`, `src/options.rs`,
  `src/plan.rs` (per-member timing plan derived from `I::MEMBERS`)
- Modify: root `Cargo.toml` (workspace member), `.git-std.toml` (scope
  `ridl-rt-timed`)
- Test: `crates/ridl-rt-timed/src/plan.rs` (unit tests)

**Interfaces:**

- Produces:
  - `pub struct TimingOptions` with `Default` and builders `margin_ratio(f32)`,
    `margin_floor(core::time::Duration)`, `max_queue(usize)`,
    `drain_limit(core::time::Duration)` (each `-> Self`). No builder can change
    `min` or `max`; they come only from `I::MEMBERS` (D-17). A larger margin
    only makes refreshes earlier, so the margin builders accept any value, and
    `build_plan` refuses a result that cannot be met.
  - `pub enum TimedError { RefreshUnmeetable { ordinal: Ordinal }, PeriodTooShort { ordinal: Ordinal } }`
    (`#[non_exhaustive]`, `Debug`, `Display`, `std::error::Error` under `std`).
    - `pub(crate) enum TimedWarning { MinBeyondRefresh { ordinal: Ordinal }, MarginBelowFloor { ordinal: Ordinal } }`
      — logged by `timed` with `tracing::warn!` (interface name, member name,
      the bounds), never returned (D-43). `tracing` with
      `default-features = false`.
  - `pub(crate) enum MemberPlan { Untimed, Range { min: Option<Micros>, max: Option<Micros>, margin: Micros }, Strict { period: Micros }, Event { min: Option<Micros>, ttl: Option<Micros>, margin: Micros } }`
  - `pub(crate) struct Micros(pub u64)` (monotonic microseconds, ordered,
    `Add`/`Sub`).
  - `pub(crate) fn build_plan(members: &[Member], opts: &TimingOptions) -> Result<(Vec<(Ordinal, MemberPlan)>, Vec<TimedWarning>), TimedError>`
    — commands, queries, fixed and streams map to `Untimed` and are never
    handled by the wrapper.

- [ ] **Step 1: Write failing tests** in `plan.rs`:
  - `margin_default_is_ten_percent_above_100ms`: `@[..1s]` → margin 100 ms.
  - `margin_floor_applies_between_20_and_100ms`: `@[..50ms]` → margin 10 ms.
  - `margin_floor_capped_at_half_max`: `@[..8ms]` → margin 4 ms and warning
    `MarginBelowFloor`.
  - `refresh_unmeetable_errors`: `@[..1s]` with `margin_ratio(0.9995)` →
    `max − margin = 0.5 ms` → `Err(RefreshUnmeetable)`.
  - `min_beyond_refresh_warns`: `@[950ms..1s]` → warning `MinBeyondRefresh`;
    `@[1s..1s]` → same warning.
  - `strict_below_1ms_errors`: `StrictPeriodic` with period 500 µs →
    `Err(PeriodTooShort)`.
  - `strict_has_no_margin_check`: `@10ms` strict → `Strict { period: 10_000 }`,
    no warning.
- [ ] **Step 2: Run** `cargo test -p ridl-rt-timed plan`. Expected: FAIL (not
      defined).
- [ ] **Step 3: Implement** the types above. `Member`s are built by hand in the
      tests (`ridl_rt::contract::{Member, Kind, Timing, TimingMode}`).
- [ ] **Step 4: Run** the tests. Expected: PASS. Run
      `cargo build -p ridl-rt-timed --no-default-features` — the plan and the
      later core must build without `std`.
- [ ] **Step 5: Commit**
      `feat(ridl-rt-timed): add the crate, its options and
      the timing plan`.

### Task 2: Core — range signals

**Files:**

- Create: `crates/ridl-rt-timed/src/core/mod.rs`, `src/core/signal.rs`
- Test: `crates/ridl-rt-timed/src/core/signal_tests.rs`

**Interfaces:**

- Consumes: `MemberPlan`, `Micros` (Task 1).
- Produces:
  - `pub(crate) struct Core` with
    `Core::new(plan: Vec<(Ordinal, MemberPlan)>, opts: &TimingOptions) -> Core`.
  - `pub(crate) enum Write { Set(Vec<u8>), Invalidate, Touch }`
  - `pub(crate) struct Staged(pub Vec<(Ordinal, Write)>)` — last write per
    ordinal wins inside one clone.
  - `pub(crate) enum Send { Set(Ordinal, Vec<u8>), Invalidate(Ordinal), Touch(Ordinal), Raise(Ordinal, Vec<u8>, Option<TraceContext>) }`
  - `pub(crate) struct Sends(pub Vec<Send>)` — one inner `commit` follows a
    non-empty `Sends` that contains a signal send.
  - `Core::on_commit(&mut self, staged: Staged, now: Micros) -> Sends`
  - `Core::due(&mut self, now: Micros) -> Sends`
  - `Core::next_deadline(&self) -> Option<Micros>`
  - `Core::has_pending(&self) -> bool` (held values or queued events remain)

Rules to implement are §6.1's state table exactly, including the `touch` rows
(D-38), the refresh deadline `max(last + max − margin, window end)` (D-31), and
§8.2 batching: in `due`, also send every refresh due within the early window
`min(margin, (max − margin) / 2)` of `now` (D-45) whose window is closed.

- [ ] **Step 1: Write failing tests**, each a timeline on a fake clock (one per
      §6.1 example and rule):
  - `leading_edge_sent_in_commit`: `@[100ms..1s]`, commit `a` at 0 → `Sends` =
    `[Set(a)]`.
  - `trailing_edge_keeps_newest`: commits `a`@0, `b`@30, `c`@60 → `due(100)` =
    `[Set(c)]`; nothing at 30 or 60; `next_deadline()` after `a` = 100 ms.
  - `write_after_quiet_is_immediate`: then `d`@270 → sent in its commit.
  - `refresh_is_touch_at_max_minus_margin`: `a`@0 → `next_deadline` = 900 ms;
    `due(900)` = `[Touch]`; next refresh 1800 ms.
    - `refresh_waits_for_window`: `@[950ms..1s]` (margin 100 ms), `a`@0 → the
      refresh deadline is `max(900, 950)` = 950; `due(900)` sends nothing;
      `due(950)` = `[Touch]`.
  - `held_value_is_the_refresh`: same signal, `a`@0, `b`@500 (held) → `due(950)`
    = `[Set(b)]` and no `Touch`.
  - `touch_in_held_keeps_held`: window open, `b` held, producer `Touch` → window
    end sends `Set(b)`.
  - `touch_in_window_marks_refresh`: window open, nothing held, `Touch` → window
    end sends `Touch`.
  - `touch_before_first_write_ignored`: `Touch` on a never-written signal → no
    send, `next_deadline()` = `None`.
  - `invalidate_is_a_write`: `Invalidate` throttled like `Set`.
  - `equal_values_count`: `a`@0, `a`@30 → `a` sent again at 100.
  - `never_written_sends_nothing` (D-26).
  - `refresh_drift_over_100_periods` (Review Focus 3): `@[..1s]`, one write,
    call `due` at each `next_deadline()` + 2 ms lateness for 100 periods; assert
    every gap between publications ≤ 1000 ms.
  - `early_refresh_batches`: two `@[..1s]` signals written at 0 and 50 ms; after
    the first `due(900)`, both are sent (the second is within the early window,
    `min(100, 450)` = 100 ms); afterwards their refreshes share each wake-up.
  - `early_refresh_lower_bound` (D-45): `@[..20ms]` (margin 10 ms, early window
    `min(10, 5)` = 5 ms) beside a `@1ms` strict signal on the same core; drive
    `due` at every deadline for 1 s → the range signal is sent at most 200
    times, and no two of its publications are closer than 5 ms.
  - `notification_wake_sends_no_early_refresh`: a commit of another member 50 ms
    before a refresh deadline → that commit's `Sends` holds no `Touch`.
  - `batching_estimate` (risk 5): 200 `@[..1s]` signals written at uniformly
    spread times over 1 s; drive `due` at each deadline for 10 s; after the
    first 2 s, assert at most 12 `due` calls per simulated second.
- [ ] **Step 2: Run** `cargo test -p ridl-rt-timed core::signal`. Expected:
      FAIL.
- [ ] **Step 3: Implement** `Core` for range signals. Deadlines in a
      `BTreeMap<Micros, Vec<Ordinal>>` or a binary heap with lazy deletion —
      implementer's choice (§12).
- [ ] **Step 4: Run** the tests and
      `cargo build -p ridl-rt-timed
      --no-default-features`. Expected:
      PASS.
- [ ] **Step 5: Commit**
      `feat(ridl-rt-timed): apply the range timing of
      signals in the core`.

### Task 3: Core — strict periodic signals

**Files:**

- Create: `crates/ridl-rt-timed/src/core/strict.rs`
- Test: `crates/ridl-rt-timed/src/core/strict_tests.rs`

**Interfaces:**

- Consumes / produces: the `Core` methods of Task 2, unchanged.

Rules: §6.2 and D-33.

- [ ] **Step 1: Write failing tests**:
  - `first_write_sent_in_commit_is_t0`: `@100ms`, commit `a`@37 → `[Set(a)]`;
    `next_deadline()` = 137 ms.
  - `invalidate_can_be_first`: first commit `Invalidate` → sent, starts ticks.
  - `unchanged_tick_touches`: no write before 137 → `due(137)` = `[Touch]`.
  - `changed_tick_sets_latest`: commits `b`@50, `c`@90 → `due(137)` =
    `[Set(c)]`; commits never send directly after `t0`.
  - `ticks_anchored`: `due` called at 140 (3 ms late) → next deadline 237,
    not 240.
    - `late_tick_within_half_sent`: `due(250)` (tick 237, 13 ms late, ≤ X/2) →
      one send, next deadline 337.
  - `late_tick_sent_when_spacing_allows` (D-44 revised): `due(300)` (tick 237,
    63 ms late; 263 ms since `t0`) → one send at 300; next deadline 337;
    `due(337)` → no send (37 ms < X/2 since the last send); `due(437)` → one
    send.
  - `constant_lateness_still_sends`: `@1ms` ticks served 0.7 ms late every time
    for 100 ticks → 100 sends, every gap ≥ 0.5 ms; with shutdown pending,
    `has_pending()` becomes false.
  - `first_send_refused_sets_no_t0`: the core is told the first send failed
    (`Core::on_send_failed(ord, err, now)`, defined in Task 4; implement it here
    if Task 3 lands first) → `next_deadline()` = `None`; the next commit is a
    first write.
  - `no_send_before_first_write`.
  - `shutdown_sends_unsent_value`: `has_pending()` is true while a committed
    value is unsent and false when only touches would remain.
- [ ] **Step 2: Run** `cargo test -p ridl-rt-timed core::strict`. Expected:
      FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run.** Expected: PASS.
- [ ] **Step 5: Commit**
      `feat(ridl-rt-timed): send strict periodic signals
      every period`.

### Task 4: Core — events

**Files:**

- Create: `crates/ridl-rt-timed/src/core/event.rs`
- Test: `crates/ridl-rt-timed/src/core/event_tests.rs`

**Interfaces:**

- Produces:
  - `pub(crate) enum Admit { SendNow, Queued }`
  - `Core::on_raise(&mut self, ord: Ordinal, bytes: &[u8], trace: Option<TraceContext>, now: Micros) -> Result<Admit, RaiseError>`
    — `SendNow` means the caller sends to the inner port itself, at once.
  - `Core::on_inner_busy(&mut self, ord: Ordinal, send: Send, now: Micros)` —
    puts the occurrence back at the head, retry after
    `max(1 ms, min(margin_floor, min))` (D-48 revised).
  - `Core::on_send_failed(&mut self, ord: Ordinal, err: DeferredError, now: Micros)`
    — records the first failure for `take_error`, counts it in the report, opens
    no window.
  - `pub struct DrainReport` (`#[non_exhaustive]`, `Default`, `Debug`):
    per-ordinal counts `ttl_dropped`, `drain_dropped`, `refused`, `send_failed`;
    `Core::report(&self) -> &DrainReport`.
  - `Core::begin_drain(&mut self, now: Micros)` — from now on `drain_limit`
    applies to events with no TTL (§5).
  - `Core::room_freed(&self, ord: Ordinal) -> bool` for sink wake-ups (Task 7).

Rules: §7 (D-15, D-37), TTL at send, admission by projected send time,
`max_queue`.

- [ ] **Step 1: Write failing tests**:
  - `raise_immediate_when_no_window_and_empty`: `@[50ms..500ms]` → `SendNow`.
  - `burst_of_11` (§7 example): 11 raises at 0 → 1 `SendNow`, 9 `Queued`, the
    eleventh `Err(Busy)`; `due` at 50, 100, … 450 each yields one `Raise` in
    order.
  - `raise_never_overtakes_queue`: window ended at 50 but the timer has not run
    (`due` not called); `on_raise` at 50.5 ms → `Queued`, not `SendNow` (D-37).
  - `admission_uses_projected_time`: head queued at 0 waits; at 300 ms a raise
    is admitted only if its projected time ≤ 300 + 450.
  - `max_queue_caps_no_ttl_event`: `@[10ms..]`, `max_queue(3)` → 4th queued
    raise `Busy`.
  - `no_min_goes_straight`: `@[..500ms]` → always `SendNow`.
  - `ttl_drop_at_send`: `due` called 600 ms late → expired occurrences are
    dropped, not sent.
  - `trace_context_kept`: the queued `Raise` carries the `TraceContext` given.
  - `inner_busy_retries_in_order`: `on_inner_busy` on the head at 50 → `due(60)`
    (50 + 10 ms floor) sends the same occurrence first.
  - `busy_retry_bounded_by_min`: `@[1ms..10ms]`, inner `Busy` at 1 ms → retried
    at 2 ms, delivered before its TTL.
  - `busy_retry_floor_zero_waits_1ms`: `margin_floor(0)` → retry at +1 ms, not
    at once.
  - `admits_zero_when_max_minus_margin_below_min` (§7): `@[100ms..100ms]`, send
    at 0, raise at 5 ms → `Busy`; build logs a warning.
  - `drain_limit_drops_no_ttl` (Review Focus 4 at core level): `@[10ms..]`,
    `begin_drain(0)`, `on_inner_busy` repeatedly → after 5 s
    `report().drain_dropped` counts it and `has_pending()` is false.
- [ ] **Step 2: Run** `cargo test -p ridl-rt-timed core::event`. Expected: FAIL.
- [ ] **Step 3: Implement.** One `VecDeque` per event member.
- [ ] **Step 4: Run.** Expected: PASS; `--no-default-features` build passes.
- [ ] **Step 5: Commit**
      `feat(ridl-rt-timed): queue and throttle events in
      the core`.

### Task 5: `Timed` port, `TimedExt`, deferred errors

**Files:**

- Create: `crates/ridl-rt-timed/src/timed.rs`, `src/shared.rs` (the mutex state,
  atomics, poison-ignoring lock helper as in
  `crates/ridl-loopback/src/handle.rs`), `src/timer.rs` (struct only, plus a
  crate-private `Timer::step(&self, now: Micros)` used by tests)
- Test: `crates/ridl-rt-timed/tests/port.rs` with a hand-written test interface
  (`impl Interface` with a `MEMBERS` table: one `@[100ms..1s]` signal, one
  `@50ms` strict signal, one `@[50ms..500ms]` event) over
  `ridl_loopback::Loopback`.

**Interfaces:**

- Consumes: `Core` (Tasks 2–4), `build_plan` (Task 1).
- Produces:
  - `pub trait TimedExt: Attached + Encoded + Sized { fn timed<I: Interface>(self) -> Result<(Timed<I, Self>, Timer<Self>), TimedError>; ... }`
    — blanket impl for every `W: Attached + Encoded`.
    - `timed` and `timed_with` return
      `Result<(Timed<I, Self>, Timer<Self>), TimedError>` (D-43).
  - `pub trait TimedPairExt` implemented for `(Timed<I, W>, Timer<W>)`, which
    carries `spawn` (Task 7) and `spawn_thread` (Task 6), so
    `inner.timed::<I>()?.spawn()` works.

  - `fn timed_with<I: Interface>(self, opts: TimingOptions) -> Result<(Timed<I, Self>, Timer<Self>), TimedError>`
  - `pub struct Timed<I, W>`: `Clone`, `Send` for `W: Send`; implements
    `Attached`, `Encoded` (forwarded), `SignalWriter` when `W: SignalWriter`,
    `EventSink` when `W: EventSink` (D-34).
  - `#[must_use] pub struct Timer<W>`.

Rules: §5 (staging per clone without the lock; atomic pre-checks; deferred error
per member, first failure kept in one slot, new value still staged; `cap` cached
after the first `TooLarge`; `Detached` global and sticky; non-member →
`Contract(UnknownInteraction)`; guards 1–3, D-21, D-40), §6.1 split commit
(D-22), §8.4 locking.

- [ ] **Step 1: Write failing tests** in `tests/port.rs`, driving the timer with
      `Timer::step`:
  - `publisher_flow_sends_through_loopback`: set, commit → a loopback reader
    sees the value.
  - `non_member_refused`: `set` on an unknown ordinal →
    `Contract(UnknownInteraction)`.
  - `clones_stage_separately`: clone A sets, clone B commits → nothing sent.
  - `last_committed_wins_across_clones` (Review Focus 2).
  - `signal_and_event_one_cycle` (Review Focus 5): set + raise + commit on a
    port that is both → reader sees both; the signal is not delayed by the
    event's window and vice versa.
  - `split_commit_per_signal`: `a` inside window, `b` outside → `b` visible now,
    `a` at its window end.
    - `send_error_not_returned_by_next_call` (D-39 revised): inner rejects
      `v_big` with `TooLarge` (use a loopback size cap below the value); next
      `set(v_ok)` returns `Ok`, `v_ok` is sent at its turn, and
      `take_error(ord)` returns `Some(DeferredError::Write(TooLarge { cap }))`
      once, then `None`.
  - `immediate_raise_returns_inner_error`: an inner sink double answering `Busy`
    → a `raise` sent at once returns `Err(Busy)` and nothing is queued.
  - `cap_cached_after_first_refusal`: a later oversized `set` returns `TooLarge`
    at once without reaching the inner port.
  - `take_error_is_per_member`: a failure on one member leaves `take_error` of
    another `None`.
  - `dropped_timer_detaches`: drop the `Timer` unrun → next `set`, `touch`,
    `invalidate`, `raise` each return `Detached`.
  - `never_started_timer_detaches_after_1s` (guard 3, needs a crate-private
    clock override on `Shared` for the creation time).
- [ ] **Step 2: Run** `cargo test -p ridl-rt-timed --test port`. Expected: FAIL.
- [ ] **Step 3: Implement.** The lock is a `std::sync::Mutex`; this module is
      under the `std` feature.
- [ ] **Step 4: Run.** Expected: PASS.
- [ ] **Step 5: Commit** `feat(ridl-rt-timed): add the timed port wrapper`.

### Task 6: `run_blocking`, `spawn_thread`, drain

**Files:**

- Modify: `crates/ridl-rt-timed/src/timer.rs`, `src/shared.rs`
- Create: `src/spawn.rs`
- Test: `crates/ridl-rt-timed/tests/blocking.rs`

**Interfaces:**

- Produces:
  - `Timer::run_blocking(self) -> DrainReport` (feature `std`); sets "started"
    on entry.
  - `TimedPairExt::spawn_thread(self) -> (Timed<I, W>, ThreadTimer)` where
    `#[must_use] pub struct ThreadTimer` has
    `join(self) -> std::thread::Result<DrainReport>` (D-42, D-47);
    `spawn_thread` sets "started" before spawning.
  - Shared `Condvar` notified on: an earlier deadline from a commit, the first
    queued occurrence of an event, the last clone dropped (§8.3, D-28).

- [ ] **Step 1: Write failing tests** (real time, short bounds such as
      `@[20ms..200ms]`):
  - `held_value_sent_before_return` (Review Focus 1): commit `a`, commit `b`
    inside the window, drop the port, `join` → reader's last value is `b`.
  - `refresh_happens_while_running`: one write, sleep 450 ms, reader saw ≥ 2
    touches.
  - `drain_returns_with_busy_forever` (Review Focus 4): an inner sink test
    double returning `Busy` always, `@[10ms..]` event, `drain_limit(100ms)` →
    `join` returns within 1 s.
  - `panic_in_timer_detaches`: an inner port double that panics on `commit` →
    next `set` returns `Detached`.
  - `clock_step_does_not_stall` (risk 2): step the loopback's clock ±1 h between
    writes; refreshes keep their monotonic schedule and no `Detached`.
- [ ] **Step 2: Run** `cargo test -p ridl-rt-timed --test blocking`. Expected:
      FAIL.
- [ ] **Step 3: Implement.** On the last clone dropped: `begin_drain`, then loop
      on `due` until `!has_pending()`.
- [ ] **Step 4: Run.** Expected: PASS.
- [ ] **Step 5: Commit** `feat(ridl-rt-timed): run the timer on a thread`.

### Task 7: `run`, `spawn`, `sink::<M>()` (feature `tokio`)

**Files:**

- Modify: `crates/ridl-rt-timed/src/timer.rs`, `src/shared.rs`, `src/spawn.rs`
- Create: `src/sink.rs`
- Test: `crates/ridl-rt-timed/tests/tokio.rs`

**Interfaces:**

- Produces:
  - `fn Timer::run(self) -> impl Future<Output = DrainReport> + Send` — a plain
    `fn` that sets "started" when called (D-46) (sleeps with
    `tokio::time::sleep_until`; registers its waker and reads `next_deadline`
    under the same lock).
  - `TimedPairExt::spawn(self) -> (Timed<I, W>, TaskTimer)`;
    `#[must_use] pub struct
    TaskTimer` with
    `async fn join(self) -> Result<DrainReport, tokio::task::JoinError>` and
    `abort(&self)`.
  - `Timed::sink<M: Signal + Interaction>(self) -> SignalSink<I, W, M>` and
    `Timed::sink<M: Event + Interaction>(self) -> EventSink<I, W, M>` — if one
    generic name cannot cover both on stable Rust, use `signal_sink::<M>()` and
    `event_sink::<M>()` and note the rename in the crate docs. Both implement
    `futures_sink::Sink<M::Payload>` where `M::Payload: Payload<W::Encoding>`.
  - Sink behaviour per §5's table (D-41): one-item buffer per event sink, waker
    list per event member.

- [ ] **Step 1: Write failing tests** (`#[tokio::test(start_paused = true)]`
      where timing matters):
  - `spawn_flow`: `timed()?.spawn()`, set/commit, drop, `join().await` → value
    delivered.
  - `sync_producer_with_tokio_timer` (risk 3): producer on `std::thread::spawn`,
    timer as a task → no deadlock over 1,000 commits.
  - `signal_sink_forwards_stream`: `stream.forward(sink)` of 10 values inside
    one window → reader's last value is the tenth.
  - `event_sink_waits_for_room`: two sinks on one `@[50ms..500ms]` event
    forwarding 20 occurrences each → no occurrence lost, none refused, all
    delivered in per-sink order.
    - `abort_abandons_held`.
  - `late_poll_is_not_detached` (D-46): current-thread runtime; build,
    `spawn()`, then block the thread 1.2 s with a held value → next `set`
    returns `Ok` and the held value is delivered.
- [ ] **Step 2: Run**
      `cargo test -p ridl-rt-timed --features tokio --test
      tokio`.
      Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run.** Expected: PASS.
- [ ] **Step 5: Commit**
      `feat(ridl-rt-timed): run the timer as a tokio task
      and add sinks`.

### Task 8: Gates, records and crate documentation

**Files:**

- Modify: `justfile` (`test-features` and `lint`: lines for
  `--no-default-features` and `--all-features`; `wasm-check`:
  `cargo check
  -p ridl-rt-timed --no-default-features --target thumbv7em-none-eabihf`;
  `compat-check`: add the crate to its hand-written lists), `AGENTS.md` (crate
  list: "`ridl-rt-timed` (the producer-side timing of signals and events)"; the
  crate count becomes twenty-three),
  `docs/technotes/walking-skeleton-architecture.md` (one row),
  `docs/decisions/ADR-0020-*.md` decision 6 (one row for the layer above the
  port traits), `crates/ridl-rt-timed/README.md` and `src/lib.rs` crate docs.
- Test: the gates themselves.

- [ ] **Step 1: Write the crate docs**: the §5 usage example (as a doctest over
      the loopback and the test interface, `no_run` only where a runtime is
      needed), the split-commit warning (D-22: values that must stay consistent
      belong in one struct signal), the guard-3 limitation (D-40), the event
      stamp deviation (D-29) with a link to driftsys/ridl#1122.
- [ ] **Step 2: Run** `cargo test -p ridl-rt-timed --all-features --doc`,
      `just lint`, `just wasm-check`, `just compat-check`,
      `just doc-path-check`, `just story-id-check`, `just link-check`. Expected:
      all pass.
- [ ] **Step 3: Commit**
      `build(ridl-rt-timed): add the crate to the gates and
      the records`.

---

## Self-review notes

- Spec coverage: §5 → Tasks 5–7; §6.1 → 2; §6.2 → 3; §6.3 → 1; §7 → 4; §8 → 2,
  5–7; §10 risks 1–5 → Tasks 0, 6, 7, 5/6, 2. §11 items are out of scope.
- Warnings go to the log (D-43, owner).
- Crate name: `ridl-rt-timed` (§12 left it to the builder).

# Consumer-side timing Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Every signal read carries a correct `Freshness`, and a consumer
`Stream` reports when a signal goes stale and fresh again (#1489).

**Architecture:** `ridl-rt` owns the bound rule (2 × period for a strict
signal). `ridl-loopback` keeps a member timing table and fills `Freshness` on
read. `ridl-rt-timed` gets a thread-free consumer core (deadlines in the port's
clock) wrapped by a blocking iterator and a tokio `Stream`. Signal wakes come
from a new additive extension trait, not from a new `Interest` key.

**Tech Stack:** Rust (MSRV 1.88, edition 2021 for published crates), `no_std`
for `ridl-rt`, tokio (`rt`, `time`) and `futures-core` for the async form.

**Spec:** `docs/superpowers/specs/2026-11-29-consumer-timing-design.md`

## Deviation from the spec (designer, after the plan survey)

- **C3 is replaced.** `Interest` is exhaustive, and a new variant fails the
  `runtime-crates` semver check, which needs the owner's approval to remove its
  row (freeze/README.md, "Approve a break"). Instead, add an extension trait in
  `ridl-rt/src/port.rs`, next to `ScannableSignals`:

  ```rust
  pub trait SignalWake: SignalReader {
      /// Wakes `waker` once, at the next commit that publishes any signal of
      /// `iface` (a set, an invalidate or a touch).
      fn wake_on_publish(&self, iface: InterfaceNo, waker: &Waker);
  }
  ```

  Additive, no break. Record this in the PR B description.
- **`Timing::staleness_bound` already exists** (contract.rs:464) and returns
  `max`. Its meaning changes to the 2 × period rule; it stays `const fn`.
- **No freeze dump to update** for these crates: `runtime-crates` is compared
  with cargo semver-checks. `just freeze-check` must pass.

## Global Constraints

- Strict-period bound: `2 × period`, saturating; range bound: `max`; no `max`:
  `Unbounded`.
- `ridl-rt` stays `#![no_std]`; `ridl-rt-timed` keeps features `std` (default)
  and `tokio`; consumer code is behind `std`, the async form behind `tokio`.
- No story ids, plan names or decision labels (`C5`, `D-29`, `E…`) in rustdoc or
  docs under `crates/`, `docs/book/`, `docs/design/` (`just story-id-check`).
  Name issues as `driftsys/ridl#1489`.
- Plain literal English in comments and docs.
- Commits: Conventional Commits with a scope from `.git-std.toml`, ending with
  `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- Implementers run focused crate tests and clippy only; CI runs the full gate.

## Review Focus

1. A strict signal read at exactly `2 × period` is `Fresh`; at `2 × period + 1`
   µs it is `Stale { by: 1 }` (boundary). Task 1.
2. A period near `i64::MAX` doubles without overflow (saturates). Task 1.
3. A member never registered in the loopback still reads `Unbounded` (no change
   for existing programs). Task 2.
4. A `touch` (value unchanged) resets the consumer deadline and emits `Fresh`
   after `Stale`. Task 4.
5. An unsampled signal never yields `Stale` (deadline starts at first sample).
   Task 4.

---

## PR A — the bound and freshness on read

Branch `feat/1489-freshness-on-read` from `design/1489-consumer-timing` (carries
the spec and this plan).

### Task 1: The 2 × period bound in `ridl-rt`

**Files:**

- Modify: `crates/ridl-rt/src/contract.rs:444-470` (`Timing::staleness_bound`
  and its rustdoc), `Member::staleness_bound` rustdoc (~409)
- Modify: `crates/ridl-rt/src/sample.rs:98-122` (`Freshness::of` uses
  `timing.staleness_bound()`; rustdoc states the rule and why)
- Modify: `docs/specification/ridl-language-reference.md` §9.2, the freshness
  SLO paragraph: add that a strict `@X` signal is stale once its age passes
  `2 × X` (one lost sample tolerated)
- Test: `crates/ridl-rt/tests/freshness.rs`, `crates/ridl-rt/src/contract.rs`
  tests (544-589)

**Interfaces:**

- Produces: `pub const fn Timing::staleness_bound(&self) -> Option<Duration>` —
  `StrictPeriodic`: `max.map(|d| Duration(d.0.saturating_mul(2)))`; `Range`:
  `max`. `Freshness::of(&Envelope, Timestamp, Option<Timing>) -> Freshness`
  (signature unchanged).

- [ ] **Step 1: Change the tests first.** In
      `a_strict_period_is_the_staleness_bound` (freshness.rs:74-91), period
      10_000: assert `Fresh` at 10_000, `Fresh` at 20_000,
      `Stale { by: Duration(1) }` at 20_001, `Stale { by: Duration(500) }` at
      20_500. Add `a_huge_strict_period_saturates`: period `i64::MAX`, stamp 0,
      now `i64::MAX` → `Fresh`. In contract.rs tests, assert `staleness_bound()`
      of a strict 10 ms timing is `Some(Duration(20_000))` and of a range
      `[..500ms]` is `Some(Duration(500_000))`; the const-context use at ~589
      must still compile.
- [ ] **Step 2:** `cargo test -p ridl-rt --test freshness` and
      `cargo test -p ridl-rt --lib` → the strict cases FAIL on the assertion.
- [ ] **Step 3:** Implement as in Interfaces; update both rustdocs and §9.2.
- [ ] **Step 4:** `cargo test -p ridl-rt --all-features`,
      `cargo test -p ridl-rt --no-default-features`,
      `cargo clippy -p ridl-rt --all-features --all-targets -- -D warnings` →
      PASS.
- [ ] **Step 5:** Commit
      `feat(ridl-rt): tolerate one lost sample of a strict
  period in the staleness bound`.

### Task 2: Member timing table and freshness on read in `ridl-loopback`

**Files:**

- Modify: `crates/ridl-loopback/src/store.rs` (field
  `timings: BTreeMap<Key, Timing>`; `sample_of` and `unpublished` take `now` and
  the timing and call `Freshness::of`; reads at 479-495 and 601-632)
- Modify: `crates/ridl-loopback/src/lib.rs` (new method; doc at ~84),
  `crates/ridl-loopback/src/node.rs` if `Node` must forward it,
  `crates/ridl-loopback/tests/ports.rs:18` doc
- Test: `crates/ridl-loopback/tests/freshness.rs` (new)

**Interfaces:**

- Produces: `pub fn Loopback::register<I: ridl_rt::contract::Interface>(&self)`
  — records `member.timing` for every member of `I::MEMBERS` with a timing,
  keyed `(I::NUMBER, member.ordinal)`; calling it twice replaces the entries. A
  matching `Node` method only if `Node` exposes a per-catalog `Loopback`
  otherwise unreachable (builder's call; keep it additive).
- Freshness of an unpublished channel (`Init`, no stamp yet): `Unbounded` stays
  (there is no stamp to measure); state it in the rustdoc.

- [ ] **Step 1: Write the failing tests** in the new file, with an interface
      that has a strict `@10ms` signal and a range `@[..500ms]` signal,
      published through the loopback's writer and read through
      `SignalReader::read`:
  - `registered_strict_signal_is_fresh_until_two_periods`: publish, advance
    20_000 µs → `Fresh`; advance 1 more → `Stale { by: Duration(1) }`.
  - `registered_range_signal_is_stale_past_max`: publish, advance 500_001 →
    `Stale { by: Duration(1) }`.
  - `unregistered_member_stays_unbounded`: same publish without `register` →
    `Unbounded`.
  - `touch_refreshes_freshness`: stale, then touch and commit → `Fresh`.
  - `read_coherent_fills_freshness` (if `CoherentSignals` is implemented).
- [ ] **Step 2:** `cargo test -p ridl-loopback --test freshness` → FAIL (method
      missing, then wrong freshness).
- [ ] **Step 3:** Implement. Existing assertions of `Unbounded`
      (`tests/ports.rs:292`, `ridl-rt-conformance/src/lib.rs:80,531`) must still
      hold because they register nothing; update their prose only where it now
      reads false.
- [ ] **Step 4:** `cargo test --locked -p ridl-loopback`,
      `--no-default-features --features node`, `--features debug`;
      `cargo test --locked -p ridl-rt-conformance --features debug`; clippy as
      in the justfile lint recipe for ridl-loopback → PASS.
- [ ] **Step 5:** Commit
      `feat(ridl-loopback): fill freshness on read from
  registered member timings`.

PR A closes nothing (`Refs #1489`). Before opening: `just fmt-check`,
`just freeze-check`, `just story-id-check`, `just doc-path-check`.

---

## PR B — the consumer stream

Branch `feat/1489-consumer-stream` from `main` after PR A merges.

### Task 3: `SignalWake` in `ridl-rt` and the loopback

**Files:**

- Modify: `crates/ridl-rt/src/port.rs` (trait after `ScannableSignals`, module
  doc list at top)
- Modify: `crates/ridl-loopback/src/store.rs` (`commit` collects signal wakers
  per interface; storage `BTreeMap<InterfaceNo, Vec<Waker>>`, taken on commit),
  `crates/ridl-loopback/src/handle.rs` (the writer path wakes after releasing
  the lock, as `raise` does), `crates/ridl-loopback/src/lib.rs` (impl for
  `Loopback` and for the reader handle)
- Test: `crates/ridl-loopback/tests/signal_wake.rs` (new)

**Interfaces:**

- Produces:
  `pub trait SignalWake: SignalReader { fn wake_on_publish(&self,
  iface: InterfaceNo, waker: &Waker); }`,
  implemented by `Loopback` (and the attachment type a consumer gets from
  `attach()`).

- [ ] **Step 1: Tests:** `commit_wakes_a_registered_waker` (counting waker,
      set+commit → woken once); `touch_and_invalidate_wake`;
      `other_interface_does_not_wake`; `waker_fires_once` (second commit without
      re-register → not woken again).
- [ ] **Step 2:** run → FAIL (trait missing).
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** loopback test runs and clippy as in Task 2;
      `cargo test -p ridl-rt --all-features` → PASS.
- [ ] **Step 5:** Commit
      `feat(ridl-rt): wake a consumer when a signal is
  published`.

### Task 4: The consumer core (thread-free) in `ridl-rt-timed`

**Files:**

- Create: `crates/ridl-rt-timed/src/consumer/mod.rs` (item type, public API
  re-exports), `crates/ridl-rt-timed/src/consumer/core.rs` (deadline logic)
- Modify: `crates/ridl-rt-timed/src/lib.rs` (module behind `std`, crate doc
  section "Consumer side", including the event TTL limit: an occurrence held in
  the producer's queue is stamped when sent, so a check on the stamp can accept
  it up to about `2 × max` after it was raised, until a raised-at stamp exists,
  driftsys/ridl#1489)
- Test: unit tests in `core.rs`

**Interfaces:**

- Produces:
  ```rust
  #[non_exhaustive]
  pub enum Update {
      Sample { ord: Ordinal, sample: RawSample, bytes: Vec<u8> },
      Occurrence { occurrence: RawOccurrence, bytes: Vec<u8> },
      Stale { ord: Ordinal },
      Fresh { ord: Ordinal },
  }
  pub(crate) struct Core { /* per signal: bound, last stamp, stale flag */ }
  impl Core {
      pub(crate) fn new(members: &'static [Member]) -> Core;
      pub(crate) fn on_sample(&mut self, ord: Ordinal, stamp: Timestamp) -> Option<Update>; // Fresh if it was stale
      pub(crate) fn next_deadline(&self) -> Option<Timestamp>;
      pub(crate) fn due(&mut self, now: Timestamp, out: &mut Vec<Update>);  // Stale for each passed deadline, once
  }
  ```
  Bound from `Timing::staleness_bound()`; a signal with no bound has no
  deadline; deadline = `stamp + bound`, `Stale` when `now > deadline`.

- [ ] **Step 1: Tests:** `no_deadline_before_first_sample`;
      `stale_once_past_deadline` (due at deadline → nothing; at deadline+1 → one
      `Stale`; again → nothing); `sample_after_stale_yields_fresh`;
      `touch_with_same_value_resets_deadline` (on_sample with a new stamp moves
      `next_deadline`); `strict_uses_two_periods`;
      `unbounded_member_never_stale`.
- [ ] **Step 2:** `cargo test -p ridl-rt-timed --lib consumer` → FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** `cargo test -p ridl-rt-timed` (default,
      `--no-default-features`, `--all-features`); clippy for both feature sets →
      PASS.
- [ ] **Step 5:** Commit
      `feat(ridl-rt-timed): track the staleness deadlines of
  a consumer`.

### Task 5: Blocking and async consumer streams

**Files:**

- Create: `crates/ridl-rt-timed/src/consumer/blocking.rs`,
  `crates/ridl-rt-timed/src/consumer/stream.rs` (behind `tokio`)
- Modify: `crates/ridl-rt-timed/src/lib.rs` (extension trait export; crate doc
  example), `crates/ridl-rt-timed/Cargo.toml` (`futures-core` optional, enabled
  by `tokio`)
- Test: `crates/ridl-rt-timed/tests/consumer_blocking.rs`,
  `crates/ridl-rt-timed/tests/consumer_tokio.rs`

**Interfaces:**

- Consumes: `Core`, `Update` (Task 4); `SignalWake` (Task 3).
- Produces:
  ```rust
  pub trait ConsumeExt: SignalReader + SignalWake + EventSource + Wakeable + Clock + Sized {
      fn consume<I: Interface>(self) -> Result<Consumer<I, Self>, SubscribeError>; // subscribes every event of I
  }
  impl<I, P> Consumer<I, P> {
      pub fn try_next(&mut self) -> Option<Update>;          // non-blocking: drains events, new samples, due Stale
      pub fn next_blocking(&mut self) -> Update;             // std; waits on wakers and the next deadline
      pub fn port(&self) -> &P;
  }
  #[cfg(feature = "tokio")]
  impl<I, P: Unpin> futures_core::Stream for Consumer<I, P> { type Item = Update; }
  ```
  New samples are found by reading every bounded or watched signal after a
  `wake_on_publish` wake and comparing the envelope `seq`/stamp with the last
  seen. The real-time wait for a deadline is `deadline − port.now()` µs; on
  wake, decisions use `port.now()` again (spec §9 C1). A value already held at
  construction yields `Sample` on the first call (spec §9 C5).

- [ ] **Step 1: Tests** with `ridl-loopback` (virtual clock; drive with
      `try_next` after `advance`): `held_value_yields_sample_first`;
      `silent_producer_goes_stale` (publish strict @10ms, advance 20_001 →
      `Stale`); `next_sample_yields_fresh_then_sample` (order: `Fresh`, then
      `Sample`); `event_occurrence_is_yielded`; tokio test with paused time and
      a provider task publishing, the consumer `Stream` yielding `Sample` items
      (`StreamExt` from tokio-stream or a hand poll; no new non-dev dependency).
- [ ] **Step 2:** run → FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** `cargo test -p ridl-rt-timed` (three feature sets); clippy;
      `cargo check -p ridl-rt-timed --no-default-features --target
  thumbv7em-none-eabihf`
      → PASS.
- [ ] **Step 5:** Commit
      `feat(ridl-rt-timed): stream signal values, event
  occurrences and staleness to a consumer`.

PR B: `Closes #1489`. Before opening: `just fmt-check`, `just freeze-check`,
`just compat-check` (dev-dependency rule for ridl-rt-timed),
`just story-id-check`, `just doc-path-check`. Update the "Later" list of
`docs/archive/2026-11-26-timed-producer-design.md` §11 to say the consumer side
landed (keep the raised-at stamp item).

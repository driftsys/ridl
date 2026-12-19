# Raise Time of Queued Events and the Loopback Clock Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** A queued event occurrence carries the time the program raised it, and
the loopback can stamp from a real-time or a supplied clock.

**Architecture:** `ridl-rt` gains an additive extension trait `EventRaiseAt`
(the `SignalWake` pattern) and a `RaiseError` variant. The loopback implements
it and gains a clock source. `ridl-rt-timed` reads `port.now()` at raise and
sends every occurrence with `raise_at`.

**Tech Stack:** Rust (workspace crates `ridl-rt`, `ridl-loopback`,
`ridl-rt-timed`, `ridl-rt-conformance`), cargo-semver-checks freeze dumps.

**Spec:**
`docs/superpowers/specs/2026-11-30-raise-at-and-runtime-clock-design.md`

## Global Constraints

- No change to `Clock`, `EventSink::raise`, or any existing trait signature; no
  frame change (spec §4).
- `ridl-rt` stays `no_std`; the new trait allocates nothing.
- Published crates keep edition 2021 and the MSRV in `crates/ridl-rt/Cargo.toml`
  (`just compat-check`).
- Public API additions update the freeze dumps (`cargo xtask freeze update`) and
  pass cargo-semver-checks as additive.
- A runtime never accepts a stamp later than its `now()`; per
  `(interface,
  ordinal)` stamps never go backwards; the first occurrence is
  free; an equal stamp is accepted (spec §8.1, C3).
- System clock to TAI: TAI = UTC + 37 s; the loopback never returns a time
  earlier than the last it returned (spec §8.4).
- Existing loopback and `Node` constructors keep the manual clock (C4).
- Prose plain and literal; no story ids in crates/ or docs/book|design|technotes
  (`just story-id-check`).
- Conventional Commits with a scope from `.git-std.toml`; trailer
  `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Review Focus

1. A burst throttled under `@[50ms..500ms]`: every delivered occurrence carries
   the stamp of its raise, not of its send → Task 4, test
   `a_throttled_burst_keeps_the_raise_stamps`.
2. The runtime clock steps backwards between two raises (a manual clock cannot,
   a supplied clock can): the loopback refuses the earlier stamp and raises
   nothing; the timed producer reports the error and drops the occurrence → Task
   2 conformance test plus Task 4 test
   `a_refused_raise_at_drops_the_occurrence_and_reports_it`.
3. A supplied clock that returns a time earlier than before: the loopback's
   `now()` does not go backwards → Task 3, test
   `a_clock_source_that_steps_back_never_moves_now_back`.
4. `advance` called on a system or supplied clock panics with a message naming
   the source → Task 3, test `advance_on_a_system_clock_panics`.
5. A signal published on a system-clock loopback becomes `Stale` after real time
   passes, with no `advance` → Task 3, test
   `a_system_clock_loopback_ages_a_signal_in_real_time`.

---

### Task 1: `EventRaiseAt` and its refusal in `ridl-rt`

**Files:**

- Modify: `crates/ridl-rt/src/port.rs` (new trait after `EventSink`, ~line 239;
  new `RaiseError` variant at ~line 1041; forwarding impl for `&mut P` beside
  the `EventSink` one at ~line 1231; `Clock` rustdoc at ~line 72)
- Modify: freeze dumps under `freeze/` (regenerated)
- Test: `crates/ridl-rt/tests/raise_at.rs` (create)

**Interfaces:**

- Produces:
  - `pub trait EventRaiseAt: EventSink { fn raise_at(&mut self, iface: InterfaceNo, ord: Ordinal, bytes: &[u8], trace: Option<TraceContext>, stamp: Timestamp) -> Result<(), RaiseError>; }`
  - `RaiseError::InvalidStamp` (unit variant): the stamp is later than the
    runtime's clock, or earlier than the previous stamp on the channel. Nothing
    is raised.
  - `impl<P: EventRaiseAt + ?Sized> EventRaiseAt for &mut P`

- [ ] **Step 1: Write the failing test** `a_borrowed_port_forwards_raise_at`: a
      test-local port that records the `stamp` it receives; calling `raise_at`
      through `&mut port` records `Timestamp(42)`.
- [ ] **Step 2: Run** `cargo test -p ridl-rt --test raise_at`. Expected: FAIL,
      `EventRaiseAt` not found.
- [ ] **Step 3: Add the trait, the variant and the forwarding impl.** Rustdoc of
      the trait states the rules of the Global Constraints (later than `now()`
      refused, earlier than the previous stamp on `(interface, ordinal)`
      refused, first free, equal accepted) and that `raise` means
      `raise_at(…, now())`. Rustdoc of `Clock` gains the guidance of spec §6 (no
      step backwards, cheap, no blocking or failure, arbitrary gPTP time scale,
      behaviour before synchronization is the implementer's), without changing
      the trait.
- [ ] **Step 4: Run** the test (PASS), then `cargo xtask freeze update` and
      `just freeze-check`. Expected: the dump gains the trait and the variant
      only.
- [ ] **Step 5: Commit**
      `feat(ridl-rt): add EventRaiseAt to raise an event with
      its raise time`.

### Task 2: The loopback implements `EventRaiseAt`, and its conformance tests

**Files:**

- Modify: `crates/ridl-loopback/src/store.rs` (`raise` at ~line 772 takes the
  stamp; a `last_event_stamp: BTreeMap<(InterfaceNo, Ordinal), Timestamp>`)
- Modify: `crates/ridl-loopback/src/lib.rs` (impl for `Loopback`, beside
  `EventSink` at ~line 599), `src/handle.rs` (impl for `SinkHandle`, ~line 426),
  `src/node/attachment.rs` (impl for `Attachment`, ~line 137)
- Create: `crates/ridl-rt-conformance/src/raise_at.rs`
- Modify: `crates/ridl-rt-conformance/src/lib.rs` (a `raise_at` flag in
  `suite!`, following `signal_wake` at ~lines 143, 347, 614, 692)
- Modify: `crates/ridl-loopback/tests/conformance.rs` (add `raise_at` to the
  three `suite!` lines)

**Interfaces:**

- Consumes: Task 1's `EventRaiseAt` and `RaiseError::InvalidStamp`.
- Produces: the conformance flag `raise_at`.

- [ ] **Step 1: Write the conformance tests** in `raise_at.rs`, each over the
      factory's runtime with one subscribed event:
  - `raise_at_delivers_the_given_stamp`: after `advance` to 1 000 µs,
    `raise_at(…, Timestamp(400))` is delivered with stamp 400.
  - `a_stamp_later_than_now_is_refused`: `raise_at(…, now + 1)` returns
    `Err(InvalidStamp)` and nothing is delivered.
  - `a_stamp_earlier_than_the_previous_is_refused`: stamps 500 then 400 on the
    same event: second is `Err(InvalidStamp)`, one occurrence delivered.
  - `an_equal_stamp_is_accepted`: 500 then 500, both delivered.
  - `the_order_rule_is_per_event`: 500 on event A, then 400 on event B, both
    delivered.
  - `a_refused_stamp_draws_no_sequence_number`: after a refusal, the next
    accepted occurrence has the next `seq`.
  - `raise_follows_the_same_rule`: `raise_at(…, 500)` then, with `now` still
    500, `raise` is accepted (equal).
- [ ] **Step 2: Run** `cargo test -p ridl-loopback --test conformance`.
      Expected: FAIL (trait not implemented).
- [ ] **Step 3: Implement.** `Store::raise` takes `stamp: Timestamp`; it checks
      the rules before `admit` draws a sequence number; `raise` passes
      `self.now`. The three handles forward to it.
- [ ] **Step 4: Run** `cargo test -p ridl-loopback --features node` and
      `--features debug`, and
      `cargo test -p ridl-rt-conformance --features
      debug`. Expected:
      PASS.
- [ ] **Step 5: Commit**
      `feat(ridl-loopback): raise an event with a given
      stamp`.

### Task 3: The loopback clock source

**Files:**

- Create: `crates/ridl-loopback/src/clock.rs`
- Modify: `crates/ridl-loopback/src/store.rs` (`now`/`advance` at ~lines 474-481
  read the source), `src/lib.rs` (constructors, re-export), `src/node.rs`
  (`from_descriptor` keeps manual; a new constructor takes a source)
- Modify: `docs/design/ridl-loopback.md` (the clock)
- Test: `crates/ridl-loopback/tests/clock.rs` (create)

**Interfaces:**

- Produces:
  - `pub enum ClockSource { Manual, System, Supplied(Box<dyn Clock + Send + Sync>) }`
  - `Loopback::with_clock(catalog: CatalogRef, clock: ClockSource) -> Self`
    (`Loopback::new` is `with_clock(catalog, ClockSource::Manual)`)
  - `Node::from_descriptor_with_clock(bytes: &'static [u8], machine: &str,
    clock: impl Fn() -> ClockSource) -> Result<Node, NodeError>`
    (one source per store; `from_descriptor` passes `|| ClockSource::Manual`)
  - `pub const TAI_MINUS_UTC: Duration = Duration(37_000_000);`

- [ ] **Step 1: Write the failing tests:**
  - `a_system_clock_reads_tai`: `now()` is within 1 s of `SystemTime::now()`
    since `UNIX_EPOCH` in µs plus 37 000 000.
  - `a_system_clock_loopback_ages_a_signal_in_real_time`: a strict 1 ms signal
    (registered with `register`) published, then a 3 ms sleep, reads `Stale`.
  - `a_supplied_clock_is_read`: a supplied clock returning 7 000 gives
    `now() == Timestamp(7_000)`.
  - `a_clock_source_that_steps_back_never_moves_now_back`: a supplied clock
    returning 9 000 then 8 000: the second `now()` is 9 000.
  - `advance_on_a_system_clock_panics`: `#[should_panic(expected = "advance")]`;
    the message names the source.
  - `the_manual_clock_is_the_default`: `Loopback::new` starts at 0 and moves
    only on `advance`.
- [ ] **Step 2: Run** `cargo test -p ridl-loopback --test clock`. Expected:
      FAIL.
- [ ] **Step 3: Implement** `clock.rs`. The store keeps the last value returned
      and returns the larger of it and the source's value. If `now` needs
      mutation under the existing store lock, change the store's `now` to take
      `&mut self`; do not add a second lock.
- [ ] **Step 4: Run** the crate tests with `--features node` and
      `--features debug`, clippy `-D warnings`. Expected: PASS.
- [ ] **Step 5: Commit**
      `feat(ridl-loopback): stamp from a system or supplied
      clock`.

### Task 4: The timed producer sends with the raise time

**Files:**

- Modify: `crates/ridl-rt-timed/src/engine/mod.rs` (`on_raise` at ~line 210
  keeps a `raised_at: Timestamp` with the occurrence), `src/timed.rs` (~lines
  269-340: bound `W: EventSink + EventRaiseAt + Clock`; read `self.shared`'s
  port `now()` once at raise; the immediate send at ~line 334 uses `raise_at`),
  `src/shared.rs` (the deferred `Send::Raise` at ~line 73 carries and passes the
  stamp)
- Modify: the test port of `crates/ridl-rt-timed/src/tests/` and
  `tests/support/` (implement `EventRaiseAt` and `Clock`, recording stamps)
- Test: `crates/ridl-rt-timed/src/tests/port.rs` and `tests/blocking.rs`

**Interfaces:**

- Consumes: Task 1's trait and variant; Task 2's loopback implementation (for
  integration tests over the loopback).

- [ ] **Step 1: Write the failing tests:**
  - `a_throttled_burst_keeps_the_raise_stamps`: under `@[50ms..500ms]`, with the
    port clock at 0, raise 10 occurrences at once; drive the producer's
    monotonic clock to 500 ms; every occurrence the inner port receives has
    stamp 0.
  - `an_immediate_send_uses_raise_at`: one raise with the port clock at 1 234
    reaches the inner port through `raise_at` with stamp 1 234.
  - `a_refused_raise_at_drops_the_occurrence_and_reports_it`: the inner port
    answers `InvalidStamp` to a deferred send; the occurrence is not retried and
    the error is reported through the existing deferred-error path.
  - Over the loopback (`tests/blocking.rs`):
    `a_queued_occurrence_past_max_is_refused_by_the_consumer_ttl`: an occurrence
    queued long enough that `raise time + max` has passed at delivery is
    discarded by the consumer (ridl §5.2), where with the send stamp it was
    accepted.
- [ ] **Step 2: Run** `cargo test -p ridl-rt-timed --all-features`. Expected:
      FAIL.
- [ ] **Step 3: Implement** per spec §8.2 and calls C1, C2. The throttle
      deadlines and the lifetime drop stay on `shared.now()`.
- [ ] **Step 4: Run** `cargo test -p ridl-rt-timed --all-features` and
      `--no-default-features`, clippy for both. Expected: PASS.
- [ ] **Step 5: Commit**
      `feat(ridl-rt-timed): send a queued event with its
      raise time`.

### Task 5: Remove D-29 from the records

**Files:**

- Modify: `docs/specification/ridl-language-reference.md` §9 (the D-29
  deviation), the `TimedConsumer` rustdoc in
  `crates/ridl-rt-timed/src/consumer/mod.rs`, the `ridl-rt-timed` crate docs,
  `docs/archive/2026-11-26-timed-producer-design.md` (mark D-29 resolved, ~lines
  530 and 699), `docs/design/ridl-rt.md` (the new trait), ADR-0020's documents
  table if it lists the port traits, `AGENTS.md` if it describes the event path.

- [ ] **Step 1:**
      `grep -rn "D-29\|stamped when.*sent\|stamped at send\|2 × max\|2 × \`max\`"
      docs crates AGENTS.md` and list every statement the change makes false.
- [ ] **Step 2:** Correct each one in place; a dated ADR amendment is not
      edited, a new dated note is added instead.
- [ ] **Step 3: Run** `just link-check doc-path-check story-id-check` (one
      recipe at a time) and `prim fmt`. Expected: PASS.
- [ ] **Step 4: Commit**
      `docs(docs): remove the send-time stamp deviation of
      queued events`.

## Staging

Everything lands before the next release (owner, 2026-11-30), so that
`ridl-rt-timed`, first released in it, ships with the `EventRaiseAt + Clock`
bound and no later release breaks it. One PR, Tasks 1 to 5 in order.

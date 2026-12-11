# Timing slack implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** A consumer tolerance (allowance ratio, allowance floor, periodic
factor) that every runtime of this repository applies to the staleness bound of
a signal, with one default per runtime and an override per signal, and a
producer margin for one member.

**Architecture:** One value type and one rule in `ridl-rt` (`Tolerance`,
`staleness_bound_with`, `Freshness::of_with`). The loopback, the `Node`, the
consumer stream of `ridl-rt-timed` and the provided signals of the WebSocket
server hold a tolerance and call that rule. The consumer stream reads its
tolerance from the port through a provided method of `SignalReader`. The
existing bound functions keep their exact result.

**Tech stack:** Rust, edition 2021 for the runtime crates, `no_std` in `ridl-rt`
and `ridl-rt-timed`; `cargo test`, `cargo clippy`.

**Spec:** `docs/wip/2026-12-11-timing-slack-design.md`. Read it before a task.

## Global constraints

- `allowance = max(allowance_ratio × max, allowance_floor)`, with `max = X` for
  a strict signal. Range bound: `max + allowance`. Strict bound:
  `factor × X + allowance`. No `max`: no bound.
- `Tolerance::DEFAULT`: ratio 0.10, floor 10 ms, factor 2. `Tolerance::EXACT`:
  ratio 0, floor 0, factor 2.
- `Timing::staleness_bound`, `Member::staleness_bound` and `Freshness::of` keep
  their signatures and their results.
- Every API change is additive. `TimingOptions` stays `Copy`. No frozen item is
  removed or changed (`just freeze-check` is the gate; CI runs it).
- `ridl-rt` is `no_std` with no allocation in this code: no `f32::round`, no
  `Vec`. The `_with` functions are `const fn`.
- Every operation saturates; none panics on overflow.
- The time to live of an event does not change.
- Existing tests that assert the exact rule through a runtime set
  `Tolerance::EXACT` on that runtime; they are not rewritten.
- Prose (rustdoc, comments, commit messages, docs) is plain literal English, and
  names no story, stage or plan task. Rustdoc that states "`max`, or twice the
  period" stays true for the functions that keep the exact rule.
- Commits follow Conventional Commits with the crate as scope
  (`feat(ridl-rt): ...`). Each ends with the trailer
  `Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>`.
- An implementer runs the tests and clippy of the crates the task touches, not
  `just build`; CI runs the full gate.

## Review focus

1. A tolerance set after a port was attached or split: every handle of the same
   loopback must apply it on its next read (Task 2 test
   `tolerance_set_after_attach_applies_to_every_handle`).
2. A bound near `i64::MAX` microseconds with a ratio or a factor: the result
   saturates and does not wrap (Task 1 test `bound_saturates`).
3. A wrapper around a port (`&P`, `&mut P`, `Borrowed`, the attachment of a
   `Node`): the stream must read the runtime's tolerance through it, not the
   trait default (Task 1 forwarding test, Task 2 test
   `attachment_forwards_tolerance`, Task 3 test
   `stream_agrees_with_read_at_the_bound`).
4. Values a caller may pass by mistake: a negative ratio, a negative floor, a
   factor of 0.999, `NaN`, infinity. Each is refused when set (Task 1 test
   `setters_refuse_invalid_values`).
5. An override of one signal followed by a second `register` of its interface:
   the override remains (Task 2 test `override_survives_register`).

---

## Pull request 1: the consumer side

Branch `feat/timing-slack`, which holds the design and this plan.

### Task 1: the rule and the port method (`ridl-rt`)

**Files:**

- Modify: `crates/ridl-rt/src/contract.rs` (`Tolerance`, `ToleranceError`,
  `Timing::staleness_bound_with`, `Member::staleness_bound_with`)
- Modify: `crates/ridl-rt/src/sample.rs` (`Freshness::of_with`)
- Modify: `crates/ridl-rt/src/port.rs` (`SignalReader::tolerance`, forwarded by
  the impls for `&P`, `&mut P` and `Borrowed`)
- Test: `crates/ridl-rt/tests/tolerance.rs` (new),
  `crates/ridl-rt/tests/port_forwarding.rs`

**Interfaces — produces:**

```rust
// ridl_rt::contract
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tolerance { /* ratio and factor in thousandths (u32), floor in microseconds (i64) */ }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ToleranceError { NegativeRatio, NegativeFloor, FactorBelowOne, NotFinite }
impl Tolerance {
    pub const DEFAULT: Tolerance;
    pub const EXACT: Tolerance;
    pub fn allowance_ratio(self, ratio: f32) -> Result<Self, ToleranceError>;
    pub fn allowance_floor(self, floor: Duration) -> Result<Self, ToleranceError>;
    pub fn periodic_factor(self, factor: f32) -> Result<Self, ToleranceError>;
}
impl Timing { pub const fn staleness_bound_with(&self, tolerance: &Tolerance) -> Option<Duration>; }
impl Member { pub const fn staleness_bound_with(&self, tolerance: &Tolerance) -> Option<Duration>; }
// ridl_rt::sample
impl Freshness {
    pub fn of_with(envelope: &Envelope, now: Timestamp, timing: Option<Timing>, tolerance: &Tolerance) -> Freshness;
}
// ridl_rt::port, a provided method of SignalReader
fn tolerance(&self, iface: InterfaceNo, ordinal: Ordinal) -> Tolerance { Tolerance::EXACT }
```

`Duration` is `ridl_rt::sample::Duration(pub i64)`, in microseconds.
`ToleranceError` implements `Display`, and `core::error::Error` if the other
errors of the crate do.

- [ ] **Step 1: Write the failing tests** in
      `crates/ridl-rt/tests/tolerance.rs`, with a `Timing` built as the existing
      `tests/freshness.rs` builds one:

  - `default_bounds`: with `Tolerance::DEFAULT`, `@[10ms..50ms]` gives
    `Duration(60_000)`, `@[100ms..1s]` gives `Duration(1_100_000)`, strict
    `@10ms` gives `Duration(30_000)`, strict `@1s` gives `Duration(2_100_000)`,
    and a timing with no `max` gives `None`.
  - `exact_equals_existing`: for each of those timings,
    `staleness_bound_with(&Tolerance::EXACT) == staleness_bound()`, and
    `Freshness::of_with(.., &Tolerance::EXACT) == Freshness::of(..)` at the
    bound, one microsecond before and one after.
  - `factor_and_floor`: strict `@100ms` with factor 1.5, ratio 0, floor 20 ms
    gives `Duration(170_000)`; with factor 2.5, ratio 0, floor 0 gives
    `Duration(250_000)`.
  - `freshness_at_the_bound`: range `@[100ms..1s]` with `DEFAULT`: an age of 1
    100 000 µs is `Fresh`, an age of 1 100 001 µs is
    `Stale { by: Duration(1) }`.
  - `setters_refuse_invalid_values`: ratio `-0.1` gives `NegativeRatio`; floor
    `Duration(-1)` gives `NegativeFloor`; factor `0.9994` gives
    `FactorBelowOne`; factor `0.9996` is accepted and equals factor `1.0`;
    `f32::NAN` and `f32::INFINITY` give `NotFinite` for both the ratio and the
    factor.
  - `bound_saturates`: `max = Duration(i64::MAX)` with `DEFAULT`, range and
    strict, gives `Some(Duration(i64::MAX))`.
  - `bound_is_const`:
    `const B: Option<Duration> =
    TIMING.staleness_bound_with(&Tolerance::DEFAULT);`
    compiles.
  - In `tests/port_forwarding.rs`, following its existing pattern: a double
    whose `tolerance` returns a value that is neither `DEFAULT` nor `EXACT` is
    read back unchanged through `&P`, `&mut P` and `Borrowed`; a double that
    does not override the method returns `Tolerance::EXACT`.

- [ ] **Step 2: Run**
      `cargo test -p ridl-rt --test tolerance --test
      port_forwarding`.
      Expected: it does not compile (`Tolerance` not found).
- [ ] **Step 3: Implement** the interfaces above. Rounding to thousandths is
      `(x * 1000.0 + 0.5) as u32` after the checks for finite and for the sign;
      the lower limit of the factor is checked on the rounded value. The
      products use `i128` and are clamped to `i64`. The existing functions are
      not edited, except that they may call the `_with` function with `EXACT`.
- [ ] **Step 4: Run** `cargo test -p ridl-rt` and
      `cargo test -p ridl-rt --all-features`, then
      `cargo clippy -p ridl-rt --all-targets --all-features -- -D warnings` and
      `cargo check -p ridl-rt --no-default-features --features debug --target
      thumbv7em-none-eabihf`.
      Expected: all pass.
- [ ] **Step 5: Commit**
      `feat(ridl-rt): add a consumer tolerance to the
      staleness bound`.

### Task 2: freshness on read (`ridl-loopback`)

**Files:**

- Modify: `crates/ridl-loopback/src/store.rs` (the tolerances, their lookup, the
  two read paths that call `sample_of`)
- Modify: `crates/ridl-loopback/src/lib.rs`, `src/handle.rs`, `src/node.rs`,
  `src/node/attachment.rs`
- Test: `crates/ridl-loopback/tests/tolerance.rs` (new); existing tests that
  assert the exact rule (`tests/freshness.rs`, `tests/clock.rs`, the tests of
  `src/node.rs`, and any other that fails)

**Interfaces:**

- Consumes: Task 1.
- Produces:

```rust
impl<E> Loopback<E> {
    pub fn set_tolerance(&self, tolerance: Tolerance);
    pub fn register_with<I: Interface>(&self, tolerance: Tolerance);   // same bounds and return as `register`
    pub fn set_signal_tolerance<M: Signal>(&self, tolerance: Tolerance);
    pub fn set_signal_tolerance_at(&self, iface: InterfaceNo, ordinal: Ordinal, tolerance: Tolerance);
}
impl Node {
    pub fn set_tolerance(&self, tolerance: Tolerance);
    pub fn set_signal_tolerance<M: Signal>(&self, tolerance: Tolerance) -> Result<(), NodeError>;
    pub fn set_signal_tolerance_at(&self, catalog: &CatalogRef, iface: InterfaceNo, ordinal: Ordinal,
        tolerance: Tolerance) -> Result<(), NodeError>;
}
```

`SignalReader::tolerance` is implemented by `Loopback<E>` and `ReaderHandle<E>`
(they return the value the store resolves) and forwarded by `Attachment`.
`NodeError` is `#[non_exhaustive]`; the absent store is a new variant of it.

The store resolves a tolerance in this order: the override of
`(iface, ordinal)`, else the tolerance of `iface`, else the default of the
store, which starts as `Tolerance::DEFAULT`. `register` clears the timings of an
interface as it does today and clears no tolerance. `register_with` sets the
tolerance of the interface.

- [ ] **Step 1: Write the failing tests** in `tests/tolerance.rs`, with the
      interface and helpers `tests/freshness.rs` uses and a manual clock:

  - `default_is_applied`: a range signal `@[100ms..1s]`, registered with
    `register`, is `Fresh` at an age of 1.1 s and `Stale { by: Duration(1) }`
    one microsecond later.
  - `lookup_order`: default set to `EXACT`, interface registered with a floor of
    50 ms and ratio 0, one signal overridden with a floor of 200 ms and ratio 0.
    The overridden signal is fresh until `max + 200 ms`; another signal of the
    interface until `max + 50 ms`; a signal of a second interface until `max`.
  - `override_survives_register`: after the override, `register::<I>()` again;
    the bound of the signal is unchanged.
  - `tolerance_set_after_attach_applies_to_every_handle`: attach or split first,
    call `set_tolerance(EXACT)` on the loopback, then read through the handle:
    stale one microsecond after `max`.
  - `port_reports_its_tolerance`: `SignalReader::tolerance` of the loopback and
    of a reader handle returns the resolved value for an overridden signal, for
    a signal of a registered interface and for an unknown signal (the default).
  - `attachment_forwards_tolerance`: on a `Node`, after `set_tolerance` with a
    floor of 50 ms and ratio 0, an attachment's `tolerance` returns that value
    and its read is fresh until `max + 50 ms`.
  - `node_override_needs_a_store`: `set_signal_tolerance_at` with a catalog the
    node does not hold returns an error.

- [ ] **Step 2: Run** `cargo test -p ridl-loopback --test tolerance`. Expected:
      it does not compile.
- [ ] **Step 3: Implement.** Both read paths pass the resolved tolerance to
      `Freshness::of_with`.
- [ ] **Step 4: Run** `cargo test -p ridl-loopback`. For each existing test that
      now fails because it asserts the exact rule, set `Tolerance::EXACT` on the
      runtime at the start of the test (one line, or in the shared helper).
      Change no assertion.
- [ ] **Step 5: Run** `cargo test -p ridl-loopback --features node`,
      `cargo test -p ridl-loopback --features debug`, and
      `cargo clippy -p ridl-loopback --all-targets --features node -- -D
      warnings`.
      Expected: all pass.
- [ ] **Step 6: Commit**
      `feat(ridl-loopback): apply a tolerance to the
      freshness of a read`.
      The body states the behaviour change, with a `BREAKING CHANGE:` footer:
      with nothing set, a signal read from a loopback or a `Node` becomes
      `Stale` later, by `max(0.10 × max, 10 ms)`.

### Task 3: the consumer stream (`ridl-rt-timed`)

**Files:**

- Modify: `crates/ridl-rt-timed/src/consumer/mod.rs`, `src/consumer/core.rs`,
  `src/lib.rs` (export and crate documentation)
- Test: `crates/ridl-rt-timed/tests/consumer_blocking.rs`, the unit tests of
  `src/consumer/core.rs`

**Interfaces:**

- Consumes: Task 1; Task 2 for the agreement test (the dev-dependency on
  `ridl-loopback`, if the crate's tests do not already have one, is added).
- Produces:

```rust
pub struct ConsumeOptions<I: Interface> { /* private */ }
impl<I: Interface> Default for ConsumeOptions<I>;
impl<I: Interface> ConsumeOptions<I> {
    pub fn tolerance(self, tolerance: Tolerance) -> Self;                       // every signal of I
    pub fn signal<M: Signal<Iface = I>>(self, tolerance: Tolerance) -> Self;    // one signal
}
// provided method of ConsumeExt
fn consume_with<I: Interface>(self, options: ConsumeOptions<I>)
    -> Result<TimedConsumer<I, Self>, SubscribeError>;
```

The tolerance of a signal is: its entry in the options, else the `tolerance` of
the options, else `port.tolerance(I::NUMBER, ordinal)`, read once when the
consumer is built. `consume` is `consume_with` with the default options.

- [ ] **Step 1: Write the failing tests:**

  - Unit tests in `core.rs`: a core built with a floor of 50 ms and ratio 0 for
    a range signal `@[100ms..1s]` reports `Stale` at `stamp + 1_050_001` µs and
    not at `stamp + 1_050_000` µs; a strict `@100ms` signal with factor 1.5,
    ratio 0, floor 0 at `stamp + 150_001` µs.
  - `stream_follows_the_port`: over a loopback with `set_tolerance` of a 50 ms
    floor and ratio 0, `consume::<I>()` yields `Stale` only after `max + 50 ms`.
  - `options_override_the_port`: the same loopback, `consume_with` with
    `.tolerance(Tolerance::EXACT)`: `Stale` after `max`. With `.signal::<M>(..)`
    for one signal, only that signal changes.
  - `stream_agrees_with_read_at_the_bound`: one tolerance on the loopback; at
    the bound, the read is `Fresh` and the stream yields no `Stale`; one
    microsecond later the read is `Stale { by: Duration(1) }` and the stream
    yields `Stale`. Repeat with the port borrowed (`&port` or `Borrowed`).

- [ ] **Step 2: Run** `cargo test -p ridl-rt-timed --all-features`. Expected: it
      does not compile.
- [ ] **Step 3: Implement.** `Core::new` takes the tolerance of each ordinal
      from its caller; it does not read a port.
- [ ] **Step 4: Run** `cargo test -p ridl-rt-timed --all-features`,
      `cargo test -p ridl-rt-timed --no-default-features`,
      `cargo clippy -p ridl-rt-timed --all-targets --all-features -- -D
      warnings`
      and
      `cargo check -p ridl-rt-timed --no-default-features --target
      thumbv7em-none-eabihf`.
      A test double that does not override `tolerance` keeps the exact rule, so
      existing tests pass unchanged; one that runs over a loopback sets
      `Tolerance::EXACT` on it.
- [ ] **Step 5: Commit**
      `feat(ridl-rt-timed): take the tolerance of the
      consumer stream from the port`,
      with a `BREAKING CHANGE:` footer for the stream over a loopback or a
      `Node`.

### Task 4: the provided signals of the WebSocket server (`ridl-transport-ws`)

**Files:**

- Modify: `crates/ridl-transport-ws/src/server/members.rs`,
  `src/server/provided/signals.rs`, `src/server/config.rs`
- Test: `src/server/provided/tests.rs`, the tests of `members.rs`

**Interfaces:**

- Consumes: Task 1.
- Produces:

```rust
impl Config {
    pub fn with_tolerance(self, tolerance: Tolerance) -> Self;
    pub fn with_signal_tolerance(self, iface: InterfaceNo, ordinal: Ordinal, tolerance: Tolerance) -> Self;
}
impl MemberTable {
    pub fn staleness_bound_with(&self, iface: InterfaceNo, ordinal: Ordinal, tolerance: &Tolerance)
        -> Option<std::time::Duration>;   // the same key types as `staleness_bound`
}
```

`MemberTable::staleness_bound` keeps its signature and result and computes it
through `Timing::staleness_bound`, built from the entry (`mode` from
`strict_period`, `min: None`, `max`). The default of `Config` is
`Tolerance::DEFAULT`. The freshness of a provided signal uses the override of
the signal, else the tolerance of `Config`. The event path is not touched.

- [ ] **Step 1: Write the failing tests** next to the two existing tests at ages
      20 and 21 of a strict 10 ms signal in `provided/tests.rs`:

  - with the default `Config`, the signal is `Fresh` at an age of 30 ms and
    `Stale` with an excess of 1 at 30 ms + 1 (in the unit those tests use);
  - with `with_tolerance(EXACT)` the two existing expectations hold;
  - with `with_signal_tolerance` of factor 1.5, ratio 0, floor 0 for that
    signal, it is stale past 15 ms and another signal follows the `Config`
    default;
  - in `members.rs`: `staleness_bound_with(.., &Tolerance::EXACT)` equals
    `staleness_bound(..)` for a range and a strict entry.

- [ ] **Step 2: Run** `cargo test -p ridl-transport-ws --features descriptor`.
      Expected: it does not compile.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `cargo test -p ridl-transport-ws --features descriptor`
      and
      `cargo clippy -p ridl-transport-ws --all-targets --features descriptor
      -- -D warnings`.
      Existing tests and examples that assert the exact rule
      (`tests/descriptor.rs`, `examples/support/debug_gateway.rs`,
      `provided/tests.rs`) set `with_tolerance(Tolerance::EXACT)`. If
      `debug_gateway.rs` changes,
      `packages/ridl-transport-ws/e2e/provide_test.ts` must still agree with it;
      read it and say so in the report.
- [ ] **Step 5: Commit**
      `feat(ridl-transport-ws): apply a tolerance to the
      freshness of a provided signal`,
      with a `BREAKING CHANGE:` footer.

### Task 5: documentation

**Files:**

- Modify: `docs/specification/ridl-language-reference.md` (§9.2 and the sentence
  near line 881 that states `2 × X`)
- Modify: `docs/design/ridl-rt.md`, `docs/design/ridl-loopback.md`,
  `docs/design/ridl-transport-ws.md`, `docs/design/interaction-face.md` where
  each states the bound
- Modify: the book chapter under `docs/book/` that covers `ridl-rt-timed` (find
  it with `grep -l "ridl-rt-timed\|consume::<" docs/book/*.md`)
- Modify: rustdoc of the touched crates where a sentence became false
  (`crates/ridl-loopback/src/lib.rs` near lines 77-92 and 488;
  `crates/ridl-rt-timed/src/lib.rs` near line 168 and the `Update::Stale`
  doctest)

**Content:**

- The reference: the contract bound is `max`, or `2 × X` under a strict period;
  a consumer runtime may add a tolerance to it; the tolerance is not part of the
  contract. No formula of the tolerance in the reference; link the design doc of
  `ridl-rt`.
- `docs/design/ridl-rt.md`: the formula, the two constants, the table of default
  bounds, the rounding, and that the existing functions are exact.
- `docs/design/ridl-loopback.md`: the lookup order and the four methods.
- `docs/design/ridl-transport-ws.md`: the tolerance of `Config`, and that it
  applies to provided signals only.
- The book: one section "Choosing the slack" with the two budget rules of the
  design, the cost of each side, and the procedure: measure the producer's
  scheduling error and give it to the producer margin (range) or the factor
  (periodic); measure the delay to the consumer and give it to the allowance.
  One compiled Rust example if the chapter's other examples are compiled;
  otherwise a `rust,ignore` block. State what is as built.

- [ ] **Step 1: Edit** the files.
- [ ] **Step 2: Run** `just fmt`, `just check`, `just link-check`,
      `just doc-path-check`, `just story-id-check`, `just book-check`, and
      `cargo test -p ridl-cli --test book_examples`. Expected: all pass.
- [ ] **Step 3: Run**
      `cargo test --doc -p ridl-rt -p ridl-loopback -p
      ridl-rt-timed --all-features`.
      Expected: pass.
- [ ] **Step 4: Commit** `docs(docs): describe the consumer tolerance`.

---

## Pull request 2: a producer margin for one member

Branch `feat/timing-member-margin`, from `main`. It touches only the producer
side of `ridl-rt-timed` and its book section, so it does not depend on pull
request 1.

### Task 6: member margins (`ridl-rt-timed`)

**Files:**

- Modify: `crates/ridl-rt-timed/src/options.rs` (`Margin`, `MemberMargins`),
  `src/plan.rs` (`build_plan`, `margin_of`), `src/timed.rs`, `src/bind.rs`,
  `src/lib.rs`
- Test: the unit tests of `src/plan.rs`,
  `crates/ridl-rt-timed/tests/blocking.rs`

**Interfaces — produces:**

```rust
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Margin { /* ratio: f32, floor */ }
impl Margin { pub fn new(ratio: f32, floor: Duration) -> Self; }   // core::time::Duration, as TimingOptions

pub struct MemberMargins<I: Interface> { /* (Ordinal, Margin) pairs */ }
impl<I: Interface> Default for MemberMargins<I>;
impl<I: Interface> MemberMargins<I> {
    pub fn member<M: Interaction<Iface = I>>(self, margin: Margin) -> Self;
}
// provided method of TimedExt, beside `timed_with`
fn timed_with_margins<I: Interface>(self, opts: TimingOptions, margins: MemberMargins<I>)
    -> Result<(Timed<I, Self>, Timer<Self>), TimedError>;
// provided method of TimedComponent, beside `timed_publisher_with`, with its bounds and return type
fn timed_publisher_with_margins<F, S>(source: &S, opts: TimingOptions, margins: MemberMargins<F::Iface>) -> ...;
```

The name of the associated interface type in `timed_publisher_with_margins` is
the one `timed_publisher_with` already uses. A member with an entry uses its
`Margin` in place of `margin_ratio` and `margin_floor` of `TimingOptions`;
`max_queue` and `drain_limit` are not per member. The cap of the floor at
`max / 2`, `RefreshUnmeetable`, `MarginBelowFloor` (against the member's own
floor) and `MinBeyondRefresh` apply to the member unchanged. An entry for a
strict signal, a command, a query or a fixed member has no effect. A second
entry for one member replaces the first. `TimingOptions` is not changed.

- [ ] **Step 1: Write the failing tests** in `plan.rs`, beside
      `margin_default_is_ten_percent_above_100ms`:

  - `member_margin_replaces_the_interface_margin`: two range signals with
    `max = 1 s`; default options; a `Margin::new(0.25, 10 ms)` for the first.
    Margins: 250 000 µs and 100 000 µs.
  - `member_margin_floor_is_capped_at_half_max`: `max = 8 ms`,
    `Margin::new(0.0, 10 ms)` gives 4 000 µs.
  - `member_margin_can_make_a_refresh_unmeetable`: `Margin::new(0.9995, 0)` on a
    `max = 1 s` signal gives `TimedError::RefreshUnmeetable` for its ordinal.
  - `member_margin_applies_to_an_event`: an event with `max = 500 ms` and
    `Margin::new(0.2, 0)` has a margin of 100 000 µs.
  - `member_margin_on_a_strict_signal_has_no_effect`.
  - In `tests/blocking.rs`, following an existing refresh test: with
    `timed_with_margins` and a `Margin::new(0.5, 0)` for one signal of
    `max = 1 s`, its refresh is sent at 500 ms and another signal's at 900 ms.

- [ ] **Step 2: Run** `cargo test -p ridl-rt-timed --all-features`. Expected: it
      does not compile.
- [ ] **Step 3: Implement.** `timed_with` is `timed_with_margins` with empty
      margins.
- [ ] **Step 4: Run** the four commands of Task 3 step 4. Expected: all pass.
- [ ] **Step 5: Add** to the book chapter of `ridl-rt-timed` one paragraph and
      one example of a member margin, then run `just fmt`, `just check` and
      `cargo test -p ridl-cli --test book_examples`.
- [ ] **Step 6: Commit**
      `feat(ridl-rt-timed): set the producer margin of one
      member`.

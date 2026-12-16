# Timed Nested Instances Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** One `Timed<Outer, W>` and one `TimedConsumer<Outer, P>` time and watch
the outer interface and every nested instance that `Outer::NESTED` lists.

**Architecture:** The wrapper holds one unchanged engine `Core` per interface
number of the subtree, in a new `Cores` collection; its own lists are keyed by
`(InterfaceNo, Ordinal)`, and each inner send carries the number of its core.
The consumer watches and subscribes every number of the subtree. The public
surface grows only by a method, a field of a `#[non_exhaustive]` struct and
variants of `#[non_exhaustive]` enums.

**Tech Stack:** Rust, edition 2021, the `rust-version` of
`crates/ridl-rt/Cargo.toml`; `ridl-rt` (`Interface::NESTED`, `NestedInstance`);
`ridl-loopback` in tests.

**Spec:** `docs/wip/2026-12-14-timed-nested-design.md` (decisions 1 to 12).

## Global Constraints

- Only `crates/ridl-rt-timed` and the documents of Task 5 change. No change to
  `ridl-rt`, `ridl-loopback`, `ridl-backend-rust` or a generated crate.
- No existing public item of `ridl-rt-timed` changes its signature or its
  meaning. `Timed::take_error(ord)` and the four existing fields of
  `DrainReport` keep referring to the outer number only.
- `cargo xtask freeze check` passes with the `runtime-crates` row of
  `freeze/surfaces.toml` unchanged.
- The crate stays `#![no_std]` with `alloc`; new code that needs `std` sits
  behind the `std` feature as `timed`, `shared` and `consumer` do. No new
  dependency.
- An interface with an empty `NESTED` behaves exactly as before: every existing
  test passes without an edit to its assertions.
- Prose is plain and literal; no story id in rustdoc, the crate README, the book
  or an ADR body text that ships.
- Implementers run the focused crate commands below; CI runs the full gate.

## Review Focus

1. **An instance and the outer interface use the same ordinal.** A `min` window,
   a held value, a cap or a waker of `(2, 1)` must not affect `(1, 1)`. Pinned
   by `nested_window_is_independent_of_outer_ordinal` (Task 1) and
   `nested_cap_is_per_number` (Task 1).
2. **One `commit` holds writes of several numbers.** All of them reach the inner
   port, each with its own number, followed by exactly one inner `commit`.
   Pinned by `one_commit_sends_each_number_and_commits_once` (Task 1).
3. **A deferred error of an instance leaks into the outer accessors.** Pinned by
   `nested_deferred_error_is_not_an_outer_error` (Task 2).
4. **A `NESTED` that repeats a number or lists the outer number.** The first
   entry wins, and no member is planned twice. Pinned by
   `repeated_number_keeps_first_entry` (Task 1).
5. **Dropping a consumer of an interface with instances leaves a publish waker
   behind.** Pinned by `consumer_drop_cancels_every_publish_waker` (Task 3).

---

## Shared test fixture

Tasks 1 to 4 add their tests to one new module,
`crates/ridl-rt-timed/src/tests/nested.rs` (declared in `src/tests/mod.rs`).
Task 1 creates the fixture:

- `CAT`, a `CatalogRef` named `"timed-nested-test"`.
- `OUTER = InterfaceNo(1)`, `SLOT0 = InterfaceNo(2)`, `SLOT1 = InterfaceNo(3)`.
- `WIDGET: &[Member]`: `W` = `Ordinal(1)`, signal `@[100ms..1s]`; `WE` =
  `Ordinal(2)`, event `@[50ms..500ms]`.
- `struct Outer` with `NUMBER = OUTER`, `MEMBERS`: `A` = `Ordinal(1)`, signal
  `@[100ms..1s]` (the same ordinal as `W` on purpose); and
  `NESTED = &[NestedInstance::new(SLOT0, "Outer.slots.0", WIDGET), NestedInstance::new(SLOT1, "Outer.slots.1", WIDGET)]`.
- A `Probe` port, as in `src/tests/port.rs`, whose `Log` records
  `sent: Vec<(InterfaceNo, Ordinal)>` for each `set` and `raise_at`, and
  `commits: usize`. It implements `SignalWriter`, `EventSink`, `EventRaiseAt`
  and `Clock`.

---

### Task 1: The producer times the subtree

**Files:**

- Create: `crates/ridl-rt-timed/src/engine/cores.rs`
- Modify: `crates/ridl-rt-timed/src/engine/mod.rs` (declare and export `Cores`)
- Modify: `crates/ridl-rt-timed/src/timed.rs`, `src/shared.rs`, `src/timer.rs`
- Modify: `crates/ridl-rt-timed/src/error.rs` (two variants)
- Create: `crates/ridl-rt-timed/src/tests/nested.rs`; modify `src/tests/mod.rs`

**Interfaces:**

- Produces:
  - `pub(crate) struct Cores` with
    `fn new(planned: Vec<(InterfaceNo, Vec<(Ordinal, MemberPlan)>)>, opts: &TimingOptions) -> Cores`,
    `fn numbers(&self) -> impl Iterator<Item = InterfaceNo>`, and the methods of
    `Core` that the wrapper and the timer call today, with `iface: InterfaceNo`
    added before `ordinal` where a method names a member: `on_commit`,
    `on_raise`, `on_inner_busy`, `on_inner_sent`, `on_raise_refused`,
    `room_freed`, `admit_after`, `inner_retry`, `on_send_failed`, `take_error`.
    `due`, `next_deadline`, `has_pending`, `begin_drain` and `queued` span every
    core. `on_commit` and `due` return `Vec<(InterfaceNo, Send)>`.
  - `Staged` of a clone becomes `Vec<((InterfaceNo, Ordinal), Write)>`; `Cores`
    splits it by number before each `Core::on_commit`.
  - `fn subtree<I: Interface>() -> Vec<(InterfaceNo, &'static str, &'static [Member])>`
    in `timed.rs`: the outer entry first, then `I::NESTED` in order, a repeated
    number skipped.
  - `TimedError::InstanceRefreshUnmeetable { iface: InterfaceNo, ordinal: Ordinal }`
    and
    `TimedError::InstancePeriodTooShort { iface: InterfaceNo, ordinal: Ordinal }`,
    with `Display` messages that name the interface number and the ordinal.

- [ ] **Step 1: Write the failing tests** in `src/tests/nested.rs`

  - `nested_write_reaches_inner_port_with_instance_number`: over the loopback,
    `set(SLOT1, W, &[7])` then `commit()`; `lb.reader().read(SLOT1, W, ..)`
    returns `[7]`, and `read(OUTER, A, ..)` is still `Provenance::Init`.
  - `unknown_number_refused`: `set(InterfaceNo(4), W, &[1])` and
    `raise(InterfaceNo(4), WE, &[1], None)` return
    `Contract::UnknownInteraction`; `set(SLOT0, WE, &[1])` (an event as a
    signal) and `set(SLOT0, Ordinal(9), &[1])` too.
  - `nested_window_is_independent_of_outer_ordinal`: at 0 ms commit `A = [1]`;
    at 10 ms commit `(SLOT0, W) = [2]`; the second is published at once (`A`'s
    100 ms window does not hold it).
  - `one_commit_sends_each_number_and_commits_once`: on the `Probe`, stage
    `(OUTER, A)`, `(SLOT0, W)` and `(SLOT1, W)`, one `commit()`;
    `log.sent == [(OUTER, A), (SLOT0, W), (SLOT1, W)]` and `log.commits == 1`.
  - `nested_event_is_throttled_per_instance`: raise `(SLOT0, WE)` twice within
    10 ms and `(SLOT1, WE)` once; the `Probe` records `(SLOT0, WE)` and
    `(SLOT1, WE)` at once, and the second `(SLOT0, WE)` only after
    `timer.step(Micros(50 * MS))`.
  - `nested_cap_is_per_number`: a `Probe` with `cap = 1`; a deferred `set` of
    `(SLOT0, W)` with 2 bytes is refused with `TooLarge { cap: 1 }` by the inner
    port; a later `set(OUTER, A, &[1, 2])` is not refused by the wrapper's
    cached cap (it is staged).
  - `instance_timing_error_names_the_instance`: an `Outer` variant whose
    `WIDGET` signal has `@[..500us]`; `timed::<_>()` returns
    `Err(TimedError::InstanceRefreshUnmeetable { iface: SLOT0, ordinal: W })`.
  - `repeated_number_keeps_first_entry`: an `Outer` variant whose `NESTED` lists
    `SLOT0` twice, the second with an untimed member list, and once `OUTER`;
    `(SLOT0, W)` is still timed by the first entry (its second write within 100
    ms is held).

- [ ] **Step 2: Run the tests to verify they fail**

  Run: `cargo test -p ridl-rt-timed --all-features nested::` Expected: FAIL; the
  first test fails on its assertion with `UnknownInteraction`, not on a compile
  error, once `nested.rs` compiles against the fixture.

- [ ] **Step 3: Implement**

  `timed_with` builds one plan per entry of `subtree::<I>()` (an error of a
  non-outer entry is mapped to the `Instance*` variant with its number) and logs
  the warnings with the entry's name. `Shared` keeps `iface` (the outer number)
  and keys `caps`, `room_wakers`, `time_wakers` and `admit_at` by
  `(InterfaceNo, Ordinal)`. `Shared::apply` sends each `(iface, Send)` with its
  own number and calls the inner `commit()` once when any signal was sent.
  `Timed::admit` looks up the number in the subtree, then the ordinal and kind
  in its members. `State.core` becomes `Cores`.

- [ ] **Step 4: Run the tests to verify they pass**

  Run: `cargo test -p ridl-rt-timed --all-features` and
  `cargo test -p ridl-rt-timed --no-default-features` Expected: PASS, every
  existing test included.

- [ ] **Step 5: Commit**

  `feat(ridl-rt-timed): time the signals and events of nested instances`

### Task 2: The error and report surface of an instance

**Files:**

- Modify: `crates/ridl-rt-timed/src/engine/mod.rs` (`DrainReport::nested`)
- Modify: `crates/ridl-rt-timed/src/engine/cores.rs` (`report()`)
- Modify: `crates/ridl-rt-timed/src/timed.rs` (`take_error_of`), `src/timer.rs`
- Test: `crates/ridl-rt-timed/src/tests/nested.rs`

**Interfaces:**

- Consumes: `Cores` from Task 1.
- Produces:
  - `pub nested: Vec<(InterfaceNo, DrainReport)>` on `DrainReport`.
  - `Cores::report(&self) -> DrainReport`: the outer core's report with `nested`
    filled with each instance number whose report is not
    `DrainReport::default()`, in subtree order. The timer's `.report().clone()`
    calls become `.report()`.
  - `impl<I, W> Timed<I, W> { pub fn take_error_of(&self, iface: InterfaceNo, ord: Ordinal) -> Option<DeferredError> }`
    in the block with no bound on `I`; `take_error(ord)` calls it with
    `self.shared.iface`.

- [ ] **Step 1: Write the failing tests**

  - `nested_deferred_error_is_not_an_outer_error`: a `Probe` with `cap = 1`; a
    commit of a 2-byte `(SLOT0, W)` value is refused by the inner port;
    `take_error(W) == None`,
    `take_error_of(SLOT0, W) == Some(DeferredError::Write(WriteError::TooLarge { cap: 1 }))`,
    and a second `take_error_of(SLOT0, W) == None`.
  - `report_counts_instances_in_nested`: after that refusal,
    `report().send_failed.is_empty()` and
    `report().nested == vec![(SLOT0, DrainReport { send_failed: vec![(W, 1)], ..Default::default() })]`.
  - `report_of_plain_interface_has_empty_nested`: the existing interface `T` of
    `src/tests/port.rs` after a refusal has `report().nested.is_empty()`.

- [ ] **Step 2: Run to verify they fail**

  Run: `cargo test -p ridl-rt-timed --all-features nested::` Expected: FAIL to
  compile on `take_error_of` and `nested`; after adding the two items with stub
  bodies (`None` and an always empty `Vec`), FAIL on the assertions.

- [ ] **Step 3: Implement** as in Interfaces.

- [ ] **Step 4: Run to verify they pass**

  Run: `cargo test -p ridl-rt-timed --all-features` Expected: PASS.

- [ ] **Step 5: Commit**

  `feat(ridl-rt-timed): report and return the deferred errors of an instance`

### Task 3: The consumer watches the subtree

**Files:**

- Modify: `crates/ridl-rt-timed/src/consumer/mod.rs`, `src/consumer/core.rs`
- Test: `crates/ridl-rt-timed/src/tests/nested.rs`

**Interfaces:**

- Consumes: `subtree::<I>()` from Task 1 (move it to a module both sides use,
  for example `src/plan.rs`, if `timed.rs` is not visible to `consumer`).
- Produces:
  - `Update::InstanceSample { iface: InterfaceNo, ord: Ordinal, sample: RawSample, bytes: Vec<u8> }`,
    `Update::InstanceStale { iface: InterfaceNo, ord: Ordinal }`,
    `Update::InstanceFresh { iface: InterfaceNo, ord: Ordinal }`.
  - The consumer's `Watched` and its `Core` slots carry `iface`;
    `Core::on_sample(iface, ord, stamp)`; `Core::due` yields the outer variants
    for the outer number and the `Instance*` variants otherwise.
  - `consume::<I>()` calls `subscribe(n, &events_of_n)` for each number with an
    event; `register` calls `wake_on(Interest::Event(n), ..)` and
    `wake_on_publish(n, ..)` for each number; `Drop` calls
    `cancel_publish_wake(n, ..)` for each number.

- [ ] **Step 1: Write the failing tests** (loopback with its manual clock)

  - `consumer_yields_instance_sample`: commit `(SLOT1, W) = [4]` on a plain
    loopback attachment; `try_next()` returns
    `Some(Update::InstanceSample { iface: SLOT1, ord: W, bytes: vec![4], .. })`.
  - `consumer_reports_instance_stale_then_fresh`: after that sample,
    `lb.advance(Duration(1_000_001))`;
    `try_next() == Some(Update::InstanceStale { iface: SLOT1, ord: W })`; a new
    commit yields `InstanceFresh { iface: SLOT1, ord: W }` before the
    `InstanceSample`.
  - `consumer_receives_instance_occurrence`: raise `(SLOT0, WE)`; `try_next()`
    returns an `Update::Occurrence` with `occurrence.iface == SLOT0` and
    `occurrence.ord == WE`.
  - `consumer_outer_items_unchanged`: a commit of `(OUTER, A)` yields
    `Update::Sample { ord: A, .. }` and its bound yields
    `Update::Stale { ord: A }`.
  - `consumer_drop_cancels_every_publish_waker`: over a port that records
    `wake_on_publish` and `cancel_publish_wake` calls (extend
    `tests/support/mod.rs` or add a recorder in `nested.rs`), after one
    `try_next` on an empty port and a drop, the cancelled numbers are
    `{OUTER, SLOT0, SLOT1}`.

- [ ] **Step 2: Run to verify they fail**

  Run: `cargo test -p ridl-rt-timed --all-features nested::consumer` Expected:
  FAIL to compile on the new variants; with the variants added and unused, FAIL
  on the assertions (`try_next()` returns `None`).

- [ ] **Step 3: Implement** as in Interfaces.

- [ ] **Step 4: Run to verify they pass**

  Run: `cargo test -p ridl-rt-timed --all-features` and
  `cargo test -p ridl-rt-timed --test consumer_blocking --test consumer_tokio --all-features`
  Expected: PASS.

- [ ] **Step 5: Commit**

  `feat(ridl-rt-timed): watch the nested instances of an interface in the consumer`

### Task 4: The timed bind and the view commit over an outer face

Depends on driftsys/ridl#1534 merging first, for the `commit_interface` test
only. If #1534 has not merged, land the bind test and leave the
`commit_interface` test for a follow-up commit after it merges.

**Files:**

- Test: `crates/ridl-rt-timed/src/tests/nested.rs`
- Modify: `crates/ridl-rt-timed/src/bind.rs` (rustdoc only)

**Interfaces:**

- Consumes: Tasks 1 and 2;
  `SignalWriter::commit_interface(&mut self, iface: InterfaceNo)` from
  driftsys/ridl#1534, whose default calls `commit()`. `Timed` does not override
  it (design decision 9).

- [ ] **Step 1: Write the tests**

  - `timed_publisher_admits_instance_writes`: a hand-written provider face
    `OuterPub<P>` over `Outer` (as the faces of `src/tests/bind.rs`), a
    component that `Provides<Outer>`, and a source that hands out a `Probe`;
    `Comp::timed_publisher::<OuterPub<Timed<Outer, Probe>>, _>(&source)`
    succeeds, and a `set(SLOT0, W, ..)` plus `commit()` through the face's port
    records `(SLOT0, W)` on the `Probe`.
  - `commit_interface_commits_every_staged_number` (after #1534): stage
    `(OUTER, A)` and `(SLOT0, W)`, call `commit_interface(SLOT0)`;
    `log.sent == [(OUTER, A), (SLOT0, W)]` and `log.commits == 1`. The test's
    doc comment states that this is the shared commit of ADR-0038 decision 5,
    and that per-number commit is driftsys/ridl#1518.

- [ ] **Step 2: Run them**

  Run:
  `cargo test -p ridl-rt-timed --all-features nested::timed_publisher nested::commit_interface`
  Expected: PASS without a code change beyond Tasks 1 and 2. A failure here is a
  defect in Task 1 or 2, not a reason to change `bind.rs` code.

- [ ] **Step 3: Update the rustdoc of `TimedComponent`** with one paragraph: a
      face of an interface with nested members gets a wrapper that also times
      every instance in `Interface::NESTED`.

- [ ] **Step 4: Commit**

  `test(ridl-rt-timed): bind a timed outer face and commit through a view`

### Task 5: Documents and the freeze check

**Files:**

- Modify: `crates/ridl-rt-timed/src/lib.rs` (crate docs: a section "Nested
  instances"), `crates/ridl-rt-timed/README.md` if it lists the limits
- Modify: `docs/decisions/ADR-0038-nested-members-rust-face.md` (Status
  amendment paragraph dated on the day of the change; decision 10 drops
  "`ridl-rt-timed` over an instance"; one Consequences line on the additive
  `ridl-rt-timed` items; driftsys/ridl#1528 in References)
- Modify: `docs/decisions/ADR-0037-nested-interface-members.md` (a dated
  amendment note after "`ridl-rt-timed` does not cover instances yet")
- Modify: `docs/decisions/README.md` if its ADR-0038 summary names the refusal
- Modify: `docs/book/generated-code.md` (timed bind section: one paragraph),
  `docs/book/nested-members.md` ("What is generated": one line)

- [ ] **Step 1: Write the crate docs section.** It states: one wrapper times the
      outer number and every number in `Interface::NESTED`; the state of each
      number is its own; `take_error_of` and `DrainReport::nested` for an
      instance; the `Instance*` variants of `TimedError` and `Update`; one
      commit of a view publishes every number the clone staged
      (driftsys/ridl#1518); the sinks take members of the outer interface only.

- [ ] **Step 2: Amend the ADRs and the book** as listed in Files.

- [ ] **Step 3: Run the checks**

  Run: `cargo test -p ridl-rt-timed --all-features --doc`,
  `cargo clippy -p ridl-rt-timed --all-features --all-targets -- -D warnings`,
  `cargo check -p ridl-rt-timed --no-default-features --target thumbv7em-none-eabihf`,
  `cargo xtask freeze check`, `just link-check`, `just doc-path-check`,
  `just story-id-check`, `prim fmt` on the changed Markdown. Expected: PASS; the
  freeze check reports `runtime-crates` compared with its baseline and passing.

- [ ] **Step 4: Commit**

  `docs(ridl-rt-timed): document the timing of nested instances`

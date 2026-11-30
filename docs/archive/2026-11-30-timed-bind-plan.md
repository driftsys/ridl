# Timed Bind Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** A component's start-up code obtains, in one call, a provider face
whose writes go through the timing wrapper of `ridl-rt-timed`, together with the
unstarted timer.

**Architecture:** `ridl-rt-timed` gains one extension trait, `TimedComponent`,
implemented for every `ridl_rt::attach::Component`. Its bind asks the
`PortSource` for the producer port, wraps the port with `TimedExt::timed_with`,
and builds the face over the wrapped port. Nothing changes in `ridl-rt`, in the
Rust backend or in a generated crate.

**Tech Stack:** Rust, edition 2021, rust-version 1.88; `ridl-rt` (the `attach`
and `face` modules); the existing `Timed`, `Timer`, `TimedExt` and
`TimingOptions` of `ridl-rt-timed`.

**Spec:** `docs/archive/2026-11-27-component-attach-tables-design.md`, section
"With the timed producer", as changed by decision 3 of
`docs/archive/2026-11-29-component-attach-plan.md` (an extension trait in the
timed crate; no feature and no dependency in the generated crate).

## Decisions this plan adds to the design

The design leaves the form of the bind to the builder. The owner confirms these
when reviewing the plan.

1. **The bind is generic over the face type, like `provide`.** The design's
   sketch is generic over the interface (`timed_publisher::<Speed>`). The call
   is
   `let (speed, port, timer) = Cruise::timed_publisher::<speed::Publisher<_>, _>(&source)?;`.
2. **The bind returns three values: the face, a clone of the timed port, and the
   timer.** The design asks for a way to call `take_error` on the timed port,
   and a generated face has no accessor to its port. `Timed` is `Clone`, and a
   clone shares the core and the timer. The clone keeps its own staged values,
   so the component uses it for `take_error` and `report`, not for writes.
3. **The error is a new enum `TimedBindError<E>`** with two variants: the
   source's error, and the `TimedError` of the wrapper.
4. **There is a second method, `timed_publisher_with`, that takes
   `TimingOptions`,** as `timed` has `timed_with`.
5. **There is no bind for the consumer side.** `ConsumeExt::consume` returns a
   `TimedConsumer`, which is not a face, and the design names only the
   publisher. A component calls
   `Panel::consumer_port::<I, _>(&source)?.consume::<I>()` today.
6. **No generated crate is compiled against the bind in this plan.** The cabin
   test compiles its consumer with `rustc` alone, and adding `ridl-rt-timed` and
   its dependencies to that build is a change to the test harness. The tests use
   a hand-written face with the bounds of a generated `Publisher`
   (`W: Encoded + SignalWriter + EventSink`).

## Global Constraints

- No change to `ridl-rt`, `ridl-backend-rust`, a generated crate, or an existing
  public item of `ridl-rt-timed`. The change to `ridl-rt-timed` is additive.
- `ridl-rt-timed` stays `#![no_std]` with `alloc`; the new module is compiled
  only with the `std` feature, as `timed` and `timer` are. No new dependency.
  Edition 2021, rust-version 1.88.
- `cargo xtask freeze check` must pass. `ridl-rt-timed` is in the
  `runtime-crates` surface: regenerate with `cargo xtask freeze update`, commit
  the dump, and confirm that the dump diff only adds lines.
- The bind does not start the timer. The component chooses the executor.
- No name of a private project, runtime or consumer in any file. Use "a runtime
  client" and generic names (`Cruise`, `Speed`).
- No story id, epic name, plan name or task number in code, rustdoc,
  `docs/book/`, `docs/design/` or `docs/technotes/` (`just story-id-check`).
- Prose is plain and literal English: no idioms.
- Commits follow Conventional Commits with a scope from `.git-std.toml`, and end
  with the attribution trailer the session gives.
- Each task is reviewed before the next one starts. Implementers run the focused
  tests named in the task; CI runs the full gate.
- A task corrects every existing doc statement that its change makes false.

## Review Focus

1. **The component commits on the returned port clone.** The clone has its own
   staged values: a commit on it does not publish what the face staged. Test in
   task 1.
2. **The component drops the returned port clone.** The face still holds the
   wrapper, so writes through the face still reach the inner port. Test in
   task 1.
3. **The interface has no member with a timing.** The bind succeeds, and a write
   through the face reaches the inner port without waiting for the timer. Test
   in task 1.
4. **Two binds for one interface.** The source is asked twice, and each bind has
   its own timer. Whether a second producer port is refused is the source's
   decision. Test in task 1.
5. **The source fails, or the timing cannot be met.** The bind returns the
   matching variant, builds no face and returns no timer. Tests in task 1.

---

## File map

| File                                                  | Responsibility                           | Task |
| ----------------------------------------------------- | ---------------------------------------- | ---- |
| `crates/ridl-rt-timed/src/bind.rs` (new)              | `TimedComponent`, `TimedBindError`       | 1    |
| `crates/ridl-rt-timed/src/lib.rs`                     | module, re-exports, crate rustdoc        | 1    |
| `crates/ridl-rt-timed/src/tests/bind.rs` (new)        | the tests of the bind                    | 1    |
| `crates/ridl-rt-timed/src/tests/mod.rs`               | `mod bind;`                              | 1    |
| `freeze/` (the `runtime-crates` dump)                 | regenerated                              | 1    |
| `docs/book/generated-code.md` and the other documents | the bind as built; this plan is archived | 2    |

---

### Task 1: `TimedComponent` and `TimedBindError` (`ridl-rt-timed`)

**Files:**

- Create: `crates/ridl-rt-timed/src/bind.rs`
- Create: `crates/ridl-rt-timed/src/tests/bind.rs`
- Modify: `crates/ridl-rt-timed/src/lib.rs` (the module list near line 225, the
  re-exports near line 248, the crate rustdoc)
- Modify: `crates/ridl-rt-timed/src/tests/mod.rs`
- Modify: the `runtime-crates` dump under `freeze/` (regenerated)

**Interfaces:**

- Consumes, from `ridl-rt`: `attach::{Component, PortSource, Provides}`,
  `face::{Bind, Face, ProviderFace}`, `port::{Attached, Encoded}`,
  `Component::producer_port::<I, S>(source) -> Result<S::Port, S::Error>`. From
  this crate:
  `TimedExt::timed_with::<I>(self, opts) -> Result<(Timed<I, Self>, Timer<Self>), TimedError>`,
  `Timed: Clone`, `TimingOptions: Default`.
- Produces:

  ```rust
  // bind.rs, compiled with `feature = "std"`; both items re-exported from lib.rs

  /// Why a timed bind failed.
  #[derive(Clone, Copy, Debug, PartialEq, Eq)]
  #[non_exhaustive]
  pub enum TimedBindError<E> {
      /// The port source returned no producer port.
      Source(E),
      /// The wrapper cannot meet a timing of the interface.
      Timing(TimedError),
  }
  // impl<E: fmt::Display> fmt::Display, impl<E: Error + 'static> std::error::Error
  // (`source()` returns the inner error), impl<E> From<TimedError>.

  /// The timed binds of a component.
  pub trait TimedComponent: Component {
      /// Binds a provider face over a timed producer port, with the default
      /// options. Returns the face, a clone of the timed port, and the timer,
      /// which is not started.
      fn timed_publisher<F, S>(
          source: &S,
      ) -> Result<(F, Timed<F::Interface, S::Port>, Timer<S::Port>), TimedBindError<S::Error>>
      where
          S: PortSource,
          S::Port: Attached + Encoded,
          F: Bind<Port = Timed<<F as Face>::Interface, S::Port>> + ProviderFace,
          Self: Provides<F::Interface>;

      /// The same, with `opts`.
      fn timed_publisher_with<F, S>(
          source: &S,
          opts: TimingOptions,
      ) -> Result<(F, Timed<F::Interface, S::Port>, Timer<S::Port>), TimedBindError<S::Error>>
      where /* the same bounds */;
  }

  impl<C: Component + ?Sized> TimedComponent for C {}
  ```

  Both methods have default bodies. `timed_publisher` calls
  `timed_publisher_with` with `TimingOptions::default()`. `timed_publisher_with`
  calls `Self::producer_port::<F::Interface, S>(source)`, then
  `timed_with::<F::Interface>(opts)` on the port, clones the timed port, and
  passes the original to `F::new`.

- [ ] **Step 1: Write the fixtures** in `src/tests/bind.rs`, reusing the `Probe`
      port and the interface fixtures of `src/tests/port.rs` and
      `src/tests/mod.rs` where they fit: a source over `Probe` that counts its
      `producer` and `consumer` calls and can be set to fail; a hand-written
      face `SpeedPublisher<W>(W)` with `W: Encoded + SignalWriter + EventSink`,
      implementing `Bind`, `Face` and `ProviderFace`, with one method that sets
      and commits a signal; a marker `Cruise` implementing `Component` and
      `Provides` for each fixture interface.
- [ ] **Step 2: Write the failing tests:**
  - `the_bind_asks_the_source_for_the_producer_port_once`: one `producer` call
    for the interface, no `consumer` call.
  - `a_source_error_is_returned_as_source`: the source fails; the result is
    `Err(TimedBindError::Source(e))` with the source's error.
  - `an_unmeetable_timing_is_returned_as_timing`: an interface with a strict
    period below 1 ms; the result is
    `Err(TimedBindError::Timing(TimedError::PeriodTooShort { ordinal }))` with
    that member's ordinal, and the source was asked once.
  - `a_write_through_the_face_reaches_the_inner_port_through_the_timer`: a
    signal with a `min`; two sets inside the window through the face; the inner
    port receives what the wrapper's own tests of `min` in `src/tests/port.rs`
    expect for the same sequence on a `Timed` built directly (drive the clock as
    those tests do).
  - `the_returned_port_reports_a_failed_deferred_send`: the inner port refuses
    the deferred send; `port.take_error(ordinal)` is `Some` once, then `None`.
  - `a_commit_on_the_returned_port_does_not_publish_what_the_face_staged`.
  - `dropping_the_returned_port_leaves_the_face_working`.
  - `an_interface_without_timing_binds_and_writes_at_once`.
  - `two_binds_ask_the_source_twice`: two `producer` calls, and a write through
    the first face does not appear in the report of the second port.
  - `the_options_reach_the_wrapper`: one fixture interface and one
    `TimingOptions` value for which `timed_publisher` succeeds and
    `timed_publisher_with` returns `Timing`, or the reverse; take the pair from
    the existing tests of `plan.rs`.
  - `the_display_of_each_variant_names_its_cause`: `Source` shows the inner
    error's text; `Timing` shows the `TimedError` text.
- [ ] **Step 3: Write the doctests** on `TimedComponent::timed_publisher`. They
      only need to compile: write each as a generic function over
      `S: PortSource`. One valid call. One `compile_fail` in which the component
      does not implement `Provides` for the interface, and one `compile_fail` in
      which the face is a consumer face; each differs from the valid doctest in
      that one point only.
- [ ] **Step 4: Run** `cargo test -p ridl-rt-timed --locked --all-features bind`
      — expected: compile error (the items do not exist).
- [ ] **Step 5: Implement** `bind.rs` and the `lib.rs` changes. Then show one
      red that is an assertion failure: make `timed_publisher_with` ignore
      `opts`, run `the_options_reach_the_wrapper`, record the failure, restore.
- [ ] **Step 6: Check the two `compile_fail` doctests** fail for the intended
      bound: run each once without `compile_fail` and record the error code and
      the unsatisfied trait.
- [ ] **Step 7: Update the rustdoc** of `lib.rs`: the crate overview lists the
      bind, and any sentence that lists the public items of the crate stays
      true. State in the rustdoc of the trait: the timer is not started; the
      returned port clone is for `take_error` and `report`; the `spawn`
      shortcuts of `TimedPairExt` take a `(Timed, Timer)` pair, which the
      component can form from the returned port and timer.
- [ ] **Step 8: Run** `cargo test -p ridl-rt-timed --locked --all-features`,
      `cargo test -p ridl-rt-timed --locked --no-default-features`,
      `cargo check -p ridl-rt-timed --no-default-features --target thumbv7em-none-eabihf`,
      `cargo clippy -p ridl-rt-timed --all-targets --all-features --locked -- -D warnings`,
      `cargo clippy -p ridl-rt-timed --all-targets --no-default-features --locked -- -D warnings`,
      `cargo fmt --all --check`, `cargo xtask freeze update` and
      `cargo xtask freeze check` — expected: pass; the dump diff adds lines
      only.
- [ ] **Step 9: Commit**
      `feat(ridl-rt-timed): bind a provider face over a timed port`.

### Task 2: The documents

**Files:**

- Modify: `docs/book/generated-code.md` (the section "Binding the faces of a
  component"; its last sentence says that no bind adds the timing of
  `ridl-rt-timed`)
- Modify: `docs/technotes/walking-skeleton-architecture.md` (the entry of
  `ridl-rt-timed`), `AGENTS.md` (the description of `ridl-rt-timed` in the crate
  list and in the convention "The book describes the system as built"), and any
  other document found by `git grep -n 'ridl-rt-timed' -- docs AGENTS.md` whose
  statement the bind makes false or incomplete
- Move: this plan to `docs/archive/`, with an entry in `docs/archive/README.md`
  and a line in `docs/wip/README.md`, following the entries of the component
  attach plan

**Interfaces:**

- Consumes: `TimedComponent` and `TimedBindError` as built in task 1.
- Produces: in the book, one short subsection after the plain binds. It shows
  the call with the cabin example's names, as a Rust fence, and states: the bind
  is in `ridl-rt-timed` and the generated crate does not depend on that crate;
  the three returned values and what each is for; the timer is not started, with
  the two ways to run it (`timer.run()` on an executor, `timer.run_blocking()`
  on a thread); there is no timed bind for the consumer side, with the call a
  component makes instead. The sentence that says no bind adds the timing is
  removed.

- [ ] **Step 1: Write** the book subsection and correct the other documents.
      State what the code does now; name no plan and no story. State each fact
      once and link to its owner.
- [ ] **Step 2: Check every statement against the code** of task 1: each
      signature, name and bound quoted in a document must match the source. The
      Rust fence in the book is not compiled by a test, so compare it with the
      valid doctest of `timed_publisher` and keep the two the same call.
- [ ] **Step 3: Archive** this plan. Grep the repository, source comments
      included, for the plan's file name and update each citation.
- [ ] **Step 4: Run** `just fmt`, `just check`, `just link-check`,
      `just doc-path-check`, `just story-id-check`, `just book-check` —
      expected: pass.
- [ ] **Step 5: Commit** `docs(docs): describe the timed bind of a component`.

Open one pull request after task 2's review, and run the whole-branch review on
it.

---

## After this plan

- A generated crate compiled against the bind. This needs the cabin test, or a
  new example, to build with cargo and to depend on `ridl-rt-timed`.
- A bind for the consumer side, if a component needs one.
- The runtime client's change is made in the client's own repository.
- Service lifecycle: `docs/wip/2026-11-29-service-lifecycle-design.md`.

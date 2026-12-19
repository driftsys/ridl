# Typed handle for a nested interface instance — implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** A program names one instance of a nested interface member with
generated types, and sets a producer margin, a consumer tolerance or a sink for
one member of that instance.

**Architecture:** `ridl-rt` gains the trait `NestedMember` and the handle
`Instance<N>`. The Rust backend emits one marker type per nested member that
implements the trait. `ridl-rt-timed` gains four functions that take an
`Instance<N>` and a member type, and its two option types key an entry by
(interface number, ordinal).

**Tech stack:** Rust, edition 2021 for the runtime crates, `quote` in the
backend, `insta` snapshots in `ridlc`.

**Spec:** `docs/wip/2026-12-19-nested-instance-handle-design.md`. Read it before
a task.

## Global constraints

- Every change is additive for the frozen surfaces `runtime-crates` and
  `generated-crate`. No existing public item changes its signature or meaning.
- `ridl-rt` and the core of `ridl-rt-timed` compile with `no_std`. `ridl-rt` has
  `rust-version = "1.88"`.
- No inherent constant is added to an interface marker type.
- Prose in comments, rustdoc, docs and commits is plain and literal English. No
  story id, stage or epic name in code, rustdoc, the book, the design docs or
  the technotes. A gap links its issue as `driftsys/ridl#N`.
- Shipped docs describe what the code does after the task. Each task corrects
  the sentences its change makes false, in the same commit.
- Run the tests of the changed crates only. CI runs the full gate.
- A new test must fail by its assertion before the implementation exists, not by
  a compile error. Where the tested function does not exist yet, add it first
  with a body that returns a wrong value, see the assertion fail, then write the
  body.
- Conventional Commits with the crate as scope. Every commit ends with
  `Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>`.

## Review focus

Each line names a condition no single obvious test covers. The task that owns
the code has a test for it.

1. One nested interface used by two nested members (`slot0` and `slots` both
   nest `Widget`): a margin or tolerance for the instance of `slot0` must not
   apply to instance 0 of `slots`. Tasks 3 and 4.
2. Instance numbers that are not contiguous and not ordered by index:
   `Instance::new(i)` must give the number of index `i`, not row `i` of
   `Interface::NESTED`. Task 2.
3. An index at or past the count, and `usize::MAX`: `Instance::new` returns
   `None` and does not panic. The named form has one instance, so index 1 is
   `None`. Task 1.
4. An outer member and an instance member with the same ordinal: an entry for
   one must not apply to the other, in both directions. Tasks 3 and 4.
5. A nested member whose interface is in another package of the crate, and a
   nested member of an `internal` interface: the generated marker type compiles
   and has the visibility of the member marker types. Task 2.

---

### Task 1: `NestedMember` and `Instance` in `ridl-rt`

**Files:**

- Modify: `crates/ridl-rt/src/contract.rs` (beside `NestedInstance`)
- Create: `crates/ridl-rt/tests/nested_member.rs`
- Modify: `docs/design/ridl-rt.md` (the `contract` row of the module table, and
  the section that describes `NestedInstance`)
- Modify: `docs/decisions/ADR-0021-ridl-rt-0.1-api-and-release.md` (an amendment
  of decision 24 dated 2026-12-19, its "Documents amended" table) and
  `docs/decisions/README.md` (the ADR-0021 entry)
- Modify: the `runtime-crates` dump under `freeze/` with
  `cargo xtask freeze update`

**Interfaces:**

- Produces, in `ridl_rt::contract`:

  ```rust
  pub trait NestedMember {
      type Outer: Interface;
      type Iface: Interface;
      const INSTANCES: &'static [InterfaceNo];
  }
  pub struct Instance<N: NestedMember> { /* private */ }
  impl<N: NestedMember> Instance<N> {
      pub const fn new(index: usize) -> Option<Self>;
      pub const fn number(self) -> InterfaceNo;
  }
  ```

  `Instance<N>` implements `Clone`, `Copy` and `Debug` for every `N`, written by
  hand so that no bound on `N` is added. `Debug` prints the number.

- [ ] **Step 1: Write the tests** in `crates/ridl-rt/tests/nested_member.rs`,
      with a hand-written `Outer` and `Inner` interface (copy the shape of the
      test interfaces in `crates/ridl-rt/tests/tolerance.rs`) and two markers:
      `Slots` with
      `INSTANCES = &[InterfaceNo(7), InterfaceNo(4), InterfaceNo(9)]` and
      `Slot0` with `INSTANCES = &[InterfaceNo(5)]`.

  ```rust
  #[test]
  fn an_index_gives_the_number_at_that_index() {
      assert_eq!(Instance::<Slots>::new(0).map(Instance::number), Some(InterfaceNo(7)));
      assert_eq!(Instance::<Slots>::new(1).map(Instance::number), Some(InterfaceNo(4)));
      assert_eq!(Instance::<Slots>::new(2).map(Instance::number), Some(InterfaceNo(9)));
  }
  #[test]
  fn an_index_past_the_count_gives_none() {
      assert!(Instance::<Slots>::new(3).is_none());
      assert!(Instance::<Slots>::new(usize::MAX).is_none());
      assert!(Instance::<Slot0>::new(1).is_none());
  }
  #[test]
  fn new_is_usable_in_a_const() {
      const SECOND: Option<Instance<Slots>> = Instance::new(1);
      assert_eq!(SECOND.map(Instance::number), Some(InterfaceNo(4)));
  }
  #[test]
  fn an_instance_is_copy_and_prints_its_number() {
      let i = Instance::<Slot0>::new(0).unwrap();
      let j = i;
      assert_eq!(i.number(), j.number());
      assert!(format!("{i:?}").contains('5'));
  }
  ```

- [ ] **Step 2: See them fail by assertion.** Add the trait and the struct with
      a `new` that returns `None`. Run
      `cargo test --locked -p ridl-rt --test nested_member`. Expected: three
      tests fail on their assertions.
- [ ] **Step 3: Implement** `new` and `number`. `new` reads `N::INSTANCES` with
      a bounds check, with no panic path.
- [ ] **Step 4: Run** `cargo test --locked -p ridl-rt` and
      `cargo check --locked -p ridl-rt --no-default-features --target thumbv7em-none-eabihf`.
      Expected: pass.
- [ ] **Step 5: Docs and freeze.** Add the two items to the records listed
      above. Run `cargo xtask freeze update`, then `just freeze-check`.
      Expected: the dump gains lines and loses none.
- [ ] **Step 6: Commit**
      `feat(ridl-rt): add the handle of a nested interface instance`.

### Task 2: the marker type of a nested member in the generated crate

**Files:**

- Modify: `crates/ridl-backend-rust/src/descriptors.rs` (emit the type where the
  interaction marker types of the interface are emitted; `nested_slots` gives
  the members in slot order and `slot.instances[i].number` the number of index
  `i`)
- Modify: `crates/ridl-backend-rust/src/claims.rs` (claim the name in the type
  namespace, as the descriptor of a member is claimed)
- Modify: `crates/ridl-backend-rust/tests/nested_face.rs`,
  `crates/ridl-backend-rust/tests/name_collision_claims.rs`
- Regenerate: `crates/ridl-backend-rust/tests/generated/nested_face.rs`
  (`RIDL_UPDATE_GENERATED=1 cargo test --locked -p ridl-backend-rust --test interaction_face_regeneration`),
  the `ridlc` corpus snapshots
  (`INSTA_UPDATE=always cargo test --locked -p ridlc --test corpus`), the dumps
  under `freeze/generated/` (`cargo xtask freeze update`)
- Modify: `docs/decisions/ADR-0038-nested-members-rust-face.md` (an amendment of
  decision 9 dated 2026-12-19, its "Documents amended" table),
  `docs/decisions/README.md` (the ADR-0038 entry), `docs/book/nested-members.md`
  (the Rust face section: one sentence and the name rule)

**Interfaces:**

- Consumes: `::ridl_rt::contract::NestedMember`, `Instance` (Task 1).
- Produces, for each nested member `m` of interface `I`: a unit struct named by
  the rule of the member marker types (interface name, then member name:
  `ScreenSlots`, `ScreenSlot0`), `pub` under `#[doc(hidden)]`, with the
  visibility rule of the member marker types, and

  ```rust
  impl ::ridl_rt::contract::NestedMember for ScreenSlots {
      type Outer = Screen;
      type Iface = Widget; // `nested_type_path` of the target
      const INSTANCES: &'static [::ridl_rt::contract::InterfaceNo] = &[/* index order */];
  }
  ```

  It is emitted wherever `Interface::NESTED` is emitted.

- [ ] **Step 1: Write the tests** in `tests/nested_face.rs`, against the
      `include!`d fixture (`Screen` has `slot0` and `slots[5]`; `Panel` has
      `widget`):

  ```rust
  #[test]
  fn a_nested_member_marker_lists_its_instances_in_index_order() {
      use ridl_rt::contract::{Instance, Interface, NestedMember};
      for (index, number) in <ScreenSlots as NestedMember>::INSTANCES.iter().enumerate() {
          let row = Screen::NESTED.iter().find(|n| n.number == *number).unwrap();
          assert_eq!(row.name, format!("Screen.slots.{index}"));
          assert_eq!(Instance::<ScreenSlots>::new(index).unwrap().number(), *number);
      }
      assert_eq!(<ScreenSlots as NestedMember>::INSTANCES.len(), 5);
      assert!(Instance::<ScreenSlots>::new(5).is_none());
  }
  #[test]
  fn the_named_form_has_one_instance() {
      use ridl_rt::contract::{Instance, Interface, NestedMember};
      let only = Instance::<ScreenSlot0>::new(0).unwrap().number();
      let row = Screen::NESTED.iter().find(|n| n.number == only).unwrap();
      assert_eq!(row.name, "Screen.slot0");
      assert_eq!(<ScreenSlot0 as NestedMember>::INSTANCES.len(), 1);
  }
  ```

  Add one test in `tests/name_collision_claims.rs`, in the style of the existing
  tests there: a package that declares a type named `ScreenSlots` beside an
  interface `Screen` with a nested member `slots` gets the refusal the claim of
  a member descriptor gives.

- [ ] **Step 2: See them fail by assertion.** Emit the type with an empty
      `INSTANCES`, regenerate the fixture, and run
      `cargo test --locked -p ridl-backend-rust --test nested_face`. Expected:
      both tests fail on the length assertions.
- [ ] **Step 3: Implement** the emission and the claim.
- [ ] **Step 4: Check review focus 2 and 5.** The fixture's numbers of `slots`
      must not be in index order in `Screen::NESTED` for the first test to mean
      something: confirm this in `tests/generated/nested_face.rs`, and if they
      are in order, add an instance case whose locked numbers are not (the
      corpus `crates/ridlc/tests/corpus/nested-face` has a lock file). Confirm
      that the corpus covers a nested member whose interface is in another
      package and one of an `internal` interface; if either is missing, add a
      unit test in `crates/ridl-backend-rust/src/tests.rs` on the emitted
      tokens.
- [ ] **Step 5: Regenerate and run.** Run the three regeneration commands above,
      then `cargo test --locked -p ridl-backend-rust -p ridlc` and
      `just freeze-check`. Read the snapshot diff: it adds marker types and
      changes nothing else.
- [ ] **Step 6: Docs.** Amend the records listed above.
- [ ] **Step 7: Commit**
      `feat(ridl-backend-rust): emit a marker type for each nested member`.

### Task 3: a margin for one member of an instance

**Files:**

- Modify: `crates/ridl-rt-timed/src/options.rs` (`MemberMargins`),
  `crates/ridl-rt-timed/src/timed.rs` (`timed_with_margins`, about line 96)
- Modify: `crates/ridl-rt-timed/src/tests/nested.rs`
- Modify: `docs/book/generated-code.md` (the paragraph on `MemberMargins`)

**Interfaces:**

- Consumes: `ridl_rt::contract::{NestedMember, Instance}` (Task 1).
- Produces:

  ```rust
  impl<I: Interface> MemberMargins<I> {
      pub fn member_in<M, N>(self, instance: Instance<N>, margin: Margin) -> Self
      where N: NestedMember<Outer = I>, M: Interaction<Iface = N::Iface>;
  }
  ```

  `MemberMargins` stores `(InterfaceNo, Ordinal, Margin)` entries. `member`
  records under `I::NUMBER`. `timed_with_margins` gives `build_plan` the entries
  of the number it plans, for the outer interface and for each instance.
  `build_plan` keeps its signature.

- Test fixture, added to `src/tests/nested.rs`: marker types `OuterSlots`
  (`INSTANCES = &[SLOT0, SLOT1]`, `Outer = Outer`, `Iface` the widget interface)
  and a widget signal marker `WidgetW` for ordinal `W`. If the file has no
  interface type for the widget member list, add one whose `MEMBERS` is the list
  the instances already use.

- [ ] **Step 1: Write the tests.**

  ```rust
  #[test]
  fn an_instance_member_margin_moves_the_refresh_of_that_instance_only() {
      // `w @[100ms..1s]`: the default refresh is at 900 ms. A ratio of 0.5
      // moves it to 500 ms.
      let slot0 = Instance::<OuterSlots>::new(0).unwrap();
      let margins = MemberMargins::<Outer>::default()
          .member_in::<WidgetW, _>(slot0, Margin::new(0.5, core::time::Duration::ZERO));
      // set and commit (SLOT0, W), (SLOT1, W) and (OUTER, A) at 0, step to 600 ms:
      // (SLOT0, W) has a new seq; (SLOT1, W) and (OUTER, A) have not.
      // step to 900 ms: (SLOT1, W) and (OUTER, A) have a new seq.
  }
  #[test]
  fn a_second_entry_for_one_instance_member_replaces_the_first() {
      // member_in(slot0, 0.5) then member_in(slot0, 0.1): refresh at 900 ms.
  }
  ```

  Write the bodies in the style of
  `outer_member_margin_does_not_reach_an_instance` in the same file, which stays
  unchanged and pins the other direction of review focus 4. Add a `compile_fail`
  doctest on `member_in` for each check, with its error code: a member type of
  the outer interface, and an instance of a nested member of another outer
  interface.

- [ ] **Step 2: See them fail by assertion.** Add `member_in` with a body that
      returns `self` unchanged. Run
      `cargo test --locked -p ridl-rt-timed --all-features nested`. Expected:
      the first test fails at "has a new seq" for `(SLOT0, W)` at 600 ms.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `cargo test --locked -p ridl-rt-timed --all-features` and
      `cargo test --locked -p ridl-rt-timed --no-default-features`. Expected:
      pass, the doctests included.
- [ ] **Step 5: Docs.** Correct the rustdoc of `MemberMargins`, the comment in
      `timed_with_margins`, and the book paragraph. Add the instance form to the
      book's example.
- [ ] **Step 6: Commit**
      `feat(ridl-rt-timed): set the margin of a member of a nested instance`.

### Task 4: a tolerance for one signal of an instance

**Files:**

- Modify: `crates/ridl-rt-timed/src/consumer/mod.rs` (`ConsumeOptions`,
  `resolve`)
- Modify: `crates/ridl-rt-timed/src/tests/nested.rs`
- Modify: `docs/book/generated-code.md` (the section "Choosing the slack")

**Interfaces:**

- Consumes: Task 1, and the fixture markers of Task 3.
- Produces:

  ```rust
  impl<I: Interface> ConsumeOptions<I> {
      #[must_use]
      pub fn signal_in<M, N>(self, instance: Instance<N>, tolerance: Tolerance) -> Self
      where N: NestedMember<Outer = I>, M: Signal<Iface = N::Iface>;
  }
  ```

  `ConsumeOptions` stores `(InterfaceNo, Ordinal, Tolerance)` entries. `signal`
  records under `I::NUMBER`. `resolve` looks up `(iface, ord)`, then the value
  of `tolerance`, then returns `None`.

- [ ] **Step 1: Write the tests**, in the style of
      `consumer_reports_instance_stale_then_fresh` in the same file:

  ```rust
  #[test]
  fn an_instance_signal_tolerance_delays_stale_for_that_instance_only() {
      // options: signal_in::<WidgetW, _>(slot0, DEFAULT with allowance_floor 400 ms).
      // The port's tolerance is EXACT. `w` has max 1 s.
      // After 1 s + 1 µs with no new sample: Stale for (SLOT1, W), none for (SLOT0, W).
      // After 1.4 s + 1 µs: Stale for (SLOT0, W).
  }
  #[test]
  fn an_outer_signal_tolerance_does_not_reach_an_instance_signal() {
      // options: signal::<OuterA>(floor 400 ms). (SLOT0, W) is Stale after 1 s + 1 µs.
  }
  ```

  Add the two `compile_fail` doctests on `signal_in`, as in Task 3.

- [ ] **Step 2: See them fail by assertion.** Add `signal_in` with a body that
      returns `self` unchanged. Run
      `cargo test --locked -p ridl-rt-timed --all-features nested`. Expected:
      the first test fails because `(SLOT0, W)` is `Stale` after 1 s.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `cargo test --locked -p ridl-rt-timed --all-features`.
      Expected: pass.
- [ ] **Step 5: Docs.** Correct the rustdoc of `ConsumeOptions::signal` and
      `resolve`, and the book section. In the rustdoc of
      `Loopback::set_signal_tolerance` (`crates/ridl-loopback/src/lib.rs`), say
      that `Instance::number` gives the number for `set_signal_tolerance_at`.
- [ ] **Step 6: Commit**
      `feat(ridl-rt-timed): set the tolerance of a signal of a nested instance`.

### Task 5: sinks for the members of an instance

**Files:**

- Modify: `crates/ridl-rt-timed/src/sink.rs`
- Modify: `crates/ridl-rt-timed/tests/tokio.rs`
- Modify: `crates/ridl-rt-timed/src/lib.rs` and `crates/ridl-rt-timed/README.md`
  (the sentences on the sinks),
  `docs/technotes/walking-skeleton-architecture.md` (the `ridl-rt-timed` entry),
  `docs/book/nested-members.md` (the bullet "The timed bind covers the views")

**Interfaces:**

- Consumes: Task 1.
- Produces, under the `tokio` feature:

  ```rust
  impl<I: Interface, W> Timed<I, W> {
      pub fn signal_sink_in<M, N>(self, instance: Instance<N>) -> SignalSink<I, W, M>
      where N: NestedMember<Outer = I>, M: Signal + Interaction<Iface = N::Iface>;
      pub fn event_sink_in<M, N>(self, instance: Instance<N>) -> OccurrenceSink<I, W, M>
      where N: NestedMember<Outer = I>, M: Event + Interaction<Iface = N::Iface>;
  }
  ```

  `SignalSink` and `OccurrenceSink` keep their three type parameters and hold
  the interface number they write under. Their `Sink` implementations apply to a
  member of any interface; the constructors are the only way to build one, so
  the number is always valid for `M`. A sink built with `signal_sink` or
  `event_sink` behaves as before.

- [ ] **Step 1: Write the tests** in `tests/tokio.rs`, in the style of the
      existing sink tests there. If that file has no interface with a nested
      instance, add a small one with one instance and the markers it needs.

  ```rust
  #[tokio::test]
  async fn an_instance_signal_sink_publishes_under_the_number_of_the_instance() {
      // send one value through signal_sink_in::<WidgetW, _>(slot0), flush;
      // a read of (SLOT0, W) returns it, and (OUTER, A) is still Init.
  }
  #[tokio::test]
  async fn an_instance_event_sink_raises_under_the_number_of_the_instance() {
      // send one occurrence through event_sink_in::<WidgetWe, _>(slot0), flush;
      // the consumer of the outer interface receives it with iface SLOT0.
  }
  ```

  Add the two `compile_fail` doctests on `signal_sink_in`, as in Task 3.

- [ ] **Step 2: See them fail by assertion.** Add the two functions with a body
      that builds the sink under `I::NUMBER`. Run
      `cargo test --locked -p ridl-rt-timed --all-features --test tokio`.
      Expected: the first test fails because `(SLOT0, W)` is still `Init`.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `cargo test --locked -p ridl-rt-timed --all-features`,
      `cargo clippy --locked -p ridl-rt-timed --all-features --all-targets -- -D warnings`
      and `just freeze-check`. Expected: pass; the `runtime-crates` dump needs
      `cargo xtask freeze update` for the new functions of Tasks 3 to 5.
- [ ] **Step 5: Docs.** Correct the rustdoc of `signal_sink` and `event_sink`
      and the records listed above. After this step
      `git grep -n '1538' -- crates docs/book docs/design docs/technotes`
      returns nothing.
- [ ] **Step 6: Commit**
      `feat(ridl-rt-timed): add sinks for the members of a nested instance`.

## After the last task

- Run the branch review, then garden `docs/wip/` (the design and this plan move
  to `docs/archive/`) before the pull request. The pull request closes
  driftsys/ridl#1538.

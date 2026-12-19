# A typed handle for one nested interface instance

Date: 2026-12-19. Tracks driftsys/ridl#1538, part of driftsys/ridl#1512.

## Intent

A program sets timing for one member of an interface by naming the generated
marker type of the member: `MemberMargins::member::<CabinWarning>(..)`,
`ConsumeOptions::signal::<CabinTemperature>(..)`, `timed.signal_sink::<M>()`. A
marker type names its interface. It does not name an instance, so these entry
points do not reach a member of a nested interface instance. A `Screen` with
five `Widget` slots has five signals `Widget.level`, and the program can give
none of them its own margin, tolerance or sink.

The timing itself already works for nested members: `Timed` and the consumer key
every member by (interface number of the instance, ordinal). The missing part is
a way for a program to name one instance, with the compiler checking the name.

## Goals

- A program names one instance of a nested member with generated names, in the
  same form as the face accessor `screen.slots(1)`: the member and an index.
- The compiler rejects a member type that does not belong to the nested
  interface, and an instance that does not belong to the wrapped interface.
- The four functions of `ridl-rt-timed` that take a member type each get a
  sibling that takes an instance and a member type.
- Every change is additive for the frozen surfaces `runtime-crates` and
  `generated-crate`.

## Non-goals

- No change to how timing is applied, and no change to `Timed`, the consumer or
  any runtime behaviour.
- No typed setter in `ridl-loopback` or its `Node`.
  `Loopback::set_signal_tolerance_at(number, ordinal, ..)` reaches a nested
  signal today, and the handle of this design gives it the number.
- No TypeScript change. TypeScript has no producer timing (driftsys/ridl#1490).
- No change to the codegen `Model` or to any codegen plugin.
- Nesting stays one level deep (ADR-0037), so a handle names one level.

## Anti-goals

- A program must not have to find an instance by its position in
  `Interface::NESTED` or by matching the string `"Screen.slots.1"`. The numbers
  of one member are not contiguous and are not ordered by index, so the position
  is not the index.
- A generated name must not change the meaning of an existing path. In
  particular no inherent constant is added to an interface marker type, because
  `Screen::NAME` would then stop naming `Interface::NAME` for a nested member
  that is called `name`.

## What exists today

- `ridl_rt::contract::Interface::NESTED` lists one `NestedInstance` (number,
  name, members) per instance, in the order of the catalog rows.
- The generated crate has one marker type per member, named after the interface
  and the member (`ScreenBrightness`), `pub` under `#[doc(hidden)]`. There is no
  generated name for a nested member or for an instance.
- The faces reach an instance with an accessor: `slots(index)` returns `None`
  for an index of `SLOTS` or more, and `slot0()` returns the one instance of the
  named form.
- `ridl-rt-timed` has four functions bound by `Interaction<Iface = I>`:
  `Timed::signal_sink`, `Timed::event_sink`, `MemberMargins::member` and
  `ConsumeOptions::signal`. `SignalSink` and `OccurrenceSink` write under
  `I::NUMBER`.

## Approaches

1. **A raw interface number.** `timed.signal_sink_at::<WidgetLevel>(number)`. It
   changes `ridl-rt-timed` only. The program finds the number in
   `Screen::NESTED` by position or by name string, which is the anti-goal above,
   and a number of another interface is found only when the program runs.
2. **A generated marker type per nested member, and a handle built from it and
   an index.** Chosen. The compiler checks both relations, the spelling matches
   the face accessor, and the number-based functions of approach 1 become the
   internal layer under it. It adds to `ridl-rt` and to the generated crate.
3. **The member name and an index as values.**
   `signal_sink_in::<WidgetLevel>("slots", 1)`. No generation change, and a
   wrong name is found only when the program runs.

The owner chose approach 2 on 2026-12-19.

## Design

### `ridl-rt`: the trait and the handle

`contract` gains two items.

```rust
/// A nested member of an interface: the descriptor that generated code
/// implements once for each nested member.
pub trait NestedMember {
    /// The interface that declares the member.
    type Outer: Interface;
    /// The interface that the member nests.
    type Iface: Interface;
    /// The interface numbers of the instances, in index order. The named form
    /// has one.
    const INSTANCES: &'static [InterfaceNo];
}

/// One instance of the nested member `N`.
pub struct Instance<N: NestedMember> { /* the number */ }

impl<N: NestedMember> Instance<N> {
    /// The instance `index`, or `None` for an index of `N::INSTANCES.len()`
    /// or more.
    pub const fn new(index: usize) -> Option<Self>;
    /// The interface number of the instance.
    pub const fn number(self) -> InterfaceNo;
}
```

`Instance` is `Copy`, `Clone` and `Debug` for every `N`, with no bound on `N`
beyond the trait. It has no public field and no other constructor, so a value of
`Instance<N>` always holds a number from `N::INSTANCES`.

`new` returns `Option`, as the face accessor `slots(index)` does. It is a
`const fn`, so a program that wants the check at compile time writes
`const SECOND: Instance<ScreenSlots> = match Instance::new(1) { Some(i) => i, None => panic!() };`.

### The generated crate: one marker type per nested member

For each nested member the Rust backend emits a unit struct beside the member
marker types, named by the same rule (interface name, then member name):
`ScreenSlots` for `slots` and `ScreenSlot0` for `slot0`. It is `pub` under
`#[doc(hidden)]`, as a member marker type is, and it implements `NestedMember`:

```rust
#[doc(hidden)]
pub struct ScreenSlots;
impl ::ridl_rt::contract::NestedMember for ScreenSlots {
    type Outer = Screen;
    type Iface = Widget;
    const INSTANCES: &'static [::ridl_rt::contract::InterfaceNo] = &[
        ::ridl_rt::contract::InterfaceNo(5), /* .. one per index .. */
    ];
}
```

The numbers are the ones `Interface::NESTED` of the outer interface already
holds, in index order. The struct is emitted wherever `Interface::NESTED` is,
which includes a nested interface that has `fixed` members only and a build with
no encoding listed.

The visibility follows the member marker types: the marker of a nested member of
an `internal` interface is visible inside the generated crate only.

### `ridl-rt-timed`: four siblings

Each takes the member type first, so a call names it and infers the rest.

```rust
impl<I: Interface, W> Timed<I, W> {
    pub fn signal_sink_in<M, N>(self, instance: Instance<N>) -> SignalSink<I, W, M>
    where N: NestedMember<Outer = I>, M: Signal + Interaction<Iface = N::Iface>;
    pub fn event_sink_in<M, N>(self, instance: Instance<N>) -> OccurrenceSink<I, W, M>
    where N: NestedMember<Outer = I>, M: Event + Interaction<Iface = N::Iface>;
}
impl<I: Interface> MemberMargins<I> {
    pub fn member_in<M, N>(self, instance: Instance<N>, margin: Margin) -> Self
    where N: NestedMember<Outer = I>, M: Interaction<Iface = N::Iface>;
}
impl<I: Interface> ConsumeOptions<I> {
    pub fn signal_in<M, N>(self, instance: Instance<N>, tolerance: Tolerance) -> Self
    where N: NestedMember<Outer = I>, M: Signal<Iface = N::Iface>;
}
```

A program writes:

```rust
let second = Instance::<ScreenSlots>::new(1).expect("slots has five instances");
let margins = MemberMargins::<Screen>::default()
    .member_in::<WidgetLevel, _>(second, Margin::new(0.25, Duration::from_millis(20)));
let sink = timed.signal_sink_in::<WidgetLevel, _>(second);
```

Rules:

- **The sinks.** `SignalSink` and `OccurrenceSink` keep their type parameters
  and hold the interface number they write under. The `Sink` implementations
  accept a member of the wrapped interface or of a nested interface. A sink of
  an instance behaves as a sink of the outer interface does, under the number of
  the instance.
- **The margins.** `MemberMargins` keys an entry by (interface number, ordinal).
  `member` records under `I::NUMBER`, and `member_in` records under the number
  of the instance. An entry of `member` does not apply to a member of an
  instance that has the same ordinal: `timed_with_margins` passes the entries
  for the number of the outer interface only today, and that stays. `build_plan`
  takes the entries of one interface number. The existing rules of an entry
  apply unchanged: the cap of the floor, the plan checks, the retry floor of an
  event, no effect for a strict signal, a command, a query or a fixed member,
  and a second entry for the same key replaces the first.
- **The tolerance.** `ConsumeOptions` keys an entry by (interface number,
  ordinal) too. `signal` records under `I::NUMBER`, as `resolve` assumes today,
  and `signal_in` records under the number of the instance. The lookup order
  stays: the entry of the signal, then `tolerance`, then the port.

Each sibling is under the same cargo feature as the function it stands beside.

## What is left to the builder

- Where the backend emits the marker type and how it reuses the existing name
  rule and its collision handling for member marker types.
- Whether the `Sink` implementations are relaxed in place or written a second
  time. The public types and their existing behaviour must not change.
- The exact `where` clauses, as long as the two compile-time checks hold.
- The minimum supported Rust version of `ridl-rt` is 1.88; confirm that
  `Instance::new` compiles as a `const fn` there.

## Compatibility

- `ridl-rt`: two new items in `contract`. Additive.
- Generated crate: one new `pub` struct per nested member. Additive. The dumps
  under `freeze/generated/` and the corpus snapshots change.
- `ridl-rt-timed`: four new functions. The change of the key of `MemberMargins`
  is internal.
- A crate generated before this change has no marker type for a nested member,
  so the new functions cannot be called for it. Nothing else changes for it.

## Tests

- A compile-fail test for each compile-time check: a member of another
  interface, and an instance of a nested member of another outer interface.
- `Instance::new` returns `None` at `INSTANCES.len()` and the right number for
  every index, on a generated crate whose numbers are not contiguous.
- A margin set with `member_in` changes the refresh time of that instance's
  signal only: not the same member of another instance, and not a member of the
  outer interface with the same ordinal.
- A tolerance set with `signal_in` changes the `Stale` report of that instance's
  signal only.
- A sink built with `signal_sink_in` and with `event_sink_in` publishes under
  the number of the instance.
- A margin of `member` and a tolerance of `signal` still do not apply to a
  member of an instance with the same ordinal. This is the behaviour today, so
  the test is written before the change.
- The generated marker types are pinned by the corpus snapshot of `nested-face`,
  and the generated crate still passes its lint and edition checks.

## Records to amend when this lands

- ADR-0038 decision 9 (the descriptors list the instances): the marker type of a
  nested member.
- ADR-0021 decision 24: `contract::NestedMember` and `contract::Instance`.
- `docs/design/ridl-rt.md`, the module table and the descriptors.
- `docs/book/nested-members.md` and the timing sections of
  `docs/book/generated-code.md`, which say today that a member of an instance
  has no margin, tolerance or sink of its own.
- The rustdoc sentences in `ridl-rt-timed` and `ridl-loopback` that cite
  driftsys/ridl#1538.

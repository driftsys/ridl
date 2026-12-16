# Timed signals and events of nested interface instances — design

Issue: driftsys/ridl#1528, part of driftsys/ridl#1512. Plan:
[2026-12-14-timed-nested-plan.md](2026-12-14-timed-nested-plan.md).

## Intent

A nested instance has its own interface number
([ADR-0038](../decisions/ADR-0038-nested-members-rust-face.md) decisions 3 and
9), and a generated nested view writes and raises with that number through the
port of its outer face. Today `Timed<I, W>` admits a write only when
`iface == I::NUMBER`, its timing state is keyed by ordinal alone, its inner
sends all use `I::NUMBER`, and `TimedConsumer<I>` subscribes and reads on
`I::NUMBER` only. So a timed outer face refuses every write of its views with
`Contract::UnknownInteraction`, and a timed consumer never sees an instance.
ADR-0038 decision 10 lists "`ridl-rt-timed` over an instance" as refused.

After this change, one `Timed<Outer, W>` times the outer interface and every
instance that `Outer::NESTED` lists, one `TimedConsumer<Outer, P>` watches all
of them, and `TimedComponent::timed_publisher` over an outer face covers its
views with no change of signature.

## Approaches considered

- **A. One flat core keyed by (number, ordinal).** The engine's `Core`, `Send`,
  `Staged` and `DrainReport` change their key from `Ordinal` to a pair. Every
  engine test (about 1,100 lines in `engine/*_tests.rs`) changes its keys, and
  the report has to split the pairs back into the outer and the instance counts.
- **B. One core per interface number (picked).** A new `Cores` holds one
  unchanged `Core` per number of the subtree, in subtree order, and exposes the
  methods the wrapper and the timer call today, with the number added where a
  method names a member. The state is still keyed by (number, ordinal): by
  number to the core, then by ordinal inside it. The engine and its tests do not
  change; each instance's `DrainReport` and deferred errors already live in its
  own core, which is what the additive report needs.
- **C. One `Timed` per instance over a shared inner port.** Each view would need
  its own wrapper, its own timer and a shared inner port, and the outer face
  holds one port. Refused by ruling 1 below.

## Decisions

Rulings 1 to 6 were taken by the controller before this design; decisions 7 to
12 follow from them.

1. **One wrapper governs the subtree.** `Timed<Outer, W>` times the outer number
   and every number in `Outer::NESTED`. `NestedInstance` carries a number, a
   catalog row name and the members, and no nested list of its own, and the
   language refuses nesting deeper than one level (ADR-0037), so the walk of the
   subtree is one level deep. A deeper walk needs a new field on
   `NestedInstance` first.
2. **The timing state is keyed by (number, ordinal).** By approach B: one `Core`
   per number. The wrapper's own lists — the staged writes of a clone, the
   reported caps, the wakers of the sinks and the retry times — change their key
   from `Ordinal` to `(InterfaceNo, Ordinal)`. Each inner send carries the
   number of its core, not `I::NUMBER`.
3. **Admission.** `set`, `invalidate`, `touch` and `raise` admit `(iface, ord)`
   when `iface` is the outer number or a number in `NESTED`, and `ord` is a
   member of the matching kind in that number's member list. Any other number or
   ordinal is refused with `Contract::UnknownInteraction`, as today.
4. **The error and report surface grows additively.**
   - `Timed::take_error(ord)` keeps its signature and its meaning: the outer
     number's member. It stays in the `impl<I, W>` block with no bound on `I`,
     and reads the outer number that `Shared` already stores.
   - New
     `Timed::take_error_of(&self, iface: InterfaceNo, ord: Ordinal) -> Option<DeferredError>`
     takes the deferred error of any number of the subtree.
   - The four fields of `DrainReport` keep counting the outer number's members
     only. The struct is `#[non_exhaustive]`; it gains
     `pub nested: Vec<(InterfaceNo, DrainReport)>`, one entry per instance
     number with a non-zero count, in subtree order. A report inside `nested`
     has an empty `nested`.
   - `TimedError` is `#[non_exhaustive]`; it gains
     `InstanceRefreshUnmeetable { iface, ordinal }` and
     `InstancePeriodTooShort { iface, ordinal }` for a member of an instance.
     The two existing variants stay for the outer number's members.
   - `Update` is `#[non_exhaustive]`; it gains
     `InstanceSample { iface, ord, sample, bytes }`,
     `InstanceStale { iface, ord }` and `InstanceFresh { iface, ord }`.
     `Sample`, `Stale` and `Fresh` stay for the outer number. `Occurrence`
     already carries `occurrence.iface` and does not change.
5. **The consumer covers the subtree.** `ConsumeExt::consume::<I>()` subscribes
   the events of every number in the subtree that has an event (one `subscribe`
   per number), watches every signal of every number, registers
   `Interest::Event(n)` and `wake_on_publish(n)` for each number, and cancels
   each publish waker in `Drop`. A subscribe refusal on any number returns that
   `SubscribeError`, as today.
6. **`TimedComponent` does not change its API.** `timed_publisher` calls
   `timed_with::<F::Interface>`, which now builds the subtree. The component
   still provides the outer interface only (ADR-0038 option C).
7. **One plan per instance.** `build_plan` runs on each number's member list. An
   instance's error names the instance number. The warnings are logged with the
   instance's catalog row name in place of `I::NAME`.
8. **A repeated number is ignored.** Generated tables never repeat a number. In
   a hand-written `Interface` whose `NESTED` repeats a number, or lists the
   outer number, the first entry for a number wins.
9. **`commit` and `commit_interface`.** driftsys/ridl#1534 adds
   `SignalWriter::commit_interface(iface)`, whose default calls `commit()`, and
   the generated nested-view `commit` calls it. `Timed` keeps the default: a
   view's commit hands every write that the clone staged, for every number, to
   the cores, and the inner sends end with one inner `commit()`. That is the
   behaviour ADR-0038 decision 5 states ("the views of one face share its
   commit"), so this design does not change it. With per-number cores, an
   override that commits only one number's staged writes is a small additive
   change; it belongs to driftsys/ridl#1518.
10. **The sinks stay on the outer interface.** `Timed::signal_sink::<M>()` and
    `event_sink::<M>()` require `M: Interaction<Iface = I>`, and a nested
    member's marker names the nested interface. A sink for an instance member is
    not part of this change.
11. **The freeze row.** `runtime-crates` is a `cargo semver-checks` comparison,
    not a line dump, so no line of `freeze/` changes. The changes are a new
    method, a new field of a `#[non_exhaustive]` struct and new variants of
    three `#[non_exhaustive]` enums, which semver-checks reports as additive.
    The row and its baseline stay.
12. **Behaviour change for an existing user.** An interface with an empty
    `NESTED` behaves exactly as before. An interface with nested members now has
    its instance writes admitted where they were refused, and its consumer
    yields the new `Update` variants, which a `match` already handles through
    its required wildcard arm.

## Test strategy

- Unit tests in `crates/ridl-rt-timed/src/tests/` with a hand-written `Outer`
  whose `NESTED` lists two instances of a `Widget` member list (numbers 2 and
  3), over the loopback and over the recording `Probe` port.
- Producer: an instance write is admitted and reaches the inner port with the
  instance number; an unknown number is refused; the `min` window of an instance
  signal is independent of the outer signal with the same ordinal; a deferred
  send error of an instance is returned by `take_error_of` and counted in
  `report().nested`, and not by `take_error`.
- Plan: an unmeetable instance timing returns the `Instance*` variant with the
  instance number.
- Consumer: an instance sample yields `InstanceSample`, an instance's bound
  yields `InstanceStale` and then `InstanceFresh`, an instance occurrence is
  delivered, and the outer number's items are unchanged.
- Bind: `timed_publisher` of a face over `Outer` admits an instance write.
- `commit_interface` (after driftsys/ridl#1534): a view's `commit_interface(2)`
  also publishes a staged outer write.
- Regression: the existing tests pass unchanged; `cargo xtask freeze check`
  passes with the `runtime-crates` row.

## Doc changes

- ADR-0038: an amendment paragraph in Status, decision 10 drops "`ridl-rt-timed`
  over an instance", and Consequences gains one line on the additive
  `ridl-rt-timed` surface. ADR-0037's Consequences line "`ridl-rt-timed` does
  not cover instances yet" gets a dated amendment note. The ADR index summary of
  ADR-0038, if it names the refusal.
- `ridl-rt-timed` has no record under `docs/design/`; the producer design is
  still `docs/wip/2026-11-26-timed-producer-design.md`. The shipped description
  is the crate documentation (`crates/ridl-rt-timed/src/lib.rs` and
  `README.md`), which gains a section "Nested instances". When the timed
  producer design is gardened, this design is gardened with it.
- Book: `docs/book/generated-code.md`, the timed bind section, gains one
  paragraph that the timed bind of an outer face also times its views; and
  `docs/book/nested-members.md`, "What is generated", gains one line.

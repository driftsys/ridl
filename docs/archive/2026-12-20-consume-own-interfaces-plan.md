# A component requires an interface it offers — implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: use
> superpowers:subagent-driven-development to implement this plan task by task.
> Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `component C { offers A, offers B, requires X }` is legal, where `X`
is an interface that `A` or `B` lists.

**Architecture:** the check `requires_own_service` in `ridl-sem` is the only
thing that refuses the source. Its removal lets the existing resolution,
lowering and generator handle the line. The rest of the work is tests on the
paths that no test reaches today, and the records.

**Spec:** `docs/archive/2026-12-20-consume-own-interfaces-design.md`.

## Global constraints

- No change to the lowering, to the Rust generator, or to a signature of
  `ridl-rt`. If a test shows that one is needed, stop and report it.
- `Role::Both` stays.
- The number 308 is retired and never reused (ADR-0008 decision 13).
- The generated crate of an existing system does not change, byte for byte.
- Dated ADR text is not rewritten.
- Test first; each new test fails first by an assertion, not by a compile error.
  The report holds the text of the failing assertion.

## Review focus

- A component with several instances that requires its own interface: RSDL-409
  and nothing else; a link from every instance to every instance.
- An interface listed by two offered services of the closure still draws
  RSDL-408 and is not resolved to the component itself.
- A component outside the closure, or a package with no system, with such a line
  draws no diagnostic.
- A participant that drops one of its two roles keeps the other.
- A command to oneself: the caller does not wait for a provider that only the
  same thread can poll. The tests poll both sides.

### Task 1: remove the rule

**Files:**

- Modify: `crates/ridl-sem/src/rsdl/resolve.rs` (`requires_own_service` and the
  module comment), `crates/ridl-sem/src/rsdl/closure.rs` (the call, the import,
  the comment at line 71), `crates/ridl-core/src/diag.rs` (the `RSDL_308` row;
  `RETIRED_RSDL_CODES`)
- Modify: `crates/ridlc/tests/corpus.rs` (`RSDL_PROFILE_CODES`),
  `crates/ridlc/tests/corpus/rsdl-diag-showcase/{resolution.rsdl,NOTES}`, the
  snapshots, `freeze/diagnostics.txt` and what "Approve a break" of
  `freeze/README.md` asks for
- Modify: `docs/specification/rsdl-language-reference.md` §3.2, §12, §16.1
- Test: `crates/ridl-sem/src/rsdl/{mod,lower}.rs`,
  `crates/ridl-core/src/diag.rs`, the tests of `crates/ridl-diff`

**Interfaces:**

- Produces: `pub const RETIRED_RSDL_CODES: &[u16] = &[308];` in
  `ridl_core::diag`, next to `RETIRED_TYPL_CODES`.

- [ ] **Step 1: tests of the rule.** In
      `a_requires_line_resolves_to_one_service_and_one_offerer`, replace the
      RSDL-308 case by three: the same source with no system gives `[]`; with
      `system S { H }` it gives `[]`; with `[ instances = (left, right) ]` and
      `system S { H }` it gives `["RSDL-409"]`. Assert for the second that
      `ResolvedRequire.producer == ResolvedRequire.consumer`.
- [ ] **Step 2: tests of the lowering.** One instance placed on one machine: one
      link whose consumer and producer are the same instance, crossing
      `same machine`, and no dependency between distributions. Two instances on
      two machines: four links, two of them `same machine`.
- [ ] **Step 3: run the tests; they fail on RSDL-308.**
- [ ] **Step 4: remove the check** and what only it used.
- [ ] **Step 5: retire the code.** Add the list and the guard test
      `retired_rsdl_codes_are_never_redeclared`, in the form of the two that
      exist. Show that the guard fails when the row is put back.
- [ ] **Step 6: the diff.** One test: the verdict for a `requires` line on the
      component's own interface, added and removed, equals the verdict for the
      same line on another component's interface.
- [ ] **Step 7: the showcase.** Remove `Echo` and its comment, the entry in
      `RSDL_PROFILE_CODES`, and the mention in `NOTES`; remove `EchoService`
      from `contracts.ridl` if nothing else uses it. Regenerate the snapshots
      and read the difference: only RSDL-308 lines and moved positions.
- [ ] **Step 8: the specification.** §3.2 states that a component may require an
      interface that a service it offers lists, that the line resolves by §8 to
      the component itself, and that with several instances an instance receives
      what every instance publishes (RSDL-409). §12 loses its last sentence. The
      row of §16.1 is marked retired in the form the table uses for a retired
      code, or removed when it has none. Follow the footer of
      `ridl-family-overview.md`.
- [ ] **Step 9: the frozen surface.** `cargo xtask freeze update`, then the
      steps of "Approve a break". Only the line `RSDL-308 error` leaves
      `freeze/diagnostics.txt`.
- [ ] **Step 10: commit** as `feat(ridl-sem)!:` with a `BREAKING CHANGE:` footer
      that says that the code RSDL-308 is retired and that no accepted source is
      refused.

### Task 2: the generated crate, the runtimes and the book

**Files:**

- Test: `crates/ridlc/tests/rust_crate_emit.rs`, the tests of
  `crates/ridl-loopback`, a contract test in `crates/ridl-rt-conformance/src`
- Modify: `docs/book/rsdl.md`, `docs/book/generated-code.md` (lines 53 and 60),
  the rustdoc of `Role::Both` in `crates/ridl-rt/src/attach.rs`

**Interfaces:**

- Consumes: the accepted `requires` line of task 1.

- [ ] **Step 1: the whole pipeline.** Build a system of one component that
      offers `A` (lists `W`) and `B` (lists `X`, with a signal, an event and a
      command) and requires `X`. Assert the row
      `InterfaceUse::of::<..X>(..Role::Both)`, `impl
  Provides<X>` and
      `impl Requires<X>`, the link in the system artifact and in the deployment
      descriptor, and that the crate compiles. Assert that the crate of the same
      component with two instances compiles.
- [ ] **Step 2: the loopback.** Over the store and over `Node`: one instance
      binds its provider face and its consumer face of `X` through the marker
      type, reads the signal it publishes, receives the event it raises, and its
      command is served by its own provider. Prefer a committed generated crate
      that a test already builds; if none can carry the marker type, extend the
      program under `examples/cabin` or state in the report what is used
      instead.
- [ ] **Step 3: the conformance suite.** One contract test with the same three
      checks for one participant with both roles, in the base suite when every
      factory can give both faces to one participant, and in an optional suite
      when not. State the choice in the rustdoc of the suite. An addition only.
- [ ] **Step 4: mutation.** Make a runtime drop an occurrence whose sender is
      the receiver; the tests of steps 2 and 3 fail. Report the assertions,
      restore.
- [ ] **Step 5: the book.** `rsdl.md`: one example of the component, what
      changes when `A` moves to a component of its own, and what a component
      with several instances receives. The book holds one `system` fence, so the
      example is a component or a fragment. `generated-code.md` and the rustdoc:
      the role `Both` belongs to a component that requires an interface it
      offers.
- [ ] **Step 6: commit**, code and docs apart.

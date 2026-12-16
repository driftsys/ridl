# Per-instance commit Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** A commit through a nested instance's publisher view publishes only
that instance's staged values; the outer `Publisher`'s `commit` publishes
everything staged on the face (driftsys/ridl#1518).

**Architecture:** `ridl_rt::port::SignalWriter` gains a provided method
`commit_interface(iface)` whose default is `commit()`. The loopback overrides it
to publish only one interface's staged entries. The generated `Publisher` calls
it when it is a nested view (its `iface` differs from its interface's `NUMBER`).

**Tech Stack:** Rust workspace (`ridl-rt`, `ridl-loopback`,
`ridl-rt-conformance`, `ridl-backend-rust`), insta snapshots, `quote`.

**Spec:** `docs/wip/2026-12-12-per-instance-commit-design.md`

## Global Constraints

- Additive only: `cargo xtask freeze check` must pass with the `runtime-crates`
  row in place. If it reports a break, stop and report; do not remove the row.
- `ridl-rt` stays `no_std` capable and builds at its `rust-version` (1.83,
  edition 2021); `just wasm-check` and `just compat-check` cover it in CI.
- Shipped docs and rustdoc name no story ids; plain literal English (AGENTS.md).
- Commit messages: Conventional Commits with a scope from `.git-std.toml`,
  ending with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- Run focused crate tests locally with `--no-fail-fast`; CI runs the full gate.
  Before the last push, run `cargo test --workspace --no-fail-fast` (the xtask
  and plugin crates included).

## Review Focus

1. A top-level `Publisher` over a port that serves several interfaces (a
   component's node attachment): its `commit` still publishes everything staged
   on the port. Pinned by the generator rule in Task 3 (top level keeps
   `commit()`), and by a test in Task 3.
2. `commit_interface` for an interface with nothing staged changes nothing: no
   generation increment, no wake. Test in Task 2.
3. A `touch` staged under one interface and a `set` under another:
   `commit_interface` of the second leaves the touch staged. Test in Task 2.
4. A listener attachment's `commit_interface` publishes nothing. Test in Task 2.
5. Sequence numbers continue across `commit_interface` then `commit` (no reset,
   no double count). Test in Task 2.

---

### Task 1: `SignalWriter::commit_interface` in `ridl-rt`

**Files:**

- Modify: `crates/ridl-rt/src/port.rs` (the `SignalWriter` trait near line 171;
  the `&mut P` impl near line 1310; the `Borrowed` impl near line 1647; the
  module docs)
- Test: `crates/ridl-rt/tests/port_forwarding.rs`,
  `crates/ridl-rt/tests/borrowed_port.rs`
- Docs: `docs/design/ridl-rt.md` (the port section and line 1213),
  `docs/decisions/ADR-0021-ridl-rt-0.1-api-and-release.md` (a dated amendment at
  the end of `## Status`, following the existing amendment paragraphs)

**Interfaces:**

- Produces:
  `fn commit_interface(&mut self, iface: InterfaceNo) { self.commit() }` on
  `SignalWriter`, provided. `&mut P` and `Borrowed<'_, P>` forward it to the
  inner port's `commit_interface`.

- [ ] **Step 1: Write the failing tests.** In `port_forwarding.rs`, the stub
      records which method was called: `&mut stub` calling
      `commit_interface(InterfaceNo(7))` records `CommitInterface(7)`, not
      `Commit`. In `borrowed_port.rs`, the `Recorder` records the same through a
      `Borrowed`. A third test: a writer that does not override the method
      records `Commit` when `commit_interface` is called (the default).
- [ ] **Step 2: Run** `cargo test -p ridl-rt --no-fail-fast`. Expected: the new
      tests fail to compile (no method).
- [ ] **Step 3: Implement** the provided method with rustdoc: it publishes the
      changes staged under `iface` with the rules of `commit` (one generation
      increment and one timestamp for that interface) and leaves every other
      staged change staged; a runtime that does not override it publishes
      everything staged, as `commit` does. Add the two forwarding overrides.
- [ ] **Step 4: Run** `cargo test -p ridl-rt --no-fail-fast` and
      `cargo test -p ridl-rt --all-features --no-fail-fast`. Expected: PASS.
- [ ] **Step 5: Run** `cargo xtask freeze check`. Expected: PASS (a provided
      method is minor). On a break: stop and report.
- [ ] **Step 6: Docs.** `docs/design/ridl-rt.md`: one sentence for the method
      where `SignalWriter` is described; line 1213 stays until Task 4. ADR-0021:
      a dated amendment "Amended 2026-12-12 (driftsys/ridl#1518)" naming the
      provided method, its default, and that it is additive.
- [ ] **Step 7: Commit** `feat(ridl-rt): add SignalWriter::commit_interface`.

### Task 2: the loopback publishes one interface; the conformance test

**Files:**

- Modify: `crates/ridl-loopback/src/handle.rs` (`WriterHandle`, near line 267),
  `crates/ridl-loopback/src/lib.rs` (`Loopback`, near line 605),
  `crates/ridl-loopback/src/node/attachment.rs` (near line 94)
- Modify: `crates/ridl-rt-conformance/src/signals.rs`, the `suite!` list in
  `crates/ridl-rt-conformance/src/lib.rs`
- Test: the loopback's existing signal tests (find the file that tests
  `WriterHandle::commit`; add beside it), `crates/ridl-loopback/tests/node.rs`
  for the listener case

**Interfaces:**

- Consumes: `SignalWriter::commit_interface` (Task 1).
- Produces: `WriterHandle::commit_interface(iface)` publishes only staged
  entries whose key's interface number is `iface`, through the existing
  `Store::commit`; the other entries stay in `self.staged`.

- [ ] **Step 1: Write the failing tests** (loopback):
  - `commit_interface_publishes_only_that_interface`: stage `set` under
    interface A and interface B; `commit_interface(A)`; A reads live with the
    value; B reads as init (nothing published); then `commit()`; B reads live.
  - `commit_interface_with_nothing_staged_changes_nothing`: the generation of A
    is unchanged after `commit_interface(A)` with only B staged (Review Focus
    2).
  - `commit_interface_leaves_a_touch_of_another_interface_staged`: publish A and
    B once; stage `touch` under A and `set` under B; `commit_interface(B)`; A's
    sequence number is unchanged; `commit()`; A's sequence number advanced by
    one (Review Focus 3 and 5).
  - In `tests/node.rs`: a listener attachment's `commit_interface` publishes
    nothing (Review Focus 4).
- [ ] **Step 2: Write the conformance test**
      `a_commit_of_one_interface_leaves_another_interface_staged<F: Factory>`
      with the same assertions as the first loopback test, and add it to the
      `suite!` list. Use `IFACE` and a second interface number the loopback
      factory accepts; if the factory must declare it, say so in the `Factory`
      rustdoc.
- [ ] **Step 3: Run**
      `cargo test -p ridl-loopback --features node --no-fail-fast`. Expected:
      the new tests fail (the default publishes both).
- [ ] **Step 4: Implement** the three overrides. `WriterHandle`: move the
      entries with `key.0 == iface` out of `self.staged` into a temporary map
      and pass it to `store.commit` under the same lock. `Loopback` forwards.
      `Attachment` forwards unless it is a listener.
- [ ] **Step 5: Run**
      `cargo test -p ridl-loopback --features node --no-fail-fast`,
      `cargo test -p ridl-loopback --features debug --no-fail-fast`,
      `cargo test -p ridl-rt-conformance --features debug --no-fail-fast`.
      Expected: PASS.
- [ ] **Step 6: Commit**
      `feat(ridl-loopback): commit the changes of one interface`.

### Task 3: the generated face commits per instance

**Files:**

- Modify: `crates/ridl-backend-rust/src/face.rs` (the `Publish` impl near line
  1940; the `fixed` guard near line 1926; `ViewOf::Publisher` rustdoc text near
  lines 1318-1327 and the struct doc near line 1265)
- Test: `crates/ridl-backend-rust/tests/nested_face.rs`; snapshots under
  `crates/ridl-backend-rust/tests/` and
  `crates/ridlc/tests/snapshots/corpus__rust@nested-face.snap`; the checked-in
  `crates/ridl-backend-rust/tests/generated/nested_face.rs`

**Interfaces:**

- Consumes: `SignalWriter::commit_interface` (Task 1), the loopback override
  (Task 2).
- Produces: the generated `Publish::commit` body:
  `if self.iface == <super::Iface as Interface>::NUMBER { port.commit() } else { port.commit_interface(self.iface) }`
  (written with the existing `#loan` and the interface path the emitter already
  uses). Decision: a top-level publisher keeps `commit()` so a port that serves
  several interfaces behaves as today (Review Focus 1); only a nested view,
  whose `iface` is an instance number, narrows.
- The outer `Publisher` implements `Publish` when its interface has a signal or
  any nested member's interface has a signal. `Invalidate` stays only for its
  own signals.

- [ ] **Step 1: Write the failing tests** in `nested_face.rs`, over `Loopback`:
  - `a_view_commit_publishes_only_its_instance`: through the outer publisher,
    `slots(0).level(10)`, `slots(2).level(30)`, commit only the `slots(0)` view;
    a client reads 10 on instance 0 and init on instance 2; then the outer
    `commit()`; instance 2 reads 30.
  - `the_outer_commit_publishes_every_instance_with_one_stamp`: stage on two
    instances, outer `commit()`, both read live with the same stamp.
  - `a_top_level_publisher_commit_publishes_every_interface_of_its_port`: a
    top-level publisher of one interface and a direct `set` under a second
    interface on the same port; the publisher's `commit()` publishes both.
  - If the fixture has an outer interface with no signal of its own and a nested
    member with signals: `an_outer_publisher_without_own_signals_has_commit`,
    which calls `commit()` on it. If no fixture has that shape, add one to the
    nested-face fixture source.
- [ ] **Step 2: Run** `cargo test -p ridl-backend-rust --test nested_face`.
      Expected: FAIL.
- [ ] **Step 3: Implement** the emitter changes and the rustdoc text: "A commit
      through a view publishes the values staged under that instance; the
      publisher's `commit` publishes every value staged through it and through
      each of its views."
- [ ] **Step 4: Regenerate** the checked-in generated file and accept the
      snapshots (`cargo insta test --accept -p ridl-backend-rust -p ridlc`, or
      the regeneration command the test file's header names); read every
      snapshot diff and keep only the commit and doc changes.
- [ ] **Step 5: Run** `cargo test -p ridl-backend-rust --no-fail-fast`,
      `cargo test -p ridlc --no-fail-fast`, `just demo`. Expected: PASS.
- [ ] **Step 6: Commit**
      `feat(ridl-backend-rust): commit one nested instance through its view`.

### Task 4: documents

**Files:**

- Modify: `docs/specification/ridl-language-reference.md` (§11 near line 1339,
  §14.1), `docs/specification/ridl-family-overview.md` (row 47),
  `docs/book/nested-members.md` (lines 5-6 and 155-160),
  `docs/design/interaction-face.md` (near line 1478), `docs/design/ridl-rt.md`
  (line 1213), `docs/decisions/ADR-0038-nested-members-rust-face.md` (decision
  text near line 111 and a dated amendment at the end of `## Status`),
  `docs/decisions/README.md` (the ADR-0038 summary, if it mentions the shared
  commit)

**Interfaces:**

- Consumes: the behaviour of Tasks 1-3.

- [ ] **Step 1:** Replace each "share its commit" / "not yet" sentence with the
      as-built rule: a view's `commit` publishes its instance; the outer
      `commit` publishes everything staged on the face; the outer publisher has
      `commit` when it or a nested member has a signal. `git grep -n 1518` must
      list no shipped doc that still says the commit is shared.
- [ ] **Step 2:** ADR-0038 amendment "Amended 2026-12-12 (driftsys/ridl#1518)".
- [ ] **Step 3: Run** `prim fmt` on the changed files, `prim lint`,
      `just link-check`, `just doc-path-check`, `just story-id-check`,
      `just book-check`, and `cargo test -p ridl-cli --test book_examples`.
      Expected: PASS.
- [ ] **Step 4: Commit** `docs(ridl): per-instance commit of nested members`.

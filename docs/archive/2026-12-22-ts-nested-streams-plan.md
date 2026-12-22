# Streams of nested interface members in TypeScript: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development to implement this plan task by task.

**Goal:** `--emit typescript` generates the streams and uploads of a nested
interface.

**Spec:** [the design](2026-12-22-ts-nested-streams-design.md)

## Global Constraints

- RIDL-168 stays for an interface that the Rust emitter skips and for a package
  with no codec module. The positions of driftsys/ridl#943 stay refused.
- The code generated for an interface with no nested stream does not change.
- No story ids, plan names or idioms in source, docs or commit messages. In an
  ADR, dated text stays as it is and a change is a dated amendment.
- Commit trailer: `Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>`

## Review Focus

- The same stream member on two instances at once: each call carries the number
  of its own instance.
- An outer interface with no call of its own: its `bind` still asks for
  `StreamCaller`.
- A nested interface of another package: the stream entries and the element
  codecs come from the module of that package.
- A nested interface whose only member is a stream of bytes or text, with no
  payload type of its own.
- An inline service body that nests a streaming interface: still writes nothing
  for the member and draws no refusal.

### Task 1: Accept, test and document

**Files:**

- Modify: `crates/ridlc/src/design_lints/nested.rs`,
  `crates/ridlc/src/design_lints/mod.rs`, `crates/ridlc/src/lib.rs` (about
  1735), `crates/ridl-core/src/diag.rs` (RIDL-168)
- Test: `crates/ridl/tests/nested_refusal.rs`,
  `crates/ridl-backend-ts/tests/fixtures/codec-nested/`,
  `crates/ridl-backend-ts/tests/fixtures/codec-nested-foreign/`
- Docs: every place that `git grep -n -e 1552 -- ':!docs/archive'` finds

- [ ] **Step 1:** In `nested_refusal.rs`, change the `streamed` and
      `inline-and-declared` cases: each emit alone, both together, and the codec
      option exit 0 and write the files. Run
      `cargo test -p ridl-cli --test nested_refusal`. Expected: these cases fail
      with RIDL-168.
- [ ] **Step 2:** Remove `nested_stream_refusals`, its call and every helper
      that only it used. Expected: the tests pass.
- [ ] **Step 3:** Add to the nested interface of each of the two fixtures a
      stream query of a named element, a stream query of text, an upload of
      bytes and an upload of a named element with a reply. Keep the pinned
      instance numbers: add members only at the end of an interface.
- [ ] **Step 4:** In `nested_test.ts` and `foreign_test.ts`, start each member
      on two instances before either ends. Assert the interface number and the
      ordinal of each port call, that each instance receives its own elements,
      and that an upload reaches its own instance. Add a type-level check that
      `bind` of the outer class refuses a port without `StreamCaller`.
- [ ] **Step 5:** Mutate and see each fail by an assertion: `this.#iface` in the
      stream method replaced by the number of the first instance; the `streams`
      flag not folded from the nested views.
- [ ] **Step 6:** Correct the docs. Then run the gates:
      `cargo test -p ridlc -p ridl-backend-ts -p ridl-core -p xtask`,
      `cargo test -p ridl-cli --test nested_refusal`, `just cabin-ws-demo`,
      `just check`, `just link-check`, `just doc-path-check`,
      `just story-id-check`, `just book-check`, `just freeze-check`.
- [ ] **Step 7:** Commit
      `feat(ridlc): accept streams of a nested interface for the TypeScript output`

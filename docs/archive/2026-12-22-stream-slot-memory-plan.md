# Memory of the stream slots: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development to implement this plan task by task.

**Goal:** a server holds a stream buffer only while the stream runs.

**Spec:** [the design](2026-12-22-stream-slot-memory-design.md)

## Global Constraints

- Rust backend only. `ridl-rt` does not change.
- The generated code compiles at Rust 1.88 and stable, editions 2021 and 2024,
  with and without the standard library, free of clippy warnings.
- The behaviour of a stream does not change: `Busy`, the budget of 32, the order
  of polling, the settlement of claims and the drop of the source.
- An interface with no stream member and no upload generates the same code.
- No story ids, plan names or idioms in source, docs or commit messages. In an
  ADR, dated text stays as it is and a change is a dated amendment.
- Commit trailer: `Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>`

## Review Focus

- A member with a raised limit: idle, it adds nothing to the server object.
- A stream that ends, is forgotten by its caller, or is stopped by the drop of
  the server: its slot is freed and its source dropped once.
- A second stream on the same member after the first ended: it starts.
- A duplex call: both the slot and the slot of its reply are freed.
- A build with no standard library for thumbv7em: `::std::boxed::Box` resolves.

### Task 1: Box the slots

**Files:**

- Modify: `crates/ridl-backend-rust/src/face/serve.rs` (slot types,
  `drive_stream`, `drive_bytes`), `crates/ridl-backend-rust/src/face/upload.rs`
  and `crates/ridl-backend-rust/src/face/upload_query.rs` (slot types,
  constructors, drivers), `crates/ridl-backend-rust/src/face/dispatch.rs`
  (about 586)
- Test: `crates/ridl-backend-rust/tests/nested_streams.rs`, the generated files
  under `crates/ridl-backend-rust/tests/generated/`, the snapshots
- Docs: every record that states the inline buffer or its cost

- [ ] **Step 1:** Turn the ignored `server_object_sizes` into a test that runs:
      the idle server of `Widget` is at most 2,048 bytes, and each further
      instance (`Wall` with 16 against `Hall` with 33) adds at most 1,024 bytes.
      It still prints the sizes. Expected: it fails, with 48,912 bytes.
- [ ] **Step 2:** Each slot type becomes
      `::core::option::Option<::std::boxed::Box<Slot>>`, and each constructor
      `Some(::std::boxed::Box::new(Slot { .. }))`. A driver keeps its shape: a
      `take()` moves the box. The slot of a duplex call holds the slot of its
      reply in the same way.
- [ ] **Step 3:** Regenerate the checked-in generated files and the snapshots.
      Expected: the size test passes.
- [ ] **Step 4:** Remove the large stacks from the tests of `nested_streams.rs`:
      each runs on a default thread. If one still needs more, report the
      measured need instead of keeping the old value.
- [ ] **Step 5:** Mutate and see a test fail by an assertion: one slot form left
      inline (each of bytes, named element, upload).
- [ ] **Step 6:** Correct the docs: the memory bullet of
      `docs/design/interaction-face.md` with the new measured sizes, the nested
      members chapter, the allocator paragraph and single-file rule of
      `docs/book/generated-code.md`, a dated amendment to ADR-0038, and any
      other statement that a stream allocates nothing on the server. Find them
      with `git grep -n -i -e 1554 -e 'inline' -e 'allocat' -- docs crates`.
- [ ] **Step 7:** Run the gates:
      `cargo test -p ridl-backend-rust -p ridlc -p ridlc-gen-rust -p xtask`,
      `just demo`, `just compat-check`, `just freeze-check`, `just check`,
      `just link-check`, `just doc-path-check`, `just story-id-check`,
      `just book-check`.
- [ ] **Step 8:** Commit
      `perf(ridl-backend-rust): hold a stream buffer only while the stream runs`

# Streams and uploads of a nested interface (Rust) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** `ridl build --emit rust` generates stream members and uploads of a
nested interface, on the client side and the serve side.

**Architecture:** `ridl_rt::port::Borrowed` forwards `StreamCaller`, so a client
view of an instance can stream. On the serve side, the nested module's `Streams`
struct gets methods for its claim, drive and stop steps, and the outer face
holds one such `Streams` per instance. The refusal then remains for
`--emit typescript` only.

**Tech Stack:** Rust (`ridl-rt`, `ridl-backend-rust`, `ridlc`), `ridl-loopback`
for the round trips.

**Spec:** `docs/wip/2026-12-21-nested-streams-design.md`

## Global Constraints

- Rust only: `--emit typescript` keeps refusing a stream member or an upload of
  a nested interface with RIDL-168.
- The stream positions refused for every interface (driftsys/ridl#943) stay
  refused.
- `ridl-rt` stays edition 2021, at the `rust-version` in
  `crates/ridl-rt/Cargo.toml`, and builds with no standard library.
- An interface with no nested stream generates byte-identical code after Task 3,
  apart from Task 2's refactor of `Streams`.
- No story ids, plan names or idioms in source, docs or commit messages.
- Before each commit: `cargo fmt --all`,
  `cargo clippy -p <crate> --all-targets -- -D warnings`, the named tests, and
  `cargo test -p xtask` (it counts `.interfaces` reads per file). Use
  `CARGO_INCREMENTAL=0`. Never use `git stash`.
- Commit trailer: `Co-Authored-By: Claude Code <noreply@anthropic.com>`

## Review Focus

- A stream running on `slots[0]` while a caller starts the same member on
  `slots[1]`: both run; neither gets `Busy` (Task 3).
- A second call of the same member on the same instance: `Busy`, as for a face
  that is not nested (Task 3).
- The caller drops the stream of one instance: only that instance's source is
  dropped (Task 3).
- The outer `serve` future is dropped while two instances stream: both callers
  read `Transport::Interrupted` (Task 3).
- An outer interface with no call of its own whose nested interface has only a
  stream query: `serve` still registers and wakes (Task 3).

---

### Task 1: `StreamCaller` for `Borrowed`

**Files:**

- Modify: `crates/ridl-rt/src/port.rs` (next to `impl Caller for Borrowed`,
  about line 1735; template: the `&mut P` forwarding impl, about line 1456)
- Test: `crates/ridl-rt/tests/borrowed_port.rs`

**Interfaces:**

- Produces: `impl<P: StreamCaller> StreamCaller for Borrowed<'_, P>`

- [ ] **Step 1: Write the failing test**
      `a_borrowed_port_forwards_each_stream_operation`: with the file's
      recording double, call `pull`, `push`, `end` and `abort` through a
      `Borrowed`. Assert that the inner port recorded each with the same call
      id, `StreamNo` and bytes, and that each scripted result comes back
      unchanged, `ReadError::Short` from `pull` included.
- [ ] **Step 2:** `cargo test -p ridl-rt --test borrowed_port`. Expected: a
      compile error, `StreamCaller` is not implemented for `Borrowed`.
- [ ] **Step 3: Implement.** Each method takes `self.cell.borrow_mut()` for that
      one operation only. Forward every method of the trait, including any with
      a default body. State the new impl in the doc of `Borrowed`.
- [ ] **Step 4:** Run the test again, then `just wasm-check` and
      `just freeze-check`. Expected: pass.
- [ ] **Step 5: Commit**
      `feat(ridl-rt): forward stream calls through a borrowed port`

### Task 2: The steps of `Streams` as methods

A refactor: generated behaviour does not change.

**Files:**

- Modify: `crates/ridl-backend-rust/src/face/serve.rs`,
  `crates/ridl-backend-rust/src/face/dispatch.rs`
- Regenerate: `crates/ridl-backend-rust/tests/generated/stream_face.rs` and each
  other checked-in face with a stream
- Test: the existing `stream_face.rs`, `parameter_streams.rs`,
  `query_uploads.rs`, `raw_query_uploads.rs`

**Interfaces:**

- Produces, in the generated module of each interface with a stream member or an
  upload, as `pub(crate)` methods of `Streams<H, P>`, with the bounds `dispatch`
  and `Serve` carry today:
  - `fn new() -> Self`
  - `fn claim(&mut self, h: &mut H, p: &mut P, claim: &Claim, buf: &mut [u8]) -> Result<(), SettleError>`:
    the per-claim match, own-number check excluded
  - `fn drive(&mut self, h: &mut H, p: &mut P, cx: &mut Context<'_>, budget: &mut usize) -> bool`:
    forget checks and drivers of every slot; answers `again`
  - `fn take_started(&mut self) -> bool`
  - `fn stop(&mut self, h: &mut H)`: the body of today's `Drop for Serve`

- [ ] **Step 1:** Run `cargo test -p ridl-backend-rust` and record the result as
      the baseline.
- [ ] **Step 2: Move the code** so that `dispatch`, `Serve::poll` and
      `Drop for Serve` call these methods. Do not change the order of
      operations: slots are driven before claims are taken.
- [ ] **Step 3:** Regenerate the checked-in faces as
      `crates/ridl-backend-rust/tests/interaction_face_regeneration.rs`
      describes.
- [ ] **Step 4:** Run the baseline command. Expected: the same tests pass, and
      no file under `tests/` changed except those in `tests/generated/`.
- [ ] **Step 5: Commit**
      `refactor(ridl-backend-rust): make the serve steps of a stream methods of Streams`

### Task 3: Generate the nested streams

**Files:**

- Modify: `crates/ridl-backend-rust/src/face.rs` (`Nested`, `nested_members`,
  `client_bounds`, `nested_refusal`, module doc), `src/face/serve.rs`,
  `src/face/dispatch.rs`, `src/face/blocking.rs`, `src/lib.rs` (stale docs at
  about 234 and 485)
- Create: `crates/ridl-backend-rust/tests/fixtures/nested_streams.ridl`,
  `tests/generated/nested_streams.rs`, `tests/nested_streams.rs`
- Modify: `tests/interaction_face_regeneration.rs`, `tests/face_compile.rs`
  (about 2085), `crates/ridlc-gen-rust/tests/nested_stream.rs`

**Interfaces:**

- Consumes: Task 1's impl and Task 2's methods.
- Produces: a `stream: bool` on `Nested`, true when a target member has
  `streamed`.

The fixture:

```ridl
package nested.streams

type Level : integer [0..100]
struct Reading { level : Level }

interface Widget {
  query history(count: Level): <Reading> @[..1s]
  query raw(count: Level): <bytes> @[..1s]
  query log(count: Level): <string> @[..1s]
  command put(data: <bytes>) @[..1s]
  command setLevel(level: Level) @[..50ms]
}

interface Screen {
  slots : [Widget; 2]
  other : Widget
}
```

If the checker refuses a spelling, use the one in the fixture of
`tests/stream_face.rs` for the same form.

- [ ] **Step 1: Write the failing tests** in `tests/nested_streams.rs`, over
      `ridl-loopback`, with a provider whose instance `i` sends the values
      `i * 10 + k`:
  - `two_instances_stream_at_the_same_time`: `history(3)` on `slots(0)` and
    `slots(1)`, pulled in turn, gives `[0, 1, 2]` and `[10, 11, 12]`.
  - `a_stream_and_an_upload_run_on_two_instances`: `history` on `slots(0)` while
    `put` sends three chunks to `slots(1)`. Instance 1 receives exactly those
    bytes, and instance 0 receives none.
  - `each_stream_form_reaches_the_named_instance`: `history`, `raw` and `log` on
    `other`.
  - `a_second_stream_of_one_instance_is_busy`: a second `history` on `slots(0)`
    fails with `Busy`, and one on `slots(1)` succeeds.
  - `forgetting_one_stream_keeps_the_other`: dropping the stream of `slots(0)`
    drops that source only, and `slots(1)` runs to its end.
  - `dropping_serve_interrupts_every_instance`: both callers read
    `Transport::Interrupted`.
  - `a_nested_interface_of_another_package_streams`: a compile test, in the
    style of `face_compile.rs`, of an outer interface that nests a streaming
    interface of another package of the unit.
  - `serve_wakes_for_an_outer_interface_with_no_call_of_its_own`: `serve` is
    polled to `Pending` before the first call; the call wakes it.
- [ ] **Step 2:** Run the regeneration test. Expected: FAIL with the message of
      `nested_refusal` that names driftsys/ridl#1516.
- [ ] **Step 3: Remove the stream arm of `nested_refusal`.** Keep its check of
      the instance count.
- [ ] **Step 4: Client.** `client_bounds` adds `StreamCaller` when any nested
      member has `stream`.
- [ ] **Step 5: Serve.** An outer face cannot restate the payload bounds of a
      nested `Streams`, because the model does not give the payload types of an
      interface of another package. It reaches the struct through the
      crate-private trait `__RidlFace<E>` instead, whose implementation holds
      those bounds:
  - `__RidlFace<E>` of an interface with streams gets the generic associated
    type `Streams<H, P>`, with `H: Encoded<Encoding = E>` and the port bounds of
    `Serve`, and one routine for each of the five methods: `streams_new`,
    `streams_claim`, `streams_drive`, `streams_take_started` and `streams_stop`.
  - The struct `Streams` becomes `pub` in a `pub(crate)` module
    `__ridl_streams`, with `pub(super)` fields, because an associated type
    cannot name a crate-private type (E0446).
  - Where the text below names `<module>::Streams` or one of its methods for a
    nested interface, use this associated type and these routines.
  - `Streams` of the outer face gets one field per nested member with `stream`:
    `[<module>::Streams<H, P::<Assoc>>; N]` for the indexed form, and the struct
    itself for the named form. An outer face with only nested streams has a
    `Streams` too.
  - `new`, `drive`, `take_started` and `stop` of the outer `Streams` also run
    over these fields. The provider of an instance is `P::<method>(p, index)`.
  - `claim` and `dispatch` route a claim under an instance's number to that
    field's `claim`. An instance without a stream keeps `dispatch_claim`.
  - `serve` registers the ordinals of streamed members for each instance.
  - `serve`, `dispatch` and `blocking::serve` get the `StreamHandler` bound
    under the same condition.
- [ ] **Step 6:** Regenerate. Run `cargo test -p ridl-backend-rust`. Expected:
      pass, with `tests/generated/nested_face.rs` unchanged.
- [ ] **Step 7:** Turn the refusal tests in `face_compile.rs` and
      `ridlc-gen-rust/tests/nested_stream.rs` into tests that the member is
      generated and compiles. Run `cargo test -p ridlc-gen-rust`. Expected:
      pass.
- [ ] **Step 8: Commit**
      `feat(ridl-backend-rust): generate streams and uploads of nested interface members`

### Task 4: The refusal in `ridlc`, the corpus and the docs

**Files:**

- Modify: `crates/ridlc/src/design_lints/nested.rs` (`nested_stream_refusals`),
  `crates/ridlc/src/lib.rs` (about 1735), `crates/ridl-core/src/diag.rs`
  (RIDL-168, about 1005)
- Modify: `crates/ridl/tests/nested_refusal.rs` (about 234, 352, 1086, 1131,
  1185), `crates/ridlc/tests/corpus/nested-face/screen.ridl`
- Docs: `docs/book/nested-members.md`, `docs/book/cli-reference.md`,
  `docs/book/codegen-plugins.md`, `docs/design/interaction-face.md`,
  `docs/design/codegen-plugins.md`, `docs/design/ts-codec-table.md`,
  `docs/specification/ridl-language-reference.md`,
  `docs/specification/ridl-family-overview.md`, `docs/decisions/README.md`,
  `docs/ROADMAP.md`; dated amendments to ADR-0037 and ADR-0038

**Interfaces:**

- Produces:
  `nested_stream_refusals(packages: &[&v2::Package], sites: &SiteIndex) -> Vec<Diagnostic>`,
  called only when `Emit::TypeScript` is requested. The `inline_services`
  parameter goes, because TypeScript writes nothing for an inline service body.

- [ ] **Step 1: Change the tests first** in `nested_refusal.rs`, over the
      `streamed` fixture: `--emit rust` exits 0 and writes the crate;
      `--emit typescript` draws two RIDL-168, at `Widget.feed` and `Widget.put`;
      both emits together draw the same two and write nothing. An inline service
      that nests `Widget` builds for `--emit rust`.
- [ ] **Step 2:** `cargo test -p ridl-cli --test nested_refusal`. Expected: the
      `--emit rust` cases FAIL with RIDL-168.
- [ ] **Step 3: Implement** the new signature and call. The message says the
      TypeScript client of a nested interface carries no stream. It links the
      TypeScript follow-up issue, whose number the controller supplies with this
      task.
- [ ] **Step 4:** Add to the corpus `Widget` one stream query
      `history(at: Level): <Pair> @[..1s]` and one upload
      `put(data: <bytes>) @[..1s]`, each with a doc comment.
- [ ] **Step 5:** Run `cargo test -p ridlc`,
      `cargo test -p ridl-cli --test nested_refusal`, `just demo` and
      `just compat-check`. Expected: pass, with the generated corpus crate free
      of clippy warnings in each configuration.
- [ ] **Step 6: Docs.** Correct every place that says a nested interface has no
      stream in Rust. Find them with
      `git grep -n -e 1516 -e RIDL-168 -- docs crates AGENTS.md ':!docs/archive'`.
      In an ADR, add a dated amendment and leave dated text as it is. Then run
      `just check link-check doc-path-check story-id-check book-check`. Also
      state the memory cost in `docs/design/interaction-face.md`, and in one or
      two sentences in `docs/book/nested-members.md`: a server object holds one
      inline buffer for each byte stream or upload slot, sized by the member's
      limit (16,128 bytes by default), running or not, and each nested instance
      has its own slots. Give the measured sizes in the design note only
      (`Widget` 48,784 bytes, 3 instances 146,024, 16 instances 778,032) and
      link driftsys/ridl#1554.
- [ ] **Step 7: Commit**
      `feat(ridlc): accept streams of a nested interface for the Rust output`

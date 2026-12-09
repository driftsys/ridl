# The port owns the outcome of a sent call — implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** A generated call future resolves a sent call only to an outcome that
the port returned, so that an outcome the port delivers after the caller-side
bound is read and not lost (driftsys/ridl#1514).

**Architecture:** `Caller` gets one method with an empty default body,
`expire_at`. The generated futures call it after the send and stop producing the
expired outcome by themselves. `ridl-loopback` stores the deadline and answers
the expired outcome from its read methods, so a caller over the loopback
observes what it observes today.

**Tech Stack:** Rust (the pin in `rust-toolchain.toml`), `quote` token emitters
in `ridl-backend-rust`, `insta` snapshots in `ridlc`, `just` recipes.

**Spec:**
[`2026-12-09-port-owns-sent-call-outcome-design.md`](2026-12-09-port-owns-sent-call-outcome-design.md).
Read it before any task. Its sections "Edge cases, settled" and "Regression
checks" bind every task.

## Global constraints

- The method is
  `fn expire_at(&mut self, c: Correlation, deadline: Timestamp) {}` on
  `ridl_rt::port::Caller`, with a default body that does nothing.
- The comparison is `now > deadline`. A call at exactly its deadline is not
  expired.
- The expired outcome is `Transport::Undelivered` for a command and
  `Transport::Timeout` for a query, streamed or not.
- The unsent phase keeps its deadline and `ClientError::Send(SendError::Busy)`.
  `expired()` on the futures stays.
- The blocking client's code does not change. Only its rustdoc and comments may.
- No timer, no thread and no wake on `Loopback::advance`.
- The six tests and the two "settled outcome wins" tests that the spec lists
  under "The sweep of 2026-12-09" pass with their assertions unedited. A comment
  in them may change.
- No private or consumer project is named in any file, commit message or pull
  request text.
- No story id in `crates/`, `docs/design/`, `docs/book/`
  (`just
  story-id-check`). An issue reference `driftsys/ridl#1514` is allowed.
- Prose is plain and literal English. Markdown is formatted with `prim fmt`.
- An implementer runs the focused tests of the crate it touched, with
  `--locked`. CI runs the full gate.
- Commits follow Conventional Commits with a scope from `.git-std.toml`, and end
  with `Co-Authored-By: Claude <noreply@anthropic.com>`.
- Each task is reviewed before the next one starts. The reviewer gets the task's
  diff as a file, computed from the commit recorded before the task started, and
  returns two verdicts: the task meets its brief, and the code is sound. The
  reviewer runs the mutation named in the task.

## Review focus

1. **A wrapper that does not forward `expire_at`.** The deadline is dropped with
   no error. Expected: every forwarding type in this workspace forwards it, and
   a test fails when the forward is removed. Tasks 1, 2 and 4.
2. **`expire_at` for a correlation that is unknown, forgotten or already
   settled.** Expected: nothing happens, no panic, and a recorded outcome is not
   replaced. Task 2.
3. **The boundary instant and a saturated deadline.** Expected: at
   `now == deadline` the call is not expired; at `deadline + 1` it is; a
   deadline of `Timestamp(i64::MAX)` never expires and does not overflow.
   Task 2.
4. **An outcome and a passed deadline together.** Expected: the recorded outcome
   wins, on every read method. Task 2, and the two existing face tests.
5. **Slots after an expiry.** Expected: an expired call keeps its slot until the
   caller forgets it, and the slot is free after the forget, so sixteen expired
   and forgotten calls leave sixteen free slots. Task 2.

---

### Task 1: `Caller::expire_at` in `ridl-rt`

**Files:**

- Modify: `crates/ridl-rt/src/port.rs` (the `Caller` trait near line 330, the
  `impl Caller for &mut P` near line 1322, the rustdoc of `Caller::ack`,
  `Caller::reply`, `Handler` and `StreamCaller::pull`)
- Test: `crates/ridl-rt/tests/port_forwarding.rs`

**Interfaces:**

- Produces: `Caller::expire_at(&mut self, c: Correlation, deadline: Timestamp)`
  with an empty default body. `Timestamp` is `ridl_rt::sample::Timestamp`.

- [ ] **Step 1: Write the failing test.** In `port_forwarding.rs`, give `Stub` a
      field that records `(Correlation, Timestamp)` and an `expire_at` override
      that pushes to it. In `caller_is_reached_through_a_borrow`, call
      `expire_at(Correlation(7), Timestamp(1_234))` through `&mut P` and assert
      that the record equals `[(Correlation(7), Timestamp(1_234))]`.
- [ ] **Step 2: Run it.**
      `cargo test --locked -p ridl-rt --test port_forwarding`. Expected: a
      compile error, `expire_at` is not a member of `Caller`.
- [ ] **Step 3: Add the method and the forward.** The default body is empty.
      `impl Caller for &mut P` calls `(**self).expire_at(c, deadline)`.
- [ ] **Step 4: Run it.** Expected: PASS. Then remove the forward by hand, run
      again, confirm the test fails on the assertion, and restore it.
- [ ] **Step 5: Rewrite the contract rustdoc.** State the rule of the spec's
      section "The rule": the port reports the expired outcome when the port
      decides that the call is lost, never before the deadline given through
      `expire_at`, and possibly later. The rustdoc of `expire_at` says: the
      deadline is on this port's clock; a second call replaces the first; a call
      for an unknown, forgotten or settled correlation does nothing; a port that
      measures its own bound may ignore the method; a type that forwards
      `Caller` must forward this method. The rustdoc of `StreamCaller::pull`
      gains: before the first chunk of the reply stream, an expired call answers
      `Pull::Failed(CallError::Transport(Transport::Timeout))`.
- [ ] **Step 6: Verify.** `cargo test --locked -p ridl-rt` and
      `cargo doc --locked -p ridl-rt --no-deps`. Expected: both pass with no
      warning.
- [ ] **Step 7: Commit.**
      `feat(ridl-rt): add Caller::expire_at, the deadline of a sent call`, with
      `Refs #1514`.

**Mutation for the reviewer:** delete the forward in `impl Caller for &mut P`;
the test of step 1 must fail.

---

### Task 2: the loopback expires a sent call

**Files:**

- Modify: `crates/ridl-loopback/src/store.rs` (`Store::ack` near line 977,
  `Store::reply` near 992, `Store::pull` near 1724, the comment near 1262, the
  call table `Calls`)
- Modify: `crates/ridl-loopback/src/handle.rs` (`impl Caller for CallerHandle`
  near line 635), `crates/ridl-loopback/src/lib.rs` (`impl Caller for Loopback`
  near 654), `crates/ridl-loopback/src/node/attachment.rs`
  (`impl Caller for Attachment` near 168)
- Test: `crates/ridl-loopback/tests/ports.rs`, and `tests/node.rs` for the
  `Attachment` test

**Interfaces:**

- Consumes: `Caller::expire_at` from Task 1.
- Produces: `Loopback`, `CallerHandle` and `node::Attachment` implement
  `expire_at`. After `expire_at(c, d)`, a read with no recorded outcome at
  `now > d` records and returns the expired outcome for the call's kind.

The store keeps one `Option<Timestamp>` per call. The three read paths share one
private helper that, for a call with no recorded outcome whose deadline has
passed, withdraws the claim as `Store::withdraw` does but without the caller's
forget, and records the expired outcome through the same table path as a
provider's settlement. `Store::ack` and `Store::reply` take `&self` today;
change the receiver if the helper needs it.

- [ ] **Step 1: Write the failing tests** in `tests/ports.rs`. Follow the setup
      of the neighbouring call tests there. Each test sends through
      `CallerHandle` unless it says otherwise. `D` is a deadline of
      `Timestamp(now + 100)`.

  | Test                                                              | Assertions                                                                                                                                                    |
  | ----------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------- |
  | `an_unserved_command_is_not_expired_at_its_deadline`              | after `expire_at(c, D)` and `advance(100)`: `ack(c) == None`                                                                                                  |
  | `an_unserved_command_expires_after_its_deadline`                  | after `advance(101)`: `ack(c) == Some(Err(CallError::Transport(Transport::Undelivered)))`, and a second `ack(c)` returns the same                             |
  | `an_unserved_query_expires_after_its_deadline`                    | `reply(c, buf) == Ok(Some(Err(CallError::Transport(Transport::Timeout))))`                                                                                    |
  | `a_streamed_query_expires_before_its_first_chunk`                 | `pull(c, REPLY_STREAM, buf) == Ok(Pull::Failed(CallError::Transport(Transport::Timeout)))`                                                                    |
  | `a_streamed_query_does_not_expire_after_its_first_chunk`          | the handler pushes one chunk, the caller pulls it, `advance(101)`: the next `pull` is `Ok(Pull::Pending)`                                                     |
  | `a_settled_outcome_wins_over_a_passed_deadline`                   | the handler settles `Ok`, `advance(101)`: `ack(c) == Some(Ok(()))`                                                                                            |
  | `a_call_with_no_deadline_never_expires`                           | no `expire_at`, `advance(1_000_000)`: `ack(c) == None`                                                                                                        |
  | `a_saturated_deadline_never_expires`                              | `expire_at(c, Timestamp(i64::MAX))`, `advance` by a large value: `ack(c) == None`                                                                             |
  | `a_second_expire_at_replaces_the_first`                           | `expire_at(c, D)`, then `expire_at(c, D + 100)`, `advance(101)`: `ack(c) == None`; `advance(100)` more: expired                                               |
  | `expire_at_for_an_unknown_forgotten_or_settled_call_does_nothing` | three calls: an unknown correlation, a forgotten one, and one settled `Ok` then given a past deadline. No panic; the settled one still reads `Some(Ok(()))`   |
  | `a_handler_that_held_an_expired_call_cannot_settle_it`            | the handler takes the claim, the call expires on a read, `settle(claim, Ok(&[]))` is `Err(SettleError::UnknownClaim)`, and `ack(c)` still reads `Undelivered` |
  | `an_expired_waiting_call_is_not_presented`                        | no handler took the claim, the call expires on a read, then `next_claim` is `Ok(None)`                                                                        |
  | `an_expired_call_keeps_its_slot_until_it_is_forgotten`            | fill the sixteen slots, expire all by reads: the next send is `Err(SendError::Busy)`; forget all: sixteen sends succeed                                       |
  | `expire_at_reaches_the_store_through_loopback`                    | the same as the second test, through a `Loopback` value                                                                                                       |

  In `tests/node.rs`: `expire_at_reaches_the_store_through_an_attachment`, the
  same as the second test through a `node::Attachment`.

- [ ] **Step 2: Run them.**
      `cargo test --locked -p ridl-loopback --test ports --test node`. Expected:
      the expiry tests fail on their assertion (`None` where an outcome is
      expected); the "never expires" tests pass already.
- [ ] **Step 3: Implement** the stored deadline, the helper and the three
      `expire_at` impls.
- [ ] **Step 4: Rewrite the comment** near `store.rs:1262` that names the
      generated client's deadline as the bound of the caller's wait. State that
      the loopback expires a call whose deadline it was given, when a read finds
      no outcome.
- [ ] **Step 5: Run.** `cargo test --locked -p ridl-loopback` and
      `cargo test --locked -p ridl-loopback --features node` and
      `--features debug`. Expected: PASS.
- [ ] **Step 6: Run the face tests,** which must still pass because the face
      does not call `expire_at` yet:
      `cargo test --locked -p ridl-backend-rust --test interaction_face`.
- [ ] **Step 7: Commit.**
      `feat(ridl-loopback): expire a sent call at the deadline it was given`,
      with `Refs #1514`.

**Mutation for the reviewer:** change `now > deadline` to `now >= deadline` (the
first test must fail); remove the forward in `Loopback::expire_at` and in
`Attachment::expire_at` (the two forwarding tests must fail).

---

### Task 3: conformance tests

**Files:**

- Modify: `crates/ridl-rt-conformance/src/lib.rs` (the `Factory` trait near line
  156, the `suite!` list near line 304),
  `crates/ridl-rt-conformance/src/calls.rs`,
  `crates/ridl-rt-conformance/src/streams.rs`,
  `crates/ridl-rt-conformance/README.md` if it lists the tests
- Modify: `crates/ridl-loopback/tests/conformance.rs` (`LoopbackFactory`)

**Interfaces:**

- Consumes: `Caller::expire_at` (Task 1), the loopback's expiry (Task 2).
- Produces: `fn expiry_allowance() -> Option<Duration> { None }` on `Factory`.
  `None` skips the "settled after the deadline" tests. `Some(d)` runs them at
  `deadline + d + 1`.

- [ ] **Step 1: Write the tests** as `pub fn name<F: Factory>()`, in the style
      of `calls::forget_releases_a_settled_correlation`, and add each to
      `suite!`.

  | Test                                                                    | File         | Assertions                                                                                                                                                     |
  | ----------------------------------------------------------------------- | ------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------- |
  | `a_sent_command_is_not_expired_at_its_deadline`                         | `calls.rs`   | no handler serves; `expire_at(c, now + 100)`; `F::advance(100)`; `ack(c) == None`                                                                              |
  | `a_sent_query_is_not_expired_at_its_deadline`                           | `calls.rs`   | the same with `reply`, `Ok(None)`                                                                                                                              |
  | `a_sent_command_is_settled_after_its_deadline`                          | `calls.rs`   | returns at once when `F::expiry_allowance()` is `None`; else `F::advance(100 + d + 1)` and `ack(c) == Some(Err(CallError::Transport(Transport::Undelivered)))` |
  | `a_sent_query_is_settled_after_its_deadline`                            | `calls.rs`   | the same with `Transport::Timeout`                                                                                                                             |
  | `a_streamed_query_is_settled_before_its_first_chunk_after_its_deadline` | `streams.rs` | the same with `pull` and `Pull::Failed(CallError::Transport(Transport::Timeout))`                                                                              |

- [ ] **Step 2: Set the loopback's allowance.** `LoopbackFactory` returns
      `Some(Duration(0))`.
- [ ] **Step 3: Run.** `cargo test --locked -p ridl-loopback --test conformance`
      and `cargo test --locked -p ridl-rt-conformance --features debug`.
      Expected: PASS, with the five new tests in the list.
- [ ] **Step 4: Check that the tests bite.** Temporarily make
      `LoopbackFactory::expiry_allowance` return `Some(Duration(0))` over a
      loopback whose `expire_at` is commented out; the three "settled" tests
      must fail. Restore.
- [ ] **Step 5: Commit.**
      `feat(ridl-rt-conformance): test the expiry of a sent call`, with
      `Refs #1514`.

**Mutation for the reviewer:** make a "settled" test advance by `100 + d`
instead of `100 + d + 1`; it must fail over the loopback.

---

### Task 4: the plain and the streamed call futures

**Files:**

- Modify: `crates/ridl-backend-rust/src/face/futures.rs` (`call_future`,
  `stream_call_future`), `crates/ridl-backend-rust/src/face.rs` (the client
  method near line 1186, the module documentation),
  `crates/ridl-backend-rust/src/face/blocking.rs` (comments and emitted rustdoc
  only)
- Modify: `crates/ridl-backend-rust/tests/support/doubles.rs`
  (`RecordingPorts`), `crates/ridl-backend-rust/tests/stream_face.rs`
  (`PlainPorts`)
- Test: `crates/ridl-backend-rust/tests/interaction_face.rs`,
  `tests/stream_face.rs`, `tests/face_generation.rs`
- Regenerate: `crates/ridl-backend-rust/tests/generated/`, the snapshots under
  `crates/ridlc/tests/snapshots/`, the dump under `freeze/`

**Interfaces:**

- Consumes: `Caller::expire_at` (Task 1), the loopback's expiry (Task 2).
- Produces: `RecordingPorts` records every `expire_at` in a public field
  `expirations: Vec<(Correlation, Timestamp)>` and forwards it to its
  `CallerHandle`, unless its public field `hold_expiry: bool` is `true`, in
  which case it records and does not forward. Task 5 uses both fields.

The emitted code calls `expire_at(correlation, deadline)` at the two places a
send succeeds: in the client method, in the `Ok(correlation)` arm, and in the
poll's `Unsent` arm after a `Busy` retry succeeds. It calls it only when
`deadline` is `Some`. In the `Waiting` phase, a read with no outcome restores
the phase and returns `Poll::Pending`.

- [ ] **Step 1: Extend the doubles.** `RecordingPorts` as stated under
      Interfaces. `PlainPorts` forwards `expire_at` to `self.0`.
- [ ] **Step 2: Write the failing tests.**

  | Test                                                                  | File                  | Assertions                                                                                                                                                             |
  | --------------------------------------------------------------------- | --------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
  | `a_sent_command_polled_after_its_bound_waits_for_the_ports_outcome`   | `interaction_face.rs` | `hold_expiry = true`; send `set_level`; `advance(SET_LEVEL_MAX + 1)`; poll is `Pending` and the forget log is empty; the handler settles `Ok`; poll is `Ready(Ok(()))` |
  | `a_sent_query_polled_after_its_bound_waits_for_the_ports_outcome`     | `interaction_face.rs` | the same with the query and its decoded reply                                                                                                                          |
  | `a_sent_call_hands_its_deadline_to_the_port`                          | `interaction_face.rs` | `expirations == [(c, Timestamp(start + SET_LEVEL_MAX))]`, once                                                                                                         |
  | `a_call_sent_after_busy_hands_over_the_deadline_of_the_method_call`   | `interaction_face.rs` | fill the slots, call the method at `t0`, `advance(10)`, free a slot, poll: `expirations` holds `Timestamp(t0 + SET_LEVEL_MAX)`                                         |
  | `a_call_of_a_member_with_no_max_hands_over_no_deadline`               | `interaction_face.rs` | `expirations` is empty                                                                                                                                                 |
  | `a_streamed_query_polled_after_its_bound_waits_for_the_first_element` | `stream_face.rs`      | `hold_expiry = true`; `advance(HISTORY_MAX + 1)`; poll is `Pending`, no forget; the handler pushes one element; poll is `Ready(Ok(stream))` and the stream yields it   |

- [ ] **Step 3: Run them.**
      `cargo test --locked -p ridl-backend-rust --test interaction_face --test stream_face`.
      Expected: the three "waits" tests fail with the expired outcome; the three
      "hands over" tests fail on an empty or wrong `expirations`.
- [ ] **Step 4: Change the two emitters** and the client method.
- [ ] **Step 5: Regenerate the fixtures.**
      `RIDL_UPDATE_GENERATED=1 cargo test --locked -p ridl-backend-rust`.
- [ ] **Step 6: Edit `face_generation.rs`.** The assertions near lines 594 to
      628 that the emitted source of a call future contains
      `Transport::Undelivered` or `Transport::Timeout` change to: the source of
      the call future contains `expire_at` and does not contain either variant;
      the source of the blocking method still contains its variant.
- [ ] **Step 7: Run the crate's tests.**
      `cargo test --locked -p ridl-backend-rust`. Expected: PASS. Confirm with
      `git diff` that tests 1 to 4 of the spec's list and the two "settled
      outcome wins" tests have no changed assertion.
- [ ] **Step 8: Update the snapshots and the frozen dump.**
      `INSTA_UPDATE=always cargo test --locked -p ridlc`, then
      `cargo xtask freeze update`, then `just freeze-check`. Expected: PASS. If
      `freeze-check` reports a baseline line as missing, stop and report it; do
      not move a baseline.
- [ ] **Step 9: Rewrite the comments and the emitted rustdoc** of the two
      futures, of `face.rs` and of `blocking.rs`, to state the rule. Run
      `just story-id-check`.
- [ ] **Step 10: Commit.**

  ```text
  fix(ridl-backend-rust)!: a sent call resolves only to the port's outcome

  <body>

  BREAKING CHANGE: a generated call future no longer ends a sent call when
  the call's bound passes. It hands the deadline to the port through
  Caller::expire_at and resolves only to the outcome the port returns. A
  port that does not settle an expired call must implement expire_at, and a
  type that forwards Caller must forward it. Over ridl-loopback nothing
  changes.

  Refs #1514
  ```

**Mutation for the reviewer:** restore the expired branch in the `Waiting` phase
of `call_future` (the first two tests of step 2 must fail); delete the
`expire_at` call in the `Unsent` arm (the fourth must fail).

---

### Task 5: the upload futures

**Files:**

- Modify: `crates/ridl-backend-rust/src/face/upload.rs` (the upload command
  future near line 157, `poll_end` near line 232),
  `crates/ridl-backend-rust/src/face/upload_query.rs` (near line 114)
- Test: `crates/ridl-backend-rust/tests/parameter_streams.rs`,
  `tests/query_uploads.rs`
- Regenerate: as in Task 4

**Interfaces:**

- Consumes: `RecordingPorts::expirations` and `hold_expiry` (Task 4).

The upload command calls `expire_at` where its send succeeds, with its
`deadline`. The upload query calls it in `poll_end`, after `end` succeeds, with
the value it stores in `reply_deadline` today. Neither future produces
`Undelivered` or `Timeout` by itself after the send. `reply_deadline` is removed
if nothing reads it any more.

- [ ] **Step 1: Write the failing tests.**

  | Test                                                                       | File                   | Assertions                                                                                                                   |
  | -------------------------------------------------------------------------- | ---------------------- | ---------------------------------------------------------------------------------------------------------------------------- |
  | `a_sent_upload_command_polled_after_its_bound_waits_for_the_ports_outcome` | `parameter_streams.rs` | `hold_expiry = true`; `advance(max + 1)`; poll is `Pending`, no forget; the handler acknowledges; poll is `Ready(Ok(()))`    |
  | `an_upload_query_polled_after_its_reply_bound_waits_for_the_ports_reply`   | `query_uploads.rs`     | `hold_expiry = true`; end the upload; `advance(100_001)`; poll is `Pending`; the handler replies; poll is `Ready(Ok(reply))` |
  | `an_upload_query_hands_its_deadline_over_when_the_upload_ends`             | `query_uploads.rs`     | `expirations` is empty before `end`; after `end` at `t1` it is `[(c, Timestamp(t1 + 100_000))]`                              |

  If `query_uploads.rs` builds its port from a bare `CallerHandle`, the new
  tests use `RecordingPorts`; the two existing tests keep their port.

- [ ] **Step 2: Run them.** Expected: the two "waits" tests fail with the
      expired outcome; the third fails on `expirations`.
- [ ] **Step 3: Change the two emitters.**
- [ ] **Step 4: Regenerate, run, update the snapshots and the dump,** as steps
      5, 7 and 8 of Task 4. Confirm with `git diff` that tests 5 and 6 of the
      spec's list have no changed assertion.
- [ ] **Step 5: Rewrite the emitted rustdoc** of the sink ("starts the reply
      deadline after a successful end") to name the port as the owner.
- [ ] **Step 6: Commit.**
      `fix(ridl-backend-rust)!: an upload call resolves only to the port's outcome`,
      with the same `BREAKING CHANGE:` footer as Task 4 and `Refs #1514`.

**Mutation for the reviewer:** move the `expire_at` call of the upload query
from `poll_end` to the send; the third test must fail.

---

### Task 6: the records

**Files:**

- Modify: `docs/decisions/ADR-0023-interaction-face-generation.md` (decision 6,
  a dated amendment, and `## Status`),
  `docs/decisions/ADR-0021-ridl-rt-0.1-api-and-release.md` (the decision that
  lists `Caller`, and `## Status`), `docs/decisions/README.md` if its summary of
  either changes
- Modify: `docs/design/interaction-face.md` (the paragraph of "The consumer
  face" that states F-2 and F-3, "A limit, stated", "Stream forms", "The
  blocking module"), `docs/design/ridl-rt.md`
- Modify: every file under `docs/book/` and `docs/specification/` that says
  where a call's bound is applied. Find them with
  `grep -rn "call_deadline\|Undelivered\|Timeout" docs/book docs/specification docs/design`.

- [ ] **Step 1: Amend the two ADRs.** ADR-0023 decision 6: the face keeps the
      deadline of the unsent phase; the deadline of a sent call is handed to the
      port through `Caller::expire_at`; the port owns the expired outcome.
      ADR-0021: `Caller` gains `expire_at`, an addition with a default body.
- [ ] **Step 2: Rewrite the design and book text** so that each statement
      matches the code after Tasks 1 to 5. State a fact once and link to it.
- [ ] **Step 3: Verify.** `just check`, `just link-check`,
      `just doc-path-check`, `just story-id-check`, `just book-check`. Expected:
      each passes.
- [ ] **Step 4: Commit.**
      `docs: record that the port owns the outcome of a sent call`, with
      `Closes #1514`.

The reviewer of this task checks every changed, added or now-false sentence
against the code, including sentences that the diff did not touch.

---

## After the last task

1. One review of the whole branch.
2. Garden the working memory: this plan and its spec move to `docs/archive/`,
   and no source comment may cite a `docs/wip/` path.
3. Open the pull request. Its description names the breaking change and the
   edited assertions of `face_generation.rs`. CI runs the full gate, including
   `just demo`, `just compat-check` and `just freeze-check`.
4. Before the release that carries the change, one known consumer builds against
   the branch, regenerates its faces and runs its suite, as the spec's
   "Regression checks" states. The release notes carry the `BREAKING CHANGE:`
   text.

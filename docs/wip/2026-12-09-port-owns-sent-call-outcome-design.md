# The port owns the outcome of a sent call

Status: approved by the owner on 2026-12-09. Tracks driftsys/ridl#1514.

Amends, when implemented:
[ADR-0023](../decisions/ADR-0023-interaction-face-generation.md) decision 6,
[ADR-0021](../decisions/ADR-0021-ridl-rt-0.1-api-and-release.md) (the `Caller`
trait), and notes F-2, F-3 and F-11 of
[`../design/interaction-face.md`](../design/interaction-face.md).

## Intent

A generated call future decides by itself that a sent call has expired. A poll
in the waiting phase reads the port once. When the port has no outcome and the
port's clock is past `send time + Member::call_deadline()`, the future calls
`Caller::forget` and resolves to `Transport::Undelivered` (command) or
`Transport::Timeout` (query).

A port over a real transport settles a lost call later than the caller-side
bound, because an outcome that the provider produced inside the bound still
needs transport time to reach the caller. A poll between the bound and the
arrival of that outcome ends the call with the expired outcome, and the real
outcome is never read. An async task that waits on two calls (`join!`,
`select!`) makes such a poll, and so does any unrelated unpark under `block_on`.

The fix gives the expired outcome of a sent call to one owner: the port.

## Goals

- A sent call resolves only to an outcome that the port returned.
- The timeout path over `ridl-loopback` keeps its behaviour, with no table of
  members in the loopback.
- An existing `impl Caller` outside this repository still compiles.
- The rule is stated once in the `Caller` contract, and a conformance test
  checks the part of it that every port can satisfy.

## Non-goals

- The blocking client's own timeout (`with_timeout`, `set_timeout`). It still
  ends a sent call when it passes and reports the expired variant, because the
  caller chose that limit. Note F-11 keeps its rule.
- A wake at the deadline. `Loopback::advance` wakes nobody today, and it wakes
  nobody after this change. Over the loopback, an unserved call still needs a
  poll after the bound to resolve (note F-3, "A limit, stated").
- A table of members in the loopback, or a bound on `Claim::remaining` for a
  loopback claim.
- The TypeScript packages and the Kotlin plugin. Neither is checked here. If one
  has the same fault, it gets its own issue.
- Events and signals. `NextEvent` has no deadline.

## Anti-goals

- Two modes in the face. A future that sometimes applies its own deadline to a
  sent call and sometimes trusts the port keeps the fault for every port that
  does not opt in.
- A change in what a caller over the loopback observes, other than which
  component produced the expired outcome.

## What exists today

Four futures in `crates/ridl-backend-rust/src/face/` apply a deadline to a sent
call:

| Future                     | File                                | Deadline starts                                                   | Expired outcome          | Port method read                                    |
| -------------------------- | ----------------------------------- | ----------------------------------------------------------------- | ------------------------ | --------------------------------------------------- |
| plain command, plain query | `futures.rs` (`call_future`)        | when the client method runs                                       | `Undelivered`, `Timeout` | `Caller::ack`, `Caller::reply`                      |
| streamed query             | `futures.rs` (`stream_call_future`) | when the client method runs                                       | `Timeout`                | `StreamCaller::pull` on `REPLY_STREAM`, first chunk |
| upload command             | `upload.rs`                         | when the client method runs                                       | `Undelivered`            | `Caller::ack`                                       |
| upload query               | `upload_query.rs`                   | when the parameter stream ends (`poll_end` sets `reply_deadline`) | `Timeout`                | `Caller::reply` or `StreamCaller::pull`             |

Each of the four also applies the deadline that starts when the client method
runs to the unsent phase: a call that still has no slot when it passes resolves
to `ClientError::Send(SendError::Busy)`. That rule does not change.

The `Caller` trait (`crates/ridl-rt/src/port.rs`) has `command`, `query`, `ack`,
`reply` and `forget`. Neither send method carries the bound. The rustdoc of
`ack` already says that the port answers `Undelivered` "when no acknowledgment
came within the bound", and the rustdoc of `Handler` says the same for `Timeout`
from `reply`. No `Caller` in this repository does that:

- `ridl-loopback` has three: `Loopback`, `CallerHandle` and `node::Attachment`.
  The first and the third forward to the store that `CallerHandle` reads.
  `store.rs` records that the loopback enforces no deadline and relies on the
  generated client's deadline.
- `ridl-rt` has the forwarding impl
  `impl<P: Caller + ?Sized> Caller for &mut P`.
- The rest are test doubles, and `WsClient` in
  `crates/ridl-transport-ws/tests/support/client.rs`, a client of the WebSocket
  binding that only the tests of that crate use. Its module documentation says
  that it detects no `Undelivered` and no `Timeout`. `ridl-transport-ws` ships
  no `Caller` in its library.

## Approaches

Three were considered. The owner chose the first on 2026-12-09.

1. **The port owns the outcome; the face hands the deadline to the port.**
   Chosen. `Caller` gets a method with a default body that does nothing. The
   face calls it with the deadline of the call. The loopback stores the deadline
   and answers the expired outcome from its read methods. A port that measures
   its own bound ignores the method. The face has one rule. Cost: a port outside
   this repository that neither settles an expired call nor implements the
   method stops timing out, and so does a wrapper type that forwards `Caller`
   and does not forward the new method.
2. **The port owns the outcome; the loopback reads the bound from a table of
   members.** Rejected. No trait change, but every loopback test of the timeout
   path has to register its members first, and `Loopback` gets a second source
   of timing beside the descriptor of a `Node`.
3. **The port declares whether it settles expired calls.** Rejected. A `Caller`
   method that returns `false` by default; the face keeps its deadline unless
   the port returns `true`. No port changes behaviour, but the face keeps two
   modes and the fault stays for every port that does not opt in.

A required method (no default body) was also considered for approach 1. It would
make a forwarding wrapper that forgets the method a compile error. It is
rejected because `Caller` is in the frozen `runtime-crates` surface (ADR-0029)
and a required method breaks every implementer.

## Design

### The rule

Once a call is sent, its future resolves only to what the port returns. The port
reports the expired outcome when the port decides that the call is lost, and
never before the deadline that the face handed over.

A port may report the expired outcome later than the deadline. A port over a
real transport does, by the time that an outcome needs to reach the caller.

### `ridl-rt`: one new `Caller` method

A method with a default body that does nothing, working name `expire_at`:

```rust,ignore
/// Tells the port the instant, on the port's clock, after which the call's
/// outcome is the expired one if no outcome is known.
fn expire_at(&mut self, c: Correlation, deadline: Timestamp) {}
```

- `deadline` is an instant on the clock of the same port (`Clock::now`), the
  value that the face computes today.
- The comparison stays `now > deadline`: a call at exactly `max` is inside its
  bound (note F-3).
- A second call for the same correlation replaces the deadline. The upload query
  needs this only if a builder chooses to hand over two deadlines; one call per
  correlation is enough for the four futures as designed below.
- A call for a correlation that is forgotten, unknown or already settled does
  nothing.
- A member with no `max` has no deadline, and the face does not call the method
  for it.
- `impl Caller for &mut P` forwards the method.

The contract text changes in three places, so that it states the rule above and
no longer says "within the bound" as if the bound were the instant of the
report: the rustdoc of `Caller::ack`, of `Caller::reply`, and of `Handler`. The
rustdoc of `StreamCaller::pull` gains the streamed case: before the first chunk
of the reply stream, an expired call answers
`Pull::Failed(CallError::Transport(Transport::Timeout))`.

The method is on `Caller` and not on `StreamCaller`, because every one of the
four futures holds a `Caller` and the deadline belongs to the call, not to one
of its streams.

### The face: `ridl-backend-rust`

For all four futures:

- The future calls `expire_at(correlation, deadline)` once, at the point in the
  table below, when the member has a `max`.
- In the waiting phase, a read with no outcome returns `Poll::Pending`. The
  future does not read the clock there and does not produce `Undelivered` or
  `Timeout` by itself.
- The unsent phase keeps its deadline and its `SendError::Busy`.
- `Drop` and the `forget` after a taken outcome do not change.

| Future                     | Where `expire_at` is called                                                                | Deadline handed over                                               |
| -------------------------- | ------------------------------------------------------------------------------------------ | ------------------------------------------------------------------ |
| plain command, plain query | right after the send succeeds, in the client method or in the poll that sends after `Busy` | the future's `deadline` field, computed when the client method ran |
| streamed query             | the same                                                                                   | the same                                                           |
| upload command             | the same                                                                                   | the same                                                           |
| upload query               | in `poll_end`, right after `end` succeeds                                                  | `now + reply_bound`, the value `reply_deadline` holds today        |

The deadline of a call that waited for a slot is still measured from the instant
the client method ran, not from the send. That is today's rule (F-2).

The upload query has no deadline at the port before its parameter stream ends.
That is today's behaviour: `reply_deadline` is `None` until `poll_end`.

The `Clock` bound stays on every future: the unsent phase and the computation of
the deadline need it.

The blocking client is not edited, apart from rustdoc that names the owner of
the expired outcome. `sent()` stays.

The emitted rustdoc of each call future, and the comments in `futures.rs`,
`upload.rs`, `upload_query.rs`, `blocking.rs` and `face.rs`, state the new rule.

### The loopback

- The store keeps one optional deadline per call, set by `expire_at`.
- `ack`, `reply`, and `pull` on `REPLY_STREAM` before the first chunk, check the
  deadline when they find no outcome. When the loopback's clock is past it, they
  settle the call with the expired outcome for its kind and return that outcome.
  The settlement goes through the same table path as a provider's settlement, so
  a later read returns the same outcome.
- No timer, no thread, and no wake on `advance`.
- `Loopback`, `CallerHandle` and `node::Attachment` all take the method; the
  first and the third forward it.
- A handler that holds or later takes the claim of a call that the loopback
  expired sees what a handler sees today for a call whose caller forgot it. The
  generated future forgets the call in the same poll that reads the expired
  outcome, so through the face the sequence is the one that exists today. For a
  caller that uses the port directly and does not forget, the builder keeps the
  same result for the handler (a withdrawn claim, `SettleError::UnknownClaim` on
  a late `settle`) and covers it with a test.
- The comment in `store.rs` that names the generated client's deadline as the
  bound of the caller's wait is rewritten.

### Edge cases, settled

- **Which reads can expire a call.** `ack` and `reply` while no outcome is
  recorded. `pull` on `REPLY_STREAM` while the caller has been given no chunk,
  no end and no failure of that stream, for a streamed query and for an upload
  query with a reply stream alike. After the first chunk the deadline has no
  effect, as in the face today. Whether the store already holds that state is
  for the builder to find; if it does not, the state is added.
- **A deadline that is already past.** A call that waited for a slot is sent
  only if its deadline has not passed, because the unsent phase checks first.
  The send, `expire_at` and the first read then happen in one poll with no clock
  movement between them, so that read does not expire the call. This is today's
  sequence. A port used directly may receive a past deadline, and its next read
  then answers the expired outcome.
- **A handler and an expired call.** The expired outcome is recorded as the
  call's outcome and wins. The claim is withdrawn as `Store::withdraw` withdraws
  one today, except that the caller's `forget` is not implied: the call stays
  readable until the caller forgets it. A handler that held the claim gets
  `SettleError::UnknownClaim` from a later `settle`. A call that was still
  waiting is not presented to a handler. The slot is reclaimed on the caller's
  `forget`, as for any settled call, so the slot tests of the suite keep their
  counts.
- **The provider side.** `Claim::remaining` and the claim expiry of
  `ridl-transport-ws` (`server/provided/`) do not change and do not read the
  deadline that `expire_at` stores.
- **The blocking client with no timeout.** `timeout` is `None` by default. Over
  the loopback on the manual clock, a call that no provider serves returns only
  at a timeout the caller set. That is documented today (F-11) and does not
  change.
- **Other `Caller` types in the tests.** The builder searches the tests for a
  wait that ends with `Undelivered` or `Timeout` over a `Caller` other than the
  loopback, `WsClient` included. Each such double gets the same lazy expiry as
  the loopback, or the test moves to the loopback. `expired()` on the futures
  stays, for the unsent phase.

### Conformance: `ridl-rt-conformance`

Two tests in `calls.rs`, for a command and for a query, and the streamed case in
`streams.rs`:

1. **Not before the deadline.** Send, call `expire_at` with a deadline, and
   advance the clock to exactly the deadline with no handler serving. The read
   method answers "not known". The test member declares no `max`, so a runtime
   that takes a call's bound from the member or from `expire_at` passes. A
   runtime that applies a bound of its own to such a call must make that bound
   longer than the deadline of the test. The test runs for every factory.
2. **Settled after the deadline.** Advance past the deadline by an allowance.
   The read method answers the expired outcome for the kind. The allowance comes
   from a new `Factory` item with a default: `None` skips this test, `Some(d)`
   runs it with `d` added to the deadline. The loopback's factory returns `Some`
   of zero.

The default is `None` so that a `Factory` outside this repository still compiles
and still passes after the bump. A runtime that settles later than the deadline
states its own allowance.

The suite does not get a test of the fault itself (a handler settles after the
deadline and before the allowance, and the read method answers the handler's
outcome). No runtime in this repository has an allowance greater than zero, so
the test would never run here. The face tests below cover the fault.

### Face tests

In `crates/ridl-backend-rust/tests/`, with a test port whose clock the test
moves and which never produces an expired outcome by itself:

- Send, move the clock past the bound, poll: `Pending`, and `forget` was not
  called. Deliver the outcome, poll: that outcome.
- One such test for each of the four futures. Each fails on the current emitter
  with the expired outcome.
- The port double records the `expire_at` call; each test checks the correlation
  and the deadline, and the upload query test checks that the call comes after
  `end`.
- A member with no `max`: `expire_at` is not called.

The existing timeout tests over the loopback (`interaction_face.rs`,
`stream_face.rs`, `query_uploads.rs`) pass with no change to what they assert. A
test that asserts on a double which did not implement the expiry is updated to
implement it, and the change is named in the pull request.

### Documents

- ADR-0023 decision 6: a dated amendment that moves the sent call's deadline to
  the port and keeps the unsent phase's deadline in the face.
- ADR-0021: the `Caller` trait gains the method; the decision that lists the
  trait is amended.
- `docs/design/interaction-face.md`: the paragraph of "The consumer face" that
  states F-2 and F-3, "A limit, stated", the blocking module section (F-11), and
  "Stream forms".
- `docs/design/ridl-rt.md` and the book chapters that state where a call's bound
  is applied. The builder finds them by searching for `call_deadline`,
  `Undelivered` and `Timeout` under `docs/`.
- The changelog entry is written by hand and names the behaviour change for a
  port outside this repository.

### Frozen surfaces

- `runtime-crates`: a `Caller` method with a default body and a `Factory` item
  with a default are additions. `just freeze-check` has to pass with no baseline
  move.
- `generated-crate`: the emitted futures change, so the committed dump is
  regenerated with `cargo xtask freeze update`. If the check reports a line of
  the baseline as missing, the builder stops and reports it before going on,
  because that is a break of a frozen surface and needs the owner.
- The corpus snapshots under `crates/ridlc/tests/snapshots/` and the generated
  fixtures under `crates/ridl-backend-rust/tests/generated/` are regenerated.

## Compatibility

- Source: an existing `impl Caller` and an existing `Factory` compile unchanged.
- Behaviour, generated code over the loopback: unchanged.
- Behaviour, a port outside this repository that settles its own expired calls:
  a late outcome is now read. A lost call resolves when the port settles it,
  which can be later than the bound.
- Behaviour, a port outside this repository that does not settle and does not
  implement `expire_at`, or a wrapper that forwards `Caller` without the new
  method: a sent call no longer ends at its bound. This is the one regression
  the change can cause. The release notes name it, and the rustdoc of
  `expire_at` tells an implementer of a wrapper to forward it.
- Behaviour, a port that settles an expired call only when something reads it or
  when other activity runs its sweep: a sent call needs a poll after the instant
  at which the port expires it, where today it needs a poll after the bound. A
  poll between the two no longer ends the call. Such a port needs a wake at its
  own expiry instant, or its callers need a timeout of their own.
- The change is declared breaking. No build breaks, but a caller can see a
  different outcome at a different instant with no compile error. The commit
  that changes the emitted futures carries the breaking marker (`fix!` and a
  `BREAKING CHANGE:` footer), the changelog entry is written by hand, and the
  change ships in the next minor release, not in a patch release.

## Regression checks

| Risk                                                              | Check                                                                                                                                                                                                                                      | When           |
| ----------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | -------------- |
| The timeout path over the loopback changes                        | The six tests listed below pass with their assertions unedited. The task reviewer reads the diff of those test files.                                                                                                                      | each task      |
| Those tests do not cover the timeout path                         | Mutation: remove the loopback's expiry, and the six tests fail. Restore the deadline check of the face, and the new face tests fail.                                                                                                       | task review    |
| A test double stops timing out                                    | The sweep of 2026-12-09, below.                                                                                                                                                                                                            | done           |
| A wrapper does not forward `expire_at`                            | `crates/ridl-rt/tests/port_forwarding.rs` gets a `Stub` override that records its arguments, a call through `&mut P`, and an assertion on the record. The conformance tests run through `Loopback`, `CallerHandle` and `node::Attachment`. | build          |
| A port outside this repository leaves a sent call with no outcome | Before the release, one known consumer points at the branch, regenerates its faces and runs its suite, with a test that polls after the bound and then delivers the outcome.                                                               | before release |
| A frozen surface breaks                                           | `just freeze-check` passes with no baseline move.                                                                                                                                                                                          | build          |
| The generated crate breaks on another target or edition           | `just demo` and `just compat-check`.                                                                                                                                                                                                       | CI             |

A port outside this repository that nobody here knows of has no check. The
release note is its only cover.

### The sweep of 2026-12-09

Every `impl Caller` in the worktree was read. None exists outside `crates/`.

- **Two doubles forward to a loopback `CallerHandle` and are the port of a
  generated client:** `RecordingPorts`
  (`crates/ridl-backend-rust/tests/support/doubles.rs`) and `PlainPorts`
  (`crates/ridl-backend-rust/tests/stream_face.rs`). Both must forward
  `expire_at`. Without the forward in `RecordingPorts`, four of the six tests
  below stop resolving.
- **No other double is the port of a generated client.** `Watched`, `WsClient`,
  `Fixed`, `Faulty`, `CountingPorts` and the two `Stub` types are driven through
  the trait methods. No test waits over one of them for an expired outcome that
  the face produces.
- **Six tests over the loopback rely on the deadline of a sent call** and must
  pass with their assertions unedited, all in `crates/ridl-backend-rust/tests/`:
  1. `interaction_face.rs`:
     `a_sent_command_resolves_to_undelivered_at_its_deadline_and_forgets`
  2. `interaction_face.rs`:
     `a_sent_query_resolves_to_timeout_at_its_deadline_and_forgets`
  3. `interaction_face.rs`:
     `the_members_max_ends_a_blocking_call_before_the_clients_timeout_when_the_runtime_wakes_it`.
     Its comment says that the loopback measures no bound; the comment is
     rewritten, the assertions are not.
  4. `stream_face.rs`:
     `a_call_whose_bound_passes_before_the_first_element_resolves_timeout_and_forgets`
  5. `query_uploads.rs`: `the_reply_bound_starts_at_the_end_of_the_upload`
  6. `query_uploads.rs`:
     `a_pipe_reply_bound_also_starts_at_the_end_of_the_upload`
- **Two tests assert that a settled outcome wins over a passed deadline**
  (`a_settled_command_delivers_its_acknowledgment_after_its_deadline_passed`,
  `a_settled_query_delivers_its_reply_after_its_deadline_passed`). They must
  pass unedited: the loopback checks the deadline only when it finds no outcome.
- **One test is edited on purpose.** `face_generation.rs` asserts that the
  emitted source of a command future contains `Transport::Undelivered` and that
  of a query future contains `Transport::Timeout`. The futures stop emitting
  those paths, apart from the blocking client. The assertions change to state
  the new rule, and the pull request names the change.

## Calls made in this note, for the owner to check

1. The method name `expire_at`, its place on `Caller`, and an absolute
   `Timestamp` argument (not a `Duration`).
2. A default body that does nothing, not a required method.
3. Lazy expiry in the loopback's read methods; no wake on `advance`.
4. The conformance allowance as a `Factory` item whose default skips the
   "settled after the deadline" test.
5. The upload query hands its deadline over in `poll_end`, and has no deadline
   at the port before that.
6. The TypeScript packages and the Kotlin plugin are out of scope.
7. An expired call's claim is withdrawn at the loopback, and a late `settle`
   answers `SettleError::UnknownClaim`.
8. The conformance suite gets no test of the fault itself, because no runtime
   here would run it.

## Left to the builder

- The names of the store field, the `Factory` item and the tests.
- Whether the three loopback read methods share one helper for the expiry.
- The split into tasks and commits.
- The exact wording of the rustdoc and of the ADR amendments, within the rule
  stated above.

## Trace

- Issue: driftsys/ridl#1514.
- Amends: ADR-0023 decision 6; ADR-0021 (the `Caller` trait); notes F-2, F-3 and
  F-11 of `docs/design/interaction-face.md`.
- Constrained by: ADR-0029 (frozen surfaces), ADR-0032 (streams).

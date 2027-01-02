# ADR-0023 — The generated interaction face: entry point, clause translator, and call signatures

## Status

Accepted — 2026-09-19. Scope: four decisions taken while implementing story
E11.13, the MVP of the generated `Client`/`Publisher`/`Provider`/`dispatch` face
ADR-0018 decision 15 restores as the runtime layer's "phase 2". Two settle a
mechanism the approved design left unnamed; two supersede or close a gap in that
design's example signatures. All four bind every later story that extends the
Rust backend's interaction face, until superseded: E5.1 (the clause translator),
Epic 10 (the entry-point split), and any later language backend that follows
this precedent (ADR-0020 decision 7). The 2026-09-20 amendment below, which adds
decision 5 and amends decision 4, binds them on the same terms.

Written from lane M's stage M3, on delegated authority — the approved design,
now
[`2026-09-16-interaction-face-v0-design.md`](../archive/2026-09-16-interaction-face-v0-design.md),
did not name these mechanisms, and implementation could not proceed without
them. Sebastien delegated the decisions for the session; each is recorded with
its reasoning so it can be read and overturned. The as-built architecture these
decisions produced is
[the interaction-face design record](../design/interaction-face.md); this record
is the reasoning behind the choices that had more than one defensible answer.

**Note (2026-10-10) — an `internal` interface has no face.** The face is public
API that names the interface's payload types, which may be `pub(crate)` under an
`internal` interface (E0446), so the emitter writes no face for one, and writes
its descriptors `pub(crate)`. Every decision below applies to the interfaces
that have a face. The rule is in
[the interaction-face design record](../design/interaction-face.md).

**Amendment (2026-09-20) — decision 4 amended, and a fifth decision.** An
assessment of the face and the ports on 2026-09-20 found two costs the face
imposes on every use: a face borrows its port mutably for its whole life, so one
runtime value can be held by one face at a time and by none while `dispatch`
runs; and a `Correlation` does not record whether it names a command or a query,
so `ack` on a query's correlation returns `None` always. Decision 5 answers the
first and decision 4's amendment the second. Sebastien took both on 2026-09-20;
the working note they come from and his disposition of it are on
driftsys/ridl#429, as its items D-1 and D-4. Both change emitted code, and until
the face change that follows this record merges, this record describes a face
that `crates/ridl-backend-rust/src/face.rs` and the checked-in fixture do not
yet emit. It also describes shapes that
[the interaction-face design record](../design/interaction-face.md) and
[`ridl-rt` by example](../technotes/ridl-rt-by-example.md) still document in
their pre-amendment form; both are corrected in that same change, and until then
a reader who follows their cross-reference to decision 4 finds a success half
those documents do not yet show.

**Amendment (2026-09-26) — decision 4 superseded for the public surface, and a
sixth decision.** Lane F's design note,
[`2026-09-25-async-face-design.md`](../archive/2026-09-25-async-face-design.md),
found that the poll face makes every application write the same wait loop and
handle correlations it has no use for, and that `dispatch` hides a handler
failure (driftsys/ridl#485). Decision 6 gives every interface an async `Client`,
a blocking `Client` behind the emitted crate's `std` feature, and a `serve` in
both forms, over the `ridl-rt` items ADR-0021's amendment of the same date
records; decision 4 is superseded for the public surface and kept for the
internal methods, which become `pub(crate)`. Sebastien disposed of the note's
fifteen decisions on its pull request on 2026-09-26; this amendment records F-1
to F-4, F-7 and F-10 to F-12 of that disposition, and closes driftsys/ridl#485.
Both land in two changes to `crates/ridl-backend-rust/src/face.rs`: story
E11.21's first half emits the async client and `serve` and makes the poll face
`pub(crate)`, and its second half, after the `ridl-rt` release, adds the
blocking client. Until the first lands this record describes a face the fixture
does not yet emit.

**Amendment (2026-09-28) — decision 6 amended: one poll of `serve` takes at most
32 claims.** Decision 6 had each poll of `Serve` take claims until
`Handler::next_claim` returned `None`. The review of the change that emitted it
(driftsys/ridl#566) measured one poll of 38 ms with 8 callers on other threads
sending over `ridl-loopback`, and of 930 ms with 16 callers: while callers keep
sending, the poll does not return. A future that holds one poll for an unbounded
time blocks every other task on a single-threaded executor. Each poll now takes
at most 32 claims, counted as they are taken and not as their settlements are
accepted, so that a run of rejected settlements is bounded too (the one claim
not counted is an oversized claim whose settlement the handler refused, which
ends the poll at once with the budget unspent; the driftsys/ridl#569 note
below). A poll that stopped at 32 wakes its own waker and is `Pending`, so the
executor polls it again after other tasks have run; a poll that found no claim
left before 32 is `Pending` without waking itself, as before. 32 bounds one poll
and keeps the cost of registering the claim interest, paid once per poll, small
beside the claims the poll settles. The bound is a private constant of each
generated interface module that emits `serve`, not a setting and not a `ridl-rt`
item. The `Serve` type and its output are unchanged, so the change is not
breaking. Taken on delegated authority while fixing driftsys/ridl#568, which it
closes. The self-wake is discarded under `ridl_rt::task::noop_waker`, so a frame
loop that polls `Serve` once per frame with it settles at most 32 claims per
frame. Sebastien decided, during the review of driftsys/ridl#584, that `ridl-rt`
adds `task::flag_waker` (ADR-0021 decision 8, amended the same day), whose wake
sets a flag the loop reads: the loop polls, then polls again while the flag was
set, up to its own limit of polls per frame. A `no_std` frame loop with an
allocator writes the same small waker over `alloc::task::Wake` on an `Arc`; one
without an allocator needs a hand-written `RawWaker`, which needs `unsafe`.

**Note (2026-09-28, driftsys/ridl#569).** Decision 6 settles each claim as the
settlement table of the interaction-face design record states. That table gains
a row: a claim `Handler::next_claim` reports as `ReadError::ShortClaim`, because
its argument bytes exceed `MAX_BUFFER_SIZE`, is settled `Transport::Corrupt` by
its id without being read and counts toward the per-poll bound; when the handler
refuses that settlement, the poll ends at once with the budget unspent and is
`Pending` without waking itself, so the claims behind that claim wait until the
handler can settle it. Neither case resolves `serve`. The variant is ADR-0021
decision 5's 2026-09-28 amendment; decision 6 itself is unchanged.

**Amendment (2026-09-28) — a seventh decision, and decision 6 superseded on the
fixed methods.** Every fixed method of the face — `new` and `next_event` on the
async `Client`, those two with `with_timeout` and `set_timeout` on
`blocking::Client`, `new` and `commit` on `Publisher` — and the two derived
methods `subscribe_<event>` and `invalidate_<signal>` were inherent methods of
the same types as the member methods, so a member whose snake case was one of
those names — `new`, `commit`, `nextEvent`, or `subscribeWarning` beside an
event `warning` — was rustc E0592 in the emitted crate although `ridl check`
accepted the source (driftsys/ridl#570, split as driftsys/ridl#580). Decision 7
moves the fixed methods onto four traits in a new `ridl_rt::face` module and the
derived methods onto two traits generated inside each interface module, keeps
the member methods inherent, and gives each interface module a `prelude`. The
design note,
[`2026-09-28-face-fixed-methods-traits-design.md`](../archive/2026-09-28-face-fixed-methods-traits-design.md),
inventories every generated item for such a collision (§2), proves each Rust
resolution fact the design depends on by a compile experiment (§4 and the
appendix), and records the alternatives (§7); Sebastien confirmed each of its
choices on 2026-09-28 (its §8). The `ridl-rt` side is
[ADR-0021](ADR-0021-ridl-rt-0.1-api-and-release.md) decision 19. Decision 6's
bullets for `<iface>::Client<P>` and `<iface>::blocking::Client<P>` are
superseded where they name `new`, `next_event`, `with_timeout`, `set_timeout`
and `subscribe_*` as methods of the type; their signatures and behaviour are
unchanged.

**Amendment (2026-10-04) — an eighth decision: the catalog check, and a panic on
a mismatch.** [ADR-0021](ADR-0021-ridl-rt-0.1-api-and-release.md) decision 3
binds a port to one catalog and has the generated face compare the two once, at
construction; its 2026-09-21 amendment and decision 5's 2026-09-21 correction
below record that no generated code made the comparison, and leave what `new`
does on a mismatch to the story that emits it. Story E16.5 (driftsys/ridl#381)
emits it. Decision 8 states where the comparison is made and what a mismatch
does: `Bind::new` and `serve` panic. Taken on delegated authority by stage D6 of
lane E16 (the lane driver's §5 records it for Sebastien's review).

**Amendment (2026-10-06) — the face passes no trace context.**
[ADR-0021](ADR-0021-ridl-rt-0.1-api-and-release.md) decision 21 adds a last
argument, `trace: Option<TraceContext>`, to `Caller::command`, `Caller::query`
and `EventSink::raise`. The emitted `Client` methods and the event raise pass
`None` for it (`::core::option::Option::None`), and the emitted `serve` does not
read `Claim::trace`. No generated method signature changes. Generated spans,
which would fill the argument and read the field, are owned by
driftsys/ridl#754.

**Amendment (2026-10-10) — decisions 2, 6 and 7: the face on request, and its
buffers.** `ridl build --emit rust` emits the face only when the manifest's
`[backend.rust] encodings` names `flatbuffers`. The face reads every buffer from
`Payload::BUFFER` or `Sizes<FlatBuffers>`. Decision 6 keeps `Client<P>`. The
companion entry point of decision 2 is `generate_face_with(package, encodings)`;
`generate_face(package)` is removed, and `generate` emits the domain types only.
The change is tracked as driftsys/ridl#801; the as-built record is
[the interaction-face design record](../design/interaction-face.md).

**Amendment (2026-10-12) — decisions 6 and 7: the face reads the encoding from
its port.** The face takes its encoding from its port type
(`P: ::ridl_rt::port::Encoded`, `P::Encoding`) and carries the size and payload
bounds as generated `where` clauses; it gains no type parameter and names no
encoding. `ridl-loopback` is the port side of it:
`Loopback<E: Encoding = FlatBuffers>` and all six role handles implement
`Encoded`. Decisions 6 and 7 carry the amendment in place; driftsys/ridl#801.

**Amendment (2026-12-09), from driftsys/ridl#1514 — decision 6: the port owns
the outcome of a sent call.** A call future keeps the deadline of the unsent
phase, which ends in `SendError::Busy`. The deadline of a sent call goes to the
port through `Caller::expire_at`
([ADR-0021](ADR-0021-ridl-rt-0.1-api-and-release.md) decision 11), and the
future resolves a sent call only to the outcome the port returns, the expired
outcome included. This is a breaking change in behaviour with no change in any
signature: a port that neither settles an expired call nor implements
`expire_at` no longer ends a sent call at its bound. The as-built record is
[the interaction-face design record](../design/interaction-face.md).

**Amendment (2026-10-13), from driftsys/ridl#713 — decisions 2 and 6: the
request of a call is always a named type.** The face's request is the single
declared named parameter, or the induced argument struct for every other
parameter list, zero parameters included. The reply is the declared named type,
or the induced reply struct when the reply is a tuple or the query declares no
return type. The lowering induces and names these structs
([ADR-0016](ADR-0016-schema-projection-and-the-name-transform.md), amendment of
2026-10-13), so the Rust backend skips an interface for a call shape in three
cases only: an untyped position, a stream, and a fallible `T | E` reply, which
is a sum and is tracked on driftsys/ridl#943. Decision 1 separately limits which
clauses get a face.

The induced struct is an `InducedTuple` with an `InteractionPath` origin, not a
new kind of type, so the lowering's collision rule and the Rust backend's
struct, codec and claim-table emitters apply to it unchanged. The codegen
model's `CommandShape` and `QueryShape` carry it in the optional fields
`request_tuple` and `reply_tuple`; `request` and `reply_payload` keep their
meaning, so a reader that ignores the fields sees the earlier model. The
`.proto` and `.fbs` printers emit the same structs as positional messages and
tables, and an induced root is a FlatBuffers root. A call with no parameter,
such as `readTicks()` of the `veh-cluster` corpus, took the refusal the earlier
rule named for a parameter count; the one-parameter limit was never the only
cause. A marker names the first refusal the emitter reaches, so an interface can
fail on a second reason once the first is cleared: `WheelDiagnostics` still has
a marker because a `fixed` whose payload is an array has no named type (no
tracking issue yet).

## Context

The approved M1 design (archived at
[`2026-09-16-interaction-face-v0-design.md`](../archive/2026-09-16-interaction-face-v0-design.md))
fixed the face's shape — a `Client` generic over exactly the ports an interface
needs, a `Publisher`, a `Provider` trait, a total `dispatch` — but left three
things unresolved once implementation started: how a `require`/`ensure` clause's
source text becomes a Rust expression (the original IR carried only
`Contract.source`), where the generated face's code is emitted from given that
two of the compiler's own tests bind what the pipeline entry point `generate`
may produce, and whether a `Provider` method's argument is taken by value or by
reference (the design's own example signatures used by-value parameters, which
turned out not to compile). A fourth gap — what error type a consumer-side
`Client` call returns — was simply never stated.

## Decision

1. **The Rust backend gets a narrow, total contract-clause translator; it
   refuses every clause form it does not accept, and never drops one.** The
   accepted form is `<subject> <comparison> <numeric literal>`, where
   `<subject>` is the interaction's single non-stream parameter (or `result` on
   a query's `ensure`) and `<comparison>` is one of `< <= > >= == !=`, over an
   integer- or float-backed named scalar. It emits `args.0 <op> <literal>` or
   `reply.0 <op> <literal>` (`args.get()` and `reply.get()` for a subject whose
   scalar is declared in another package), conjoining several clauses of one
   kind with `&&`. A clause outside this form is refused with a `GenerateError`,
   because dropping it would generate a provider that accepts arguments its own
   contract forbids — a worse failure than refusing to generate at all.
   `generate_face` is already total over errors, so the refusal costs no new
   mechanism. This is deliberately the smallest thing that makes the design's
   two clause-driven settlement rows (`PreconditionFailed`, `ContractBroken`)
   real; it is not a first instalment of E5, and E5.1 replaces it with a
   translator driven by the structured expression tree now in the IR.

   A float literal that has such a bound is emitted as the binary64 bound that
   keeps the comparison exact, and the translator refuses the others; the book's
   [Contract clause translation](../book/generated-code.md#contract-clause-translation)
   states the rule.

   **Amendment (2026-11-09) — stream parameters do not count when selecting a
   parameter subject.** A command or query with one ordinary parameter and a
   parameter stream can translate a clause on that ordinary parameter in either
   declaration order. The model keeps the subject's index in the full declared
   parameter list. A clause naming the stream, or a parameter clause on a call
   with two ordinary parameters, remains refused.

   **Amendment (2027-01-01) — the translator renders the expression tree.** The
   accepted form above is the form of a model without a tree. When the model
   carries `Clause.tree`, the backend renders from it the forms that
   [Contract clause translation](../book/generated-code.md#contract-clause-translation)
   lists: `&&`, `||`, `!`, and comparisons of a value read at run time with
   another such value, a literal, a constant or an enum member. The rule of this
   decision stands for every clause that a generated method evaluates: one
   unsupported operand refuses the interface, also where `&&` or `||` would skip
   it at run time. The same section lists the clauses that no method evaluates.
   Arithmetic stays refused, because expr-core evaluates exact rationals and
   Rust numbers would give other results. A clause that reads a parameter of a
   call with several ordinary parameters stays refused (driftsys/ridl#713).
   `Clause.comparison` and `Clause.refused` are still written as before, for
   plugins that read them.

2. **The face is emitted from a companion entry point, `generate_face`;
   `generate` is left producing exactly what it produced before this story.**

   **Consequence note (2026-09-21) — the CLI calls a third entry point, and the
   decision stands.** Story E11.14 (driftsys/ridl#444) gives the pipeline
   `generate_pipeline`, which emits the face and the descriptors beside the
   domain types and the codec, and `ridlc::run_build` calls that. So
   `ridl build --emit rust` does now emit the face, and the sentences below that
   say it does not are the state this decision was taken in, not the state
   today. The decision itself is not amended: `generate` still produces exactly
   what it produced before, unchanged and still bound by the two `crates/ridlc`
   tests named below; what changed is which entry point the pipeline calls, not
   what this one emits. The as-built record is the section "The face is emitted
   by `ridl build`" of [`interaction-face.md`](../design/interaction-face.md).

   **Consequence note (2026-10-10) — the face is emitted on request.**
   `ridl build --emit rust` emits the face, the descriptors and the codec only
   when `[backend.rust] encodings` names `flatbuffers`; with no such name it
   emits the domain types alone. The sentence above that says `--emit rust` does
   emit the face is the state of 2026-09-21. The decision is not amended.

   The decision as taken, unamended, follows.

   `generate(package)` was the pipeline's entry point (`ridl --emit rust`), and
   two of `crates/ridlc`'s own tests bind what it may emit:
   `corpus_entries_compile_to_reviewed_snapshots` calls it over every clean
   corpus entry, several of which carry contract clauses the translator of
   decision 1 must refuse (`window > 0ms`, `result >= 0.0`,
   `level < HANDLE_MAX`), so folding the translator into `generate` would turn
   every one of those entries into an error; and
   `veh_cluster_generated_rust_compiles_with_rustc` compiles `generate`'s corpus
   output with `rustc` and passes no `--extern` flag at all, so a `generate`
   that emitted `::ridl_rt::…` would fail to compile there. The second
   constraint is deliberate and belongs to Epic 10 Task 3, which withholds
   `--extern ridl_rt=<path>` from that proof until the task that first makes it
   correct to grant it — E11.13 taking that flag now would remove that proof's
   detector ahead of the story that earns it. `generate_face(package)` therefore
   emits what `generate` emits, plus the descriptor and face items, and is the
   only caller of the clause translator and the only entry point whose output
   names the runtime. This follows the precedent
   [ADR-0017](ADR-0017-proto3-projection-rules.md) decision 1 set for exactly
   this situation: `generate_with(package, others)`, with `generate(package)`
   retained as `generate_with(package, &[])` — later wire backends inherit that
   API, and this is the analogous, less committed choice against
   [ADR-0020](ADR-0020-third-encoding-runtime-layering-and-plugin-system.md)
   decision 7, which replaces a backend's entry point with
   `generate(CodegenRequest) -> CodegenResponse` in a later story: less is wired
   into a signature that record already schedules for replacement. The cost,
   accepted for this story: `ridl --emit rust` does not yet emit the face, which
   is correct rather than a shortfall, because ADR-0018 decision 15 places the
   face behind the frame specification and the transport, and nothing in E11.13
   ships a runtime for a pipeline consumer to link against.

3. **A `Provider` method takes its argument by reference, not by value.** A
   query cannot be implemented as the M1 design's settled example writes it
   (`fn average_speed(&mut self, window: Duration) -> Speed;`, by value):
   `dispatch` must still hold the arguments when it evaluates a query's `ensure`
   clause after the provider method returns (the clause translator of decision 1
   emits `args.0` for exactly this), and a by-value parameter would have moved
   them — the generated payload types implement neither `Copy` nor `Clone`. A
   command has no such constraint — in the generated dispatch the provider call
   is the last use of the decoded argument, so by value would compile — but it
   takes its argument by reference too, so that one rule describes the whole
   trait rather than one method of it. This decision **supersedes** the M1
   design §6 example signatures' parameter shape only; the design's separate
   argument that a command returns nothing and a query returns its declared
   reply (because `Rejected`, the example's return type, is not a `ridl-rt` type
   and a command has no failure the application reports, ridl §6.1) is kept
   exactly.

   **Amendment (2026-09-20) — the rule is unchanged by the derives, and its
   reason is restated.** Epic 10 task 6 emits the derive set the value-objects
   design's decision 7 fixes, which puts `Copy` and `Clone` on generated types
   whose closure admits them. The reason given above — "the generated payload
   types implement neither `Copy` nor `Clone`" — is true today and stops being
   true then, so it is replaced rather than left in place to become false.

The replacement is a cost rather than an impossibility. Decision 7 derives
`Clone` on every generated type and `Copy` on only some — `Copy` lands when the
transitive closure is `f64`, `i64` or `bool` only — so after task 6 a by-value
query signature can always be made to compile: the emitter copies the argument
where the payload is `Copy` and clones it otherwise, because `dispatch` still
reads it after the provider returns. What by reference buys is that it needs
neither, at every query call. One rule describes the whole trait instead, and by
reference costs nothing. The rule itself does not change, and neither does the
argument for it in the command case.

4. **A consumer-side `Client` call returns `Result<Correlation, SendError>`, not
   `CallError`** — the success half amended 2026-09-20, below. The M1 design
   fixed the `Client` shape — a query returning a `Correlation` a separate
   `*_reply` method polls — but never named the error type a send method
   returns; the `CallError` vocabulary in the design belongs to the settlement
   table, which is the provider side. `SendError` is what the `Caller` port
   itself returns from `command`/`query`, and it already carries `Contract`, so
   a `require` clause failing client-side is
   `SendError::Contract(Contract::PreconditionFailed)` with no invented
   conversion between two error types. This closes a gap the design left open
   rather than overriding a stated decision.

   **Amendment (2026-09-20) — the success half is the call's own correlation
   newtype.** Once the face change that follows this record lands, the success
   half is no longer the bare `ridl_rt::port::Correlation` but a `Copy` newtype
   the face emits per call — `SetLevelCorrelation(Correlation)` for a command,
   `AverageCorrelation(Correlation)` for a query — so a send method returns its
   own call's newtype, `average_reply` takes `AverageCorrelation`, and the
   interface-wide `ack` becomes one `set_level_ack(SetLevelCorrelation)` per
   command. The error half is unchanged: a send still returns `SendError`, for
   the reason above. A query's correlation then cannot be passed to an `ack`,
   and a command's cannot be passed to a `*_reply`; today both compile, and
   `Caller::ack` on a query's correlation returns `None` for every such
   correlation, with no part of the type expressing that it always will. The
   newtype is the face's, not the port's: `Correlation` and `ClaimId` in
   `ridl-rt` stay untyped `u64` newtypes
   ([ADR-0021](ADR-0021-ridl-rt-0.1-api-and-release.md)), because a port carries
   interface numbers, ordinals and bytes and never a payload type, while which
   interaction a correlation belongs to is a payload-shaped fact. Keeping it in
   the face also makes the change codegen-only: no runtime, and no consumer of
   `ridl-rt` that is not generated code, is touched.

   **Amendment (2026-09-26) — superseded for the public surface, kept for the
   internal methods.** A public `Client` call is the async call of decision 6
   and returns `Result<T, ridl_rt::error::ClientError>`. The send methods this
   decision describes remain, return `Result<<Name>Correlation, SendError>` as
   before, and become `pub(crate)` with the correlation newtypes, `*_ack`,
   `*_reply`, the poll `next_event` and `dispatch` in E11.21's first half, under
   names of their own so they do not collide with the async methods. The
   reasoning above is unchanged and is carried one level up: `ClientError::Send`
   holds the `SendError` untouched, so a client-side `require` failure is
   `ClientError::Send(SendError::Contract(Contract::PreconditionFailed))`, and
   no conversion between the two sides' vocabularies is invented. The newtypes
   stay because inside the face they still keep a query's correlation out of an
   acknowledgment, and cost nothing when private. Note F-12.

5. **Amendment (2026-09-20) — a generated face holds its port by value and has
   no lifetime parameter.** `Client<P>` and `Publisher<W>` hold `P` and `W`
   rather than `&'a mut P` and `&'a mut W`, and `new` takes the port by value.
   The bounds are unchanged: a `Client` still carries exactly the port traits
   its interface needs, and the catalog check
   [ADR-0021](ADR-0021-ridl-rt-0.1-api-and-release.md) decision 3 places once at
   construction is still performed once in the constructor. What changes is what
   a face can be built over. A borrowed port still works —
   `Client::new(&mut port)` compiles with `P` inferred as `&mut Runtime`, under
   the forwarding impls of ADR-0021 decision 11 — and so now does an owned
   handle, a `Clone` handle, or any wrapper that forwards the port traits. Under
   the borrowed form a runtime implementing every port on one value can be held
   by one face at a time and by none while `dispatch` runs over it, which is why
   the round-trip tests build a face inside a block, drop it, and build another
   for the next step (`crates/ridl-backend-rust/tests/interaction_face.rs`); a
   component that reads a signal, sends a command and later polls the reply
   rebuilds its `Client` at each step. This decision **supersedes** the M1
   design's `Client<'a, P>` and `Publisher<'a, W>` shape. A face built over a
   borrow needs the forwarding impls of
   [ADR-0021](ADR-0021-ridl-rt-0.1-api-and-release.md) decision 11 to compile at
   all, because `&mut Runtime` implements no port trait without them, so the two
   changes land in that order even though the ratified note left their order
   open.

   **Correction (2026-09-21) — "still performed once in the constructor"
   describes a check that was never emitted.** The generated `new` is
   `Client { port }` and nothing else; the amendment above was right that the
   move to a by-value port neither added nor removed a catalog check, and wrong
   to say one was there to keep. Read the clause as: the constructor is still
   where the catalog check of
   [ADR-0021](ADR-0021-ridl-rt-0.1-api-and-release.md) decision 3 belongs, and
   holding the port by value is what leaves it somewhere to go. The check itself
   waits on E16.2 (driftsys/ridl#378), for the reason that record's own
   2026-09-21 amendment gives — until a catalog hash is computed rather than an
   all-zero placeholder, the comparison is two zeros — and the story that emits
   it takes the decision left open, which is what `new` does on a mismatch. That
   decision is an amendment to this record, and nothing here anticipates it:
   `new` returning `Self` today is the absence of a decision, not a decision
   that it is infallible. Recorded on driftsys/ridl#448.

   **Note (2026-10-04, story E16.2, driftsys/ridl#378).** The catalog hash is
   now computed ([ADR-0014](ADR-0014-ir-encodings.md) decision 15) and written
   into every generated `Interface::CATALOG`, so the comparison would no longer
   be two zeros. The check is still not emitted: it now waits on story E16.5
   (driftsys/ridl#381), which emits it and amends this record with what `new`
   does on a mismatch. The reasons are in the 2026-10-04 note on
   [ADR-0021](ADR-0021-ridl-rt-0.1-api-and-release.md) decision 3.

   **Note (2026-10-04, story E16.5, driftsys/ridl#381).** Decision 8 is the
   amendment the correction above waits for: `new` compares the catalogs and
   panics on a mismatch.

6. **Amendment (2026-09-26) — two clients per interface and a `serve`, and the
   poll face `pub(crate)`.** For every interface the face emits (an `internal`
   interface is not one: see the 2026-10-10 note under Status):

   - **`<iface>::Client<P>`, async and `no_std`.** One plain method per command
     and query, taking `&mut self` and the argument by value, that evaluates
     `require`, encodes, calls `Caller::command` or `Caller::query` once, and
     returns a named future — `SetLevelCall<'_, P>`, `AverageCall<'_, P>` —
     whose output is `Result<(), ClientError>` for a command and
     `Result<Reply, ClientError>` for a query. The call is sent when the method
     is called, not when the future is first polled; a `require` failure or a
     send error other than `Busy` is a future ready with `Err`. `next_event`
     becomes a future in the same shape, `NextEvent<'_, P>` with output
     `Result<Event, ReadError>`; signal reads and `subscribe_*` are unchanged.
     The bounds follow RA-19: `Clock` and `Wakeable` join `Caller` when the
     interface declares a command or a query, `Wakeable` joins `EventSource`
     when it declares an event, and a signal-only `Client` is unchanged.
     _Superseded on 2026-09-28 by decision 7 on one point: `new`, `next_event`
     and `subscribe_<event>` are trait methods of `ridl_rt::face::Bind`,
     `ridl_rt::face::Events` and the module's `Subscribe`, not inherent methods;
     the call methods and the signal reads stay inherent._
   - **The future.** It holds `&'a mut P`, the argument value until the send
     succeeds, its phase and its deadline; it is `Unpin`, `Send` when `P` and
     the argument type are, and needs no `Sync`. Each `poll` registers its
     interest with `Wakeable::wake_on`, then reads the port, then returns. After
     taking its outcome it calls `Caller::forget` at once, and dropping it while
     a call is in flight calls `Caller::forget` too, so `forget` is the one
     operation that reclaims a slot and `ack` and `reply` stay non-consuming; a
     command already sent is not taken back, and a query already sent is still
     served and settled. One call is in flight per `Client` for the length of
     the borrow; a second concurrent call is a second `Client` over a second
     caller handle. Notes F-4 and F-10.
   - **The bound.** With `Member::call_deadline()` `Some(max)`, the deadline is
     `now + max` read from the port's `Clock` when the method is called; with
     `None` the future waits without a bound. A send answered `SendError::Busy`
     waits under `Interest::Slot` and retries on every poll, and the future
     checks the deadline on those polls only: when it passes unsent, the future
     resolves to `ClientError::Send(SendError::Busy)`. Once the call is sent,
     the future hands the deadline to the port with `Caller::expire_at` and
     resolves only to what the port returns; the port owns the expired outcome,
     `Transport::Undelivered` for a command and `Transport::Timeout` for a
     query, and reports it when it decides that the call is lost. The future
     neither reads the clock nor produces either variant for a sent call. The
     future has no timer, so a wake at the deadline comes from the blocking
     client's `block_on`, a frame loop's own cadence, or a runtime that expires
     the call and wakes its waiter. Note F-2 for the computation of the
     deadline. _Amended on 2026-12-09, driftsys/ridl#1514: this amendment
     replaces what notes F-2 and F-3 said about a sent call. Before it, the
     future checked the deadline of a sent call itself, forgot the call and
     resolved to the expired variant, so a poll after the bound and before the
     port's outcome arrived ended a call whose outcome the provider had produced
     in time._
   - **`<iface>::blocking::Client<P>`**, under the emitted crate's `std` cargo
     feature, which enables `ridl-rt/std`: the same methods returning
     `Result<T, ClientError>`, each `ridl_rt::task::block_on` over the async
     call's future; a per-client `timeout: Option<Duration>`, `None` by default,
     set by `with_timeout` and `set_timeout`, applied to every call as a
     wall-clock bound beside the member's `max`; when `block_on` gives up the
     client reports `Send(Busy)` if the call was not sent and `Undelivered` or
     `Timeout` if it was, then drops the future. A caller's timeout shorter than
     `max` is accepted. `blocking::next_event` returns `Ok(None)` at the
     timeout. Note F-11. _Superseded on 2026-09-28 by decision 7 on one point:
     `new`, `with_timeout`, `set_timeout`, `next_event` and `subscribe_<event>`
     are trait methods of `ridl_rt::face::Bind`, `ridl_rt::face::Timeout`,
     `ridl_rt::face::Events` and the parent module's `Subscribe`, not inherent
     methods._
   - **`serve(h, &mut provider)`**, over `H: Handler + Wakeable`, returns a
     named future `Serve<'_, H, P>` with output
     `Result<core::convert::Infallible, ProviderError>`. When called it
     registers the interface's command and query ordinals with `Handler::serve`,
     and a refusal is a future ready with `Err(ProviderError::Serve(_))`. Each
     poll registers `Interest::Claim`, then takes claims from
     `Handler::next_claim`, at most 32 in one poll (the 2026-09-28 amendment),
     routing and settling each claim it takes as the settlement table of the
     interaction-face design record states, unchanged; `Ok(None)` is `Pending`,
     a poll that took 32 claims wakes its own waker and is `Pending`, and a
     `ReadError` resolves the future to `Err(ProviderError::Claim(_))` with
     every claim settled before it staying settled.
     `blocking::serve(h, &mut provider, timeout)` returns `Ok(())` at the
     timeout and the error otherwise. `dispatch` becomes the `pub(crate)`
     one-pass step `serve` calls and returns the `ReadError` it met. Note F-7.
   - **Two changes, and what each breaks.** E11.21's first half emits the async
     `Client`, its futures and `serve`, and makes the poll face `pub(crate)` in
     the same change, because an async `set_level` and a poll `set_level` cannot
     both be methods of one `Client`; it moves `examples/cabin/consumer` and the
     round-trip tests onto the async client, and is the one breaking step for a
     consumer of generated code. Its second half, after the `ridl-rt` 0.x minor
     carrying E11.16 to E11.19, adds the `blocking` module and rewrites the
     records.

   **driftsys/ridl#485 is closed by this decision.** Its item 1, the three-deep
   reply shape, is closed by the poll face becoming `pub(crate)`: no public
   method returns it. Its item 2, `dispatch` hiding a handler failure, is
   `serve` resolving to that failure.

   **RA-20 is restated**, not broken: "generated code contains no thread, socket
   or timer, and no port waits; a face may return a future, and that future
   never blocks." The futures poll ports that return at once; the only things
   that wait are `block_on`, which is `ridl-rt`'s, and the application's
   executor. ADR-0018's rejections of `async fn` and of blocking calls at the
   platform layer are about `ridl-engine`'s layers 1 and 2, as its 2026-09-12
   correction says, and stand untouched; its open question 5 carries a dated
   answer for the face. Note F-15.

   **Note (2026-09-26).** "A command already sent is not taken back" states what
   the face promises over a transport, which cannot recall a request it has
   sent. A runtime may withdraw a command no provider has taken, and
   `ridl-loopback` does: a call its caller forgets before any handler claims it
   is never presented (decision 1 of the
   [pass-1 dispositions on driftsys/ridl#553](https://github.com/driftsys/ridl/pull/553#issuecomment-5848559640);
   decision 1 of the
   [pass-1 dispositions on driftsys/ridl#557](https://github.com/driftsys/ridl/pull/557#issuecomment-5848835004)).

   **Amendment (2026-10-10) — the encoding and `Client<P>`.** Decision 6 keeps
   `Client<P>`, with the bounds above and no type parameter for the encoding.
   The face does not use `port::Encoded` yet. The part that adds the `Encoded`
   bound and reads the encoding from `P::Encoding` is later work, and until it
   lands the face encodes with FlatBuffers.

   **Amendment (2026-10-12) — the face reads the encoding from its port, as
   built.** The three sentences of the 2026-10-10 amendment after its first are
   superseded; decision 6 still keeps `Client<P>` and adds no type parameter for
   the encoding. Every generated item that is generic over a face port carries
   `::ridl_rt::port::Encoded` first in that parameter's bound list, before the
   port roles the interface needs: `Client<P>`, `blocking::Client<P>`,
   `Publisher<W>`, the call futures, `NextEvent`, `dispatch`, `serve` and
   `Serve`. Every impl and every free function among them that encodes, decodes
   or projects through `Sizes` carries a generated `where` clause naming
   `Iface: Sizes<P::Encoding>` and one `T: Payload<P::Encoding>` per payload
   type that face uses, because a trait's `where` clause is not assumed by its
   users on stable Rust. The items with no port parameter take neither the bound
   nor the predicates: the `Provider`, `Subscribe` and `Invalidate` traits, the
   descriptors, the prelude, and free functions such as the catalog check and
   the blocking module's deadline helper. `Serve<'a, H, P>` carries the
   `Iface: Sizes<H::Encoding>` predicate on the struct itself, because its claim
   buffer field has the type that impl names. The face names no encoding: the
   port states it (driftsys/ridl#801).

7. **Amendment (2026-09-28) — the fixed methods of the face are trait methods;
   the member methods stay inherent.** Rust gives one type one inherent
   namespace, and a trait its own; a member and a fixed method of one name
   coexist, and the trait method stays reachable through the trait's path. Which
   of the two a dot call reaches follows Rust's method probe, stated under "the
   rule on a collision" below. So:

   - **The four `ridl-rt` traits, in `ridl_rt::face`**
     ([ADR-0021](ADR-0021-ridl-rt-0.1-api-and-release.md) decision 19):
     `Bind { type Port; fn new(port: Self::Port) -> Self }`, implemented by
     `Client<P>`, `blocking::Client<P>` and `Publisher<W>` with `Port = P` or
     `W`;
     `Events { type Next<'a> where Self: 'a; fn next_event(&mut self) -> Self::Next<'_> }`,
     implemented by both clients of an interface that declares an event, with
     `Next<'a> = NextEvent<'a, P>` on the async client and
     `Result<Option<Event>, ReadError>` on the blocking one; `Timeout: Sized`
     with `with_timeout(self, Duration) -> Self` and
     `set_timeout(&mut self, Option<Duration>)`, under `ridl-rt`'s `std`
     feature, implemented by `blocking::Client<P>`; and
     `Publish { fn commit(&mut self) }`, implemented by `Publisher<W>` of an
     interface that declares a signal. `Bind` takes an associated type, not a
     type parameter; `Events` is one trait for both clients because its
     associated type is generic over the borrow, and it gives `next_event` a
     namespace and nothing more: `Next` carries no bound, so generic code cannot
     use the result.
   - **The two generated traits, inside each interface module:** `Subscribe`,
     one `subscribe_<event>` per event, implemented by both clients, emitted
     when the interface declares an event; `Invalidate`, one
     `invalidate_<signal>` per signal, implemented by `Publisher`, emitted when
     it declares a signal. They live in the interface module because every
     derived type there carries a fixed suffix (`<Member>Call`,
     `<Member>Correlation`), so a fixed name meets no derived one; at the
     package module, a trait named `<Iface>Events` would collide with the
     descriptor of a member named `events` (E0428).
   - **The member methods stay inherent:** one read per signal and one call per
     command and query on both clients, one set per signal and one raise per
     event on `Publisher`.
   - **A `prelude` module per interface module**, which re-exports by name the
     `ridl-rt` traits the module's types implement — `Bind` always, `Events`
     with an event, `Publish` with a signal of the interface or of a nested
     member, `Timeout` under `cfg(feature = "std")` where the `blocking` module
     is emitted — and the module's own `Subscribe` and `Invalidate` as `_`, so
     that two interfaces' preludes glob-imported into one scope do not conflict
     (importing two `Subscribe` traits by name is E0252). A consumer writes
     `use <crate>::<iface>::prelude::*;` for each interface whose face it uses —
     each prelude brings the `ridl-rt` traits that interface's types implement
     and that interface's own `Subscribe` and `Invalidate`, so a signal-only
     interface's prelude brings no `Timeout` and another interface's
     `with_timeout` is E0599 under it alone — and every call site is the one an
     inherent method had: `Client::new(&mut port)`,
     `client.subscribe_warning()`, `client.next_event()`, `publisher.commit()`,
     `blocking::Client::new(&mut port).with_timeout(t)`. The `ridl-rt` traits
     are one item whichever prelude re-exports them; a second prelude whose
     every used item the first already provides is reported by rustc as an
     unused import, which is why the round-trip tests import one prelude. There
     is no `ridl_rt::prelude`: it could not carry the generated traits, and one
     line per interface was the target.
   - **The rule on a collision:** nothing is refused and nothing is renamed. A
     path call finds an inherent item before a trait's: with a member named
     `new`, `Client::new(port)` resolves to the member and does not compile
     (E0061 for a command or a query, whose member takes a second argument;
     E0308 for a signal, whose read takes `&self`), and the consumer writes
     `<Client<_> as Bind>::new(port)` or `let c: Client<_> = Bind::new(port)`. A
     dot call follows Rust's method probe, which tries the receiver by value,
     then by `&`, then by `&mut`, and at each step an inherent method before a
     trait method. A member takes `&self` (a signal read) or `&mut self` (every
     other member); `Bind::new` takes no receiver and is reached by a path call,
     and every other fixed and derived trait method takes `&mut self` except
     `Timeout::with_timeout`, which takes `self` by value so that
     `Client::new(port).with_timeout(t)` stays one expression. So the member
     keeps the dot call for every fixed and derived method but `with_timeout`:
     with a member named `commit` or `subscribeWarning`, `publisher.commit()`
     and `client.subscribe_warning()` reach the member, and
     `Publish::commit(&mut publisher)` and
     `Subscribe::subscribe_warning(&mut client)` reach the face's; with a member
     named `withTimeout`, `client.with_timeout(x)` on a blocking client held by
     value reaches `Timeout::with_timeout`, because the by-value step comes
     first (E0308 when `x` is not a `Duration`), and the consumer reaches the
     member through the inherent path
     `blocking::Client::with_timeout(&mut client, x)` — `&client` for a signal
     read. A `&mut self` member (a command or a query) is reached by dot call
     through a `&mut` borrow of the client as well, whose own type is the
     probe's first candidate; a signal read is not, because the probe reaches
     the by-value trait method at the dereferenced step before `&Client`, so the
     inherent path is its one route. `with_timeout` stays by value because a
     consumer's call sites do not change; the exception is the one documented
     cost (pass-1 review of driftsys/ridl#582). On the async `Client`, which
     implements no `Timeout`, the dot call is the member. A member name is never
     restricted by this backend (the rule of driftsys/ridl#570).
   - **The emitter's own calls go through the traits' paths**, so a member of
     the name cannot capture them: the blocking client builds the async one as
     `<super::Client<P> as ::ridl_rt::face::Bind>::new(port)`, and delegates as
     `::ridl_rt::face::Events::next_event(&mut self.inner)` and
     `super::Subscribe::subscribe_<event>(&mut self.inner)`.
   - **What it breaks, and the release.** A consumer with no `use` of the
     prelude gets E0599 on every fixed method ("items from traits can only be
     used if the trait is in scope"), so the backend change is
     `feat(ridl-backend-rust)!`; at 0.x a breaking commit is a minor bump, and
     the release that carries it is 0.4.0, with `ridl-rt` 0.4.0 published to
     crates.io at the tag, because the emitted manifest's caret requirement must
     move from `"0.3"` to `"0.4"`, the first line with `face` (ADR-0021 decision
     19). Inside the workspace the emitter change and the `ridl-rt` change land
     as one pull request before the release, because `examples/cabin` and
     `just compat-check` link `ridl-rt` by path.

   The permanent tests are `tests/face_compile.rs`: one case per colliding name
   — a signal `new`, a signal `commit`, a command `nextEvent`, a command
   `withTimeout`, a command `setTimeout`, a command `subscribeWarning` beside
   the event `warning`, and a signal `invalidateTemperature` beside the signal
   `temperature` — each compiled with the `std` cfg on and off together with a
   consumer that, with the prelude in scope, dot-calls the member and reaches
   the face's method through the trait's path (for `withTimeout`, the dot call
   reaches the trait method and the inherent path the member); one case that
   compiles a consumer of two interfaces that each declare a signal and an
   event, dot-calling both interfaces' `subscribe_<event>` and
   `invalidate_<signal>` with the qualified forms above; and one that proves
   `Timeout` is under `ridl-rt`'s `std` feature (E0432 against a `ridl-rt` built
   without it). `tests/face_generation.rs` pins the trait impls, the trait paths
   of the emitter's own calls, the prelude of each fixture interface, and that
   no `Subscribe` is emitted without an event and no `Invalidate` without a
   signal, in code or in rustdoc; the round trips in `tests/interaction_face.rs`
   prove the trait methods behave as the inherent ones did. Two collisions of
   the same class outside the face — `<Struct>FbView::bytes` against a field
   named `bytes` (E0592), and the package module's fixed `Wire` against a type
   or an interface named `Wire` (E0428) — were driftsys/ridl#587 and
   driftsys/ridl#588, not this decision's; the
   [generated-name collision design](../technotes/rust-backend-name-collisions.md)
   (2026-09-29) closed both by the same rule: `bytes` is a method of
   `ridl_rt::payload::View` ([ADR-0021](ADR-0021-ridl-rt-0.1-api-and-release.md)
   decision 20), and the `Wire` alias is removed, the emitted code naming
   `::ridl_rt::encoding::FlatBuffers` at each site, which retires E11.14
   decision 5's refusal. Traces: driftsys/ridl#580 (the change),
   driftsys/ridl#570 (the origin, and the rule that a backend restricts no
   member name),
   [ADR-0016](ADR-0016-schema-projection-and-the-name-transform.md) decisions 1
   and 4 (the `snake_case` a method name is projected through, and the
   namespaces RIDL-149 checks — a member `subscribeWarning` beside an event
   `warning` is not refused, because `subscribe_warning` and `warning` are
   distinct).

   **Amendment (2026-10-10) — buffers.** The sentence above that says the
   emitted code names `::ridl_rt::encoding::FlatBuffers` at each site still
   holds. A buffer is no longer sized from the interface descriptor's inherent
   constants: the face takes a payload's buffer from
   `<T as Payload<FlatBuffers>>::BUFFER`, and the claim and event buffers from
   `<Iface as Sizes<FlatBuffers>>::CLAIM_BUFFER` and `EVENT_BUFFER`. The
   inherent `MAX_BUFFER_SIZE` and `EVENT_SOURCE_BUFFER_SIZE` constants of the
   generated descriptor are removed; `Sizes<E>` holds them.

   **Amendment (2026-10-12) — the face no longer names the encoding.** The
   2026-10-10 amendment's first sentence is superseded for the face: the codec
   and the descriptor's `Sizes` impl still name
   `::ridl_rt::encoding::FlatBuffers`, because the Rust backend emits one codec,
   but the face names `P::Encoding` instead, where `P` is its port parameter
   (decision 6's 2026-10-12 amendment). The buffer sources are unchanged, with
   `P::Encoding` in place of `FlatBuffers`. The `Wire` alias stays removed.

8. **Amendment (2026-10-04) — the generated face checks the port's catalog when
   it binds to the port, and panics on a mismatch.**

   - **Where.** `Bind::new` of `Client<P>` and of `Publisher<W>` compares
     `port.catalog()` (`ridl_rt::port::Attached`) with the interface's `CATALOG`
     (`ridl_rt::contract::Interface`), once, before it stores the port.
     `blocking::Client::new` builds the async client through `Bind::new`, so it
     makes the same comparison once, through that call. `serve` makes the same
     comparison on its handler port before it calls `Handler::serve`; the
     blocking `serve` calls the async one, so it makes it once too. No member
     method compares anything: the comparison is made once per binding, as
     decision 3 of ADR-0021 states, not once per call.
   - **The panic location.** `check_catalog`, both `Bind::new` methods and
     `serve` are `#[track_caller]`, so a mismatch panic reports the program's
     binding call, not a line of the generated face. The helper
     `mismatch_message` in `crates/ridl-backend-rust/tests/interaction_face.rs`
     pins it: each mismatch test runs it, and it asserts that the panic's file
     is the test file.
   - **The comparison.** `CatalogRef` equality: the unit name and the catalog
     hash ([ADR-0014](ADR-0014-ir-encodings.md) decision 15) must both be equal.
   - **A mismatch panics.** The panic message names the interface, the catalog
     the face was generated from and the catalog the port is attached to. A
     program that must not panic makes the same comparison itself before it
     binds — `port.catalog() == <Iface as Interface>::CATALOG`, where `Iface` is
     the interface's generated descriptor type — and handles the mismatch its
     own way.
   - **Why a panic, and not a `Result`.** `Bind::new` returns `Self`
     ([ADR-0021](ADR-0021-ridl-rt-0.1-api-and-release.md) decision 19). A
     fallible `new` is a breaking `ridl-rt` change, a 0.x minor release under
     ADR-0021 decision 10, which changes every call site and breaks the
     one-expression `blocking::Client::new(port).with_timeout(t)` that decision
     7 keeps. A mismatch is a defect in how the program was put together — the
     face was generated from one version of a package and the runtime serves
     another — not a condition a running program meets and recovers from; the
     fix is to regenerate one side or to configure the runtime with the other
     catalog. The Rust convention for a broken precondition that the caller
     controls is a panic, and the comparison a program can make first gives it
     the non-panicking path without a second constructor. `serve` panics for the
     same reason, although it could report an error through its future:
     `ServeError` has no variant for a mismatch, and adding one needs a
     `ridl-rt` release that every emitted manifest's caret requirement must then
     name.
   - **What it breaks.** A program whose runtime is attached to a catalog other
     than the one its face was generated from, which until this decision read
     and wrote another interface's slots with no error, now panics at the
     binding. `examples/cabin` and the round trips in
     `crates/ridl-backend-rust/tests/interaction_face.rs` built their runtimes
     over an all-zero `CatalogHash` and take the generated `CATALOG` instead.
     The backend change is `feat(ridl-backend-rust)!`. No `ridl-rt` item
     changes.
   - **What it costs if wrong.** A fallible binding is the breaking `ridl-rt`
     change above, made later instead of now, plus the removal of the panic.

   The permanent tests are in `tests/interaction_face.rs`: a `Client`, a
   blocking `Client`, a `Publisher` and `serve`, each over a runtime attached to
   a catalog whose hash differs from the face's, panic; and each over a runtime
   attached to the face's own `CATALOG` binds and completes its round trip.
   `tests/face_generation.rs` pins the comparison in the emitted `Bind::new` and
   `serve`. Traces: driftsys/ridl#381 (the story), driftsys/ridl#448 (the
   unemitted check).

## Alternatives considered

| Alternative                                                                                            | Why not                                                                                                                                                                                                                                                                                                 |
| ------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Silently drop a clause the translator cannot express                                                   | Generates a provider that accepts arguments its own contract forbids — a worse failure than refusing to generate. See decision 1.                                                                                                                                                                       |
| Wait for E5.1's expression-tree translator before generating any clause body                           | Blocks the whole MVP on an unscheduled story; the design's settlement rows for `PreconditionFailed`/`ContractBroken` would stay unreachable in the interim.                                                                                                                                             |
| Fold the face's items into `generate` itself                                                           | Breaks `corpus_entries_compile_to_reviewed_snapshots` (the translator refuses clauses the corpus already carries) and `veh_cluster_generated_rust_compiles_with_rustc` (which compiles `generate`'s output with no `--extern`). See decision 2.                                                         |
| Take the `--extern ridl_rt` flag in the pipeline proof now, ahead of Epic 10 Task 3                    | Pre-empts an in-flight lane's own task and removes the detector that task's proof exists to provide.                                                                                                                                                                                                    |
| A `Provider` method takes its argument by value, as the M1 design's example showed                     | Does not compile today, because `dispatch` reads the argument again after the provider returns and the generated payload types are neither `Copy` nor `Clone`; once the derive set lands it compiles only at the cost of a copy or a clone per query call. See decision 3 and its 2026-09-20 amendment. |
| Map a client-side `require` failure into `CallError`, reusing the settlement vocabulary                | Invents a conversion no port performs; `SendError` is what `Caller` itself already returns and already carries `Contract`. See decision 4.                                                                                                                                                              |
| A stateless face, every generated method taking the port as an argument                                | Removes the borrow, but adds a parameter to every generated method and leaves nowhere for the once-at-construction catalog check of ADR-0021 decision 3. See decision 5.                                                                                                                                |
| Keep `Client<'a, P>`, and ask every runtime to hand out short-lived ports                              | Moves the cost into every runtime rather than removing it, and still admits no owned handle and no wrapper. See decision 5.                                                                                                                                                                             |
| `Correlation<K>` in `ridl-rt`, typed by a marker `K`                                                   | Types the port, which contradicts the rule that a port carries identity and bytes and never a payload type, and makes every runtime carry a type parameter it never reads. See decision 4's amendment.                                                                                                  |
| Keep the poll face public beside the async client (2026-09-26)                                         | Two public ways to make one call, and every application still able to write the wait loop the clients exist to remove. See decision 6.                                                                                                                                                                  |
| `async fn` for a client call (2026-09-26)                                                              | Sends on the first poll, not when called; is opaque, so a `no_std` frame loop cannot store it without allocation; and makes the future's size a compiler artifact. See decision 6 and note F-4.                                                                                                         |
| `impl Future` in return position (2026-09-26)                                                          | Cannot be named, so cannot be stored in a frame loop's state, and the blocking client cannot ask it whether the call was sent after `block_on` gives up. See decision 6 and note F-10.                                                                                                                  |
| A `deadline` parameter on every blocking call (2026-09-26)                                             | Makes the two clients' signatures differ in more than the future; an absolute instant is computed from a duration by every caller anyway. See decision 6 and note F-11.                                                                                                                                 |
| `serve` resolving to `Ok(())` when the runtime detaches (2026-09-26)                                   | Hides the failure `dispatch` already hid, which is driftsys/ridl#485 item 2. See decision 6 and note F-7.                                                                                                                                                                                               |
| A fallible `Bind::new`, returning `Result<Self, CatalogMismatch>` (2026-10-04)                         | A breaking `ridl-rt` change and a 0.x minor release, a change at every call site, and the end of `blocking::Client::new(port).with_timeout(t)` as one expression, for a defect the program fixes by regenerating, not by recovering at run time. See decision 8.                                        |
| No check, or a `debug_assert!` only (2026-10-04)                                                       | Leaves a release build reading and writing another interface's slots with no error, which is the defect ADR-0021 decision 3 exists to prevent. See decision 8.                                                                                                                                          |
| The loopback reads the bound of a sent call from a table of members, with no trait change (2026-12-09) | Every loopback test of the timeout path has to register its members first, and `Loopback` gets a second source of timing beside the descriptor of a `Node`.                                                                                                                                             |
| A `Caller` method that tells the face whether the port settles expired calls (2026-12-09)              | The face keeps two modes, and the fault stays for every port that does not opt in.                                                                                                                                                                                                                      |
| `Caller::expire_at` with no default body (2026-12-09)                                                  | `Caller` is in the frozen `runtime-crates` surface (ADR-0029), so a required method breaks every implementer. A provided method does not.                                                                                                                                                               |

## Consequences

- Positive: `generate`'s contract is untouched by this story — every existing
  consumer of `ridl --emit rust` and every corpus proof keeps behaving exactly
  as before E11.13, because the face's code is reachable only through
  `generate_face`. **(2026-09-21: `generate`'s contract is still untouched, but
  the face is no longer reachable only through `generate_face` — E11.14 added
  `generate_pipeline` and pointed the CLI at it. See the consequence note on
  decision 2.)**
- Positive: the entry-point split repeats a pattern the backend workspace
  already has one instance of (ADR-0017 decision 1), rather than inventing a
  second shape for the same problem.
- Positive: a `require`/`ensure` clause that cannot be translated fails loud, at
  generation time, with the clause's own source text in the message — never
  silently as a missing precondition check in the compiled face.
- Negative: `generate_face_with` refuses a package when a clause that a
  generated method evaluates is unsupported.
- Negative: `ridl --emit rust` does not emit the face, so nothing outside this
  backend's own test tree can generate one yet. This is deliberate (ADR-0018
  decision 15) and is expected to be revisited once Epic 10 Task 3 lands the
  `--extern ridl_rt` proof `generate`'s own tests currently withhold.
  **(2026-09-21: closed. E11.14 made `ridl build --emit rust` emit the face, and
  `crates/ridlc/tests/cabin_example.rs` compiles and runs a consumer against the
  emitted crate. This bullet records the cost as it stood, not a live limit.)**
- Positive — added 2026-09-20: once these amendments land, a face can be built
  over an owned handle, a borrowed port or any wrapper that forwards the port
  traits, rather than only over a mutable borrow of a runtime's own value
  (decision 5); and a correlation cannot be passed to a method of the other
  kind, so generated code can no longer call `ack` with a query correlation
  (decision 4's amendment).
- Negative — added 2026-09-20: both amendments change the emitted face, so every
  consumer written against the E11.13 shape is edited once. The MVP is
  in-process and its only consumers are this backend's own tests and the
  checked-in fixture, which is why the change is taken now rather than after the
  first runtime is built against it. That runtime was story E11.9 when this was
  written and is story E11.15 since the split of 2026-09-20 (driftsys/ridl#445).
- Neutral: decisions 3 and 4 are signature choices with no behavioural
  alternative once decision 1's translator and decision 2's clause-holding
  `dispatch` are fixed; they are recorded here because the M1 design's example
  code suggested a signature that does not compile, and a future reader should
  not rediscover that by trying it.

- Positive — added 2026-09-26: an application awaits a call and gets its
  outcome, with one `?`, on `no_std` and with a blocking variant that cannot
  diverge from the async one; a frame loop keeps the non-blocking behaviour of
  the poll face by polling a stored future once per frame with a no-op waker;
  and a handler failure ends `serve` with its cause (decision 6).
- Negative — added 2026-09-26: the first half of E11.21 breaks every consumer of
  the public poll face, which is `examples/cabin/consumer` and this backend's
  own tests; the second half makes the generated crate's `std` feature forward
  to `ridl-rt/std`; and a `Client` over an interface with a call requires
  `Clock` and `Wakeable` of its port, so a role handle for `Caller` alone no
  longer builds one — `ridl-loopback`'s `CallerHandle` gains both roles in stage
  F3.
- Neutral — added 2026-09-30: the names the face spells from a member through
  `camel_case` — the descriptor `<Interface><Member>` at package scope, and in
  the face module the `<Member>Call`, `<Member>Phase` and `<Member>Correlation`
  types and the `Event` variant — are claimed by the Rust backend's claim tables
  (the
  [generated-name collision design](../technotes/rust-backend-name-collisions.md),
  stage (c)). Two members whose `camel_case` agrees, such as `XY` and `x_y`,
  emitted two items of one name (E0428, driftsys/ridl#455); `ridl build` now
  refuses the package with a message that names the generated name and both
  members. An interface whose face is skipped under decision 2's consequence
  note claims nothing, so such a pair in it is refused only when its face is
  emitted. Decision 7's rule for a member against a fixed name of the face is
  unchanged: nothing is refused and nothing is renamed.

## References

- [ADR-0018](ADR-0018-runtime-core-and-generated-surface.md) decision 15 — the
  face as the runtime layer's phase 2, and its place after the frame
  specification and the transport
- [ADR-0017](ADR-0017-proto3-projection-rules.md) decision 1 — the
  `generate_with`/`generate` precedent this record's decision 2 follows
- [ADR-0020](ADR-0020-third-encoding-runtime-layering-and-plugin-system.md)
  decisions 1, 5, 6 and 7 — the closed encoding set, the crate's module list,
  the runtime layering, and the later `CodegenRequest`/`CodegenResponse` entry
  point decision 2 is the less-committed choice against
- [ADR-0021](ADR-0021-ridl-rt-0.1-api-and-release.md) — the `ridl-rt` API this
  face's generated code calls: `Payload`, the ports, `SendError`, `CallError`;
  decision 3 is the catalog check decision 5 keeps in the constructor, and
  decision 11 is the forwarding impls decision 5 depends on for the borrowed
  case
- driftsys/ridl#429 — the face-and-port ergonomics note, and the disposition
  that ratifies D-1 and D-4 as the 2026-09-20 amendment
- [the interaction-face design record](../design/interaction-face.md) — the
  as-built architecture these decisions produced
- [`2026-09-16-interaction-face-v0-design.md`](../archive/2026-09-16-interaction-face-v0-design.md)
  §6 — the example signatures decisions 3 and 4 supersede or close a gap in
- [`2026-09-17-interaction-face-v0-plan.md`](../archive/2026-09-17-interaction-face-v0-plan.md)
  — "Settled M2 decisions", the execution record these decisions were first
  written into
- `crates/ridl-backend-rust/src/clauses.rs`, `src/face.rs`, `src/lib.rs` — the
  translator, the face, and the two entry points as built
- `crates/ridlc` tests `corpus_entries_compile_to_reviewed_snapshots` and
  `veh_cluster_generated_rust_compiles_with_rustc` — the two tests decision 2's
  reasoning cites. The second compiles `generate`'s output through the shared
  `rustc_accepts` helper, which passes no `--extern` flag
- [ADR-0021](ADR-0021-ridl-rt-0.1-api-and-release.md) decisions 13 to 18 (its
  2026-09-26 amendment) — `Wakeable` and `Interest`, `Transport::Busy`, the
  `correlate` module, `ClientError` and `ProviderError`, the helpers, and the
  release decision 6 is built over
- [`2026-09-25-async-face-design.md`](../archive/2026-09-25-async-face-design.md)
  — lane F's design note, F-1 to F-15, and the disposition that ratifies
  decision 6 and the 2026-09-26 amendment of decision 4
- driftsys/ridl#485 — the two call-shape findings decision 6 closes;
  driftsys/ridl#509 — the amendments issue
- [`2026-09-28-face-fixed-methods-traits-design.md`](../archive/2026-09-28-face-fixed-methods-traits-design.md)
  — the design note behind decision 7: the inventory of every generated item
  (§2), the resolution facts and their compile experiments (§4, appendix), the
  alternatives (§7) and the maintainer's confirmed choices (§8);
  driftsys/ridl#580 and driftsys/ridl#570 — the change and its origin;
  [ADR-0016](ADR-0016-schema-projection-and-the-name-transform.md) decisions 1
  and 4 — the name transform and the namespaces RIDL-149 checks;
  [ADR-0021](ADR-0021-ridl-rt-0.1-api-and-release.md) decision 19 — the
  `ridl_rt::face` module and the 0.4.0 release
- driftsys/ridl#381 — story E16.5, which emits the catalog check of decision 8;
  driftsys/ridl#448 — the record that the check was not emitted;
  [ADR-0014](ADR-0014-ir-encodings.md) decision 15 — the catalog hash the check
  compares

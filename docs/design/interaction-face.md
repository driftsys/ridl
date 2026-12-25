# The generated interaction face

The Rust backend's generated face over `ridl-rt`: per interface, an async
`Client`, a `Publisher`, a `Provider` trait, `serve`, and a `blocking` module
holding the supported blocking client methods and blocking `serve`. An interface
with only upload commands or upload queries with plain replies has blocking
`serve` and no blocking `Client`. A duplex query adds neither blocking form. The
first form of it was an in-process-only MVP, ahead of the frame specification
and the transport, so the team had a face to write against; ADR-0018 decision 15
restores the face as the runtime layer's "phase 2". `ridl build --emit rust`
then emitted it, and the call surface was reshaped: the poll face the MVP made
public — a send that returns a correlation, a poll per outcome, a one-pass
`dispatch` — became internal, and the two clients and `serve` took its place.
This is the architecture as built. The generation decisions that bind future
work on it are [ADR-0023](../decisions/ADR-0023-interaction-face-generation.md),
whose decision 6 records the call surface, and the reasoning behind that surface
is the archived design note
[`2026-09-25-async-face-design.md`](../archive/2026-09-25-async-face-design.md),
cited below by decision number (F-1 to F-15). Read this record together with
[the `ridl-rt` design record](ridl-rt.md), which the face binds against, and the
[ridl language reference](../specification/ridl-language-reference.md) §6 and §7
(command and query), which the settlement table implements.

## Scope and the two entry points

`crates/ridl-backend-rust` holds the face in three modules and one public
function beside the domain-type emission:

- `src/descriptors.rs` — one `ridl_rt::contract::Interface` implementation per
  interface shape (a declared interface or a service's inline shape, which the
  service's declared name names), one `Interaction` implementation per member,
  and the generated buffer-size constants.
- `src/face.rs`, with its submodules under `src/face/` — `Client`, `Publisher`,
  `Provider` and the `Event` enum in `face.rs`; the named futures in
  `futures.rs`; the internal poll face in `poll.rs`; the internal one-pass step
  in `dispatch.rs`; `serve` and its future in `serve.rs`; and the `blocking`
  module in `blocking.rs`; parameter-stream commands and shared caller state in
  `upload.rs`; and upload queries and duplex drivers in `upload_query.rs`.
- `src/clauses.rs` — the contract-clause translator. Only `src/descriptors.rs`
  calls it, when it emits a `Command`'s or a `Query`'s `require` and `ensure`
  bodies. `src/face/dispatch.rs` names those generated methods from the step it
  writes, but does not translate a clause itself.

`generate(package)` emits the domain types only, naming no port.
`generate_face_with(package, encodings)` is a companion entry point that emits
what `generate` emits, plus the codec, the descriptor and the face items when
`encodings` names a codec. It is the only caller of the clause translator
besides `generate_pipeline`, and the two are the only entry points whose output
names `::ridl_rt::port`. `ridl build --emit rust` calls `generate_pipeline`,
which, when `encodings` names a codec, walks interfaces one at a time and emits
the face of each it can carry; the "The face is emitted by `ridl build`" section
below is the record. Why a companion entry point rather than folding the face
into `generate` is
[ADR-0023](../decisions/ADR-0023-interaction-face-generation.md) decision 2.

`generate_face_with` refuses an interface shape whose face it cannot carry,
where `generate_pipeline` skips it with a `__RIDL_NO_FACE_<NAME>` note. The
refusal covers a service's inline shape as it covers a declared interface: a
package whose inline shape holds a call the face cannot carry is refused by
`generate_face_with`, and the pipeline emits the note.

## The descriptors

An `internal` interface's descriptors are `pub(crate)` (see "The consumer
face"). For each interface shape reached through `Package::shapes()`, the
emitter writes:

- a unit struct with an `Interface` impl carrying `CATALOG`, `NUMBER`,
  `PROVISIONAL`, `NAME` and `MEMBERS`, and `NESTED` for an interface that has a
  nested member (see "Nested members" below), and one `Sizes<E>` impl per
  encoding the package carries, the interface's size table in that encoding,
  whose `MAX_BUFFER_SIZE` and `EVENT_SOURCE_BUFFER_SIZE` items size the claim
  buffer and the next-event buffer;
- a unit struct per interaction with an `Interaction` impl (`type Iface`,
  `const MEMBER`, `const ROW`) and the kind's trait — `Signal`, `Event`,
  `Command`, `Query` or `Fixed`;
- a unit struct per nested member, named like a member descriptor, with a
  `NestedMember` impl (see "Nested members" below).

**An inline service body gets the same items, named by the service's declared
name.** For `service HvacCabin { signal cabinTemp : … }` the descriptor is
`HvacCabin`, the member descriptor is `HvacCabinCabinTemp` and the face module
is `hvac_cabin`. `Interface::NAME` is the declared name, not the global name
that the shape's `identity` carries. The descriptor, the member descriptors and
the face module are claimed in the name-collision tables like those of a named
interface, with sources that say "service `HvacCabin`". The face module's
documentation is read from the model's `Service`, because the inline `Interface`
carries none. A shape whose face cannot be emitted gets the note
`__RIDL_NO_FACE_<Declared>`, as a named interface does.

**The interface number is the IR's own, never invented.** The example package
carries no `interfaces.lock`, so `Interface::NUMBER` and
`Interface::PROVISIONAL` come straight from the IR's provisional assignment
(`Interface.number`, `Interface.provisional`, added by the lock design's L4).

**The table's two buffer sizes are computed, not counted.** `MAX_BUFFER_SIZE` is
the maximum over every argument and reply `<T as Payload<E>>::MAX_SIZE` the
interface's calls use, in the table's own encoding `E` — arguments alone would
under-size the claim buffer whenever a query's reply is larger than its
argument, because a reply is encoded into the same buffer.
`EVENT_SOURCE_BUFFER_SIZE` is the maximum over event payload sizes only, because
`EventSource::next`'s payload type is not known until the occurrence's ordinal
is read. Both are emitted as a const-evaluable block (a `while` loop over an
array), not as a folded literal, so the maximum is computed by the same code a
consumer compiles, not precomputed and trusted by the emitter.

The face holds no array whose length it computes. A site that knows the payload
type holds that payload's own buffer in the encoding of its port,
`<T as Payload<P::Encoding>>::BUFFER`: a signal read, a publisher's send, a call
argument and a reply. The two sites that read before they know the type hold a
buffer of the table: the server's claim buffer is
`<Iface as Sizes<P::Encoding>>::CLAIM_BUFFER` and the next-event buffer is
`EVENT_BUFFER`. The const-evaluable rule applies to the table's items; the
descriptor has no inherent constant of either name.

**The catalog hash, and one placeholder until its replacing story lands:**

- `CATALOG.hash` is the computed catalog hash, copied from the codegen model's
  `Catalog.hash` (`crates/ridl-backend-rust/src/descriptors.rs`): SHA-256 over
  the protobuf binary of a reduced unit — the unit's interfaces, their numbers
  and the types they reach ([ADR-0014](../decisions/ADR-0014-ir-encodings.md)
  decision 15). The catalog hash (driftsys/ridl#378) replaced the
  `CatalogHash([0u8; 32])` placeholder the emitter wrote before it. Since
  driftsys/ridl#381 the generated `Bind::new` and `serve` compare the port's
  catalog with `CATALOG`, name and hash (see "The catalog check" below).
- **The sizes are a table per encoding, not a field of `PayloadInfo`.**
  `PayloadInfo` holds the payload's `type_name` alone. The interface's
  `Sizes<FlatBuffers>` implementation holds one `RESERVATIONS` row per member,
  in member order, each a `u64` computed by a const-evaluable expression from
  the payloads' `<T as Payload<FlatBuffers>>::MAX_SIZE`, which the codec emitter
  writes from the codegen model's bound, so the table recomputes nothing. A
  declared payload whose FlatBuffers projection has no bound makes the backend
  refuse to generate, and an induced tuple with none skips its interface and its
  table (rule 2), rather than leaving a missing value, so a `Sizes<FlatBuffers>`
  table has no `None` and no reading of one. The proto3 table is
  `Sizes<Proto3>`, emitted beside it when `encodings` names `proto3` and built
  from `<T as Payload<Proto3>>::MAX_SIZE` in the same way. A proto3 payload with
  no finite bound is refused or skipped the same way, so a `Sizes<Proto3>` table
  has no `None` either ([the proto3 codec record](proto3-codec.md)). The
  `Sizes<Podbuf>` table is emitted beside them when `encodings` names `podbuf`
  and is built from `<T as Payload<Podbuf>>::MAX_SIZE` in the same way; a
  payload with no finite podbuf bound is refused or skipped the same way, so
  that table has no `None` either ([the podbuf codec record](podbuf-codec.md)).
  The face reads buffers from `<T as Payload<P::Encoding>>::BUFFER`, in the
  encoding of its port `P`, and from the `CLAIM_BUFFER` and `EVENT_BUFFER` of
  `Sizes<P::Encoding>`; `reservation::<X, E>()` and `table_budget::<I, E>()` in
  `ridl_rt::contract` serve a runtime that sizes a store.

## The contract-clause translator

The IR carries a `require`/`ensure` clause only as canonical ridl source text
(`Contract.source`, e.g. `"window > 0"`), not as an expression tree;
driftsys/ridl#704 tracks adding the tree. `src/clauses.rs` is a narrow, total
translator built to make the two clause-driven settlement rows real without
pre-empting the tree:

- **Accepted form:** `<subject> <comparison> <numeric literal>`, where
  `<subject>` is the interaction's single non-stream parameter (or `result` on a
  query's `ensure`) and `<comparison>` is one of `< <= > >= == !=`. The
  subject's named type must be an integer- or float-backed scalar.
- It emits `args.0 <op> <literal>` for a parameter and `reply.0 <op> <literal>`
  for `result`. A scalar declared in another package is read with `args.get()`
  and `reply.get()` instead, because the tuple field is private to the declaring
  module; this needs the declaring package handed to the backend, as
  `ridl build` does, and without it the clause is refused with that cause.
  Several clauses of one kind conjoin with `&&`. Float literals are rounded at
  generation to preserve exact rational comparisons. Comparisons using `==` or
  `!=` with an inexact literal are refused, as are literals outside the finite
  binary64 range. The book's
  [contract clause translation](../book/generated-code.md#contract-clause-translation)
  states the rounding and refusal rules. The codegen model retains the exact
  literal text.
- **Every other clause form is refused with a `GenerateError`**, never dropped
  and never silently emitted as `Ok(())`. A dropped clause would generate a
  provider that accepts arguments its own contract forbids.
- A command or query declaring no clause of a kind emits `Ok(())`.
- The translator excludes stream parameters when selecting the single parameter
  subject and preserves its index in the declared parameter list. An upload
  command or query can therefore require a comparison on its one ordinary
  argument, whether the stream is declared first or last. A clause naming the
  stream, or a parameter clause on a call with two ordinary parameters, is
  refused. An `ensure` on an upload query with a named numeric scalar reply is
  translated and enforced.

Why the translator refuses rather than widens, and why it lives behind
`generate_face_with` rather than `generate`, is
[ADR-0023](../decisions/ADR-0023-interaction-face-generation.md) decision 1.

## The consumer face

An `internal` interface has no face. A face is public API whose signatures name
the interface's payload types, and those types may be `pub(crate)` under an
`internal` interface, so a public face could name private types (E0446). The
emitter writes the interface's descriptors (see "The descriptors") with the same
visibility, `pub(crate)` and `#[allow(dead_code)]`, because their trait impls
name the same types. This emitter rule does not change how the catalog hash is
computed. Making an interface `internal` does change the catalog hash, and so
the `CATALOG` of every interface of the unit, because visibility is part of what
is hashed ([ADR-0014](../decisions/ADR-0014-ir-encodings.md) decision 15; the
reduced unit in `crates/ridl-ir/src/catalog_hash.rs` keeps each interface's
visibility); every other `impl` block of the output stays equal, as
`making_an_interface_internal_changes_only_the_catalog_hash` in
`crates/ridl-backend-rust/tests/face_compile.rs` pins. When an internal
interface's descriptors are refused, nothing else is refused: the rest of the
package is emitted and unaffected, as for a skipped face (rule 2 of
[the design rules](#the-face-is-emitted-by-ridl-build-2026-09-21)). Its skip
note cites this section rather than rule 2, because an internal interface has no
face to skip. The rule is stated here once: the book's
[generated code](../book/generated-code.md) chapter and
[the CLI reference](../book/cli-reference.md) link to it.

The request of a call is always a named type: the single declared named
parameter, or the argument struct the lowering induces for every other parameter
list, zero parameters included; a tuple reply and a query with no return type
induce a reply struct. The rule is held by
[ADR-0023](../decisions/ADR-0023-interaction-face-generation.md) (amendment of
2026-10-13) and the names by
[ADR-0016](../decisions/ADR-0016-schema-projection-and-the-name-transform.md).
`descriptors::single_param_type`, `query_param_type` and `query_reply_type` are
the one place the backend asks what a call sends. They read the name the
lowering wrote, and the backend never builds one. A fallible `T | E` reply and
an untyped position are still refused (driftsys/ridl#943). A call with a stream
gets its descriptor, whose row lists its streams, and the supported forms get
the methods listed under [Stream forms](#stream-forms). A call with two or more
stream parameters stays outside the face (driftsys/ridl#1224); its descriptors
are still emitted. An upload query with a byte or text reply stream is also
outside the face. An induced payload with no finite bound in an encoding
`encodings` names is also refused before its descriptor is accepted, because
that encoding's codec cannot implement `Payload<E>` for it: under `flatbuffers`,
a tuple whose FlatBuffers root has no finite bound; under `proto3`, a tuple
whose proto3 size state is not bounded — no finite bound, a bound that does not
fit, or a member proto3 cannot represent — with the refusal naming the tuple and
the sizer's cause. The pipeline skips that interface with the same refusal
marker, leaving the package's domain types and its other interfaces unaffected
(`tests/induced_call_refusals.rs`).

`src/face.rs` emits, per interface shape that is not `internal` and has at least
one member the face covers, one `pub mod`. A declared interface's module is
named after the interface; an inline shape's module is named after the service's
declared name.

`Bind::new` registers `payload::check::<T, P::Encoding>` through
`SignalReader::check_with` once per signal, before storing the port (before
wrapping it in a `RefCell` when uploads need one). An interface without signals
emits no registration. The runtime's [check contract](ridl-rt.md#the-ports)
keeps the last good value. A signal read uses the init value when `Init` or
`Invalid(_)` carries zero bytes and preserves the runtime's provenance. Other
bytes are verified before decoding; a runtime that returns bytes that fail
verification still gets the init value under `Invalid(Detected(_))`.

Its consumer side is:

- **`Client<P: ...>`** — one read method per signal, returning
  `Result<Sample<T>, ReadError>` at once; a `subscribe_<event>` per event and
  one `next_event` per interface, returning the `NextEvent` future; and one
  method per command and per query, returning that call's own named future,
  paired with a sink when the call has a stream parameter. The reads and the
  calls are inherent methods; `new` is `ridl_rt::face::Bind`'s, `next_event` is
  `ridl_rt::face::Events`'s, and `subscribe_<event>` is a method of the module's
  generated `Subscribe` trait (the paragraph "The fixed methods are trait
  methods" below). The trait bounds on `P` are `Encoded`, which every
  interaction of the interface needs because every interaction encodes, and then
  the bounds computed from the interface's interaction kinds and no others:
  `SignalReader` when it declares a signal, `EventSource` when it declares an
  event, `Caller` and `Clock` when it declares a command or a query (`Clock` for
  the call's deadline), `Wakeable` when it declares an event, a command or a
  query (for the wait), and `StreamCaller` when it declares any stream member
  the face carries or nests a member whose interface has one. Each impl of
  `Client<P>` also carries the generated `where` clause of the section "The
  encoding and the ports" below. This is RA-19: a `Client` never carries a bound
  its own interface does not need. It is proven, not merely asserted, by
  `ra19_a_minimal_signal_only_port_constructs_the_signal_only_client` in
  `tests/interaction_face.rs`, which constructs the fixture's signal-only `Horn`
  interface's `Client` with a port implementing only `SignalReader`, `Attached`
  and `Encoded` — a bound the emitter should not have added would fail this to
  compile — and the three other bound sets are pinned by
  `tests/face_generation.rs`. (The converse — that a bound the interface does
  need is never missing — is not separately proven: under-bounding cannot
  compile at all.)
- **`Event`** — one enum per interface that declares an event, with one variant
  per event carrying `Occurrence<T>`, which `next_event` routes into by ordinal.
  `Occurrence<T>` derives `Debug`, `Clone`, `Copy`, `PartialEq` and `Eq`, each
  under the matching bound on `T`, so the enum emits each trait on its own
  condition rather than all or none: `Debug`, `Clone` and `PartialEq` always,
  because every generated payload type derives all three unconditionally; `Copy`
  when every payload it carries is `Copy`; `Eq` when every payload it carries is
  `Eq`. The conditions are the derive eligibility the generated payload types
  already follow (`src/derives.rs`), read for the payload types rather than
  restated. A payload that is `Clone` but not `Copy` therefore keeps the enum's
  `Clone`, `PartialEq` and `Eq`, and loses only `Copy`. The enum is **not**
  `#[non_exhaustive]`: that attribute protects a consumer who upgrades a
  dependency without recompiling against the new source, and the generated crate
  is regenerated with its consumer, so a new event arrives with a recompile and
  the exhaustive `match` failing is the signal that there is one to handle.
  Marking it `#[non_exhaustive]` would replace that signal with a wildcard arm
  that drops the new event. `ridl diff` calls adding an event a compatible
  evolution of the interface, which is a statement about the wire and not about
  a generated Rust `match` (driftsys/ridl#486).
- **One future type per command and per query, `<Name>Call<'a, P>`**, and
  **`NextEvent<'a, P>`** when the interface declares an event.
- **For a query whose reply is a stream of named elements, `<Name>Call<'a, P>`
  resolves to `<Name>Stream<'a, P>`.** The method sends the call; the future
  resolves `Ok(stream)` on the first element or the end, and `Err(e)` when the
  port reports a failure of the call before any element: the provider's failure,
  or `Err(Timeout)` when the port decides that the call expired (the port owns
  that outcome, as the paragraph on the call future below states). The stream
  holds the first chunk, so the first `poll_next` returns it. `poll_next` is the
  pull API and needs only `core`; `async fn next` awaits it with
  `core::future::poll_fn` and is emitted outside `cfg(feature = "std")`. Both
  register the waker under `Interest::Stream`, and the stream allocates nothing:
  the buffer for one element is inline. An element that fails its check refuses
  the stream with `Contract::InvalidValue`, and a chunk that is no well-formed
  element, or longer than any legal one, refuses it with `Transport::Corrupt`. A
  refusal aborts the stream, which the provider reads from its next push, and
  the call is kept until the stream is dropped; a chunk the consumer refuses
  before any element resolves the call `Ok(stream)`, and the stream yields the
  error on its first poll. After the end or an error every later `poll_next` is
  `Ready(None)`. Dropping the stream forgets the call once, which interrupts a
  stream that has not ended. There is no `blocking` method for a stream.
  `tests/stream_face.rs` tests these paths over `ridl-loopback`. The veh-cluster
  corpus carries the form in `FaultLog`, and
  `crates/ridlc/tests/veh_cluster_stream.rs` reads 64 of its elements, about 67
  KB in FlatBuffers, which is more than one call of the interface may carry.
- **`blocking::Client<P>`**, under the emitted crate's `std` feature — the
  section "The blocking module" below.
- **`prelude`** — the module a consumer glob-imports,
  `use <crate>::<iface>::prelude::*;`, for each interface whose face it uses
  (rustc reports a prelude as an unused import when the other imported preludes
  already bring every item it would add): it re-exports by name the
  `ridl_rt::face` traits the module's types implement (`Bind`; `Events` with an
  event; `Publish` with a signal of its own or of a nested member; `Timeout`
  under `cfg(feature = "std")` where the `blocking` module is emitted), except
  the marker traits `Face`, `ProviderFace` and `ConsumerFace`, which are
  reachable only by their paths and carry no method, and the module's own
  `Subscribe` and `Invalidate` as `_`, so two interfaces' preludes share one
  scope without conflict.

**A face holds its port by value and has no lifetime parameter.** `Client<P>`
and `Publisher<W>` hold `P` and `W`, and `new` takes the port by value. A
borrowed port still works — `Client::new(&mut port)` infers `P` as `&mut Port`
(with the prelude in scope, since `new` is `Bind`'s), under the forwarding impls
of [ADR-0021](../decisions/ADR-0021-ridl-rt-0.1-api-and-release.md) decision 11
— and so does an owned handle, a `Clone` handle, or any wrapper that forwards
the port traits. A face built over a borrow holds that borrow for as long as the
face lives, and a call's future holds the client's port for as long as the
future lives; so the provider side runs over a handler handle taken from the
runtime before the client is built, which is what the round-trip tests do. A
program that holds its faces for its whole run gives each face an aggregate of
its own from `Loopback::attach` instead, and takes the handler from
`Loopback::handler`, which is what `examples/cabin/consumer` does
(driftsys/ridl#488). The constructor is where the catalog check of
[ADR-0021](../decisions/ADR-0021-ridl-rt-0.1-api-and-release.md) decision 3 is
made: `Bind::new` compares the port's catalog with the interface's `CATALOG`
before it stores the port, and panics on a mismatch (see "The catalog check"
below). This supersedes the M1 design's `Client<'a, P>` and `Publisher<'a, W>`;
[ADR-0023](../decisions/ADR-0023-interaction-face-generation.md) decision 5
records it.

**A command and a query return a named future.**
`set_level(&mut self, level: Level) -> SetLevelCall<'_, P>` and
`average(&mut self, window: Window) -> AverageCall<'_, P>`, with the future
bound on `P: Caller + Clock + Wakeable`, `Output = Result<(), ClientError>` for
the command and `Result<Average, ClientError>` for the query. `ClientError` is
`ridl-rt`'s (F-1): `Send(SendError)` when nothing was sent, `Call(CallError)`
for the outcome the provider or the transport settled, `Read(ReadError)` when
the reply could not be read. The call is sent when the method runs, not when the
future is first polled (F-4). The future holds `&'a mut P`, its phase —
`Unsent(arg)` while the port answers `SendError::Busy`, `Waiting(c)`,
`Failed(SendError)` for a `require` failure or a send failure other than `Busy`,
which the first poll reports, and `Done` — and the deadline,
`Option<Timestamp>`, computed as the port's `now` plus `Member::call_deadline()`
when the method runs (F-2); a member with no `max` has no deadline. Every poll
registers its phase's interest — `Interest::Slot` in `Unsent`,
`Interest::Outcome(c)` in `Waiting` — then reads the port once, then returns
(F-5).

**The deadline of a call has two owners, one for each phase.** The future owns
the deadline of the unsent phase: while the port answers `SendError::Busy`, a
poll that finds `now > deadline` resolves to
`Err(ClientError::Send(SendError::Busy))`, and nothing was sent. Once the call
is sent, the future calls `Caller::expire_at(correlation, deadline)` once, with
the same deadline, so the deadline still counts from the instant the method ran
even when the send waited for a slot, and the future resolves only to what the
port returns. A poll in `Waiting` registers its interest, reads the port once
and returns `Pending` when the port has no outcome: it does not read the clock,
does not forget the call, and does not produce `Undelivered` or `Timeout`. A
member with no `max` has no deadline, and the future does not call `expire_at`.
The port owns the expired outcome, `Transport::Undelivered` for a command and
`Transport::Timeout` for a query, and reports it when it decides that the call
is lost, which is never before the deadline and can be later, so an outcome that
the provider produced inside the bound and that is still on its way to the
caller is not replaced by the expired one. The contract of `expire_at` is stated
in [the `ridl-rt` design record](ridl-rt.md#the-ports), and a port that neither
implements it nor settles an expired call itself leaves a sent call without an
expired outcome. The deadline has passed when `now > deadline`, so a call at
exactly `max` is still within its bound, as `Freshness::of` counts an age equal
to `max` as fresh. Leaving `Waiting` inside `poll` forgets the call there, so
`Drop` forgets only a future that is still waiting, and a future that took its
outcome forgets nothing on drop. A resolved call future panics when it is polled
again. For a sent call this rule replaces what notes F-2 and F-3 of the async
face design said: that the future compares the clock with the deadline on every
poll, and that it forgets a sent call and resolves to the expired variant when
the deadline passes (driftsys/ridl#1514).

A `require` clause is evaluated before anything is sent, so a failure costs no
round trip and is `ClientError::Send(SendError::Contract(PreconditionFailed))`:
the `SendError` the internal send returns, carried up unchanged, with no
conversion between the two sides' vocabularies (F-12; ADR-0023 decision 4 as
amended).

**`next_event(&mut self) -> NextEvent<'_, P>`** (`ridl_rt::face::Events`, with
`Next<'a> = NextEvent<'a, P>`), with `P: EventSource + Wakeable` and
`Output = Result<Event, ReadError>`, registers `Interest::Event`, reads the
queue once, and returns; it has no deadline — an event has no response bound,
and its `max` is a time to live that a runtime applies inside
`EventSource::next`, as the loopback does — and no `Drop`, and it can be polled
again for the next occurrence. The interface number is checked before the
ordinal, for the reason `serve` checks it: a port is attached to a whole
catalog, ordinals restart at 1 in each interface, and an occurrence of a sibling
interface at the same ordinal would otherwise be decoded as this interface's
payload; such an occurrence is `Contract::UnknownInteraction`.

**The futures are named, `Unpin`, and store nothing they cannot forget.** A
named type is what a `no_std` frame loop needs: a value it can store in its own
state between frames, which `impl Future` cannot be without allocation, and one
the blocking client can ask whether the call was sent (F-10). The call futures
and `NextEvent` are `Unpin` by their fields — `&'a mut P`, the phase and the
deadline — and declare nothing; `Serve` declares it, because it holds the
handler by value. Nothing emitted uses `async` or `impl Trait` in return
position, so the emitted source compiles as edition 2021 at Rust 1.88, the first
cell of the codegen build matrix
([ADR-0021](../decisions/ADR-0021-ridl-rt-0.1-api-and-release.md) decision 10),
which `just compat-check` builds for the emitted cabin crate with the `std` cfg
on.

**The ridl-named argument is rebound to an emitter-owned name.** The call
method, its future's `poll` and the internal send rebind the argument to `__arg`
first, `dispatch` binds a claim's decoded argument as `__arg`, and the internal
send names its port parameter `__port`; the blocking methods' locals are
`__deadline` and `__call`, and the blocking module's deadline helper is the
function `__deadline_after`, because a parameter is bound under its own snake
case in the method body and would shadow a function of that name. A ridl
identifier cannot start with an underscore, so no parameter can be shadowed by,
or shadow, a local or a function the emitter owns. `dispatch`'s own parameters
and locals keep unprefixed names, and are safe because no ridl parameter name is
bound in its body. `tests/face_compile.rs` compiles an interface whose members
are named `port`, `deadline`, `deadlineAfter`, `this` and `cx`, and, for
`dispatch`, commands and queries whose parameter is named `claim`, `h`, `p`,
`buf`, `accepted` or `reply`, the names in `dispatch`'s body that collided
before driftsys/ridl#570.

**The fixed methods are trait methods, and the member methods are inherent
(ADR-0023 decision 7, driftsys/ridl#580).** Until 2026-09-28 a member whose
snake case was a fixed method name of the face was rustc E0592 in the emitted
crate, and `ridl check` accepted the source: `new` and `next_event` on both
clients, `with_timeout` and `set_timeout` on the blocking one, `new` and
`commit` on `Publisher`, and the derived names `subscribe_<event>` and
`invalidate_<signal>` against a member spelled that way. Rust gives one type one
inherent namespace and a trait its own, and a trait method stays reachable
through the trait's path; so the fixed methods are now methods of the four
traits of `ridl_rt::face` — `Bind::new` on all three faces, `Events::next_event`
on both clients, `Timeout::{with_timeout, set_timeout}` on the blocking client,
`Publish::commit` on `Publisher` — and the derived ones are methods of two
traits generated inside the interface module, `Subscribe` (both clients) and
`Invalidate` (`Publisher`), while every member method stays inherent. Each face
also implements `ridl_rt::face::Face`, a trait with no method whose `Interface`
type is the interface's descriptor type (`super::<Name>`, and
`super::super::<Name>` from the `blocking` module). A `Publisher` implements the
marker trait `ProviderFace`, and `Client` and `blocking::Client` implement the
marker trait `ConsumerFace`; both have `Face` as a supertrait and no method.
`Face` lets a component's `provide` and `require` check the component's role on
the interface, and the side marker lets them check the side of the face:
`provide` accepts only a `ProviderFace`, and `require` only a `ConsumerFace`.
The `prelude` module puts the traits of the fixed methods and the two derived
traits in scope, and not these three marker traits; the emitter's own calls into
the async client are written through the traits' paths
(`<super::Client<P> as ::ridl_rt::face::Bind>::new(port)`,
`::ridl_rt::face::Events::next_event(&mut self.inner)`,
`super::Subscribe::subscribe_<event>(&mut self.inner)`), so a member of that
name cannot capture them. On a real collision nothing is refused and nothing is
renamed: with a member named `new`, `Client::new(port)` is the member, because a
path call finds an inherent item first, and the consumer writes
`<Client<_> as Bind>::new(port)` or `let c: Client<_> = Bind::new(port)`. A dot
call follows Rust's method probe — the receiver by value, then by `&`, then by
`&mut`, an inherent method before a trait method at each step — and a member
takes `&self` (a signal read) or `&mut self`; `Bind::new` takes no receiver and
is reached by a path call, and every other trait method takes `&mut self` except
`Timeout::with_timeout`, which takes `self` by value. So the member keeps the
dot call for every fixed and derived method but `with_timeout`: with a member
named `commit`, `publisher.commit()` is the member and
`Publish::commit(&mut publisher)` the face's; with a member named `withTimeout`,
`client.with_timeout(x)` on a blocking client held by value is
`Timeout::with_timeout`, found at the by-value step, and the member is reached
through the inherent path `blocking::Client::with_timeout(&mut client, x)`
(`&client` for a signal read). A standard library trait method is found the same
way: `Into::into` and `TryInto::try_into` take `self` by value, so with a member
named `into` or `tryInto`, a dot call on a face held by value is the trait's
method. A member that takes `&mut self` (a command, a query or a publication) is
reached by the path call of its face, such as `Client::into(&mut client, x)`, or
by a dot call on a `&mut` borrow, `(&mut client).into(x)`. A member that takes
`&self` (a signal read or a nested accessor) is reached by the path call
`Client::into(&client)` or by a dot call on a `&` borrow, `(&client).into()`; on
a `&mut` borrow, `into()` is still the trait's method. The emitted code calls
every member through its path (`super::Client::<member>`, `Provider::<member>`),
so no trait method is chosen there. `members_named_like_trait_methods_compile`
in `tests/name_collision_compile.rs` compiles these statements.
`tests/face_compile.rs` compiles one interface per colliding name, with the
`std` cfg on and off, each with a consumer that dot-calls the member and reaches
the face's method through the trait's path (and, for `withTimeout`, the
reverse), one consumer of two interfaces' preludes that calls both interfaces'
`subscribe_<event>` and `invalidate_<signal>` and writes the qualified forms,
and a proof that `Timeout` is under `ridl-rt`'s `std` feature;
`tests/face_generation.rs` pins the trait impls, the preludes, and that no
`Subscribe` is emitted without an event and no `Invalidate` without a signal.
The `ridl-rt` side is ADR-0021 decision 19, and the design note with the
inventory of every generated item and the compile experiments is
[`2026-09-28-face-fixed-methods-traits-design.md`](../archive/2026-09-28-face-fixed-methods-traits-design.md).

**Nothing here waits (RA-20, as F-15 restates it).** Generated code contains no
thread, socket or timer, and no port waits; a face may return a future, and that
future never blocks. Each future's `poll` registers its interest with the port,
then reads the port — a call or event future once, `Serve` until the handler has
no claim waiting, it has taken 32 claims in that poll, or it refused the
settlement of an oversized claim (driftsys/ridl#569) — and returns. What waits
is the executor or the frame loop that polls the future, or
`ridl_rt::task::block_on` under the `blocking` module, which is the library's
and not generated. ADR-0018's two rejections — `async fn` at the platform layer,
blocking calls at the platform layer — are about the engine's layers and bind
neither the ports library nor generated code; its open question 5 is answered
for the face: a command's future resolves on the delivery acknowledgment, the
runtime's finding, and carries no acceptance value.

## Stream forms

Every row below is built in the generated Rust face and exercised over
`ridl-loopback`. The WebSocket server's upload support is recorded in
[D-30](ridl-transport-ws.md); the TypeScript upload methods and their limits are
recorded in [D-23](ridl-transport-ws-ts.md). The request argument excludes the
stream: client methods take the ordinary argument by value and provider methods
by reference; a stream-only request uses its induced empty parameter struct. An
upload with one ordinary named-type argument uses that type directly, regardless
of parameter order. Its parameter clauses follow
[the contract-clause translator's rules](#the-contract-clause-translator).

| Declaration                        | Caller value and methods                                                   | Provider value                                    |
| ---------------------------------- | -------------------------------------------------------------------------- | ------------------------------------------------- |
| `query f(..): <T>`, named `T`      | `FCall` resolves to `FStream`: `poll_next`, `next`                         | `Source<Item = T>`                                |
| `query f(..): <bytes>`             | `FStream`: `poll_read`, `read`                                             | `ByteSource`                                      |
| `query f(..): <string>`            | `FStream`: `poll_next`, `next`, yielding borrowed `&str` chunks            | `ByteSource`, checked for UTF-8                   |
| `command c(.., d: <T>)`, named `T` | `(CCall, CSink)`: `send`, `poll_ready`, `poll_end`; `feed`, `ready`, `end` | `Consumer<Item = T>`                              |
| `command c(.., d: <bytes>)`        | `(CCall, CSink)`: `poll_write`, `poll_end`; `write`, `end`                 | `ByteConsumer`                                    |
| `command c(.., d: <string>)`       | `(CCall, CSink)`: `poll_write_str`, `poll_end`; `write_str`, `end`         | `ByteConsumer`, checked for UTF-8                 |
| `query q(d: <T>): R`               | `(QCall, QSink)`; the call resolves after upload end                       | `Consumer<Item = T>`, then `q_reply(upload) -> R` |
| `query pipe(a: <T>): <U>`          | `(PipeCall, PipeSink)`; the call resolves to `PipeStream` while uploading  | `Consumer<Item = T> + Source<Item = U>`           |

The last two rows show named input elements; byte or text input uses
`ByteConsumer` and the corresponding sink methods instead. A query with an
upload and a byte or text reply stream is not carried. Calls with two or more
stream parameters remain outside the face (driftsys/ridl#1224).

Stream methods use `core::task` and `core::future::poll_fn`, including their
async wrappers, without `std`. There are no blocking stream methods and no
`futures-io` or `futures-core` feature. Each byte or text stream or sink exposes
`LIMIT`, the member's limit or its kind's default ceiling (16,128 bytes for a
command or query); limits below four are refused at generation. The storage of
the caller's stream or sink is inline, with no stream allocation; the provider's
slot is boxed while the stream runs. Byte reads retain an unread suffix for
short buffers; a nonempty read buffer receives `Ok(0)` only at end. Empty read
and write buffers return zero without a port call. Text reads yield valid whole
UTF-8 chunks borrowed from the stream; empty chunks are skipped. A text sink
sends the longest prefix within `LIMIT` that ends at a character boundary.

A named sink checks and encodes one element before pushing it and retains at
most one encoded element under backpressure. `send` while an element is held
answers `Transport::Busy` without dropping it; `poll_ready` flushes it and
`poll_end` flushes it before ending. A failed value check before admission
cancels the retained request without sending it and settles the call with that
validation error. After admission, a failed check aborts the parameter stream. A
push is taken when its answer equals the chunk length, including a zero-byte
Proto3 element; zero means full only for a nonempty chunk. Byte and text sinks
push directly from the caller's buffer and return `Pending` with stream interest
when full. A peer refusal reaches the next push or end, including `poll_ready`
only when the named sink holds an element; an empty sink's `poll_ready` returns
success without a port call.

The call and sink share `RefCell<P>` and inline upload state in the client; port
borrows last one synchronous operation and the pair is not `Send`. Before
admission, the call future waits for a slot; byte and text writes are pending,
and a named sink may retain its checked element. Dropping a sink before the call
is admitted cancels the retained request with its recorded error, or
`Transport::Interrupted` when no error is recorded. A command's acknowledgment
is independent of upload errors: a successful acknowledgment stays successful.
Dropping an unfinished sink after admission settles an unresolved command or
query with the error the sink already recorded, or `Transport::Interrupted` when
no error is recorded, then forgets the call. Cancellation records wake the
sibling value that last returned `Pending`; shared state retains and takes its
waker. An unfinished sink aborts and forgets its call once when dropped. An
ended sink does not withdraw an unclaimed call; its call value retains ownership
until acknowledgment or reply, or cancellation by drop.

A command's caller forgets normally after both its acknowledgment and successful
sink end. The provider may still be processing the ended upload then.
`StreamHandler::claim_forget` distinguishes this `AfterEnd` state from an
abandoned upload, so the normal forget does not discard the remaining input or
stop its consumer. The [port contract](ridl-rt.md#the-ports) defines the three
answers and their registration.

The upload driver pulls a terminal outcome without waiting for consumer
readiness when it holds no earlier element. It can retain one pulled element
while the consumer is not ready, and accepts that element before pulling the
next outcome. End and failure notifications are delivered once. They release the
member slot for a command or an upload query with a plain reply. Before driving
an active upload query, `serve` registers for its claim's forget and queries the
claim's state. A command queries first, then registers and queries again only on
`NotForgotten`. A query releases its slot for either forgotten answer. A command
releases it only for `Forgotten`, keeps driving for `AfterEnd`, and stops making
this check once it has pulled `End`. Releasing drops the consumer without
another readiness or write poll and uses the existing stop path to complete the
deferred forget and return the caller's slot. A duplex query retains its slot
after upload end until its reply source finishes; upload failure releases it.
The byte consumer receives every held suffix before the next pull. `serve`
panics if `ByteConsumer::poll_write` returns zero or more than the offered
length for a nonempty buffer.

A plain upload query retains ordinary arguments for `Query::ensure`, calls
`q_reply` after notifying its consumer of end, and settles the reply then. The
upload query's reply bound starts when `poll_end` successfully sends the end,
including for a duplex query: the sink then hands the port the deadline with
`Caller::expire_at`, and before that the port holds no deadline, so the call
cannot expire. A duplex provider is fed and drained within the same `serve` poll
and shared budget, so its reply can start before its input ends. If its source
ends or fails first, query settlement releases the upload and the unfinished
consumer is notified with `Interrupted`; there is no separate half-close
protocol.

A call future of a stream form follows the same rule as a plain call: after the
send it resolves only to what the port returns, and the expired outcome is the
port's. For a streamed query the future resolves to `Err` when the port fails
the reply stream before the first element, and to `Err(Timeout)` when the call
expired. A pipe's call future differs by one case: before the first element of
its reply stream, a call that expired, `Pull::Failed` with `Transport::Timeout`,
resolves the future to `Err`, and any other failure resolves it to `Ok(stream)`,
whose first read yields the error.

Dropping an unfinished `PipeSink` immediately interrupts and forgets the whole
call. Its reply stream yields elements it already received, then `Interrupted`
once; a still-unresolved reply future settles `Interrupted`. A reply stream or
future of a forgotten call reports its recorded error, or `Interrupted`, without
pulling that correlation again. Dropping a sink that has ended does not forget
the call: the reply side forgets it when its reply finishes or when its reply
value is dropped. Shared state prevents duplicate cleanup and preserves a known
error.

The [docstore example](../../examples/docstore/docstore.ridl) stores 204,800
bytes through an upload command, describes them with a named result union, and
fetches them with a 1,000-byte read buffer. Its consumer and compiler
integration test run the emitted crate and compare every byte.

## The provider face

- **`Publisher<W: ...>`** — over `Encoded`, which its sets and raises need,
  `SignalWriter` when the interface declares a signal and `EventSink` when it
  declares an event, with one `set` and one `invalidate_*` per signal, `commit`,
  and one `raise` per event. Its impls carry the generated `where` clause of
  "The encoding and the ports", with `W::Encoding`. Unchanged by the async
  clients. The sets and the raises are inherent; `new` is
  `ridl_rt::face::Bind`'s, `commit` is `ridl_rt::face::Publish`'s, and
  `invalidate_<signal>` is a method of the module's generated `Invalidate`
  trait, emitted only when the interface declares a signal of its own, while
  `Publish`'s impl is emitted also when only a nested member declares one
  (ADR-0023 decision 7).
- **`trait Provider`** — one method per command and query, generated only when
  the interface declares one. **A method takes its argument by reference**
  (`fn set_level(&mut self, level: &Level)`), because the internal step reads
  the argument again when it evaluates a query's `ensure` clause after the
  provider returns. The generated doc once gave a second reason, that the
  payload types implement neither `Copy` nor `Clone`; that stopped being true
  when the payload types took their derive set, and the choice stands on the
  first reason alone (driftsys/ridl#486). A command method returns nothing — a
  command has no failure the application reports (ridl §6.1) — and a query
  method returns its declared reply type.
- **`serve`** — the next section.

## `serve`, the internal step, and the settlement table

**`serve<H: Encoded + Handler + Wakeable, P: Provider>(h: H, p: &mut P) -> Serve<'_, H, P>`**,
with the generated `where` clause of "The encoding and the ports" over
`H::Encoding`, calls `Handler::serve` with the interface's command and query
ordinals when the function runs; a refusal is a future ready with
`ProviderError::Serve`. Each poll registers `Interest::Claim`, then settles
claims through the internal one-pass step, at most 32 in one poll
(`SERVE_BUDGET`, a private constant of each interface module that emits `serve`;
ADR-0023's 2026-09-28 amendment). A poll that took 32 claims wakes its own waker
and is `Pending`, so the executor polls it again after other tasks have run,
because a future that holds one poll for an unbounded time blocks every other
task on a single-threaded executor; a poll that found no claim left before 32 is
`Pending` without waking itself. The 32 are counted as claims are taken, not as
their settlements are accepted; the one exception is a refused settlement of an
oversized claim, which ends the poll with the budget unspent and no self-wake
(below). The self-wake is discarded under `ridl_rt::task::noop_waker`, so a
frame loop that polls `Serve` once per frame with it settles at most 32 claims
per frame; a loop that polls with `ridl_rt::task::flag_waker` polls again while
the flag was set, up to its own limit of polls per frame. The handler port's
failure resolves the future to `ProviderError::Claim`, with every claim settled
before it staying settled. `Output` is `Result<Infallible, ProviderError>`: the
future never resolves to `Ok` (F-7). It holds the handler by value, the provider
by `&mut`, and the claim buffer `CLAIM_BUFFER` of the interface's table,
`MAX_BUFFER_SIZE` bytes, inline, so the application supplies no buffer and reads
no count. A resolved `Serve` panics when it is polled again. Over
`ridl-loopback`, registering the served set means a handler under `serve` is
presented only the interface's own members; the settlement table's unknown-route
rows are reachable only through the internal step directly, which is how
`tests/interaction_face.rs` still exercises them — the test file is inside the
crate that `include!`s the fixture, so `pub(crate)` reaches it.

**A query whose reply is a stream of named elements** adds to the provider side.
`Provider` gains `type <Name>: ridl_rt::face::Source<Item = T>` and
`fn <name>(&mut self, ..) -> Self::<Name>`; `serve` registers the member with
the others. The handler bound adds `StreamHandler` for every supported reply or
parameter stream, including byte and text streams and uploads, and for a nested
member whose interface has one. `dispatch` checks the arguments and `require` as
for any query, calls the method, and keeps the source in the member's slot of
`Streams`, which `Serve` holds, without settling the claim; the face drives one
stream per member at a time, and a call of a member whose slot is held is
settled `Transport::Busy`. Before driving each running stream slot, `serve`
registers with `StreamHandler::wake_on_claim_forget`, then reads `claim_forget`.
Either forgotten answer releases a reply source immediately, without polling it,
and completes the claim through the existing stop path. The member is then
available for the next call in that poll or the next. This works while the
source answers `Pending` and after a parameter stream ended, because the
registration is independent of stream state. A runtime that keeps the provided
methods' defaults supplies no forget observation: over it a pending source still
holds the member until its next push detects the forget. The slots are kept in
`Streams`, and each step on them is a method of it that checks no interface
number: `claim` is the per-claim match that `dispatch` calls for the interface's
own number, `drive` drives every slot, `take_started` reads the flag that
`claim` sets when it starts a stream, and `stop` interrupts every running
stream. Each poll of `Serve` drives its streams before it takes claims. An
element that found the stream's window full is kept, as a range of the element
buffer in its slot, and pushed again on a later poll before the source is polled
again; otherwise the source is polled at most once per poll, and that poll
counts as one of the 32. An element is encoded and checked against its type
before `push_claim`; one that fails stops the stream with
`Contract::InvalidValue` and is not sent. `Ready(None)` is `end_claim`,
`Err(Interrupted)` and a push refused `TooLarge` are `abort_claim` with
`Transport::Interrupted`, and a push answered `Failed(_)`, a caller that refused
or stopped reading the stream, is `end_claim`, which settles the claim so that
the caller's call slot is given back. The source is dropped with its slot. Each
slot, of a stream, an upload or the reply of a duplex call, is an
`Option<Box<_>>` (driftsys/ridl#1554): the start of the stream allocates it, its
end or the drop of `Serve` frees it, and an idle slot is one pointer. A running
duplex call holds two boxed slots, the upload slot with its upload buffer and,
inside it, the reply slot; both are kept until the reply stream ends. Every slot
is built by the generated function `__ridl_boxed`, which is never inlined: the
expression that builds a slot needs a stack frame of about the buffer, and only
the start of a stream or an upload has that frame. Dropping `Serve` stops every
stream it still drives with `abort_claim` and `Transport::Interrupted` and drops
its source, so that `blocking::serve`, which drops the future when its timeout
passes, leaves no claim held. `ensure` is not evaluated on a streamed reply.
`tests/stream_face.rs` tests these paths over `ridl-loopback`.

Byte and text reply members instead return `ByteSource`; `serve` polls each
source once per poll under the same shared budget and stages bytes up to
`LIMIT`. A full buffer or `Pending` after partial progress sends the staged
chunk. Text staging carries incomplete code points and sends a valid prefix
before refusing malformed input with `Rule::Utf8`; an incomplete code point at
end also fails. An interruption discards unsent staging and reports
`Transport::Interrupted` immediately. Caller-side text checking refuses an
invalid chunk before exposing any of it.

Each member with an upload has its own provider slot, with the same
`Transport::Busy` refusal for a concurrent call. For a command, dispatch checks
arguments and `require`, settles the acknowledgment, then calls the provider.
`serve` checks uploaded named elements before `accept` and UTF-8 before
`poll_write`, retains a partly consumed chunk before pulling another, and
notifies each consumer once with `end` or `failed`. The claim-forget check also
releases a pending upload consumer before another consumer poll: both forgotten
answers release a query, while `AfterEnd` preserves a command's normal
processing after the caller's successful sink end. A query's upload failure
aborts stream 1 before settling the claim with the error; a command is not
settled a second time. Dropping `Serve` aborts open uploads and notifies their
consumers with `failed(Interrupted)` before dropping them.

**The internal step, `dispatch`**, is `pub(crate)` and returns
`Result<usize, ReadError>` — the count of claims `Handler::settle` accepted,
plus the claims of streamed replies whose source it kept, which are not settled
yet and which `serve` settles when it ends or stops their stream, or the failure
`serve` resolves to — and `Ok(0)` on a buffer shorter than `MAX_BUFFER_SIZE`,
without consuming a claim. It takes a `budget: &mut usize`, which it decreases
by one for each claim it takes and at 0 stops without asking for another claim;
`serve` passes 32 and reads the budget left to know whether the pass stopped at
the bound. It loops over `Handler::next_claim`, routing and settling every claim
it takes, except the claim of a streamed reply whose source it kept, which
`serve` settles later — including one this interface does not recognise, because
`Handler`'s own contract requires every claim to be settled:

| Cause                                       | Settled as                                                          |
| ------------------------------------------- | ------------------------------------------------------------------- |
| `claim.ord` or `claim.iface` matches no arm | `Contract::UnknownInteraction`                                      |
| `VerifyError::Structure(_)`                 | `Transport::Corrupt`                                                |
| `VerifyError::Contract(v)`                  | `Contract::InvalidValue(v)`                                         |
| `require` returns `Err(())`                 | `Contract::PreconditionFailed`                                      |
| `ensure` returns `Err(())` (query only)     | `Contract::ContractBroken`                                          |
| `ReadError::ShortClaim` from `next_claim`   | `Transport::Corrupt`, by the claim's id, unread (driftsys/ridl#569) |

The two `VerifyError` rows are kept separate rather than both settled as
`Transport::Corrupt`, because `Payload::verify` reports a structural failure and
a typl-constraint violation as two distinct variants, and collapsing them would
report a range or enum-variant violation in the wrong error stratum (ridl §10.2
vs §10.3).

**An oversized claim is settled, not fatal (2026-09-28, driftsys/ridl#569).**
`Handler::next_claim` reports a claim whose argument bytes do not fit `buf` as
`ReadError::ShortClaim { claim, needed, trace }` and does not consume it
([ADR-0021](../decisions/ADR-0021-ridl-rt-0.1-api-and-release.md) decision 5,
amended the same day). The step settles `claim` `Transport::Corrupt` without
reading it — an argument that does not fit `MAX_BUFFER_SIZE`, the interface's
largest argument or reply payload, is larger than any valid encoding of this
interface's members and so not a well-formed encoding of one, the rule the
`VerifyError::Structure` row already applies; a claim naming another interface
may be validly larger, and is settled `Corrupt` too, because the step cannot
read it — counts it toward the budget like a claim taken, and continues with the
next claim. When the handler refuses that settlement, the step ends the pass at
once and returns the count so far with the budget unspent, as if no claim were
waiting: the runtime keeps the unsettled claim the next one, so taking it again
would spend the whole budget on it on every poll and wake `serve` forever.
`serve` therefore does not wake itself, and waits for the next claim wake; the
claims behind such a claim wait until the handler can settle it. Every other
`ReadError` from `next_claim`, including a `Short` from a runtime older than the
variant, still resolves `serve` to `ProviderError::Claim`. Only a raw `Caller`
or a network runtime can send such a claim; a generated client sizes its
arguments from the same descriptor. Before this change the step resolved to
`ProviderError::Claim(Short)`, and every claim queued behind the oversized one
stayed unserved.

**A command settles before the provider method runs; a query settles after.** A
command's acknowledgment is a delivery acknowledgment, not a completion one
(ridl §6.1), so once its arguments and `require` pass, the step calls
`Handler::settle(claim.id, Ok(&[]))` and only then calls the provider's method.
A query settles after the provider returns and `ensure` is evaluated, because
its settlement carries the reply. **This ordering is pinned only by an
exact-text assertion** in `tests/dispatch_generation.rs`; no behavioural test
exercises it, because neither `Handler::settle` nor a provider call had an
observable side effect a reordering would change when the round trip ran over a
test double. `ridl-loopback` makes it observable: a provider can hold a caller
handle on the same store and read the acknowledgment from inside its own method.
That test is not written, which is a gap in the tests rather than a defect in
the generated code.

**`EncodeError::Capacity` is a provider-side invariant violation, never a
manufactured contract error.** Every buffer the face encodes into is the
payload's own `<T as Payload<P::Encoding>>::BUFFER`, in the encoding of its
port, `MAX_SIZE` bytes, the largest encoded size of any legal value, so a legal
value cannot exceed it. If `Ref::encode` still returns `Capacity`, the provider
returned a value outside its own type's range, or a `Payload` implementation
does not honor `MAX_SIZE` — a defect the generated code has no vocabulary to
describe as one of the five settlement outcomes, because `EncodeError::Capacity`
carries no received bytes and no violated rule. The generated branch is an
explicit `unreachable!` naming the type, the needed size and the available size.
No runtime test drives this branch: doing so needs a `Payload` implementation
that lies about `MAX_SIZE` without corrupting the buffers the round trip's other
assertions share, and nothing in the fixture isolates one type enough to do that
safely under the test binary's parallel execution.

**A `SettleError` is left to the handler** — which already owns that claim's
settlement — and is not turned into a different `CallError`, except the one case
below; the step continues to the next claim.
`round_trip_dispatch_counts_only_accepted_settlements` in
`tests/interaction_face.rs` injects one settlement failure followed by one
successful claim and asserts the counts are `0` then `1`.

**One refusal is not left to the handler: `SettleError::TooLarge` on a query's
reply.** The claim stays settleable and the handler is the port that refused, so
no other code settles it, and the call's slot would never be released. The face
settles the claim again with `Transport::Corrupt`, the outcome
`ridl-transport-ws` settles it with. `dispatch` counts the claim by the result
of that second settlement; the upload query's reply path does not count.
`a_refused_query_settlement_is_settled_again_as_corrupt` in
`tests/interaction_face.rs` and
`a_refused_reply_of_an_upload_query_is_settled_again_as_corrupt` in
`tests/query_uploads.rs` pin it (driftsys/ridl#1260).

**The poll face the step and the futures are built over is `pub(crate)`**
(F-12): the `Copy` correlation newtypes, `<Name>Correlation`;
`send_<name>(port: &mut P, iface: InterfaceNo, arg: &T) -> Result<<Name>Correlation, SendError>`;
`poll_<name>_ack`, `poll_<name>_reply` and `poll_next_event(port, iface)`. The
send and the event read take the interface number the face holds, which `new`
sets from the interface's `NUMBER`. They are module-level functions over a bare
port rather than methods of `Client<P>`, because a future holds `&'a mut P`
under the narrower bound F-10 fixes, and an inherent method of `Client<P>`,
whose struct bounds also name `SignalReader` and `EventSource`, cannot be called
on it. The newtypes stay because inside the face they still keep a query's
correlation out of an acknowledgment — `Caller::ack` returns `None` for a
query's correlation always, with no part of the type saying so — and cost
nothing when private. They are the face's, not the port's: `Correlation` and
`ClaimId` in `ridl-rt` stay untyped, because a port carries identity and bytes
and never a payload type, while which interaction a correlation belongs to is a
payload-shaped fact
([ADR-0023](../decisions/ADR-0023-interaction-face-generation.md) decisions 3
and 4). Making the face private closed both items of driftsys/ridl#485: no
public method returns the three-deep reply shape, and a handler failure is the
value `serve` resolves to.

## The blocking module

Under `#[cfg(feature = "std")]`, an event, a command or a query with a plain
reply adds `pub mod blocking`, and so does a nested member whose interface has
an event or a call. Upload commands and upload queries with plain replies add
blocking `serve`, with no blocking client method; a nested member whose
interface has a call also adds blocking `serve`. The module has a `Client` when
the interface also has a signal, an event or a plain call, or a nested member
whose interface has a signal, an event or a call. A signal-only interface whose
nested members' interfaces have signals only gets no blocking module; neither
does one with only streamed replies, including duplex queries. The following
illustration shows the module for an interface with plain calls, a signal and an
event:

```rust,ignore
pub struct Client<P: /* the async Client's bounds, Encoded first */> {
    inner: super::Client<P>,
    timeout: Option<std::time::Duration>,
}
// each impl below also carries the generated `where` clause of
// "The encoding and the ports", over `P::Encoding`
impl<P: ...> ridl_rt::face::Bind for Client<P> {
    type Port = P;
    fn new(port: P) -> Self;                                          // timeout None
}
impl<P: ...> ridl_rt::face::Timeout for Client<P> {
    fn with_timeout(self, timeout: Duration) -> Self;
    fn set_timeout(&mut self, timeout: Option<Duration>);
}
impl<P: ...> ridl_rt::face::Events for Client<P> {
    type Next<'a> = Result<Option<Event>, ReadError> where Self: 'a;
    fn next_event(&mut self) -> Result<Option<Event>, ReadError>;     // None at the timeout
}
impl<P: ...> super::Subscribe for Client<P> {
    fn subscribe_warning(&mut self) -> Result<(), SubscribeError>;    // unchanged
}
impl<P: ...> Client<P> {
    pub fn temperature(&self) -> Result<Sample<Temperature>, ReadError>;  // unchanged
    pub fn set_level(&mut self, level: Level) -> Result<(), ClientError>;
    pub fn average(&mut self, window: Window) -> Result<Average, ClientError>;
}
pub fn serve<H: Encoded + Handler + Wakeable, P: Provider>(h: H, p: &mut P, timeout: Option<Duration>)
    -> Result<(), ProviderError>;   // for a command or a query with a plain reply
```

**Every waiting method is `ridl_rt::task::block_on` over the async method's
future**, polled through `&mut` because every face future is `Unpin`, so the two
clients cannot diverge: what a call does is the future's, and the blocking
module adds the thread's wait and the timeout (F-10, F-11); a signal read and a
`subscribe_*` delegate unchanged. The deadline is the timeout added to
`Instant::now()` with `checked_add`; a timeout so large that the instant cannot
be represented is a wait with no bound, as the call future's own deadline
saturates rather than panics. The timeout is per client, `None` by default, and
a timeout shorter than a member's `max` is accepted and ends the call first.
**What `max` bounds under `block_on`, stated.** For a call that is not yet sent,
the future measures `max` on the port's clock and reads that clock only when it
is polled, which under `block_on` is when the port wakes it. For a sent call the
expired outcome is the port's: the future handed it the deadline with
`Caller::expire_at`, and the port reports the outcome when a read finds the call
lost. On a runtime that expires the call and wakes the `Outcome` waiter when the
deadline passes, the woken poll reads the expired outcome and the call ends at
`max`. `ridl-loopback` expires a call only when a read finds it past its
deadline, and `advance` wakes nobody, so over it an unserved call returns only
at the client's timeout (see "The limit, stated" in
[the loopback design](ridl-loopback.md)). The face is not what would change
that: it is the runtime's clock and wake. When `block_on` returns `None`, the
client asks the future whether the call was sent — a private `sent()` on each
call future, itself under `std` — and answers as the future would for the phase
the call is in: unsent is `Err(ClientError::Send(SendError::Busy))`, sent is
`Transport::Undelivered` for a command and `Transport::Timeout` for a query.
Here the client chose the limit and measures it with its own wall clock, so this
client, and not the port, produces the expired variant; the blocking client's
code does not take part in the rule that the port owns the outcome of a sent
call. Dropping the future then forgets a sent call. `next_event` returns
`Ok(None)` at the timeout, and `serve` returns `Ok(())` at it, so a loop that
also does other work can call either repeatedly; with no timeout, a call returns
only with its outcome, `next_event` only with an occurrence or a read failure,
and `serve` only with a failure. `blocking::serve` holds `h` by value, as
`serve` does, and drops it when it returns; a loop passes `&mut handler`, under
the forwarding impls of ADR-0021 decision 11, so the handle outlives each pass.

**Why per client and not per call.** A timeout parameter on every call would
make the two clients' signatures differ in more than the future, and an absolute
`Instant` is computed from a duration by every caller anyway; a caller that
wants one call bounded differently sets the timeout before it. `None` by default
because, on a runtime that expires a call at its deadline and wakes the waiter,
a member with a `max` is bounded by the port, and a member with no `max` waits.
Over `ridl-loopback` with the manual clock `Loopback::new` starts with, which
moves only under `advance`, a blocking call whose provider never serves returns
only at a timeout the caller set, so a test over the loopback sets one.

**The feature.** The manifest `ridl build` emits declares
`std = ["ridl-rt/std"]`, on by default, and the `blocking` module is under the
emitted crate's own `std`, so a build with default features off has no
`blocking` module, is `no_std` and links `ridl-rt` as `no_std`, and builds for
`wasm32-unknown-unknown`. `block_on` is what `ridl-rt`'s `std` feature carries
([the `ridl-rt` design record](ridl-rt.md), the `task` module); it is not usable
on wasm, where `Instant::now()` panics, and a frame loop there polls with
`noop_waker` or `flag_waker` instead: poll, then, under `flag_waker`, poll again
while the flag was set, up to the loop's own limit of polls per frame, so that
`Serve`'s self-wake at 32 claims is not lost until the next frame. A `no_std`
frame loop with an allocator writes the same small waker over
`alloc::task::Wake` on an `Arc`; one without an allocator needs a hand-written
`RawWaker`, which needs `unsafe`. That second case cannot use the generated
crate: its `lib.rs` links `alloc` ([generated code](../book/generated-code.md)),
so a program without a global allocator does not build with it, and the server
object of a face with a stream or an upload allocates at each start. Inside this
repository the fixture is `include!`d by the backend crate's own tests, and
`cfg(feature = "std")` is evaluated against the including crate, so
`crates/ridl-backend-rust` declares a `std` feature of its own, on by default
and read by nothing in the library, for that purpose alone.

## The encoding and the ports

**The face takes its encoding from its port.** Every generated item that is
generic over a face port bounds that parameter on `::ridl_rt::port::Encoded`,
before the port roles its interface needs, and names `P::Encoding` wherever an
encoding is required: `Client`, `blocking::Client`, `Publisher`, the call
futures, `NextEvent`, `dispatch`, `serve` and `Serve`. The rest of the face
takes no port parameter, and no encoding with it — the provider, subscribe and
invalidate traits, the descriptors, the prelude, and free functions such as the
catalog check and the blocking module's deadline helper. The face declares no
type parameter for the encoding and writes no encoding path: a
`Client<E: Encoding, ...>` would put `E` on every descriptor, every provider
trait and every caller, and application code would name the wire encoding, which
is the transport's property.

A buffer is named through that associated type: a payload's buffer is
`<T as Payload<P::Encoding>>::BUFFER`, and the claim and event buffers are
`<Iface as Sizes<P::Encoding>>::CLAIM_BUFFER` and `EVENT_BUFFER`.

**The bounds are written out on each impl and each function that needs them.**
Generic code that encodes or decodes a payload `T` needs
`T: Payload<P::Encoding>`, and a trait's `where` clause is not assumed by its
users on stable Rust, so the emitter writes, as a generated `where` clause on
each impl and each free function that encodes, decodes or projects through
`Sizes`, `Iface: Sizes<P::Encoding>` and one `T: Payload<P::Encoding>` per
payload type that face uses. A program pays nothing for this: its port's
encoding is one the emitted codecs satisfy, and it writes no bound. The cost
falls on a consumer who writes a helper generic over the port, which has to
restate the same clause, and on the length of the generated signatures.

A port whose encoding the generated package does not carry is refused where the
face is bound to it, because the `Sizes<P::Encoding>` predicate has no impl. A
consumer that binds a generated face to a runtime it did not write names an
encoding only where it builds that runtime: `Loopback::new(catalog)` is the
loopback's FlatBuffers default, and `Loopback::<E>::with_encoding(catalog)`
names another. A program that writes its own port names the encoding in that
port's `Encoded` implementation, and one that writes its own `Payload<E>` or
`Sizes<E>` implementation names it there. Each transport picks its own default
from how coupled its two ends are; the table of defaults is in
[the `ridl-rt` design record](ridl-rt.md), which owns the `Encoded` trait, and
the loopback is the one row of it that is built.

The codecs a package carries are listed in the manifest:
`[backend.rust] encodings = [...]` (MANI-015), which `ridl build` sends the
backend as the request option `encodings`. `ridl_backend_rust::WireEncoding` is
the parsed element and has two variants, `FlatBuffers` and, since 2026-10-20,
`Proto3` and `Podbuf`, one per codec this backend emits. The option reaches the
entry points as a slice, `generate_face_with(package, encodings)` and
`generate_pipeline`, and a slice that is empty emits the domain types alone,
with no codec, no descriptor and no face. A slice that names any of the
encodings emits the descriptors and the same face, because the face reads its
encoding from the port. A `Podbuf` size table holds `Aligned` claim and event
buffers, because a podbuf buffer starts on an 8-byte boundary.

`generate_face_with` with a non-empty list emits the codec, the descriptors and
the face beside the items `generate` emits, and `generate_pipeline` does the
same over the whole build. There is one codec emitter and one call to it, so the
face compiles over the same implementations every other reader of the output
gets rather than over a second set written for it, and the checked-in fixture
stays a single `include!`.

**Until 2026-09-29 the face named the encoding through one alias**,
`pub type Wire = ::ridl_rt::encoding::FlatBuffers;`, emitted once per package at
package scope. An unprefixed item at package scope is a name a declaration or an
interface can carry, and `Wire` collided with both (driftsys/ridl#476, #588);
interaction-face design rule 5 refused such a package. The
[generated-name collision design](../technotes/rust-backend-name-collisions.md)
removed the alias instead (its decision 5), because a name the backend chose
never refuses a package: every site that named `Wire` writes the full path,
`refuse_wire_collision` is deleted, and no name is reserved. The codec's free
functions carry a `__ridl_fb_` prefix, which no typl name can spell.

This was once a placeholder instead: `ReprC`, with `tests/interaction_face.rs`
hand-writing `Payload<ReprC>` for the fixture's types, marked throwaway in its
own module documentation. Both are gone.

**The ports are `ridl-loopback`'s**, the in-process reference runtime (ADR-0020
decision 6, [its design record](ridl-loopback.md)). The round-trip tests build
their faces over that crate's aggregate handle, which implements every port
trait by delegating to one handle per port role, or over the role handles
themselves: `tests/support/doubles.rs` builds the consumer ports from the
loopback's reader, source and caller handles — with a log of every `Caller` and
`Wakeable` call — so that a test can `advance` the clock, take a handler for the
provider side, and fill the call table while a future is alive. Earlier the
ports were instead a disposable double at `tests/support/loopback.rs`; it was
deleted and its tests moved into `crates/ridl-loopback/tests/ports.rs`. The
runtime is in-process, with no I/O and, in these tests, the manual clock the
test advances by hand, by design and not as a placeholder; its limit is that it
has no timer: it expires a sent call only when a read finds the call past the
deadline it was given, so a call over it whose provider never serves is bounded
by a poll after the deadline or the blocking client's timeout and by nothing
else.

## The fixture and the round trip

`crates/ridl-backend-rust/tests/fixtures/interaction_face.ridl` is a
single-file, single-catalog package (`face.demo`) cut to what the `ReprC`
stand-in could carry when it was written — fixed-width named scalars, one enum,
one all-fixed-size struct, no optional field, sequence, map, union, string or
bytes. The stand-in is gone and the generated codec carries every typl shape, so
the cut is now a limit on what this fixture exercises rather than on what the
face can carry; the codec's own suites (`tests/flatbuffers_roundtrip.rs`,
`tests/flatbuffers_conformance.rs`) run the wider corpus. It declares eight
interfaces and the inline service `Panel`, which has the four members of
`Cabin`. The first four interfaces are:

- **`Cabin`** — one signal, one event, one command (`setLevel`, with a `require`
  clause and `@[..50ms]`) and one query (`average`, with a `require` and an
  `ensure` clause and `@[..200ms]`). This is the interface the round trips run
  against, through both clients. Every call declares exactly one parameter of a
  declared named type, and every query replies with one declared named type, so
  each sends the declared type as it is. `Valve` carries the other request
  shapes: a call with two parameters and a call with none, each sending the
  argument struct the lowering induced for it
  (`descriptors::single_param_type`).
- **`Horn`** — one signal and nothing else, existing only to make RA-19's claim
  testable in the direction described above: a minimal port cannot construct a
  `Client` unless the emitted bounds are exactly what the interface needs. It
  has no `blocking` module.
- **`Siren`** — one event and nothing else, so the event-only bound set
  (`EventSource + Wakeable`, no `Clock`) is pinned.
- **`Valve`** — one command and one query that declare no response bound, so
  they carry the built-in default (1 s and 3 s) and the blocking client's
  timeout on a defaulted member (F-11) is testable. The no-`max` path (F-2) is
  covered at the `Member` level by `crates/ridl-rt/tests/call_deadline.rs`. Two
  further calls, `setBoth` and `status`, declare two parameters and none, so
  each sends an induced argument struct.

The fixture declares no `fixed` interaction; the descriptor emitter's `Fixed`
path is covered instead by a hand-built-IR unit test in `src/descriptors.rs`.

**The generated face is checked in, not regenerated at test time.**
`tests/generated/interaction_face.rs` is the output of
`generate_face_with(package, &[WireEncoding::FlatBuffers, WireEncoding::Proto3])`
for the fixture, so it carries both codecs and both size tables, brought into
`tests/interaction_face.rs` with `include!` under a handwritten module carrying
only outer `#[allow(...)]` lint attributes — the emitter itself must never emit
an inner attribute, because one inside an `include!`d file is a hard compile
error. A test in its own target, `tests/interaction_face_regeneration.rs`,
regenerates the fixture and compares the result byte-for-byte against the
checked-in file, failing with the instruction to regenerate
(`RIDL_UPDATE_GENERATED=1 cargo test -p ridl-backend-rust --test interaction_face_regeneration`)
when it drifts. A refresh run, with `RIDL_UPDATE_GENERATED=1`, writes the file
and skips the pipeline comparison in the same target, because that test reads
the file while the refresh writes it; run the target again without the variable
to check the refreshed file against both comparisons. This is what makes the
generated face genuinely compiled and linked by `cargo test`, rather than only
snapshotted — the defect ADR-0018's Alternatives-considered table records
against the retracted interaction layer ("it cannot be connected to a runtime at
all, and has never been compiled"). The regeneration test is kept apart from the
tests that consume the fixture, so that it still compiles, and can rewrite the
fixture, when a change to the face's shape leaves those tests unable to compile
against the old fixture.

**What proves it** (F-14), in `tests/interaction_face.rs`: the round trips of a
signal, an event, a command and a query through the async client, polled with
`ridl_rt::task::noop_waker`, and of the command and the query through the
blocking client, with `blocking::serve` on a second thread; the dropped future
forgets once and a poll registers before it reads; a future that took its
outcome forgot in that poll and forgets nothing on drop; a future dropped while
waiting for a slot forgets nothing; a call with every slot taken is `Pending`,
is woken by a reclaim, sends on the next poll, and resolves; an unsent call at
its deadline is `Send(Busy)` and is not sent when a slot frees later; a sent
call hands the port its deadline once, measured from the method call and also
when the send waited for a slot; a sent command and a sent query polled after
their bound, over a port that has no outcome yet, stay `Pending` and resolve to
the outcome the port delivers later; over the loopback a sent command and a sent
query read after their deadline are `Undelivered` and `Timeout` and forget once;
a settled call delivers its outcome after its deadline passed; a send failure
other than `Busy` on the retry resolves either kind of call; `next_event` waits
for a raise and resolves with a read failure; `serve` registers the served set,
resolves to `ProviderError::Claim` after settling the claims before the failure,
is ready with a refusal, is woken by a send, and panics when polled again after
either; the blocking client over `Valve` answers `Send(Busy)`, `Undelivered` or
`Timeout` at its own timeout, by phase and by kind, forgetting a sent call once;
a client timeout shorter than `max` is accepted; `blocking::next_event` returns
`Ok(None)` at the timeout and the occurrence when one is raised from another
thread; and `blocking::serve` returns `Ok(())` at its timeout and a refusal at
once; and `signal_event_command_query_round_trip_over_a_proto3_loopback` runs a
signal, an event, a command and a query over
`Loopback::<Proto3>::with_encoding`, with the same face and no type annotation
naming the encoding, which is what shows the face generic over its port's
encoding. Four test files exercise the layers before the round trip:
`tests/descriptor_generation.rs`, `tests/face_generation.rs`,
`tests/dispatch_generation.rs` (source-text assertions on the generated code)
and `tests/face_compile.rs` (the emitted face compiled with a bare `rustc`, the
`blocking` module included, over shapes the fixture does not hold); the
byte-equality guard is `tests/interaction_face_regeneration.rs`.
`examples/cabin/consumer` runs the four round trips through the async client and
the command and the query through the blocking client, under `just demo` and
`crates/ridlc/tests/cabin_example.rs`. The test gaps the reviews of the async
and blocking clients left are on driftsys/ridl#571.

## The catalog check

Each interface module carries a private `check_catalog(found: &CatalogRef)`,
which compares `found` with the interface's `CATALOG`
(`<super::Iface as ridl_rt::contract::Interface>::CATALOG`) as a whole
`CatalogRef`, name and hash, and calls `::core::panic!` when they differ, so it
compiles under `no_std`. The name is the name of the unit that declares the
interface, and the hash is the hash of that unit's catalog, so the interfaces of
every source package of one unit carry the same `CATALOG`
([ADR-0002](../decisions/ADR-0002-module-system.md) §1). `NUMBER` is the
interface's number in the unit. The panic message names the interface, the
catalog the face was generated from and the catalog the port is attached to,
each by `CatalogRef`'s `Debug`.

Three places call it, each once, through `ridl_rt::port::Attached::catalog`'s
path so that a member named `catalog` cannot capture the call:

- `Bind::new` of `Client` and of `Publisher`, before the port is stored. Every
  port bound of either face — `SignalReader`, `EventSource`, `Caller`,
  `SignalWriter`, `EventSink` — has `Attached` as its supertrait, and every
  emitted `Client` or `Publisher` has at least one of them, so the bound the
  face already carries is enough.
- `serve`, on the handler port, before `Handler::serve` is called, so a handler
  of another catalog never registers the members.
- None in the `blocking` module: its `Client::new` builds the async client
  through `Bind::new`, and its `serve` calls the async `serve`, so each makes
  the comparison once, through that call.

`check_catalog`, both `Bind::new` methods and `serve` are `#[track_caller]`, so
a mismatch panic reports the program's binding call, not a line of the generated
face. `tests/interaction_face.rs` pins this in `mismatch_message`, which every
one of the `*_panics` tests listed below runs: it asserts that the panic's file
is the test file.

No member method compares anything: the comparison is made once per binding. The
rustdoc of each `new` and each `serve` states the panic under `# Panics` and
names the comparison a program makes first to avoid it,
`port.catalog() == <Iface as Interface>::CATALOG`.
[ADR-0023](../decisions/ADR-0023-interaction-face-generation.md) decision 8
records why a mismatch panics rather than returning an error.

`tests/interaction_face.rs` binds a `Client`, a blocking `Client`, a
`Publisher`, `serve` and `blocking::serve` over a runtime attached to a catalog
whose hash differs from the face's, and a `Client` over one whose unit name
differs, and each panics with that message; every other round trip runs over a
runtime attached to the face's own `CATALOG`. `tests/face_generation.rs` pins
the comparison in the emitted `Bind::new` and `serve`, and its order before
`Handler::serve`. `examples/cabin/consumer` attaches its runtime to the
generated `CATALOG`.

**History.** Until driftsys/ridl#381 no generated constructor compared anything,
which driftsys/ridl#448 recorded on 2026-09-21. The check waited first for a
computed catalog hash, driftsys/ridl#378, because a comparison of two
`CatalogHash([0u8; 32])` placeholders passes for every port, and then for the
decision on what a mismatch does, which ADR-0023 decision 8 took on 2026-10-04.

## The face is emitted by `ridl build` (2026-09-21)

driftsys/ridl#444 closed the gap the first form left: the face was generated by
a companion entry point no CLI called, so there was nothing to link against.

**The six design rules, numbered.** Every `interaction-face design rule N`
citation in the tree resolves against this list, which is why it is numbered
rather than written as prose.

1. **`write_emits` reaches the pipeline, not `generate`.** It runs the Rust
   backend through the backend contract (`src/contract.rs`), which calls
   `generate_pipeline_over`, the function `generate_pipeline` wraps. The
   pipeline entry point emits the face and the descriptors beside the payload
   types when the package's `[backend.rust] encodings` names a codec, so
   `ridl build --emit rust` then produces a package a consumer can link against
   without a second tool; without a codec it emits the types only. `generate`
   emits the types only.

2. **An interface the face cannot carry is skipped, and the rest of the package
   is emitted.** `generate_pipeline` walks interfaces one at a time rather than
   refusing the package, and leaves a note naming the interface, the reason and
   the story that removes the limit. The skip takes that interface's
   **descriptors** with it: `single_param_type`, `query_reply_type` and the
   contract-clause translator all live in the descriptor emitter and serve both
   halves, so an interface whose face cannot be built cannot have its
   descriptors built either. The decision as first written assumed the
   descriptors survive a skip; they cannot, and the note says what a consumer
   actually gets. No payload type is affected, and no other interface. An
   interface that nests the skipped one, in any package of the build, is refused
   rather than skipped: its descriptors and its face would name the nested
   interface's items, which no output holds. `ridl build --emit rust` refuses it
   with RIDL-168, which names the nested member, the nested interface and the
   reason, even when the outer interface has a reason of its own to be skipped.
   The pipeline called directly returns an error with the same three facts when
   the outer interface has no reason of its own to be skipped; when it has one,
   the pipeline skips it for that reason, as it skips any other interface. One
   function of the backend, `skipped_interfaces`, decides which interfaces are
   skipped, and both that refusal and the instances module read it.

   The note's owner line is chosen by the refusal that was raised, not by
   re-reading the interface. An interface can have a call-shape gap on one
   interaction and an untranslatable clause on another — the corpus's
   `veh.cluster.VehicleStatus` does — and reading the interface named the wrong
   story for it. A refusal neither owner claims, such as a `fixed` whose payload
   is not a named type, names no story rather than the nearest one.

3. **The manifest selects the codecs, and the port selects the encoding a face
   uses.** `[backend.rust] encodings` in the manifest names the codecs the
   generated package carries, and `--emit rust` alone emits the domain types
   only. The emitted codec and the descriptor's `Sizes` impl name the one built
   codec by its path, `::ridl_rt::encoding::FlatBuffers` (until 2026-09-29
   through a `pub type Wire` alias; see "The encoding and the ports"); the face
   names `P::Encoding` instead. No flag selects an encoding: a flag is one value
   for a whole build, but the codecs a package carries are a property of the
   package and are set per backend in the manifest beside the backend's other
   settings, and the encoding a face uses is a property of the transport, which
   is the port. A `--wire` flag would also be a CLI surface that a manifest key
   already covers. The schema emits stay on `--emit`. ADR-0018 decisions 4 and 5
   carry the amendment, and its decision 15 the port rule.

4. **A cross-package reference resolves, and the codec is no longer withheld for
   it** (driftsys/ridl#467). `Ctx` carries the other packages of the build and
   the codec resolves a reference through them. The half the gap did not state:
   a foreign owner is written as a path through the module tree `ridlc` writes
   rather than as a bare identifier, and the items such a path names — `check`,
   every `__ridl_fb_*` function, and the generated view struct's fields — are
   `pub(crate)` rather than private, because a generated caller may now sit in
   another module of the emitted crate. The emitted crate is one crate per
   build, so `pub(crate)` reaches every generated caller and adds nothing to the
   crate's public surface. This deliberately does **not** settle open item 2 of
   the 2026-09-20 codec design note — whether `check` is `pub`, for a consumer
   validating a value it did not build, is a surface commitment the public
   surface would take, and `pub(crate)` does not take it.

   Resolution depends on what the caller hands the codec. `generate_pipeline`
   handed no other package resolves none, so a type reaching another package is
   still withheld a codec there and the withheld note says so. `generate` and
   `generate_with` emit no codec, so they withhold nothing and write no note.
   `ridl build --emit rust` hands the build, so nothing is withheld for that
   reason. `docs/design/flatbuffers-codec.md` carries the detail.

5. **A package whose declaration or interface is named `Wire` is refused**
   (driftsys/ridl#476). Both land at package scope — a declaration as its own
   item, an interface as the descriptor emitter's identity struct — so either
   collides with the emitted `pub type Wire = …`. `generate_face_with` and
   `generate_pipeline` both refuse rather than emitting the collision. The walk
   is over `shapes()`, the complete set of interface bodies, and skips a
   service's inline shape, for which no identity struct is emitted.

   _Superseded on 2026-09-29 by the
   [generated-name collision design](../technotes/rust-backend-name-collisions.md),
   decision 5 (driftsys/ridl#588): the alias is removed, every site that named
   it writes `::ridl_rt::encoding::FlatBuffers`, `refuse_wire_collision` is
   deleted, and a package whose declaration or interface is named `Wire` builds
   and compiles. The rule is that a name the backend chose never refuses a
   package._

6. **The proof runs what the CLI wrote.** `crates/ridlc/tests/cabin_example.rs`
   builds `examples/cabin/`, compiles the emitted crate and
   `examples/cabin/consumer/src/main.rs` against it with plain `rustc`, runs the
   program, and requires one round trip of each of a signal, an event, a command
   and a query through the generated face over `ridl-loopback` — since the two
   clients, the command and the query through both clients. What is new is the
   path rather than the running: other proofs run generated code, but each runs
   the backend's own output inside this workspace. This one runs what the CLI
   wrote, linked as a separate crate into a separate process. It does not
   establish identity — the round trip is symmetric, so a wrong `InterfaceNo`,
   ordinal or catalog hash would be written and read back consistently;
   `descriptor_generation.rs` pins those.

## The two clients and `serve` (2026-09-27 and 2026-09-28)

The two clients and `serve` landed in two changes to `src/face.rs`, with the
`ridl-rt` 0.3.0 release between them, because the second needed `block_on` from
a published crate. The first (2026-09-27) emitted the async `Client`, the named
futures and `serve`, made the poll face `pub(crate)` under names of its own,
restated RA-20 in the module documentation, added `Siren` and `Valve` to the
fixture, and rewrote `examples/cabin/consumer` onto the async client; it was the
one breaking step for a consumer of generated code. The second (2026-09-28)
emitted the `blocking` module, made the emitted manifest's `std` feature forward
to `ridl-rt/std`, added the blocking round trips to the consumer, rewrote this
record from the design note, and archived the note, the plan and the lane
driver. The sections above describe the face as both left it, with the later
fixes that cite their own issues; nothing in them describes a face the fixture
does not hold.

## driftsys/ridl#580: the fixed methods behind traits (2026-09-28)

One change to `src/face.rs` and `src/face/blocking.rs`, with `ridl-rt`'s `face`
module in the same pull request, before the 0.4.0 release that carries both: the
fixed methods of the three faces became methods of
`ridl_rt::face::{Bind, Events, Timeout, Publish}`, the derived
`subscribe_<event>` and `invalidate_<signal>` became methods of a `Subscribe`
and an `Invalidate` trait generated inside each interface module, each interface
module gained a `prelude`, and the blocking client's calls into the async one
were rewritten through the traits' paths. `tests/face_compile.rs` gained one
case per colliding name and one consumer of two preludes;
`tests/face_generation.rs` moved its exact-text assertions onto the trait impls;
`tests/interaction_face.rs` and `examples/cabin/consumer` gained their `use`
line. It is the one breaking step for a consumer of generated code since the two
clients: a consumer with no `use` of a prelude gets E0599 on every fixed method.
ADR-0023 decision 7 and ADR-0021 decision 19 record it; the design note is
archived as
[`2026-09-28-face-fixed-methods-traits-design.md`](../archive/2026-09-28-face-fixed-methods-traits-design.md).

## The crate paths and the payload buffers (driftsys/ridl#487)

**The crate root of a single-package build gains no re-export.** The path a
consumer writes repeats what the crate name already carries —
`veh_cabin::veh::cabin::cabin::Client` repeats `veh` and `cabin` — and the cure
proposed for it was a re-export at the crate root, emitted when the build holds
exactly one package. That is declined, because the re-export's presence would
depend on a property of the build rather than on the package being built: a
consumer writes `veh_cabin::cabin::Client`, someone adds a second, unrelated
package to the workspace, and the short path disappears from a change that has
nothing to do with the package the consumer uses. A generated API that changes
shape because of its neighbours is worse than one that is verbose. The
repetition is also not this emitter's to remove: it comes from the crate name
being derived from the package name, so if the verbosity is worth addressing,
the place is how `ridlc` names the crate and its module tree, for every
workspace alike, and not a special case for one.

**Every face method sizes its payload buffer from `MAX_SIZE` and puts it on the
stack.** That follows from two decisions the records already hold: the methods
of a signal, an event, a command and a query allocate nothing for the buffer
([ADR-0021](../decisions/ADR-0021-ridl-rt-0.1-api-and-release.md); the server
object does allocate the slot of a stream or an upload when it starts one), and
the declared bound is the buffer size
([the codec design](flatbuffers-codec.md)). The face carries a method, and so a
`BUFFER`, for a signal, an event, a command and a query only; a fixed is
provisioned, not interacted with, so the face has no method for it,
`MAX_BUFFER_SIZE` counts no fixed, and its payload, up to 65,280 bytes, is read
through the view in place. Every other payload keeps its default ceiling, 16,128
bytes or less, unless a `[limits.interaction]` entry raises its member, so
generated code puts no `BUFFER` larger than 16,128 bytes on the stack for a
member that keeps its default. A member raised above 16,128 bytes, up to 65,280,
pays for its own stack buffer: a target with a small stack uses the encode API
that takes a caller's buffer, or does not raise the member
([ADR-0030](../decisions/ADR-0030-transfer-and-bound-limits.md) decision 5). The
face itself refuses no payload for its size: the one refusal on send is the
port's `TooLarge { cap }`, which the runtime raises against the member's limit
(ADR-0030 decision 19) and the face returns unchanged, as it returns every port
error. A reply the port refuses with `SettleError::TooLarge` is settled again
`corrupt`, so that the claim does not stay unsettled, and the dispatch pass
continues with the next claim. A claim whose arguments do not fit
`MAX_BUFFER_SIZE` is a different case: it is settled `corrupt` without being
read
(`round_trip_an_oversized_claim_is_settled_corrupt_and_the_claim_behind_it_is_served`
in `crates/ridl-backend-rust/tests/interaction_face.rs`). The two ways to a
smaller frame are named here so that a consumer on a target with a smaller stack
finds them stated: a caller-supplied buffer variant of each method, which is the
shape `dispatch` already has, or a runtime that hands the face a buffer it owns.
Neither is built.

**A bounded collection is a plain field, not a newtype.** A field declared
`labels : [Label; 1..16]` is emitted as a `Vec`, so a value that breaks the
declared bound is representable; the generated `encode` refuses it with
`Rule::Length`, the same rule the verifier reports, so it does not reach the
wire (driftsys/ridl#829). Making it unrepresentable instead, by emitting a
newtype with a checked constructor, is declined (driftsys/ridl#889). A named
constrained type — `type Serial : string [4..8]` — is a newtype because the
author named it, and an author who wants a collection checked at construction
declares a named type for it. The bound of `[Label; 1..16]` belongs to the
field, and no type carries it, so the newtype would need a name this emitter
invented: one the author never wrote, cannot change, and would meet in its own
code, its rustdoc, every diagnostic and the frozen surface.
[ADR-0016](../decisions/ADR-0016-schema-projection-and-the-name-transform.md)
pins the name transform so that this emitter does not invent names. The cost
accepted is that such a value is refused when it is encoded rather than when it
is built.

## Nested members

An interface that declares a nested member
([ADR-0037](../decisions/ADR-0037-nested-interface-members.md)) lists every
instance of the member in `Interface::NESTED`, and its face reaches each
instance of a member whose interface has a signal, an event, a command or a
query that the face of that interface carries
([ADR-0038](../decisions/ADR-0038-nested-members-rust-face.md)). Every item the
outer face holds for a nested member covers those members only, so a member with
a stream form outside the face, such as a query from bytes to bytes, is absent
from the holder as it is from the face of its interface. For every nested
interface, of the same package or of another one, the backend reads the forms of
a member with two or more streams from `NestedTargetMember.streams`. A member
whose interface has `fixed` members only, or no member the face carries, gets no
accessor. The fixture is
`crates/ridl-backend-rust/tests/fixtures/nested_face.ridl`, its face is checked
in as `tests/generated/nested_face.rs`, and `tests/nested_face.rs` runs it over
`ridl-loopback`.

- **A marker type per nested member.** For `slots : [Widget; 5]` of `Screen` the
  descriptors hold `ScreenSlots`, a unit struct with a `NestedMember` impl whose
  `Outer` is `Screen`, whose `Iface` is `Widget` and whose `INSTANCES` lists the
  five interface numbers in index order; `slot0` gets `ScreenSlot0` with one.
  The struct is `pub` under `#[doc(hidden)]`, `pub(crate)` for an `internal`
  interface, and is claimed in the name-collision tables like a member
  descriptor. A program names it only to build a `ridl_rt::contract::Instance`
  of the member.
- **The number is held by value.** Every `Client` and `Publisher` holds its
  interface number in a private `iface` field that `new` sets from the type's
  `NUMBER`; every read, subscription, send, re-send, event wait, write and raise
  uses it. A view of an instance is the nested interface's face built with the
  instance's number by a crate-private constructor.
- **Accessors.** For `slots : [Widget; 5]` a face has
  `pub const SLOTS: usize = 5` and `fn slots(&self, index: usize)`, which
  returns `None` when `index` is `SLOTS` or more; for `slot0 : Widget` it has
  `fn slot0(&self)` and no count constant. The `Client` has an accessor for each
  member whose interface has a signal, an event or a call, and returns
  `widget::Client<ridl_rt::port::Borrowed<'_, P>>`. The `Publisher` has one for
  each member whose interface has a signal or an event, and returns
  `widget::Publisher<Borrowed<'_, W>>`. The blocking module is emitted when the
  outer interface has an event, a command or a query with a plain reply (an
  upload with a plain reply adds blocking `serve` only), or a nested member's
  interface has an event or any call, streamed calls included; its `Client` has
  the async client's accessors. An accessor returns
  `widget::blocking::Client<Borrowed<'_, P>>` with its own timeout when the
  nested interface has an event or a call that has no stream parameter and no
  streamed reply, and the async view otherwise, so a nested interface with a
  stream query alone gets a blocking `serve` and an accessor that returns the
  async view. The instance number is read from `Interface::NESTED`, never
  computed from the index.
- **A face with views holds its port in a `RefCell`**, as the upload client
  does, and each view borrows the cell for one port call at a time, so several
  views of one face are open at the same time. Such a `Client` or `Publisher` is
  therefore not `Sync`. A view's `commit` calls `SignalWriter::commit_interface`
  with the instance's interface number, so it publishes only that instance's
  staged changes when the port overrides `commit_interface` (the default body
  calls `commit` and publishes everything staged). A top-level publisher's
  `commit` calls `SignalWriter::commit`, which publishes everything staged on
  the port, through the publisher and through each of its views
  (driftsys/ridl#1518). The outer `Publisher` implements `Publish`, and so has
  `commit`, when the outer interface declares a signal of its own or any nested
  member's interface does.
- **Events.** The outer `Event` enum gains `Slots(usize, widget::Event)` and
  `Slot0(widget::Event)` for a member whose interface has an event, and an
  `Event` enum with such a variant derives `Debug`, `Clone` and `PartialEq`
  only. The outer event poll routes an occurrence by its interface number, and
  `next_event` waits on the outer number and on each instance number of such a
  member. A view's `next_event` fails at once with `ReadError::Borrowed`; a view
  subscribes an instance's event, and the occurrence arrives on the outer face.
  `Subscribe` of the outer face covers its own events only.
- **The provider.** `Provider`, `dispatch` and `serve` are emitted when the
  outer interface has a command, a query or a stream member, or a nested
  member's interface has a command or a query. The outer `Provider` gains, for
  each nested member whose interface has a command or a query, an associated
  type bounded by the nested `Provider` and an accessor
  (`fn slots(&mut self, index: usize) -> &mut Self::Slots`,
  `fn slot0(&mut self) -> &mut Self::Slot0`). `serve` registers the outer number
  when the outer interface has a call of its own, and each instance number of a
  member whose interface has a call; `dispatch` routes a claim by `claim.iface`
  to the outer methods, to the nested dispatch on the provider the accessor
  returns, or to `UnknownInteraction`.
- **The private trait.** Each face module declares `__RidlFace<E>`, a `pub`
  trait in the module's `pub(crate)` module `__ridl_face`, so that a public impl
  of another face can name it in its bounds. It is implemented for the
  interface's marker type, and through it the outer face registers an instance's
  signal checks, decodes its events and dispatches its claims. A generic outer
  item names one predicate per nested interface and never a nested payload type.
- **Sizes.** The outer interface's `MAX_BUFFER_SIZE` is the largest of its own
  call payloads and of each nested interface's `MAX_BUFFER_SIZE`, and its
  `EVENT_SOURCE_BUFFER_SIZE` the largest of its own event payloads and of each
  nested interface's `EVENT_SOURCE_BUFFER_SIZE`; a signal counts in neither.
  `RESERVATIONS` stays parallel to `MEMBERS`.
- **Streams and uploads.** A nested member whose interface has a stream member
  or an upload is generated. The client view of an instance sends its stream and
  upload calls under the instance's interface number, through
  `ridl_rt::port::Borrowed`, which implements `StreamCaller`; the outer `Client`
  asks for `StreamCaller` when a nested interface needs it. The outer `Streams`
  holds one `Streams` of the nested interface for each instance, so that the
  same member can stream on two instances at once and neither answers `Busy`;
  `dispatch` routes a claim by its interface number to the `Streams` of that
  instance, and `serve` drives, starts and stops each of them. Each poll of
  `serve` calls the provider accessor of every instance of a nested member whose
  interface streams, to drive that instance, whether or not a stream runs on it,
  so such an accessor has to be cheap and free of side effects. The outer
  `__RidlFace` reaches the `Streams` of a nested interface through a generic
  associated type, because the model does not carry the payload types of an
  interface of another package, so the outer face cannot name that struct. Each
  instance runs under a fresh budget of 32 steps for each poll. One budget
  shared by all instances starved the later instances and their claims. A
  rotation of the first instance served would avoid that, but it needs state
  that survives between polls; the count of instances is static, so a poll stays
  bounded without it. The blocking client has no streamed member, as for any
  interface. The TypeScript client also generates the streams and uploads of a
  nested interface
  ([the codec table record](ts-codec-table.md#the-client-class), D-36).
- **Memory of the stream slots.** Every instance of a nested member has its own
  stream slots, in the outer `Streams`. An idle slot is one pointer and holds no
  buffer (driftsys/ridl#1554). The start of a stream or an upload allocates its
  slot: a byte or text stream and an upload of bytes or text with a buffer of
  the member's limit, 16,128 bytes by default, and a stream of named elements
  with a buffer for one element. The end of the stream or the drop of the server
  object frees it; a duplex call keeps the upload buffer until its reply stream
  ends. A face with a stream or an upload therefore needs an allocator. A
  `no_std` program with no global allocator does not build with the generated
  crate: rustc reports `no global memory allocator found but one is required`.
  Running out of memory there aborts, as for the `String` and `Vec` that a
  request decodes to. The server object therefore grows by pointers and by the
  other fields of each instance, not by buffers. The sizes below are
  `size_of_val` of the value that `serve` returns, over the handler of
  `ridl-loopback` and the providers of
  `crates/ridl-backend-rust/tests/nested_streams.rs`, on a 64-bit target
  (aarch64 macOS), for the fixture `tests/fixtures/nested_streams.ridl`, whose
  `Widget` has three stream queries and one byte upload: `Widget` 208 bytes,
  `Screen` with three widgets 296, `Wall` with 16 widgets 816 and `Hall` with 33
  widgets 1,496. The test `an_idle_server_object_holds_no_stream_buffer` of that
  file bounds `Widget` at 512 bytes and each further instance at 128, and prints
  the sizes
  (`cargo test -p ridl-backend-rust --test nested_streams -- --nocapture server_object`).
  The sizes follow the target, the port type, which the server object holds by
  value, and the claim buffer, sized for the largest argument or reply payload
  of the interface in the port's encoding. The server object holds `&mut` of the
  provider, so they do not follow the provider type, and the provider's `Source`
  and `Consumer` types are inside the slots. The start of a stream or an upload
  can need more stack than an idle poll, by about the size of the buffer in
  release and about twice that in debug. The measured case is a byte reply
  stream, `query raw(): <bytes>`, with the default limit of 16,128 bytes and no
  upload, over `ridl-loopback`, on aarch64 macOS with rustc 1.98.1: a `Serve`
  poll that starts the stream used about 17 KB of stack in release and about 35
  KB in debug. In the same case an idle poll used under 1 KB in release and
  about 4 KB in debug, and a poll refused `Busy` under 2 KB in release and about
  7 KB in debug. An upload and a duplex call were not measured. These are not
  fixed costs: they depend on the toolchain, the profile and the provider, and
  where the compiler builds the slot directly in its box a start needs much
  less. Sharing a pool of buffers among the slots is not built.
- **Refusals.** `ridl build --emit rust` refuses with RIDL-168 a nested member
  whose interface the emitter skips. The backend called directly returns an
  error for that case, and for the mismatch of instances named at the end of
  this bullet, except for an outer interface that it skips for a reason of its
  own, which it skips with its note (rule 2 of "The face is emitted by
  `ridl build`" above). `generate_pipeline` also takes the other packages of the
  unit and refuses a nested interface of another package that the emitter skips;
  the plugin path (`generate_pipeline_over`) receives the model of one package,
  and what `ridlc-gen-rust` does about that is in
  [the reference plugins](codegen-plugins.md#5-the-reference-plugins). A nested
  member whose instances in the model are not as many as its count is refused by
  `nested_refusal`, whether or not its interface streams.

## What is provisional

| Placeholder                                                                                    | Replaced by                                  |
| ---------------------------------------------------------------------------------------------- | -------------------------------------------- |
| The narrow contract-clause translator (`src/clauses.rs`)                                       | driftsys/ridl#704                            |
| The command-settled-before / query-settled-after ordering, pinned only by exact-text assertion | a test over `ridl-loopback`, not yet written |

**The hand-written payload row was retired on 2026-09-21**, by design note D-11
of [the FlatBuffers codec record](flatbuffers-codec.md). It read "the
hand-written `Payload<ReprC>` implementations", and it was blocked twice over:
the codec wrote a `Payload<FlatBuffers>` only for a declaration the projection
minted a root table for, which was a `struct` or a `union`, while this face's
payloads are four named scalars and one enum beside one struct. ADR-0019
decision 8 gave every declaration a root, and D-11 made the face name `Wire`.
The hand-written module is deleted, and the round trips run over the generated
codec and `ridl-loopback`.

**The `dispatch` binding row was retired on 2026-09-28**, by driftsys/ridl#570.
It read "`dispatch` binding the ridl parameter name beside its own locals";
`dispatch` now binds a claim's decoded argument as `__arg`.

**A member named like a fixed method of the face was never a row here**, and
compiled to rustc E0592 until 2026-09-28, when driftsys/ridl#580 moved the fixed
and derived methods behind traits (ADR-0023 decision 7, the section "The
consumer face" above). Two collisions of the same class outside the face were
closed on 2026-09-29 by the
[generated-name collision design](../technotes/rust-backend-name-collisions.md):
`<Struct>FbView::bytes` against a field whose accessor is `bytes`
(driftsys/ridl#587) — `bytes` is a method of `ridl_rt::payload::View`, ADR-0021
decision 20 — and the package module's `Wire` against a type or an interface
named `Wire` (driftsys/ridl#588) — the alias is removed, "The encoding and the
ports" above.

## Trace

- Roadmap: `docs/ROADMAP.md`
- Tracking issues: driftsys/ridl#393, driftsys/ridl#444, driftsys/ridl#515,
  driftsys/ridl#485 (the call-shape findings the two clients close)
- Binds: [ADR-0018](../decisions/ADR-0018-runtime-core-and-generated-surface.md)
  decision 15;
  [ADR-0020](../decisions/ADR-0020-third-encoding-runtime-layering-and-plugin-system.md)
  decisions 1, 5, 6 and 7;
  [ADR-0021](../decisions/ADR-0021-ridl-rt-0.1-api-and-release.md), decisions 13
  to 18 for the items the futures poll;
  [ADR-0023](../decisions/ADR-0023-interaction-face-generation.md) — the
  generation decisions specific to this face, decision 6 for the call surface
  and decision 8 for the catalog check
- Depends on: `crates/ridl-rt` 0.4.0 (`Wakeable`, `Interest`, `ClientError`,
  `ProviderError`, the `std` feature's `block_on`, and since 0.4.0 the `face`
  traits, ADR-0021 decision 19); the IR's provisional interface numbering (the
  lock design's L4, driftsys/ridl#391)
- Replaced later by: driftsys/ridl#704 (the clause translator). The `podbuf`
  size table is built. The payload stand-in, the test-only ports, the zero
  catalog hash, the `None` `flatbuffers` size column (now the
  `Sizes<FlatBuffers>` table) and the unemitted catalog check are already
  replaced
- Reasoning trail (archived):
  [`2026-09-15-lane-m-driver.md`](../archive/2026-09-15-lane-m-driver.md),
  [`2026-09-16-interaction-face-v0-design.md`](../archive/2026-09-16-interaction-face-v0-design.md),
  [`2026-09-17-interaction-face-v0-plan.md`](../archive/2026-09-17-interaction-face-v0-plan.md);
  [`2026-09-25-lane-f-driver.md`](../archive/2026-09-25-lane-f-driver.md),
  [`2026-09-25-async-face-design.md`](../archive/2026-09-25-async-face-design.md),
  [`2026-09-25-async-face-plan.md`](../archive/2026-09-25-async-face-plan.md)
- `crates/ridl-backend-rust/src/descriptors.rs`, `src/face.rs` and its
  submodules under `src/face/`, `src/clauses.rs`, `src/lib.rs`
  (`generate_face_with`, `generate_pipeline`) — the emitter as built
- `crates/ridl-backend-rust/tests/fixtures/interaction_face.ridl`,
  `tests/generated/interaction_face.rs`, `tests/interaction_face.rs`,
  `tests/interaction_face_regeneration.rs`, `tests/support/doubles.rs` — the
  fixture, the checked-in output, the round trips, the regeneration guard and
  the port doubles; the ports the round trips run over are
  `crates/ridl-loopback/`
- `examples/cabin/consumer/src/main.rs`, `crates/ridlc/tests/cabin_example.rs`,
  the `demo` and `compat-check` recipes of `justfile` — the emitted crate built,
  linked and run outside this workspace's own crates

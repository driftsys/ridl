# ADR-0021 — The `ridl-rt` 0.1 API: identity, the proof type, the port dispositions, and the release policy

## Status

Accepted — 2026-09-14. Scope: the decisions that fixed `ridl-rt` 0.1.0's public
API where the earlier records left a choice open — the identity types, how a
port binds to a catalog, what a failed `require`/`ensure` clause carries, the
duplicate-suppression and invalid-event-payload dispositions of
driftsys/ridl#308 and #309, the proof type that keeps decoding safe with no
`unsafe`, the cargo features, the exhaustiveness split of the error enums, and
the release and versioning policy. It binds every consumer of `ridl-rt`: the
Rust codegen (roadmap epic E11's later stories), the two runtimes
(`ridl-loopback`, story E11.15 since the split of 2026-09-20; and
`ridl-transport-ws`, story E11.9), and the ridl reference finalization pass
(story E14.2).

Written from lane A of the 2026-09-13 step-1 coordination (driftsys/ridl#328),
which built `crates/ridl-rt`. The reasoning trail, including the "Alternatives
considered" table below, is
[`docs/archive/2026-09-13-ridl-rt-v0.1-design.md`](../archive/2026-09-13-ridl-rt-v0.1-design.md)
(sections R-1 to R-12); the crate's architecture — its six unconditional modules
(seven once story E11.18 lands `correlate`, the 2026-09-26 amendment's decision
15), the one the `flatbuffers` feature adds since 2026-09-20, the one the `std`
feature adds since 2026-09-25, and their full type and trait surface, as built —
is [the `ridl-rt` design record](../design/ridl-rt.md).

Sebastien approved the spec these decisions come from before it merged
(driftsys/ridl#332), and decided decision 4 himself during the review of
driftsys/ridl#348. The API revision driftsys/ridl#351 settled decision 9
(`#[non_exhaustive]` on `Transport` and the seven port error enums) and the
`CallError` argument of `Handler::settle`, both decided by Sebastien. Where the
lane's driver first took a choice under his delegation, the decision's own text
says so.

It does not restate
[ADR-0020](ADR-0020-third-encoding-runtime-layering-and-plugin-system.md)
decision 5, which already fixes the crate's module list and its rename of
`strata` to `error`, nor [ADR-0007](ADR-0007-e1-execution.md) decision 14, which
fixes the crate's version number, its tag, and that creating the tag and running
`cargo publish` are maintainer acts. This record adds the policy those mechanics
did not need to state: what counts as a breaking 0.x change.

**Amendment (2026-09-20) — decisions 11 and 12.** An assessment of the generated
interaction face and the ports, made on 2026-09-20 over `main` at 2bcbab8, found
two gaps this record had left: nothing except a runtime's own type implements a
port trait, so a face can be built over a runtime's port and over nothing else;
and nothing stated whether a port may be sent to another thread or shared
between threads, so the answer would have been fixed by whichever concrete type
story E11.9 shipped. Decisions 11 and 12 answer them. Sebastien took both on
2026-09-20; the working note they come from and his disposition of it are on
driftsys/ridl#429, as its items D-2 and D-3, and decision 12's aggregate handle
is a second amendment he took there the same day. Decision 12 changes no API in
this crate; decision 11's impls land in the `ridl-rt` change that follows this
record, which also gives the crate-level rustdoc its matching paragraph. Until
that change merges, this record describes impls `crates/ridl-rt/src/port.rs`
does not yet contain.

**Amendment (2026-09-26) — decisions 13 to 18, decision 8 folded, decision 11
corrected, open questions 5 and 6.** Lane F's design note,
[`2026-09-25-async-face-design.md`](../archive/2026-09-25-async-face-design.md),
designed the substrate the generated async client of
[ADR-0023](ADR-0023-interaction-face-generation.md) decision 6 polls: a keyed
wake source on a port, a correlation table, and the errors a call and a `serve`
return. Sebastien disposed of its fifteen decisions on its pull request on
2026-09-26; decisions 13 to 18 record F-1, F-5, F-6, F-8, F-9 and F-13 of that
disposition, and the items the reviews of driftsys/ridl#519, #522 and #523 left
for this amendment on driftsys/ridl#509. Decisions 13, 14, 15 and 16 land in
stories E11.16 and E11.18; until they merge this record describes items
`crates/ridl-rt/src/port.rs`, `error.rs` and a `correlate.rs` do not yet
contain. Decision 17 ratifies what E11.19 built. The same day, story E11.16's
re-land (driftsys/ridl#551) amended decision 5 in place: a dropped handler's
unsettled claim is returned to the waiting calls and presented again, and
amended decision 13 in place: one waker per kind of key, and a same-task
registration is a refresh.

**Amendment (2026-09-28) — decision 8.** driftsys/ridl#568 bounds one poll of
the generated `Serve` to 32 claims, after which the future wakes itself. A frame
loop that polls with `noop_waker` loses that wake, so decision 8 gains a third
`task` function, `flag_waker`, whose wake the loop can read. Sebastien took the
decision during the review of driftsys/ridl#584. A 2026-10-07 note: decision 22
adds a second user of the `std` feature, the `trace` module's propagation hook,
so `task` is no longer the only module that links the standard library.

**Amendment (2026-09-28) — decision 5 amended: `ReadError::ShortClaim`.** A
claim whose argument bytes exceed the buffer a provider passes to
`Handler::next_claim` was reported as `ReadError::Short`, which carries no
`ClaimId`, so the generated `serve` could not settle it: it resolved to
`ProviderError::Claim`, and every claim queued behind the oversized one stayed
unserved (driftsys/ridl#569, found in the review of driftsys/ridl#566).
`ReadError` gains `ShortClaim { claim: ClaimId, needed: usize }`, which
`next_claim` returns in place of `Short` and which does not consume the claim;
`Handler::settle` accepts that id, with any outcome, although the claim's
arguments were never read. An added variant of a `#[non_exhaustive]` enum
(decision 9), so every consumer still compiles; a hand-written provider that
matched `Short` from `next_claim` to resize and read again now receives
`ShortClaim` in its `_` arm and must match the new variant instead, which is the
one behaviour change. Sebastien took the decision on 2026-09-28.

**Amendment (2026-09-28) — decision 19: the `face` module, and the 0.4.0
release.** The generated face's fixed methods move from inherent impls onto
traits ([ADR-0023](ADR-0023-interaction-face-generation.md) decision 7,
driftsys/ridl#580), and the traits live here, in an eighth unconditional module
`face`, so that the two clients and the publisher of every interface implement
one vocabulary and a generic consumer can name `new` and `commit`. An addition
under decision 10, released as 0.4.0 with the workspace because the backend
change that needs it is breaking; Sebastien confirmed the release and its
publication on 2026-09-28. The design note is
[`2026-09-28-face-fixed-methods-traits-design.md`](../archive/2026-09-28-face-fixed-methods-traits-design.md).

**Amendment (2026-09-29) — decision 20: `payload::View`.** A generated view's
`bytes` moves from an inherent method onto a trait in this crate, so that a
field whose accessor is named `bytes` does not meet it (driftsys/ridl#587). An
addition under decision 10, to be released with the workspace as 0.5.0 because
the backend change that needs it breaks the generated API. The design note is
the
[generated-name collision design](../technotes/rust-backend-name-collisions.md)
(driftsys/ridl#583, #587, #588). The same note removes the generated
`pub type Wire` alias decision 7's 2026-09-21 addendum describes; that addendum
carries a dated note.

**Amendment (2026-10-06) — decision 21: `trace`.** A call or an event that
crosses a process boundary carries an optional trace context, so that a trace
follows it from the sender to the receiver (driftsys/ridl#752). The send methods
`Caller::command`, `Caller::query` and `EventSink::raise` gain a last argument,
and `Claim`, `RawOccurrence` and the `ReadError::ShortClaim` variant gain a
field. This is a breaking change under decision 10, because every `Caller` and
`EventSink` implementer changes, every struct literal of `Claim` or
`RawOccurrence` gains a field, and every `ShortClaim` literal or pattern that
names its fields without `..` gains one. It is to be released with the workspace
as 0.6.0. `TraceContext` joins the named-field structs that decision 10 lists as
unable to gain a public field without a breaking change, so that list now holds
sixteen. The design note is
[`2026-10-06-trace-context-propagation-design.md`](../archive/2026-10-06-trace-context-propagation-design.md)
(driftsys/ridl#752).

**Amendment (2026-10-07) — decision 22: `trace::Propagation`.** The application
needs a place to connect its telemetry library to the trace context, so that a
generated crate can send the context of the current span and make a received
context the parent of a claim span (driftsys/ridl#754). `ridl_rt::trace` gains,
under the `std` feature, the `Propagation` trait, the `AlreadySet` error and the
functions `set_propagation` and `propagation`. This is an addition under
decision 10, with no dependency and no `unsafe` code. Nothing calls the hook in
this version: the generated face still passes `None`. The `trace` module is now
the second module that links the standard library under `std`.

**Amendment (2026-10-10) — decisions 10, 11, 17 and 19: the size table, the
payload buffers and `port::Encoded`.** The sizes a generated crate holds move
from `EncodedSizes` and `Payload::MAX_SIZE` alone to a per-encoding table,
`contract::Sizes<E>`, and each payload carries its own zeroed buffer. A port
states the encoding it carries through the new `port::Encoded`. This is a
breaking change under decision 10, to be released with the workspace in
`ridl-rt` 0.9.0 (the next minor release after 0.8.0). The change is tracked as
driftsys/ridl#801; the as-built record is
[the `ridl-rt` design record](../design/ridl-rt.md). A second break of the same
work, the generated face's `Encoded` bound and `ridl-loopback`'s new type
parameter (decision 11's 2026-10-10 amendment), ships in 0.10.0.

Amended 2026-10-11 by [ADR-0029](ADR-0029-stability-policy.md): the public API
of `ridl-rt` and the minimum Rust version of decision 10 are frozen surfaces
from 0.10.0, checked by `just freeze-check`.

**Amendment (2026-10-12) — decision 11: `port::Encoded` forwards for `&P`.**
`Encoded` is also implemented for a shared reference, in the same form as the
`&mut P` impl. This is a breaking change under decision 10 for a crate that
implemented `Encoded` for a shared reference to a type that itself implements
`Encoded`, or to a generic type that can. It is tracked as driftsys/ridl#855 and
is made before 0.10.0 freezes the runtime crates.

**Amendment (2026-10-12) — decision 9: a `contract(InvalidValue)` outcome
decoded from a frame carries no type name.** `payload::Violation.type_name`
becomes `Option<&'static str>`: `None` only for a `contract(InvalidValue)`
outcome decoded from a frame, because the frame carries only the `Rule` (the
frame specification §9.6) and a `no_std` runtime cannot make a `&'static str`
from received bytes. It is `Some(<Type>)` for a violation the generated code
detected, including a consumer's own detection on bytes received in a frame, and
for one an in-process transport delivered. Under decision 10 the change is
breaking: `Violation` is a struct whose fields are all public. A `Rule` variant
is added only together with a new frame version, although `Rule` is
`#[non_exhaustive]`. driftsys/ridl#350 item 12. Note (2026-10-12):
driftsys/ridl#909 corrected this amendment's heading and body in place. The
first version said `None` for any violation that arrived over a frame; the text
now limits `None` to a `contract(InvalidValue)` outcome decoded from a frame.

**Amendment (2026-10-12) — decision 10: every question of driftsys/ridl#350 is
settled.** Items 5 and 12 were settled earlier (driftsys/ridl#890; decision 9's
2026-10-12 amendment, driftsys/ridl#903 and #909). Item 13 was settled by the
2026-10-10 amendment: `PayloadInfo` has no `max_size`, so `Payload::MAX_SIZE` is
the one source of a payload's bound. Item 14 is a property of the generated
float grid check, which the typl reference §4.3 states and driftsys/ridl#654
implements; it needs no `ridl-rt` change, and driftsys/ridl#802 is closed with a
test of its example. `Watermark::seq` is removed, because `scan` never reads it
and each `Changed` entry carries its own signal's sequence number. Under
decision 10 the removal is breaking, and it is made before 0.10.0 freezes the
runtime crates. Items 15, 16 and 17 are decisions 12, 11 and 13.

**Amendment (2026-10-20) — decisions 8 and 10, and open item 3: the proto3
codec's items.** The `proto3` feature now enables a `proto3` module, the wire
helpers every generated `Payload<Proto3>` implementation shares, and `Malformed`
gains three variants. `Payload` and `Sizes` do not change: a proto3 type with no
finite size bound is refused at generation, as a FlatBuffers one is. Every item
is additive under decision 10, the crate still has no dependency in any feature
combination, and the view a proto3 codec returns is the verified bytes (open
item 3). Each decision carries the amendment in place; the as-built records are
[the `ridl-rt` design record](../design/ridl-rt.md) and
[the proto3 codec design record](../design/proto3-codec.md).

**Note (2026-10-30) — the default ceilings.** Under
[ADR-0030](ADR-0030-transfer-and-bound-limits.md) decision 16 as amended on
2026-10-30, `contract` gains `SIGNAL_EVENT_CEILING` (3,840), `CALL_CEILING`
(16,128), `FIXED_CEILING` (65,280) and `default_ceiling(kind)`, the default
ceilings of the catalog rule, which a transport reads to resolve the limit of a
member whose descriptor row carries none. They are additive under decision 10.
The crate gains no `PAYLOAD_CEILING` and no `EncodeError::TooLarge`: ADR-0030
decisions 3 and 4 were withdrawn before they were built, so decision 17 and the
note of 2026-10-20 stand, and a payload with no finite bound is still refused at
generation. The `TooLarge { cap }` of the four sending port errors now names the
member's limit: the limit a `[limits]` entry of the manifest gives it (ADR-0030
decision 12), else the default ceiling of its kind (ADR-0030 decision 19).
`ridl_core::limits` holds the same values, and a test in `ridl-backend-rust`
keeps the two equal.

**Amendment (2026-10-24) — decision 10: the minimum Rust version is 1.88.**
`ridl-rt` and the code the Rust codegen emits now require Rust 1.88 instead of
1.83 (driftsys/ridl#1047). The editions do not change. Decision 10 carries the
amendment in place; the approval of the break is recorded in
[ADR-0029](ADR-0029-stability-policy.md).

**Amendment (2026-11-04) — decision 23** adds signal check registration and
answers open item 4. A note on decision 17 extends its zero-bytes rule to every
`Invalid(_)` cause. It records the approved API and generated-crate break for
driftsys/ridl#526.

**Amendment (2026-11-22) — decisions 10, 11 and 19** mark the 2026-10-10 text
that says no port implements `Encoded` as superseded, and record the second
break of that change: the generated face's `Encoded` bound and the type
parameter of `ridl-loopback`, shipped in 0.10.0.

**Amendment (2026-11-30) — decision 1.** Decision 1 says that which connection a
catalog is attached to is assigned outside generated code. That stays true: the
caller chooses the source. A component's start-up code may now call four
provided methods of `ridl_rt::attach::Component`, which ask a `PortSource` for
ports; the source holds no session, connection set-up or retry, and whether a
call attaches is the source's own matter. `ridl-rt` holds that trait and no
attach, session or retry abstraction. The change adds `attach::PortSource`,
`attach::Provides`, `attach::Requires`, four provided methods on
`attach::Component` (`provide`, `require`, `producer_port`, `consumer_port`) and
three traits of `face` with no method: `Face`, which every generated face
implements, and `ProviderFace` and `ConsumerFace`, which name its side. It adds
items and changes none. The generated crate gains the impls of `Provides` and
`Requires` on the component markers, and the impls of `Face` on every face,
`ProviderFace` on each `Publisher` and `ConsumerFace` on each `Client` and
`blocking::Client`. [The `ridl-rt` design record](../design/ridl-rt.md) holds
the surface.

**Amendment (2026-11-30) — decision 11** adds the port trait `EventRaiseAt`, a
subtrait of `EventSink` whose `raise_at` takes the raise time of an occurrence,
and the variant `RaiseError::InvalidStamp` that it returns for a stamp later
than the runtime's clock or earlier than the previous stamp of the same event.
`ridl-rt-timed` sends a queued occurrence with it, so the stamp is the raise
time (driftsys/ridl#1500). The design record is
[the `ridl-rt` design record](../design/ridl-rt.md).

**Amendment (2026-12-09) — decision 11** adds the provided method
`Caller::expire_at(c, deadline)`, with a body that does nothing. It gives the
port the instant, on the port's clock, after which the outcome of a sent call is
the expired one. The port owns that outcome: a call whose outcome the port
returns is never replaced by an expired one that the caller computed. It is an
addition, so an existing `impl Caller` compiles, and the forwarding impl for
`&mut P` forwards it. A type that forwards `Caller` and does not forward the
method drops the deadline, and over a port that depends on the deadline the call
then has no expired outcome. `Factory::expiry_allowance` of
`ridl-rt-conformance` is an item with a default. The generated call futures that
use the method are in decision 6 of
[ADR-0023](ADR-0023-interaction-face-generation.md), and the contract is in
[the `ridl-rt` design record](../design/ridl-rt.md). The one behaviour change
for a runtime outside this repository is stated there. Tracked as
driftsys/ridl#1514.

**Amendment (2026-12-10) — decision 24: nested interface instances.**
[ADR-0038](ADR-0038-nested-members-rust-face.md) generates a Rust face for a
nested interface member. `contract` gains `NestedInstance` and the defaulted
constant `Interface::NESTED`, `attach` gains `InterfaceUse::instance`, and
`port` gains `Borrowed` and the variant `ReadError::Borrowed`. Every item is
additive under decision 10. Tracked as driftsys/ridl#1512.

**Amended 2026-12-19 — decision 24** adds `contract::NestedMember` and
`contract::Instance<N>`. `NestedMember` is a trait with the associated types
`Outer` and `Iface` and the constant `INSTANCES`, the interface numbers of the
instances of one nested member in index order. `Instance<N>` is the typed handle
of one instance: `Instance::new(index)` is a `const fn` that returns `None` for
an index of `INSTANCES.len()` or more, and `number` returns the interface
number. `Instance` is `Clone`, `Copy` and `Debug` for every `N`. Both items are
additive under decision 10. Tracked as driftsys/ridl#1538.

**Amended 2026-12-12 — decision 11** adds the provided method
`SignalWriter::commit_interface(iface)`. It publishes the changes staged under
one interface, with the rules of `commit`, and leaves the changes staged under
every other interface staged. A conforming runtime overrides it to publish only
the changes staged under `iface`. The default body calls `commit` and publishes
everything staged. It exists so that a runtime written before the method still
compiles, and such a runtime does not conform: the conformance test
`a_commit_of_one_interface_leaves_another_interface_staged` fails for it. It is
an addition, so an existing `impl SignalWriter` compiles, and the forwarding
impls for `&mut P` and `Borrowed` forward it. `ridl_rt_timed::Timed` is the
documented exception: it keeps the default by design, because it is a timing
wrapper that commits its whole port (ADR-0038). This amendment supersedes "No
port trait changes" in decision 24. Tracked as driftsys/ridl#1518.

**Amended 2026-12-16 — decision 11** adds the provided method
`SignalReader::tolerance(iface, ordinal)`. It returns the `contract::Tolerance`
that the port applies to the staleness bound of one signal, so that a layer
above the port reports `Stale` by the same rule. The default body returns
`Tolerance::EXACT`, the bound of the contract alone, so an existing
`impl SignalReader` compiles and keeps its behaviour. The forwarding impls for
`&P`, `&mut P` and `Borrowed` forward it. `Timing::staleness_bound`,
`Member::staleness_bound` and `Freshness::of` keep the exact bound, and the
functions that take a tolerance have the suffix `_with`. The rule and its
defaults are in
[the `ridl-rt` design record](../design/ridl-rt.md#the-consumer-tolerance). This
amendment also supersedes "No port trait changes" in decision 24, for
`SignalReader`. Landed in driftsys/ridl#1533.

**Amended 2026-12-22 — decision 24:** `port::Borrowed<'a, P>` implements
`StreamCaller` for a `P` that implements it, so that a view of a nested instance
can pull, push, end and abort a stream. Each of the four methods borrows the
cell for its own length and forwards unchanged. The impl is an addition under
decision 10. Tracked as driftsys/ridl#1516.

**Amended 2026-12-22 — decision 8:** a generated package with a stream member or
an upload needs an allocator for its server face (driftsys/ridl#1554).

**Amended 2026-12-23 — decision 12:** one participant may hold both sides of an
interface and is not excluded from what it sends, because a system can now
declare a component that requires an interface it offers
([rsdl reference](../specification/rsdl-language-reference.md) §3.2). The
`ridl_rt::port` module documentation states the rule in full and the `identity`
group of `ridl-rt-conformance` tests it; no signature changes.

**Amended 2027-01-01 — decisions 2, 3 and 11.** `Interface::HASH` and
`InterfaceUse::hash` carry the optional `InterfaceHash` of ADR-0014 decision 15.
A nested instance has no separate hash. The enclosing interface covers it.
`Component` requests consumer ports by interface through
`PortSource::consumer_for`, which defaults to the existing catalog request. A
runtime can use `port::ScopedPort` to report the program's catalog and restrict
a handle to one side of an interface and its instances. No runtime in this
workspace compares interface hashes yet
([driftsys/ridl#1537](https://github.com/driftsys/ridl/issues/1537)). The
[design record](../design/ridl-rt.md#a-port-is-bound-to-one-catalog) describes
the checks and the handle isolation they require.

## Context

`ridl-rt` 0.1 is the first crate a generated ridl package links and a runtime
implements. Its earlier records fixed the shape of the problem — six modules,
three payload encodings, ports over bytes rather than payload types — but left
several questions for the crate that actually had to compile: what identifies an
interface once the service slot model is gone (driftsys/ridl's
[identity studies](../archive/2026-09-12-interface-id-study.md) retired
`ServiceId`), whether a `require` or `ensure` failure carries a value nothing
yet has a type for, how two open issues about delivery semantics resolve for a
0.1 that ships before the engine does, and how a decoded value can be trusted
with no `unsafe` and no second verification pass.

## Decision

1. **An interface number is scoped by its catalog, not by a service, and is
   named `InterfaceNo`.** The note this crate refines called it `InterfaceId`
   and scoped it "per service" — a scope the
   [identity studies](../archive/2026-09-12-interface-id-study-2.md) retired.
   Under the catalog model, the value is a number: frozen from the lock file's
   `next` counter, or provisional and ordered after the frozen ones
   deterministically. `ServiceId` is dropped — nothing produces it, because a
   service has no number of its own — and there is no catalog slot type: which
   connection a catalog is attached to is assigned outside generated code. A
   provisional number is marked on the interface's descriptor
   (`Interface::PROVISIONAL`), not on the type, because it routes exactly like a
   frozen one and a flag bit would take width the next decision fixes.

   **Amendment (2026-11-30).** The sentence "which connection a catalog is
   attached to is assigned outside generated code" holds: see the Status
   section's amendment of the same date for the binds of
   `ridl_rt::attach::Component` that a component's start-up code calls with a
   `PortSource`, and for the impls that generated code emits.

2. **`Ordinal` and `InterfaceNo` are `u32`; `CatalogHash` is `[u8; 32]`,
   SHA-256.** The first is gate GW's width, which lane L posted on
   driftsys/ridl#328 and Sebastien approved on 2026-09-13; the IR already
   carries an ordinal as `uint32`. The second is taken from the catalog
   descriptor plan (driftsys/ridl#324), decided by the driver under Sebastien's
   delegation, because that plan is the record that computes the hash and a
   generated `Interface::CATALOG` and a catalog descriptor must carry the same
   bytes. **Fallback, recorded for E11.1:** if the frame specification finds
   that a frame header must fit in 8 bytes or fewer, or must carry these numbers
   in an existing 16-bit transport field, `Ordinal` and `InterfaceNo` become
   `u16` with a range check at lowering, while the IR and the descriptor keep
   `uint32`; that change ships as a 0.x minor release under decision 10 below.
   `CatalogRef` equality compares the name and the hash together, because the
   hash is computed over the interfaces, their numbers and the types they reach,
   and may not cover the package name.

3. **A port is bound to one catalog, checked once at construction.** Every
   interaction port has the supertrait `Attached`, and port methods address an
   interaction by `InterfaceNo` and `Ordinal` scoped to that one catalog. A
   generated client compares `port.catalog()` against its interface's `CATALOG`
   once, when it is built, rather than carrying the full
   `(catalog, interface, ordinal)` key and checking it on every call. A provider
   that spans two catalogs holds one port set per catalog; nothing atomic is
   lost, because generation is already per interface.

   **Amendment (2026-09-21) — the check is not emitted yet, and waits on E16.2
   (driftsys/ridl#378).** No generated constructor compares `port.catalog()`
   against its interface's `CATALOG`, and none has since the face first landed:
   `.catalog()` is called nowhere under `crates/ridl-backend-rust/`. The
   sentence above described a check the codegen never wrote, which
   driftsys/ridl#448 recorded. It is deferred rather than written now because
   the descriptor emitter still writes `CatalogHash([0u8; 32])` as a
   placeholder, so the comparison would hold two zero hashes against each other
   and pass for every port, of every catalog — a check with no power, in a place
   where its presence would read as a guarantee. E16.2 is what gives a catalog a
   computed hash; the check lands with it or after it, and **the story that
   emits it also takes the decision this record leaves open: what `new` does on
   a mismatch.** Decision 3's substance is unchanged — the binding is one
   catalog per port, checked once at construction and not per call — and what
   the amendment changes is only the tense: this is what a generated client will
   do, not what it does. Until then a face built over a port bound to another
   catalog reads and writes the wrong interface's slots with no error, which is
   sound only because `ridl-loopback` is in-process and single-catalog.

   **Note (2026-10-04, story E16.2, driftsys/ridl#378).** The catalog hash is
   now computed ([ADR-0014](ADR-0014-ir-encodings.md) decision 15), and the Rust
   backend writes it into every generated `Interface::CATALOG`; no generated
   code writes `CatalogHash([0u8; 32])` any more. The check is still not
   emitted. It now waits on story E16.5 (driftsys/ridl#381), which emits it and
   takes the decision on what `new` does on a mismatch, as an amendment to
   [ADR-0023](ADR-0023-interaction-face-generation.md). E16.2 did not emit it,
   for four reasons: it kept E16.2 smaller; the amendment above lets the check
   land with E16.2 or after it; the mismatch behaviour changes every generated
   `new`; and E16.5 is the story after which the hash is in both artifacts a
   pair can be built from — the generated face and the catalog descriptor an
   engine reads. Until E16.5, the last sentence of the amendment above still
   holds.

   **Note (2026-10-04, story E16.5, driftsys/ridl#381).** The check is emitted.
   `Bind::new` of the generated `Client` and `Publisher` compares
   `port.catalog()` with the interface's `CATALOG` once, before it stores the
   port, and `serve` makes the same comparison on its handler port; the blocking
   client and the blocking `serve` make it through the async face. What a
   mismatch does — a panic that names the interface and both catalogs — is
   [ADR-0023](ADR-0023-interaction-face-generation.md) decision 8. The tense the
   2026-09-21 amendment changed is restored: decision 3 describes what a
   generated client does. No `ridl-rt` item changed.

4. **A failed `require` or `ensure` clause carries no value.** Both methods
   return `Result<(), ()>` (`#[allow(clippy::result_unit_err)]`, because the
   omission is deliberate): the method that fails already decides the contract
   error a provider reports — `Contract::PreconditionFailed` for `require`,
   `Contract::ContractBroken` for `ensure` — and `Handler::settle` takes both
   without a payload. typl v0.1 has no invariant constraint, so a `Violation`
   naming a declared constraint would name one that does not exist, and nothing
   would read it.

5. **driftsys/ridl#308: duplicate suppression is below the port.** `Envelope`
   keeps exactly the sender's timestamp and sequence number (ridl §3.1). A
   runtime keys duplicate suppression on the caller's transport identity plus
   `seq`, not on a field this crate adds to `Envelope`: `Handler::next_claim`
   presents each delivered call once, a retransmission of an already-presented
   call receives the cached acknowledgment rather than being presented again,
   two callers are never merged even under the same `seq`, and `ClaimId` is the
   key unique per channel. **Amended (2026-09-26, story E11.16).** The one call
   presented again (one of two since the 2026-09-28 amendment below, which adds
   the offered claim) is a claim a dropped handler held and did not settle: the
   runtime returns it to the waiting calls, in its place by send order, so
   another handler that serves the member can take it and a call does not wait
   on a handler that is gone; the call keeps its deadline (decided on
   driftsys/ridl#546, landed by driftsys/ridl#551). Since the 2026-12-09
   amendment to decision 11 above, a runtime that implements `Caller::expire_at`
   expires the call from the deadline the caller gave it (driftsys/ridl#1514),
   and `ridl-loopback` does. On a claim, `envelope.seq` is unique per caller,
   not per channel. The ridl reference finalization pass (story E14.2) receives
   the corrected sentence: on a call, the sequence number is scoped per (caller
   instance, channel), and duplicate suppression keys on the caller's identity
   plus the sequence number. Before a signal's first publication, its envelope
   reads `seq` 0, stamped when the channel is created — the convention E14.2
   confirms rather than changes.

   **Note (2026-09-26, driftsys/ridl#544).** The ridl reference no longer waits
   on E14.2 for this sentence: ridl §3.1 and §6.1 now match
   [frame specification](../specification/frame-specification.md) §7, which
   gives a caller one counter over every request it sends and keys duplicate
   suppression on the caller's identity plus the request's `seq`. A counter
   unique per caller is also unique per (caller instance, channel). The `seq` 0
   convention is stated in frame specification §7 and not yet in the reference.

   **Amended (2026-09-28, driftsys/ridl#569) — `ReadError::ShortClaim`.** When
   the buffer passed to `Handler::next_claim` is shorter than the next claim's
   argument bytes, the runtime returns `ReadError::ShortClaim { claim, needed }`
   and not `ReadError::Short`. The claim is not consumed: a later `next_claim`
   with a buffer of at least `needed` bytes presents the same claim under the
   same `ClaimId`, and the id is assigned at the claim's first presentation,
   whichever form that takes. `Handler::settle` accepts that id with any outcome
   although the arguments were never read; the port does not distinguish a read
   claim from an unread one, which is the simplest rule the loopback and the
   conformance suite can state. An offered claim is the second call `next_claim`
   presents again: it stays the next call, under the same id, until it is read
   or settled. The generated `serve` settles such a claim
   `CallError::Transport(Transport::Corrupt)`, whichever interface or member it
   names — an argument that does not fit the interface's `MAX_BUFFER_SIZE`, the
   largest argument or reply payload of any of its members, is larger than any
   valid encoding of those members and so not a well-formed encoding of one, the
   rule already applied to argument bytes that fail the structure check; a claim
   naming another interface may be validly larger, and is settled `Corrupt` too,
   because the serving step cannot read it — counts it toward its per-poll
   bound, and continues with the next claim (ADR-0023 decision 6). When the
   handler refuses that settlement, the pass ends at once with the budget
   unspent, as if no claim were waiting, because the runtime keeps the unsettled
   claim the next one: `serve` does not wake itself, and waits for the next
   claim wake; the claims behind such a claim wait until the handler can settle
   it. `Short` keeps its meaning for every other read, and `next_claim` no
   longer returns it; a `Short` from a runtime older than the variant still ends
   `serve` with `ProviderError::Claim`. Only a raw `Caller` or a network runtime
   can send such a claim; a generated client sizes its arguments from the same
   descriptor as the provider's `MAX_BUFFER_SIZE`. The conformance suite gains
   `an_oversized_claim_is_reported_with_its_id_and_is_not_consumed`,
   `an_unread_claim_is_settled_by_its_id`,
   `the_calls_behind_an_oversized_claim_are_presented_once_it_is_settled` and
   `forget_between_the_offer_and_the_settlement_leaves_the_settlement_valid`.

6. **driftsys/ridl#309: an event that fails its check is delivered with an
   invalid marker, not withheld.** `EventSource::next` stays unvalidated — it
   returns bytes, and the generated binding runs the check — so the typed face
   returns `sample::Occurrence<T>`, whose `payload` field is `Err(Detection)`
   when the check fails rather than silently dropping the occurrence (ridl
   §10.3, §10.4: nothing fails silently) or holding it back in a ninth port this
   crate does not add. If story E14.2 chooses quarantine instead, the `Err` arm
   is never produced and nothing built against 0.1 breaks. E14.2 receives: an
   event payload that violates its typl constraints is delivered to the
   subscriber with an invalid marker and its envelope.

   **Note (2026-09-26, driftsys/ridl#544).** The ridl reference no longer waits
   on E14.2 for this sentence: ridl §5.1 now states it, matching
   [frame specification](../specification/frame-specification.md) §9.2, and
   quarantine is not chosen.

7. **A payload is decoded only from a proof, and the set of encodings is
   closed.** `payload::Ref` has private fields; the only functions that build
   one are the crate's own `Ref::verify` and `Ref::encode`, which call the
   generated `Payload::verify`/`Payload::encode` and wrap the result. So
   `Payload::decode` is reachable only with a proof that the bytes were checked
   or that the crate's own encoder wrote them, and code ridl emits needs no
   `unsafe` to decode (a flatc-generated accessor used as a `View` may still
   contain `unsafe` inside the accessor itself, which narrows the no-`unsafe`
   rule to code ridl emits, not to every `View`). `encoding::Encoding` is
   sealed, so `FlatBuffers`, `Proto3` and `Podbuf` are the only encodings a
   payload can implement; adding a fourth is a decision recorded in an ADR,
   never an `impl` in a downstream crate.

   **Amended 2026-09-20 (story E11.7, stage K3): `Encoded.bytes` is a subslice
   of the output buffer, not a prefix of it.** `Payload::encode` is handed one
   `&mut [u8]` and no allocator, and a FlatBuffers buffer is built back to front
   — the root offset is written last and sits at the low end of the finished
   buffer — so the encoder fills the slice from its end and the finished buffer
   ends where the slice ends. The alternative was one `copy_within` per encode
   to restore the prefix, a memmove of up to `MAX_SIZE` bytes on the path that
   exists to avoid copies. No signature changes: `Encoded` already carries
   `bytes: &[u8]`. **One consumer in the tree does assume a prefix**, and it is
   named here rather than left to be found: `ridl-backend-rust`'s `encode_into`
   returns `encoded.bytes().len()`, and the face it emits sends `&buf[..len]`.
   That is correct today, because that code names `ReprC`, whose encoder writes
   a prefix; it stops being correct the moment the face names an encoding that
   does not, so it changes with the face, in the stage that takes D-11. Passing
   `encoded.bytes()` itself, rather than a length the caller re-slices from the
   front of its own buffer, is what makes that code encoding-independent. Under
   decision 10 this is a 0.x minor, because the documented contract narrowed for
   a caller that assumed the bytes started at `out[0]`. The port methods of
   `port::*`, which copy a stored payload "into the front of `out`", are a
   different contract and are unchanged: a FlatBuffers buffer is
   position-independent, so a runtime may place one anywhere in the caller's
   slice.

   **Addendum 2026-09-21 (stage K7, driftsys/ridl#471): the one consumer named
   above no longer assumes a prefix, and it was not the face that changed it.**
   `encode_into` now evaluates to `encoded.bytes()` and the emitted code passes
   that subslice on unchanged, at all four sites — a command's and a query's
   `send`, a signal's `set`, an event's `raise`, and a query reply's `settle`.
   The paragraph above expected this to land with D-11, in the stage that moves
   the face onto `Wire`; it landed a stage early instead, because D-11 was then
   blocked: a payload type that mints no root table has no FlatBuffers root at
   all (driftsys/ridl#470). At the time the emitted code still named `ReprC`, so
   nothing observable changed — what changed is that it became
   encoding-independent, which is the property this amendment asked for. **D-11
   has since landed** (stage K9b): the emitted code names the package's own
   `Wire` alias, which is `::ridl_rt::encoding::FlatBuffers`, and the subslice
   the face passes on is now a suffix rather than a prefix at every send site.
   Restoring `&buf[..len]` in the emitter turns seven of the round-trip tests in
   `crates/ridl-backend-rust/tests/interaction_face.rs` red — applied and run,
   not inferred.

   **Note (2026-09-29).** The `Wire` alias named above is gone: the
   [generated-name collision design](../technotes/rust-backend-name-collisions.md)
   (decision 5 of that note, driftsys/ridl#588) removed `pub type Wire` from the
   generated package, because a declaration or an interface named `Wire`
   collided with it, and the emitted code names the encoding by its path,
   `::ridl_rt::encoding::FlatBuffers`, at every site that named the alias.
   Nothing in this record depends on the alias; the paragraph above describes
   what the emitter wrote at the time.

   The same amendment settles what `EncodeError::Capacity`'s `needed` means,
   which the FlatBuffers encoder is the first to make a question. An encoder
   that sizes its output before writing reports the whole encoding; one that
   builds incrementally reports what it needed when it gave up, which is a lower
   bound on the whole. `needed` is documented as that lower bound. The
   alternative, making it always the whole requirement, would have the
   FlatBuffers encoder compute a size it cannot know without encoding, or report
   `MAX_SIZE` and tell every caller to allocate the worst case for a value that
   may be far smaller.

8. **The three cargo features are declared and carry no dependency in 0.1.**
   `flatbuffers`, `proto3` and `podbuf` exist so a runtime can name every
   encoding without linking a codec, and the crate has no dependency in any
   feature combination. The `flatbuffers` dependency, its version, and the
   obligation it brings — every final binary that enables the feature must
   provide a global allocator, because the `flatbuffers` crate uses `alloc` even
   without `std` — arrive with story E11.7 as an additive change.

   **Amended 2026-09-20 (story E11.7, stage K3): the dependency did not arrive,
   and the sentence above is what changed.** E11.7's design note takes D-12
   without one: the `flatbuffers` feature now gates the crate's own reading and
   writing helpers, written here, and `ridl-rt` still has no dependency in any
   feature combination. So the allocator obligation this paragraph anticipated
   does not exist — the helpers allocate nothing, and a generated package over
   types that own neither a `String` nor a `Vec` is `no_std` with no allocator.
   The FlatBuffers runtime crate that ADR-0020 decision 5 permits under this
   feature stays permitted and unused; a later story that takes it would restore
   this paragraph's obligation with it.

   **Amended 2026-12-22 (driftsys/ridl#1554): the sentence above on a package
   with no allocator no longer holds for a package with a stream member or an
   upload.** The generated server face boxes the slot of a running stream or
   upload, so it needs `alloc` and an allocator, whatever the payload types own
   (ADR-0038). `ridl-rt` still allocates nothing.

   **Amended 2026-09-21 (story E11.7, stage K5): the `flatbuffers` feature gains
   one public item, `Builder::push_offset_vector`.** It writes a vector of
   `uoffset_t`s naming objects already written, which is what a vector of
   strings and a vector of tables encode to; every offset in it is relative to
   its own position inside the vector, and a `Pos` carries no arithmetic outside
   the module, so a caller cannot compute them. Stage K3's own module
   documentation said a helper of this kind would arrive with the emitter that
   needs it, and stage K5 is that emitter.

   It is recorded here rather than only in the design record because a new
   public item in `ridl-rt` is a decision of this ADR, not an implementation
   detail — the lane K driver's K-2 says so, and stage K3's amendment above is
   the precedent. The item is additive: no signature changes, nothing is
   removed, and it is reachable only under a feature that is off by default, so
   under decision 10 it is a 0.x minor rather than a break. It takes no
   dependency, allocates nothing, and is `no_std`, so the three constraints that
   bind this crate — `no_std`, the `wasm32` build with `--no-default-features`,
   and the edition 2021 build at rust-version 1.83 — are unaffected;
   `just wasm-check` and `just compat-check` both cover it through the
   `-p ridl-rt --all-features` invocations stage K3 added.

   No helper for a union arrived with it, and none is needed: a union's wrapper
   table and a non-table arm's box are both ordinary tables (ADR-0019 decisions
   1 and 2), which `Builder::push_table` already writes.

   **Amended (2026-09-26, lane F) — a fourth cargo feature, `std`, is part of
   this decision.** It is off by default, it links the standard library, and it
   enables the `task` module and its two public functions,
   `task::block_on(fut, deadline: Option<Instant>) -> Option<F::Output>` and
   `task::noop_waker() -> Waker`, both written over `std::task::Wake` on an
   `Arc` with no `unsafe` (story E11.17, driftsys/ridl#511, merged 2026-09-25 in
   #522). It adds no dependency, so the sentence "the crate has no dependency in
   any feature combination" still holds; the `no_std` build with the feature off
   is unchanged, and `just wasm-check` and `just compat-check` cover the feature
   through their `--all-features` invocations. The feature is not an encoding,
   so "one feature per encoding" describes the other three and not this one. It
   is for two callers: the generated blocking client, which is `block_on` over
   the async call's future (ADR-0023 decision 6), and a frame loop that polls a
   future once per frame with `noop_waker`. It compiles for
   `wasm32-unknown-unknown` but `block_on` is not usable there. Under decision
   10 the change is additive, so it ships in the 0.x minor of decision 18.
   `task` links `std`, and `std` brings `alloc` with it, which is the one place
   the crate reaches an allocator; decision 11's correction of the same date
   says what that does and does not change.

   **Amended (2026-09-28, driftsys/ridl#568) — a third `task` function,
   `task::flag_waker() -> (Waker, WakeFlag)`.** Its waker sets an atomic flag on
   each wake, and `WakeFlag::take(&self) -> bool` reads and clears it; it is
   written over `std::task::Wake` on an `Arc` with no `unsafe`, under the same
   `std` feature, and adds no dependency. It is for the frame loop above when
   the future it polls wakes itself: the generated `Serve` takes at most 32
   claims per poll and then wakes its own waker (ADR-0023 decision 6, as amended
   the same day), and under `noop_waker` that wake is discarded, so a loop that
   polls once per frame settles at most 32 claims per frame. With `flag_waker`
   the loop polls again while the flag was set, up to its own limit of polls per
   frame. Sebastien chose this function over documenting the cap alone, during
   the review of driftsys/ridl#584. Under decision 10 it is additive.

   **Amended (2026-10-20) — the `proto3` feature enables the `proto3` module.**
   The module holds what every generated `Payload<Proto3>` implementation
   shares: the varint and zigzag encodings and their lengths, `tag_len`,
   `check_capacity`, a forward `Writer` over the caller's slice, a `Reader` that
   yields each field of a message as a `Field` of a field number and a `Value`,
   whose variant is the wire type, the narrowing functions `narrow_u32`,
   `narrow_i32` and `unzigzag32_checked`, `utf8`, and `Verified<'a>`, the view a
   generated `verify` returns. It decides no layout, takes no dependency,
   allocates nothing and has no `unsafe` code, so the three constraints this
   crate holds to are unaffected, and `just wasm-check` and `just compat-check`
   cover it through their `--all-features` invocations. `repr-c`, since renamed
   `podbuf`, still enabled nothing at the time; it gates the `podbuf` module
   since [ADR-0031](ADR-0031-podbuf-projection-rules.md). Under decision 10 the
   change is additive.

9. **`Contract` and `CallError` stay exhaustive; every other error enum stays
   `#[non_exhaustive]`.** `Contract`'s variants are ridl §10.2's fixed
   categories and `CallError` composes `Contract` with `Transport`, so a new
   variant in either is a language change, not something a runtime adds.
   `Transport` and the seven port error enums (`ReadError`, `WriteError`,
   `RaiseError`, `SendError`, `SubscribeError`, `ServeError`, `SettleError`)
   stay open, because ridl §10.3's detected infrastructure failures are
   open-ended and a runtime may need to report one this crate does not yet name.

   **Extended (2026-10-02, driftsys/ridl#469).** `payload::Rule` gains `Unique`,
   reported when a payload contains duplicate map keys. The enum is already
   `#[non_exhaustive]`, so the addition retains the existing fallback
   requirement and does not change the exhaustive `Contract` or `CallError`
   vocabularies. `Step` remains the rule for a failed quantization check; NaN
   membership in a declared range is `Range` (typl §4.3 and §5.5).

   **Amended (2026-10-12, driftsys/ridl#350 item 12).** A `Rule` variant is
   added only together with a new frame version, because a receiver cannot
   construct a variant it does not know (the frame specification §9.6).
   `#[non_exhaustive]` stays, so that a match outside the crate keeps its
   fallback arm. `Violation.type_name` is `Option<&'static str>`, `None` only
   for a `contract(InvalidValue)` outcome decoded from a frame and
   `Some(<Type>)` for a violation the generated code detected, including a
   consumer's own detection on bytes received in a frame, and for one an
   in-process transport delivered.

10. **A breaking `ridl-rt` change is a 0.x minor release, and a public struct
    whose fields are all public and that carries no `#[non_exhaustive]` cannot
    gain a field without a breaking change, because code outside the crate can
    build it as a struct literal.** Fifteen named-field structs in 0.1 meet that
    condition: `CatalogRef`, `Member`, `Timing`, `PayloadInfo`, `EncodedSizes`,
    `Encoded`, `Violation`, `RawSample`, `RawOccurrence`, `Claim`, `Watermark`,
    `Changed`, `Envelope`, `Sample` and `Occurrence`. The public tuple structs —
    `Ordinal`, `InterfaceNo`, `CatalogHash`, `Correlation`, `ClaimId`,
    `Timestamp` and `Duration` — follow the same rule: each has one public field
    code outside the crate builds directly. The unit structs `FlatBuffers`,
    `Proto3` and `Podbuf` (`crates/ridl-rt/src/encoding.rs`) follow it for a
    different reason: each is a marker type with no field, and code outside the
    crate uses it as a value or a pattern, so a field added to any of them
    breaks that code just as surely. A field added to any of these structs is
    such a change — recorded with no code change against driftsys/ridl#350
    item 4. The crate's own version is independent of the workspace's (ADR-0007
    decision 14); the tag and the maintainer acts that create it are that
    decision's, not this one's. The API questions that stayed open when 0.1
    shipped — driftsys/ridl#350 items 5, 12, 13 and 14, and the meaning of
    `Watermark::seq` — are tracked on that issue; the review debt of
    driftsys/ridl#348 is driftsys/ridl#349.

    **Amended (2026-09-21).** The independent-version sentence above no longer
    holds: ADR-0007 decision 14's 2026-09-21 amendment retires it. `ridl-rt` now
    shares the workspace's single version and travels on the same `v<version>`
    tag as every other published crate, publishing through
    `.github/workflows/crates-io-release.yml` rather than its own
    `ridl-rt@<version>` tag and a maintainer's by-hand `cargo publish`. What
    this decision still owns, unchanged: what counts as a breaking `ridl-rt`
    change (a 0.x minor release), the fifteen named-field structs and seven
    tuple structs a public field cannot be added to, and the edition/MSRV matrix
    below. The version _number_ moves with the rest of the workspace; the _rule_
    for when it must move stays this decision's.

    **Amended (2026-10-06).** Decision 21 is a breaking change under this rule:
    it adds a last argument to `Caller::command`, `Caller::query` and
    `EventSink::raise`, and a field to `Claim`, `RawOccurrence` and
    `ReadError::ShortClaim`. It ships with the workspace as 0.6.0. Its
    `TraceContext` is a named-field struct a public field cannot be added to,
    and joins the list above.

    **Amended (2026-10-10).** The on-request encodings change is a breaking
    change under this rule, and it ships in `ridl-rt` 0.9.0, the next minor
    release. Its `ridl-rt` items are:

    - `contract::EncodedSizes` is removed; `Sizes<E>::RESERVATIONS` replaces it.
      `EncodedSizes` leaves the list of named-field structs above.
    - `contract::PayloadInfo::max_size` is removed; `PayloadInfo { type_name }`
      stays.
    - `contract::Member::reservation::<E>()` is replaced by
      `contract::reservation::<X, E>()`, and
      `contract::table_budget::<E>(&[Member])` by
      `contract::table_budget::<I, E>()`.
    - `contract::Unsized` is removed; a payload with no bound makes the backend
      refuse to generate, and a missing `Sizes<E>` implementation is a compile
      error.
    - `contract::Interaction` gains `const ROW: usize`, which breaks an
      implementor; only generated code implements it.
    - `contract::Sizes<E>` is added.
    - `encoding::Encoding::max_size` is removed; the trait keeps `NAME` and
      stays sealed.
    - `payload::Payload<E>` gains `type Buffer` and `const BUFFER`, which breaks
      an implementor: a generated codec.
    - `port::Encoded` is added.

    The generated face's `port::Encoded` bound and the type parameter of
    `ridl-loopback`'s `Loopback` and role handles are a second break of this
    change, and they ship in 0.10.0.

    `face::Bind`, `face::Events`, `face::Timeout`, `face::Publish`, the existing
    `port` traits, `MAX_SIZE`, `View`, the three marker types, the cargo
    features and `rust-version = "1.83"` do not change.

    **Amended (2026-10-12).** Every one of those questions is now settled: item
    5 by the WebSocket binding (driftsys/ridl#890), item 12 by decision 9's
    2026-10-12 amendment, item 13 by the 2026-10-10 amendment, and item 14 and
    `Watermark::seq` by this decision's 2026-10-12 amendment in the status
    section, which removes `Watermark::seq`. driftsys/ridl#349 stays open.

    **Amended (2026-10-20).** The proto3 codec adds these `ridl-rt` items, each
    additive under this rule:

    - the `proto3` module, under the `proto3` feature (decision 8's amendment of
      the same date);
    - `payload::Malformed::Varint`, `Malformed::WireType` and
      `Malformed::Duplicate`. `Malformed` is `#[non_exhaustive]`, and a frame
      carries the stratum only, not the variant.

    The 2026-10-10 sentence that "a payload with no bound makes the backend
    refuse to generate" holds for both codecs: a proto3 type whose size state is
    not bounded is refused, naming the declaration and the cause, as the
    FlatBuffers codec refuses one. `Payload`, `Sizes`, `reservation::<X, E>()`
    and `table_budget::<I, E>()` do not change, and every `MAX_SIZE` is finite.
    A platform-wide payload ceiling for both codecs, which would cap such a
    bound instead of refusing it, is driftsys/ridl#996.

    `ridl-rt` supports Rust 1.88 or newer: `rust-version = "1.88"` in
    `crates/ridl-rt/Cargo.toml` (1.83 until the 2026-10-24 amendment below). The
    crate's manifest compiles as edition 2021, which is part of the frozen
    minimum, and the crate is tested as both editions it supports: edition 2021
    with the 1.88 toolchain and with the `rust-toolchain.toml` pin, and edition
    2024 with the pin. `just test` covers edition 2021 with the pin;
    `just compat-check` covers edition 2021 with 1.88 and edition 2024 with the
    pin, against the crate `cargo package -p ridl-rt` produces, not a hand copy.
    The root `Cargo.toml` sets `resolver = "2"`, because resolver 3's MSRV-aware
    fallback would resolve every workspace dependency for `ridl-rt`'s minimum
    rather than only its own; decided by Sebastien on 2026-09-14 in
    driftsys/ridl#352. On that date a second reason held: cargo 1.83 could not
    read resolver 3, which `cargo package` writes into the packaged manifest.
    The pin follows the latest stable release: a maintainer bumps it by hand
    under [ADR-0009](ADR-0009-toolchain-and-gate-parity.md) decision 3 when a
    new stable release appears (driftsys/ridl#353). Raising `rust-version` is a
    breaking change under this decision's rule, shipped in a 0.x minor release;
    a toolchain pin bump does not by itself change `rust-version`. This replaces
    R-12's `rust-version` item — not the rest of R-12 — in
    [the archived design record](../archive/2026-09-13-ridl-rt-v0.1-design.md),
    which set `rust-version` equal to the pin, decided by Sebastien on
    2026-09-14 during the review of driftsys/ridl#352, because a minimum tied to
    the pin would rise with every toolchain bump.

    `ridl-rt` compiles as edition 2021 and is tested as editions 2021 and 2024,
    with Rust 1.88 and with the pin, in the matrix above. The Rust codegen
    (roadmap epic E11) emits code that compiles under the same matrix — edition
    2021 with 1.88, edition 2021 with the pin, and edition 2024 with the pin —
    and the codegen stories test that; decided by Sebastien on 2026-09-14 during
    the review of driftsys/ridl#352, because Cargo compiles each crate under its
    own edition — an edition-2024 dependency builds under an edition-2021
    consumer once the toolchain is 1.85 or newer — but source ridl emits, copied
    or generated directly into a consuming crate, compiles as that crate's own
    edition, and a consumer may be edition 2021 or 2024.

    **Amended (2026-10-24, driftsys/ridl#1047).** The minimum is raised from
    Rust 1.83 to Rust 1.88 for `ridl-rt` and for the code the Rust codegen
    emits, by the owner's decision of that date: `ridl-descriptor` already
    needed 1.88, and the qualified Rust toolchains that the 1.83 minimum served
    now ship Rust 1.88 or later. The editions do not change. The two paragraphs
    above are changed in place; the stability policy and the approval of the
    break are in [ADR-0029](ADR-0029-stability-policy.md).

11. **Amendment (2026-09-20) — every port trait is implemented for `&mut P`, and
    every port trait whose methods all take `&self` also for `&P`.** For each
    port trait `T` in `crates/ridl-rt/src/port.rs`, the crate provides
    `impl<P: T + ?Sized> T for &mut P`; for the traits whose methods all take
    `&self` — `Attached`, `Clock`, `SignalReader`, `FixedReader`,
    `ScannableSignals` and `CoherentSignals` — it also provides
    `impl<P: T + ?Sized> T for &P`. The crate itself implements no port trait,
    so until these impls land a face can be built only over a type that
    implements the traits by hand — a runtime's own, or an application's wrapper
    — and never over a reference to one. That is the whole of what they buy: a
    wrapper that adds tracing and a test double are accepted by the face's trait
    bounds already, with or without them. The impls are additive — every
    existing signature and every existing implementation is unchanged — so this
    is not a breaking change under decision 10, and they need no `alloc`. They
    are what keep `Client::new(&mut h)` compiling once the face of
    [ADR-0023](ADR-0023-interaction-face-generation.md) decision 5 takes its
    port by value, with `P` inferred as `&mut H` for whatever handle `H`
    decision 12 has the runtime present; the by-value face then also accepts
    that handle owned, a `Clone` handle, or any wrapper that forwards the port
    traits. A face built over `&mut H` holds that borrow for as long as the face
    lives, exactly as a face does now — these impls widen what a face accepts,
    and it is decision 12's one handle per port role that lets two faces run
    over one runtime without contending for a single value.
    **`impl<P: T + ?Sized> T for Box<P>` is deferred**, because it needs
    `alloc`, which this crate brings in under no feature combination (decision
    8, and [the design record's](../design/ridl-rt.md) "Features, `no_std`,
    `alloc` and `wasm32`"); it is deferred until a cargo feature brings in
    `alloc` and something needs a boxed port.

    **Note (2026-09-25, story E11.17, driftsys/ridl#511).** The sentence above
    no longer holds under the `std` feature, which decision 8's amendment of
    2026-09-26 records: `task.rs` declares `extern crate std`, and `std` brings
    `alloc` with it. Whether the `Box<P>` forwarding impls are added under that
    feature is left to lane F's amendment of this record.

    **Amended (2026-09-26, lane F).** The `Box<P>` impls are not added under
    `std`. The reason is corrected rather than the deferral: `alloc` is now
    reachable under that feature, so "no feature combination brings it in" is
    false, but nothing needs a boxed port — a face holds its port by value or by
    `&mut` (ADR-0023 decision 5), and no runtime or consumer in the tree boxes
    one — and an impl nothing uses is not added. Open question 5 is reworded
    with this.

    **Amendment (2026-10-10) — `port::Encoded`.** `ridl_rt::port` gains
    `pub trait Encoded { type Encoding: Encoding; }`, which states the encoding
    of the bytes a port carries, and the forwarding impl
    `impl<P: Encoded + ?Sized> Encoded for &mut P`, in the form of this
    decision's other forwarding impls. `Encoded` is a separate trait and not a
    supertrait of `Attached` or of any other port trait, so the existing port
    traits and their implementations do not change. The generated face does not
    use `Encoded` yet; the part that makes the face read its encoding from the
    port is later work, and until it lands no port in this workspace implements
    the trait. _Superseded by the note below._

    **Note (2026-11-22) — the face requires `Encoded`.** The generated face
    requires `::ridl_rt::port::Encoded` of its port and reads its payload
    encoding as `P::Encoding` (`crates/ridl-backend-rust/src/face.rs`).
    `ridl-loopback` implements `Encoded` on `Loopback<E>` and on its six role
    handles. The sentences above that say the face does not use `Encoded` and
    that no port implements it describe 0.9.0 and are no longer true. The
    generated face's new bound and the new type parameter of `Loopback` and the
    role handles are a breaking change under decision 10 that ships in `ridl-rt`
    0.10.0.

    **Amendment (2026-10-12) — `port::Encoded` forwards for `&P`.**
    `ridl_rt::port` also gains `impl<P: Encoded + ?Sized> Encoded for &P`, in
    the same form as the `&mut P` impl, so `Encoded` forwards for both borrows
    like the other `&self`-only port traits (driftsys/ridl#855). The addition is
    a break under decision 10 for a downstream crate that implemented `Encoded`
    for `&Foo` where `Foo` itself implements `Encoded`, or where `Foo` is
    generic and can: the two impls then overlap (E0119). An
    `impl Encoded for &Foo` for a local `Foo` that does not implement `Encoded`
    still compiles, and `impl Encoded for &dyn Encoded<..>` is refused by the
    orphan rule with or without this change. `cargo-semver-checks` 0.51.0 has no
    lint for an added blanket impl and reported no change for this impl. The
    change is made before 0.10.0 freezes the runtime crates, and no crate in
    this workspace implements `Encoded` for a reference.

    **Amendment (2026-12-09, driftsys/ridl#1514) — `Caller::expire_at`.** The
    forwarding impl for `&mut P` forwards `expire_at`, the provided method that
    hands a sent call's deadline to the port. A wrapper that forwards `Caller`
    by hand has to do the same; the default body ignores the deadline.

12. **Amendment (2026-09-20) — a runtime presents one handle per port role, it
    may also offer an aggregate handle per face, and `ridl-rt` adds no `Send` or
    `Sync` bound to any port trait.** A **port role** is one port trait. A
    runtime crate exposes one handle type per port role it implements, rather
    than one type implementing them all. In a runtime whose handles are used
    from more than one thread, a handle whose port traits all take `&self` —
    `Attached`, `Clock`, `SignalReader`, `FixedReader` and the two signal
    extensions — is `Send + Sync`, because several threads may read one store at
    once, and a handle carrying a trait with a `&mut self` method —
    `SignalWriter`, `EventSource`, `EventSink`, `Caller` and `Handler` — is
    `Send` and need not be `Sync`, because one thread drives each. Deriving the
    split from the receiver rather than from a list classifies every one of the
    eleven port traits that existed when this decision was written; `Wakeable`
    (decision 13), the twelfth, takes `&self` and is classified the same way. A
    single-threaded runtime is held to neither, for the reason the third
    paragraph gives.

    A face is built over one value implementing exactly the port traits its
    interface needs, which [ADR-0023](ADR-0023-interaction-face-generation.md)
    decision 5 leaves unchanged; the value implements at least those traits, and
    may implement more. When a face needs exactly one port trait, that value is
    the role handle itself. When it needs more than one — the common case,
    because a generated `Client` may be bound over
    `SignalReader + EventSource + Caller` at once — it is an **aggregate
    handle**: one the runtime offers for that port set, or one the application
    writes over role handles, implementing each port trait by delegating to the
    handle that has it. An aggregate is `Send` or `Sync` exactly when the
    handles it holds are, which the compiler derives. Either value reaches
    `Client::new` by value, or as a `&mut` borrow of itself under decision 11's
    forwarding impls. A handle for one role does not satisfy a multi-trait
    bound, so a face that needs more than one port trait must be given an
    aggregate (the second 2026-09-20 amendment; driftsys/ridl#429).

    This record states the expectation; the crate does not enforce it. No port
    trait gains `Send` or `Sync` as a supertrait, because that would exclude a
    single-threaded `no_std` runtime whose handles use `Cell` or `RefCell`
    internally, which is a supported target on the platform ladder. A runtime
    crate checks its own handles with a compile-time assertion —
    `fn assert_sync<T: Sync>()` applied to a reader handle. The alternative this
    rejects is one runtime struct implementing every port and shared behind a
    mutex: every `SignalReader::read` would then wait behind every
    `SignalWriter::commit`, removing the property a signal read is specified to
    have, that a read does not block on a publication. Story E11.9 builds the
    first runtime to this shape, and its roadmap row states that obligation.
    **Since 2026-09-20 that story is E11.15** (driftsys/ridl#445): E11.9 was
    split, its loopback half became E11.15, and the `Done when` clause this
    paragraph points at moved to E11.15's row unchanged. E11.9 keeps
    `ridl-transport-ws`, which builds no runtime.

13. **Amendment (2026-09-26) — the `Wakeable` port extension and its key set
    (story E11.16).** `port` gains

    ```rust,ignore
    /// Extension: a port that can wake a task. A runtime that serves a
    /// generated async client implements it.
    pub trait Wakeable {
        fn wake_on(&self, what: Interest, waker: &core::task::Waker);
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Interest {
        Outcome(Correlation),   // the outcome of one call is known
        Slot,                   // a slot for a new call is free
        Event(InterfaceNo),     // an occurrence of one of the interface's events is waiting
        Claim(InterfaceNo),     // a claim on one of the interface's members is waiting
    }
    ```

    `Wakeable` has no supertrait, like `Clock`, and is forwarded through `&P`
    and `&mut P` under decision 11. Its contract: a handle stores one waker per
    kind of key — `Slot`, `Event`, `Claim` — and an `Outcome` waker with its
    call; a change to any key of that kind that the handle observes wakes the
    stored waker, so a task that registers `Event(a)` and then `Event(b)` is
    woken by an occurrence of either, and a spurious wake is allowed; a
    `wake_on` whose waker `will_wake` the stored one is a refresh, which
    replaces the stored waker without waking it, and a waker of another task
    displaces the stored one and wakes it; a stored waker is woken at most once,
    after every change of its kind becomes visible, and is cleared when woken;
    the caller registers on every poll and registers before it reads the port.
    What a runtime does when `wake_on` names a kind of key that nothing
    observes, or an `Outcome` correlation it does not know, is the runtime's
    choice; the contract states no behaviour for either case. (The per-kind
    storage replaces "one waker per key", and the refresh rule moves into the
    decision from the note of 2026-09-26 (story E11.16, driftsys/ridl#510,
    landed by driftsys/ridl#545) that first stated it, which driftsys/ridl#551
    removed; decided on driftsys/ridl#546, landed by driftsys/ridl#551.) A
    second task waiting for the same events holds a second handle, and each
    handle's waiter is woken. `Event` and `Claim` are keyed per interface,
    because `EventSource::next` and `Handler::next_claim` drain one queue
    whatever the ordinal and the subscription and the served set already filter
    by member. `Interest` is exhaustive, because a runtime must handle every key
    and an unknown key has no safe default; a new key is a 0.x minor under
    decision 10. A runtime with one unkeyed "something changed" source may wake
    every waiter it holds on any change; the contract is never that a waiter is
    woken only for its key. Every runtime that serves a generated async client
    implements the trait; a runtime with no wake source of its own has none to
    offer. The name is `Interest`, not `Wake`, because `task` already imports
    `std::task::Wake`. This closes open question 6. Notes F-5 and F-6.

14. **Amendment (2026-09-26) — `Transport::Busy` crosses the frame (story
    E11.16).** `Transport` gains `Busy`: the providing runtime refused the call
    at admission — no slot, no budget, or a call faster than the member's `min`
    — and the caller may retry later. It crosses as a `response` outcome: `busy`
    joins `corrupt` as a bare value of the frame's `outcome` field (frame
    specification §5.3, §5.4 and §5.6), the caller's runtime maps it to
    `Err(CallError::Transport(Busy))` (§5.3), §9.6 states it as one of the
    `Transport` variants that cross (the second of two when this amendment was
    written, three since frame version 3), and §8's cell on refusing a faster
    call says the answer is `busy`. `Transport` is `#[non_exhaustive]` (decision
    9), so the variant is additive. `SendError::Busy`, the local case, is
    unchanged. Note F-13.

15. **Amendment (2026-09-26) — the `correlate` module: `Table<const N: usize>`
    and `Waiters` (story E11.18).** A seventh unconditional module,
    [ADR-0020](ADR-0020-third-encoding-runtime-layering-and-plugin-system.md)
    decision 5 amended in place. `Table<N>` is the caller-side table every
    runtime with asynchronous replies needs: `N` slots, each with a generation
    counter, the outcome's status and error, and one waker; the correlation is
    `(generation << 16) | slot`, so `N ≤ 65536` and 48 bits of generation
    remain; an optional byte budget debited at insert from `Member::reservation`
    and credited when the slot is reclaimed; `&mut self` throughout, so each
    runtime puts it behind its own lock. A slot is reclaimed by `forget` alone:
    at once for a settled call, and at the settlement for a call in flight,
    whose slot `forget` marks; `Caller::ack` and `Caller::reply` do not consume.
    On a reclaim every registered `Slot` waiter is woken. The table stores no
    reply bytes: a runtime keeps them in storage of its own indexed by slot,
    sized from `table_budget` where it has a descriptor. Every operation that
    would wake returns the waker instead, and the runtime wakes it after
    releasing its lock, so no waker runs under a runtime's mutex. `Waiters` is
    the bounded registry a handle keeps behind `Wakeable`: one `Option<Waker>`
    per kind of key, woken by a change to any key of that kind, `register`
    returning the displaced waker of another task and nothing on a refresh
    (decision 13), `take` clearing. Both allocate nothing and hold no lock. The
    exact method signatures are the plan's and the design record's.
    `ridl-loopback` moves its caller side onto both in the same story, with
    sixteen slots and no byte budget until E16.2 gives it a descriptor. Notes
    F-5, F-8 and F-9.

    **Note (2026-10-04, story E16.2, driftsys/ridl#378).** E16.2 computes the
    catalog hash but writes no catalog descriptor file; `--emit catalog` is
    story E16.5 (driftsys/ridl#381). `ridl-loopback` therefore still has no
    descriptor. E16.5 writes the descriptor; giving `ridl-loopback` one is not
    yet assigned to a story.

16. **Amendment (2026-09-26) — `ClientError` and `ProviderError`.** `error`
    gains `ClientError { Send(SendError), Call(CallError), Read(ReadError) }`,
    the error of a generated client call, and
    `ProviderError { Serve(ServeError), Claim(ReadError) }`, the error a
    generated `serve` resolves to; both `#[non_exhaustive]` under decision 9,
    `Copy`, with a `From` impl for each inner type. `CallError` stays exhaustive
    and gains no `Send` variant: a send failure is not a settlement outcome.
    `ClientError::Read` exists because the wait polls `Caller::reply`, whose
    outer `ReadError` reports the port itself; only `Detached` is reachable
    there, and it is kept as what it is rather than mapped onto a `Transport`
    variant, which would give a local failure a frame-level meaning. The types
    are this crate's and not the face's for the reason `Violation` is: a type
    every generated crate would emit identically belongs where a helper crate
    can name it. Note F-1.

17. **Amendment (2026-09-26) — the helpers of story E11.19 and
    `Encoding::max_size`, where they live, and what that means against ADR-0020
    decision 6.** E11.19 (driftsys/ridl#513, merged in #523) added, behind no
    feature:
    `Freshness::of(&Envelope, now, timing: Option<Timing>) -> Freshness` and
    `EventSeqTracker<const N: usize>` with
    `observe(interface, ordinal, seq) -> Result<Continuity, TrackerFull>` and
    `forget`, in `sample`; `Member::call_deadline() -> Option<Duration>`,
    `Member::reservation<E>() -> Result<u64, Unsized>` and
    `table_budget<E>(&[Member]) -> Result<u64, Unsized>` in `contract`; and
    `Encoding::max_size(&EncodedSizes) -> Option<u32>` as a required item of the
    sealed `Encoding` trait, which is not a breaking change because no crate
    outside this one implements the trait. `Continuity` is exhaustive: its four
    variants are the outcomes of comparing two sequence numbers, and a fifth is
    not a runtime's to add. `Unsized` is `#[non_exhaustive]`; `TrackerFull` is a
    unit struct. Each helper lives beside the type it reads, which this decision
    ratifies: moving one after the release of decision 18 would be a breaking
    change for no gain.

    The sentence that reconciles the helpers, and decisions 13, 15 and 16, with
    ADR-0020 decision 6: `ridl-rt` carries, beside the vocabulary generated code
    and a runtime agree on, the runtime-side helpers every runtime would
    otherwise write alone — pure data structures and pure functions, `no_std`,
    allocation-free, behind no feature, holding no lock, no thread, no clock and
    no I/O. A runtime remains its own crate: it owns the storage, the lock, the
    clock and the transport, and drives the helpers from them. The dependency
    graph of ADR-0020 decision 6, emitter output → `ridl-rt` ← runtime, is
    unchanged. Note F-8.

    One rule the generated face relies on is recorded here because the reviews
    of driftsys/ridl#519 found `SignalReader::read`'s documentation did not
    state it: a sample whose provenance is `Init` or `Invalid(Declared)` may
    carry zero bytes, because the runtime has no value to copy, and the
    generated face then returns the channel's init value under that provenance.
    The doc comment says so since this amendment. Since decision 23
    (2026-11-04), the rule covers every `Invalid(_)` cause: a runtime that runs
    a registered check reports `Invalid(Detected(_))` with zero bytes when a
    payload fails the check and no good value is held.

    **Amendment (2026-10-10) — the helpers move onto `Sizes<E>`.**
    `Encoding::max_size`, `Member::reservation::<E>()` and
    `table_budget::<E>(&[Member])` are removed (decision 10's amendment of the
    same date lists the whole change). Two functions in `contract` and one trait
    replace them: `Sizes<E>`, implemented by the generated interface descriptor
    for each emitted encoding, holds `RESERVATIONS`, `MAX_BUFFER_SIZE`,
    `EVENT_SOURCE_BUFFER_SIZE`, `ClaimBuffer`, `EventBuffer`, `CLAIM_BUFFER` and
    `EVENT_BUFFER`; `reservation::<X, E>()` (where `X: Interaction` and
    `X::Iface: Sizes<E>`) returns the row of one member, and
    `table_budget::<I, E>()` returns the sum of the rows of an interface. Both
    functions are `const fn` and cannot fail, because a payload with no bound is
    refused at generation and a missing `Sizes<E>` implementation is a compile
    error. The references to `Member::reservation` and `table_budget` in
    decision 15 read as these functions.

18. **Amendment (2026-09-26) — E11.16 to E11.19 ship as one 0.x minor.** The
    four stories are one release under decision 10, tagged by a maintainer after
    E11.21's first half has merged, so that a generated face has exercised every
    item before it is published; nothing in lane F pushes a tag. The release
    carries decisions 8's `std` feature and 13 to 17. E11.21's first half, the
    one breaking step for a consumer of generated code, precedes the release, so
    a face has exercised the API before the tag; the second half follows the
    release and links the released crate.

19. **Amendment (2026-09-28) — the `face` module: the traits a generated face
    implements, and the 0.4.0 release that carries them.** `ridl_rt::face` is
    the eighth unconditional module, `no_std` with no dependency like the rest,
    and the one module whose items generated code implements rather than calls;
    no runtime implements them, and `ridl-rt-conformance` is unchanged. It holds
    four traits: `Bind { type Port; fn new(port: Self::Port) -> Self }`,
    `Events { type Next<'a> where Self: 'a; fn next_event(&mut self) -> Self::Next<'_> }`,
    `Publish { fn commit(&mut self) }`, and under the `std` feature
    `Timeout: Sized { fn with_timeout(self, Duration) -> Self; fn set_timeout(&mut self, Option<Duration>) }`
    over `core::time::Duration`. `Timeout` compiles without `std` — the type is
    `core`'s — but is gated all the same, because its only implementor is the
    generated `blocking` module, which the emitted crate's `std` feature enables
    together with this crate's, and a trait with no possible implementor in a
    `no_std` build is surface without a use. `Events`'s generic associated type
    is stable since Rust 1.65, below `rust-version` 1.83. Which generated type
    implements which trait, the two per-interface traits the emitter generates
    beside them, and the generated `prelude` that puts them in scope are
    [ADR-0023](ADR-0023-interaction-face-generation.md) decision 7. The names
    were checked against every export of the crate — `contract::Event`,
    `sample::Duration`, `port::Attached` and the port traits,
    `error::Transport::Timeout` — and none is reused; `Bind` follows the crate's
    own vocabulary, in which the generated face is the consumer's binding and
    `new` binds the face to a port.

    **The release.** Four traits and a module are an addition, not a breaking
    change under decision 10. The crate is released as 0.4.0 with the workspace
    all the same, because the backend change that needs it breaks the generated
    API (a consumer adds a `use` line per interface prelude), which at 0.x is a
    minor bump, and because the emitted manifest's caret requirement on
    `ridl-rt` accepts any published line of one minor: under a patch, `"0.3"`
    would still accept the published 0.3.0, which has no `face`. The release
    commit moves the workspace version to 0.4.0 and the literal in
    `crates/ridlc/src/lib.rs` to `"0.4"`, whose guard in
    `crates/ridlc/tests/rust_crate_emit.rs` derives the expected `major.minor`
    from the workspace version; `cargo publish` of `ridl-rt` follows the tag at
    once, the order decision 18 used. Inside the workspace the two changes land
    as one pull request before the release, because `examples/cabin` patches
    `ridl-rt` to its path and `just compat-check` links the packaged crate by
    path; a consumer outside it resolves the emitted crate once 0.4.0 is on
    crates.io. Sebastien confirmed the release and its publication on
    2026-09-28.

    **Amendment (2026-10-10).** `Bind` is unchanged. The generated face reads
    its buffer sizes from `Payload::BUFFER` and `Sizes<FlatBuffers>`, and will
    read its encoding from its port through `port::Encoded` in later work.
    _Superseded: from 0.10.0 the face reads its encoding from its port through
    `port::Encoded` (decision 11's 2026-11-22 note)._

20. **Amendment (2026-09-29) — `payload::View<'a>`: the trait a generated view
    implements, and the 0.5.0 release that carries it.**
    `pub trait View<'a> { fn bytes(&self) -> &'a [u8]; }` lives in the `payload`
    module, ungated and `no_std` like the rest of that module. Every view the
    FlatBuffers codec emits — a struct's, a tuple's, a union's and a box root's
    `<T>FbView<'a>` — implements it, and `bytes` is no longer an inherent method
    of the view. The reason is a name collision: a struct or tuple field whose
    `snake_case` is `bytes` (spelled `Bytes` in the source, because `bytes` is a
    typl keyword) gives the view an inherent accessor of that name beside the
    fixed one, and rustc refuses two inherent items of one name (E0592,
    driftsys/ridl#587). A trait method has its own namespace: the accessor stays
    inherent and wins the dot call, and the buffer is reached through the
    trait's path, `View::bytes(&view)`. This is the rule
    [ADR-0023](ADR-0023-interaction-face-generation.md) decision 7 applied to
    the face's fixed methods, applied here to the codec's one fixed view method.
    The name `View` was checked against the crate's exports: the associated type
    `Payload::View` is a trait item and does not conflict, and no other module
    exports a `View`. The alternative, deleting `bytes` from the view because
    `Ref::bytes` holds the same slice, was rejected: a function handed only a
    nested view would lose the buffer.

    **The release.** A trait in an existing module is an addition, not a
    breaking change under decision 10. The crate is released as 0.5.0 with the
    workspace all the same, for the reason decision 19 gave: the backend change
    that needs it breaks the generated API (a consumer that calls `view.bytes()`
    adds `use ridl_rt::payload::View;`, a consumer that named `<package>::Wire`
    writes `ridl_rt::encoding::FlatBuffers`, and a source name `self_`, `Self_`,
    `super_` or `crate_` now emits one more underscore), which at 0.x is a minor
    bump, and the emitted manifest's caret requirement on `ridl-rt` accepts any
    published line of one minor. The release commit moves the workspace version
    to 0.5.0 and the literal in `crates/ridlc/src/lib.rs` to `"0.5"`, and
    `cargo publish` of `ridl-rt` follows the tag, the order decision 19 used.
    The release follows the last of the four pull requests the design splits the
    work into.

21. **Amendment (2026-10-06) — `trace`: an optional trace context on calls and
    events, and the 0.6.0 release that carries it.** `ridl_rt::trace` is a new
    unconditional module, `no_std` with no dependency like the rest. It holds
    one type:

    ```rust
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct TraceContext {
        pub trace_id: [u8; 16],
        pub span_id: [u8; 8],
        pub flags: u8,
    }
    ```

    It is the W3C Trace Context `traceparent` layout without the version byte,
    as plain data. `ridl-rt` does not validate it: an all-zero id is carried
    like any other value, and rejecting one is the exporter's choice. Its size
    is 25 bytes, and `Option<TraceContext>` is 26 bytes with alignment 1.

    - **The argument.** `Caller::command`, `Caller::query` and
      `EventSink::raise` each take a last argument,
      `trace: Option<TraceContext>`. The forwarding impls for `&mut P`
      (decision 11) pass it through unchanged; `Caller` and `EventSink` have no
      `&P` impl.
    - **The fields.** `Claim` and `RawOccurrence` each gain
      `pub trace: Option<TraceContext>`, placed after `envelope`. The
      `ReadError::ShortClaim` variant gains `trace: Option<TraceContext>`,
      placed after `needed`, so that a provider that settles an oversized claim
      without reading it still learns the caller's context. Rule 1 below applies
      to it as it does to the `Claim`.
    - **The delivery rules.** Each of the four traits `Caller`, `EventSink`,
      `Handler` and `EventSource` states them in its rustdoc.
      1. A runtime that carries the trace context delivers, on the `Claim` that
         a command or a query produces, the value its sender passed, unchanged.
      2. A runtime that carries the trace context delivers, on every
         `RawOccurrence` that a `raise` produces (one for each subscriber), the
         value its sender passed, unchanged.
      3. A runtime or a transport that does not carry the trace context delivers
         `None`.
      4. A sender's `None` is delivered as `None`.

      Rule 3 lets a transport, or a future shared-memory region
      (driftsys/ridl#317), choose not to reserve 26 bytes for each slot.
    - **Why `Envelope` is unchanged.** Decision 5 keeps `Envelope` at two
      fields. `Envelope` is shared by signals, events, calls and the frame, so a
      field there would grow every stored envelope from 16 to 48 bytes and would
      change ridl section 3.1 and the frame specification. The trace context
      sits on the two receive structs of the interaction kinds that cross a
      boundary instead.
    - **Out of scope.** A trace context on signal samples (a signal is
      latest-value state, and a trace would explain only the last writer),
      `tracestate`, baggage, and a trace context on the frame. A frame transport
      delivers `None` under rule 3.
    - **Generated code.** The generated Rust face passes `None` and does not
      read `Claim::trace` ([ADR-0023](ADR-0023-interaction-face-generation.md),
      Status); driftsys/ridl#754 owns generated spans.
    - **The runtimes.** `ridl-loopback` carries the context, so it is a runtime
      under rules 1 and 2. In `ridl-rt-conformance`, the base arm of `suite!`
      pins rule 4 for every runtime, and the `trace` arm pins rules 1 and 2 for
      a runtime that carries the context. A runtime that does not carry it omits
      the `trace` arm, because rule 3 lets it deliver `None`.

    **The release.** The change is breaking under decision 10, and ships as
    0.6.0 with the workspace. A `#[non_exhaustive]` marker and constructors on
    `Claim` and `RawOccurrence`, which would make a later `tracestate` field
    additive, were rejected: `tracestate` is not planned, and the change would
    move every runtime from struct literals to constructors, which the other
    structs under decision 10 do not do.

22. **Amendment (2026-10-07) — `trace::Propagation`: the application's hook for
    the trace context, behind `std`.** `ridl_rt::trace` gains four items under
    the `std` feature. The change is an addition to the API, with no dependency
    and no `unsafe` code:

    ```rust
    pub trait Propagation: Sync {
        fn current(&self) -> Option<TraceContext>;
        fn enter(&self, received: Option<TraceContext>);
        fn leave(&self);
    }
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct AlreadySet;
    impl core::fmt::Display for AlreadySet { /* ... */ }
    impl std::error::Error for AlreadySet {}
    pub fn set_propagation(p: &'static dyn Propagation) -> Result<(), AlreadySet>;
    pub fn propagation() -> Option<&'static dyn Propagation>;
    ```

    - **`AlreadySet`.** It has `Display` and `std::error::Error` impls. They are
      the first of either in `ridl-rt`: the port error enums have neither.
    - **The hook.** `current` returns the context to send, and is called just
      before a call or a raise is sent. `enter` receives the context that came
      with a claim, and is called before the claim span exists and before the
      handler runs. `leave` is called after the handler returns, and also when
      it panics. `enter(None)` is a valid call for a claim that carried no
      context, and `leave` is still called to pair with it.
    - **The call order for a claim.** `enter(received)`, then the claim span is
      created with no explicit parent, then the handler runs, then the span is
      closed, then `leave()`. An OpenTelemetry implementation of `enter`
      attaches a context that carries the received span context, and relies on
      `tracing-opentelemetry` choosing a span's parent from the attached context
      when the span is created. That context activation is on by default since
      `tracing-opentelemetry` 0.32.0. The rustdoc of `Propagation` states this
      reliance.
    - **Rejected orders.** Two other orders fail, as the source of
      `tracing-opentelemetry` 0.34.0 shows (`src/layer.rs` and
      `src/span_ext.rs`), with `opentelemetry` and `opentelemetry_sdk` 0.33.0
      and the layer's default configuration. When `enter(received)` has not
      attached the context before the claim span is created, calling
      `set_parent` on the claim span after it is entered returns
      `AlreadyStarted`, because `on_enter` starts the OpenTelemetry span, and
      the claim span keeps the application's span as its parent. Creating the
      claim span as an explicit root (`parent: None`) gives it an empty parent
      context, so it starts a new trace and ignores the received context. No
      test pins these two results.
    - **One hook per process.** `set_propagation` stores the hook in a
      `std::sync::OnceLock`, and a second call returns `AlreadySet` and keeps
      the first hook. No hook is registered by default, and `propagation()`
      returns `None` until the application registers one. `std` is required
      because `ridl-rt` has no `unsafe` code, and `core` atomics cannot store a
      trait object that is set at run time without it.
    - **Alternatives rejected.** `ridl-rt` creating its own W3C ids, with a
      thread-local current context, because no use case needs it and it would
      put `ridl-rt` on the path to its own context propagation framework. A hook
      in each generated crate, because a handler in one generated crate that
      calls a client of another would not see the context, and the application
      would register the hook once for each crate. A dependency on
      `opentelemetry`, because it would break the no-dependency rule of decision
      8 and tie the crate to the application's OpenTelemetry version.
    - **Generated code.** This decision adds the hook and does not call it. The
      generated face still passes `None` until generated observation lands.

23. **Amendment (2026-11-04) — the runtime keeps a signal's last good bytes
    through a check registered by the binding.** `SignalReader` gains the
    required `check_with(&self, iface: InterfaceNo, ord: Ordinal, check: Check)`
    method, and `port::Check` is `fn(&[u8]) -> Result<(), Detection>`.
    `payload::check::<T, E>` adapts `Ref::<T, E>::verify` to that function. The
    [port design record](../design/ridl-rt.md#the-ports) states its receipt and
    registration contract. The generated binding registers one check per signal
    at binding, and the runtime keeps the bytes. No face-side cache or
    allocation is needed. This answers open item 4 and preserves ADR-0020
    decision 6: the runtime names no payload type. The required method breaks
    external runtime implementations, and generated crates need this version of
    `ridl-rt`. The `runtime-crates` and `generated-crate` baseline rows are
    removed under [the approved-break procedure](../../freeze/README.md), with
    both surfaces still required for a release. Refs driftsys/ridl#526.

24. **Amendment (2026-12-10) — the descriptors list nested instances, and a port
    can be borrowed by several views.** Each instance of a nested member
    ([ADR-0037](ADR-0037-nested-interface-members.md)) has its own interface
    number, and [ADR-0038](ADR-0038-nested-members-rust-face.md) reaches it
    through a view of the outer face. The additions:
    - **`contract::NestedInstance`** — `number`, `name` (the instance's catalog
      row name) and `members` (the nested interface's `MEMBERS`), with
      `const fn new`. It is `#[non_exhaustive]`, so a field added later is not a
      breaking change.
    - **`Interface::NESTED: &'static [NestedInstance]`**, with the default
      `&[]`, so an existing `impl Interface` compiles. The generated `impl` of
      an outer interface lists its instances in the (number, name) order of the
      catalog rows.
    - **`attach::InterfaceUse::instance::<I>(instance, role)`**, a `const fn`
      that builds the attach table row of one instance: the catalog of `I` and
      the number, name and members of `instance`.
    - **`port::Borrowed<'a, P>`** — a port over `&'a RefCell<P>` that implements
      `Attached`, `Encoded`, `Clock`, `Wakeable`, `SignalReader`,
      `SignalWriter`, `EventSource`, `EventSink`, `Caller` and, since the
      amendment of 2026-12-22, `StreamCaller`, and no other port trait: not
      `Handler`, `EventRaiseAt`, `StreamHandler`, `FixedReader`,
      `ScannableSignals`, `CoherentSignals` or `SignalWake`, which the `&mut P`
      implementations still forward. A forwarded call borrows the cell for its
      own length only, so several views over one cell make calls in turn. It
      keeps a copy of the port's `CatalogRef`, which `Attached::catalog` returns
      without a borrow. It forwards `Caller::expire_at`, `SignalWriter::commit`
      and `SignalWriter::commit_interface`, so a view of an instance commits
      through the one port with its interface number (driftsys/ridl#1518).
    - **`ReadError::Borrowed`** — what `Borrowed`'s `EventSource::next` returns.
      It takes nothing from the queue, because the face that owns the port takes
      every occurrence and routes it by interface number. `ReadError` is
      `#[non_exhaustive]` (decision 9), so the variant is additive.

    No port trait changes (superseded by two amendments of decision 11: the one
    of 2026-12-12 adds the provided `SignalWriter::commit_interface`, and the
    one of 2026-12-16 adds the provided `SignalReader::tolerance`), the port key
    stays (interface number, ordinal), and no port type gains a `Clone` bound.
    `cargo semver-checks` reports no required update for `ridl-rt`. The rustdoc
    of `Sizes::MAX_BUFFER_SIZE` and `Sizes::EVENT_SOURCE_BUFFER_SIZE` says that
    an outer interface's sizes include its nested interfaces'. Refs
    driftsys/ridl#1512.

## Alternatives considered

| Question                    | Alternative                                                           | Why it was not chosen                                                                                                                                                                                                                      |
| --------------------------- | --------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Identity (decision 1)       | keep `ServiceId`                                                      | the identity studies give a service no number; nothing would produce the type                                                                                                                                                              |
| Identity (decision 1)       | a provisional bit inside `InterfaceNo`                                | a provisional number routes identically to a frozen one, and the bit would take width decision 2 fixes                                                                                                                                     |
| Widths (decision 2)         | keep the note's `u16`                                                 | the IR already carries an ordinal as `uint32`, and the catalog descriptor plan writes `uint32` for both                                                                                                                                    |
| Port binding (decision 3)   | the full `(catalog, interface, ordinal)` key on every call            | a lookup and a pointer on every call, and a catalog field on every result struct                                                                                                                                                           |
| Port binding (decision 3)   | an address handle resolved once                                       | a table per binding in the runtime; a handle is not `const`, so generated dispatch cannot `match` on it, and a handle from one port means nothing to another                                                                               |
| Clause result (decision 4)  | `require`/`ensure` return `Result<(), Violation>`                     | typl v0.1 has no invariant constraint, so the `Violation` would name one that does not exist, and `Handler::settle` reads neither variant's payload                                                                                        |
| Clause result (decision 4)  | the index of the failing clause as the error                          | neither `Contract` variant carries a payload, so reading the index needs one on both plus a wire form for it                                                                                                                               |
| #308 (decision 5)           | a caller field added to `Envelope`                                    | ridl §3.1 defines exactly two fields; the field would expose transport identity above the port and decide E14.2's question in advance                                                                                                      |
| #569 (decision 5)           | a `ReadError` variant that consumes the claim and drops its arguments | `next_claim` would be the one read where a short buffer consumes, which breaks the rule that a `Short` error does not consume and the resize-and-read-again pattern a hand-written provider relies on                                      |
| #569 (decision 5)           | the runtime settles an oversized claim itself and presents the next   | removes resize-and-read-again from `next_claim`, a behaviour change for every `Handler` user, and treats the provider's buffer size as the type's maximum                                                                                  |
| #569 (decision 5)           | defer until a network runtime exists                                  | the defect is reachable today through a raw `Caller` over `ridl-loopback`, and every claim behind the oversized one stays unserved                                                                                                         |
| #309 (decision 6)           | a ninth port that records withheld occurrences                        | a port every runtime must implement, for a reading the reference has not chosen, and it decides E14.2's question in advance                                                                                                                |
| Proof type (decision 7)     | a `#[doc(hidden)]` public `Ref` constructor                           | a convention, not visibility — any crate could still forge a proof                                                                                                                                                                         |
| Proof type (decision 7)     | `Ref` over bytes only, with a required separate `check`               | decoding a flatc-style buffer then needs an unchecked root (`unsafe`) or a second verification pass                                                                                                                                        |
| Features (decision 8)       | let `flatbuffers` pull the dependency in 0.1                          | pins a version before story E11.7 chooses one, and obliges every binary that enables the feature to provide an allocator for a codec that does not exist yet                                                                               |
| Error enums (decision 9)    | `#[non_exhaustive]` on `Contract` and `CallError` too                 | their variants are ridl §10's fixed categories and strata; a new one there is a language change, not a runtime's to add                                                                                                                    |
| Rust version (decision 10)  | `rust-version` equal to the `rust-toolchain.toml` pin                 | it would rise with every toolchain bump, and repeats the pin that ADR-0009 decision 2 keeps in one file                                                                                                                                    |
| Rust version (decision 10)  | no `rust-version` at all                                              | cargo's MSRV-aware resolver and crates.io get no minimum to build against                                                                                                                                                                  |
| Rust edition (decision 10)  | keep `ridl-rt` on the workspace's edition 2024 only                   | the 1.83 minimum cannot build edition 2024, so the crate would break its own `rust-version`; and source ridl emits, copied or generated into an edition-2021 consumer — which compiles as that consumer's own edition — would have no test |
| Forwarding (decision 11)    | no forwarding impls; runtimes hand out short-lived ports              | moves the cost into every runtime rather than removing it, and still admits no face over a reference to a port                                                                                                                             |
| Forwarding (decision 11)    | `impl<P: T + ?Sized> T for Box<P>` in 0.1                             | needs `alloc`, which only the `std` feature brings in since 2026-09-25 (decision 8), and nothing needs a boxed port; deferred rather than rejected                                                                                         |
| Threading (decision 12)     | one runtime struct implementing every port, behind a mutex            | serialises every signal read behind every publication commit, removing the property a signal read is specified to have                                                                                                                     |
| Threading (decision 12)     | `Send + Sync` as supertraits on the port traits                       | excludes a single-threaded `no_std` runtime whose handles use `Cell` or `RefCell` internally, a supported target on the platform ladder                                                                                                    |
| Trace context (decision 21) | the context as a field of `Envelope`                                  | decision 5 keeps `Envelope` at two fields, and a third would grow every stored envelope from 16 to 48 bytes and change ridl section 3.1 and the frame specification                                                                        |
| Trace context (decision 21) | additive `*_traced` send methods with default implementations         | a runtime breaks anyway, because it builds `Claim` and `RawOccurrence` as struct literals; the methods would save only the generated call sites, at the cost of two methods per operation                                                  |
| Trace context (decision 21) | a context held on the port and applied to the next send               | it is stateful, and a context that is not cleared attaches to an unrelated call                                                                                                                                                            |
| Trace context (decision 21) | `#[non_exhaustive]` and constructors on `Claim` and `RawOccurrence`   | `tracestate` is not planned, and the change would move every runtime to constructors, which the other structs under decision 10 do not do                                                                                                  |
| Trace context (decision 21) | defer events to a later study (#752 as filed)                         | the shared-memory region layout the study would measure does not exist (driftsys/ridl#317); rule 3 lets a future region decline the cost, and deferring would make the events field a second breaking release                              |

## Consequences

- **Positive.** A generated client's catalog check happens once, not per call; a
  downstream crate cannot decode a payload without a proof or add a fourth
  payload encoding without an ADR; and the two issues #308 and #309 raised
  against the note have crate-level answers a runtime can build against today,
  with a stated fallback if the reference finalization pass (E14.2) chooses
  differently.
- **Negative — deferred to E14.2.** Two sentences of the ridl reference are now
  known to need correction (the sequence-number scope on a call, and the
  invalid-event-payload delivery) but stay uncorrected until that pass runs; the
  `Init` envelope convention needs a sentence that confirms it, not a
  correction. A reader of the reference alone, without this record, sees the
  older wording until E14.2 adds these sentences. **Note (2026-09-26):** the two
  corrections are made — driftsys/ridl#544 aligned ridl §3.1, §5.1 and §6.1 with
  the frame specification for #308 and #309.
- **Positive — added 2026-09-20.** Once decision 11's impls land, a face can be
  built over a borrowed port, a wrapped port or a test double rather than only
  over a runtime's own value; and from now on the threading model a runtime
  presents is stated where a runtime author reads it, rather than left for story
  E11.9 to settle by implementation (decision 12). Neither costs a breaking
  release: decision 11 is additive and decision 12 adds no bound to any trait.
- **Neutral — the `u16` fallback and the review debt stay open.** Decision 2's
  fallback and the driftsys/ridl#350 items decision 10 leaves open are not
  blocking anything scheduled now, and are recorded here so a future change to
  either is judged against a known list rather than rediscovered. **Note
  (2026-10-12):** Open question 1 closed on 2026-09-22 and Open question 2
  closed on 2026-10-12.

## Open

1. **The `u16` fallback for `Ordinal` and `InterfaceNo`** (decision 2), which
   story E11.1 triggers or not once the frame header is fixed. **Closed
   2026-09-22 by story E11.1**: the frame specification places no bound on a
   header's size, so the fallback is not triggered. A binding whose transport
   carries one of these numbers in a narrower native field range-checks the
   catalog at attach and refuses the session, rather than narrowing the type
   ([the frame specification](../specification/frame-specification.md) §4).
2. **driftsys/ridl#350 items 5, 12, 13 and 14, and `Watermark::seq`**
   (decision 10) — the API questions the reviews of 0.1 raised and did not
   resolve, tracked on that issue. The review debt of driftsys/ridl#348 is
   driftsys/ridl#349.

   **Closed 2026-10-12.** Item 5 is answered by the WebSocket binding
   (driftsys/ridl#890). Item 12 is answered by decision 9's 2026-10-12 amendment
   (driftsys/ridl#903, #909). Item 13 is answered by the 2026-10-10 amendment,
   which removed `PayloadInfo::max_size` (driftsys/ridl#801). Item 14 is
   answered by the typl reference §4.3 and driftsys/ridl#654, and
   driftsys/ridl#802 is closed with a test of its example. `Watermark::seq` is
   removed (the 2026-10-12 amendment of decision 10). driftsys/ridl#349 stays
   open.
3. **The view a proto3 codec chooses** (`&[u8]`, an accessor, or an owned parsed
   value) — story E11.8's, not fixed here.

   **Answered 2026-10-20: the bytes.** The view of every generated
   `Payload<Proto3>` implementation is `ridl_rt::proto3::Verified<'a>`, which
   holds the verified bytes, implements `payload::View`, and has no field
   accessors. proto3 is not a random-access format, so an accessor would be a
   scan of the message, and the generated face reads every payload through
   `decode`, which already returns the owned value. Accessors can be added later
   without a break, as inherent methods of a generated type that does not exist
   yet ([the proto3 codec design record](../design/proto3-codec.md)).
4. **How a generated binding keeps a signal's last good value with no `alloc`**
   — answered 2026-11-04 by decision 23: the runtime keeps the bytes; the
   binding registers the check.
5. **`Box<P>` forwarding** (decision 11), deferred until a cargo feature brings
   `alloc` into this crate and something needs a boxed port.

   **Reworded 2026-09-26 (lane F, decision 11's amendment).** `alloc` is
   reachable under `std` since 2026-09-25, so the condition is now only the
   second half: something that needs a boxed port.
6. **A wake hook** — whether a port gains a way to register interest in the
   arrival of a reply, an occurrence or a claim, or whether waiting stays a
   runtime's own loop. Every port method returns immediately, which this record
   keeps; what an adapter that presents a reply as a future does instead of
   polling is a frame and transport question, left to stories E11.1 and E11.9.
   Tracked as driftsys/ridl#350 item 17; items 15 and 16 of that issue are the
   two the 2026-09-20 amendment settles.

   **Closed 2026-09-26 by decision 13**, the `Wakeable` port extension: a port
   gains `wake_on(what: Interest, waker)`, every port method still returns at
   once, and the waiting is a future's, in generated code (ADR-0023 decision 6)
   or in `task::block_on`.

## Documents amended

| Document                                                                                         | Change                                                                                                                                                                                                                                                                                                                           |
| ------------------------------------------------------------------------------------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| [ADR-0007](ADR-0007-e1-execution.md)                                                             | decision 14's 2026-09-14 amendment now points at this record and [the `ridl-rt` design record](../design/ridl-rt.md) rather than at the working `docs/wip/` spec, which this pull request archives, and now also points at R-12 of that archived spec, noting that this record's decision 10 replaces R-12's `rust-version` item |
| [ADR-0020](ADR-0020-third-encoding-runtime-layering-and-plugin-system.md) decision 5             | its 2026-09-13 amendment (the `strata` → `error` rename) now points at [the archived spec](../archive/2026-09-13-ridl-rt-v0.1-design.md) rather than at the working `docs/wip/` spec, which this pull request archives                                                                                                           |
| [ADR-0006](ADR-0006-walking-skeleton-execution.md) decision 1                                    | a 2026-09-14 amendment records that `ridl-rt` is on edition 2021, tested as both editions under this record's decision 10; a 2026-10-12 correction drops "the one workspace crate" and points at [ADR-0029](ADR-0029-stability-policy.md) decision 5, which owns the list of crates on edition 2021                              |
| [ADR-0009](ADR-0009-toolchain-and-gate-parity.md) decision 4                                     | a 2026-09-14 amendment records that `cargo fmt --all`'s style edition now follows each crate's own edition rather than one workspace-wide value, because `ridl-rt` is edition 2021 and every other crate is edition 2024                                                                                                         |
| [the `ridl-rt` design record](../design/ridl-rt.md), "The ports"                                 | two paragraphs record the forwarding impls of decision 11 and the handle model of decision 12                                                                                                                                                                                                                                    |
| [the `ridl-rt` design record](../design/ridl-rt.md), "The ports"                                 | a 2026-10-12 amendment adds `Encoded` to the traits forwarded for `&P` (decision 11)                                                                                                                                                                                                                                             |
| [the `ridl-rt` design record](../design/ridl-rt.md), the API table and the feature paragraph     | `Builder::push_offset_vector` joins the `flatbuffers` row, and the paragraph's claim that a field's inline offset and a table's size are the projection's facts is corrected: they are the codec emitter's, because no other emitter can observe them (2026-09-21, story E11.7, stage K5)                                        |
| [the roadmap](../ROADMAP.md), story E11.9, then E11.15                                           | its `Done when` gains the handle model of decision 12: the loopback exposes one handle per port role, its reader handle is `Sync`, and it offers the aggregate the generated face is built over. E11.9 was split on 2026-09-20 (driftsys/ridl#445) and that clause moved to story E11.15's row unchanged                         |
| [ADR-0020](ADR-0020-third-encoding-runtime-layering-and-plugin-system.md) decision 5             | a 2026-09-26 amendment records `correlate` as the seventh unconditional module (decision 15)                                                                                                                                                                                                                                     |
| [ADR-0020](ADR-0020-third-encoding-runtime-layering-and-plugin-system.md) decisions 5 and 9      | a 2026-10-10 amendment records `Sizes<E>`, `Payload::Buffer`, `port::Encoded` and the `encodings` option (decisions 10, 11, 17 and 19 here)                                                                                                                                                                                      |
| [ADR-0023](ADR-0023-interaction-face-generation.md)                                              | its 2026-09-26 amendment, decision 6, is the face built over decisions 13 to 16; the two records were amended together                                                                                                                                                                                                           |
| [ADR-0018](ADR-0018-runtime-core-and-generated-surface.md) open question 5                       | a 2026-09-26 note answers it for the generated face (note F-15)                                                                                                                                                                                                                                                                  |
| [the frame specification](../specification/frame-specification.md) §5.3, §5.4, §5.6, §8 and §9.6 | `Busy` crosses as a `response` outcome (decision 14), written in story E11.16's pull request                                                                                                                                                                                                                                     |
| [the `ridl-rt` design record](../design/ridl-rt.md)                                              | the module table, the ports, the errors and the helpers sections follow decisions 13 to 17 as each story lands; its "seven unconditional modules" sentence lands with E11.18; the `Handler` bullet states decision 5's 2026-09-26 amendment                                                                                      |
| [the roadmap](../ROADMAP.md), stories E11.16 and E11.18                                          | `Wake` is `Interest`, and "FIFO slot waiters" is "every `Slot` waiter woken on a reclaim" (decisions 13 and 15)                                                                                                                                                                                                                  |
| `crates/ridl-rt/src/port.rs`                                                                     | `SignalReader::read`'s zero-bytes rule (decision 17) and the `Box<P>` comment (decision 11) are doc-comment changes made with this amendment; the `Handler` docs state decision 5's 2026-09-26 amendment, the returned claim                                                                                                     |
| [ADR-0023](ADR-0023-interaction-face-generation.md) decision 6                                   | a 2026-09-28 note records that the settlement table gains the `ReadError::ShortClaim` row (decision 5's 2026-09-28 amendment)                                                                                                                                                                                                    |
| [the `ridl-rt` design record](../design/ridl-rt.md)                                              | the `Handler` bullet, the `Short` rule and the `ReadError` listing state decision 5's 2026-09-28 amendment                                                                                                                                                                                                                       |
| [the interaction-face design record](../design/interaction-face.md)                              | the settlement table and the internal step's text state how `serve` settles a `ShortClaim` (decision 5's 2026-09-28 amendment)                                                                                                                                                                                                   |
| [the `ridl-loopback` design record](../design/ridl-loopback.md)                                  | the claim section and the `forget` table state the offered claim (decision 5's 2026-09-28 amendment)                                                                                                                                                                                                                             |
| [the `ridl-rt` by example technote](../technotes/ridl-rt-by-example.md)                          | the settlement table gains the `ShortClaim` row (decision 5's 2026-09-28 amendment)                                                                                                                                                                                                                                              |
| `crates/ridl-rt/src/port.rs`                                                                     | `ReadError::ShortClaim`, its doc, and the `Handler::next_claim` and `Handler::settle` docs state decision 5's 2026-09-28 amendment                                                                                                                                                                                               |
| [the `ridl-rt` design record](../design/ridl-rt.md), "The payload encodings and the proof type"  | the listing gains `payload::View` (decision 20)                                                                                                                                                                                                                                                                                  |
| [the FlatBuffers codec design record](../design/flatbuffers-codec.md)                            | the view's `bytes` is a trait method, the `__ridl_fb_*` functions are spelled from the declared name, and the `Wire` alias is gone (decision 20 and the 2026-09-29 note on decision 7)                                                                                                                                           |
| [ADR-0020](ADR-0020-third-encoding-runtime-layering-and-plugin-system.md) decision 5             | a 2026-09-28 amendment records `face` as the eighth unconditional module (decision 19)                                                                                                                                                                                                                                           |
| [ADR-0023](ADR-0023-interaction-face-generation.md)                                              | its second 2026-09-28 amendment, decision 7, is the face built over decision 19's traits; the two records were amended together                                                                                                                                                                                                  |
| [the `ridl-rt` design record](../design/ridl-rt.md)                                              | the module table and a `face` section state decision 19                                                                                                                                                                                                                                                                          |
| [the interaction-face design record](../design/interaction-face.md)                              | the consumer face, the provider face and the blocking module state which methods are trait methods, and the collision paragraph states the rule a consumer follows (ADR-0023 decision 7)                                                                                                                                         |
| [the `ridl-rt` by example technote](../technotes/ridl-rt-by-example.md)                          | its examples carry the `use ...::prelude::*;` line and name the traits (ADR-0023 decision 7)                                                                                                                                                                                                                                     |
| `crates/ridl-rt/src/lib.rs`, `crates/ridl-rt/README.md`                                          | the crate documentation and the README name the `face` module (decision 19)                                                                                                                                                                                                                                                      |
| [ADR-0023](ADR-0023-interaction-face-generation.md)                                              | its 2026-10-06 amendment records that the generated face passes `None` as the trace context (decision 21)                                                                                                                                                                                                                        |
| [the `ridl-rt` design record](../design/ridl-rt.md)                                              | the module table gains `trace`, and the ports section gains the three signatures, the two fields and the four delivery rules (decision 21)                                                                                                                                                                                       |
| [the `ridl-rt` by example technote](../technotes/ridl-rt-by-example.md)                          | the `Claim` description names its `trace` field (decision 21)                                                                                                                                                                                                                                                                    |
| [the frame specification](../specification/frame-specification.md) §2                            | `TraceContext` joins the `ridl-rt` names that are not on the frame (decision 21)                                                                                                                                                                                                                                                 |
| `crates/ridl-rt/src/port.rs`                                                                     | the `Caller`, `EventSink`, `Handler` and `EventSource` docs state the four delivery rules (decision 21)                                                                                                                                                                                                                          |
| [ADR-0020](ADR-0020-third-encoding-runtime-layering-and-plugin-system.md) decision 5             | a 2026-10-06 amendment records `trace` as the ninth unconditional module (decision 21)                                                                                                                                                                                                                                           |
| `crates/ridl-rt/src/lib.rs`, `crates/ridl-rt/README.md`                                          | the crate documentation and the README name the `trace` module (decision 21)                                                                                                                                                                                                                                                     |
| [the `ridl-rt` design record](../design/ridl-rt.md)                                              | the `trace` row of the module table lists `Propagation`, `AlreadySet`, `set_propagation` and `propagation` (decision 22)                                                                                                                                                                                                         |
| `crates/ridl-rt/src/lib.rs`, `crates/ridl-rt/README.md`, `crates/ridl-rt/Cargo.toml`             | the crate documentation names the `trace` hook and no longer calls `task` the one module that links the standard library; the README and the feature comment name the hook (decision 22)                                                                                                                                         |
| [the `ridl-rt` design record](../design/ridl-rt.md), the `payload` item list                     | `Violation.type_name` is `Option<&'static str>` (decision 9's 2026-10-12 amendment)                                                                                                                                                                                                                                              |
| [the frame specification](../specification/frame-specification.md) §2 and §9.6                   | a `contract(InvalidValue)` outcome decoded from a frame carries the `Rule` alone and has no type name; a consumer's own detection names its type (decision 9's 2026-10-12 amendment)                                                                                                                                             |
| [the `ridl-rt` by example technote](../technotes/ridl-rt-by-example.md)                          | a violation the generated code detects, or an in-process transport delivers, names its type; only a `contract(InvalidValue)` outcome decoded from a frame has `type_name` `None` (decision 9's 2026-10-12 amendment)                                                                                                             |
| `crates/ridl-rt/src/payload.rs`                                                                  | the `Violation` and `Rule` docs state that `type_name` is `None` only for a `contract(InvalidValue)` outcome decoded from a frame and `Some` otherwise, and that a `Rule` variant is added only together with a new frame version (decision 9's 2026-10-12 amendment)                                                            |
| [the `ridl-rt` design record](../design/ridl-rt.md), "The ports"                                 | the `Watermark` listing has no `seq` field, and a sentence points to this decision's 2026-10-12 amendment and states that `Changed::seq` carries each signal's own sequence number (decision 10's 2026-10-12 amendment)                                                                                                          |
| [the `ridl-loopback` design record](../design/ridl-loopback.md)                                  | the `Watermark` bullet states that a mark records the interface and the generation, with no sequence number, and the open `Watermark::seq` question is removed from the open items (decision 10's 2026-10-12 amendment)                                                                                                          |
| `crates/ridl-rt/src/port.rs`                                                                     | the `Watermark` doc states that a mark records the interface and the generation, with no sequence number, and that each `Changed` entry carries its own sequence number (decision 10's 2026-10-12 amendment)                                                                                                                     |
| `crates/ridl-rt-conformance/src/scannable.rs`                                                    | the scan contract tests no longer build or assert `Watermark::seq` (decision 10's 2026-10-12 amendment)                                                                                                                                                                                                                          |
| `crates/ridl-rt/README.md`                                                                       | the README says that the API questions the reviews of 0.1 raised are settled and links driftsys/ridl#350 (decision 10's 2026-10-12 amendment)                                                                                                                                                                                    |
| [the `ridl-rt` design record](../design/ridl-rt.md), "Versioning"                                | the section points to this decision's 2026-10-12 amendment as the record that settled driftsys/ridl#350's API questions                                                                                                                                                                                                          |
| [frame-specification.md](../specification/frame-specification.md)                                | Section 9 states registration without runtime type knowledge; section 5.1 covers init on rejection and dropping the last good value on unsubscribe. (2026-11-04, decision 23)                                                                                                                                                    |
| [ridl-rt.md](../design/ridl-rt.md)                                                               | The ports define Check and check_with; payload::check adapts verification. (2026-11-04, decision 23)                                                                                                                                                                                                                             |
| [interaction-face.md](../design/interaction-face.md)                                             | Bind::new registers signal checks; reads preserve zero-byte invalid causes. (2026-11-04, decision 23)                                                                                                                                                                                                                            |
| [ridl-loopback.md](../design/ridl-loopback.md)                                                   | Commit calls the shared check; touch preserves detections and invalidate declares invalidity. (2026-11-04, decision 23)                                                                                                                                                                                                          |
| [ridl-transport-ws.md](../design/ridl-transport-ws.md)                                           | D-13 covers a backend check reporting Detected. (2026-11-04, decision 23)                                                                                                                                                                                                                                                        |
| [ridl-rt-by-example.md](../technotes/ridl-rt-by-example.md)                                      | The signal sketch includes registration and the invalid-value rule. (2026-11-04, decision 23)                                                                                                                                                                                                                                    |
| [ridl-rt.md](../design/ridl-rt.md)                                                               | The module table, the descriptors, the ports and the errors name `NestedInstance`, `Interface::NESTED`, `InterfaceUse::instance`, `Borrowed` and `ReadError::Borrowed`. (2026-12-10, decision 24)                                                                                                                                |
| [ridl-rt-by-example.md](../technotes/ridl-rt-by-example.md)                                      | The `Interface` sketch includes `NESTED`. (2026-12-10, decision 24)                                                                                                                                                                                                                                                              |
| [ridl-rt.md](../design/ridl-rt.md)                                                               | The `SignalWriter` listing includes the provided `commit_interface`, and the ports section states its contract. (2026-12-12, decision 11)                                                                                                                                                                                        |
| [ridl-rt.md](../design/ridl-rt.md)                                                               | The `Borrowed` paragraph of the ports section lists `StreamCaller` among the traits it implements. (2026-12-22, decision 24)                                                                                                                                                                                                     |
| [ridl-rt.md](../design/ridl-rt.md)                                                               | The `SignalReader` listing includes the provided `tolerance`, and a section states the rule of the consumer tolerance. (2026-12-16, decision 11)                                                                                                                                                                                 |
| [ridl-rt-by-example.md](../technotes/ridl-rt-by-example.md)                                      | The `SignalWriter` sketch includes `commit_interface`. (2026-12-12, decision 11)                                                                                                                                                                                                                                                 |
| [ridl-rt.md](../design/ridl-rt.md)                                                               | The module table, the descriptor listing and the nested-instance paragraph name `NestedMember` and `Instance`. (2026-12-19, decision 24)                                                                                                                                                                                         |
| `crates/ridl-rt/src/port.rs`                                                                     | the module documentation states that a participant is not excluded from what it sends (2026-12-23, decision 12)                                                                                                                                                                                                                  |
| [writing-a-port.md](../book/writing-a-port.md)                                                   | "The port traits" states what a runtime does for such a participant, and "Testing a port" the second attachment (2026-12-23, decision 12)                                                                                                                                                                                        |
| `crates/ridl-rt-conformance`                                                                     | the `identity` group gains `identity_one_instance_receives_what_it_sends` (2026-12-23, decision 12)                                                                                                                                                                                                                              |
| [ridl-rt.md](../design/ridl-rt.md)                                                               | The ports section states that a participant is not excluded from what it sends. (2026-12-23, decision 12)                                                                                                                                                                                                                        |

## References

- [`docs/archive/2026-09-13-ridl-rt-v0.1-design.md`](../archive/2026-09-13-ridl-rt-v0.1-design.md)
  — the full reasoning trail (sections R-1 to R-12), archived once this record
  and [the design record](../design/ridl-rt.md) carried its content forward
- [the `ridl-rt` design record](../design/ridl-rt.md) — the crate's modules and
  full type and trait surface, as built
- [ADR-0007](ADR-0007-e1-execution.md) decision 14 — the crate's version number,
  its tag, and the maintainer acts that create and publish it
- [ADR-0020](ADR-0020-third-encoding-runtime-layering-and-plugin-system.md)
  decisions 1 and 5 — the three payload encodings and the crate's module list
- [ridl language reference](../specification/ridl-language-reference.md) — §3.1
  the envelope, §4.5 provenance, §5.2 and §10.3 event delivery and serialization
  failure, §10.2 the contract categories, §11 identity
- `crates/ridl-rt/src/contract.rs`, `crates/ridl-rt/src/payload.rs`,
  `crates/ridl-rt/src/encoding.rs` — the identity types, the proof type and the
  sealed `Encoding` trait as built
- [`2026-09-25-async-face-design.md`](../archive/2026-09-25-async-face-design.md)
  — lane F's design note, F-1 to F-15, and the disposition that ratifies
  decisions 13 to 18
- [ADR-0023](ADR-0023-interaction-face-generation.md) decision 6 — the generated
  clients and `serve` built over decisions 13 to 16
- `crates/ridl-rt/src/task.rs`, `sample.rs`, `contract.rs` — the `std` feature
  and the E11.19 helpers as built; driftsys/ridl#509 — the amendments issue

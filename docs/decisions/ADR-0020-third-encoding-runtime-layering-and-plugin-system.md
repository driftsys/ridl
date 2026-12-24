# ADR-0020 — The third payload encoding, the runtime layering, and the codegen plugin system

## Status

Proposed — 2026-09-12. Scope: three subjects the 2026-09-12 re-scope settled
that no earlier record covers — a third payload encoding beside proto3 and
FlatBuffers, how the runtime material is layered in each language, and the
contract an out-of-tree codegen backend implements. It is not epic-scoped: it
binds every backend this workspace or the ecosystem grows and the runtime
material in every language, in the way
[ADR-0018](ADR-0018-runtime-core-and-generated-surface.md) binds what a backend
emits and [ADR-0016](ADR-0016-schema-projection-and-the-name-transform.md) binds
how identity projects.

It **amends [ADR-0018](ADR-0018-runtime-core-and-generated-surface.md) decision
3** — two encodings become three, and the codec-in-wasm boundary is settled
(decisions 1 and 2) — and **extends its decision 6's layering** into named
crates and packages per language (decisions 5 to 7). It **restores the plugin
protocol to the critical path** (decisions 8 to 12), which the
roadmap-simplification note's S-27 had proposed and the earlier sequencing had
placed behind a browser playground. The in-place amendments this record causes
are listed in **Documents amended**; each is written into the record it belongs
to, not here.

**Amended 2026-11-29 — decision 6, `ridl-rt-timed` is the layer above the port
traits.** The crate wraps an attached port and sends the signals and events a
provider writes at the times the timing contract of their members allows. It
depends on `ridl-rt` and `tracing`, and on `tokio` and `futures-sink` under its
`tokio` feature, which is off by default. A row is added to decision 6's table;
the as-built record is
[`walking-skeleton-architecture.md`](../technotes/walking-skeleton-architecture.md).

**Amended 2026-11-30 — decision 6, `ridl-rt-timed` also depends on
`futures-core`, and has a consumer side.** The `ridl-rt-timed` row lists
`futures-core` beside `tokio` and `futures-sink` under the `tokio` feature,
because the consumer of the crate is a `futures_core::Stream` under that
feature. The row also describes both sides of the crate: the provider's wrapper
and the consumer that yields what a port publishes. The row is changed in place.

**Amended 2026-11-12 (driftsys/ridl#1262) — decisions 6 and 7, the TypeScript
port interfaces are named and the transport package depends on the runtime
package.** `@driftsys/ridl-runtime` carries the consumer port interfaces
`Caller`, `SignalReader`, `EventSource` and `StreamCaller`, and the provider
ports follow with the TypeScript emulator (driftsys/ridl#290). They are
Promise-based, not poll-based: they keep the split by interaction kind and the
byte-only boundary of the Rust ports, and they address a member by interface
number and ordinal. `@driftsys/ridl-transport-ws` implements the four consumer
ports with `Session`, so it depends on `@driftsys/ridl-runtime`, as the
2026-10-20 amendment allowed. The generated TypeScript module of a package with
`codec = true` holds a client class, `<Interface>Client`, for each interface
that has a member with a method or a nested member with an accessor, bound to
those ports, and neither names a transport nor imports one. The
`@driftsys/ridl-runtime` and `@driftsys/ridl-transport-ws` rows of decision 6's
table and decision 7's first paragraph are changed in place; the as-built
records are [`ts-codec-table.md`](../design/ts-codec-table.md) and
[`ridl-transport-ws-ts.md`](../design/ridl-transport-ws-ts.md).

**Amended 2026-10-24 (driftsys/ridl#1047) — decision 6, the `descriptor` feature
has no minimum of its own.** The minimum Rust version of every runtime crate is
now 1.88 ([ADR-0029](ADR-0029-stability-policy.md)), so `ridl-transport-ws`
needs no later Rust with its `descriptor` feature on. The feature stays optional
and off by default, because of the weight of its dependencies. The
`ridl-transport-ws` row is changed in place.

**Amended 2026-10-24 — decision 6, `ridl-transport-ws` reads the catalog
descriptor under a feature.** The `ridl-transport-ws` row said `ridl-rt` alone.
The crate gains the optional feature `descriptor`, off by default, which adds
`ridl-descriptor` with its default features off, the `no_std` reader, so that an
embedder can build the member table it gives the server from a
`<unit>.catalog.binfb` file (driftsys/ridl#985). With the feature on the crate
needs Rust 1.88, the minimum of planus 1.3.0; with it off the minimum stays 1.83
(ADR-0029). The row is changed in place. Since 2026-11-04, `ridl-loopback` also
reads the deployment descriptor under its optional `node` feature, with
descriptor defaults off. With the feature on, the crate reaches planus through
`ridl-descriptor`. Decision 5's amendment of 2026-10-03 names the toolchain as
the side that may depend on planus and forbids it to `ridl-rt` and every
generated package; those two rules are unchanged, and the two runtime crates
that reach planus are `ridl-transport-ws` under `descriptor` and `ridl-loopback`
under `node`.

**Amended 2026-10-21 — decision 6 and open item 2, the TypeScript runtime
package is named and both TypeScript packages publish to npm.** The runtime
package is `@driftsys/ridl-runtime`. It is not called `ridl-rt`, because
[ADR-0018](ADR-0018-runtime-core-and-generated-surface.md) already gives that
name two meanings, the engine and the library, and a third would add to the
ambiguity. Both TypeScript packages of decision 6, `@driftsys/ridl-runtime` and
`@driftsys/ridl-transport-ws`, are published to npm under the `driftsys` scope.
A generated package is published by whoever runs `ridlc`, under a name that
person chooses. It ships its own wasm codec beside its generated TypeScript, and
it depends on `@driftsys/ridl-runtime` and never on a transport. Publishing the
same two packages to JSR as well stays with driftsys/ridl#992. The name is
changed in place in decision 6's table and in open item 2; no other decision
changes.

**Amended 2026-10-20 — decision 6, the TypeScript WebSocket package depends on
nothing until the runtime package exists.** The TypeScript WebSocket package row
said it depends on "the runtime package". That package is not written, and its
name is still open (open item 2). The TypeScript WebSocket package is built as
`@driftsys/ridl-transport-ws` at `packages/ridl-transport-ws/`, and it imports
nothing: it carries payload bytes without decoding them, so it needs no port
interface and no codec from a runtime package. A dependency on a package that
does not exist would block the transport for no gain. When the runtime package
exists, the transport may take its port interfaces as a dependency, and the row
then says so. The row is changed in place. Open item 2 records the location. The
package's as-built record is
[`ridl-transport-ws-ts.md`](../design/ridl-transport-ws-ts.md).

**Amended 2026-10-19 — decision 6, the WebSocket transport has no WebSocket
dependency.** The `ridl-transport-ws` row said "`ridl-rt` and a WebSocket
crate". The crate writes the server side of RFC 6455 itself, so its only
dependency is `ridl-rt`. The embedder's build compiles every dependency of a
crate it links, and the server side of RFC 6455 is a small part of this crate: a
WebSocket crate would add its own dependency tree to that build for a few
hundred lines of code. A WebSocket client is a dev-dependency of the crate's
tests only. The row is changed in place.

**Amended 2026-09-22 — decision 11, the parity test.** The parity test runs over
the in-tree Rust backend, not the TypeScript one: Kotlin precedes TypeScript in
the sequence (the lane P driver's D-P1), so the TypeScript backend is not the
next backend written against the contract and a `ridlc-gen-ts` binary would
prove the protocol for a backend that is not on the critical path. The amendment
is written into decision 11 in place. Its second half, "what stood until the
port", was amended again the same day when stage P4 ported the Rust backend: the
Rust parity test exists, in `crates/ridlc-gen-rust/tests/parity.rs`, and the
`ridlc-gen-model` one stays beside it. Decisions 8, 9, 10 and 12 are unchanged;
the as-built record of the contract and the two hosts is
[`docs/design/codegen-plugins.md`](../design/codegen-plugins.md).

**Amended 2026-10-03 — decision 5, planus is not the FlatBuffers runtime
`ridl-rt` may take.** Sebastien's decision of 2026-10-03, recorded as answer 8
in section 4 of the
[lane E16 driver](../archive/2026-10-03-lane-e16-catalog-descriptor-driver.md),
is: the toolchain may depend on planus — `ridl-descriptor`, and through it
`ridlc` and `ridl` — and `ridl-rt` and every generated package must not. The
amendment is written into decision 5 in place, with this record's reading of
that answer; the other decisions are unchanged.

Its reasoning trail is
[`docs/archive/2026-09-12-release-scope-and-plugin-system-design.md`](../archive/2026-09-12-release-scope-and-plugin-system-design.md),
whose §3.3, §3.4, §3.5 and §3.8 carry the alternatives this record summarises,
and
[`docs/wip/2026-09-08-ridl-rt-design.md`](../wip/2026-09-08-ridl-rt-design.md),
which is the library decisions 5 and 6 place.

**Amended 2026-10-05 — decision 9, the deployment section.** The request carries
a third thing beside the model and the options: the selected deployment's layout
inputs (driftsys/ridl#715).

**Amended 2026-10-06 — decision 9, the marker and the header.** The request
carries two more host facts, `generated_marker = 7` and `header = 8`
(driftsys/ridl#746).

**Amended 2026-10-07 — decision 9, the request reader ignores unknown keys.**
`ridl_ir::codegen::request_from_json` ignores a key it does not know at every
nesting level of the request (driftsys/ridl#759). The response reader and the IR
readers stay strict.

**Amended 2026-10-08 — decision 6, `ridl-rt-conformance` is published.** The
table of decision 6 said the port contract suite is not published. It is
published with every crate whose manifest does not set `publish = false`, at a
`v<version>` tag and at the workspace version, so that a runtime outside this
repository adds it as a dev-dependency and runs the suite. Its public surface
follows the port contract of `ridl-rt` at the same version. Sebastien's decision
of 2026-10-08.

**Amended 2026-10-10 — open item 5, the codegen-model file is not the request's
bytes.** The `--emit codegen-model` file holds the request's `model` field as
the same JSON value. The request nests the value one indentation level deeper,
so the two are equal as JSON and not as bytes (driftsys/ridl#751). The amendment
is written into the open item in place.

**Amended 2026-10-10 — decisions 5 and 9, on-request encodings.** `contract`
loses `EncodedSizes` and `Unsized` and gains `Sizes<E>`; `payload::Payload<E>`
gains `Buffer`; `port` gains `Encoded`; a generated package enables one
`ridl-rt` feature per named encoding. The request carries the `encodings`
option. The record stays Proposed.

**Amended 2026-10-13 — open items 7 to 9.** Three open items are added: the
place of FlatBuffers among the encodings once proto3 exists, JSON at the edges
of JavaScript applications, and a `ridl-rt` consumer of the catalog. No decision
changes.

**Amended 2026-10-12 — decision 6, the WebSocket transport carries the session's
encoding.** The `ridl-transport-ws` row said "proto3-framed". The frame
specification §11.1, version 0.2.0, fixes no encoding for the WebSocket binding:
a session carries the encoding its `attach` names, and the transport offers
proto3 when the program names none. The row is changed in place.

**Amended 2026-10-12 — decision 3, the `#[repr(C)]` removal landed ahead of the
backend it was sequenced with.** The decision tied the removal to roadmap story
E11.12, the `repr(C)` backend (since renamed `podbuf`) that replaces the
attribute, which was not built at the time. It is taken now instead, because
[ADR-0029](ADR-0029-stability-policy.md) freezes the generated crate and the
attribute is part of that surface: removing it before the surface's row is added
to `freeze/surfaces.toml` costs nothing, and removing it after would be a break
of a frozen surface. The amendment is written into decision 3 in place; what
that decision says about the layout belonging to decision 1's separate struct is
unchanged.

**Amended 2026-10-25 — decisions 1, 5 and 9, the encoding is named `podbuf`.**
Decision 1's encoding is named `podbuf`, where it was named `repr(C)`. Decision
5's cargo feature is `podbuf`, where it was `repr-c`; the marker type is
`ridl_rt::encoding::Podbuf`. Decision 9's `encodings` option name is `podbuf`.
The frame's encoding tag 3 keeps its value, and the codegen protocol's enum
value 3 is named `ENCODING_PODBUF`. The catalog descriptor's `Encoding` value 2
is named `Podbuf`. Decisions 1, 5 and 9 are changed in place. The name stands
for "plain old data buffer": the head is a plain-old-data `#[repr(C)]` struct,
and `#[repr(C)]` stays as the description of how the head is laid out. The
record stays Proposed.

**Amended 2026-10-27 — decision 4 and open item 1, the projection record is
written.** [ADR-0031](ADR-0031-podbuf-projection-rules.md) is the projection
record that decision 4 asks for: it fixes the bytes of the `podbuf` encoding
(the preamble, the first-fit law, the descriptors, `verify`, evolution). Open
item 1 is closed: `Inline` stays FlatBuffers' struct read in place, and `podbuf`
is the in-place encoding for a consumer that links no reader library, so
decision 2's matrix is unchanged. Decision 4 and open item 1 are changed in
place. The record stays Proposed.

## Context

Three problems came out of one session, and each has the same shape: a record
that fixed a number or a name before there was a case to fix it against.

**Two encodings do not cover every consumer.** ADR-0018 decision 3 fixed proto3
for a stream and FlatBuffers for a mapped or within-node path, and its decision
6 dropped C as a language target because the header that backend produced was
the whole output — layout only, omitting every type carrying a string, an
optional or a collection, omitting every interface, with no `extern "C"`
functions to match it. Both findings stand. What neither covers is a consumer
that reads a struct at a fixed offset and links no reader library: a legacy C
program, and a Rust consumer that wants a payload encoding with no FlatBuffers
dependency. That consumer needs an encoding, not a language backend.

**The runtime material had no layering.** ADR-0018 decision 16 made the runtime
an epic and the ridl-rt design note's §0 moved the engine out of this repository
and took the name `ridl-rt` for the library that remains. The note left three
questions unanswered: whether the port traits are a crate of their own, where a
transport lives, and what the TypeScript side is made of. Until those are
answered, "generated Rust links `ridl-rt`" does not say what a consumer takes on
when it links it, and two people writing two emulators would share no transport.

**Each backend re-derives the same semantics from the raw IR.**
`crates/ridl-backend-ts/src/lib.rs` records in its module header that its init
derivation mirrors the Rust backend's `Default` derivation, and its
init-function derivation records the same for the leaf-recursion rule of typl
§5.8, naming `crates/ridl-backend-rust/src/defaults.rs`. The name transform, the
width derivation, the tombstone handling and the width-to-`bigint` decisions are
duplicated the same way. A third language written against the raw IR implements
all of it a third time, and the plugin protocol as previously sequenced —
roadmap E4.5, behind a browser playground — would have shipped that duplication
as its public contract.

## Decision

1. **A third payload encoding: `podbuf`.** The encoding is three artifacts from
   one IR: a generated `#[repr(C)]` layout struct per type the encoding can
   carry, a C header describing the same layout, and a generated codec between
   the layout struct and the domain type. It serves two uses — a wire payload
   where FlatBuffers is not wanted, and a C-readable layout for interoperation
   with a legacy consumer.

   **This is not C restored as a language target.** ADR-0018 decision 6 rejected
   that because the header was the entire output and its omissions were silent.
   Here the header is one artifact of a payload encoding whose Rust side carries
   the codec, the constraint checks and the domain types. And the encoding is
   **total**, which is what makes that difference checkable rather than a matter
   of intent: it is total over shape by
   [ADR-0016](ADR-0016-schema-projection-and-the-name-transform.md) decision 6
   and total over names by [ADR-0017](ADR-0017-proto3-projection-rules.md)
   decision 4, as every projection before it is. So a typl construct the
   encoding cannot carry is a diagnostic naming it, never a declaration left out
   of the header.

   This amends ADR-0018 decision 3's "two encodings and no more". It does not
   reopen that record's deferred `repr(C)` **store**: the store layout stays
   deferred on its own reasoning — verification is boundary-scoped,
   build-then-flip survives a writer crash better than a seqlock, and a vtable
   absorbs the width flips of typl §17.11 — and this decision is about a
   payload.

2. **The encoding matrix, with the codec-in-wasm boundary settled as
   FlatBuffers.** ADR-0018 decision 3's rule is kept and one classification
   under it is corrected.

   | Boundary                                                                                | Encoding    | Why                                                                                                             |
   | --------------------------------------------------------------------------------------- | ----------- | --------------------------------------------------------------------------------------------------------------- |
   | Serialized into a stream — CAN, SOME/IP, DDS, a WebSocket                               | proto3      | compact and schema-evolvable at once, so version skew between independently updated peers is survivable         |
   | Mapped or passed within a node — a shared-memory store or queue, a local socket, Binder | FlatBuffers | the receiver is handed a buffer it reads in place, with one copy or none                                        |
   | A wasm codec and the host it was generated with                                         | FlatBuffers | both sides come from one IR at one time, so there is no skew to survive, and the host reads the buffer in place |
   | A wasm guest that updates independently of its host                                     | proto3      | decision 3's original case: skew is possible, so the encoding has to survive it                                 |
   | A C reader, or any consumer that links no reader library                                | `podbuf`    | a field at a fixed offset needs no reader library at all                                                        |

   ADR-0018 decision 3 put proto3 on "the wasm guest boundary" without dividing
   the two wasm cases, and its stated reason was that decision 14 makes the
   guest updatable independently of the host. That reason holds for a behaviour
   guest — an rmdl component compiled to wasm — and does not hold for the codec
   of decision 7, which `ridlc` generates from the same IR as the TypeScript
   that calls it and which ships with it. Under decision 3's own rule that
   boundary is within a node, so it carries FlatBuffers, and the consequence is
   that a TypeScript consumer reads the buffer in place through generated
   accessors and no materialized object crosses the wasm boundary on a read.

   The coupling the classification rests on is a requirement of this record, not
   an observation about how the pair happens to be built: a package's wasm codec
   and the TypeScript that calls it are one generated unit — one `ridlc`
   invocation over one IR — published and versioned together. A codec
   instantiated against TypeScript generated from a different IR is outside this
   record's contract, and no encoding is defined for that pairing.

   This closes the open item the roadmap carries against ADR-0018 decision 3 and
   answers the first bullet of the design note's §4.

3. **The domain types do not carry `#[repr(C)]`.** They stay the value objects
   of roadmap epic E10 — a private field and a checked constructor. A scalar
   newtype may additionally carry `#[repr(transparent)]`, which constrains its
   content not at all. The layout struct of decision 1 is a separate generated
   type, and the generated codec is the only thing that converts between the
   two.

   Putting `#[repr(C)]` on the domain types themselves would confine every
   domain type to the C-representable subset — no `String`, no `Vec`, no
   `Option<T>`, no enum carrying data — charge that representation to every Rust
   consumer including those that speak only proto3, and make a typl §17.11 width
   change move every field after it in every consumer's struct.

   **This changes shipped behaviour.** ADR-0007 decision 13 took that path, and
   the Rust backend still emits `#[repr(C)]` on every struct whose IR
   `fixed_layout` flag holds. ADR-0018 decision 6 retired that decision's C
   header and its extern-C face and left the attribute in place, so the
   attribute outlived its only stated purpose. This decision retires it too:
   ADR-0007 decision 13 carries the amendment, and the removal lands with
   roadmap story E11.12, the backend that replaces it.

   **Amendment (2026-10-12) — the removal has landed, ahead of that backend.**
   `emit_struct` emits no layout attribute. The removal was sequenced with the
   backend that replaces the attribute, which was not built at the time (it is
   now, as `podbuf`); it was taken earlier because
   [ADR-0029](ADR-0029-stability-policy.md) freezes the generated crate, and a
   break of that surface is far cheaper before its row is added to
   `freeze/surfaces.toml` than after. What this decision says about the layout
   belonging to decision 1's separate struct is unchanged.

4. **The `podbuf` projection rules belong in a projection record, written when
   the backend is.** The rules — the fixed-capacity layout of a bounded string,
   an optional and a collection; the string capacity and whether a terminator is
   guaranteed for a C reader; alignment; endianness — are target-specific in
   exactly the way [ADR-0017](ADR-0017-proto3-projection-rules.md)'s and
   [ADR-0019](ADR-0019-flatbuffers-projection-rules.md)'s are, so they take that
   record's shape and are not in this one and not in the ADR-0018 amendments.
   This record fixes the encoding's place in the matrix; that record fixes what
   the bytes are. That record is [ADR-0031](ADR-0031-podbuf-projection-rules.md)
   (amended 2026-10-27).

5. **One `ridl-rt` crate, one cargo feature per encoding.** `ridl-rt` is a
   single `no_std` crate holding the six modules the ridl-rt design note's §1.1
   lists — `contract`, `sample`, `payload`, `port`, `strata`, `encoding` — with
   one feature per encoding: `flatbuffers`, `proto3`, `podbuf`. With default
   features off the crate has no dependency at all, which makes that note's
   RA-01 read as a ceiling rather than a floor: the FlatBuffers runtime is its
   only permitted dependency and is reached only under the `flatbuffers`
   feature. The crate builds natively and for `wasm32`, and joins the crates
   `just wasm-check` covers.

   Splitting the port traits into a crate beneath it (`ridl-abi`, the
   roadmap-simplification note's S-03) was rejected: the ports are not definable
   without `Sample<T>`, `Envelope` and `Provenance`, so the two crates would
   always ship together at matching versions, and the one thing the split would
   buy — an engine author depending on the traits without the codec machinery —
   the features already buy. That note's S-03 becomes roadmap story E11.0,
   `ridl-rt`, and the archived `ridl-abi` note is the first draft of this
   design.

   **Amendment (2026-09-13) — the module named `strata` is `error`.** The
   `ridl-rt` 0.1 design,
   [`docs/archive/2026-09-13-ridl-rt-v0.1-design.md`](../archive/2026-09-13-ridl-rt-v0.1-design.md)
   R-2, renames it. The module holds the types of ridl §10's strata 2 and 3 —
   `Contract` and `Transport` — and `CallError` over both, and a reader of
   generated code meets `ridl_rt::error::Contract` before reading the
   reference's vocabulary; the module documentation cites ridl §10. The six
   modules are therefore `contract`, `sample`, `payload`, `port`, `error` and
   `encoding`. Errors local to one module, such as a port's read error or a
   payload's verify error, stay beside the traits that return them.

   **Amendment (2026-09-20) — a seventh module, under a feature.** Story E11.7's
   stage K3 adds `flatbuffers`, gated by the feature of the same name: the
   reading and writing a generated `Payload<FlatBuffers>` implementation shares,
   which belongs in the library rather than in every generated package. The six
   above remain the crate's unconditional module list, and a build with default
   features off still sees exactly them. The ceiling this decision sets is
   unspent: the module takes no dependency, so the FlatBuffers runtime remains
   permitted and unused.

   **Cross-reference (2026-09-25).** A fourth cargo feature, `std`, which is not
   an encoding, and the eighth module it gates, `task`, are recorded in ADR-0021
   decision 8's note of that date, folded into that decision on 2026-09-26. This
   cross-reference did not amend this decision; the amendment below does.

   **Amendment (2026-09-26) — a seventh unconditional module, `correlate`.**
   Lane F's story E11.18 adds `correlate`, holding the correlation table and the
   waiter registry every runtime with asynchronous replies needs, behind no
   feature: [ADR-0021](ADR-0021-ridl-rt-0.1-api-and-release.md) decision 15
   records the items and decision 17 the sentence that keeps this record's
   decision 6 true — the helpers are pure data structures, and a runtime remains
   its own crate. The unconditional module list is therefore `contract`,
   `sample`, `payload`, `port`, `error`, `encoding` and `correlate`, with
   `flatbuffers` and `task` behind their features.

   **Amendment (2026-09-28) — an eighth unconditional module, `face`.**
   [ADR-0021](ADR-0021-ridl-rt-0.1-api-and-release.md) decision 19 adds `face`,
   the four traits a generated face implements for its fixed methods (`Bind`,
   `Events`, `Publish`, and `Timeout` under the `std` feature), behind no
   feature. It is the one module whose items generated code implements rather
   than calls; no runtime implements them, so decision 6 is unchanged. The
   unconditional module list is therefore `contract`, `sample`, `payload`,
   `port`, `error`, `encoding`, `correlate` and `face`.

   **Amendment (2026-10-06) — a ninth unconditional module, `trace`.**
   [ADR-0021](ADR-0021-ridl-rt-0.1-api-and-release.md) decision 21 adds `trace`,
   which holds `TraceContext`, behind no feature. A runtime carries it on the
   port methods, so decision 6 is unchanged. The unconditional module list is
   therefore `contract`, `sample`, `payload`, `port`, `error`, `encoding`,
   `correlate`, `face` and `trace`.

   **Amendment (2026-10-03) — planus is excluded from the permission.** The
   FlatBuffers runtime this decision permits `ridl-rt` under the `flatbuffers`
   feature cannot be planus. Sebastien's decision of 2026-10-03 (the
   [lane E16 driver](../archive/2026-10-03-lane-e16-catalog-descriptor-driver.md),
   section 4, answer 8) is: the toolchain may depend on planus —
   `ridl-descriptor`, and through it `ridlc` and `ridl` — and `ridl-rt` and
   every generated package must not. Since 2026-10-24 `ridl-transport-ws` also
   reaches planus through `ridl-descriptor`, under its optional `descriptor`
   feature only (decision 6).

   This record reads that answer as follows. "Must not" covers every kind of
   dependency on every planus crate: a normal, a build or a dev dependency on
   `planus`, `planus-codegen` or `planus-translation`. `xtask` is part of the
   toolchain, and it depends on `planus-translation` and `planus-codegen` to
   generate the accessors `ridl-descriptor` commits
   (`cargo xtask descriptor-codegen`). The permission is narrowed, not
   withdrawn: answer 8 names planus only, so another FlatBuffers runtime crate
   stays permitted under the feature. It also stays unused: the E11.7 design
   note's D-12
   ([`docs/archive/2026-09-20-flatbuffers-codec-design.md`](../archive/2026-09-20-flatbuffers-codec-design.md))
   says that the `flatbuffers` feature takes no external dependency and that the
   FlatBuffers runtime crate this decision permits is not used, and `ridl-rt`
   has no dependency in any feature combination (ADR-0021 decision 8).
   `xtask/tests/oracle_boundary.rs` enforces the planus rule: it fails when a
   planus crate is reachable from `ridl-rt` with every feature on, or is in the
   resolved graph of the crate `ridl build` generates for `examples/cabin`.

   **Amendment (2026-10-10) — the size table, `Buffer` and `Encoded`.** The
   `contract` module loses `EncodedSizes` and `Unsized`, and gains `Sizes<E>`,
   the per-interface table of one encoding: `RESERVATIONS`, `MAX_BUFFER_SIZE`,
   `EVENT_SOURCE_BUFFER_SIZE`, the buffer types `ClaimBuffer` and `EventBuffer`,
   and their zeroed values `CLAIM_BUFFER` and `EVENT_BUFFER`. A payload with no
   bound makes the backend refuse to generate, and a codec with no table is a
   compile error, so `Unsized` has no use. `payload::Payload<E>` gains
   `type Buffer` and `const BUFFER`, an array of `MAX_SIZE` zero bytes emitted
   beside `MAX_SIZE`. `port` gains `Encoded`, a trait that states the encoding
   of the bytes a port carries; it is not a supertrait of the port traits. A
   generated package enables one `ridl-rt` feature per encoding that
   `[backend.rust] encodings` names, and none when the list is empty, so a
   types-only build depends on `ridl-rt` with no feature. The change ships in
   `ridl-rt` 0.9.0 with the list of
   [ADR-0021](ADR-0021-ridl-rt-0.1-api-and-release.md) decision 10's note of the
   same date.

6. **The runtimes live outside `ridl-rt`.** The note's RA-03 fixes the
   dependency graph as emitter output → `ridl-rt` ← runtime and nothing else, so
   each runtime is its own crate or package. Two optional features add
   `ridl-descriptor` with its defaults off: `ridl-transport-ws/descriptor` and
   `ridl-loopback/node`. Both are off by default. The loopback `debug` feature
   implies `node` (amended 2026-11-04).

   | Crate or package                 | Holds                                                                                                                                                                                                                                                                          | Depends on                                                                                                                                                                                                                              |
   | -------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
   | `ridl-rt`                        | the library of decision 5                                                                                                                                                                                                                                                      | the FlatBuffers runtime, only under its feature — permitted, and not taken: since 2026-09-20 (story E11.7, stage K3) the `flatbuffers` feature gates the crate's own helpers and `ridl-rt` has no dependency in any feature combination |
   | `ridl-loopback`                  | the in-process reference runtime — every port over a queue and a map, and no IO                                                                                                                                                                                                | `ridl-rt`; `ridl-descriptor` with its defaults off under `node` (off by default)                                                                                                                                                        |
   | `ridl-rt-conformance`            | the port contract tests, generic over a runtime factory, which a runtime runs from its own tests; published (2026-10-08)                                                                                                                                                       | `ridl-rt`                                                                                                                                                                                                                               |
   | `ridl-rt-timed`                  | the layer above the port traits for the timing contract of signals and events: on the provider side it wraps an attached port and sends held values at the times the contract allows, and on the consumer side it yields what a port publishes and reports `Stale` and `Fresh` | `ridl-rt`, `tracing`; `tokio`, `futures-sink` and `futures-core` under the `tokio` feature (off by default)                                                                                                                             |
   | `ridl-transport-ws`              | the ports over a WebSocket, carrying the encoding the session names, proto3 by default (frame specification §11.1); the default of the getting-started path                                                                                                                    | `ridl-rt`; `ridl-descriptor` with its default features off, under the `descriptor` feature (off by default)                                                                                                                             |
   | `@driftsys/ridl-runtime` (npm)   | the consumer port interfaces spelled in TypeScript (amended 2026-11-12), and the loader that instantiates a package's wasm codec                                                                                                                                               | nothing outside itself                                                                                                                                                                                                                  |
   | the TypeScript WebSocket package | the same binding for Deno and the browser                                                                                                                                                                                                                                      | `@driftsys/ridl-runtime`, for the port interfaces it implements (amended 2026-11-12); built as `@driftsys/ridl-transport-ws` at `packages/ridl-transport-ws/`, which carries payload bytes without decoding them                        |

   Generated Rust links `ridl-rt`, generated TypeScript imports the runtime
   package, and neither ever names a transport.

7. **TypeScript is the same three layers, and the WebSocket transport is
   mandatory nowhere.** The runtime package carries the port interfaces and the
   loader; the generated faces sit on it; the transport is a separate package.
   The port interfaces are `Caller`, `SignalReader`, `EventSource` and
   `StreamCaller`, Promise-based, and the transport package implements them
   (amended 2026-11-12). A generated face is a client class bound to those
   ports, so a program binds it to any object that implements them, a
   transport's session or a test fake.

   **The wasm codec is per package, not a library build.** ADR-0018 decision 4
   makes the codec a serializer for known types — no descriptors, no dynamic
   messages, no schema parsing — and the ridl-rt design note emits the encoding
   impls and the typl constraint checks per type into the generated package. A
   wasm build of `ridl-rt` alone therefore carries no codec for any package's
   types and could encode nothing. What decision 2 calls the codec is **the
   generated Rust for that package, compiled to `wasm32` and linking
   `ridl-rt`**, shipped beside the generated TypeScript that calls it. That is
   also what makes decision 2's no-skew argument hold: both artifacts come from
   one `ridlc` run over one IR. The WebSocket transport is what the
   getting-started path uses and what a remote server or an emulator links by
   default, and nothing links it unless it asks. This confirms ADR-0018 decision
   6 for TypeScript — generated types and faces, the codec reached through wasm
   — and settles the encoding at that boundary by decision 2.

   Shipping faces and a frame with no transport was rejected because two
   emulators written by two people would then share no transport and the
   TypeScript backend would have no end-to-end test in this repository; shipping
   faces with no frame specification was rejected because two hand-written
   transports would not interoperate.

8. **Lower once, in the compiler.** A codegen model sits between the IR and
   every backend, in-tree or plugin: names already transformed by ADR-0016's
   pinned rules, widths already derived, init values already resolved,
   descriptors already tabulated, and ordinals and constraint tables already
   flat. Every backend consumes that model, and a backend is then mostly a
   printer.

   Plugins over the raw IR with no lowering step were rejected because every
   plugin re-derives the semantics the Context section lists. Template packs —
   the IR through a template engine — were rejected for faces and codecs, where
   each existing backend carries on the order of a thousand lines of logic a
   template language cannot type-check; a template pack stays a reasonable way
   to write a types-only printer over the lowered model.

9. **One backend contract: `generate(CodegenRequest) -> CodegenResponse`.** The
   request carries the lowered model in ADR-0014's canonical encoding plus the
   backend options. The response carries files as path-and-bytes pairs, plus
   diagnostics. **The plugin never touches the filesystem**: `ridlc` writes the
   files, so `--out`, dry-run and overwrite behaviour are identical for every
   backend. A non-zero exit or a malformed response is a `ridlc` error that
   names the plugin.

   **Amendment (2026-10-05) — the request carries a deployment section.** Beside
   the model and the options, `CodegenRequest` carries, when `ridl build`
   selects a deployment, the facts a backend sizes a layout from: the regions,
   the instances, the channels with their crossing, encoding, depth, slots and
   budget, and the overheads of the bindings the toolchain knows (ADR-0022
   decision 11). The field is additive under the IR specification §6; a request
   with no deployment is byte for byte unchanged.

   **Amendment (2026-10-06) — the request carries the marker and the header.**
   `generated_marker` (field 7) is the line
   `@generated by ridl from package <pkg>. Do not edit.`, without a comment
   token, and `header` (field 8) is the text of the manifest's
   `[codegen] header-file`, normalised and without comment tokens. The host
   composes both; a plugin receives them and does not read the manifest. Both
   fields are additive under the IR specification §6 with no change to `SCHEMA`.
   The JSON writer always emits both keys, so a project with no header sends
   `"header": ""`. A plugin is recommended, not required, to write the marker as
   the first line of each file that can hold a comment, then the header lines,
   then one blank line; the plugin protocol does not check it. The in-tree
   helpers are
   `ridl_ir::codegen::{generated_marker, GENERATED_MARKER_PREFIX,
   comment_preamble, normalise_header}`,
   and, on the loader's side, `ridl_core`'s `header_control_character`, which
   refuses a header file holding a control character as MANI-011 before
   `normalise_header` sees it. The as-built record is
   [`docs/design/codegen-plugins.md`](../design/codegen-plugins.md) section 2.

   **Amendment (2026-10-07) — the request reader ignores unknown keys.**
   `ridl_ir::codegen::request_from_json` ignores a key it does not know, at
   every nesting level of the request, so a plugin built on `ridl-ir` keeps
   reading the requests of a later `ridl` that adds a request field. An unknown
   key is additive data a plugin can skip; an unknown enum name is not, because
   it changes the meaning of a known field, so it stays an error and a later
   `ridl` that adds an enum value is a change an older plugin reports as an
   error. Before this amendment the reader rejected such a key, and the two
   fields of the previous amendment, which the writer always emits, made every
   plugin built on an earlier `ridl-ir` fail on every request. A plugin built
   against an earlier `ridl-ir` must be rebuilt once. The response reader
   (`response_from_json`) and the IR readers stay strict: ADR-0014 decision 11's
   conformance test relies on that strictness.

   **Amendment (2026-10-10) — the `encodings` option.** A backend that emits a
   codec reads the request option `encodings`: the encoding names the manifest's
   `[backend.<name>] encodings` array holds for that backend, joined by `,` in
   manifest order, and no option when the table is absent or the array is empty
   (ADR-0002 section 4). The names are `flatbuffers`, `proto3` and `podbuf`. A
   backend refuses a name it does not implement, with a message that names the
   name. The option `wire-encoding` is retired. The option is a convention of
   the existing option map, so the request has no new field and no change to
   `SCHEMA`.

   **Amendment (2026-11-19) — the model carries the proto3 projection.**
   `Model.proto3` (field 12, `Proto3Projection`) carries the message layout and
   refusals for plugins. The addition is additive under the
   [IR specification §6](../specification/ir-specification.md#6-the-compatibility-rule)
   with no change to `SCHEMA`. The as-built contract is
   [the codegen plugin record, "The proto3 projection"](../design/codegen-plugins.md#the-proto3-projection).
   The Rust codec still computes its own layout; its comparison with the model
   is recorded in
   [the proto3 codec record](../design/proto3-codec.md#the-wire-mapping).

   **Amendment (2026-11-19) — the Rust codec reads the projection.** The Rust
   codec now reads `Model.proto3`; the same codec record describes the facts it
   reads and the derivations specific to Rust it retains.

10. **Two hosts for that contract; the process host is this release's.** The
    in-tree Rust and TypeScript backends implement the contract in-process. The
    process host implements it by running an executable named
    `ridlc-gen-<language>` found on `PATH` or given with a flag, writing the
    request to its stdin and reading the response from its stdout, so a plugin
    is any executable in any language — a Rust binary, a JVM launcher script, a
    Deno script, a Python file.

    **The wasm host is a second host for the same contract** — `ridlc` loads a
    module and calls its export with the same request bytes — and is not in this
    release. It adds a wasm runtime to `ridlc`, and it does not make a
    TypeScript plugin easier to write, because TypeScript to wasm means bundling
    a JavaScript engine; a TypeScript plugin author writes a Deno process
    speaking the protocol, which the process host already covers.

    Backends as dynamically loaded Rust crates were rejected: the plugin would
    be Rust-only and the dynamic-library ABI is not stable, which reduces to the
    in-tree feature-gated crate that exists today.

11. **The parity test is the in-tree TypeScript backend run as a plugin.** The
    TypeScript backend is also built as a `ridlc-gen-ts` binary, and the test
    suite runs it through the process host and asserts output byte-identical to
    the in-process path. That gives the protocol a parity test at no cost in new
    languages, and it is a different test from the one a plugin written outside
    this workspace provides — roadmap's Kotlin plugin is the first of those, and
    it is sequenced after this release.

    **Amendment (2026-09-22) — the parity test is the in-tree Rust backend run
    as a plugin, `ridlc-gen-rust`; until the Rust backend is ported onto the
    lowered model, the test runs over the reference plugin `ridlc-gen-model`.**
    The clause above naming the TypeScript backend is retracted. The reason is
    the sequence: the Kotlin plugin, which needs this contract, precedes the
    TypeScript framework (the lane P driver's D-P1; `docs/ROADMAP.md`, "The
    sequence changed again on 2026-09-22"), so the Rust backend is the one
    in-tree backend written against the contract next, and its parity —
    byte-identical through the process host to the in-process path, against the
    snapshots that already pin its output — is the test that proves the seam for
    the backend that ships.

    What stood until the port, amended in place (2026-09-22, stage P4). The Rust
    backend read the raw IR, and the request carries the model and never the raw
    IR (decision 9; the driver's D-P2), so it could not be run from a request
    before its port, and the test suite ran `ridlc-gen-model` — the one in-tree
    backend whose output is a function of the request alone,
    `--emit codegen-model` as a process — through the process host over every
    corpus package. **Stage P4 ported the Rust backend onto the lowered model,
    and the parity test this decision names exists:
    `crates/ridlc-gen-rust/tests/parity.rs`**, over `crates/ridlc-gen-rust/`, at
    the contract's level for every corpus package and at the command's level for
    every corpus entry, asserting byte identity with `--emit rust` in process.
    The `ridlc-gen-model` test stays beside it as the narrower proof of the host
    and the two encodings on the pipe. The other three in-tree backends still
    read the raw IR and are not plugins until their own stories. The as-built
    record is [`docs/design/codegen-plugins.md`](../design/codegen-plugins.md)
    §6.

12. **The contract is the IR encoding, so the IR stability policy lands first.**
    Roadmap story E4.5a is a prerequisite of the lowering step and the contract,
    and driftsys/ridl#231 — the canonical binary encoding cannot round-trip the
    IR — is its first item. E4.5b returns to the critical path with it, so
    roadmap issue #47 stays whole.

## Alternatives considered

| Candidate                                               | Verdict  | Reason                                                                                                                                                                              |
| ------------------------------------------------------- | -------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `#[repr(C)]` on the domain types themselves             | rejected | confines every domain type to the C subset, charges the representation to every Rust consumer, and lets a typl §17.11 width change move every later field (decision 3)              |
| C restored as a language backend                        | rejected | the finding of ADR-0018 decision 6 stands — a layout-only header drops most of a realistic package silently; the need is an encoding, and decision 1 is one                         |
| proto3 at the codec-in-wasm boundary                    | rejected | ADR-0018 decision 3's reason for proto3 is survivable version skew, and a codec generated with its host has no skew; keeping proto3 there would materialize an object on every read |
| The `podbuf` layout rules in the ADR-0018 amendments    | rejected | they are target-specific in the way ADR-0017's and ADR-0019's are, so they take a projection record's shape (decision 4); one roadmap revision had this wrong                       |
| `ridl-abi` — the port traits as a crate under `ridl-rt` | rejected | the ports need `Sample<T>`, `Envelope` and `Provenance`, so the crates would always ship together, and the features already buy what the split would (decision 5)                   |
| TypeScript faces and frame with no transport package    | rejected | two independently written emulators would share no transport, and the TypeScript backend would have no end-to-end test in this repository (decision 7)                              |
| TypeScript faces with no frame specification            | rejected | two hand-written transports over the same contract would not interoperate (decision 7)                                                                                              |
| Plugins over the raw IR, no lowering step               | rejected | every plugin re-derives the name transform, the widths, the init values and the tombstone handling that the in-tree backends already duplicate (decision 8)                         |
| Template packs for the whole backend                    | rejected | faces and codecs are on the order of a thousand lines of logic each that a template language cannot type-check; a types-only printer over the lowered model stays reasonable        |
| Backends as dynamically loaded Rust crates              | rejected | Rust-only plugins over an unstable dynamic-library ABI, which reduces to the feature-gated in-tree crate that exists today (decision 10)                                            |
| A wasm host only, no process host                       | deferred | adds a wasm runtime to `ridlc` and makes no plugin language easier; reopened by the browser playground (decision 10)                                                                |
| An in-tree Kotlin backend                               | rejected | the plugin system exists so a third language does not enter this workspace; the roadmap-simplification note's S-27 rejected it on the same ground                                   |

## Consequences

- **Positive — a third language reaches the ecosystem without reaching the
  workspace.** Decisions 8 to 11 make an out-of-tree backend a supported
  artifact rather than a fork, which is what lets the Kotlin work proceed in the
  hands of the people who maintain Kotlin.
- **Positive — a backend becomes mostly a printer.** Decision 8 moves the
  duplicated derivations into the compiler once, so the next backend's cost is
  its target's syntax rather than the semantics again.
- **Positive — a consumer pays for the encodings it uses.** Decision 5's default
  features off means a `no_std` consumer links a third-party runtime only under
  the `flatbuffers` feature; `proto3` and `podbuf` add none, because ADR-0018
  decision 4 generates those codecs rather than delegating them.
- **Positive — legacy C interoperation is served without a C language target.**
  Decisions 1 and 3 give a C reader a header and a fixed layout while the domain
  types keep their constructors.
- **Positive — a TypeScript read materializes nothing.** Decision 2 puts
  FlatBuffers at the wasm boundary, so the accessors read the buffer in place.
- **Negative — three encodings are three conformance obligations.** ADR-0018
  decision 4's byte-level conformance test now has a third target, and the
  `podbuf` one is a C compiler rather than a reference implementation.
- **Negative — E4.5a moves onto the critical path and #231 blocks it.** Decision
  12 makes the IR stability policy a prerequisite of the lowering step, so the
  round-trip defect has to be fixed before any backend is ported.
- **Negative — both in-tree backends are ported before either gains a feature.**
  Decision 8 is a new compiler stage and a rewrite of two printers against it,
  with no user-visible change at the end of it.
- **Neutral — the wasm plugin host stays unbuilt.** Decision 10 defers it, and
  the process host covers a TypeScript plugin author through Deno in the
  meantime.

## Open

1. **`Inline` versus `podbuf`.** _Closed 2026-10-27._ The ridl-rt design note's
   `Inline` payload is a FlatBuffers struct read in place; a `podbuf` struct
   read in place is the same operation with a simpler rule and no runtime
   dependency. `Inline` stays FlatBuffers' and `podbuf` is the in-place
   encoding; decision 2's matrix is unchanged. The projection record of decision
   4, [ADR-0031](ADR-0031-podbuf-projection-rules.md), settles the `podbuf`
   side. That note's RA-X7 and RA-X8 were inputs to it.
2. **Where the TypeScript packages live in this workspace, and what the runtime
   package is called.** Decision 6 leaves both open. (Amended 2026-10-20: the
   location is `packages/`, and the first package there is
   `packages/ridl-transport-ws/`. Amended 2026-10-21: the runtime package is
   named `@driftsys/ridl-runtime`.)
3. **Which wasm runtime `ridlc` embeds** for the second host of decision 10, and
   whether the export signature can be identical to the process host's stdin and
   stdout framing.
4. **Who compiles a package's wasm codec.** Decision 7 makes it the generated
   Rust compiled to `wasm32`, which needs a Rust toolchain and the
   `wasm32-unknown-unknown` target. Whether that is the TypeScript consumer's
   step, a `ridlc` step, or an artifact published beside the package is not
   settled, and roadmap story E12.1's "a Deno program constructs and validates a
   payload without a TypeScript codec" depends on the answer. (Amended
   2026-11-12: it is the consumer's step. `ridlc` does not run `cargo`, because
   a tool that starts a build in a user's environment is a larger decision than
   the codec needs;
   [the `wasm-exports` feature](../book/generated-code.md#the-wasm-exports-feature)
   gives the command, and the module's exports are raw, with no `wasm-bindgen`.
   The reasoning is in
   [the archived TypeScript wasm codec
   design](../archive/2026-10-21-ts-wasm-codec-design.md), D-1 and D-6.)
5. ~~**Whether the lowered model is a public artifact.**~~ **Closed
   2026-09-22.** It is: `ridl build --emit codegen-model` writes
   `<base>.codegen.json`, one per package, in the canonical encoding — the
   request's `model` field as the same JSON value, so a plugin author's fixture
   is a file `ridlc` wrote. (Amended 2026-10-10: the request nests the value one
   indentation level deeper than the file, so the two are equal as JSON and not
   as bytes.) The emit is classified with the code emits, not with the IR dumps:
   the model is lowered over the same scope a code emit reads, `ridl.std`
   included, and `ridl baseline` publishes only `.ir.json`. The schema is
   `ridl.codegen.v1` (`crates/ridl-ir/proto/ridl/codegen/v1/model.proto`); the
   reasoning is
   [the codegen model design note](../archive/2026-09-22-codegen-model-design.md)'s
   D-12 and D-14.
6. **Whether the codec loader checks the generated-unit coupling at
   instantiation.** Decision 2 requires a package's wasm codec and its
   TypeScript caller to be one generated unit; it does not say whether the
   loader of decision 6's runtime package verifies that at load — for example
   against a hash over the IR the pair was generated from — or whether
   publication together is the only thing that carries it. The TypeScript
   backend settles it. (Amended 2026-11-12: it does. `loadCodec` of
   `@driftsys/ridl-runtime` compares the module's `ridl_catalog_hash` with the
   catalog hash the caller passes, the `CATALOG_HASH` of the generated
   `<base>.codec.ts`, and throws `CatalogMismatch` at load. The hash that the IR
   already defines is the coupling, and no new hash exists.)
7. **FlatBuffers' place among the three encodings.** After the proto3 codec
   lands (roadmap story E11.8), measure proto3 against FlatBuffers on real
   payloads: encode time, decode time, encoded size, on a native target and on
   `wasm32`. FlatBuffers is a deprecation candidate if it never wins on in-place
   reads of large messages. Item 1 is part of the same measurement.
8. **JSON at the edges of JavaScript applications.** The TypeScript design
   (roadmap story E12.1) settles: whether the generated types are plain data, so
   that `JSON.stringify` works on them, with a `fromJSON` that re-runs the typl
   constraint checks through the wasm constructor; whether JSON, in the form of
   the protobuf JSON mapping, becomes a fourth payload encoding; the mapping of
   64-bit integers by their typl range (`number` when the range fits within
   ±2^53, `bigint` otherwise, written as decimal strings in JSON per the
   protobuf JSON mapping; whether `JSON.rawJSON` source-text access is usable);
   and `bytes` as `Uint8Array` in memory with base64 only at the JSON edge
   (whether native `toBase64` and `fromBase64` are available), with large binary
   data kept out of JSON.
9. **A `ridl-rt` consumer of the catalog.** `ridl-descriptor` reads and verifies
   the catalog descriptor, but `ridl-rt` does not consume it. A session checks
   its peer by the compiled-in `CATALOG` hash, and a tool that renders a live
   signal links the generated package. A tool with no generated code needs a
   reflective decoder as well, and none exists for any encoding. When one is
   wanted, its design chooses between a `catalog` feature of `ridl-rt` and a
   separate crate, starting from the feature.

## Documents amended

| Document                                                                                       | Change                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| ---------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| [ADR-0018](ADR-0018-runtime-core-and-generated-surface.md)                                     | decision 3's "two encodings and no more" amended by decisions 1 and 2, and its wasm-boundary classification settled; decision 6's layering extended by decisions 5 to 7 and its Kotlin clause superseded by decisions 8 to 11; decision 15's phase 2 given what it binds by decisions 5 to 7. That record's decisions 16 and 17 carry a 2026-09-12 amendment as well, resting on the re-scope's other decisions rather than on this one — the roadmap's two steps for decision 16, and [the re-scope note](../archive/2026-09-12-release-scope-and-plugin-system-design.md)'s §3.1 for decision 17 |
| [ADR-0013](ADR-0013-codegen-backend-scope.md)                                                  | decision 1's target list amended: a language backend need not live in this workspace, and the C header returns as an artifact of decision 1's encoding rather than as a language target                                                                                                                                                                                                                                                                                                                                                                                                            |
| [ADR-0007](ADR-0007-e1-execution.md)                                                           | decision 13's `#[repr(C)]` on generated domain structs retired by decision 3; ADR-0018 decision 6 had retired only that decision's header and extern-C face                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| [`docs/specification/ridl-family-overview.md`](../specification/ridl-family-overview.md)       | decision-ledger row 35 (decisions 1 to 4), and the open-question index's cross-cutting entry (decision 12)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| [`docs/specification/typl-language-reference.md`](../specification/typl-language-reference.md) | §17.13 sends the `podbuf` string rules to decision 4's projection record                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| [`docs/wip/2026-09-08-ridl-rt-design.md`](../wip/2026-09-08-ridl-rt-design.md)                 | the library's placement is decisions 5 and 6                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| [`docs/ROADMAP.md`](../ROADMAP.md)                                                             | E11.0 is `ridl-rt` (decision 5); E11.9 is the transport crate and the loopback runtime (decision 6), with the matching package (decision 7) — E11.9 was split on 2026-09-20 (driftsys/ridl#445) and the loopback runtime is story E11.15; E11.12 is the `podbuf` codec (decision 1); E4.5a and E4.5b are both in scope (decisions 8 to 12); E4.5b's row corrected 2026-09-22 with decision 11's amendment — the Rust backend ported onto the contract, not both in-tree backends                                                                                                                   |
| [`docs/design/ridl-rt.md`](../design/ridl-rt.md)                                               | the `flatbuffers` feature's paragraph: the FlatBuffers runtime decision 5 permits cannot be planus (decision 5's 2026-10-03 amendment)                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| [`crates/ridl-rt/src/flatbuffers.rs`](../../crates/ridl-rt/src/flatbuffers.rs)                 | the module documentation: no planus crate may be a dependency of `ridl-rt` (decision 5's 2026-10-03 amendment)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| [`docs/design/flatbuffers-codec.md`](../design/flatbuffers-codec.md)                           | the conformance test's planus paragraph: `ridl-backend-rust`'s own use of planus is dev-only, the toolchain may depend on planus, and `ridl-rt` and every generated package must not (decision 5's 2026-10-03 amendment)                                                                                                                                                                                                                                                                                                                                                                           |
| [ADR-0021](ADR-0021-ridl-rt-0.1-api-and-release.md)                                            | decisions 10, 17 and the port contract: the `ridl-rt` list of the on-request encodings change (`Sizes<E>`, `Payload::Buffer`, `Encoded`; `EncodedSizes`, `Unsized`, `Member::reservation` and `table_budget(&[Member])` removed)                                                                                                                                                                                                                                                                                                                                                                   |
| [ADR-0023](ADR-0023-interaction-face-generation.md)                                            | decision 2: the face is emitted only when an encoding is named; the face reads its buffers from `Payload::BUFFER` and `Sizes<E>`                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| [`docs/design/interaction-face.md`](../design/interaction-face.md)                             | the size passage, the encoding default and the encoding-selection rule, rewritten for the manifest rule and the size table                                                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| [`docs/design/ridl-rt.md`](../design/ridl-rt.md)                                               | the `contract`, `payload` and `port` item lists, the reservation and budget section, `Encoding` without `max_size`, and the "Versioning" section                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| [`docs/design/ts-codec-table.md`](../design/ts-codec-table.md)                                 | the client class of the generated module: decisions D-30 to D-35, and the stream members as methods (decision 7's 2026-11-12 amendment)                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| [`docs/design/ridl-transport-ws-ts.md`](../design/ridl-transport-ws-ts.md)                     | the ports `Session` implements, `watch`, `listen` and the `signal` option of calls (decisions 6 and 7's 2026-11-12 amendment)                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |

## References

- [`docs/archive/2026-09-12-release-scope-and-plugin-system-design.md`](../archive/2026-09-12-release-scope-and-plugin-system-design.md)
  — the reasoning trail: §3.3 the encoding, §3.4 and §3.5 the layering, §3.8 the
  plugin system, §3.9 the Kotlin plugin, §4 the open items
- [`docs/wip/2026-09-08-ridl-rt-design.md`](../wip/2026-09-08-ridl-rt-design.md)
  — §1.1 the module layout decision 5 names, RA-01 the dependency ceiling, RA-03
  the dependency graph decision 6 follows, RA-29 and RA-30 the reader without a
  verifier and the absent foreign-function boundary
- [ADR-0013](ADR-0013-codegen-backend-scope.md) — the backend classification and
  the target list decision 1 amends
- [ADR-0014](ADR-0014-ir-encodings.md) — the canonical encoding decision 9's
  request carries
- [ADR-0016](ADR-0016-schema-projection-and-the-name-transform.md) — the pinned
  name transform decision 8 applies once, and the totality obligation decision 1
  inherits
- [ADR-0017](ADR-0017-proto3-projection-rules.md) and
  [ADR-0019](ADR-0019-flatbuffers-projection-rules.md) — the shape decision 4's
  projection record takes
- [ADR-0018](ADR-0018-runtime-core-and-generated-surface.md) — decision 2
  sans-IO, decision 3 the encodings, decision 4 the generated codec and its
  conformance obligation, decision 6 the language scope, decision 7 one frame
  with several bindings, decisions 15 and 16 the retraction and the runtime epic
- [`docs/archive/2026-09-08-ridl-abi-design.md`](../archive/2026-09-08-ridl-abi-design.md)
  — the first draft of decision 5's library
- [`docs/ROADMAP.md`](../ROADMAP.md) — E4.5, E11.0, E11.7, E11.8, E11.9, E11.12,
  E12.1
- `crates/ridl-backend-ts/src/lib.rs` — the module header and the init-function
  derivation, the two mirrored derivations decision 8 removes
- driftsys/ridl#231 — the canonical binary encoding cannot round-trip the IR

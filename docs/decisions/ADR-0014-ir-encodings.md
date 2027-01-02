# ADR-0014 — IR encodings: canonical protobuf JSON, prototext, and binary

## Status

Accepted — 2026-08-04. Scope: how the IR itself is encoded on every surface that
writes or reads it. It is not epic-scoped: it binds the artifact every future
backend consumes, in the way ADR-0009 binds the gate and ADR-0010 binds the CLI
contract.

**Supersedes the rendering clause of
[ADR-0004](ADR-0004-implementation-sequencing-and-stack.md) §4** — the sentence
scoping the `serde`→JSON rendering to "debugging and golden tests". Everything
else in ADR-0004 §4 stands: protobuf compiled with `prost` remains the canonical
IR, and the rejected alternatives remain rejected.

**Amended 2026-09-22 — decision 9, the canonical encoding, and a correction to
decision 14.** The canonical encoding is now canonical protobuf JSON; the binary
and prototext encodings are derived. Decision 9 said the reverse, and a
measurement made for roadmap story E4.5a showed that the encoding it named
canonical cannot read back every package the front end admits, while the one it
named derived can. Decisions 1 to 8 and 10 to 13 are unchanged; decision 14 is
corrected on two facts it stated wrongly, in place. The amendment's reasoning
trail is
[the IR stability design note](../archive/2026-09-22-ir-stability-design.md),
and the policy that follows from it is
[the IR specification](../specification/ir-specification.md).

**Amended 2026-10-04 — decision 15, the catalog hash.** The catalog hash of
story E16.2 (driftsys/ridl#378) is taken over the protobuf binary of a reduced
package, not over the canonical JSON that decision 9's 2026-09-22 amendment
names canonical. Decision 15 records what is hashed, the determinism rule for
those bytes, the reason the derived encoding is the input, and the golden-hash
test that pins it. Sebastien took the choice of input on 2026-10-03 (answer 4 of
[the lane E16 driver](../archive/2026-10-03-lane-e16-catalog-descriptor-driver.md)
§4); the rest of decision 15 is written from stage D3 of that lane. Decisions 1
to 14 are unchanged.

**Amended 2026-10-09 — decision 15, the reduced unit.** The catalog hash is
taken over the interfaces of one unit (a manifest and the source packages in its
directory tree, [ADR-0002](ADR-0002-module-system.md) §1), not over one source
package. The input is one IR package named after the unit, `reduced_unit`
replaces `reduced_package`, interfaces carry their catalog names, and reached
declarations carry their full canonical names. Decisions 1 to 14 are unchanged.

**Amended 2026-10-09 — decision 15, the compatible catalogs.** The hash is
unchanged. Beside it, the catalog descriptor and the codegen model carry the
list of earlier catalog hashes the toolchain judged compatible with the current
catalog, and a provider accepts an `attach` that names one of them (frame
specification §6.1). `ridl baseline` records the chain, `ridl build` emits the
list from it, both through `ridl diff`'s classifier scoped to the unit, and a
breaking change restarts it. The reasoning trail is
[the catalog compatibility design note](../archive/2026-10-09-catalog-compat-design.md)
(lane H stage H2, ruling R-1 of its driver); the implementation is its plan,
tracked as driftsys/ridl#787. Decisions 1 to 14 are unchanged.

**Amended 2026-10-10 — decision 15, the unchanged catalog.** When the published
baseline holds a package of the unit and the unit's current catalog hash equals
the first hash of its published `<unit>.catalogs` file, the chain is carried
whatever the unit's verdict, at publication and at the build: the catalog did
not change, so every hash the file lists is still compatible with it. A breaking
change that leaves the hash unchanged, such as the removal of a declaration no
interface of the unit reaches, no longer restarts the chain. Only the first hash
has this effect; a current hash equal to an older hash of the file follows the
verdict. Ruling R-H2-3 of
[the catalog compatibility design note](../archive/2026-10-09-catalog-compat-design.md)
is amended to match, and the change is tracked as driftsys/ridl#787. Decisions 1
to 14 are unchanged.

**Amended 2026-10-20 — decision 15, where the hash functions are named.**
`ridl-descriptor` no longer re-exports the hash functions of `ridl-ir`. It
declares a wrapper function for each, with the same signature, so that the
freeze check compares them as items of `ridl-descriptor`
([ADR-0029](ADR-0029-stability-policy.md)). The hash is unchanged. Decisions 1
to 14 are unchanged.

**Amended 2026-10-25 — decision 15, the payload limit.** The IR's interaction
`Decl` carries an optional payload limit, `limit`, which a pass of `ridlc` sets
after the checks when a `[limits]` entry of the manifest applies
([ADR-0030](ADR-0030-transfer-and-bound-limits.md) decision 13). The reduced
unit holds it, so the catalog hash covers it. A unit with no applicable entry
hashes as before. Decisions 1 to 14 are unchanged.

**Amended 2026-10-31 — decision 15, the verdict and the encodings.** The unit's
verdict is judged for the root manifest's encodings, as
[ADR-0031](ADR-0031-podbuf-projection-rules.md) decision 13 states, from
driftsys/ridl#1095. The hash is unchanged. Decisions 1 to 14 are unchanged.

**Amended 2026-11-03 — decision 15, podbuf history requires evidence; clarified
2026-11-09 for driftsys/ridl#1228.** The unchanged-hash exception of 2026-10-10
does not override a proved podbuf break or insufficient remote evidence under
[ADR-0031](ADR-0031-podbuf-projection-rules.md) decision 13. A proved podbuf
break restarts the affected unit's chain at publication and emits an empty
compatible list at build time, even when the hash is unchanged. Each side uses
its own package context. The
[CLI reference](../book/cli-reference.md#ridl-baseline) owns the recovery
procedure for affected units. Decisions 1 to 14 are unchanged.

**Amended 2026-11-11 — decision 16, the enum value domain.** Decided by the
owner on 2026-11-11 and recorded in decision 16 of this record. Declared live
enum values must fit `int32`; TYPL-225 refuses live values outside that range.
Enumset widths are unchanged. Decisions 1 to 15 are unchanged.

**Amended 2026-12-28 — decision 15, a constant's value.** A constant's `value`
is no longer scanned for names. It is looked up whole, without a leading minus
sign, and whatever declaration it names is followed. A name inside a longer
string therefore no longer pulls a declaration into the closure
(driftsys/ridl#1621). The hash changes for a unit whose reduced unit held a
declaration only because the text of a constant's value held its name among
other text. Decisions 1 to 14 are unchanged.

**Amended 2026-12-29 — decision 15, which references keep a written name.** The
checker refuses a cycle such as `const A : Flag = B` and `const B : Flag = A`
for a boolean type `Flag`. It also refuses an untyped constant that names no
constant (driftsys/ridl#1643). In a package that passes the checks, an
unresolved reference can still keep its written name in an enum set constant,
whose value is unchecked, or in an untyped alias of one. The catalog hash rule
is unchanged. Decisions 1 to 14 and 16 are unchanged.

**Amended 2026-12-31 — decision 15, interface hashes.** Each declared interface
and each inline service shape has a hash in the codegen model and the catalog
descriptor. The unit's catalog hash is unchanged. `ridl-descriptor` declares no
wrapper for the interface hash functions of `ridl-ir`.

**Amended 2026-12-31 — decision 15, catalog history compatibility.** Compatible
changes do not always compose. Opening a strict enum or enum set allows
subsequent appends that its earlier strict readers refuse. Lowering the count of
a nested member and raising it again gives an instance a new number. Publication
and build restart the affected history at the opening or at the lowering. The
history judges every supported encoding and requires the corresponding remote
evidence. A rule-version comment identifies histories judged under these rules.
Only the first hash of an unmarked history is trusted. The unchanged-hash
exception and its evidence and podbuf conditions still apply. The catalog hash
and ordinary diff verdicts are unchanged. Decisions 1 to 14 and 16 are
unchanged.

**Amended 2027-01-01 — decision 15, a remote kind change.** A remote struct held
inline that became another kind of declaration restarts the affected history,
also at an unchanged hash. The catalog hash and ordinary diff verdicts are
unchanged. Decisions 1 to 14 and 16 are unchanged.

The reasoning trail is
[`docs/archive/2026-08-03-ir-protobuf-encodings-design.md`](../archive/2026-08-03-ir-protobuf-encodings-design.md),
which carries the measurements and the API confirmations this record summarises.
This ADR was accepted under the delegated authority recorded in
[ADR-0005](ADR-0005-agent-enablement.md)'s working model — the design note was
written for review, and execution of roadmap stories E9.1 to E9.3 needs the
decisions fixed rather than pending.

**Amended 2027-01-01 — decision 15, resolved contract names.** Both hashes use
the declaration names in `Contract.tree` when available. A transition from a
text-only snapshot can restart compatible history even when the ordinary diff
reports no change. ADR-0029 records the approved hash change.

**Amended 2027-01-02 — decision 15, the compatible interfaces.** The hashes are
unchanged. The catalog descriptor and the codegen model carry, per interface,
the earlier interface hashes that the toolchain judged compatible. Decisions 1
to 14 are unchanged.

## Context

ADR-0004 §4 fixes the IR as a protobuf schema compiled with `prost` and calls
the canonical stable form "the plugin-protocol wire format". Roadmap story E4.5
makes the obligation concrete: a third-party backend consumes the IR.

The JSON that ships today cannot serve that obligation. It is `serde`'s
rendering of the generated Rust structs, which is a different encoding from the
protobuf JSON mapping. It differs on four counts: enum values render as numbers
rather than names, field names stay `snake_case` rather than `lowerCamelCase`,
absent fields render as `null` rather than being omitted, and a `oneof` is
wrapped in its Rust variant name rather than flattened to the field name. The
variant names it emits — `TypeDef`, `FloatWidth` — do not exist in the protobuf
JSON mapping at all. A Kotlin or TypeScript backend pointed at this file with a
conformant protobuf JSON parser fails to parse it.

The binary encoding has no such defect, because it is schema-faithful by
construction, but no CLI path writes it. So the one interchange form that works
is unreachable, and the one that is reachable does not work.

Two facts about the toolchain shape the decision, both established against the
published APIs. `prost` 0.14 has no JSON and no text format — it exposes binary
encoding only, and documents that it carries no runtime reflection or message
descriptors, which is precisely what the JSON mapping needs. And the descriptor
set already exists: `protox::compile` returns a `FileDescriptorSet` in
`crates/ridl-ir/build.rs`, which is dropped after codegen today.

## Decision

1. **Canonical protobuf JSON replaces the `serde` rendering on every surface.**
   The `--emit ir-json` artifact, `.ridl/baseline/*.ir.json`, and the `insta`
   goldens all carry one dialect. There is no migration path and none is needed:
   the version is `0.0.0` with no tags, so no baseline exists outside this
   repository.

2. **A field holding its default is emitted rather than skipped** —
   `skip_default_fields(false)`, in both JSON and prototext. This stays
   conformant on the read side, because a conformant parser must accept
   explicitly present defaults. It keeps goldens explicit: a reviewer reads
   `ordinal: 0` rather than inferring it from absence, which matters where
   ordinals are semantically load-bearing (ridl §11). Whether an **unset proto3
   `optional`** is also emitted is a separate question this option may not
   settle — see Open item 1.

3. **Goldens stay JSON.** Prototext is not used for `insta` snapshots. A golden
   in a format no shipped artifact uses would test the renderer rather than the
   artifact.

4. **All three protobuf encodings are emittable**, with these flag values and
   extensions:

   | Flag value  | Artifact          | Encoding                |
   | ----------- | ----------------- | ----------------------- |
   | `ir-json`   | `<base>.ir.json`  | canonical protobuf JSON |
   | `ir-text`   | `<base>.ir.txtpb` | prototext               |
   | `ir-binary` | `<base>.ir.binpb` | protobuf binary         |

   `ir-json` keeps its name rather than becoming `ir-pbjson`. The `.ir.json`
   suffix is load-bearing — it drives snapshot detection in
   `crates/ridl/src/main.rs` and is cited across ADRs, documents, and tests.
   Flag values stay plain English while extensions follow the `buf` convention,
   which is the existing repository precedent: `c-header` writes `.h`,
   `typescript` writes `.ts`.

   **Amendment (2026-09-18) — the system artifact.** When the workspace declares
   an rsdl `system`, each of the three flag values also writes the lowered
   system (`ridl.ir.v2.System`, `system.proto`; rsdl reference §13) in the same
   encoding, named after the system's qualified name: `<pkg.Name>.system.json`,
   `<pkg.Name>.system.txtpb`, `<pkg.Name>.system.binpb`. The `.system.` infix
   keeps the artifact out of the `.ir.json` snapshot detection above: a system
   is not a package.

5. **`ridl diff` and `ridl check --baseline` stay JSON-only.** Baselines remain
   `.ir.json`. A committed baseline must be reviewable in a pull request, which
   binary is not.

6. **The `serde` derives come off the generated types.** The `type_attribute` in
   `build.rs` is removed. `serde` and `serde_json` remain underneath
   `prost-reflect` as the JSON writer, but no longer determine the shape.
   **Amended by decision 14: the generated types carry serde impls again —
   `pbjson-build` generates them from the schema at build time. That is not the
   removed arrangement returning: the derives followed the Rust shape, while the
   generated impls follow the protobuf JSON mapping and are canonical by
   construction.**

7. **The two text encodings go through `prost-reflect` and a build-time
   descriptor pool; binary needs neither.** `build.rs` writes the
   `FileDescriptorSet` it already holds to `OUT_DIR`, and `lib.rs` holds a
   `LazyLock<DescriptorPool>` over an `include_bytes!` of that file. No new
   build step, no system `protoc`, and no vendored blob in the tree — the pool
   is derived from the same schema compilation that generates the types, so the
   two cannot disagree.

   Six functions in `ridl_ir::v2` where there is one today. `to_json_pretty`
   keeps its name, so no call site is renamed. **It does not keep its infallible
   return — see decision 12, which retracts that clause.**

   | Function                              | Mechanism                      |
   | ------------------------------------- | ------------------------------ |
   | `to_json_pretty` / `from_json`        | `prost-reflect`, `serde`       |
   | `to_text_format` / `from_text_format` | `prost-reflect`, `text-format` |
   | `to_binary` / `from_binary`           | `prost`, no descriptors        |

   **The JSON row is superseded by decision 14: `to_json_pretty` and `from_json`
   go through the `pbjson`-generated impls, with no descriptor lookup and no
   transcode. The pool stays, serving prototext alone.**

   `from_text_format` is required rather than speculative: without it the
   prototext emit has no round-trip test, and a write path with no read path is
   untested by construction. **It is not public** — see decision 13.

8. **Canonical 64-bit stringification is kept, not overridden.**
   `stringify_64_bit_integers` stays at its default of `true`, so a timing bound
   emits as `"10000"` rather than `10000`. JavaScript loses integer precision
   above 2^53 and the TypeScript backend already models timing as `bigint`;
   overriding the canonical behaviour would break the consumers this change
   exists to serve. **Amended by decision 14: `stringify_64_bit_integers` is a
   `prost-reflect` option the JSON path no longer has — the pbjson-generated
   impl stringifies 64-bit integers unconditionally. The behaviour this decision
   fixes is unchanged and still required; only the mechanism sentence is
   superseded.** Prototext is set to `pretty`, `skip_default_fields(false)`, and
   `print_message_fields_in_index_order`, so its output ordering is
   deterministic rather than incidental.

9. **The canonical-form policy, for E4.5 to cite: binary is canonical, JSON is
   derived and conformance-obliged, prototext is for inspection.** Prototext is
   emittable but is not a recommended interchange form. ADR-0004 targets Rust,
   Kotlin, and TypeScript backends; C++, Java, Python, and Go have solid
   text-format parsers, and TypeScript has essentially none — neither
   protobuf.js nor ts-proto implements it.

   **Amendment (2026-09-22) — the canonical encoding is canonical protobuf JSON;
   binary and prototext are derived.** The clause above naming binary canonical
   is retracted. The prototext clause stands unchanged: prototext is for
   inspection, it is not a recommended interchange form, and the TypeScript
   reason for that is still the reason.

   The trigger is a measurement, reproduced on 2026-09-22 against this workspace
   and recorded in
   [the IR stability design note](../archive/2026-09-22-ir-stability-design.md)
   §2. `from_binary` refuses what `to_binary` writes at 101 message levels below
   the `Package` root and reads 100 — a bound legal source reaches, at a struct
   field nesting 48 arrays, 47 maps or 32 tuples, well inside the 127 levels the
   parser admits. The canonical encoding this record named derived has no such
   bound: every package the front end admits round-trips through it, at every
   depth, in every shape. A canonical form that the reference toolchain cannot
   read back for input it accepted is not a form a third-party backend can be
   told to rely on, which is the obligation roadmap story E4.5a exists to
   discharge.

   Two facts were weighed against the change and did not carry it. Binary is 6
   to 11 times smaller and 5 to 9 times faster than JSON on the two
   `veh-cluster` corpus packages, but no consumer reads binary today, and on the
   one path that would carry the cost — a codegen plugin's standard input
   (ADR-0020 decision 9) — the largest corpus package costs 64 µs to write, 239
   µs to read and 55 kB to cross a pipe, against a process start measured in
   milliseconds. And lowering `MAX_TYPE_DEPTH` until every admitted package fits
   binary would put the limit at 31 levels for the tightest shape, which is
   decision 12's rejected checker-level nesting limit under another name: a
   language change made to work around one library's default.

   What this amendment does not move: the schema of record. ADR-0004 §4's
   "protobuf compiled with `prost` remains the canonical IR" is about the
   schema, and stands. The `.proto` files stay the schema of record and the JSON
   is the protobuf JSON mapping applied to them; only which of the three
   encodings is named canonical changes. Every emit, every artifact name and
   every byte this toolchain writes is unchanged — no golden and no corpus
   snapshot moved with this amendment, which is the check that the canonical
   form itself did not change.

   The policy this decision exists to be cited for is now written out, in
   [the IR specification](../specification/ir-specification.md): what canonical
   fixes, the nesting bound in both units, the compatibility rule, and the
   versioning rule.

10. **The `ridl.std` emit filter becomes a predicate over "is this an IR dump",
    not an enumeration of one variant.** `crates/ridlc/src/lib.rs` filters
    `ridl.std` out of `Emit::IrJson` today, because a direct IR dump is not code
    and `ridl diff` compiles the other side without `ridl.std`. Binary and
    prototext are direct IR dumps by the identical argument, so both must fall
    on the same side of that filter. There is exactly one such site — the
    closure that builds the local `code_emits` in `run_build` — and the
    classification it applies must be exhaustive over `Emit`, so a new encoding
    left unclassified is a compile error rather than a spurious
    `ridl.std.ir.binpb` on every build.

11. **The conformance claim is tested by re-reading, not by asserting on output
    text.** The emitted JSON is re-read with `DeserializeOptions` configured to
    reject unknown fields. Asserting on the rendered text would only restate the
    serializer's behaviour back to itself; re-reading tests the claim the change
    actually makes, which is that a conformant parser accepts this output.
    **Amended by decision 14: `DeserializeOptions` is a `prost-reflect` type no
    longer on the JSON path. The strict re-read goes through the
    pbjson-generated `Deserialize` impl, whose default already rejects unknown
    fields — `ignore_unknown_fields()` stays unset in `build.rs`. The claim
    tested is unchanged.**

12. **Amendment (2026-08-04) — the serialization surface is fallible on both
    directions, retracting decision 7's infallible return.** Decision 7 kept
    `to_json_pretty` infallible on the reasoning that "the new failure modes are
    the same class as the existing `expect` — they cannot occur unless the
    schema and the generated types disagree." **That reasoning is false**, and
    the E9.1 review demonstrated it.

    `prost-reflect` transcodes by encoding the typed message and decoding it
    into a `DynamicMessage`, and prost's `RECURSION_LIMIT` is a non-configurable
    constant of 100 message levels. Each level of inline composite nesting costs
    **two** message levels for an array or a map (`FieldType` plus `ArrayType`
    or `MapType`) and **three** for a tuple, because `TupleField` is itself a
    message. So the limit is reached at roughly 49 levels of array nesting and
    roughly 32 levels of tuple nesting, and the tuple bound is the one that
    matters, being the tighter of the two. Measured on the E9.1 branch: a
    package nested 45 array levels deep serializes and round-trips correctly and
    at 55 it fails; through the CLI a 30-level tuple source succeeds and a
    40-level one fails. The failure is **input-dependent**, not schema drift, so
    no `expect` on that path is justified.

    This is reachable from legal source. A `.typl` file declaring 55 nested
    inline arrays passes the lexer, the parser, and the checker, and then
    `ridlc build --emit ir-json` panics — while `--emit rust`,
    `--emit c-header`, and `--emit typescript` all emit that same package
    correctly. A panic in a compiler on input it accepted is a defect, and on
    the write path it is a regression against the `serde` rendering this record
    replaces, which had no such limit.

    Therefore: `to_json_pretty` returns a `Result`; `from_json` maps the decode
    failure into its existing error return rather than expecting on it; and the
    one production call site reports the failure as a detached error diagnostic
    and writes no artifact, which is the pattern `ridlc` already uses for the
    TypeScript backend's `Unrepresentable` error. The five remaining call sites
    are tests.

    **A checker-level nesting limit was rejected.** It would restrict input that
    three of the four emits handle correctly, which is a language change made to
    work around a library limit. If the bound ever binds in practice, the escape
    hatch is the one the Alternatives section already records: the JSON
    mechanism sits behind `to_json_pretty` and `from_json`, and `pbjson` emits
    straight-line field writes with no transcode and therefore no recursion
    limit. That reversibility was recorded as a hypothetical; it is now a
    concrete contingency with a known trigger. **Decision 14 executed it: the
    JSON write side no longer transcodes, so the depth failure mode this
    decision records is gone from JSON — `to_json_pretty` stays fallible, but
    for a new error path the generated impl introduces, not a survivor of this
    one (decision 14) — while prototext keeps the transcode and this decision's
    error contract.**

13. **Amendment (2026-08-04) — the prototext reader is crate-private, and the
    writer's ceiling is a documented limit rather than a defect.**
    `prost-reflect`'s text parser recurses per message level with frames large
    enough that a debug build exhausts a 2 MiB stack at roughly 45 levels of
    nesting — **below** prost's recursion limit of 100. On that path the error
    return decision 12 relies on is unreachable, and the process aborts. A stack
    overflow cannot be caught in Rust, so this is not fixable the way decision
    12's write-side panic was.

    It is contained by **reach** instead. Nothing in the toolchain reads
    prototext; `ridl diff` and `ridl check --baseline` refuse the encoding by
    name (decision 5); and `from_text_format` is now compiled only for
    `ridl-ir`'s own tests — `#[cfg(test)]` rather than merely `pub(crate)`,
    because outside the tests it has no caller at all and the gate denies dead
    code. No consumer can reach the hazard, and none can link it either. The
    round-trip test decision 7 asked for survives, run on an explicitly sized
    stack. The one test outside the crate that parsed a prototext artifact now
    asserts the artifact is byte-identical to what the writer renders for the IR
    its siblings carry — the same property, and a stricter assertion, because it
    also pins the decision 8 rendering options.

    **The writer is kept as it is.** It shares the transcode and therefore the
    same recursion limit, but it fails closed: `to_text_format` returns an
    error, and the CLI reports a diagnostic and writes no artifact. A ceiling on
    an inspection format that fails cleanly is a documented limit, not a defect
    — unlike the same ceiling on the interchange format, which is what decision
    12 records.

    Making the reader public again means giving it a stack strategy first —
    running the parse on an explicitly sized thread is the obvious candidate,
    because it makes prost's own limit the thing that bites and therefore makes
    the error return reachable. Recorded as debt on driftsys/ridl#218 rather
    than built for a consumer that does not exist.

14. **Amendment (2026-08-04) — the JSON mechanism moves to `pbjson`-generated
    impls, executing decision 12's contingency; the pool stays for prototext.**
    Decision 12 turned the transcode's depth failure into a returned error and
    named the escape hatch with its trigger. The trigger is now measured:
    `ridlc build --emit ir-json` fails on legal source the checker accepts —
    roughly 49 nested arrays or 32 nested tuples — while `--emit rust`,
    `--emit c-header`, and `--emit typescript` all emit the same package. A
    compiler that accepts input and then cannot write its primary interchange
    artifact for it is the failure this record exists to prevent, so the
    contingency is executed.

    `build.rs` runs `pbjson-build` over the same `protox` descriptor set that
    generates the types, with `emit_fields()` as the only option set: that is
    decision 2's contract exactly — a non-`optional` field holding its default
    is emitted, a proto3 `optional` field stays gated on presence, and `null`
    never appears. `retain_enum_prefix()` stays unset; despite its name it
    governs the Rust variant naming the generator assumes, and it does not
    compile against prost's prefix-stripped variants. `ignore_unknown_fields()`
    stays unset, so the generated deserializer keeps the strictness decision
    11's conformance test relies on. The output is byte-identical to what the
    reflection path rendered: every committed golden passed unchanged, and the
    corpus artifacts byte-compare equal across the switch.

    **The write side is unrestricted.** The generated impl writes the typed
    message with no transcode, so prost's recursion limit no longer applies; 400
    levels of array nesting serialize and round-trip in a committed test.
    `to_json_pretty` keeps its `Result` — decision 12's retraction of the
    infallible return stands — but the error path changes rather than survives:
    the depth error is gone, and the generated impl introduces a new one — an
    `i32` enum field holding a discriminant outside the schema, which the
    retired path serialized successfully as its bare number
    (`"visibility": 999`). That is data-dependent, not schema drift, so it is
    returned (as `SerializeError::Json`; the error type now carries one variant
    per encoding) and the `ridlc` diagnostic arm stays.

    **The read side gets a deterministic ceiling.** `serde_json` imposes its own
    recursion limit of 128 JSON levels, which would bind before anything else
    and leave the ceiling near where the transcode had it; it is disabled (the
    `unbounded_depth` feature, `disable_recursion_limit`). Two guards replace
    it. `from_json` measures bracket nesting before parsing — skipping string
    literals, including escaped quotes and escaped backslashes — and refuses
    input past 1,000 levels with an error: past a stack ceiling the failure is
    an abort no caller can catch, and the cap turns it into a diagnostic. And
    the parse runs on an explicitly sized 16 MiB thread, so the depth that fits
    is a property of the crate rather than of the ambient stack, which differs
    between debug and release builds and between platforms — the same input
    parses everywhere or nowhere. On targets without spawnable threads — the
    wasm family; `wasm32-unknown-unknown` is the `just wasm-check` target, and
    `spawn_scoped` fails there at run time — the parse runs in line on the
    ambient stack: the deterministic-stack guarantee does not hold there, and
    the cap is the guard.

    **The cap cannot bind on IR this toolchain produces, and the bound is
    measured rather than guessed.** The parser refuses type nesting past 128
    levels (FORM-102, `MAX_TYPE_DEPTH` in `crates/ridl-syntax/src/parser.rs`),
    and the deepest package that limit admits emits JSON **262 brackets** deep —
    so 1,000 leaves a factor of 3.8 over anything `ridlc` can write, and the
    deepest nesting in the corpus is single digits. **Corrected 2026-09-22: 262
    brackets is the array shape, not the deepest. A tuple costs four brackets
    per source level where an array costs two, so the deepest package the parser
    admits emits 516 brackets and the factor in hand is 1.9, not 3.8. The claim
    this sentence makes — that the cap cannot bind on IR this toolchain produces
    — holds at either figure, and
    [the IR specification](../specification/ir-specification.md) states the
    measured numbers.** The cap exists for input this toolchain did not write: a
    hand-edited baseline, or a snapshot from elsewhere.

    That FORM-102 ceiling is also why the writer needs no cap of its own. The
    pbjson serializer recurses, so a sufficiently deep package would exhaust the
    stack — but no such package can reach it, because the front end refuses the
    source that would produce one. The residual write-side abort — measured at
    roughly 5,000 levels on an 8 MiB stack, debug build; the writer recurses on
    the caller's stack, so the figure is a property of that stack, not of the
    crate — is unreachable except by hand-building a `Package` in Rust, which is
    outside what this record governs.

    **The reader also narrows against the retired reflection reader on four
    counts beyond the ceiling**, recorded here the way the unknown-field
    strictness above is. The generated deserializer rejects an out-of-range
    numeric enum value (`"visibility": 77`) — the proto3 JSON mapping expects
    parsers to accept numeric enum values, and the retired _writer_ emitted
    exactly such a number for an out-of-schema discriminant; in-range numbers
    are still accepted. It rejects `null` for a repeated field
    (`"decls": null`), which the retired reader read as empty — `null` for an
    optional scalar or message field is still accepted. It rejects a duplicate
    JSON key, which the retired reader resolved last-wins — stricter, and
    arguably better. And it rejects float and exponent notation for integer
    fields (`"min": 1.0`), which the mapping accepts. The practical exposure is
    narrow: baselines are toolchain-written, so the input that reaches these
    paths is a hand-edited or third-party snapshot read by `ridl diff` or
    `ridl check --baseline`. Decision 11's conformance claim is unaffected — it
    is a claim about this toolchain's output being readable by a conformant
    parser, not about this reader accepting everything the mapping permits. Each
    narrowing is pinned by a test, so a future mechanism change confronts it
    rather than reversing it unnoticed.

    **A pre-existing limit on the binary path is recorded here rather than left
    in a test comment: prost's decode limit binds on IR this toolchain
    produces.** For legal source whose composite nesting sits between roughly 50
    levels (arrays; roughly 33 for tuples — decision 12's arithmetic against
    prost's non-configurable limit of 100 message levels; since 2027-01-01 also
    from 96 chained operators in a contract clause of a declared interface and
    from 94 in one of an inline service, one level per operator) and the 128 the
    parser admits, `from_binary` refuses what `to_binary` wrote, while JSON now
    round-trips the same package. Decision 9 names binary the canonical
    encoding, so a canonical encoding that cannot round-trip a legal package is
    a known limit worth stating — "the cap cannot bind on IR this toolchain
    produces" above is a claim about JSON specifically. The limit predates this
    amendment, and prost does not expose it for configuration, so it is
    recorded, not fixed.

    **Corrected 2026-09-22, on two facts.** First, the numbers. The limit is
    exact rather than "roughly": `from_binary` reads 100 message levels below
    the `Package` root and refuses 101, which for a struct field is source depth
    47 for arrays, 46 for maps and 31 for tuples read back, and 48, 47 and 32
    refused. Second, the configurability. `prost` 0.14.4 does expose the limit,
    as a cargo feature — `no-recursion-limit`, which compiles `DecodeContext`
    without its counter. It is not configurable per call or per message, which
    is what this paragraph meant, but "does not expose it for configuration" is
    wrong as written. The feature was weighed and not enabled: it is
    workspace-global, so every crate linking `prost` here would lose the guard
    without choosing to, it fixes the Rust reader alone while protobuf-java and
    the C++ runtime default to the same 100, and the binary wire format cannot
    be depth-measured without the schema, so there is no equivalent of the JSON
    reader's bracket cap to put in place of the limit. Decision 9's 2026-09-22
    amendment makes JSON canonical instead, and
    [the IR specification](../specification/ir-specification.md) states binary's
    bound as a property of a derived encoding.

    Measured on the two `veh-cluster` corpus packages (release build, 55 kB and
    16 kB artifacts): serialization is 3.9 to 4.5 times faster than the
    reflection path and parsing is 2.2 to 2.4 times faster — the Alternatives
    estimate of "three to five times" on the serialization step was accurate.
    Dependencies: `pbjson` at run time and `pbjson-build` at build time, both
    0.9.0, targeting prost ^0.14 and passing the wasm32 check; `prost-reflect`
    stays behind prototext, dropping its `serde` feature. Decision 13 is
    unchanged on both sides.

15. **Amendment (2026-10-04, 2026-10-09, 2026-10-10, 2026-10-25, 2026-12-28,
    2026-12-29, 2026-12-31, 2027-01-01, 2027-01-02) — the catalog hash is
    SHA-256 over the protobuf binary of a reduced unit.** The catalog hash is
    the identity of a unit's interfaces, their numbers and the types they reach
    ([the rsdl rewrite decisions note](../archive/2026-09-12-rsdl-rewrite-decisions.md),
    D-7 and D-8). It is derived on every build and never recorded. There is one
    such identity for the whole unit. It is the schema hash over the IR that
    driftsys/ridl#275 asked for, independent of which wire schemas a build
    emits.

    **What is hashed.** `ridl_ir::v2::to_binary` of the package that
    `ridl_ir::catalog_hash::reduced_unit` returns. A unit is selected by the
    `unit` field of each IR package (`ridl_ir::v2::unit_of`), never by a name
    prefix, because a unit named `veh.cluster` is not part of a unit named
    `veh`. The reduced unit is one IR package, and it holds:
    - the unit name, as the package `name` and as its `unit`; the two are equal,
      so the `unit` field adds no information to the bytes and no choice to the
      writer;
    - every interface shape of every source package of the unit, in (number,
      catalog name) order, because the lock makes the number an interface's
      identity, under its catalog name (a declared interface's name relative to
      the unit, `cluster.SpeedDisplay`, or the short name in the root source
      package; the owning service's full dotted global name for an inline
      shape), with `InterfaceShape::visibility()`, the IR's `number` and
      `provisional`, and its interactions;
    - every declaration those interfaces reach, transitively and in any unit of
      the build, under its full canonical name (`pkg.Name`, for the unit's own
      source packages too, because two source packages of one unit can declare
      the same short name), in canonical-name order. A bare reference inside a
      declaration of another package names that package's declaration, and every
      type reference inside a reduced declaration is rewritten to its canonical
      name, so the bytes show which declaration each reference means;
    - the declarations named by contract clauses (see below) and by a constant's
      `value` when it is a name. `lower_const` stores a constant defined as
      another constant as the resolved value. When the chain gives no value it
      keeps the written name, including any minus sign. This includes partial IR
      after a cycle or an unknown name and a reference with no value in an enum
      set constant. A constant's `value` is looked up whole, without a leading
      minus sign, and whatever declaration it names is followed. The text of a
      string constant therefore pulls nothing in, except where the whole text is
      such a name, which is stored the same way and widens what the hash covers.
      The IR's other value strings — declared and resolved inits, range bounds
      and steps, timing bounds — hold resolved values, so a change to a constant
      they were written with already changes them;
    - the interaction's payload limit (`Decl.limit`, an optional `uint32` in
      bytes), set only when an entry of the manifest's `[limits]` table applies
      to the interaction (ADR-0030 decisions 12 and 13). A unit with no
      `[limits]` table hashes as it did before the field existed, and a change
      of an applicable `[limits]` entry changes the unit's hash. The catalog
      descriptor carries the limit in the member's `limit` field;
    - every doc string blank, the doc tags `@labels` and `@deprecated` (the
      `labels` and `deprecated` fields) blank, and `services` and `retired`
      empty.

    A change to any source package of a unit that an interface of the unit
    reaches changes the unit's hash, and a change to a unit never changes the
    hash of another unit that does not reach it. A unit has one catalog
    identity. It is versioned and released as a whole, so a unit whose parts
    change at different rates is split into two units.

    **Resolved clauses (amendment of 2027-01-01).** For each command or query
    clause with a `Contract.tree`, follow only the canonical names in that tree.
    These identify constants and enum types. In the reduced unit remove the tree
    (it is kept when a name of another package is not at its offset) and keep
    `source`, replacing each identifier that names a declaration of another
    source package by `@{package.Name}` at its byte offset. This includes
    imports within a unit, aliases and implicit `ridl.std` names. An enum member
    becomes `@{package.Enum}.MEMBER`. Keep local names, parameters, signals,
    `result`, tuple fields and quoted text unchanged. Outside strings no
    expression token starts with `@` or contains `{` (expr-core §3.1). Thus
    `result.min` and the imported constant `@{result.min}` remain distinct even
    if their positions are exchanged.

    For a clause without a tree keep the original text and scan identifier
    chains and their dotted prefixes, skipping strings and numbers. Look up each
    name in the declaring package, then as a qualified name. For an unresolved
    bare name follow every match in other packages. This preserves the published
    hash. Both rules apply to both hashes.

    When the catalog hash changes and only one side of a matching clause has a
    tree, restart compatible history if a binding names another package, or if
    the older representation lacks the corresponding local declaration of the
    same kind. Also restart if the text side alone reaches a declaration, since
    the scan could include unrelated declarations. An interface that moved to
    another package of the unit is compared with its clauses in the older
    package, by the pairing of the diff. The text proves only a name that the
    older package declares itself. This restart prints a note and leaves the
    exit code at 0. A difference in `signal_refs`, `param_refs` or `uses_result`
    is a breaking `contract_changed` instead, which restarts the history without
    this note. An unchanged hash keeps its history under the existing evidence
    rules below.

    **The interface hash (amendment of 2026-12-31).** For each declared
    interface or inline service shape, hash the ASCII bytes of
    `ridl.interface.v1`, one zero byte and the protobuf binary of the reduced
    unit with SHA-256. Restrict the reduction to that shape, every shape it
    nests through members at any depth and the declarations those shapes reach
    by the same rules. Keep each shape's catalog name and number and each
    instance number. Clear `provisional` on all these shapes and instances only
    for the interface hash. A provisional number is kept, so the hash moves when
    that number does, for example when another interface is added before
    `ridl lock`.

    The codegen model and catalog descriptor carry the result in
    `Interface.hash`. A nested instance has no hash of its own. The loopback
    node uses
    [interface acceptance](../../crates/ridl-descriptor/src/acceptance.rs) for
    typed ports.

    **The compatible interfaces (amendment of 2027-01-02).** Both artifacts
    carry, in `Interface.compatible`, the earlier hashes of each interface that
    the toolchain judged compatible with the current one. `ridl baseline`
    records them per interface number and `ridl build` emits them. The report
    and the evidence are those that decide the chain of the unit, restricted to
    the changes that concern the interface, so a break leaves the list of every
    interface that it does not concern. A list also restarts when the hash
    changed and the report holds no change that concerns the interface, other
    than one of documentation or of the `provisional` flag. The toolchain does
    not check that a reported change is the only cause of the new hash. Where
    the toolchain sees a doubt, the list restarts: refusing a consumer that
    would work costs a rebuild, and accepting one that would not work is the
    failure that the hash exists to prevent.
    [The interface histories](../book/evolving-an-interface.md#the-interface-histories)
    owns the rules and the format. One earlier hash may be recomputed from a
    snapshot, which the unit's chain never does: that of the published interface
    when the unit has a published snapshot and no interface file. It is judged
    against the new version directly, so no older verdict is trusted.

    **Why the provider decides, per interface.** A provider answers for each
    interface that an app names, from the app's hash, its role and the
    provider's own list. A correction of the rule or of a list then reaches
    released apps with the next provider. Three alternatives were rejected. If
    the app decided from the provider's lists, an error in the rule would stay
    in every released app. An interface hash without a list would refuse an app
    whose interface had a compatible change. One unit per interface would need
    the split to be right in advance, and would move shared types to more units.

    **What the interface rule accepts.** An equal interface hash is accepted in
    both directions, so a newer app works on an older provider when the
    interfaces that it uses did not change. An earlier hash in the list of the
    provider is accepted only for an app that requires the interface and does
    not provide it. Every other unequal hash is refused. This includes an app
    that uses an interface which the provider has only in an older version: it
    could call members that the provider does not have. Equal catalog hashes are
    accepted first. Otherwise the interface hashes decide when both sides carry
    them, and the runtime's rule for whole catalogs decides when a side carries
    none. The `attach` of the WebSocket binding keeps the rule for whole
    catalogs, until a later version of its frame carries interface hashes.

    **Two details of the format.** The prefix `ridl.interface.v1` prevents the
    interface hash of a unit with one interface from being equal to its catalog
    hash. The lists are in a file of their own, because an older `ridl` refuses
    an unknown line in `<unit>.catalogs`.

    **What is not covered, and why.** `Package.retired`: the hash identifies
    what a peer can call, and the retired list is carried beside it, in the
    catalog descriptor and in the codegen model's `Catalog.retired`. Doc
    strings, labels and deprecation notes: they come from doc comments and do
    not change what crosses a boundary. A declaration no interface reaches: it
    does not cross a boundary either.

    **The determinism rule for the binary.** The same reduced unit always
    encodes to the same bytes because:
    - fields are written in field-number order. `prost-derive` 0.14 sorts a
      message's fields by their lowest tag, so a `oneof` is written at the
      position of its lowest member tag. No `oneof` in `ir.proto` has a plain
      field whose number lies between its member tags, so the two orders are the
      same today; a field added inside such a range would make them differ, and
      must not be added;
    - list elements are written in the order the writer holds them, which
      `reduced_unit` fixes as stated above;
    - no field is a `map<>`, whose entry order protobuf does not fix. The IR
      schema has none, and a `map<>` added later must not enter the reduced
      unit;
    - a field at its default is omitted, which proto3 binary does for every
      non-`optional` field.

    **Why the derived encoding, not the canonical one.** Canonical protobuf JSON
    writes every non-`optional` field at its default (decision 2). An IR field
    added later would then appear in every reduced unit, at its default, and
    change every catalog hash at a toolchain upgrade, although no source
    changed. The binary omits it. The bound that moved the canonical label to
    JSON (decision 9's 2026-09-22 amendment: `from_binary` refuses more than 100
    message levels) applies to reading the binary back; the hashed bytes are
    written and never read, and `to_binary` has no depth bound.

    **Where it is computed.** In `ridl-ir`
    (`crates/ridl-ir/src/catalog_hash.rs`), because `ridl-ir` is the crate that
    each producer depends on: the codegen model's `Catalog.hash`, which the Rust
    backend writes into every generated `Interface::CATALOG`, and the catalog
    descriptor, whose crate `ridl-descriptor` wraps the functions as
    `ridl_descriptor::hash`.

    **The golden-hash test.** `crates/ridl-descriptor/tests/golden_hash.rs`
    hashes the corpus package's checked-in IR snapshot, read with `from_json`,
    its shapes numbered 1.. by the test because the snapshot predates the lock,
    and `just test` runs it in the gate. It fails when `reduced_unit`, the
    closure for the corpus package's shapes, or the binary encoding changes. The
    clause rules are tested in `crates/ridl-diff/tests/contracts.rs`, in
    `crates/ridl-ir/src/catalog_hash.rs` and by the codegen-model corpus
    snapshots named below. A compiler change that sets a new IR field on a
    reached declaration does not reach it, because the snapshot is read, not
    compiled. The guard for that is the codegen-model corpus snapshots
    (`crates/ridlc/tests/snapshots/corpus__codegen@*.snap`), which carry the
    hash of each corpus package as the compiler builds it. A pinned value in
    either place moves only in a commit that changes the IR schema, the
    compiler's lowering, or this decision, and that commit's message names the
    cause.

    **The compatible catalogs (amendment of 2026-10-09).** The hash identifies
    one catalog exactly, and an `attach` that names another hash is refused —
    which refuses a deployed consumer after every change, the compatible ones
    included, although `ridl diff` exits 0 for them. So the toolchain records,
    beside the hash, the earlier hashes it judged compatible with the current
    catalog, and a provider accepts an `attach` naming one of them (frame
    specification §6.1). The rule:
    - **The chain is recorded at publication.** `ridl baseline` writes one
      `<unit>.catalogs` file per unit with an interface shape, beside the
      snapshots: the hash of the catalog it publishes, computed at publication
      over the build's scope, then the hashes carried over from the replaced
      baseline's file when the unit's verdict from the replaced baseline to the
      fresh snapshots is `Compatible` or `Identical`, newest first, no hash
      twice. A `Breaking` verdict, a replaced baseline with no such file, and a
      first publication each write the one new hash. **Amended 2026-12-31:** a
      compatible change of a category that does not compose also restarts the
      affected chain, subject to the unchanged-hash exception below. **Amended
      2027-01-01:** and so does a clause name that the older snapshot does not
      prove (see the resolved clauses above). The writer adds the fixed comment
      `# history rules: 1`. The reader trusts only the first hash if this
      comment is absent, since earlier releases may have carried incompatible
      hashes. Older readers skip the comment, and their writers discard it. An
      earlier hash is the value the publishing toolchain computed, never
      recomputed from a snapshot. **Amended 2026-10-10:** when the replaced
      baseline holds a package of the unit and the fresh catalog hash equals the
      first hash of its file, the hashes are carried whatever the verdict,
      because the catalog did not change. **Amended 2026-11-03:** that exception
      requires remote evidence meeting
      [ADR-0031](ADR-0031-podbuf-projection-rules.md) decision 13 and no proved
      podbuf break. A proved podbuf break restarts the affected chain even at
      the same hash. **Amended 2027-01-01:** so does a remote struct held inline
      that became another kind of declaration. The
      [CLI reference](../book/cli-reference.md#ridl-baseline) owns the recovery
      procedure for affected units.
    - **The list is emitted at the build, and the `ridl` facade computes it.**
      `ridl build` discovers `.ridl/baseline/` as `ridl check` does and, per
      unit, classifies the baseline against the current tree: `Compatible` or
      `Identical` gives every hash of the file except the current catalog's own;
      `Breaking`, no baseline, no snapshot and no file each give an empty list,
      which is the exact-match behaviour the hash alone gives. **Amended
      2026-12-31:** the build uses the same composition, rule-marker and, since
      2027-01-01, clause-name requirements as publication. **Amended
      2026-10-10:** when the published baseline holds a package of the unit and
      the current catalog hash equals the file's first hash, the file's other
      hashes are given whatever the verdict, because the catalog did not change;
      a current hash equal to an older hash of the file follows the verdict.
      **Amended 2026-11-03:** a proved podbuf break gives an empty list for the
      affected unit even at the same hash. **Amended 2027-01-01:** so does a
      remote struct held inline that became another kind of declaration.
      [ADR-0031](ADR-0031-podbuf-projection-rules.md) decision 13 owns the
      remote evidence rule; the
      [CLI reference](../book/cli-reference.md#ridl-build) owns the build
      procedure for affected units. A baseline that holds a `<unit>.catalogs`
      or, since 2027-01-02, a `<unit>.interfaces` file and cannot be loaded
      fails the build, exit 2; a baseline with neither is not loaded. The facade
      gives `ridlc` a function that computes the per-unit lists from the build's
      own compile (`ridlc::run_build_computing_hashes`; `ridlc::run_build_with`
      takes ready lists of catalogs), and `ridlc` writes them into the
      descriptor and the codegen model without reading any baseline: the
      compiler stays the pure source → IR function of
      [ADR-0008](ADR-0008-e2-execution.md) decisions 9 and 14, and `ridlc build`
      writes an empty list.
    - **The verdict is `ridl diff`'s, scoped to the unit.**
      `ridl_diff::unit_verdict` takes the maximum over the changes whose package
      is one of the unit's source packages on either side, or whose top-level
      declaration one of the unit's interfaces reaches on either side
      (`reachable_decls`): the closure the hash covers. `ridl diff`'s own report
      and exit code are unchanged, and `ridl diff` judges the encodings its
      `--encoding` flags name only. The catalog history verdict of
      `ridl baseline` and `ridl build` judges every supported encoding
      (FlatBuffers, proto3 and podbuf), regardless of the manifest, because the
      publisher does not know the consumer's encoding
      ([ADR-0031](ADR-0031-podbuf-projection-rules.md) decision 13; amended
      2026-12-31).
    - **Where the list lives.** The descriptor's `Catalog` gains `compatible`, a
      vector of `EarlierCatalog { hash }` tables appended at the end of the
      table and not required, under the schema's append-only rule;
      `SCHEMA_VERSION` stays 1, and `verify` walks the field when present. The
      codegen model's `Catalog` gains `repeated bytes compatible = 4`. The
      generated Rust face is unchanged, and its catalog check (ADR-0023
      decision 8) stays `CatalogRef` equality: it is local to one program.
    - **Direction.** An older consumer attaches to a newer provider; the reverse
      is refused, because `ridl diff`'s verdict is one-directional. This is the
      rule for whole catalogs; the interface rule above accepts equal interface
      hashes in both directions.
    - **Transitivity (amended 2026-12-31).** Judging successive compatible
      changes is insufficient. Opening a strict enum or enum set is compatible
      by itself, and appending a value or bit to the open declaration is
      compatible, but the strict reader refuses the appended value or bit.
      Lowering the count of a nested member retires an instance number, and
      raising the count again gives the instance a new number, but a consumer
      built before the lowering uses the retired one. Each diff category
      explicitly states whether its compatible changes compose. A changed
      catalog starts a new chain when a non-composing compatible change concerns
      its unit, using the same attribution as its verdict. This includes
      openings of used remote declarations, which the history comparison reports
      separately from the ordinary diff report. This can refuse consumers that
      would still work. Earlier snapshots are unnecessary for this conservative
      history rule.

16. **The enum value domain is `int32`.** Decided by the owner on 2026-11-11. A
    declared live `enum` value must be in `-2147483648..=2147483647`, the proto3
    range, including negative values. A value outside that range is an error,
    TYPL-225. This source-level rule applies to strict and open enums on every
    encoding. A retired (`reserved`) value outside int32 remains legal in
    source; the proto schema and proto3 codec backends refuse it. Proto3 carries
    an enum as `int32`. Podbuf derives the narrowest integer that holds the
    declared values, now at most 32 bits. The FlatBuffers backend emits fixed
    `int` (int32), as amended in ADR-0019 on 2026-11-11. `enumset` is unchanged:
    its width comes from its highest flag, up to 64 bits. Decisions 1 to 15 are
    unchanged.

## Alternatives considered

| Candidate                                                        | Verdict                            | Reason                                                                                                                                                                                                                                                                                                                                                                                        |
| ---------------------------------------------------------------- | ---------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Keep int64                                                       | rejected                           | Proto3 carries an enum as int32, so an enum value outside int32 cannot be carried. Podbuf still derives the narrowest width, now at most 32 bits.                                                                                                                                                                                                                                             |
| `pbjson-build` instead of `prost-reflect`                        | adopted for JSON (decision 14)     | generates canonical JSON at build time with no runtime pool, and was the recommendation until prototext entered scope. It is JSON only, and prototext needs a runtime descriptor pool, so its single advantage disappears — the original verdict, outweighed once decision 12 measured the transcode failing on legal source: a correctness trigger, not a cost one. Prototext keeps the pool |
| Prototext for goldens                                            | rejected                           | it reads better — `snake_case` names, bare enum names, no 64-bit stringification — but a golden in a format no shipped artifact uses tests the renderer rather than the artifact                                                                                                                                                                                                              |
| Prototext as the recommended interchange format                  | rejected                           | TypeScript has no usable text-format parser, and TypeScript is a named target of ADR-0004                                                                                                                                                                                                                                                                                                     |
| Additive only — keep `serde` JSON, add new emits                 | rejected                           | zero churn, but it leaves the misleading artifact shipped under the name every consumer reaches for first, and raises the dialect count instead of lowering it                                                                                                                                                                                                                                |
| A compatibility shim for existing baselines                      | rejected                           | the version is `0.0.0` with no tags and nothing published, so no baseline exists outside this repository                                                                                                                                                                                                                                                                                      |
| Reuse `TimingChanged`-style enumeration in the filter            | rejected                           | see decision 10 — an enumeration of variants is what allowed the defect to be latent, and the next encoding would reintroduce it                                                                                                                                                                                                                                                              |
| The canonical JSON as the catalog hash's input                   | rejected (decision 15)             | it is the canonical encoding, but it writes every non-`optional` field at its default, so each IR field added later would change every catalog hash at a toolchain upgrade with no source change                                                                                                                                                                                              |
| A constant for the compatible catalogs on every generated face   | rejected (decision 15, 2026-10-09) | the face's check is local equality and a new associated constant on `ridl_rt::contract::Interface` is a breaking `ridl-rt` change; the descriptor and the codegen model carry the list, as they carry `retired`                                                                                                                                                                               |
| A `SCHEMA_VERSION` bump for the `compatible` field               | rejected (decision 15, 2026-10-09) | an appended, non-required field is what the descriptor's append-only rule exists for; a bump would make every engine built against version 1 refuse every new file                                                                                                                                                                                                                            |
| Recompute an earlier catalog's hash from its snapshot            | rejected (decision 15, 2026-10-09) | a consumer holds the hash its toolchain computed; a toolchain upgrade that changes the IR schema moves every hash, so the value is recorded at publication                                                                                                                                                                                                                                    |
| Accept a newer consumer on an older provider, for whole catalogs | rejected (decision 15, 2026-10-09) | `ridl diff` judges one direction, and two catalogs compatible with a common ancestor can be incompatible with each other                                                                                                                                                                                                                                                                      |
| The hash in `ridl-descriptor`, as the plan placed it             | rejected (decision 15)             | the codegen model is lowered in `ridl-ir` and must carry the hash, and `ridl-ir` cannot depend on `ridl-descriptor`, which depends on it                                                                                                                                                                                                                                                      |

The `prost-reflect` cost is real and small, and is recorded rather than hidden.
It renders JSON by transcoding the typed message and then walking that tree with
a descriptor lookup per field, where `pbjson` emits straight-line field writes —
estimated at three to five times on the serialization step, **reasoned from what
transcoding does rather than measured**. Measured baselines put it in
proportion: on a two-package workspace with a debug binary, `--emit ir-json`
runs in about 39 ms and `--emit rust` in about 48 ms, and an IR package is 15 to
18 kB. Serializing 18 kB costs on the order of 100 to 200 µs, so five times that
moves a 39 ms command by well under a millisecond. This is a compiler writing a
few files once per build, not a serving path. The choice is also reversible
without disturbing consumers, because the JSON mechanism sits behind
`to_json_pretty` and `from_json`; any such change should follow a measurement
rather than this estimate. **Decision 14 made the change — on a correctness
trigger rather than this cost, with the measurement recorded there.**

## Consequences

- **Positive — the IR becomes consumable by a non-Rust backend.** This is the
  E4.5 obligation, and it was unmet by the artifact that carried its name.
- **Positive — one dialect in the tree.** Artifacts, baselines, and goldens all
  read the same way, so a golden and an emitted file differ only where the IR
  differs.
- **Positive — the descriptor pool is paid for once and serves both text
  encodings**, and it cannot drift from the generated types because both come
  from one schema compilation.
- **Negative — every IR golden is regenerated.** Two IR `.snap` files in
  `ridl-sem`, the `ridlc` `ir_package` golden, and the corpus snapshots. The
  diff is large and mechanical, which makes it a poor place to hide a semantic
  change; the round-trip and conformance tests are what guard it. **Decision
  14's mechanism change, by contrast, regenerated none: byte-identical output
  was its acceptance bar, and every golden passed unchanged.**
- **Negative — `ridl-ir` gains a dependency** (`prost-reflect`, with its `serde`
  and `text-format` features) and a `LazyLock` descriptor pool at run time.
  **Since decision 14 the pool serves prototext alone: `prost-reflect` keeps
  only `text-format`, and the crate adds `pbjson` at run time and `pbjson-build`
  at build time for the JSON path.**
- **Neutral — 64-bit fields render as strings.** Correct per the mapping and
  required by JavaScript consumers, but it is a visible change in every golden
  that carries a timing bound, a length bound, or an enum discriminant.

## Open

1. **Answered during E9.1 (2026-08-04): an unset proto3 `optional` field is
   omitted entirely, and `null` never appears in the output.**
   `skip_default_fields(false)` forces emission only of non-optional fields
   holding their default — `"isError": false`, `"doc": ""`, `"labels": []`,
   `"ordinal": 0`. Unset `optional` fields (`deprecated`, `lenMin`, `pattern`,
   `limit`), unset message fields, and unset oneofs produce no key at all.
   Established by a probe against `prost-reflect` 0.16.5 over the real schema,
   not from its documentation. Decision 2 is scoped accordingly.
2. **Answered during E9.1 (2026-08-04): the `.boxed()` oneof member
   (`FieldType.kind.inline_scalar`) needs no special handling on the reflection
   path.** `transcode_from` goes through the wire encoding, so the Rust-side
   `Box` is never visible to reflection. A package holding an `inlineScalar`
   round-trips through typed, dynamic, JSON, dynamic, typed and compares equal,
   including under a strict parse.
3. **No cross-language conformance test.** It would be the strongest available
   evidence and it needs a non-Rust protobuf runtime in CI. That belongs to
   E4.5's "a third-party backend consumes the IR" criterion. Recorded as a known
   limit rather than left implicit.

## Documents amended

The 2026-09-22 amendment of decision 9 moved the canonical label, which every
record that repeated the old label states wrongly. Each was corrected in the
same change.

| Document                                                                          | Change                                                                                                                                      |
| --------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------- |
| [the typl language reference](../specification/typl-language-reference.md) §17.10 | "decision 9 makes the binary encoding canonical" now names canonical protobuf JSON; the section's own resolution is unaffected              |
| [the family overview](../specification/ridl-family-overview.md) §2                | the IR specification's inventory row moves from "not started" to the document this amendment's policy is written into                       |
| [the ADR index](README.md)                                                        | this record's entry states the canonical-form policy as amended                                                                             |
| `crates/ridl-ir/src/lib.rs`                                                       | `to_binary`'s doc comment no longer calls binary the canonical interchange encoding; `MAX_JSON_NESTING`'s carries the corrected 516 and 1.9 |
| `crates/ridlc/src/lib.rs`, `crates/ridlc/tests/corpus.rs`                         | the same correction where `Emit::IrBinary` and the corpus round-trip repeated it                                                            |

The 2026-10-09 amendment of decision 15 (the compatible catalogs) amends
[the frame specification](../specification/frame-specification.md) §6.1, §6.4
and §12 in the same change. Its 2026-10-10 amendment (the unchanged catalog)
amends the frame specification §6.1 in the same change.
[`docs/design/catalog-descriptor.md`](../design/catalog-descriptor.md) describes
the descriptor as built and changes when the field lands.

Decision 16, decided on 2026-11-11, updates these records:

| Document                                                                                | Change                                                                |
| --------------------------------------------------------------------------------------- | --------------------------------------------------------------------- |
| [The typl language reference](../specification/typl-language-reference.md) §8 and §16.3 | Defines the int32 enum domain and TYPL-225.                           |
| [ADR-0031](ADR-0031-podbuf-projection-rules.md) decisions 10 and 12                     | Limits declared enum values to int32; enum sets retain 64-bit widths. |
| [The catalog descriptor](../design/catalog-descriptor.md)                               | Records the enum value domain.                                        |
| [The podbuf codec](../design/podbuf-codec.md)                                           | Records the enum width limit.                                         |
| [The proto3 codec](../design/proto3-codec.md)                                           | Distinguishes live and retired value refusals.                        |
| [The typl glossary](../specification/typl-language-reference.md#appendix-h--glossary)   | Distinguishes the enum domain from generated representation.          |
| [The ADR index](README.md)                                                              | Summarises decision 16.                                               |

## References

- [`docs/archive/2026-08-03-ir-protobuf-encodings-design.md`](../archive/2026-08-03-ir-protobuf-encodings-design.md)
  — the design note this record ratifies
- [ADR-0004](ADR-0004-implementation-sequencing-and-stack.md) §4 — the IR
  serialization decision whose rendering clause this supersedes
- [ADR-0013](ADR-0013-codegen-backend-scope.md) — a different subject that does
  not conflict: it governs what a wire backend emits _from_ the IR, while this
  record governs how the IR itself is encoded
- [`docs/ROADMAP.md`](../ROADMAP.md) — E9.1, E9.2, E9.3 (the stories this record
  binds) and E4.5 (the IR stability policy that cites the canonical-form policy
  of decision 9)
- [the IR specification](../specification/ir-specification.md) — the policy
  decision 9 is cited for, written out: what canonical fixes, the nesting bound,
  the compatibility rule, the versioning rule
- [the IR stability design note](../archive/2026-09-22-ir-stability-design.md) —
  the measurement and the reasoning behind the 2026-09-22 amendment
- `crates/ridl-ir/build.rs`, `crates/ridl-ir/src/lib.rs` — the descriptor set
  and the serialization surface
- `crates/ridlc/src/lib.rs` — the emit filter of decision 10

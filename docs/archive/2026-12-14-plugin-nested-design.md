# Nested interface members in the codegen request and plugins — design

Issue: driftsys/ridl#1526, part of driftsys/ridl#1512. Records it builds on:
ADR-0020 (the plugin protocol), ADR-0037 (nested members), ADR-0038 (what is
generated for them), ADR-0029 (the frozen surfaces), and the IR specification §6
and §7 (the compatibility rule and versioning).

Owner decision (2026-12-12, on the issue): an opt-in capability. The request
carries the nested member and its instance rows as additive fields, a plugin
declares that it reads them, a plugin that does not declare it keeps the
RIDL-167 refusal, and `--emit codegen-request` writes the request with the
nested fields.

## 1. What is already in place

ADR-0038 decision 2 added the nested member to the codegen model, after the
0.25.0 release and after the `codegen-protocol` baseline (`4a6098f`):
`InteractionSlot.nested = 12` (a new `oneof` member) and the messages reached
only through it, `NestedSlot`, `NestedTarget`, `NestedTargetMember` and
`NestedInstanceSlot`. The request's `model` is the same value as
`--emit codegen-model`, which already accepts a nested unit. The fields that the
owner's decision asks for therefore exist. What this change does is send them:
today RIDL-167 stops every build that would write them into a request.

## 2. The request fields

**No new field.** A plugin that declares the capability reads the fields below.
Each field of a catalog instance row (ADR-0038 decision 3) has one source in the
request:

| Catalog instance row | Request field                                                                                                                                          |
| -------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `name`               | `NestedInstanceSlot.catalog_name` (4)                                                                                                                  |
| `number`             | `NestedInstanceSlot.number` (1)                                                                                                                        |
| `provisional`        | `NestedInstanceSlot.provisional` (2)                                                                                                                   |
| `nested_in.outer`    | `Interface.number` of the interface whose slot holds the `NestedSlot`                                                                                  |
| `nested_in.member`   | `NestedSlot.name` (1)                                                                                                                                  |
| `nested_in.index`    | the position in `NestedSlot.instances` (5) when `NestedSlot.count` (4) is present; absent otherwise                                                    |
| `members`            | the slots of the nested interface, named by `NestedTarget.reference` (1); `NestedTarget.members` (4) has the ordinal, kind and `streamed` flag of each |
| `reserved_ordinals`  | the retired slots of the nested interface                                                                                                              |
| (no catalog field)   | `NestedInstanceSlot.key` (3): the lock key below the outer interface                                                                                   |

The nested interface's full slots are in the model of the package that declares
it, which is in the same unit (RIDL-166 refuses a target in another unit). A
plugin reaches that interface by `NestedTarget.package` and `NestedTarget.name`,
as it reaches a type of another package today. This is how the Rust backend
generates the face from the request alone: the in-process `rust` emit and
`ridlc-gen-rust` both call `ridl_backend_rust::Backend` on the request.

**The deployment section is unchanged.** ADR-0038 decision 9 keeps routes and
regions at the outer interface, so `Region.interfaces` lists the outer interface
and no instance. A plugin finds the instance numbers of a region's interface in
the model's nested slot. A row per instance in the deployment descriptor is
driftsys/ridl#1527; if that issue adds instance rows to the codegen `Region`
too, it does so as an additive field of its own.

## 3. The capability: a manifest key

The plugin has no manifest of its own: a plugin is an executable found on
`PATH`, and the only configuration the host reads for it is its
`[backend.<language>]` table in the root manifest. The declaration is a key in
that table:

```toml
[backend.kotlin]
encodings = ["flatbuffers"]
nested-members = true
```

- **Name:** `nested-members`, spelled like the language term and like
  `header-file`. **Type:** boolean. **Default:** `false`, which keeps the
  refusal. A non-boolean value is MANI-015, as for `wasm`, `codec` and
  `transcode`. It is set in the root manifest only (MANI-016, as for every
  `[backend.<name>]` key).
- **Scope:** read for a codegen plugin only. An in-tree emit's support is
  decided by `Emit::accepts_nested_members`, so the key has no effect on it. The
  same table name can serve both, as `[backend.rust]` does for `--emit rust` and
  `--plugin rust`.
- **Not sent to the plugin.** The host does not add it to `options`: the nested
  slot in the model is what the plugin reads, and the reference plugins refuse
  an option key they do not know.
- **Who sets it.** The project sets it, on the word of the plugin's
  documentation. A plugin author documents whether the plugin reads
  `InteractionSlot.nested`.

## 4. The build

- `Emit::accepts_nested_members` returns `true` for `Emit::CodegenRequest`. It
  stays `false` for `typescript`, `proto`, `flatbuffers`, `podbuf` and
  `deployment`.
- For plugins, RIDL-167 is raised for the first plugin, in command-line order,
  whose table does not set `nested-members = true`. A plugin whose table sets it
  receives the request with its nested slots.
- RIDL-168 stays bound to `--emit rust`. A plugin that cannot generate a part of
  a nested member answers with an error diagnostic of its own.
- The message for a plugin (the catalogue title of RIDL-167 does not change):

  > nested interface members are not sent to codegen plugin `ridlc-gen-kotlin`:
  > `Screen.slots` nests `cluster.Widget`, and `[backend.kotlin]` does not set
  > `nested-members = true`, so this build wrote nothing — set the key if the
  > plugin reads nested slots (`InteractionSlot.nested`), or remove the member
  > (driftsys/ridl#1512)

  The message for an in-tree emit stays as it is.

## 5. The protocol version

`schema` stays `ridl.codegen.v1`. The IR specification §6 makes a new `oneof`
member, and a new message reached only through a new field, additive: a reader
built before the change sees the `oneof` unset. §7 reserves a new package
(`ridl.codegen.v2`) for a breaking change. This change adds no field, and the
fields it sends were added under §6 by ADR-0038 decision 2. The capability also
protects a strict reader: a plugin built against an older schema that rejects an
unknown JSON key (§3) is not sent a nested slot unless the project says it reads
one.

## 6. The frozen surfaces

- `codegen-protocol`: no line changes. The `NestedSlot` lines are already in the
  committed dump and are added lines against the baseline, so they pass.
- `manifest`: one added line,
  `backend.*.nested-members boolean (codegen
  plugins only)`. Additive: no line
  of the baseline dump is removed.
- `diagnostics`, `cli`, `generated-crate`, `runtime-crates`: no change. RIDL-167
  keeps its code and severity, and no flag is added.

## 7. The reference plugins

- **`ridlc-gen-model`** reads nested slots: it writes the model back unchanged.
  The `nested-face` corpus manifest gains `[backend.model]` with
  `nested-members = true`, and the parity test compares that entry like every
  other.
- **`ridlc-gen-rust`** reads nested slots through the same `Backend` as
  `--emit rust`. The corpus's `[backend.rust]` gains `nested-members = true`,
  and the parity test compares the `nested-face` entry byte for byte. Because
  RIDL-168 is host-side and bound to `--emit rust`, the plugin answers an error
  diagnostic for a nested target member with `streamed` set, with the reason
  RIDL-168 gives and driftsys/ridl#1516. The other RIDL-168 case, a nested
  interface that the Rust emitter skips, needs the IR of the whole scope, which
  a plugin does not have. The plugin is test-only, so this is recorded as a
  known limit in the design notes.
- Both parity tests keep one refusal case: the same corpus copied without the
  key is refused with RIDL-167 and writes nothing.

## 8. Documents

ADR-0038 owns this decision: its decisions 1 and 10 list the codegen request and
the plugins as refused, and AGENTS.md sends a change to "the emits that accept
it" and RIDL-167 to it. ADR-0020 is not amended, because the request's schema
does not change.

- ADR-0038: a dated amendment to the Status, decisions 1, 2 and 10, and the
  Documents amended table.
- `docs/decisions/README.md`: the ADR-0038 entry.
- ridl reference §14.1 and §16.4: the emits that accept a nested member and the
  RIDL-167 row.
- Family overview: the MANI-015 row and the decision ledger rows of ADR-0038.
- Book: `codegen-plugins.md` ("Running a plugin", a "Nested members" section
  under "What the request carries", "What is not available yet"),
  `nested-members.md` ("What is generated") and `cli-reference.md` (the key).
- Design: `codegen-plugins.md` §2 (the options paragraph), §5 (the reference
  plugins, the known limit) and a nested-members subsection.
- `crates/ridl-core/src/diag.rs`: the RIDL-167 doc comment.

## Alternatives considered

- **A protocol major version (`ridl.codegen.v2`).** Rejected: §7 reserves a new
  package for a breaking change, and this change breaks nothing for a reader
  that is not sent the fields. A new package would make every plugin move to a
  new schema for a feature most of them do not use.
- **Always send the fields, with no capability.** Rejected: a plugin that does
  not read `InteractionSlot.nested` either rejects the request (a strict JSON
  reader) or sees a slot with no occupant and generates an interface without its
  nested member, with no diagnostic. The refusal is what stops that silent loss.
- **A capability that the plugin itself declares** (a response field, or a probe
  run before the request). Rejected for now: a response field arrives after the
  plugin has read the request, so an old strict plugin fails with a parse error
  rather than RIDL-167; a probe adds a second process run and a second document
  to the protocol, against ADR-0020 decision 9's one document in, one out.
- **Add `NestedInstanceSlot.index`** to mirror `nested_in.index`. Rejected: the
  index is the position in `instances` when `count` is present, so the field
  would repeat a fact the request already states.

## Open question for the owner

The owner's decision says the plugin declares support "in its manifest". A
plugin has no manifest today, so this design reads it as the plugin's
`[backend.<language>]` table in the project's root manifest. If the intent was a
file that the plugin ships, that is a new protocol artifact and a larger design.

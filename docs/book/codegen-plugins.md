# Writing a codegen plugin

A codegen plugin is a backend that is an executable rather than a part of
`ridl`. `ridl build` runs it once per package, writes one request to its
standard input, reads one response from its standard output, and writes the
files the response carries. A plugin can be written in any language that reads
and writes JSON.

This chapter is a guide. Each fact it summarizes is owned by another record, and
the chapter links to that record:

- [`docs/design/codegen-plugins.md`][design] — the plugin system as built: the
  contract, the process host, the reference plugins and the deployment section.
- [IR — encodings and stability](reference/ir.md) — the IR specification: the
  canonical encoding, the nesting bound, the compatibility rule and versioning.
- [ADR-0020][adr-0020] decisions 8 to 12 — the binding choices behind the plugin
  system.
- [CLI reference](cli-reference.md#ridl-build) — every flag of `ridl build`.

## Reading order

Read these in order before you write a plugin:

1. [The IR specification](reference/ir.md) §7 and §8: read `schema` first, parse
   leniently, and use a file `ridlc` wrote as a fixture.
2. [`plugin.proto`][plugin-proto]: the request and the response.
3. [`model.proto`][model-proto]: what the model carries, message by message.
4. [`deployment.proto`][deployment-proto]: the deployment section, if your
   plugin lays out memory for a deployment.
5. [`crates/ridlc-gen-model/src/main.rs`][gen-model]: a complete plugin.
6. The [`ridl build`](cli-reference.md#ridl-build) section of the CLI reference:
   how the plugin is found and what `ridl` does with the response.

## Running a plugin

A plugin for the language `kotlin` is an executable named `ridlc-gen-kotlin`.
`ridl build` runs it when you pass `--plugin`:

- `--plugin kotlin` looks for `ridlc-gen-kotlin` on `PATH`, in `PATH` order. On
  Windows, `ridlc-gen-kotlin.exe` is also tried.
- `--plugin kotlin=/opt/gen/bin/kt-gen` runs the executable at that path and
  skips the lookup. Messages still name the plugin `ridlc-gen-kotlin`.
- A plugin that reads nested interface members is declared in the root manifest
  with `nested-members = true` in `[backend.kotlin]`; see
  [Nested members](#nested-members).

The flag repeats, once per plugin, and is the same on `ridlc build`. A plugin
runs beside the `--emit` targets, and `--emit` defaults to `rust`, so a build
with `--plugin` and no `--emit` also writes the Rust files. The plugin runs once
per package that the code emits are written for, `ridl.std` included when a
package uses it. `--plugin-timeout <SECONDS>` sets how long one run may take
before `ridl` kills it; the default is 60 seconds.

The plugin's standard error is passed through to the terminal. The error cases
and their exit codes:

| Case                                                                                                | Exit                                                    |
| --------------------------------------------------------------------------------------------------- | ------------------------------------------------------- |
| a `--plugin` value that does not parse, such as `=/x` or `a/b`                                      | 2, before anything is compiled                          |
| no `PATH` directory holds the executable                                                            | 1, and the build writes no file                         |
| the executable cannot be started, exits non-zero, or is still running at the timeout                | 1                                                       |
| standard output is not a `CodegenResponse`                                                          | 1                                                       |
| a file path in the response breaks the path rule: it is absolute, or holds `..` or `\`, for example | 1, and no file of that response is written              |
| the response carries an error-severity diagnostic                                                   | 1, and no file of that response is written              |
| `--deployment NAME` names no deployment the system declares                                         | 2, unless the build already has an error, which exits 1 |

A plugin's failure exits 1, not 2, because the build completed and the failure
is one of its findings ([ADR-0010][adr-0010] decision 1). The messages of each
case are listed in [the design record, §4][design-host].

## The protocol

There is no framing and no binary form. The request is one JSON document on the
plugin's standard input; the plugin reads until the end of input. The response
is one JSON document on its standard output. Both are canonical protobuf JSON,
pretty-printed: keys are the proto3 JSON names, so the field `artifact_base` is
the key `artifactBase`; enum values are written by name; 64-bit integers are
decimal strings; and `bytes` fields are base64.

**A plugin never writes files.** It returns each file in the response as a
`path`, relative to `--out-dir`, and a `text` or `binary` content, and `ridl`
writes it. So `--out-dir` means the same for a plugin as for the `rust` emit.

**The nesting depth.** A request can nest deeply, because a type can nest. The
IR specification §4 and §8 state how many JSON levels a reader must accept: at
least 516, and 1,000 is recommended. Some JSON libraries stop below that by
default, `serde_json` at 128 for example, and need one configuration step.

**The response is read strictly.** This toolchain's reader rejects a key the
schema does not have, so a plugin must not add fields of its own to the
response. A diagnostic is a `severity` and a `message`; there is no source span.
An unset severity counts as an error.

## The schemas

The schema of the request and the response is the protobuf package
`ridl.codegen.v1`, in three files in
[`crates/ridl-ir/proto/ridl/codegen/v1/`][proto-dir]:

- `plugin.proto` — `CodegenRequest`, `CodegenResponse`, `GeneratedFile`,
  `Diagnostic`, `BackendOption`;
- `model.proto` — the lowered model;
- `deployment.proto` — the deployment section.

`plugin.proto` imports the other two. The repository publishes no schema package
of its own. Today an author copies the files from the release tag the plugin is
tested against, as [driftsys/ridlc-gen-kotlin][kotlin] does: it keeps the files
unchanged and runs a check that fails when they differ from the pinned tag. Copy
every file that the tag's `plugin.proto` imports: where the tag holds
`deployment.proto`, that is all three files, and a `plugin.proto` that imports
`deployment.proto` does not compile without it. An older tag holds only
`plugin.proto` and `model.proto`.

## Compatibility

The rules are the IR specification's §6 to §8. In short:

- **Additive changes are made in place.** A new field, a new enum value or a new
  `oneof` member can appear in `ridl.codegen.v1` at any release. A plugin whose
  request reader is built on an older `ridl-ir` still rejects a request that
  carries a new enum value, so that plugin must be rebuilt against the `ridl-ir`
  that adds the value. Any other change — a removal, a rename, a renumbering, a
  change of type or of meaning — is a new package, `ridl.codegen.v2`, compiled
  beside the old one.
- **A plugin reads the request leniently.** It ignores keys it does not know, so
  a request from a newer `ridl` still reads.
  `ridl_ir::codegen::request_from_json` does this at every nesting level of the
  request, from `ridl-ir` 0.6.0 on. It still rejects an unknown enum name,
  because that changes the meaning of a known field, so a new enum value is a
  change an older plugin reports as an error. A Rust plugin built against an
  earlier `ridl-ir` rejects a request that carries a key that release does not
  know, and must be rebuilt once.
- **A plugin refuses an unknown `schema`.** `schema` is the first field of the
  request. A plugin that does not know its value answers with an error
  diagnostic naming both values. A plugin never refuses on `toolchain`, which
  only says which version of `ridl` wrote the request.
- **The toolchain reads the response strictly**, as the protocol section says.

## What the request carries

`ridl build --emit codegen-request` writes the whole request for each package to
`<base>.codegen-request.json`, so a plugin author can read what their plugin
would receive without running it. The emit takes its options from a
`[backend.codegen-request]` table, which is how a request carrying an option is
written. Every excerpt in this chapter was read from that artifact, built from
`examples/cabin` and called `request.json` below.

These values are the top-level fields of the request `ridl build` sends for
`examples/cabin`, with `model` and `deployment` left out of the excerpt.
`toolchain` is the version of `ridl` that wrote the request, so it changes with
each release; the excerpt shows it as `<version>`:

```sh
jq '{schema, toolchain, options, artifactBase, generatedMarker, header}' request.json
```

```json
{
  "schema": "ridl.codegen.v1",
  "toolchain": "<version>",
  "options": [],
  "artifactBase": "veh.cabin",
  "generatedMarker": "@generated by ridl from package veh.cabin. Do not edit.",
  "header": ""
}
```

- **`model`** is the lowered model of one package: its declarations, with type
  references resolved and names in every case the name transform defines
  ([ADR-0016][adr-0016]), its interfaces and their members, its services, and
  its catalog. It is the same JSON value that `ridl build --emit codegen-model`
  writes to `<base>.codegen.json`, one indentation level deeper, so that file is
  a fixture for a plugin's tests.
- **`options`** is a list of `{key, value}` pairs sorted by key, from the root
  manifest's `[backend.<language>]` table (the
  [CLI reference](cli-reference.md#ridl-build) describes the table). It holds an
  `encodings` option, the names joined by `,` in manifest order, when the table
  names an encoding, and a `codec`, `transcode` or `wasm` option when the table
  turns that key on. The `rust` plugin also receives a `wasm` option, with the
  value `implied`, when the `codec` key of a table implies it and the `rust`
  table writes no `wasm` key. The list is empty when none of these applies. No
  flag sets an option. The key `nested-members` of the table is not an option:
  the host reads it and does not send it.
- **`artifactBase`** is the name `ridl` gives this package's files: the package
  name, or the file stem in single-file mode. A plugin that lays its output out
  another way can ignore it.
- **`generatedMarker`** is the line that marks a generated file as generated,
  without a comment token. The host composes it. See
  [the marker](#the-marker-and-the-header) below.
- **`header`** is the project's file header from `[codegen] header-file`,
  without a comment token, or an empty string when the project sets none. Both
  keys are always present in the JSON, so an empty header is `"header": ""`.
- **`deployment`** is the deployment section, described below. It is absent when
  the build selects no deployment.

### The marker and the header

A plugin is recommended, not required, to write `generatedMarker` as the first
line of each file it writes that can hold a comment, as a comment in that file's
syntax, and then `header`, one comment line per header line, then one blank
line. The marker comes first because `rustfmt` looks for `@generated` only in
the first 5 lines of a file. A plugin that writes in Rust can call
`ridl_ir::codegen::comment_preamble(marker, header, "//")`, which returns that
block; a plugin in another language writes the same layout, with an empty header
line as the bare comment token and no trailing space. A file that cannot hold a
comment, such as JSON, carries neither. Where the key comes from, and how a
project sets the header, is in the [CLI reference](cli-reference.md#ridl-build).

### The documentation fields

Every message of the model that carries a `doc` carries four more fields beside
it: `Declaration`, `Field`, `EnumValue`, `Arm`, `Interface`, `Interaction`,
`Service` and `Param`. A plugin that writes doc comments reads them there:

- **`links`** — the resolved links of `doc`, in source order. Each is a
  `DocLink`: `text` is the link text as written, `offset` and `len` are the
  link's byte position in `doc`, and `target` is the item it names. Replace the
  `len` bytes at each `offset` with the plugin's link syntax, from the last link
  to the first, so that each earlier offset stays valid.
- **`see`** — the `@see` targets, in source order, as `DocLink`s whose `offset`
  and `len` are 0.
- **`since`** — the `@since` versions, in source order.
- **`rules`** — the rules of the item. A `Rule` has a `text`, the line the
  editor's hover shows for it, and a `kind`, a `oneof` of the structured fields:
  `range`, `step`, `unit`, `length`, `pattern`, `collection_bound`, `timing`,
  `response_bound`, `errors` or `contract` (a `require` or an `ensure` clause).
  `rules` is filled on a `Declaration`, an `Interaction`, a `Field` and a
  `Param`, and is empty on the other carriers. Each `matches` clause contributes
  one `Rule.pattern` with the author's literal, including its delimiters.

`Constraint.matches` holds one entry per clause, in source order. Its `pattern`
is the normalised pattern: no delimiters or delimiter escapes, and each dot
outside a class written `[^\n\r]`. A backend wraps it for whole-value matching
as specified in
[typl §2.7](../specification/typl-language-reference.md#27-regex-literals). The
deprecated `Constraint.pattern` holds `^(?:P)$` for the first clause only, with
`P` the normalised pattern; the deprecated `pattern_const` also describes only
the first clause. When reading a request from 0.20 with an empty `matches` list,
a present deprecated pattern is one clause with its old search meaning.

`DocLink.target` is a qualified name, `pkg.Name` with an optional `.member`, not
a spelling in any target language. A plugin maps it to its own path with its own
name transform ([ADR-0016][adr-0016]). The in-tree backends write a target that
has no item in their output as a code span of the qualified name, so that the
output holds no link that does not resolve.

A new kind of rule is a new `oneof` member, which is an additive change. A
plugin renders `Rule.text` for a `kind` it does not know, so its docs stay
complete: `ridl_ir::codegen::request_from_json` drops a member it does not know
and keeps `text`. `Param` carries the parameter's own `doc` as well. How the
in-tree backends render these fields is in
[Documentation in the generated code](generated-code.md#documentation-in-the-generated-code).

### The deployment section

The deployment section holds the facts of one deployment of the workspace's
system that a plugin needs to lay out memory: the regions, one per catalog, with
each catalog's hash and interfaces; the instances; one channel per member and
producer instance, with its consumer links; and the transport bindings. Every
request of one build carries the same section.
[The design record, §7][design-deployment], states what each part holds, its
order, and the rules behind each value.

`--deployment NAME` selects the deployment. Without the flag, the request
carries the deployment when the system declares exactly one, and none when it
declares several or the workspace has no system. The
[CLI reference](cli-reference.md#ridl-build) states every case.

Each consumer link states its crossing and the encoding that follows from the
crossing: FlatBuffers on the same machine, proto3 to a different machine or
off-board. One consumer link of the `warning` event in `examples/cabin`:

```sh
jq '.deployment.channels[1].consumers[0]' request.json
```

```json
{
  "component": "veh.cabin.Panel",
  "instance": "Unit",
  "machine": "Hpc",
  "crossing": "CROSSING_SAME_MACHINE",
  "encoding": "ENCODING_FLATBUFFERS",
  "depth": {
    "value": 10,
    "source": "VALUE_SOURCE_DERIVED"
  },
  "slotsSource": "VALUE_SOURCE_UNSPECIFIED",
  "budgetSource": "VALUE_SOURCE_UNSPECIFIED"
}
```

**Where a sizing value comes from.** An event's `depth`, and a command's or a
query's `slots` and `budget`, each come with a source, written in the JSON as
`VALUE_SOURCE_<NAME>`:

| Source        | Meaning                                                                                                                             |
| ------------- | ----------------------------------------------------------------------------------------------------------------------------------- |
| `DERIVED`     | computed by the toolchain: an event's depth is `ceil(max / min)` over its resolved timing                                           |
| `DECLARED`    | written in the rsdl source, on the placement line of the consuming instance or on the deployment                                    |
| `DEFAULT`     | no value was declared and the toolchain applied its default: 16 slots for a command or a query                                      |
| `UNDERIVABLE` | no value was declared and none can be derived, so the value is absent; for a depth, for example, when the timing has only one bound |

A source of `UNSPECIFIED` comes with an absent value: a field the member's kind
does not use, such as `slots` on an event link, or a `budget` that nothing
declares. [The design record, §7][design-deployment], lists every case in which
a depth is underivable. The [rsdl reference](reference/rsdl.md) §5 states the
sizing keys, and [Describing a system](rsdl.md) shows them in use.

### Sizes

The model states the maximum encoded size of every payload, of every command and
query request, and of every query reply, once per wire encoding: proto3,
FlatBuffers and podbuf. Each is bounded with a byte count, unbounded with a
cause (for FlatBuffers only), or absent with a cause. The model also sums them:
`Interaction.reservation` is the memory a call table reserves for one member,
and `Interface.table_budget` (the key `tableBudget`) is the memory for the whole
interface, each as a byte count or as `unsized`, naming the first payload or
member that has no bounded size. Each `Declaration` carries two more sizes.
`proto3` is the proto3 size state of the declaration's root message — its own
message for a struct or a union, its `<Name>Box` message for a named scalar, an
enum and an enum set. `podbuf` is the podbuf size state of the declaration as a
payload root, the bound `ridl_ir::projection::podbuf::max_size` computes. A
constant has neither. A codec reads them as the declaration's largest encoded
size, as the Rust backend does.

Each `Interaction` also carries `limit`: the payload limit in bytes that a
`[limits]` entry of the manifest gives the member (its `[limits.interaction]`
entry, else the entry of its kind in `[limits.kind]`, else `default` clamped to
the default ceiling of its kind), copied from the catalog. It is absent when no
entry applies, and the member then has the default ceiling of its kind (3,840
bytes for a `signal` and an `event`, 16,128 for a `command` and a `query`,
65,280 for a `fixed`). A plugin that emits a member table, as the TypeScript
backend's codec module does, reads the limit there, so that a consumer gets
every limit from the catalog.

A member whose `Interaction.streams` is not empty has a request of its
non-stream parameters only, and a plugin must not emit it as a plain call. The
Rust backend carries named-element, byte and text reply streams, commands with
one parameter stream, and queries with one parameter stream and a plain or
named-element streamed reply. Its client needs `StreamCaller`; its `serve` needs
`StreamHandler`. Providers use `Source` for named-element replies, `ByteSource`
for byte or text replies, `Consumer` for named-element parameters, and
`ByteConsumer` for byte or text parameters. A duplex provider implements both
its consumer trait and `Source`. Calls with two or more parameter streams remain
outside the face (driftsys/ridl#1224). The TypeScript codec module emits methods
of the interface's client class and stream table entries for reply streams and
commands or queries with exactly one parameter stream, including duplex. It
explicitly omits multiple parameter streams, inline fallible upload replies
without a codec and payload roots without a finite FlatBuffers bound. Existing
internal and foreign composite payload refusals remain; a stream is still
refused as an ordinary typl value.
[The codec table record](../design/ts-codec-table.md#stream-functions) owns the
generated signatures and metadata. This is a change for a plugin written against
an earlier model: a member with a stream parameter then had neither `request`
nor `request_tuple`, so a plugin that does not read `Interaction.streams`
emitted no call for it, and now sees what looks like a plain call; a query whose
reply alone is a stream had its `request` then as now. Such a plugin skips every
member whose `Interaction.streams` is not empty. A streamed reply adds nothing
to the member's reservation, so a query that replies with a stream reserves its
request alone.

**A plugin reads these sizes; it does not compute them.** The sizes of the
`warning` event's payload in `examples/cabin`, and its reservation:

```sh
jq '.model.interfaces[0].slots[1].interaction.event.payload.sizes' request.json
```

```json
{
  "proto3": {
    "bounded": 8
  },
  "flatbuffers": {
    "bounded": 60
  },
  "podbuf": {
    "bounded": 16
  }
}
```

```sh
jq '.model.interfaces[0].slots[1].interaction.reservation' request.json
```

```json
{
  "proto3": {
    "bytes": "8"
  },
  "flatbuffers": {
    "bytes": "60"
  },
  "podbuf": {
    "bytes": "16"
  }
}
```

A reservation is a 64-bit integer, so its byte count is a string. The rules
behind each state and each sum are in
[the catalog descriptor record, "The size states"][size-states]. A plugin that
sizes a socket message adds the frame header and the envelope of the transport
binding to the payload bound; the deployment section's `bindings` list carries
those values: the `websocket` row of
[the frame specification §11.1](reference/frame.md#111-websocket), a data-plane
frame header of at most 20 bytes and an envelope of 16 bytes. A test of
`ridl-transport-ws` checks that row against the frames its codec writes.

### The podbuf layout

`Model.podbuf` holds the layout of every podbuf head of the package, so that a
plugin that writes podbuf code never computes the layout law. Each head lists
its fields with the offset, the size, the alignment and the form of each, the
flag bit of an optional field, and the unused byte runs. A form says what the
bytes are: an integer, a float, an enum, an inline head (an index into
`podbuf.heads`), an exact-length array, or a descriptor to the tail with the
element type, the stride and the bounds. A union head lists the head of each
arm. A struct, union or tuple that cannot be laid out is listed in
`podbuf.refused` with its cause, and no head is written for it.
[The codegen plugin record, "The podbuf projection"][podbuf-projection] gives
the order of the heads and the meaning of each field.

### The proto3 layout

`Model.proto3` carries the proto3 messages and refusals of the package,
including root boxes and induced tuples. Each message lists the field numbers,
wire forms and sources; an array also states whether it is packed. The Rust
codec and plugins read the layout and refusal diagnostics directly. A name
collision that makes the `.proto` invalid is not among these refusals; the
in-tree Rust backend checks it apart. Each wire also carries `default_is_legal`;
[the per-kind rules][proto3-projection] define when its proto3 default is legal.
[The codegen plugin record, "The proto3 projection"][proto3-projection] defines
the order, names, sources, wires, refusals and relation to size states.
[The proto3 codec record][proto3-codec] describes the derivations specific to
Rust and the checks against the schema emitter.

## The catalog hash

The model's `catalog` holds the unit name, in the field `package`, and the
catalog hash, a 32-byte SHA-256 over the interfaces of every source package of
the unit and every declaration they reach ([ADR-0014][adr-0014] decision 15).
The field keeps its name `package` for the generated accessors of every plugin;
its value is the unit's name, which is `CatalogRef.name`. In the JSON, the hash
is base64. Each region of the deployment section carries the same hash for its
catalog. Each entry of `interfaces` has an interface hash, `hash`, which also
covers the interfaces it nests and the types they reach, and a `compatible` list
of earlier interface hashes
([the interface histories](evolving-an-interface.md#the-interface-histories)).
The generated Rust code carries the interface hash and does not check it: a
runtime can compare it when it opens a port for one interface, as the loopback
node does. [ADR-0014][adr-0014] decision 15 states what the hash covers and its
known gaps.

Embed the name and the catalog hash in the generated code, and check them when
the generated code binds to a port. The Rust face does this: each generated
interface carries its catalog's name and hash, and binding to a port whose
catalog differs panics with a message that names both catalogs
([ADR-0023][adr-0023] decision 8; [the face's catalog check][face-check]). Code
generated from one contract then refuses a port of another contract when it
binds, instead of exchanging bytes that one side reads wrongly.

**A provisional interface number.** An interface that has no entry in its unit's
`interfaces.lock` has a provisional number, and the model marks it
`provisional`. A provisional number can change: adding an interface before it in
the source can move it, and recording it with
[`ridl lock`](cli-reference.md#ridl-lock) changes the catalog hash, because the
hash covers each interface's number and its `provisional` flag. A provisional
number is fine during development. Never rely on it across parties that are
built separately; run `ridl lock` and commit `interfaces.lock` first.
[`ridl diff`](cli-reference.md#ridl-diff) reports the number that `ridl lock`
freezes as `interface_frozen`, and a provisional number that moves as
`interface_number_changed`.

## The catalog descriptor

`ridl build --emit catalog` writes `<unit>.catalog.binfb`, a FlatBuffers file of
a unit's interfaces, their members, their payload size bounds and the catalog
hash. The unit is the set of source packages that one `ridl.toml` declares, and
the hash is computed over that unit. One file is written per unit that declares
an interface or a service with an inline body; a unit that declares only types
writes none. It is for a run-time engine that is not compiled against the unit
and reads the file when a party attaches; no such engine is in this repository.
[`ridl describe`](cli-reference.md#ridl-describe) prints it as JSON.

A plugin does not read the catalog descriptor: the model carries the same facts.
The chapter [The catalog descriptor](catalog-descriptor.md) describes the file
for its readers, and the [catalog descriptor record][catalog] gives its
byte-level details.

The deployment descriptor, a file per deployment, carries the deployment's facts
to a runtime ([deployment descriptor record][deployment]). The request's
deployment section carries the same deployment's facts to a plugin at build
time; the descriptor leaves out the sizing values that the section holds.

### Nested members

An interface can hold a member that names another interface
([Nested interface members](nested-members.md)). `ridl build` writes such a unit
to a plugin only when the root manifest's `[backend.<language>]` table for that
plugin sets `nested-members = true`, a boolean that defaults to `false`. The
project sets it when the plugin's documentation says that the plugin reads
`InteractionSlot.nested`. Without the key, the build raises RIDL-167, writes
nothing and runs no plugin, so a plugin that does not read the member is never
sent a request that has a slot it does not know. The
[CLI reference](cli-reference.md#ridl-build) states the rules of the key in
full.

The request has no new field and its `schema` stays `ridl.codegen.v1`. The
member is an `InteractionSlot` whose `nested` field is set, and the `model` of
the request is the value that `--emit codegen-model` writes. The fields of an
instance row of the catalog descriptor come from these places. The last two are
in the request only when the package of the request declares the nested
interface:

| Catalog instance row | Request field                                                                                                                                                                                          |
| -------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `name`               | `NestedInstanceSlot.catalog_name`                                                                                                                                                                      |
| `number`             | `NestedInstanceSlot.number`                                                                                                                                                                            |
| `provisional`        | `NestedInstanceSlot.provisional`                                                                                                                                                                       |
| `nested_in.outer`    | `Interface.number` of the interface whose slot holds the `NestedSlot`                                                                                                                                  |
| `nested_in.member`   | `NestedSlot.name`                                                                                                                                                                                      |
| `nested_in.index`    | the position in `NestedSlot.instances`, when `NestedSlot.count` is present; absent otherwise                                                                                                           |
| `members`            | the slots of the nested interface, which `NestedTarget.reference` names; `NestedTarget.members` has the ordinal, kind and `streamed` flag of each, and `streams` for a member with two or more streams |
| `reserved_ordinals`  | the retired slots of the nested interface                                                                                                                                                              |

`NestedInstanceSlot.key` is the lock key of the instance below its outer
interface and has no catalog field.

A request holds the model of one package. When another package declares the
nested interface, the request does not hold that interface: the plugin has
`NestedTarget.package`, `NestedTarget.name` and the ordinal, kind, `streamed`
flag and `streams` of each live member, and not the members in full or the
retired ordinals. Those are in the request that the host sends for the package
that declares the interface.

`NestedTargetMember.streams` is set for a member with two or more streams only:
`reply` is the form of the reply stream, absent when the reply is not a stream,
and `params` holds the form of each stream parameter in declaration order. A
member with one stream has `streamed` set and no `streams`.

The deployment section is unchanged: a `Region` lists the outer interface and no
instance, so a plugin finds the instance numbers of that interface in its nested
slot.

A plugin that cannot generate a part of a nested member must answer with an
error diagnostic of its own. RIDL-168 is raised for `--emit rust` and
`--emit typescript`, and not for a plugin.

## What is not available yet

- **`podbuf` on a consumer link.** Every payload has a `podbuf` size state and
  the model carries the podbuf layout (see "The podbuf layout" above), but no
  consumer link carries `ENCODING_PODBUF`: no rsdl fact selects it.
- **Members whose depth or size cannot be derived.** An event's depth is absent
  with the source `UNDERIVABLE` when its timing gives no bound. The build warns
  with RSDL-806 when a consumer link consumes such an event with no declared
  `depth` (see [Lints](lints.md)); it does not warn when no link consumes the
  event ([driftsys/ridl#735][i735]). A stream has no size of its own, and a
  streamed reply adds nothing to its member's reservation. A request of zero or
  of several parameters, and an inline `T | E` reply have no size in any
  encoding, so the reservation of such a member is `unsized`. No single issue
  tracks these cases; each is recorded in
  [the design record, §7][design-deployment], and in
  [the catalog descriptor record][size-states].

## Examples

- [`crates/ridlc-gen-model/src/main.rs`][gen-model] is a complete plugin in one
  file of under 80 lines, its module comment included. It reads the request,
  refuses an unknown `schema`, writes the model back as one file, and writes the
  response.
- [`crates/ridlc/tests/layout.rs`][layout] holds a test plugin that reads the
  deployment section. It computes the byte layout of each region of the
  `examples/cabin` deployment and the maximum size of each message that crosses
  a socket, from the request alone. Its module comment states the layout rule,
  which belongs to the test and not to the toolchain. It runs in process,
  through the same `Backend` trait the in-tree backends implement.
- [driftsys/ridlc-gen-kotlin][kotlin] is a plugin outside this repository,
  written in Kotlin. It runs through `ridl build --plugin kotlin` and generates
  Kotlin value objects, codecs and faces from the model.

[design]: https://github.com/driftsys/ridl/blob/main/docs/design/codegen-plugins.md
[design-host]: https://github.com/driftsys/ridl/blob/main/docs/design/codegen-plugins.md#4-the-process-host
[design-deployment]: https://github.com/driftsys/ridl/blob/main/docs/design/codegen-plugins.md#7-the-deployment-section
[podbuf-projection]: https://github.com/driftsys/ridl/blob/main/docs/design/codegen-plugins.md#the-podbuf-projection
[catalog]: https://github.com/driftsys/ridl/blob/main/docs/design/catalog-descriptor.md
[size-states]: https://github.com/driftsys/ridl/blob/main/docs/design/catalog-descriptor.md#the-size-states
[deployment]: https://github.com/driftsys/ridl/blob/main/docs/design/deployment-descriptor.md
[face-check]: https://github.com/driftsys/ridl/blob/main/docs/design/interaction-face.md#the-catalog-check
[adr-0010]: https://github.com/driftsys/ridl/blob/main/docs/decisions/ADR-0010-cli-conventions.md
[adr-0014]: https://github.com/driftsys/ridl/blob/main/docs/decisions/ADR-0014-ir-encodings.md
[adr-0016]: https://github.com/driftsys/ridl/blob/main/docs/decisions/ADR-0016-schema-projection-and-the-name-transform.md
[adr-0020]: https://github.com/driftsys/ridl/blob/main/docs/decisions/ADR-0020-third-encoding-runtime-layering-and-plugin-system.md
[adr-0023]: https://github.com/driftsys/ridl/blob/main/docs/decisions/ADR-0023-interaction-face-generation.md
[proto-dir]: https://github.com/driftsys/ridl/tree/main/crates/ridl-ir/proto/ridl/codegen/v1
[plugin-proto]: https://github.com/driftsys/ridl/blob/main/crates/ridl-ir/proto/ridl/codegen/v1/plugin.proto
[model-proto]: https://github.com/driftsys/ridl/blob/main/crates/ridl-ir/proto/ridl/codegen/v1/model.proto
[deployment-proto]: https://github.com/driftsys/ridl/blob/main/crates/ridl-ir/proto/ridl/codegen/v1/deployment.proto
[gen-model]: https://github.com/driftsys/ridl/blob/main/crates/ridlc-gen-model/src/main.rs
[layout]: https://github.com/driftsys/ridl/blob/main/crates/ridlc/tests/layout.rs
[kotlin]: https://github.com/driftsys/ridlc-gen-kotlin
[i735]: https://github.com/driftsys/ridl/issues/735
[proto3-projection]: https://github.com/driftsys/ridl/blob/main/docs/design/codegen-plugins.md#the-proto3-projection
[proto3-codec]: https://github.com/driftsys/ridl/blob/main/docs/design/proto3-codec.md#the-wire-mapping

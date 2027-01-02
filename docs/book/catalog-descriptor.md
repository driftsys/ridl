# The catalog descriptor

The catalog descriptor is a small binary file, one per unit, that lists what a
runtime needs to route and check the traffic of that unit's interfaces: the
interface numbers, the members and their ordinals, the maximum encoded size of
each payload, the timing bounds, and the retired interfaces. A program reads it
without the compiler and without decoding the IR. A unit is one `ridl.toml` with
a `[package]` table and every source package in its directory tree; the unit's
name is the manifest's `name`, which is also the name of its root source package
([the design record][design]).

## What it is for

A process that carries interactions between other processes — a gateway, a
broker, a bridge between two transports, or the engine of a runtime — does not
link the generated crate of every unit it carries. It still has to answer
questions such as:

- Which interface does the number in this frame name, and is that interface
  retired?
- Is this member a signal, an event, a command or a query, and which payload
  does it carry?
- What is the largest payload this member can send, so that a buffer can be
  sized in advance, and so that a larger payload can be refused? The size counts
  the payload alone, without the envelope and the framing a transport adds.
- What timing bound does this member declare?
- Do both peers speak the same version of the unit?

The catalog descriptor answers each of these from one file per unit, read at
startup.

**What is built.** The compiler writes the descriptor, the `ridl-descriptor`
crate reads and verifies it, and `ridl describe` prints it. No gateway, broker
or engine that reads it exists in this repository yet; those are the consumers
it is designed for. The generated Rust face does not read the file either: it
carries the catalog name and hash it needs as constants (see
[The catalog and the face](#the-catalog-and-the-face)). Codegen plugins do not
read it; the codegen model carries the same facts (see
[Writing a codegen plugin](codegen-plugins.md)).

## Producing it

`--emit catalog` writes one `<unit>.catalog.binfb` file per unit that declares
at least one interface, or a service with an inline body, in any of its source
packages:

```sh
ridl build examples/cabin --emit catalog --out-dir out
# writes out/veh.cabin.catalog.binfb
```

A unit with no interface gets no file. The flag combines with the others, so one
build can write the Rust crate and the descriptor together. The other emit
targets stay one file per source package; only the catalog is per unit.

## Reading it

`ridl describe` verifies a descriptor and prints it as JSON:

```sh
ridl describe out/veh.cabin.catalog.binfb
```

The top of the output for `examples/cabin`, with the 32 bytes of each hash left
out. `toolchain` is the version of `ridl` that wrote the file, so it changes
with each release; the excerpt shows it as `<version>`:

```json
{
  "compatible": [],
  "hash": [ ... ],
  "interfaces": [
    {
      "hash": [ ... ],
      "members": [ ... ],
      "name": "Cabin",
      "number": 1,
      "provisional": true,
      "reserved_ordinals": []
    },
    ...
  ],
  "name": "veh.cabin",
  "retired": [],
  "toolchain": "<version>",
  "version": 1
}
```

The member `average`, a query, as it appears in `members`:

```json
{
  "kind": "Query",
  "limit": null,
  "name": "average",
  "ordinal": 4,
  "payloads": [
    {
      "max_sizes": [
        { "bytes": 46, "cause": "Unspecified", "encoding": "FlatBuffers", "state": "Bounded" }
      ],
      "role": "request",
      "type_name": "Window"
    },
    {
      "max_sizes": [
        { "bytes": 44, "cause": "Unspecified", "encoding": "FlatBuffers", "state": "Bounded" }
      ],
      "role": "response",
      "type_name": "Average"
    }
  ],
  "streams": [],
  "timing": { "max_us": "200000", "min_us": null, "mode": "Range" }
}
```

The keys are in alphabetical order, and an absent timing bound or limit is
`null`. A file that is not a valid descriptor, or that has a schema version this
toolchain does not read, makes `ridl describe` exit with code 2. The
[CLI reference](cli-reference.md#ridl-describe) has the details.

## What it contains

- **The catalog**: the unit `name`; the `hash`, which identifies this version of
  the unit (see below); `toolchain`, the version of `ridl` that wrote the file;
  the schema `version`; the `interfaces`; the `retired` interfaces, each with
  its name and number, so a reader can refuse a peer that still uses one; and
  `compatible`, the hashes of earlier catalogs of the unit that the toolchain
  judged compatible or carried over unchanged with this one (see
  [The compatible catalogs](#the-compatible-catalogs)).
- **Each interface**: its `name`, qualified relative to the unit (`Cabin` for an
  interface of the root source package, `cluster.Speed` for one of the source
  package `cluster` below it); its `number`, which is one space per unit; and
  `provisional`, which is true while the number is not yet recorded in the
  unit's `interfaces.lock`, the one lock file beside the unit's `ridl.toml`.
  `Cabin` above is provisional because `examples/cabin` has no lock file; a
  number becomes permanent when [`ridl lock`](cli-reference.md#ridl-lock)
  records it. `hash` is the hash of this interface, the interfaces it nests and
  the types they reach. A change of any other interface leaves it unchanged,
  once the numbers are recorded: a provisional number can move when an interface
  is added, and the hash moves with it.
  [ADR-0014](../decisions/ADR-0014-ir-encodings.md) decision 15 has the full
  rule. `reserved_ordinals` lists the ordinals that `reserved` tombstones hold.
  The ridl reference,
  [section 11](reference/ridl.md#11-interaction-identity-and-evolution), is the
  rule for the names and the numbers.
- **Each instance of a nested member**: an interface row of its own, named by
  the instance's lock key (`Screen.slots.2`), with its own `number` and
  `provisional` and the members of the nested interface, and a `nested_in` field
  with the outer interface's `number`, the `member` name and, for the indexed
  form, the `index`. An instance row has no `hash`, because the hash of the
  outer interface covers it. Every other row has no `nested_in`. The rows are in
  number order with every other row, and the outer row lists no member for the
  nested member's ordinal;
  [Nested interface members](nested-members.md#what-is-generated) has the rest.
- **Each member**: its `name`, its `ordinal` (its position in the interface
  body), its `kind`, its `payloads`, its `timing` when the member declares one,
  its `limit`, the payload limit in bytes that a `[limits]` entry of the unit's
  `ridl.toml` gives it, absent when no entry applies, and its `streams`, one
  entry per stream of the call. An entry has its `no` (0 for a query's reply
  stream, `k` for the `k`-th stream parameter, counting only the stream
  parameters), its `form` (`Elements`, `Bytes` or `Text`), its `element`, the
  element type's name qualified by its package under `Elements` and `null`
  otherwise, and its `max_sizes`, the element's rows under `Elements` and none
  otherwise. A member with no stream, and every member of a file written before
  the field existed, prints `[]`.
- **Each payload**: its `role` (`value` for a signal or a `fixed`, `occurrence`
  for an event, `request` for a command or a query, `response` for a query's
  reply), its `type_name`, and one `max_sizes` row per encoding. A request
  spells only the parameters that are not streams. A row is `Bounded`, with
  `bytes` the maximum encoded size of the payload, envelope and framing
  excluded; or `Unbounded`, with `bytes` 0 and a `cause` that says why the
  compiler cannot bound it in that encoding. For example, a FlatBuffers row is
  `Unbounded` when the payload's largest encoding would exceed 4 GiB, the most
  that FlatBuffers' 32-bit offsets can address. An encoding with no row has no
  size computed by this toolchain. The response payload of a stream reply
  (`<T>`), a request of zero or of several non-stream parameters, and an inline
  `T | E` reply have no row in any encoding; a stream's element carries its rows
  in the member's `streams` entry. A `podbuf` row is present for a payload with
  a podbuf root, sized by `ridl_ir::projection::podbuf::max_size`, and a proto3
  row is present only for a payload that is a struct, a union, a named scalar,
  an enum or an enum set, the kinds the proto3 schema gives a message of their
  own. A named scalar, an enum and an enum set are sized as their root message
  `<Name>Box`.

The descriptor does not contain type layouts, field lists, constraints other
than the ones that bound a payload's size, contract clauses, or initial values.
A reader that needs a payload's shape reads the schema that the wire backend
emits.

## The compatible catalogs

The `hash` identifies one version of the unit exactly. `compatible` lists, as
32-byte hashes, the earlier versions of the unit that `ridl diff`'s classifier,
scoped to the unit, judged compatible with this one, newest first. When the
current hash is the newest published one, the published list is carried only if
remote evidence meets
[ADR-0031](../decisions/ADR-0031-podbuf-projection-rules.md) decision 13, no
proved podbuf break affects the unit, and no remote struct that the unit holds
inline became another kind of declaration. The current hash is never in it. A
reader built for one of those versions can be accepted by a provider that serves
this one, which is the use the frame specification makes of the list
([section 6.1][attach]). The WebSocket transport checks the whole catalog and
accepts listed hashes when its member table supplies them.

The list comes from the published baseline. `ridl baseline` records, for each
unit with an interface, a `<unit>.catalogs` file beside the snapshots, and
`ridl build` reads it. The list is empty when there is no baseline, when the
unit has no file, and after a change that restarts the chain: a proved podbuf
break, a remote struct held inline that became another kind of declaration, a
change that changes the catalog and breaks any supported encoding, listed in the
manifest or not, or one of two compatible changes that change it, opening a
strict enum or enum set and lowering the count of a nested member. It is also
empty after the hash changes when the baseline does not prove what a name of a
contract clause meant
([resolved contract names](stability.md#resolved-contract-names)). Of a file
without the line `# history rules: 1`, only the first hash is used. The
[CLI reference](cli-reference.md#ridl-baseline) owns the recovery procedure for
affected units, including units that reach another unit's declarations. A file
is used only when its newest hash is the hash recomputed from the snapshots and
context published beside it; a file that does not describe those snapshots, such
as one left behind by a hand-edited baseline, restarts the chain instead. A
breaking change that leaves the catalog hash as it was, such as the removal of a
declaration no interface reaches, keeps the chain only under the same three
conditions as an unchanged hash above. A change in another unit counts for this
unit only when an interface of this unit reaches the changed declaration. A
remote declaration (an `[imports]` package) also counts when any declaration of
this unit uses it, so a podbuf break in one can restart the chain at an
unchanged hash. `ridlc build` reads no baseline and writes an empty list. The
[CLI reference](cli-reference.md#ridl-baseline) states the file format and the
rules.

## The catalog and the face

The catalog hash is a SHA-256 hash over the unit's interfaces, from every source
package of the unit, their numbers, and every declaration they reach, in the
unit or in another one. Doc comments, labels, `deprecated` and the alias of an
import do not change it; any other change to an interface or to a declaration it
uses does, so a change in any source package of the unit that an interface
reaches changes the one hash. A `[limits]` entry in the unit's `ridl.toml` that
gives an interaction its payload limit changes the hash too, so adding, removing
or editing such an entry changes the hash of the interaction's unit. The design
record's [hash section][hash] has the exact input.

The generated Rust face carries the same unit name and hash as its `CATALOG`.
When a face binds to a port, it compares its `CATALOG` with the catalog of that
port, and panics when they differ. The loopback node applies the
[interface acceptance rule](https://github.com/driftsys/ridl/blob/main/crates/ridl-descriptor/src/acceptance.rs)
when a component requests a typed port. The port reports the app's catalog even
when the store serves a different version. The rule reads the interface's own
`compatible` list, which is separate from the list of the catalog:
[the interface histories](evolving-an-interface.md#the-interface-histories) says
what it holds. The [failures section](generated-code.md#failures) of "Using the
generated Rust code" shows what that check does.

## Stability

The file is a FlatBuffers buffer with the file identifier `RDLC`. Its schema
evolves by appending only: a field is added at the end of its table, and no
field is removed, reordered or retyped. A reader built against an older schema
ignores the fields it does not know. The `version` field is the schema version,
now 1; a reader refuses a version other than the one it was built for.

A Rust program reads the file with the `ridl-descriptor` crate, published on
crates.io. Its `verify` function checks the whole buffer before it returns a
view, so a later read cannot fail on a malformed offset. With its default
features off the crate is `no_std` with `alloc` and keeps `verify`, the
accessors and `finish`; the parts that build a descriptor from the IR need the
standard library and come with the `std` feature. The default `dedup` feature
makes `finish` write each repeated vtable, string and byte vector once. With it
off as well, a reader links no hashing crate, and `finish` writes a larger but
valid file.

## Not built yet

The design also defines a system descriptor, one per deployment. It is built as
the deployment descriptor, which `ridl build --emit deployment` writes; the
[deployment descriptor record][deployment] describes it. The
[design record][not-built] lists the parts that are not built.

## Further reading

- [The catalog descriptor][design] — the design record: the schema, the hash
  input, the size states, and the verifier.

[design]: https://github.com/driftsys/ridl/blob/main/docs/design/catalog-descriptor.md
[attach]: reference/frame.md#61-attach-and-attached
[hash]: https://github.com/driftsys/ridl/blob/main/docs/design/catalog-descriptor.md#the-catalog-hash
[not-built]: https://github.com/driftsys/ridl/blob/main/docs/design/catalog-descriptor.md#not-built
[deployment]: https://github.com/driftsys/ridl/blob/main/docs/design/deployment-descriptor.md

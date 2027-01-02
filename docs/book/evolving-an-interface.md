# Evolving an interface

An interface changes after it ships: a signal gains a sibling, a bound is
tightened, a payload type is replaced. This chapter shows how to change one so
that the toolchain can tell a consumer built against the old version from one
built against the new version, and what it records about each change. It covers
the three commands that carry the workflow —
[`ridl lock`](cli-reference.md#ridl-lock),
[`ridl baseline`](cli-reference.md#ridl-baseline) and
[`ridl diff`](cli-reference.md#ridl-diff) — a table of the verdicts, and the
list of compatible catalogs that the toolchain writes into the catalog
descriptor.

## What identifies a version

Two identities are involved, and they answer different questions.

- **The interface number** says _which interface_. It is allocated once, by
  `ridl lock`, and recorded in the unit's `interfaces.lock`. A rename keeps it
  and a retirement keeps it forever, so a number is never given to a different
  interface. The ridl reference,
  [section 11](reference/ridl.md#11-interaction-identity-and-evolution), is the
  rule.
- **The catalog hash** says _which version of the unit_. It is a SHA-256 hash
  over the unit's interfaces, their numbers, and every declaration they reach.
  [The catalog descriptor](catalog-descriptor.md#the-catalog-and-the-face)
  describes it.

A unit is the package or workspace member that owns one `ridl.toml`, and it has
one `interfaces.lock`. The workflow below keeps the numbers stable and records
each published version's hash.

## The workflow

The workflow has four steps. Steps 1 and 2 run once for a new unit; steps 3 and
4 repeat for every release.

1. **Record the numbers.** `ridl lock` gives every interface that has no entry
   the next free number and writes `interfaces.lock`. Until it runs, an
   interface has a provisional number, which is no identity: `ridl baseline`
   refuses to publish a provisional number (RIDL-411).
2. **Publish a baseline.** `ridl baseline` writes one `<package>.ir.json`
   snapshot per source package, one `<unit>.catalogs` and one
   `<unit>.interfaces` file per unit that has an interface, plus `context.json`
   with local fingerprints and reached remote packages, under `.ridl/baseline/`
   at the workspace root. Commit the directory: it is the record of what was
   released.
3. **Change the source, then compare.** `ridl diff` compares the published
   baseline with the working tree and prints a verdict. `ridl check` also reads
   `.ridl/baseline/` when it exists, and warns (RIDL-407) on a change that moves
   an interaction's position.
4. **Publish again** when the release is ready. `ridl baseline` replaces the
   snapshots and extends the `<unit>.catalogs` and `<unit>.interfaces` files.

For a unit with one package, the first publication is:

```sh
ridl lock . && ridl baseline && find .ridl/baseline -type f | sort
```

```text
allocated Cabin 1
.ridl/baseline/context.json
.ridl/baseline/demo.cabin.catalogs
.ridl/baseline/demo.cabin.interfaces
.ridl/baseline/demo.cabin.ir.json
```

### Comparing with `ridl diff`

`ridl diff` takes the old and the new side as snapshots, a directory of
snapshots, or source. To compare the published baseline with the working tree,
pass the baseline directory and the tree:

```sh
ridl diff .ridl/baseline .
```

The report lists each change with its category and its verdict, then prints the
overall verdict as its first line. The exit code is 0 for `identical` and
`compatible`, 1 for `breaking`, and 2 when a side does not compile or an input
is missing. A pipeline that must not ship a breaking change can run the command
and stop on exit 1. Appending an event to the interface:

```text
compatible
  [compatible] interaction_appended demo.cabin/Cabin/doorLocked: (absent) -> event doorLocked
```

`ridl diff --explain <category>` prints the rule for one category, and the
[CLI reference](cli-reference.md#ridl-diff) lists every category.

A nested interface member has its own categories, which
[Nested interface members](nested-members.md#evolving-a-nested-member) states.

### Renaming and retiring

A rename and a removal are not edits of the source alone, because the number
records the identity.

- To rename an interface, change its name in the source and run
  `ridl lock . --rename Old=New`. The number is kept, and `ridl diff` reports
  `interface_renamed`, which is compatible on the wire.
- To remove an interface, delete it from the source and run
  `ridl lock . --retire Name`. The entry keeps its number with the word
  `retired`, and `ridl diff` reports `interface_retired`. Without the
  retirement, the build fails with RIDL-409 and `ridl baseline` publishes
  nothing.
- To remove an interaction, replace it with a `reserved` line that holds its
  position. A bare deletion is breaking, and `ridl baseline` refuses it
  (RIDL-408).

## The verdicts

`ridl diff` gives each change one of two verdicts, compatible or breaking, and
the report's verdict is the worst of them. `identical` means that the report
lists no change. The report can leave out a compatible change in a remote
package, such as an enum that is opened. A verdict says whether a consumer built
against the old version still works with the new one. It does not say whether
the catalog hash changed, and the two are separate questions: the hash
identifies an exact version. A compatible change that reaches the hash makes a
new version, and a change that leaves the hash unchanged makes none.

The one transport in this workspace is the WebSocket binding. The Rust crate
`ridl-transport-ws` serves it, and the TypeScript package
`@driftsys/ridl-transport-ws` (`packages/ridl-transport-ws/`) is its consuming
side, for Deno and the browser. The crate opens no descriptor file itself. Its
embedder may supply a member table that lists the compatible hashes, built by
hand or, with the crate's `descriptor` feature, from the bytes of the catalog
descriptor: with one, the crate accepts an `attach` naming a listed earlier
hash, as the last column shows; without one, it accepts an exact match of the
hash only. The last column states what the frame specification
([section 6.1](reference/frame.md#61-attach-and-attached)) specifies for an
older consumer, built against the version before the change.

| Kind of change                                                                                                                                                                                                                | Verdict                                                   | The catalog hash | The list in the descriptor and in the history file                                | At `attach`, by §6.1                                            |
| ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------- | ---------------- | --------------------------------------------------------------------------------- | --------------------------------------------------------------- |
| None                                                                                                                                                                                                                          | identical                                                 | unchanged        | unchanged                                                                         | accepted: the hash is the provider's own                        |
| A doc comment, a label or `deprecated` changes                                                                                                                                                                                | compatible                                                | unchanged        | unchanged                                                                         | accepted: the hash is the provider's own                        |
| The alias of an import that a contract clause names changes                                                                                                                                                                   | breaking                                                  | unchanged        | unchanged: the hash did not change                                                | accepted: the hash is the provider's own                        |
| A declaration is added that no interface reaches                                                                                                                                                                              | compatible                                                | unchanged        | unchanged                                                                         | accepted: the hash is the provider's own                        |
| A compatible change to an interface, or to a declaration that an interface reaches, other than the next two rows                                                                                                              | compatible                                                | changes          | the earlier hashes stay, and the previous one joins                               | accepted: the earlier hash is in the list                       |
| A change that `ridl diff` judges compatible without `--encoding`, but that breaks an encoding, such as a field append to a struct held inline in podbuf                                                                       | compatible                                                | changes          | the descriptor's list is empty; the history file restarts with the new hash alone | refused with `catalog_mismatch`: the earlier hash is not listed |
| A strict enum or enum set that an interface reaches is opened, or the count of a nested member is lowered                                                                                                                     | compatible; identical when the enum or enum set is remote | changes          | the descriptor's list is empty; the history file restarts with the new hash alone | refused with `catalog_mismatch`: the earlier hash is not listed |
| A scalar constraint widened on a value the consumer only sends, without a wire-width change                                                                                                                                   | compatible                                                | changes          | the earlier hashes stay, and the previous one joins                               | accepted: the earlier hash is in the list                       |
| A scalar constraint widened on a value the consumer receives                                                                                                                                                                  | breaking                                                  | changes          | the descriptor's list is empty; the history file restarts with the new hash alone | refused with `catalog_mismatch`: the earlier hash is not listed |
| A breaking change to an interface, or to a declaration that an interface reaches                                                                                                                                              | breaking                                                  | changes          | the descriptor's list is empty; the history file restarts with the new hash alone | refused with `catalog_mismatch`: the earlier hash is not listed |
| A breaking change to a declaration of the unit that no interface reaches, with no proved podbuf break, no remote struct held inline that became another kind, and remote evidence that meets [ADR-0031][adr-0031] decision 13 | breaking                                                  | unchanged        | unchanged: the hash did not change                                                | accepted: the hash is the provider's own                        |

A widened scalar constraint reached only through command or query parameters
keeps the earlier hashes when no other breaking change occurs. A widening that
changes the resolved wire width has a separate breaking `width_changed` row. A
widened constraint reached by a signal, event or fixed payload, or by a query
reply, empties the compatible list and restarts the history. Both fallible reply
arms and stream elements count. If both directions reach the type, the received
rule applies. An unreached widening is breaking, but its unchanged hash keeps
the history as the last table row describes. Reached remote constraint changes
use the same direction rule and appear at consumer interaction paths when both
sides supply remote context. A remote scalar that no interaction reaches draws
no row even when narrowed, while a local unreached scalar change is breaking. A
remote scalar's changed backing or resolved wire width also produces a breaking
`width_changed` row, including on send-only uses. Reported narrowing remains
breaking in every direction.

The "compatible" and "breaking" rows cover the categories that `ridl diff`
prints. The rules are in the [CLI reference](cli-reference.md#ridl-diff), and
`ridl diff --explain <category>` prints the rule for one. These are the common
cases:

- **Compatible**: an interaction appended after every slot that was used before
  (`interaction_appended`); an interaction retired to a `reserved` line in its
  own slot (`interaction_retired`); an interface added, renamed with its number
  kept, or retired (`decl_added`, `interface_renamed`, `interface_retired`); a
  scalar constraint widened on a value the consumer only sends
  (`constraint_changed`); a signal or event bound tightened (`timing_changed`);
  an interface joining or leaving a service's list (`service_interface_added`,
  `service_interface_removed`).
- **Compatible, and the hash may change**: an enum body reordered with no number
  changed (`enum_reordered`), which changes the hash when an interface reaches
  the enum, and a provisional interface number frozen by `ridl lock`
  (`interface_frozen`), which always changes it.
- **Breaking**: an interaction inserted, removed without a tombstone or
  reordered (`interaction_inserted`, `interaction_removed`,
  `interaction_reordered`); a payload, a parameter list or a return shape
  changed (`payload_changed`, `params_changed`, `return_changed`); a scalar
  constraint narrowed, or widened on a received or unreached value, or a width
  changed (`constraint_changed`, `width_changed`); a declared payload limit
  raised, lowered, added or removed (`limit_changed`); a signal bound loosened
  or removed; a struct field, a union arm or an enum value removed, an enum
  value renumbered, or an interface number changed (`decl_removed`,
  `member_reordered`, `interface_number_changed`).
- **Breaking, unless the declaration is `open` in both versions**: an enum value
  or an enum-set flag appended to an enum or an enum set (`strict_enum_append`,
  once per compared declaration, with the appended names). The rule applies to
  every enum and enum set of the compared package, whether or not an interface
  reaches it and whether or not it is `internal`. The Rust codecs built from the
  old declaration refuse a value it does not name, under every encoding, so the
  verdict does not depend on `--encoding`. The generated TypeScript codec
  module, which reads FlatBuffers only, refuses it too. Declare the enum or the
  enum set `open` in a version before the append to make a later append
  compatible: an append made in the change that adds `open` is still breaking,
  because a reader of the old version refuses the value. Closing an `open`
  declaration is breaking (`enum_closed`), because a producer of the old version
  may still send a value the new reader refuses.
- **A remote type that the workspace uses**: a changed import pin that changes a
  remote scalar type, struct, enum, enum set or union, or a remote constant or
  enum that a contract clause names (when the old snapshot records
  [resolved contract names](stability.md#resolved-contract-names)), is breaking
  when the same change of a local declaration is, for the verdicts that do not
  depend on `--encoding` and with exceptions such as a remote scalar that no
  interaction reaches. The line has the same category, at each consumer path
  that reaches the type, also under an interface or an inline service that is
  renamed or moved in the same step. This comparison draws no line for a
  compatible change, or for a type that nothing uses; the scalar constraint rule
  and the encoding rules report their own lines. [ADR-0031][adr-0031] decision
  13 states the rule, the line values and the exceptions.
- **Compatible, for an `open` declaration**: an enum value or an enum-set flag
  appended to a declaration that was already `open` and stays `open` (no
  category of its own: the append is a compatible `decl_added`), under every
  encoding, podbuf included, when the podbuf integer of the declaration, the
  FlatBuffers scalar and the proto3 scalar stay the same (the next items give
  the cases where they change), and the `open` keyword gained (`enum_opened`).
  Opening is a source break for Rust callers: the generated enum gains an
  unknown variant and `#[non_exhaustive]`, so a `match` over it needs a wildcard
  arm.
- **Breaking under podbuf**: a struct field appended that grows the podbuf head
  of a struct another head of the old side holds inline (`podbuf_inline_append`;
  the line names each inline use); growth of a remote declaration held inline by
  an old consumer (`podbuf_remote_inline_growth`, once per old consumer path and
  remote declaration); an enum value, an enum-set flag or a union arm appended
  after which the podbuf integer of the enum, the enum set or the union's tag is
  a different integer (`podbuf_width_change`, once per declaration with the old
  and the new integer). A snapshot does not record the encodings a workspace
  builds, so the verdict follows `ridl diff --encoding podbuf`: breaking with
  it, compatible without it, under the heading `breaking under podbuf` either
  way. The three rules are stated in [ADR-0031][adr-0031] decision 10, and
  `ridl diff --explain <category>` states each in full. A field removed from a
  struct, its slot held by a tombstone, is `decl_removed`, breaking under every
  encoding: the type is gone from the source, so its bytes cannot be kept.

- **Breaking under flatbuffers**: an enum-set flag appended after which the
  FlatBuffers integer differs (`flatbuffers_width_change`, once per declaration
  with the old and the new integer). An enum set uses the unsigned scalar of its
  width; every enum uses fixed `int`, so an appended enum value keeps its
  integer. The verdict follows `ridl diff --encoding flatbuffers`: breaking with
  it, compatible without it, under the heading `breaking under flatbuffers`
  either way. The rule is stated in
  [ADR-0019](../decisions/ADR-0019-flatbuffers-projection-rules.md) decision 10,
  including a remote integer change through an import pin at a surviving old
  consumer path.

- **Breaking under proto3**: an enum-set flag appended after which the proto3
  scalar differs (`proto3_width_change`, once per declaration with the old and
  the new scalar). A flag at bit 32 above a highest bit of 31 or below widens
  `uint32` to `uint64`; a flag at bit 8 or 16 keeps `uint32`. Every enum uses
  `int32`, so an appended enum value never changes its scalar. The verdict
  follows `ridl diff --encoding proto3`: breaking with it, compatible without
  it, under the heading `breaking under proto3` either way. The rule is stated
  in [ADR-0017](../decisions/ADR-0017-proto3-projection-rules.md) decision 9,
  including a remote scalar change through an import pin at a surviving old
  consumer path.

An interface that joins the list of a service with a named interface list, or
leaves it, is not part of the hash input, because the list is not hashed. Such a
change is compatible, and it leaves the hash as it was.

The verdict that decides the chain is the verdict **of one unit**, not the
report's overall verdict. It is the worst verdict among the changes that concern
the unit: a change in one of its source packages, or in a declaration that an
interface of the unit reaches, in the unit or in another one. A breaking change
in a declaration of another unit that the unit does not reach leaves the unit's
chain as it was, although `ridl diff` still exits 1 for the report as a whole. A
breaking change in a declaration of the unit's own packages that no interface
reaches is breaking for the unit, although the hash stays as it was. The chain
is then carried only if remote evidence meets [ADR-0031][adr-0031] decision 13,
no proved podbuf break affects the unit, and no remote struct that the unit
holds inline became another kind of declaration. A proved podbuf break overrides
the unchanged hash; decision 13 also owns the missing-evidence rule.

## The compatible catalogs

The catalog descriptor of a unit carries, beside the unit's own `hash`, a
`compatible` list: the hashes of earlier versions of the unit that the toolchain
judged compatible with this one, newest first. The current hash is never in it.
The frame specification uses the list at `attach`: a provider may accept an
`attach` that names one of those hashes
([section 6.1](reference/frame.md#61-attach-and-attached) states the rule). The
loopback node uses the
[interface acceptance rule](https://github.com/driftsys/ridl/blob/main/crates/ridl-descriptor/src/acceptance.rs)
for typed ports, so a change in an unrelated interface need not prevent a bind;
that rule does not read the unit's list. The generated Rust face compares its
own `CATALOG` with its own port only, and does not read the list. This section
describes what the toolchain writes.

### The chain file

`ridl baseline` keeps the history in `.ridl/baseline/<unit>.catalogs`, one file
per unit that has an interface, or a service with an inline body. The file is
text: a header and a history rule marker, both comments, then one catalog hash
per line as 64 lowercase hexadecimal characters, newest first.

```text
# catalogs of this unit's published baselines, newest first
# history rules: 1
a5973898ecf39cce4b375906dfdbcafc795108832593b70dd49f3e75a90ca841
5ca96801a44963f58aca2dd05a73736c51fa199a2070cdf0a773360294a071db
```

The first hash is the catalog hash of the baseline being published, the same
hash that `ridl build --emit catalog` computes. The hashes after it are copied
from the replaced file when the change is compatible and composes with later
compatible changes, or the hash is unchanged, provided the history's first hash
matches its own snapshots and context, remote evidence meets
[ADR-0031][adr-0031] decision 13, and no proved podbuf break affects the unit. A
proved podbuf break, even at an unchanged hash, or another breaking change that
changes the hash restarts the file with the new hash alone. Opening a strict
enum or enum set, or lowering the count of a nested member, also restarts the
chain when the hash changes, and so does a snapshot that does not prove what a
name of a contract clause meant
([resolved contract names](stability.md#resolved-contract-names)). A remote
struct held inline that became another kind of declaration restarts it even at
an unchanged hash. An unmarked legacy file contributes only its first hash. The
rules are in the [`ridl baseline` reference](cli-reference.md#ridl-baseline).
Both commands judge the change for every supported encoding
([ADR-0031][adr-0031] decision 13). A struct held inline whose head reaches a
type from a remote package (an `[imports]` unit) is laid out with each side's
own context: retained evidence for a snapshot directory, and verified remote
packages from that side's compile for source. Neither side borrows remote
definitions from the other. The [ADR-0031][adr-0031] decision 13 owns the remote
evidence rule; the [CLI reference](cli-reference.md#ridl-baseline) owns the
recovery procedure for affected units, including type-only units and units that
reach another unit's declarations.

For a unit with a published snapshot, a file that cannot be read, or that has a
line that is neither a comment nor a hash, or that lists a hash twice, stops
`ridl baseline` with exit 2. `ridl build` also exits 2 when it writes a catalog
descriptor or generates code and the workspace compiles without an error
diagnostic. The message names the file and the line, and says to repair the file
or remove it to start the unit's chain again.

### The build writes the list

`ridl build` reads the baseline when it writes a catalog descriptor or generates
code. For each unit that has an interface and a package in the baseline, it
lists the hashes of the unit's `<unit>.catalogs` file, less the current catalog
hash, when the unit's verdict from the baseline to the working tree is
compatible or identical and each compatible change composes, or when the current
hash equals the first hash of the file. Only the first hash of a file without
the current rule marker is eligible for carry. Carrying the list also requires
the file's first hash to match its own snapshots and context, remote evidence
that meets [ADR-0031][adr-0031] decision 13, no proved podbuf break for the
unit, and no remote struct held inline that became another kind of declaration.
It writes the list into the descriptor, which `ridl describe` prints as
`compatible`, and into the `catalog.compatible` field of the codegen model that
a plugin receives. The recorded file is not changed by a build; only
`ridl baseline` changes it.

The list is empty in these cases:

- the workspace has no `.ridl/baseline/` directory, or the directory holds no
  `.ir.json` snapshot;
- the baseline holds no package of the unit;
- the unit has no `<unit>.catalogs` file;
- the file's first hash does not match its own snapshots and context;
- a proved podbuf break affects the unit, even at an unchanged hash;
- a remote struct that the unit holds inline became another kind of declaration,
  even at an unchanged hash;
- remote evidence for an affected unit does not meet [ADR-0031][adr-0031]
  decision 13;
- the unit has a breaking or non-composing compatible change and the current
  hash differs from the first hash of the file;
- the current hash differs from the first hash of the file and the baseline does
  not prove what a name of a contract clause meant
  ([resolved contract names](stability.md#resolved-contract-names)).

A build with an error diagnostic writes no list. A build whose only errors are
`RSDL-7xx` still writes its artifacts, with an empty list.

`ridlc build` reads no baseline, so the descriptors and the codegen requests it
writes carry an empty list. `ridl build` is the command that fills it.

So a working tree that adds a signal to a published interface is built with a
list that holds the published hash. After the next `ridl baseline`, the file
holds the new hash first and the published hash after it, and a later build of
the same tree lists the published hash and no other.

### The interface histories

The list of the unit restarts when a break in any interface of the unit changes
the catalog hash. So the toolchain also keeps one list per interface: the
earlier hashes of that interface which it judged compatible with the current
one. A break in one interface does not restart the list of another that it does
not concern, and a compatible addition to the other one is recorded as usual.
The
[interface acceptance rule](https://github.com/driftsys/ridl/blob/main/crates/ridl-descriptor/src/acceptance.rs)
reads the list. It accepts an earlier hash only from an app that requires the
interface and does not provide it.

`ridl build` writes the list, newest first and without the current hash, into
the `compatible` field of the interface in the catalog descriptor and in the
codegen model. It is part of no hash. The field is absent in the descriptor, and
empty in the model, when there is no earlier hash.

**The file.** `ridl baseline` writes `<unit>.interfaces` beside
`<unit>.catalogs`, for the same units. It holds one hash per line after the
number of its interface:

```text
# interface hashes of this unit's published baselines, by number, newest first
# history rules: 1
1 6f0a6cc144da8e6d3a1f6d48ac5f6e42ec6b6c6329b966b4b23caf8bb091d436
1 bb3f5f252110ef4924b0082b2f6ace2b7e237956a9d5297a8dc44723e7a8a89f
2 6933b661717b0a904afc08a6e00f11c9acdaa68fb2eebcfcfce094a0c431eb14
```

The numbers ascend, and the first hash of each number is that of the published
interface. Without the rule marker, only the first hash of each number is used.
Comments, encoding, line endings, and a malformed or repeated line are handled
as for the chain file. When you remove the file, the next `ridl baseline` starts
each list again from the published snapshots.

**The identity of an interface** is its number in the unit, so a rename of a
declared interface, recorded by `ridl lock --rename`, keeps the list. An inline
service body counts as an interface, but the rename of its service restarts the
list: `ridl diff` reports the service as removed, which is breaking. An instance
of a nested member has no list of its own: its changes count for the interfaces
that nest it. The entries of a removed interface are dropped, and the list of a
number that the published snapshots of the unit do not hold, or hold as retired,
is not used.

**The changes that concern an interface** are those in its own declaration, in
an interface that it nests at any depth, and in a declaration that one of these
reaches, before or after the change, in any package. A change of a whole package
concerns the interfaces that are declared in it or reach it. A change that the
toolchain cannot attribute concerns every interface. The changes come from the
comparison that decides the chain of the unit, for every encoding.

**The list restarts** at the current hash in these cases:

- the hash changed, and a change that concerns the interface is breaking or does
  not compose with later compatible changes;
- the hash changed, and the baseline does not prove what a name in a contract
  clause of the interface, or of one that it nests, meant;
- the hash changed, and no reported change concerns the interface. Changed
  documentation, and a provisional number that becomes recorded, do not count as
  a reported change. An optional field added to a struct of a remote package is
  such a case when no other struct holds it inline: the comparison reports
  nothing for it. Any other reported change that concerns the interface explains
  the new hash, also when it is not the only cause. The list then continues
  unless another case applies;
- the first hash in the file is not the hash recomputed from the published
  snapshots and their context;
- a proved podbuf break, or a remote struct held inline that became another kind
  of declaration, concerns the interface. This applies also when its hash did
  not change, because the hash does not prove the podbuf layout.

Missing or unusable remote evidence has the same effect as for the unit, also
when no hash changed: the build writes no list for any interface of the unit,
and the publication is refused. When a list restarts although no breaking change
concerns its interface, both commands print one note for the unit that names
those interfaces.

**A baseline without the file**, which an earlier release published, needs no
migration. A build writes no earlier interface hash from it. The next
`ridl baseline` computes the hash of each published interface from the
snapshots, and starts each list with it when the rules above allow.

### An example

The unit `demo.cabin` declares an interface `Cabin` with a signal `currentSpeed`
and an event `doorChanged`. After `ridl lock` and the first `ridl baseline`, the
file holds the one hash of that baseline:

```text
# catalogs of this unit's published baselines, newest first
# history rules: 1
5ca96801a44963f58aca2dd05a73736c51fa199a2070cdf0a773360294a071db
```

An event `doorLocked`, with a doc comment, is appended to `Cabin`. The change is
compatible, and a build of the tree writes a descriptor whose `compatible` list
holds one hash, the published `5ca96801...`. Publishing again puts the new hash
first:

```sh
ridl diff .ridl/baseline . ; echo "exit: $?"
ridl baseline && cat .ridl/baseline/demo.cabin.catalogs
```

```text
compatible
  [compatible] interaction_appended demo.cabin/Cabin/doorLocked: (absent) -> event doorLocked
exit: 0
# catalogs of this unit's published baselines, newest first
# history rules: 1
a5973898ecf39cce4b375906dfdbcafc795108832593b70dd49f3e75a90ca841
5ca96801a44963f58aca2dd05a73736c51fa199a2070cdf0a773360294a071db
```

Next, `currentSpeed` changes its payload type from `Speed` to `DoorState`. The
change is breaking, so a build of the tree writes an empty `compatible` list.
`ridl baseline` does not refuse the publication, because it enforces the numbers
and the tombstones, not the verdict. It restarts the chain:

```sh
ridl diff .ridl/baseline . ; echo "exit: $?"
ridl baseline && cat .ridl/baseline/demo.cabin.catalogs
```

```text
breaking
  [breaking] payload_changed demo.cabin/Cabin/currentSpeed: Speed -> DoorState
exit: 1
# catalogs of this unit's published baselines, newest first
# history rules: 1
4a83686ad26f656d469694a346b1eebb0f851becf05c95e173a4a29bc1496269
```

A consumer built against either of the two earlier versions is not on the new
list, so the rule of [section 6.1](reference/frame.md#61-attach-and-attached)
would not accept it.

## Further reading

- [`ridl lock`](cli-reference.md#ridl-lock),
  [`ridl baseline`](cli-reference.md#ridl-baseline) and
  [`ridl diff`](cli-reference.md#ridl-diff) in the CLI reference, with the exit
  codes and the publication gate.
- [The catalog descriptor](catalog-descriptor.md) — the file that carries the
  hash and the `compatible` list.
- [The ridl reference, section 11](reference/ridl.md#11-interaction-identity-and-evolution)
  — the rule for numbers, retirement and tombstones.
- [The catalog descriptor design record][design] — how the hash and the chain
  are computed.

[design]: https://github.com/driftsys/ridl/blob/main/docs/design/catalog-descriptor.md
[adr-0031]: https://github.com/driftsys/ridl/blob/main/docs/decisions/ADR-0031-podbuf-projection-rules.md

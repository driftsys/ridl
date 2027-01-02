# Stability

From release 0.10.0, apart from a security fix, you can move from one release of
a 0.N.x series, the releases that share a minor number, to a later one of the
same series without changing a source file, a manifest, a script that calls the
CLI, a codegen plugin, a program that uses the generated Rust crate, or a
deployed peer. This chapter lists what that promise covers and what it leaves
out. Release 0.10.0 is published. `ridl vendor` and the `vendor/` layout were
added after it, so the promise covers them from the first release that contains
them.

## What will not change within a 0.N.x series

- **The language.** The syntax and the keywords of typl, ridl and rsdl, and the
  set of sources that compile without an error.
- **The manifest.** The keys of `ridl.toml`, their value types, the layout of
  `vendor/` (`<manifest root>/vendor/<key>/`), and the formats of
  `interfaces.lock` and `.ridl/baseline`.
- **Diagnostics and lints.** The diagnostic codes, the lint names and the
  default level of each lint.
- **The command line.** The subcommands, the flags, the exit codes, and the
  shape of the `--format json` and `--format sarif` output.
- **The generated Rust crate.** The domain types and the interaction face
  (`Client`, `Provider`, `Publisher`, `Event`, `serve` and `Bind`).
- **The runtime crates.** The public API of `ridl-rt`, `ridl-rt-conformance`,
  `ridl-loopback`, `ridl-descriptor`, `ridl-transport-ws` and `ridl-rt-timed`,
  and the names of their cargo features, `podbuf` among them.
- **The codegen plugin protocol.** The messages `ridl.ir.v2` and
  `ridl.codegen.v1`, as a plugin reads and writes them. An enum of the protocol
  gains a value only in a new minor release, because a plugin rejects an enum
  value that it does not know.
- **The MCP tools.** The tool names and the input and output schemas.
- **The wire format.** The frame envelope, the `attach` handshake, the inputs of
  the catalog hash, the emitted `.proto` and `.fbs` mapping, the encoding names,
  and the offset and size of every field of the podbuf head of every struct and
  union of the frozen corpus.
- **The minimum Rust version.** Rust 1.88 for `ridl-rt`, `ridl-rt-conformance`,
  `ridl-loopback`, `ridl-transport-ws` (with every cargo feature),
  `ridl-rt-timed` and `ridl-descriptor`, with edition 2021 for the first five
  and edition 2024 for `ridl-descriptor`. The generated crate compiles as
  edition 2021 with Rust 1.88 with every cargo feature on and with default
  features off, and `ridl build` writes `edition = "2021"` and
  `rust-version = "1.88"` in its manifest. A patch release does not raise a
  minimum. Releases before the one that raised it to 1.88 had a minimum of Rust
  1.83.

The minimum covers the crates RIDL publishes and emits, not later releases of
their dependencies. A dependency, such as `regex`, can publish a release that
requires a later Rust. Edition 2021 selects resolver 2, which by default selects
the newest release without reading its `rust-version`. To build with Rust 1.88,
resolve dependencies with a resolver that reads `rust-version`: set
`rust-version = "1.88"` in your own package (the emitted manifest of the
generated crate sets it), and resolve with
`CARGO_RESOLVER_INCOMPATIBLE_RUST_VERSIONS=fallback` set or with resolver 3, or
build from a lockfile resolved that way. `just compat-check` resolves the
lockfile of the crate it emits for its test corpus this way before it builds
that crate with Rust 1.88.

## What may change within a 0.N.x series

- **Additions.** A new subcommand, flag, manifest key, field, tool, cargo
  feature or transport default. A program that does not use an addition is not
  affected by it. A new flag, command-line argument or MCP tool input on an
  existing subcommand or tool is optional: a release of the same series does not
  add a required one to an existing subcommand or tool, and does not make an
  optional one required. A new subcommand or tool may have required ones.
- **New lints.** A new lint starts at the `allow` or `info` level, so it does
  not fail a build that passed before. ADR-0029 names three exceptions that
  start at `warn`, which does not fail `ridl check` either. One of them,
  RIDL-150 (`payload-above-ceiling`), is retired. The other two are TYPL-116
  (`bound-above-transfer`), because a bound that no interaction kind can carry
  is a defect, and TYPL-117 (`old-match-keyword`), because the next minor
  release removes the spelling it reports.
- **Message text.** The text of a diagnostic message, of a doc comment and of
  generated docs.
- **Size and budget values.** For example the size of a header or the sum that a
  budget limits.
- **Unpublished crates.** `xtask`, `ridlc-gen-model` and `ridlc-gen-rust`.

A security fix is the one reason to break a frozen surface within a series. Its
reason is recorded in the stability policy.

## When a break can happen

Apart from a security fix, a break of a frozen surface lands only in a new minor
release, the first release of a new series, never in a patch release, and that
release states it. Read the breaking changes in its changelog before you move to
it. The releases of 0.9.x and earlier are not covered by this promise.

## Remote inline compatibility adoption

On 2026-11-02 the owner approved the baseline evidence and diff-contract changes
for remote inline podbuf growth (driftsys/ridl#1163), under
[ADR-0029](../decisions/ADR-0029-stability-policy.md). They must ship together
in a declared pre-1.0 minor release: source comparisons, enriched baseline
evidence, and explicit repair/reset. The minimum supporting tool is the first
release that writes the baseline context. Repository version pins and
publication remain separate release work. These changes must not ship in a
0.14.x patch.

The assessed surfaces are `.ridl/baseline`'s new version-1 `context.json`, the
`podbuf_remote_inline_growth` category, exit 2 when explicit podbuf comparison
cannot establish compatibility, and affected catalog-history handling even for
unchanged hashes. The optional recovery flags are additive CLI surface entries.
The baseline format, diff categories and failure behavior are policy-frozen;
passing generated dump checks alone does not approve their changes. No frozen
wire layout, canonical catalog-hash input or IR package protocol changes.

Use the first release that writes the baseline context or later for enriched
compatibility decisions. An older tool may ignore the context file and continue
running, but cannot establish the new historical comparison. Legacy absence
never licenses using today's remote pin as historical evidence. Follow the
[CLI migration and recovery procedure](cli-reference.md#baseline-publication-and-recovery);
it defines what repair can verify, when reset is needed and which prior files
are preserved. Neither mode certifies older carried hashes. Release notes must
state this minimum, the evidence/category/failure changes and the recovery
procedure. After 1.0 an incompatible public-contract change requires a major
release.

The same failure behavior for catalog history of a workspace that builds only
FlatBuffers or proto3 is approved in
[ADR-0029](../decisions/ADR-0029-stability-policy.md); its release notes state
the new exit code, as above.

## How the promise is checked

The repository checks each frozen surface that has a recorded baseline against
that baseline, and a change that removes or alters something a user depends on
fails the build. Some parts are promised by policy and not yet checked by a
tool: the formats of `interfaces.lock` and `.ridl/baseline`, the exit codes of
every subcommand other than `ridl check`, the output of `ridl diff`, the
categories that `ridl diff` reports, the layouts of the `unsubscribe`, `read`
and `occurrence` frames, which no test vector of the frame specification §11.1
shows, the payload-presence rule of §11.1 for a `publish` under `Init` or
`Invalid(Declared)` and for a `response` under `reply`, which no vector shows,
and the codes of §4 and §9.6 that no vector carries, among them the `kind`
values 2 and 5 and the `attach` encodings 2 and 3, and the `ridl-ir` types that
appear in `ridl-descriptor` signatures
([#1010](https://github.com/driftsys/ridl/issues/1010)). A contributor who must
change a frozen surface follows the steps in `CONTRIBUTING.md`, "Changing a
frozen surface". The full policy, with the gate that checks each surface and the
rules for approving a break, is
[ADR-0029](../decisions/ADR-0029-stability-policy.md).

## Received constraint widening

For a widened range on a received value, `ridl diff` exits 1, and the compatible
catalog list of a build is empty. Per-side remote comparisons report
`constraint_changed` for widening and narrowing, and a breaking `width_changed`
for a remote scalar's width or backing change at the consumer interaction path,
including on send-only paths. A widening reached only by command or query
parameters remains compatible; a narrowing remains breaking. The rule is in
[ADR-0008 decision 14](../decisions/ADR-0008-e2-execution.md). See also
[Evolving an interface](evolving-an-interface.md).

## Strict enum append verdicts

`ridl diff` now exits 1 for two comparisons that exited 0: an enum value or an
enum-set flag appended in the change that declares the enum or the enum set
`open`, and, through a changed import pin, a strict append made together with a
reorder of the old members. Both also end the compatible catalog history:
`ridl build` lists no earlier catalog for the affected unit, and `ridl baseline`
starts its history again at the current hash. The rules are in
[ADR-0031 decisions 12 and 13](../decisions/ADR-0031-podbuf-projection-rules.md).
See also [Evolving an interface](evolving-an-interface.md).

## Remote type verdicts

Through a changed import pin, `ridl diff` now judges each remote type that the
workspace uses by the rules of a local type, so more comparisons exit 1. This
covers the verdicts that do not depend on `--encoding`, with exceptions such as
a remote scalar that no interaction reaches. Among them:

- a struct field or a union arm removed, renamed, reordered or retyped, and an
  enum value or an enum-set flag removed, renamed or renumbered, also when the
  member is retired with `reserved`;
- a changed init value of a scalar type;
- an enum or an enum set that was `open` and is strict now (`enum_closed`);
- a type replaced by one of another kind, such as an enum replaced by a scalar
  type (`kind_changed`).

The remote lines of an interface or an inline service that is renamed with its
interface number kept, or moved to another package of its unit, in the same step
as the change of the remote package, are reported at its new path. A breaking
verdict on a type that an interface of the unit reaches also ends the unit's
compatible catalog history: `ridl build` lists no earlier catalog for the unit,
and `ridl baseline` starts its history again at the current hash.

One comparison is now less strict: an interface that is retired and declared
again under the same name with a new number no longer draws the remote lines of
the old one, so the comparison can exit 0 where it exited 1, and the catalog
history continues. The local rules treat the retirement as compatible and the
new declaration as a new interface.

The rule and its exceptions are in
[ADR-0031 decision 13](../decisions/ADR-0031-podbuf-projection-rules.md). See
also [Evolving an interface](evolving-an-interface.md).

## Derived struct layout verdicts

`ridl diff` can now exit 0 for a comparison that exited 1. A struct can stop
being fixed-layout when only a struct that it holds changes, for example by
gaining an optional string field. Its own `constraint_changed` is left out when
`ridl diff` finds every declaration that the struct holds on both sides and
would report a break in any of them on its own line. The change of the held
declaration then has its own verdict, and when nothing else in the comparison is
breaking and every compatible change composes with later ones, `ridl build` and
`ridl baseline` keep the earlier compatible catalog hashes of the unit.

Otherwise the `constraint_changed` stays, as before. The full condition is in
[ADR-0031 decision 13](../decisions/ADR-0031-podbuf-projection-rules.md).

## Verdicts beside an added or removed member

`ridl diff` can now exit 1 for a comparison that exited 0. When a member of a
struct, a union, an enum or an enum set was added or removed, `ridl diff` did
not report the other changes of the same body. It now also reports a breaking
`constraint_changed` on the declaration when:

- a field or an arm that both sides hold changed in more than its number, for
  example its type;
- a `reserved` entry was added or dropped, except an entry that retires a
  removed member by its name or, without a name, by its number;
- the backing enum of an enum set changed.

A compatible append with no other change keeps its one line and its verdict. A
breaking verdict also ends the compatible catalog history of the affected unit:
`ridl build` lists no earlier catalog for the unit, and `ridl baseline` starts
its history again at the current hash. See also
[Evolving an interface](evolving-an-interface.md).

## Resolved contract names

`ridl diff` now exits 1 with a breaking `contract_changed` when both snapshots
record resolved names and a name in unchanged clause text refers to another
declaration or another kind of value. For example, a new signal can hide a
constant in a `require`. Through a changed import pin, a remote constant or enum
that a clause names is judged by the rules of a local one when the old snapshot
records resolved names, so a changed value of a constant is breaking
(`init_changed`). An older snapshot records which signals and parameters a
clause reads, but not which declaration a name means. A comparison with one
reports a name that became a signal or a parameter, and cannot report an import
that moved or a remote constant that changed: the verdict can be `identical`
although the clause changed. The compatible history restarts in that case.

The catalog and affected interface hashes change once when a clause names a
constant or enum of another package, or when the old text scan included an
unrelated declaration, for example one named like a parameter, in the same
package or in another one. On this change `ridl baseline` restarts compatible
history and `ridl build` omits the earlier catalogs. Both print a note and can
exit 0. Rebuild consumers with the provider. See
[ADR-0014 decision 15](../decisions/ADR-0014-ir-encodings.md).

## Catalog history rules

`ridl baseline` and `ridl build` keep fewer earlier catalogs in the compatible
history of a unit. Earlier releases could keep a catalog that is not compatible
with the current one. These rules do not change the results of `ridl diff`.

- **Every encoding is judged.** The history judges FlatBuffers, proto3 and
  podbuf, whatever `encodings` the manifest lists. A break under podbuf ends the
  history of a workspace that builds only FlatBuffers. `ridl baseline` exits 2
  when remote evidence is missing or unusable, also when the manifest lists no
  encoding. Follow the
  [recovery procedure](cli-reference.md#baseline-publication-and-recovery).
- **Existing histories are shortened once.** A `<unit>.catalogs` file now has
  the comment line `# history rules: 1`. Of a file without that line, only the
  first hash is used. The next `ridl baseline` writes the line.
- **Two compatible changes restart the history when they change the catalog
  hash:** opening a strict enum or enum set, and lowering the count of a nested
  member.
- **A remote struct held inline that became another kind of declaration restarts
  the history.** `ridl baseline` exits 0. When the manifest listed podbuf, it
  exited 2 and asked for evidence that was present.

Both commands print a note that names the unit when they drop the older hashes
of a file, and when a compatible change restarts the history. A consumer built
against a catalog that is no longer listed is not accepted by a comparison of
whole catalogs, so rebuild it when you update the provider. A runtime that
compares interfaces can still accept it: see
[Compatibility per interface](#compatibility-per-interface). The rules are in
[ADR-0014 decision 15](../decisions/ADR-0014-ir-encodings.md) and
[ADR-0031 decision 13](../decisions/ADR-0031-podbuf-projection-rules.md).

## Compatibility per interface

A runtime that applies the
[interface acceptance rule](https://github.com/driftsys/ridl/blob/main/crates/ridl-descriptor/src/acceptance.rs)
accepts an app interface by interface. A breaking change to one interface then
no longer refuses an app that uses only others. In this workspace, the typed
ports of `ridl-loopback` apply it. The `attach` of the WebSocket binding still
compares whole catalogs.

- **The rule needs an interface hash on both sides.** Regenerate both the app
  and the provider. Without the hashes the comparison of whole catalogs applies,
  with the changed hashes and the shorter histories of the two sections above.
- **A typed port of `ridl-loopback` reaches one interface, with its nested
  instances, and one side.** A port from `producer::<I>()` or
  `consumer_for::<I>()` refuses each interface outside these, also when the
  catalogs are equal. Open one port for each interface and side.
- **Commit the new file.** `ridl baseline` writes `<unit>.interfaces` beside
  `<unit>.catalogs`. An existing baseline needs no migration. The rules are in
  [The interface histories](evolving-an-interface.md#the-interface-histories).

## FlatBuffers enum width adoption

The owner decision of 2026-11-11 on driftsys/ridl#1020 changes every emitted
FlatBuffers enum from `long` to fixed `int` (int32), including fields, vectors
and box payloads. This wire mapping change must ship in a declared pre-1.0 minor
release, never a patch. Release notes must state that old and new FlatBuffers
enum payloads are incompatible. Regenerate schemas and codecs and upgrade
communicating peers together, or use a separately versioned interface during
migration. TypeScript enum wrappers now use numbers without bigint conversion.
Enum sets keep their existing mapping.

The plugin-visible `FbEnum.width_bytes` changes from 8 to 4. The change breaks
the `wire` and `generated-crate` [frozen surfaces](#how-the-promise-is-checked).

## Service declaration names

Release 0.21.0 changes how a service is named
([ADR-0034](../decisions/ADR-0034-service-declaration-names.md)). A service is
declared with one `CamelCase` name, and its global name is its package followed
by that name: `service Doors : DoorControl` in package `veh.body` is
`veh.body.Doors`, and its members are `veh.body.Doors.<member>`. A dotted name
is RIDL-142, whose fix-it gives the new name. RIDL-140 is retired.

To migrate a workspace:

1. Run `ridl check`. Apply each RIDL-142 fix-it (the language server offers it
   as a quick fix).
2. Rewrite each rsdl `offers` line, each lone service in a `system`,
   `distribution` or `machine` body, each `requires` line that names an
   inline-shape service, and each doc link to a service, with the new name: bare
   in the same package, after an `import`, or the global name.
3. For each inline-shape service, run
   `ridl lock <unit directory> --rename service:<old name>=service:<package>.<Name>`,
   once per unit, with the directory of the unit that declares it: an interface
   edit changes one unit's `interfaces.lock`. For each lone service listed in a
   system, run `ridl lock <workspace root> --rename <old name>=<package>.<Name>`
   at the workspace root, which holds `instances.lock`. Both keep their numbers.
4. Rewrite each `[limits.interaction]` key of an inline-shape service in
   `ridl.toml`: the key starts with the service's declared name, so
   `cabin.setTarget` becomes `Cabin.setTarget`. A key that still uses the old
   name is reported as RIDL-152 and no longer sets a limit.
5. Run `ridl check` and `ridl build`. Regenerate and redeploy every peer
   together. The descriptor strings and lock keys of every service change. Every
   renamed inline shape changes the catalog hash of its unit and the transport
   identities of its fallible returns, because both hold the service's name as
   written. Generated type and enum names depend on the resulting global name:
   `veh.hvac.cabin` in package `veh.cluster` becomes `VehClusterHvacCabin…`,
   while `veh.cluster.wheels` keeps `VehClusterWheels…`. A suffix added to avoid
   a declaration-name collision, or a change to underscore spelling, can also
   change generated names.
6. `ridl diff` keys a service by its package and global name, so against a
   baseline published before the migration it reports every renamed service as
   removed and added, which is breaking. Expect that verdict once, then publish
   a new baseline with `ridl baseline`.

The change breaks the `diagnostics`, `accepted-sources`, `wire` and
`generated-crate` [frozen surfaces](#how-the-promise-is-checked).

## `matches` pattern migration

An unanchored pattern with no refused construct still compiles and now matches
the whole value. `/ABC/` accepts only `"ABC"`; write `/.*ABC.*/` for a value
that contains `ABC` and holds no line break (see
[typl §2.7](../specification/typl-language-reference.md#27-regex-literals)).
This change draws no diagnostic. `ridl diff` compares pattern text, so it does
not report a pattern whose text did not change, although its accepted values
did.

Refused constructs draw TYPL-106:

- Anchors, shorthand character classes and word boundaries.
- Unicode, hexadecimal, identity, control and Unicode category escapes.
- Lookahead, lookbehind, backreferences, non-capturing groups, named groups and
  inline flags.
- Lazy, possessive, repeated, incomplete, reversed or operand-free quantifiers.
- POSIX, nested, empty or incomplete classes; class set operators; misplaced
  hyphens; reversed ranges; and hyphen escapes outside a class.
- Incomplete escapes, unmatched groups and excessive group nesting.

See [typl §2.7](../specification/typl-language-reference.md#27-regex-literals)
for replacements and the complete language. An accepted pattern that exceeds the
Rust `regex` compiler's limits still draws TYPL-220.

In `ridl.std`, `Date`, `IpV4` and the ASCII types (`Label`, `Name`, `Message`)
use explicit classes: `[0-9]` for digits and `[ -~]` for printable ASCII.
`TimeOfDay` and `Version` accept any suffix that holds no line break (`\n` or
`\r`), within their declared length bounds. Their trailing `.*` accepts U+2028
and U+2029.

In TypeScript output, a dot now accepts U+2028 and U+2029, and a character
outside the Basic Multilingual Plane counts as one character. In Rust output, a
dot no longer accepts a carriage return, and `[0-9]` replaces the Unicode digits
that `\d` accepted. The replacements for `\s` and `\w` are also explicit ASCII
sets. The checker and both outputs agree on the new pattern language.

`ridl diff` against a baseline of 0.20 reports every rewritten pattern as
changed and classifies it as breaking. For a pattern that was `^…$` with none of
the refused constructs inside, the accepted values did not change apart from the
dot and Unicode changes above. Publish a new baseline with `ridl baseline` after
migration.

## `matches` clause catalog hashes

The addition of `Constraint.matches` and the rewritten `ridl.std` patterns
change the catalog hash of each unit whose interfaces reach a type with a
`matches` clause, including a type declared in another unit. The ordered clauses
enter the protobuf binary of the reduced unit. A unit that reaches no `matches`
clause keeps its hash: an empty `matches` list adds no byte, including on
numeric constraints and string length bounds. Reordering clauses also changes
the hash, although `ridl diff` ignores clause order.

Pre-addition baseline snapshots remain readable, including snapshots with only
numeric ranges, string length bounds, or the deprecated `pattern` field. Empty
`matches` lists are omitted from canonical JSON, so each package with no
`matches` clause keeps its snapshot bytes and baseline-context fingerprints. No
recovery flag is required for this schema addition. For an unchanged local
`matches` clause without a reached built-in clause, plain `ridl baseline` adds
the new hash to the existing compatibility history and retains the old hash. A
unit that reaches a built-in clause, such as `ridl.std.Date`, instead starts a
new history during plain publication: the built-in vocabulary is recompiled by
the current compiler, so the old hash cannot be reproduced from the stored
snapshots.

To restart that history explicitly, run:

```sh
ridl baseline CURRENT_SOURCE --reset-history --out BASELINE
```

This preserves the prior baseline and starts each current unit's history at its
current hash. For a unit whose only `matches` clause comes from `ridl.std`,
`ridl baseline --repair-context` exits 0; for a unit with its own `matches`
clause, it exits 2 with "complete historical local snapshot set does not match
SOURCE", so use `--reset-history`. A pre-addition snapshot with a local
`matches` clause cannot be repaired from source rebuilt by this compiler: the
new non-empty `matches` list changes its canonical JSON, so the historical
snapshot equality check refuses it. Units with no `matches` clause need neither
repair nor reset for this addition.

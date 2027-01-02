# ADR-0029 — Stability policy

## Status

Accepted — 2026-10-11. Scope: which surfaces of RIDL are frozen from release
0.10.0, which are not, how a frozen surface is checked, how a break of a frozen
surface is approved, and which gate covers which surface. It binds every change
to a frozen surface and every contributor, and it is the one record that owns
stability: the earlier records that state a stability rule link here and do not
restate it.

**Amended 2026-10-12 — decisions 1 and 5, the minimum covers `ridl-loopback` and
`ridl-descriptor`.** The minimum of Rust 1.83 and edition 2021 now applies to
`ridl-loopback` as well, and `ridl-descriptor` has its own minimum, Rust 1.88,
because its dependency `planus` is pinned to 1.3.0, which declares 1.88.
`just compat-check` builds the packaged manifests of both crates at those
versions. At that time, the generated crate was checked at 1.83 as the crate
emitted for the `veh-cluster` corpus with every cargo feature on, and as the
crate emitted for `examples/cabin` with its `std` feature on, because it did not
build on 1.83 with the default features off.

**Amended 2026-10-15 — decision 5, generated no_std compatibility.** The fix for
driftsys/ridl#874 removes the generated float checks' dependency on
standard-library absolute-value methods. `just compat-check` now also builds the
emitted `veh-cluster` crate with default features off on Rust 1.83.

Written from the release 0.10 design (2026-10-11), whose decisions R-2, R-8 and
R-9 Sebastien took in the brainstorming session of the same day. The design's
section 4.2 describes the check as first imagined; decision 3 below describes it
as built, and where the two differ this record is the authority.

It adds a dated note to each record that held a stability statement before: the
IR specification §6 and §7, [ADR-0005](ADR-0005-agent-enablement.md) §7,
[ADR-0008](ADR-0008-e2-execution.md) decision 9,
[ADR-0010](ADR-0010-cli-conventions.md),
[ADR-0021](ADR-0021-ridl-rt-0.1-api-and-release.md) decision 10 and
[ADR-0025](ADR-0025-workspace-aware-mcp-tools.md). Each statement stays as
written; this record adds the check and the approval rule.

**Amended 2026-10-13 (driftsys/ridl#48) — the Manifest row gains `ridl.lock`.**
The `manifest` dump lists the keys of a `ridl.lock` entry (`sha256` and `tree`)
beside the `ridl.toml` keys, so a removed or retyped lock key is a break.

**Amended 2026-10-13 (driftsys/ridl#48, PR 2) — the Manifest row gains
`vendor/`.** The `manifest` dump gains one line for the layout of the vendor
directory, `vendor <manifest root>/vendor/<key>/`, so a change of that layout is
a break. The `cli` dump gains `ridl vendor` and its `--check` flag, and the
`diagnostics` dump gains MANI-017, MANI-018, MANI-109 and MANI-110; those are
additions.

**Amended 2026-10-20 (driftsys/ridl#917) — the wire dump holds union mappings.**
The `.proto` and `.fbs` lines are also built from the frozen veh-cluster copy
that the generated-crate surface reads, because no copy of `evals/corpus/`
declares a union. The dump therefore holds a proto3 `oneof` and a FlatBuffers
`union`. A FlatBuffers union is written on one line that lists its arms in
order, and every other field carries its number or its `id`, so a reorder of
arms or fields removes a line. The FlatBuffers backend refuses the ros2 corpus,
so ros2 has no `.fbs` line, and its FlatBuffers mapping is frozen by policy
only. Appending an arm to a union also changes its one line, so it is reported
as a removed line. The `wire` row's baseline is `e5e59bd1`, the merge commit
that added these lines. The Context bullet on the wire dump and decision 3 are
changed in place.

**Amended 2026-10-12 — the wire dump holds the frame vectors.** The `wire` dump
gains one `frame-vector <id> <hex>` line per row of the vector table of the
frame specification §11.1, so the frame envelope and the `attach` handshake are
checked by the dump and leave the policy-only list. The Context bullet on the
wire dump, decision 3 and decision 6's `Wire format` row are changed in place.
The layouts of the `unsubscribe`, `read` and `occurrence` frames, which no
vector shows, the payload-presence rule for a `publish` under `Init` or
`Invalid(Declared)` and for a `response` under `reply`, which no vector shows,
and the codes no vector carries, among them the `kind` values 2 and 5 and the
`attach` encodings 2 and 3, stay frozen by policy.

**Amended 2026-10-12 — decisions 1 and 5, the emitted manifest declares
edition 2021.** `ridl build` writes `edition = "2021"` in the manifest of the
generated crate, where it wrote edition 2024, which cargo before 1.85 cannot
read, so a Rust 1.83 user no longer edits that manifest. `just compat-check`
reads the edition of the manifest it emits for the `veh-cluster` corpus and
fails when it is not 2021, where it rewrote edition 2024 to 2021 before
(driftsys/ridl#881). Decision 5 also says how a Rust 1.83 user resolves
dependencies. The Context bullet on the minimum, decision 1's paragraph under
the table and decision 5 are changed in place.

**Amended 2026-10-14 — decision 4, release 0.10.0 as made.** The release pull
request of 0.10.0 did not move the baselines to `v0.10.0`: the tag did not exist
until that pull request merged. A later pull request moved the nine rows that
the tag contains to `v0.10.0`. The `manifest` and `cli` rows stay at `4edf558a`,
the merge commit of their last break: they were added after the tag, because
`ridl vendor` (driftsys/ridl#48) landed after the release; the `vendor/` layout
and `ridl vendor` are frozen from the first release that contains them, not from
0.10.0. The crates.io publish of 0.10.0 failed once at its verify job, which
runs `just build` and so needs `cargo-semver-checks`; the workflow installs it
now (driftsys/ridl#951) and the tag was moved to the fixed commit. The release
design asked for a "Migrating from 0.8 to 0.10" book chapter; it was not
written, because the release is before 1.0 and the changelog lists the breaks,
so the Stability chapter of the book and the changelog are the user-facing
record. Decision 4's second bullet is changed in place.

**Amended 2026-10-20 — decisions 1 and 5, `ridl-transport-ws` is a runtime
crate.** From release 0.12.0, the first that publishes it, the public API of
`ridl-transport-ws` and its cargo feature names are frozen, and so is its
minimum of Rust 1.83 and edition 2021. The `runtime-crates` row compares every
runtime crate with one baseline, and the crate does not exist at `v0.10.0`, so
that row moved to `v0.12.0`. Every release since `v0.10.0` passed the check
against `v0.10.0`, so the later baseline does not accept a break of an item that
`v0.10.0` holds.

**Amended 2026-10-24 — decisions 1 and 5, the `descriptor` feature of
`ridl-transport-ws`.** The crate gains the optional cargo feature `descriptor`,
off by default, which adds `ridl-descriptor` (driftsys/ridl#985). The frozen
minimum of Rust 1.83 and edition 2021 holds for the crate with its default
features and with none; with `descriptor` on, the crate needs Rust 1.88, the
minimum of `ridl-descriptor`. The `rust-version` in the manifest stays 1.83, so
the `msrv` dump does not change. Raising the version that the crate needs with
the feature on above 1.88 is a break, as it is for `ridl-descriptor`. The
minimum row and the sentences of decisions 1 and 5 are changed in place.

**Amended 2026-10-24 (driftsys/ridl#1047) — decisions 1 and 5, one minimum of
Rust 1.88.** By the owner's decision of that date, the minimum of every runtime
crate is Rust 1.88: `ridl-rt`, `ridl-rt-conformance`, `ridl-loopback` and
`ridl-transport-ws` move from 1.83 to 1.88, and `ridl-descriptor` keeps 1.88,
which is no longer a minimum of its own. `ridl-transport-ws` needs no later Rust
with its `descriptor` feature on. The editions do not change. The generated
crate compiles as edition 2021 with Rust 1.88, and its emitted manifest now
declares `rust-version = "1.88"`. This is a break of the `msrv` surface under
decision 4: the pull request that makes it deletes the `msrv` row, and a
follow-up pull request adds it again. The 1.83 minimum was set for qualified
toolchains; Ferrocene ships Rust 1.88 or later from 25.08.0. The Context bullet
on the minimum, the minimum row of decision 1, the paragraph under the table and
decision 5 are changed in place; the earlier amendments keep their text and
describe the minimum of their date.

**Amended 2026-10-21 — decision 2, two new lints start at `warn`.** The rule
that a new lint starts at `allow` or `info` has two exceptions,
[ADR-0030](ADR-0030-transfer-and-bound-limits.md) TYPL-116
`bound-above-transfer` and RIDL-150 `payload-above-ceiling`, which start at
`warn`. A payload above the payload ceiling will be refused at run time, and a
lower level would hide that failure until then. A `warn` diagnostic does not
fail `ridl check`, so no source that compiled before stops compiling.

**Amended 2026-10-30 — decision 2, one exception remains.** RIDL-150
`payload-above-ceiling` is retired (ADR-0030 decision 7 as amended): the error
RIDL-157 reports the case, for every kind, and an error has no level. Of the two
exceptions, TYPL-116 `bound-above-transfer` remains and starts at `warn`.

**Amended 2026-11-02 — policy-only baseline and diff surfaces, from
driftsys/ridl#1163.** The owner explicitly approved complete reached remote IR
in baseline context, the `podbuf_remote_inline_growth` category, explicit podbuf
cannot-judge exit 2, and affected-history invalidation even when a hash is
unchanged. This changes policy-frozen baseline and CLI contracts under decisions
1, 3 and 4. Those surfaces have no dedicated dump row to remove; no unrelated
row is removed or baseline weakened. The two optional recovery flags add CLI
dump lines. Wire layout, canonical catalog-hash inputs and the IR package schema
stay unchanged.

Source judgment, baseline enrichment and repair/reset must release together in a
declared pre-1.0 minor release, never a 0.14.x patch. The minimum supporting
tool is the first release that writes the baseline context. Version pins and
publication remain separate release work. The
[stability chapter](../book/stability.md#remote-inline-compatibility-adoption)
owns adoption and release-note requirements;
[ADR-0031](ADR-0031-podbuf-projection-rules.md) owns the comparison/history
decisions and the [CLI reference](../book/cli-reference.md#baseline-context)
owns the artifact and recovery contract. This approval covers only these
assessed changes and the two 2026-11-09 amendments below; passing dump checks
does not approve other policy-frozen changes.

**Amended 2026-11-09 — catalog history failure behavior for FlatBuffers and
proto3, from driftsys/ridl#1228.** The owner approved extending the explicit
cannot-judge failure behavior of the 2026-11-02 amendment to catalog history of
a workspace that builds only FlatBuffers or proto3: `ridl baseline` exits 2 when
remote evidence is missing, and `ridl build` omits the affected unit's
compatible catalogs. This changes a policy-frozen CLI failure behavior under
decision 1. No dump row is removed and no wire layout, canonical catalog-hash
input or IR package schema changes. The release requirements of the previous
amendment apply. [ADR-0031](ADR-0031-podbuf-projection-rules.md) decision 13
owns the rule.

**Amended 2026-11-09 — constraint verdicts, from the decision on
driftsys/ridl#926.** The owner approved the change to the output and verdicts of
`ridl diff`: a widened scalar constraint is breaking on a received value, on a
value reached in both directions, and on an unreached local declaration. Only a
send-only widening is compatible. The assessed change also adds rows of existing
categories on the remote path at the surviving consumer interaction path:
`constraint_changed` for remote scalar widening and narrowing, and breaking
`width_changed` for a remote scalar's changed width or backing, including on
send-only paths. This follows the strict enum append precedent in
[ADR-0031](ADR-0031-podbuf-projection-rules.md) decision 13. These are
policy-frozen contracts under decisions 1, 3 and 4. No dump row exists for these
verdicts, so no row is removed and no baseline is weakened;
`cargo xtask freeze check` verifies that no dump changes. On 2026-11-10 the
owner confirmed the remote rows.

This change must ship in a declared pre-1.0 minor release, never a patch. The
release notes must state that a widened range on a received value now exits 1
and empties the compatible catalog history, and that per-side remote comparisons
now report `constraint_changed` for widening and narrowing and breaking
`width_changed` for a scalar width or backing change at the consumer interaction
path, including on send-only paths. The rule is recorded in
[ADR-0008](ADR-0008-e2-execution.md) decision 14; no IR or wire format changes.

**Amended 2026-11-29 — decisions 1 and 5, `ridl-rt-timed` is a runtime crate.**
By the owner's ruling of that date, the public API of `ridl-rt-timed` and its
cargo feature names (`std` and `tokio`) are frozen from the first release that
publishes the crate, and so is its minimum of Rust 1.88 and edition 2021. The
`runtime-crates` row compares every runtime crate with one baseline, and the
crate does not exist at that baseline, so the comparison leaves out a crate that
has no manifest at the baseline, until the row moves to a release that holds it.
The `msrv` dump gains the two lines of the crate. The row, the Minimum Rust
version row and the sentences of decisions 1 and 5 are changed in place.

**Amended 2026-12-11 (driftsys/ridl#1521) — decision 6, the gate table has no
Baseline column.** The column copied the `baseline` values of
`freeze/surfaces.toml`, and it was not updated when an approved break moved a
baseline, so most of its cells were out of date. The baselines are now stated
only in `surfaces.toml`.

**Amended 2026-12-23 — strict enum appends, from driftsys/ridl#1291.** The owner
approved two changes to the verdicts of `ridl diff`: an enum value or enum-set
flag appended in the change that opens the declaration is breaking, and a remote
strict append made together with a reorder is reported. These are policy-frozen
contracts under decisions 1, 3 and 4; no dump row exists for them. Each also
ends the compatible catalog history of the affected unit: `ridl build` lists no
earlier catalog for it, and `ridl baseline` starts its history again at the
current hash. This change must ship in a declared pre-1.0 minor release, never a
patch, and the release notes must state that both comparisons now exit 1 and end
that history. [ADR-0031](ADR-0031-podbuf-projection-rules.md) decisions 12 and
13 own the rules.

**Amended 2026-12-23 — closed remote enums.** `ridl diff` reports an enum or
enum set of a remote package that lost the `open` keyword as `enum_closed`,
breaking, where the comparison through a changed import pin reported
`identical`. This is a policy-frozen contract under decisions 1, 3 and 4; no
dump row exists for it. The change also ends the compatible catalog history of
the affected unit: `ridl build` lists no earlier catalog for it, and
`ridl baseline` starts its history again at the current hash. This change must
ship in a declared pre-1.0 minor release, never a patch, and the release notes
must state that the comparison now exits 1 and ends that history.
[ADR-0031](ADR-0031-podbuf-projection-rules.md) decision 13 owns the rule.

**Amended 2026-12-23 — renamed interfaces and remote kind changes.** Two changes
to the verdicts of `ridl diff` through a changed import pin. The remote lines of
an interface or inline service that is renamed or moved in the same step are now
reported at its new path, where none was drawn. A remote declaration replaced by
one of another kind is `kind_changed`, breaking, where some of these comparisons
reported `identical` or `compatible`. Both are policy-frozen contracts under
decisions 1, 3 and 4; no dump row exists for them. Each also ends the compatible
catalog history of the affected unit: `ridl build` lists no earlier catalog for
it, and `ridl baseline` starts its history again at the current hash. One
comparison is now less strict: an interface that is retired and declared again
under the same name with a new number no longer draws the remote lines of the
old one, so the comparison can exit 0 where it exited 1, and the catalog history
continues, because the local rules treat the retirement as compatible and the
new declaration as a new interface. This change must ship in a declared pre-1.0
minor release, never a patch, and the release notes must state that the stricter
comparisons now exit 1 and end that history, and that the comparison of a
retired and declared-again interface can now exit 0.
[ADR-0031](ADR-0031-podbuf-projection-rules.md) decision 13 owns the rules.

**Amended 2026-12-24 — used remote declarations.** Through a changed import pin,
`ridl diff` judges a remote declaration that the workspace uses by the rules of
a local one, so comparisons that reported `identical` or `compatible` can report
breaking: for example a removed, renamed or reordered struct field, union arm or
enum value, a renumbered enum value, a retyped struct field or union arm, and a
changed init value of a scalar type. These are policy-frozen contracts under
decisions 1, 3 and 4; no dump row exists for them. Each also ends the compatible
catalog history of a unit whose interfaces reach the declaration. This change
must ship in a declared pre-1.0 minor release, never a patch, and the release
notes must state that these comparisons now exit 1 and end that history.
[ADR-0031](ADR-0031-podbuf-projection-rules.md) decision 13 owns the rule.

**Amended 2026-12-24 — derived struct layout.** `ridl diff` no longer reports a
struct whose only difference is the derived `fixed_layout` flag, when it finds
every declaration that the struct holds on both sides and would report a break
in any of them on its own line. Such a struct drew a breaking
`constraint_changed` although its declaration did not change. The owner approved
this less strict verdict. It is a policy-frozen contract under decisions 1, 3
and 4; no dump row exists for it. A comparison that exited 1 can exit 0, and
`ridl build` and `ridl baseline` then keep the earlier compatible catalog hashes
of the affected unit. Otherwise the verdict does not change. This change must
ship in a declared pre-1.0 minor release, never a patch, and the release notes
must state that the comparison can now exit 0.
[ADR-0031](ADR-0031-podbuf-projection-rules.md) decision 13 owns the rule and
states the full condition.

**Amended 2026-12-25 — decision 4, the series rule holds for every series.**
Decision 4 named the 0.10.x series only. The owner confirmed the general rule:
within a 0.N.x series, the releases that share a minor number, no release after
the first one holds a break of a frozen surface. A break is released only in a
new minor release, the first release of a new series, never in a patch release.
The one exception is a security fix, in any series. As decision 4 already said
for 0.10.x, the reason of such a fix is recorded in this record, in the same
pull request that makes the fix. No patch release since 0.10.0 holds a commit
marked breaking, and the amendments above that require "a declared pre-1.0 minor
release, never a patch" apply the rule to the changes they approve. Decision 4's
bullet on the 0.10.x series is changed in place. The approval steps of decision
4 do not change.

**Amended 2027-01-01 — catalog history rules.** The owner delegated this
decision, and the following changes are approved under that delegation. They
change policy-frozen contracts of decisions 1, 3 and 4: the format of
`.ridl/baseline`, and the exit codes and results of `ridl baseline` and
`ridl build`. No dump row exists for them, so no row is removed.

- Catalog history judges FlatBuffers, proto3 and podbuf, whatever the manifest
  lists. So `ridl baseline` exits 2 when remote evidence is missing or unusable
  even when the manifest lists no encoding, and a break under one encoding ends
  the history of a workspace that does not build that encoding.
- A `<unit>.catalogs` file has the comment line `# history rules: 1`. Only the
  first hash of a file without that line is used, because an earlier release may
  have kept an incompatible hash. Each existing history loses its older hashes
  once, and both commands print a note when that happens.
- Opening a strict enum or enum set, and lowering the count of a nested member,
  restart the history when they change the catalog hash, although the change is
  compatible. Both commands print a note.
- A remote struct held inline that became another kind of declaration restarts
  the history, and `ridl baseline` exits 0. With podbuf listed it exited 2,
  under the 2026-11-02 amendment.

The output and the exit codes of `ridl diff` do not change, and neither do the
wire layouts, the inputs of the catalog hash and the IR schema. These changes
ship only in a new minor release, and its release notes must state them, with
the effect on deployed consumers: a consumer built against a catalog that is no
longer listed is not accepted as compatible.
[ADR-0014](ADR-0014-ir-encodings.md) decision 15 and
[ADR-0031](ADR-0031-podbuf-projection-rules.md) decision 13 own the rules.

**Amended 2027-01-01 — a change beside an added or removed member, from
driftsys/ridl#1671.** `ridl diff` stopped comparing the body of a struct, a
union, an enum or an enum set when one of its members was added or removed, so a
breaking change of the same body could be judged compatible. The container now
also draws a breaking `constraint_changed` when a field or an arm that both
sides hold changed in more than its ordinal, when a `reserved` entry was added
or dropped, and when the backing enum of an enum set changed. A `reserved` entry
that retires a removed member, by its name or, without a name, by its number, is
part of the removal and draws no such line. The owner approved this stricter
verdict. It is a policy-frozen contract under decisions 1, 3 and 4; no dump row
exists for it. A comparison that exited 0 can exit 1, and `ridl build` and
`ridl baseline` then end the compatible catalog history of the affected unit.
This change must ship in a declared pre-1.0 minor release, never a patch, and
the release notes must state it.

**Amended 2027-01-01 — resolved contract names.** The owner approved a stricter
verdict of `ridl diff` (decisions 1, 3 and 4). With two resolved trees a
different declaration or kind of name in unchanged clause text now gives a
breaking `contract_changed`. A name that became a signal or a parameter is
reported without trees too. Through a changed import pin, a breaking change of a
remote constant or enum that a clause names is reported at the consumer path,
when the old snapshot records resolved names. A comparison that exited 0 can
exit 1 (ADR-0008 decision 14). The owner approved a one-time catalog hash change
for units whose clauses name a constant or enum of another package or whose
earlier text scan reached an unrelated declaration with the same spelling, in
the same package or in another one. The affected interface hashes change too.
Compatible history restarts on the changed hash under ADR-0014 decision 15. The
protocol dump adds the tree and its node fields. No protocol row is removed.
Ship this change in a declared pre-1.0 minor release and state it in the release
notes.

**Amended 2027-01-01 — the keyword `matches`, from driftsys/ridl#1676.** The
owner decided to rename the typl pattern constraint keyword from `match` to
`matches`. This breaks the `keywords` surface: `matches` becomes a reserved word
in every profile, so a source that uses it as a name stops compiling, and
`match` stays reserved but is no keyword of typl, ridl or rsdl. For one release
the compiler still accepts `match` in a constraint, with the lint TYPL-117
`old-match-keyword`, and `ridl fmt` rewrites it. The release after that removes
the old spelling, which is a second break of the accepted sources, and retires
the lint and its name. TYPL-117 is another exception to decision 2 and starts at
`warn`: at a lower level a user could miss the removal. Each of the two changes
ships in a declared pre-1.0 minor release, never a patch, and its release notes
must state it. The IR, the wire formats, the codegen protocol and the output of
the backends do not change.
[typl §17.7](../specification/typl-language-reference.md#177-value-rule-expressions--deferred-to-the-family-expr-core)
owns the roles of the two words.

## Context

Until 0.9.x, a breaking change could land in any release. 0.10.0 is the first
release that people adopt for real work, so a user who builds on 0.10.0 must be
able to move to any 0.10.x release without changing a source file, a manifest, a
script that calls the CLI, a codegen plugin, a program that uses the generated
Rust crate, or a deployed peer.

A written promise is not enough. The workspace holds many insta snapshots, and a
pull request can rewrite any of them with `cargo insta accept` in the same
change that breaks the surface. A freeze check must therefore compare against a
version that the pull request cannot edit: a git ref.

The check as built differs from the design in six ways. This record refines the
design in each:

- The generated-crate inputs are frozen copies of `examples/cabin` and of the
  `veh-cluster` corpus under `xtask/tests/freeze-fixtures/generated/`, so an
  edit to `examples/` or to the corpus is not a break of that surface.
- The fixture manifests name only `flatbuffers`, the one codec the Rust backend
  emitted when the surface was frozen; the proto3 codec, built 2026-10-20, is
  not among the frozen inputs (`docs/design/proto3-codec.md`).
- The dumps are committed under `freeze/`, and the baseline copy of a dump is
  read with `git show <baseline>:freeze/<surface>.txt`. A new row therefore
  starts in a follow-up pull request that names the merge commit of the pull
  request which added the dump as its baseline.
- The accepted-sources dump covers frozen copies of the packages under
  `examples/` and `evals/corpus/`; it does not include the fences of
  `docs/book/`, which a test already compiles.
- The wire dump holds the encoding names, the `.proto` and `.fbs` lines for the
  corpus and for the veh-cluster copy that declares a union (no `.fbs` line for
  ros2, which the FlatBuffers backend refuses), the catalog hash of the cabin
  example, and the test vectors of the WebSocket binding (the frame
  specification §11.1), which cover the frame envelope and the `attach`
  handshake.
- The minimum is Rust 1.88 for every runtime crate, with edition 2021 for
  `ridl-rt`, `ridl-rt-conformance`, `ridl-loopback`, from 0.12.0
  `ridl-transport-ws` with every cargo feature, and `ridl-rt-timed`, and edition
  2024 for `ridl-descriptor`; 1.88 is also the minimum of `planus` 1.3.0, which
  `ridl-descriptor` pins. The generated crate compiles as edition 2021 with Rust
  1.88 with every cargo feature on, and its emitted manifest declares edition
  2021 and `rust-version = "1.88"`. `just compat-check` checks this for the
  crate emitted for the `veh-cluster` corpus with every feature on, and for the
  crate emitted for `examples/cabin` with its `std` feature on;
  `just freeze-check` does not.

## Decision

1. **Ten surfaces are frozen from 0.10.0.** A change that removes or alters what
   a user depends on in one of them is a break. A crate added to a surface later
   is frozen from the first release that publishes it.

   | Surface                 | What a user depends on                                                                                                                                                                                |
   | ----------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
   | Language                | typl, ridl and rsdl syntax and keywords; the set of sources that compile without an error                                                                                                             |
   | Manifest                | `ridl.toml` keys and their value types, `ridl.lock` entries and their keys, `vendor/`, `interfaces.lock`, `.ridl/baseline`                                                                            |
   | Diagnostics and lints   | diagnostic codes, lint names, lint default levels                                                                                                                                                     |
   | CLI                     | subcommands, flags, exit codes, the `--format json` and `--format sarif` output shapes                                                                                                                |
   | Generated Rust crate    | the domain types and the interaction face (`Client`, `Provider`, `Publisher`, `Event`, `serve`, `Bind`)                                                                                               |
   | Runtime crates          | the public API of `ridl-rt`, `ridl-rt-conformance`, `ridl-loopback`, `ridl-descriptor`, `ridl-transport-ws` and `ridl-rt-timed`, and their cargo feature names                                        |
   | Codegen plugin protocol | `ridl.ir.v2` and `ridl.codegen.v1`, the request and response of a plugin                                                                                                                              |
   | MCP tools               | tool names, input schemas and output schemas                                                                                                                                                          |
   | Wire format             | the frame envelope, the `attach` handshake, the inputs of the catalog hash, the emitted `.proto` and `.fbs` mapping, the encoding names                                                               |
   | Minimum Rust version    | Rust 1.88 for every runtime crate; edition 2021 for `ridl-rt`, `ridl-rt-conformance`, `ridl-loopback`, `ridl-transport-ws`, `ridl-rt-timed`; edition 2024 for `ridl-descriptor` (`just compat-check`) |

   The frozen minimum of the last row is Rust 1.88 for `ridl-rt`,
   `ridl-rt-conformance`, `ridl-loopback`, `ridl-transport-ws` with every cargo
   feature, `ridl-rt-timed` and `ridl-descriptor`, with edition 2021 for the
   first five and edition 2024 for `ridl-descriptor`. The `msrv` dump checks the
   edition and the `rust-version` of each crate. The generated crate compiles as
   edition 2021 with Rust 1.88 with every cargo feature on, and its emitted
   manifest declares edition 2021 and `rust-version = "1.88"`.
   `just compat-check` checks the crate emitted for the `veh-cluster` corpus
   with every feature on, and the crate emitted for `examples/cabin` with its
   `std` feature on.

   The formats of `interfaces.lock` and `.ridl/baseline` are frozen by policy
   and checked by no tool. Of the exit codes, the check records only those of
   `ridl check`; the exit codes of the other subcommands are frozen by policy.

2. **These are not frozen.**
   - Size and budget values, for example header sizes and size sums.
   - The text of a diagnostic message, of a doc comment and of generated docs.
   - Anything that is only added: a new subcommand, flag, key, lint, field,
     tool, cargo feature or transport default. On an existing subcommand or
     tool, a new flag, argument or MCP property passes only when it is optional:
     a new required CLI flag or argument, or a new required MCP input property,
     fails the check, as does one that becomes required. A new subcommand or
     tool may have required ones.
   - A new lint, which starts at the `allow` or `info` level (the amendment of
     2026-10-21 names the two exceptions that start at `warn`, and the amendment
     of 2027-01-01 on the keyword `matches` names another).
   - The crates that are not published: `xtask`, `ridlc-gen-model` and
     `ridlc-gen-rust`.

3. **The gate is one recipe, `just freeze-check`, with two kinds of check.** The
   recipe runs `cargo xtask freeze check`. It is a member of `just build`, of
   the `expected` list of `gate-parity` and of the CI workflow (ADR-0009).
   - _Line dumps._ `freeze/<surface>.txt` is the sorted, deduplicated dump of
     one surface, one fact per line. The dumps are: keywords with the whole
     reserved set, accepted sources, manifest keys with their value types,
     diagnostic codes with lint names and default levels, the CLI (subcommands,
     flags with value kinds, whether each flag and positional argument is
     required, the exit codes of `ridl check`, the key paths of the JSON and
     SARIF reports of `ridl check`), the codegen protocol fields with the
     reserved numbers and names and the whole value set of each enum, the MCP
     tool and schema paths with the type of each property, whether it is
     required, the required set of each schema object that has `properties` or
     `required`, each enum value and const, and each `additionalProperties`,
     `minimum` and `format`, the wire mapping (encoding names, the `.proto` and
     `.fbs` lines for the corpus and the veh-cluster copy, the catalog hash of
     the cabin example, the test vectors of the frame specification §11.1) and
     the minimum Rust version and edition. The check fails when a committed dump
     differs from a regeneration. For a surface with a row in
     `freeze/surfaces.toml`, it also fails when a line of the dump at the row's
     `baseline` ref is missing from the dump at `HEAD`. An added line passes. A
     changed line is a removed line plus an added line, so it fails. The
     accepted-sources and wire dumps read frozen copies of the packages under
     `examples/` and `evals/corpus/`, kept under
     `xtask/tests/freeze-fixtures/sources/` at the path of each original, the
     `.proto` and `.fbs` lines are also built from the generated-crate copy of
     the veh-cluster corpus, and the catalog hash is read from the
     generated-crate copy of `examples/cabin`. An edit to an example or to the
     corpus therefore changes no dump. A copy is refreshed on purpose: adding a
     copy adds lines, and replacing a copy so that a line is removed is a break.
     The frame vectors are read from the frame specification itself, so an edit
     to a vector changes the dump.

     Some lines hold a whole set or a requiredness, so a change that adds to a
     set, or that makes a requirement looser, also removes a line and fails. A
     codegen-protocol enum gains a value only in a minor release, such as 0.11,
     and not in a 0.10.x release, because a plugin rejects an enum value that it
     does not know. In the same way, a new reserved word, an MCP property or a
     CLI flag or argument that becomes optional, and any change of a value in
     the `msrv` dump each need the approval of decision 4. In the other
     direction, a new required CLI flag or argument or MCP property, or one that
     becomes required, fails the check; a new optional one passes.
   - _Rust API comparison._ The runtime crates and the generated crate are
     compared with `cargo semver-checks`, because a line dump cannot classify a
     Rust API change correctly, for example a new required method on a public
     trait. The runtime crates are compared with the same crates at the baseline
     ref; a runtime crate that has no manifest at the baseline is left out until
     the baseline holds it. Each crate's own items are compared.
     `ridl-descriptor` wraps the catalog hash functions of `ridl-ir`, so the
     wrappers are compared. The `ridl-ir` types that appear in `ridl-descriptor`
     signatures are not, so a break in them is frozen by policy only until
     driftsys/ridl#1010 is fixed. The generated crates are committed under
     `freeze/generated/` from the frozen fixtures named in the Context, and each
     is compared with the same crate in the baseline's `freeze/generated/`. The
     check first runs `cargo fetch --locked` once with the network allowed, and
     for the runtime crates also against the baseline's tree when its
     `Cargo.lock` differs from the working tree's. It then runs the comparison
     offline and with the release type `minor`. The runtime-crates comparison is
     skipped when no runtime crate, `crates/ridl-ir`, `Cargo.toml` or
     `Cargo.lock` differs between the baseline and the working tree. Ten lints
     of `cargo semver-checks` that require a major version but report only a
     warning are raised to `deny`, so the break they find fails the check.

   `freeze/surfaces.toml` is the authoritative baseline record: one row per
   surface with a `name` and a `baseline`. Without a row, a line-dump surface is
   checked only against its committed dump, `generated-crate` is checked only
   for equality with a regeneration, and `runtime-crates` is not checked. The
   output of `ridl diff` and the `ridl-diff` categories, the exit codes of every
   subcommand other than `ridl check`, the formats of `interfaces.lock` and
   `.ridl/baseline`, the layouts of the `unsubscribe`, `read` and `occurrence`
   frames, which no test vector of the frame specification §11.1 shows, the
   payload-presence rule of §11.1 for a `publish` under `Init` or
   `Invalid(Declared)` and for a `response` under `reply`, which no vector
   shows, and the codes of §4 and §9.6 that no vector carries, among them the
   `kind` values 2 and 5 and the `attach` encodings 2 and 3, and the FlatBuffers
   mapping of the ros2 corpus, which the FlatBuffers backend refuses, are in no
   dump; they are frozen by policy only. This record is the one that states the
   status of `ridl diff` and of the `ridl-diff` categories.

4. **A break of a frozen surface is approved by removing its row, then adding
   the row again.** `git show <baseline>:freeze/<surface>.txt` must read a dump
   that already holds the change, and a commit of a branch disappears after a
   squash merge, so the new baseline is the merge commit of the pull request
   that made the break.
   - Before 0.10.0, the pull request that breaks a surface deletes that
     surface's row from `freeze/surfaces.toml`, carries `!` in its title, states
     the approval in its description, and merges only on the maintainer's
     explicit approval. The name of the surface stays in the `required` list of
     `freeze/surfaces.toml`. A follow-up pull request adds the row again with
     that merge commit as its `baseline`. The surface is unchecked between the
     two pull requests. While its name is in `required` and it has no row,
     `just freeze-check` prints a notice, and `just release` fails. The check
     guards only a forgotten re-add: removing a name from `required` is an edit
     of `freeze/surfaces.toml` that review must catch.
   - At 0.10.0, the release pull request was to move every baseline to
     `v0.10.0`. It did not (see the 2026-10-14 amendment): the baselines stay at
     commits until a pull request moves them to the tag.
   - Within a 0.N.x series, the releases that share a minor number, no patch
     release holds a break. A break is released only in a new minor release, the
     first release of a new series, never in a patch release. The one exception
     is a security fix; its reason is recorded in this record, in the same pull
     request that makes the fix. Until the 2026-12-25 amendment, this bullet
     named 0.10.x only.
   - 0.11 starts with a pull request that breaks surfaces on purpose, with the
     same two steps.

5. **The minimum supported Rust version is a frozen surface.** Raising the
   `rust-version` of `ridl-rt`, `ridl-rt-conformance`, `ridl-loopback`,
   `ridl-transport-ws`, `ridl-rt-timed` or `ridl-descriptor` above 1.88, or
   raising the Rust version that `ridl-transport-ws` needs with any of its cargo
   features above 1.88, is a break, and so is dropping edition 2021 for the
   first five or changing the edition of `ridl-descriptor`. The `msrv` dump
   checks every runtime crate and fails on any change of a value, a lower
   `rust-version` included, so such a change also needs the approval of
   decision 4. The generated crate must compile as edition 2021 with Rust 1.88
   with every cargo feature on, and `ridl build` writes `edition = "2021"` and
   `rust-version = "1.88"` in its manifest, so a Rust 1.88 user builds it
   without editing the manifest. `just compat-check` checks the crate emitted
   for the `veh-cluster` corpus with every feature on and with default features
   off, and fails when its emitted manifest does not declare edition 2021 and
   the minimum as its `rust-version`. It also checks the crate emitted for
   `examples/cabin` with its `std` feature on. The default-features-off check
   was added for release 0.11 when driftsys/ridl#874 was fixed; the 0.10.0
   generated crate did not compile on Rust 1.83, the minimum of that date, in
   that combination. The minimum covers the crates RIDL publishes and emits, not
   later releases of their dependencies: a release of a dependency, such as
   `regex`, can require a later Rust. A Rust 1.88 user therefore resolves
   dependencies with a resolver that reads `rust-version` —
   `CARGO_RESOLVER_INCOMPATIBLE_RUST_VERSIONS=fallback`, or resolver 3, and a
   `rust-version` of 1.88 on the package being resolved, or a lockfile resolved
   that way — and `just compat-check` resolves its lockfiles the same way. This
   restates ADR-0021 decision 10 as a frozen surface and adds the `msrv` check.

6. **The gate table says which gate covers which surface.**
   `freeze/surfaces.toml` is the one record of every baseline, and this table
   does not repeat them, because an approved break moves a baseline there. The
   table lists the coverage and the work that switches each gate on, and a gate
   is on when its surface has a row in `surfaces.toml`.

   | Surface                 | Row names in `surfaces.toml`                                                   | Switched on by                       |
   | ----------------------- | ------------------------------------------------------------------------------ | ------------------------------------ |
   | Language                | `keywords`, `accepted-sources`                                                 | the language lane                    |
   | Manifest                | `manifest`                                                                     | the language lane                    |
   | Diagnostics and lints   | `diagnostics`                                                                  | the language lane                    |
   | CLI                     | `cli`                                                                          | the developer-experience lane        |
   | Generated Rust crate    | `generated-crate` (`cargo semver-checks`)                                      | the codegen lane                     |
   | Runtime crates          | `runtime-crates` (`cargo semver-checks`)                                       | the wire and runtime lane            |
   | Codegen plugin protocol | `codegen-protocol`                                                             | the codegen lane                     |
   | MCP tools               | `mcp`                                                                          | the release and policy lane, at once |
   | Wire format             | `wire`: encoding names, `.proto` and `.fbs` lines, catalog hash, frame vectors | the wire and runtime lane            |
   | Minimum Rust version    | `msrv`                                                                         | the wire and runtime lane            |

## Alternatives considered

- **Compare the insta snapshots.** Rejected: a pull request can rewrite a
  snapshot in the same change that breaks the surface, so the comparison has no
  fixed reference.
- **One freeze on one date.** Rejected: the lanes run in parallel and finish at
  different times. A gate per surface switches on when the last pending break
  for that surface has landed.
- **A line dump for the Rust crates.** Rejected: it cannot tell a compatible
  addition from a break, for example a new required method on a public trait.
- **Read the generated crate's sources from `examples/` and the corpus.**
  Rejected: an edit to an example would then count as a break of the generated
  crate. Frozen fixture copies make the break an explicit change.
- **Freeze size and budget values.** Rejected: they are tuned as the encodings
  mature, and no user program depends on an exact value.
- **Index `anyOf` branches of an MCP schema under their own paths.** Rejected:
  every `anyOf` in the tool schemas wraps one value branch and a `null` branch,
  which is how a nullable value is written. Indexing them would move every
  nullable property under `/anyOf/0` and make a reordering of `[T, null]` a
  break, with no gain. Only `oneOf`, which lists alternative shapes, is indexed.
- **Fail every `just freeze-check` run while a required surface has no row.**
  Rejected: `main` would be red between the two pull requests of an approved
  break, and unrelated pull requests would be blocked. The risk is a release
  that ships a frozen surface without a baseline, and the release check covers
  exactly that.
- **A CI job that counts merges since a row was removed.** Rejected: it needs
  state outside the tree and is harder to test than a list in `surfaces.toml`.

## Consequences

- A pull request that breaks a frozen surface fails `just freeze-check` while
  the surface has a row. The pull request deletes the row, and the deleted row
  is the visible approval, and the name stays in the `required` list. A
  follow-up pull request adds the row again at the merge commit of the first.
  `just release` fails while a name in `required` has no row.
- Adding a row for a new surface needs two pull requests: the first adds the
  dump, and the second adds the row with the first one's merge commit as its
  baseline. The pull request that adds a surface's row also adds its name to
  `required` in `freeze/surfaces.toml`, and the check fails when a row's name is
  not in `required`.
- Before the Rust API comparison, the check runs `cargo fetch --locked` with the
  network allowed, so its first run on a machine with an empty cargo cache needs
  the network. The comparison itself runs offline. A passing check says which
  comparisons ran and which were skipped.
- The workflow that publishes to crates.io runs `just build` in its verify job,
  so it installs `cargo-semver-checks` at the version `ci.yml` names, as CI
  does.
- ADR-0021 decision 10 and the stability notes of the records listed in the
  Status keep their text. This record owns the policy and the check.

## References

- `freeze/README.md` and `freeze/surfaces.toml`
- `xtask/src/freeze.rs` and `xtask/src/freeze/`
- [ADR-0009](ADR-0009-toolchain-and-gate-parity.md) — the gate recipes
- [Stability, in the book](../book/stability.md)
- `CONTRIBUTING.md`, "Changing a frozen surface"

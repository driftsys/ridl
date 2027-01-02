# The catalog descriptor

The FlatBuffers file per unit that an engine reads without decoding the IR, as
built. The binding choices are [ADR-0014](../decisions/ADR-0014-ir-encodings.md)
decision 15 (the catalog hash: its input, its determinism rule, where it is
computed, and its golden test; and, as amended 2026-10-09, the compatible
catalogs),
[ADR-0020](../decisions/ADR-0020-third-encoding-runtime-layering-and-plugin-system.md)
decision 5 as amended 2026-10-03 (the toolchain may depend on planus; `ridl-rt`
and every generated package must not) and decision 6 as amended 2026-10-24
(`ridl-transport-ws` depends on this crate under its optional `descriptor`
feature), [ADR-0023](../decisions/ADR-0023-interaction-face-generation.md)
decision 8 (the generated face checks the port's catalog and panics on a
mismatch), [ADR-0010](../decisions/ADR-0010-cli-conventions.md) (the
`ridl describe` row of the exit-code table) and
[ADR-0022](../decisions/ADR-0022-rsdl-system-in-the-ir.md) decision 7 and its
notes (the catalog hash in each region of the lowered system). The projections
the size states are computed through are
[ADR-0017](../decisions/ADR-0017-proto3-projection-rules.md) (proto3) and
[ADR-0019](../decisions/ADR-0019-flatbuffers-projection-rules.md) decision 8
(FlatBuffers).

The reasoning behind each decision is the archived design note
[`../archive/2026-09-13-runtime-descriptors-design.md`](../archive/2026-09-13-runtime-descriptors-design.md)
(decisions D-1 to D-10). Its plan is
[`../archive/2026-09-13-catalog-descriptor-plan.md`](../archive/2026-09-13-catalog-descriptor-plan.md),
whose "Re-baseline 2026-10" section lists what changed from the plan of
2026-09-13. The lane driver is
[`../archive/2026-10-03-lane-e16-catalog-descriptor-driver.md`](../archive/2026-10-03-lane-e16-catalog-descriptor-driver.md):
its §4 holds Sebastien's answers of 2026-10-03, which this record follows.

**Both halves of the design are built.** This record covers the catalog
descriptor. The system descriptor of the design is built as the deployment
descriptor, one per deployment, recorded in
[`deployment-descriptor.md`](deployment-descriptor.md). The other items listed
under "Not built" below are not built. For them, the archived design note is the
record of the agreed direction.

Sebastien reviews the lane's delegated decisions in the driver's
[§5 "Decisions taken under delegation"](../archive/2026-10-03-lane-e16-catalog-descriptor-driver.md#5-decisions-taken-under-delegation).

## Where the code is

| What                                                                             | Where                                                                                                          |
| -------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------- |
| The schema                                                                       | `crates/ridl-descriptor/schema/catalog.fbs`                                                                    |
| The generated accessors (committed)                                              | `crates/ridl-descriptor/src/generated.rs`                                                                      |
| The generator and its drift test                                                 | `xtask/src/descriptor.rs` (`cargo xtask descriptor-codegen`)                                                   |
| `finish`, `verify`, `SCHEMA_VERSION`, `FILE_IDENTIFIER`, `FILE_SUFFIX`           | `crates/ridl-descriptor/src/lib.rs`                                                                            |
| The lowering from the IR (`lower`, `LowerError`, the `type_name` spelling)       | `crates/ridl-descriptor/src/lower.rs`                                                                          |
| The interface numbers, copied from the IR                                        | `crates/ridl-descriptor/src/number.rs`                                                                         |
| The size states, the size context, the leaf model, the string byte capacity      | `crates/ridl-ir/src/projection/size.rs`                                                                        |
| The proto3 state                                                                 | `crates/ridl-ir/src/projection/size/proto3.rs`                                                                 |
| The FlatBuffers state                                                            | `crates/ridl-ir/src/projection/size/flatbuffers.rs`                                                            |
| The JSON view                                                                    | `crates/ridl-descriptor/src/describe.rs`                                                                       |
| The catalog hash (wrapped as `ridl_descriptor::hash`)                            | `crates/ridl-ir/src/catalog_hash.rs`                                                                           |
| The proto3 scalar table and field-number limits both sides read                  | `crates/ridl-ir/src/projection/proto3.rs`                                                                      |
| `Emit::Catalog`, `write_emits`, `lower_workspace_system`, `embed_catalog_hashes` | `crates/ridlc/src/lib.rs`                                                                                      |
| `ridl describe` (`run_describe`)                                                 | `crates/ridl/src/main.rs`                                                                                      |
| `ridl baseline`'s chain (`write_catalog_histories`), `ridl build`'s list         | `crates/ridl/src/catalogs.rs`; `run_baseline`, `publish_baseline` and `run_build` in `crates/ridl/src/main.rs` |
| The `<unit>.catalogs` file (`CatalogHistory`, `parse`, `render`)                 | `crates/ridl-core/src/catalog_history.rs`                                                                      |
| The `<unit>.interfaces` file (`parse_interfaces`, `render_interfaces`)           | `crates/ridl-core/src/catalog_history.rs`                                                                      |
| The changes that concern one interface (`compare_interfaces`)                    | `crates/ridl-diff/src/interface_verdict.rs`                                                                    |
| The verdict restricted to one unit (`unit_verdict`)                              | `crates/ridl-diff/src/unit_verdict.rs`                                                                         |
| The port's catalog check in the generated face                                   | `crates/ridl-backend-rust/src/face.rs`                                                                         |
| The planus boundary                                                              | `xtask/tests/oracle_boundary.rs`                                                                               |

## The artifact

`ridlc build --emit catalog`, and `ridl build --emit catalog`, write one file
per unit, `<unit>.catalog.binfb`. A unit is one `ridl.toml` with a `[package]`
table plus every source package in its directory tree
([ADR-0002](../decisions/ADR-0002-module-system.md) §1); in single-file mode the
unit is the file's `package` name. `catalog` is the ninth `--emit` value. A file
is written only for a unit that has at least one interface shape in any of its
source packages: a declared `interface`, or a `service` with an inline body
(`Package::shapes()`). A unit with no shape, such as one that holds only types,
gets no file.

The file is a FlatBuffers buffer with the file identifier `RDLC` at bytes 4..8
(`FILE_IDENTIFIER`). Its root table `Catalog` carries a `version` field, which
is `SCHEMA_VERSION`, now 1. The schema `catalog.fbs` is hand-written, and its
header states the evolution rule: a field is only ever appended at the end of
its table, and a field is never removed, reordered or retyped, and an enum
member is never renumbered. A reader built against an older schema ignores the
fields it does not know.

**The accessors are generated and committed.** `cargo xtask descriptor-codegen`
runs planus (`planus-translation` and `planus-codegen`, which `xtask` depends
on; `ridl-backend-rust` carries both as test-only dependencies, and
`ridl-backend-flatbuffers` carries `planus-translation` as one) over the schema
and formats the output with `rustfmt` at the workspace edition. No `flatc`
binary is involved. The test `committed_generated_accessors_match_the_schema` in
`xtask/src/descriptor.rs` fails when `generated.rs` is stale. The three planus
crates are pinned to `=1.3.0` in the root `Cargo.toml`, because the generated
code calls `check_version_compatibility("planus-1.3.0")`, and a caret range
would break the published crate for a consumer who resolves without the lock
file.

**Every buffer is finished by `ridl_descriptor::finish`.** planus 1.3.0's
`Builder::finish(root, Some(id))` writes the identifier at bytes 0..4 and the
root offset at bytes 4..8, which is the reverse of the FlatBuffers layout, and
planus's own reader then rejects the buffer. `finish` calls planus and then
swaps the two header fields, adding 4 to the root offset. The test
`planus_writes_the_identifier_before_the_root_offset` in `tests/round_trip.rs`
fails when a planus release changes that behaviour, which is when `finish` can
call planus directly.

**planus stays in the toolchain.** `ridl-descriptor` depends on the `planus`
runtime, and `ridlc` and `ridl` depend on `ridl-descriptor`, as does
`ridl-transport-ws` under its optional `descriptor` feature, with the default
features of `ridl-descriptor` off. `ridl-rt` and every generated package must
not depend on any planus crate, through any dependency kind (ADR-0020 decision
5, as amended). `xtask/tests/oracle_boundary.rs` checks both:
`the_runtime_reaches_no_planus_crate` resolves `ridl-rt` with every feature on,
and `the_generated_crate_reaches_no_planus_crate` reads the resolved graph of
the crate `ridl build` generates for `examples/cabin`, which runs under
`just demo`.

`ridl-descriptor` is published to crates.io, after `ridl-ir` and before `ridlc`
(`.github/workflows/crates-io-release.yml`).

**The features.** `ridl-descriptor` has two features, `std` and `dedup`, both on
by default. `std` carries the half of the crate that builds a descriptor: the
modules `lower`, `number`, `hash` and `describe`, and the dependencies `ridl-ir`
and `serde_json`. With the feature off the crate is `no_std` with `alloc` and
keeps what an engine that reads a descriptor needs: the generated accessors,
`verify`, `finish`, `VerifyError` and the constants. `just wasm-check` checks
that build for `thumbv7em-none-eabihf`, a target with no standard library.

**The `dedup` feature.** It turns on the three planus builder caches, which
deduplicate vtables, strings and byte vectors when `finish` builds a descriptor.
Reading does not need them. Each cache pulls in `hashbrown`, whose default
hasher `foldhash` is licensed under Zlib only, so a consumer that only reads
descriptors turns the feature off and links neither crate. With it off `finish`
writes a larger descriptor that verifies and converts the same, and the catalog
hash is unchanged because it is computed over the IR, not over the bytes.
`just wasm-check` checks the build with the feature off and with only it on for
`thumbv7em-none-eabihf`.

## What a catalog contains

`ridl_descriptor::lower(unit, packages, compatible)` writes the whole file in
one pass. `packages` is every checked package of the build, and the unit's own
packages are those whose `unit` is the unit name (`ridl_ir::v2::unit_of`).
`compatible` is the list of earlier catalog hashes the descriptor carries, in
the order given. It returns `Result<Vec<u8>, LowerError>`.

- **The catalog.** `version`; `name`, the unit name; `hash`, the 32-byte catalog
  hash; `toolchain`, the version of the crate that wrote the file; `interfaces`;
  `retired`; and `compatible`.
- **The numbers are the IR's.** Each `Interface` carries its `name`, `number`
  and `provisional`, copied from the IR's `Interface.number` and
  `Interface.provisional`, which `ridl-sem` folds from `interfaces.lock`; an
  instance row copies `NestedInstance.number` and `NestedInstance.provisional`.
  The descriptor computes no numbering of its own (`number.rs`). A provisional
  number is written and flagged: it is data, and an engine decides what to do
  with it. A number of 0, on an interface or on an instance, is
  `LowerError::ZeroNumber`, an internal error, which `ridlc` returns as an I/O
  error so that the build stops with exit code 2.
- **The rows are in (number, name) order**, instance rows included, so the
  instance rows of one nested member are not always next to each other or to
  their outer row.
- **A fixed member with no payload** is `LowerError::MissingFixedPayload`, an
  internal error that `ridlc` returns as an I/O error, so the build stops with
  exit code 2.
- **A declaration with no kind** is `LowerError::MissingKind`, an internal error
  that `ridlc` returns as an I/O error, so the build stops with exit code 2.
- **An interface name** is the catalog name: the name relative to the unit, so
  `cluster.SpeedDisplay` for an interface of the source package
  `com.example.hmi.cluster` in the unit `com.example.hmi`, and the short name
  for an interface of the root source package. Two source packages of one unit
  can therefore declare the same short name.
- **An inline service shape** is an interface under the service's global name,
  with no unit-relative prefix.
- **An instance of a nested member**
  ([ADR-0038](../decisions/ADR-0038-nested-members-rust-face.md) decision 3) is
  an interface row of its own. Its `name` is the instance's lock key path
  (`cluster.Screen.slots.2`, or `service:app.Doors.left` for an inline shape),
  its `members` and `reserved_ordinals` are those of the nested interface, sized
  in the context of the package that declares it, and its `nested_in` is a
  `NestedOf` table: `outer`, the outer interface's number; `member`, the member
  name; and `index`, absent for the named form. `nested_in` is optional on
  `Interface`, so it is absent on every other row and in a file written before
  the field existed, `SCHEMA_VERSION` stays 1, and `verify` walks it when it is
  present. The outer row lists no member for the nested member's ordinal, which
  carries no channel. A nested member whose interface does not resolve is
  `LowerError::MissingNestedTarget`, an internal error that `ridlc` returns as
  an I/O error, so the build stops with exit code 2. `ridl describe` prints the
  field as `nested_in`, with no `index` for the named form.
- **The retired list** is the unit's: the `Package.retired` entries of every
  source package of the unit, copied as name and number and spelled as the lock
  spells them (`cluster.Old`, `Old`, `service:veh.X`), so an engine can refuse a
  peer that still speaks a retired interface. The IR spelling and the anchor
  package that carries an entry which names no source package of the unit are
  stated in ridl reference §11.
- **The compatible list** is the `Catalog.compatible` vector of
  `EarlierCatalog { hash }` tables, each hash 32 bytes, appended after `retired`
  and not `required`: `SCHEMA_VERSION` stays 1, a file written before the field
  existed verifies and reads as absent, and `verify` walks the field when it is
  present. `lower` takes the unit's list as a parameter and writes it in the
  order given; it computes none. The list holds the hashes of the earlier
  catalogs of the unit that the toolchain judged compatible or carried over
  unchanged with this one, newest first, and never this catalog's own hash.
  `ridl describe` prints it as `compatible`, an array of 32-number arrays, empty
  when the field is absent or the list is empty. The codegen model carries the
  same list as `Catalog.compatible` (`repeated bytes`, field 4), for every
  request of every source package of the unit. How the list is computed is
  stated under "The catalog hash".
- **Members.** One `Member` per interaction, in body order: `name`, `ordinal`
  (the position in the body, ridl §11), `kind` (`Signal`, `Event`, `Command`,
  `Query`, `Fixed`), `payloads`, `streams`, and `timing` (`mode`, `min_us`,
  `max_us`) when the interaction declares one. A fixed member never has a
  timing. `limit` is the payload limit in bytes that a `[limits]` entry of the
  unit's manifest gives the interaction, copied from the IR's optional limit,
  which the catalog hash covers (ADR-0030 decisions 12 and 13). It is an
  optional scalar appended last to `Member`: absent when no entry applies, and
  in a file written before the field existed, so `SCHEMA_VERSION` stays 1. An
  absent limit means the default ceiling of the member's kind: 3,840 bytes for a
  signal and an event, 16,128 for a command and a query, 65,280 for a fixed
  (ADR-0030 decision 16). A limit of a signal or an event above 3,840 bytes, or
  of a command or a query above 16,128, is one that a `[limits.interaction]`
  entry raised, up to 65,280 (decision 18). Contract clauses and a signal's
  initial value are not carried. `streams` is the list of the member's streams,
  appended to `Member` and absent in a file written before the field existed.
  Each `StreamPayload` has `no` (0 is the reply stream, `k` from 1 is the `k`-th
  stream parameter, counting only the stream parameters), `form` (`Elements`,
  `Bytes` or `Text`), `element` (the canonical element type name under
  `Elements`, absent otherwise) and `max_sizes` (the element's rows, as for a
  payload). Entries are in ascending `no`. The `request` payload's `type_name`
  spells the non-stream parameters only, so a request of stream parameters alone
  is `()`. The `response` payload of a query that replies with a stream keeps
  `<T>` as its `type_name`, beside its entry `no` 0.
- **Payloads.** A signal has one payload with the role `value`, an event one
  with `occurrence`, a command one with `request`, a fixed one with `value`. A
  query has a `request`, and a `response` when the IR carries a return type.
- **Reserved ordinals.** Each interface lists the ordinals its `reserved`
  tombstones hold, in `reserved_ordinals`, so the ordinal space is complete
  except for the ordinal of a nested member, which is held in the outer
  interface and listed neither as a member nor as reserved.

**`type_name`** is the canonical name of a payload that is one named type, and
otherwise a spelling in the typl syntax over the IR's canonical values (which
are not always the source's literals): a tuple or a request of several
parameters `(a: T, b: U)`, an exact-length array `[T; N]`, a bounded array
`[T; min..max]`, a map `[K: V; min..max]`, an inline scalar such as
`km/h [0..250 step 0.5]`, the reply of a stream `<T>`, and a fallible reply
`T | E`. An optional type carries `?`. A pattern clause is written `match`, the
earlier spelling of the keyword `matches` (typl §17.7). No reader parses these
strings.

Not contained: type layouts, field lists, and constraints other than the bounds
that size a payload. A consumer that needs a payload's shape reads the schema
the wire backend emits.

## The interface hash

After `nested_in`, `Interface` has two optional fields. A declared interface or
inline service shape carries the same 32-byte `hash` as the codegen model.
`ridl describe` prints it as an array of bytes. The outer hash covers nested
shapes and instance numbers, so instance rows omit it. The reduction in
[ADR-0014 decision 15](../decisions/ADR-0014-ir-encodings.md) clears
`provisional` for this hash but keeps the number, so the hash moves when a
provisional number does. Both hashes follow the resolved declarations in
contract clauses when the IR carries their trees.

`Interface.compatible` is a vector of `EarlierCatalog` tables for earlier
interface hashes. `lower_with_history` writes it; `lower` takes the earlier
catalogs only and omits it, as do a row with no earlier hash and an instance
row. `ridl build` fills it from the `<unit>.interfaces` file:
[the interface histories](../book/evolving-an-interface.md#the-interface-histories)
owns the order, the format and the rules. The verifier checks each present
interface hash, including each earlier hash, for a length of 32 bytes. Files
without either field still verify at schema version 1. The
[interface acceptance rule](../../crates/ridl-descriptor/src/acceptance.rs)
compares interface hashes, and the loopback node applies it.

## The catalog hash

The hash is SHA-256 over `ridl_ir::v2::to_binary` of the package that
`ridl_ir::catalog_hash::reduced_unit` returns: one IR package named after the
unit, with the interface shapes of every source package of the unit under their
catalog names in (number, catalog name) order with their numbers, and every
declaration they reach in any unit of the build under its full canonical name,
with doc strings, `labels` and `deprecated` blanked, and no services and no
retired entries. The outer interface's nested member carries the number of each
instance, so the instance rows are covered by it and add nothing to the input: a
change of an instance number changes the hash, a contract without nested members
keeps its hash, and the hash written in a descriptor that has instance rows is
the one `catalog_hash` computes. A change to any source package of a unit that
an interface of the unit reaches changes the unit's hash. A port opened for the
whole catalog then fails the catalog check of a face until it is rebuilt. A port
that a runtime opens for one interface can still be accepted by the interface
hash. ADR-0014 decision 15 is the full rule, with the determinism rule for the
binary and the reason the canonical JSON is not the input. The unit has one
catalog identity. The schema hash driftsys/ridl#275 asked for is this hash, so
it does not depend on which wire schema a build emits.

**The compatible catalogs.** The hash identifies one catalog exactly. Beside it,
the descriptor and the codegen model list the earlier hashes the toolchain
judged compatible or carried over unchanged with the current catalog, so that a
provider can accept an `attach` that names one of them (frame specification
§6.1). The list is not an input of the hash, and a test checks that two builds
differing only in the list have the same hash. The rule is
[ADR-0014](../decisions/ADR-0014-ir-encodings.md) decision 15, amended
2026-10-09, 2026-10-10, 2026-11-03, 2026-12-31 and 2027-01-01, as built:

- **The chain file.** `ridl baseline` writes `<unit>.catalogs` beside the
  snapshots, one per unit with an interface shape: a header line that starts
  with `#`, the rule marker `# history rules: 1`, then one lowercase hexadecimal
  hash per line, newest first, no hash twice. Without the marker, only the first
  hash is trusted. The writer emits UTF-8 without a byte order mark. The reader
  ignores one leading mark (U+FEFF). A file containing only that mark has an
  empty history. Any other mark outside a comment line makes the file malformed.
  A line may end with CRLF, as a checkout with `core.autocrlf` writes it. No
  other padding is accepted. `ridl baseline` computes the first hash over the
  build's scope (`catalog_scope`), so it equals the hash that
  `ridl build --emit catalog` writes. The following lines are copied from the
  file of the replaced baseline, as they are, when the unit's verdict from the
  replaced snapshots to the fresh ones is `Compatible` or `Identical`, each
  compatible change composes and each clause name is proved, or when the new
  hash is the first hash of that file. Both cases require remote evidence
  meeting [ADR-0031](../decisions/ADR-0031-podbuf-projection-rules.md) decision
  13 and no proved podbuf break for the unit. A proved podbuf break restarts the
  affected chain even at the same hash, and so does a remote struct held inline
  that became another kind of declaration. The
  [CLI reference](../book/cli-reference.md#ridl-baseline) owns the recovery
  procedure for affected units, including type-only units. A changed hash with a
  breaking or non-composing compatible change also restarts the chain, and so
  does a changed hash when a snapshot without clause trees does not prove what a
  name of a contract clause meant (ADR-0014 decision 15). A unit with no
  snapshot in the replaced baseline or no file starts with the one new hash. A
  hash recorded at publication is never recomputed from a snapshot. The file of
  a unit with a snapshot in the replaced baseline is read, and one that cannot
  be read or parsed stops the publication, exit 2, naming the file and the line;
  the file of a unit with no such snapshot is not read.
- **A chain is carried only when its head describes the snapshots beside it.**
  Before any of the rules above carries a file, its first hash is compared with
  the hash recomputed from the replaced baseline's own snapshots and context of
  the unit. When the two differ, the file does not describe the baseline it sits
  in — a partially hand-edited baseline, for instance, where a unit's root
  package snapshot was deleted and a sub-package snapshot left behind — and the
  chain restarts from the one new hash. Restarting is the safe direction: the
  cost is that a toolchain change that moves the hash restarts every chain once,
  and the gain is that no hash is carried past a breaking change the edit hid.
  This is a check on the pair, not a recorded value, so the rule above stands:
  the hashes that are carried are still read from the file and never recomputed.
  `ridl build` applies the same check to the published baseline it reads
  (driftsys/ridl#808).
- **The verdict is per unit.** `ridl_diff::unit_verdict` takes the maximum
  verdict over the changes of a `DiffReport` that concern the unit: a change in
  one of the unit's source packages, on either side, or in a declaration that an
  interface of the unit reaches (`reachable_decls`), on either side. A breaking
  change in a declaration the unit does not reach leaves the unit's chain
  intact. `ridl diff`'s own report and exit code are unchanged. `ridl baseline`
  and `ridl build` judge the report for every supported encoding, as
  [ADR-0031](../decisions/ADR-0031-podbuf-projection-rules.md) decision 13
  states.
- **Publication order.** After both publication gates pass, histories are
  written into the staging directory. `publish_baseline` discards staged system
  dumps, which are not baseline artifacts. For an existing destination,
  `baseline::replace_preserving` reserves a sibling `baseline.previous.N` backup
  and writes its path into `.baseline.transaction` beside the baseline. For each
  fresh managed file, it first hard-links any old file to the backup (falling
  back to copying a regular file if linking fails), then atomically renames the
  fresh file over its destination. Non-context files are installed in filename
  order, then `context.json`, then stale managed files are moved to the backup.
  Unrelated entries stay in place. A failure attempts rollback; incomplete
  rollback retains the marker, staging files and backup. A crash leaves the
  marker, and the next `ridl baseline` refuses until the operator restores or
  inspects the files and removes it. Marker cleanup failure after publication
  also causes that refusal. A proved break, repair or reset retains the backup;
  ordinary compatible publication removes only its own backup. Cleanup failure
  warns without failing the committed publication. First publication to an
  absent destination renames the staging directory into place. Replacement is
  atomic per file, not across the complete baseline.
- **The build emits the list.** `ridl build` computes it when the build writes a
  catalog descriptor or generates code, from the build's own checked packages
  through `ridlc::run_build_computing_hashes` (`ridlc::run_build_with` takes a
  ready list of catalogs); `ridlc` reads no baseline (ADR-0008 decisions 9 and
  14), and `ridlc build` writes an empty list. For each unit that has an
  interface shape and a package in the baseline, `ridl build` reads the unit's
  `<unit>.catalogs` file and lists its hashes, less the current catalog's hash,
  when the unit's verdict from the baseline to the tree is `Compatible` or
  `Identical`, each compatible change composes and each clause name is proved,
  or when the current catalog's hash is the file's first hash. Only the first
  hash is eligible without the rule marker. Both cases require remote evidence
  meeting [ADR-0031](../decisions/ADR-0031-podbuf-projection-rules.md) decision
  13 and no proved podbuf break for the unit; decision 13 owns the evidence rule
  for affected units. The list is empty for a proved podbuf break, or for a
  remote struct held inline that became another kind of declaration, even when
  the hash is unchanged. It is also empty for a `Breaking` verdict, a
  non-composing compatible change or a clause name that the baseline does not
  prove, when the current hash is not the file's first hash, for a file whose
  first hash is not the hash recomputed from the baseline's own snapshots and
  context of the unit, for a workspace with no `.ridl/baseline/` directory or
  one holding no `.ir.json` snapshot, for a unit with no package in the baseline
  (a file left under its name is not read), and for a unit with no file. A tree
  with a proved podbuf break, or a changed catalog and a breaking or
  non-composing compatible change, is built with an empty list, and the recorded
  chain is not changed until the next publication. A baseline with at least one
  `<unit>.catalogs` or `<unit>.interfaces` file that cannot be loaded, and a
  file that cannot be read, are exit 2; a baseline with neither file is not
  loaded. A compile with an error diagnostic gets no list, and its baseline is
  not read. When the workspace names `[imports]` and a list is computed, the
  build prints a note that a unit's list covers the workspace's own packages
  only.
- **One runtime reads the list.** The generated face compares only its own
  `CATALOG` (ADR-0023 decision 8), and no generated code accepts an `attach` on
  the strength of the list. The frame specification (its As-built note and §6.1)
  names the descriptor as the source a providing runtime reads the list from;
  `ridl-transport-ws`, the one crate here that speaks the frame, accepts a
  listed hash when its embedder gives it a member table of the catalog, and
  applies the exact-match rule otherwise
  ([its design record](ridl-transport-ws.md), D-11).

It is computed in `ridl-ir`, not in `ridl-descriptor`, because three artifacts
carry it and `ridl-ir` is below all of them:

- the catalog descriptor, through `ridl_descriptor::hash`, which wraps
  `catalog_hash`, `reduced_unit` and `reachable_decls`;
- the codegen model's `Catalog.hash`, which the Rust backend writes into the
  `CATALOG` of every generated interface descriptor type. The Rust backend
  refuses a model whose hash is missing or is not 32 bytes long;
- each `Region` of the lowered system (`bytes hash = 3`).
  `ridl_sem::lower_system` leaves it empty and does not depend on
  `ridl-descriptor`. `ridlc` fills it in `embed_catalog_hashes`, called by
  `lower_workspace_system` (which `compile_workspace`, and so `ridl diff`, uses)
  and by `ridl build` whenever that build lowers the system — for a code emit,
  for a plugin, for `--deployment`, or for a system dump.

**One scope for every hash.** `catalog_scope` gives the descriptor and the
regions the same packages: every checked package of the build, the packages of
the remote units it resolves included, then `ridl.std` when a package references
it. `Emit::Catalog` is classed as a code emit for that reason, so a build with
`--emit catalog` alone keeps `ridl.std` in `others`, and its hash equals the
hash the Rust face carries. The system lowering of `ridl build` checks
`ridl.std` itself when a package references it and neither a code emit nor a
plugin checked it. A package that the list names twice is read once, so the hash
is the same whether or not a caller includes a package of the unit there a
second time. The hashes of a `<unit>.catalogs` file use the same scope; the
rules for computing and checking them are under the chain file above.

The golden test is `crates/ridl-descriptor/tests/golden_hash.rs`: it hashes the
corpus package's checked-in IR snapshot, its shapes numbered 1.. by the test,
and compares the result with a pinned value. The codegen-model corpus snapshots
in `crates/ridlc/tests/snapshots/` carry the hash of each corpus package as the
compiler builds it, which guards the compiler-driven changes the frozen snapshot
cannot see.

## The size states

Each payload carries a `max_sizes` list with one `MaxSize` row per encoding that
has a state. A row has `encoding` (`Proto3`, `FlatBuffers`, `ReprC`), `state`
(`Bounded` or `Unbounded`), `bytes` (a `uint32`, as in the codegen model) and
`cause` (the codegen model's `FbUnboundedCause`, member for member). That gives
three states per payload and encoding:

- **absent**: no row, because this toolchain computed no state;
- **bounded**: `bytes` is the maximum encoded size of the payload, envelope and
  framing excluded;
- **unbounded**: `bytes` is 0 and `cause` says why.

The states are `ridl_ir::projection::size`'s. The sizer is a projection, read by
this descriptor and by every other consumer of the same bound. It answers
`Bounded`, `Unbounded` with a cause, or `Absent` with a cause of its own, and
this descriptor writes no row for an absent state.

**The descriptor defines no wire shape.** Only a payload that is one named type
is sized, through the projection the wire backend emits:

- **FlatBuffers** is `ridl_ir::projection::flatbuffers::max_size`, the one
  implementation of the bound, which the Rust codec's `MAX_SIZE` is emitted from
  too ([`flatbuffers-codec.md`](flatbuffers-codec.md)). It is called over the
  projection's `Packages` rooted at the declaring package (`Ctx::packages_for`),
  so a bare name inside an imported declaration resolves in that package. When
  `max_size` answers `None`, the row is `Unbounded` with the cause from
  `ridl_ir::codegen::fb_unbounded`, the function the codegen model uses. The row
  is absent for a name that does not resolve or a declaration with no root
  table.
- **proto3** follows ADR-0017. A row is present for a struct, a union, a named
  scalar, an enum set or an enum payload, and a row that is present is always
  `Bounded`: typl bounds every collection, so proto3 has no unbounded state. A
  named scalar that no proto3 leaf bounds (a `string` or `bytes` with no length
  bound, an integer, float or unit type def with no width, a type def with no
  backing) has no row. A named scalar, an enum set and an enum are inlined into
  a field that uses them, but each also has a root message
  `<Name>Box { <type> value = 1; }` that a codec can encode, and the row is the
  bound of that box. The row is also absent when a member is one the proto
  backend refuses (a map key outside the integral and string scalars, a map
  value that is an array or a map, an optional array or map field of a struct or
  a tuple, an enum value outside int32 (a live value requires hand-built IR,
  since TYPL-225 rejects it in source; a `reserved` value remains legal in
  source), a field number protobuf reserves or exceeds), when a member has no
  proto3 bound (a `string` or `bytes` with no length bound, an integer, float or
  unit type def with no width, a type def with no backing), when the nesting
  passes `MAX_DEPTH`, or when the bound overflows `u64` or exceeds `u32::MAX`.
  The rustdoc of `state` in `crates/ridl-ir/src/projection/size/proto3.rs` has
  the full list. The proto3 sizer counts tags and varint widths at their
  maximum, and remembers each named struct and union it has sized within one
  call, so a type that several paths share is walked once.
- **podbuf** is sized by `ridl_ir::projection::podbuf::max_size`, the one
  implementation of the bound. A request of several parameters has no row, as in
  the other two encodings.

**Absent by shape.** The response payload of a stream reply (`<T>`), a request
of zero or of several non-stream parameters, and an inline `T | E` reply have no
rows in any column, until a codec defines their encoding. The element of a
stream carries its rows in its `StreamPayload` entry under `Elements`; `Bytes`
and `Text` have none. A payload `T?` is sized as `T`.

**Strings.** A `string [min..max]` bound counts Unicode scalar values, and its
byte capacity is four bytes per scalar value (`string_max_bytes`), in both
columns. A `matches` pattern does not narrow it. The checker and the generated
Rust code now agree on I-Regexp whole-value matching (driftsys/ridl#597);
deriving a smaller byte capacity from an ASCII-only pattern remains open
(driftsys/ridl#665). A `string` or `bytes` with no `len_max` has no bound in
either column, as in `max_size`. A compiled package always carries `len_max`.

The Rust backend's `Payload<FlatBuffers>::MAX_SIZE` is the codegen model's
`Payload.flatbuffers_max_size`, the same `max_size` value. Its
`Payload<Proto3>::MAX_SIZE` (since 2026-10-20) is the proto3 state the codegen
model carries for the payload's root message: `Declaration.proto3` for a
declaration, and the interaction's `request_sizes.proto3` or
`reply_sizes.proto3` for an induced argument or reply tuple. Only a `Bounded`
state gives a codec: a state that is absent, whatever its cause (`NoBound`,
`Overflow`, `RefusedMember` or `Unresolved`), is a generation error that names
the declaration and the cause, as the FlatBuffers codec refuses a type with no
finite bound, and for an induced tuple is a skip of its interface with a note,
as the FlatBuffers codec skips one ([the proto3 codec record](proto3-codec.md)).
The sizer gives a type whose only problem is a member with no finite bound
`NoBound`, and one whose bound does not fit `Overflow`, not `RefusedMember`, so
this descriptor, the model and the refusal name the same cause.

**The codegen model carries the same states.** The model (`ridl.codegen.v1`)
writes a `PayloadSizes` message, one `SizeState` per encoding, on every payload
and on the request of every command and query and the reply of every query. It
differs from the descriptor in one respect: the descriptor writes no row for an
absent state, and the model writes the state, `absent` with an `AbsentCause`
(the sizer's own causes, unchanged), so that a plugin can tell a shape that no
codec defines from a toolchain too old to report a size. A query whose reply has
no return type takes the same absent state, with the cause
`ABSENT_CAUSE_ENCODING_UNDEFINED`. Each `Declaration` also carries `proto3`
(field 24, since 2026-10-20), the proto3 state of the declaration's root message
— its own message for a struct or a union, its `<Name>Box` message for a named
scalar, an enum and an enum set — and none on a constant; it is the
per-declaration counterpart of `FbRoot.max_size`. The model sums these states
into two totals, both per encoding:

- **`Interaction.reservation`** is the saturating `u64` sum, in bytes, of the
  bounded sizes of the member's payloads, in order: a signal or an event has its
  one payload, a command has its request, and a query has its request and then
  its reply. A fixed member counts no payload and reserves 0 whatever its
  payload, which is what the runtime's row carries for it (driftsys/ridl#852).
  The first payload whose state is not bounded makes the reservation `unsized`,
  naming `<member>.<role>: <payload>`, where `<payload>` is the type's reference
  when the payload is one named type and otherwise what the shape is — a kind
  word, a parameter list or `()`. A member of a kind this toolchain does not
  know is `unsized` naming `<member>: no known payload shape`, never summed as
  zero. The field's own comment in `ridl/codegen/v1/model.proto` lists every
  shape.
- **`Interface.table_budget`** is the saturating sum of the reservations of the
  live members in `MEMBERS` order. It is `unsized`, naming the first member
  whose reservation is unsized. A tombstone does not count, and an interface
  with no live member has a budget of zero bytes.

The runtime computes the corresponding two sums over the interface's `Sizes<E>`
table: `ridl_rt::contract::reservation::<X, E>()` for a member `X`, and
`ridl_rt::contract::table_budget::<I, E>()` for an interface `I`. The model
states its sums per wire encoding, so a plugin reads them without walking the
members itself.

The two sides agree for a `fixed` member: the runtime row of a `fixed` is `0`,
because a fixed value is never in flight, and the model's reservation and table
budget count it as `0` for the same reason, whatever its payload
(driftsys/ridl#852). For every other kind of member the two sides agree only
where the runtime holds the same per-payload sizes the model holds. Since
2026-10-20 the Rust backend emits a `Sizes<E>` table for each encoding the
package carries, FlatBuffers and proto3, and each table's rows are built from
the `MAX_SIZE` the codec emitted from the model's state, so both columns have a
runtime counterpart. A declaration with no proto3 bound refuses the package
under proto3, and an induced tuple with none skips its interface and its table,
so no `Sizes<Proto3>` row stands where the model's reservation is `unsized`. The
catalog descriptor this record describes is a different artifact, and it writes
a proto3 row too (`lower.rs` in `ridl-descriptor`).

## Verification before access, and `ridl describe`

`ridl_descriptor::verify(bytes)` is the only entry to a read. It checks, in this
order: at least 8 bytes (`TooShort`), the identifier at bytes 4..8
(`WrongIdentifier`), the root table and its `version` (`WrongVersion` for any
version but `SCHEMA_VERSION`), and then a walk that reads every field of every
table, vector and string once through the checked accessors (`Invalid`). A
buffer that fails any step is rejected as a whole. A view `verify` returns
cannot fail a later read on a malformed offset.

`ridl describe <PATH>` reads the file, verifies it, and prints the JSON that
`ridl_descriptor::describe::to_json` builds, pretty-printed. Every failure exits
2 with `error: <path>: <cause>` (ADR-0010 decision 1): a missing or unreadable
path, a file that is not a catalog descriptor, a version this toolchain does not
read, a malformed buffer, and a failed write to stdout, such as a pipe whose
reader has gone.

The JSON uses the schema's field names as keys, enum members by name, `hash` as
an array of bytes, and every field of a `MaxSize` row, defaults included. It is
**not** the view `flatc --json --strict-json --defaults-json` prints, in three
ways:

- the keys are in alphabetical order, because the workspace's `serde_json` has
  no `preserve_order` feature, and turning it on would change the key order of
  every other JSON writer in the workspace through feature unification;
- an absent `timing`, `min_us`, `max_us`, `limit` or stream `element` is `null`,
  and an absent `streams` or `compatible` of the catalog is `[]`, where `flatc`
  omits the field;
- an entry of `compatible` is an array of bytes, where `flatc` prints a table
  with the key `hash`.

An excerpt of the corpus snapshot
(`crates/ridl/tests/snapshots/describe_cli__corpus_catalog.snap`):

```json
{
  "kind": "Signal",
  "limit": null,
  "name": "currentSpeed",
  "ordinal": 1,
  "payloads": [
    {
      "max_sizes": [
        {
          "bytes": 5,
          "cause": "Unspecified",
          "encoding": "Proto3",
          "state": "Bounded"
        },
        {
          "bytes": 46,
          "cause": "Unspecified",
          "encoding": "FlatBuffers",
          "state": "Bounded"
        }
      ],
      "role": "value",
      "type_name": "Speed"
    }
  ],
  "timing": {
    "max_us": "10000",
    "min_us": "10000",
    "mode": "StrictPeriodic"
  }
}
```

`Speed` is a named scalar, so its proto3 row is the bound of its box message
`SpeedBox`, 5 bytes.

## The port's catalog check

The generated face compares the port's catalog with the interface's `CATALOG`
once per binding (ADR-0023 decision 8). `Bind::new` of `Client<P>` and of
`Publisher<W>` makes the comparison before it stores the port, and `serve` makes
it on its handler port before it calls `Handler::serve`. The blocking client and
the blocking `serve` make it through the async ones. The comparison is
`CatalogRef` equality: the unit name and the catalog hash. A mismatch panics
with a message that names the interface, the catalog the face was generated
from, and the catalog the port is attached to. `check_catalog`, both `Bind::new`
methods and `serve` are `#[track_caller]`, so the panic reports the program's
binding call. A program that must not panic compares
`port.catalog() == <Iface as Interface>::CATALOG` itself before it binds.

## Tests

| What                                                                                | Where                                                                                                 |
| ----------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------- |
| The schema round trip, and the planus header behaviour `finish` works around        | `crates/ridl-descriptor/tests/round_trip.rs`                                                          |
| The verifier: short, foreign, wrong version, truncated, flipped, every walked field | `crates/ridl-descriptor/tests/verify.rs`                                                              |
| What the lowering writes, per kind and shape; stable bytes across runs              | `crates/ridl-descriptor/tests/lower.rs`                                                               |
| The pinned corpus hash                                                              | `crates/ridl-descriptor/tests/golden_hash.rs`                                                         |
| Every `MAX_SIZE` the Rust backend writes equals the descriptor's FlatBuffers bound  | `crates/ridl-descriptor/tests/codec_agreement.rs`                                                     |
| The two size states, the leaf model, the string capacity                            | unit tests in `crates/ridl-ir/src/projection/size.rs` and `size/`                                     |
| The JSON view                                                                       | unit tests in `crates/ridl-descriptor/src/describe.rs`                                                |
| The emit, the hash equal to the face's, and `ridl describe` (exit codes, snapshot)  | `crates/ridl/tests/describe_cli.rs`                                                                   |
| The hash does not depend on which wire schema a build emits (driftsys/ridl#275)     | `crates/ridl/tests/facade.rs`                                                                         |
| Each region carries its catalog's hash, `ridl.std` included                         | `crates/ridlc/tests/cli.rs`                                                                           |
| The catalog check in the emitted face, and its panics                               | `crates/ridl-backend-rust/tests/face_generation.rs`, `tests/interaction_face.rs`                      |
| The planus boundary                                                                 | `xtask/tests/oracle_boundary.rs`                                                                      |
| The `<unit>.interfaces` format                                                      | unit tests in `crates/ridl-core/src/catalog_history.rs`                                               |
| The changes that concern one interface                                              | unit tests in `crates/ridl-diff/src/interface_verdict.rs`                                             |
| The interface histories, and the acceptance vectors over the real commands          | `crates/ridl/tests/interface_history.rs`; `crates/ridl-descriptor/vectors/history.json`               |
| The `<unit>.catalogs` format: header, order, a bad line, a duplicate                | unit tests in `crates/ridl-core/src/catalog_history.rs`                                               |
| The unit verdict: the unit's packages, a reached declaration, an unreached break    | unit tests in `crates/ridl-diff/src/unit_verdict.rs`                                                  |
| The chain at publication, the publication order, the build's list, the empty cases  | `crates/ridl/tests/catalog_chain.rs`                                                                  |
| The list in the descriptor, in the model, and the empty list `ridlc build` writes   | `crates/ridl-descriptor/tests/lower.rs`, `verify.rs`; `crates/ridlc/tests/cli.rs`, `codegen_model.rs` |
| The accessors match the schema                                                      | `xtask/src/descriptor.rs`                                                                             |

The FlatBuffers bound is also checked against an encoder: the round trip in
`crates/ridl-backend-rust/tests/flatbuffers_roundtrip.rs` encodes the largest
legal value within `MAX_SIZE`, and `codec_agreement.rs` ties `MAX_SIZE` to the
descriptor. Since 2026-10-20 the proto3 bound is checked against an encoder too:
`max_size_is_the_shared_bound` in
`crates/ridl-backend-rust/tests/proto3_roundtrip.rs` pins each emitted
`MAX_SIZE` to the sizer's number, and `the_worst_case_value_fits_max_size` in
`proto3_conformance.rs` encodes a worst-case value of every fixture message
within it.

## The design's decisions, as built

The archived design note keeps each decision's full reasoning. The table gives
the status in the code and the rejected alternatives in short form.

| Decision                                                     | As built                                                                                                                                                                                                                                                                                          | Rejected                                                                                                                                                                      |
| ------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| D-1 Two descriptors; the system descriptor is self-contained | Built: a catalog descriptor for every unit with an interface shape, and the system descriptor as the deployment descriptor ([`deployment-descriptor.md`](deployment-descriptor.md)).                                                                                                              | A system descriptor that references catalogs by hash only; one file per machine.                                                                                              |
| D-2 Descriptors are FlatBuffers; the IR stays protobuf       | Built. ADR-0014 is unchanged for the IR.                                                                                                                                                                                                                                                          | Protobuf descriptors; JSON or TOML as the artifact; both encodings.                                                                                                           |
| D-3 Hand-written, versioned, append-only schemas             | Built for both schemas, `catalog.fbs` and `deployment.fbs`. The CI check that compiles the schemas with both `flatc` and `flatcc` is not built; it waits for a C engine.                                                                                                                          | A descriptor schema generated from the IR schema.                                                                                                                             |
| D-4 What the catalog descriptor contains                     | Built, as "What a catalog contains" states, including the `compatible` list appended to the catalog table. Of the member's bounds and quality-of-service terms, the timing and the optional payload limit are carried, and so is the `streams` list of each member.                               | —                                                                                                                                                                             |
| D-5 What the system descriptor contains                      | Built as the deployment descriptor; see [`deployment-descriptor.md`](deployment-descriptor.md), "What a deployment descriptor contains".                                                                                                                                                          | —                                                                                                                                                                             |
| D-6 A size state per payload and encoding                    | Built for proto3, FlatBuffers and podbuf, as "The size states" states. The max-size conformance test is built for FlatBuffers and, since 2026-10-20, for proto3.                                                                                                                                  | One number per payload; a number per type rather than per interaction; an induced message, request message or `ok`/`err` union for a payload that is not a struct or a union. |
| D-7 Not in version 1                                         | Holds: no `.bfbs` payload layouts, no transport per crossing, no envelope or framing overhead.                                                                                                                                                                                                    | —                                                                                                                                                                             |
| D-8 Readers verify before access                             | Built: `verify`, and `ridl describe` exits 2 with the cause named.                                                                                                                                                                                                                                | —                                                                                                                                                                             |
| D-9 Emission and inspection                                  | The catalog emit, the deployment emit and `ridl describe` are built. `ridl describe`'s view differs from `flatc`'s in key order and in `null` for an absent field, where the design said the two views are the same.                                                                              | —                                                                                                                                                                             |
| D-10 Generated code keeps its identity table                 | Built: each generated interface descriptor type carries `CATALOG` (the unit name and the unit's catalog hash), `NUMBER` (the number in the unit) and `PROVISIONAL`, and the face checks the catalog. A runtime's node descriptor derived from a deployment descriptor is outside this repository. | —                                                                                                                                                                             |

### Not built

- **Payload layouts** as a `.bfbs` reflection schema (D-7).
- **The cross-compiler check** of the schemas with `flatc` and `flatcc` (D-3).

For these, the archived design note is the record of the agreed direction.

## Open items and debt

| Item                                                                                                                                                                                                                                          | Issue              |
| --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------ |
| Narrow a string's byte capacity from an ASCII-only `matches` pattern; #597 is implemented, #665 remains open                                                                                                                                  | driftsys/ridl#665  |
| Streams (ridl §12): [D-30](ridl-transport-ws.md) records the WebSocket server's upload support; [D-23](ridl-transport-ws-ts.md) records the TypeScript methods and their limits. The Rust face omits calls with two or more stream parameters | driftsys/ridl#1224 |
| debt(ridl-descriptor): Windows schema paths and an unpinned guard in the schema tooling                                                                                                                                                       | driftsys/ridl#670  |
| debt: review follow-ups — one name resolver, one proto3 width table                                                                                                                                                                           | driftsys/ridl#684  |
| debt: review follow-ups — shared proto3 refusal rules (all but `optional_repeated`), agreement tests                                                                                                                                          | driftsys/ridl#690  |
| debt: deferred review items from PR #692 (the lowering and the catalog check)                                                                                                                                                                 | driftsys/ridl#693  |
| debt: deferred review items from PR #696 (ridl describe)                                                                                                                                                                                      | driftsys/ridl#697  |
| debt: deferred review items from PR #699 (the catalog hash per region)                                                                                                                                                                        | driftsys/ridl#701  |

The stream port and descriptors cover every stream form. Over `ridl-loopback`,
the Rust face carries reply streams of named elements, bytes and text, commands
with one stream parameter, and queries with one stream parameter and a plain or
named-element streamed reply. Calls with two or more stream parameters remain
outside the face (driftsys/ridl#1224); their descriptor rows are still emitted.
The [interaction-face record](interaction-face.md#stream-forms) gives the
methods and the remaining combinations.

## Trace

- Roadmap: [`../ROADMAP.md`](../ROADMAP.md)
- Decisions: [ADR-0014](../decisions/ADR-0014-ir-encodings.md) decisions 4 and
  15,
  [ADR-0020](../decisions/ADR-0020-third-encoding-runtime-layering-and-plugin-system.md)
  decision 5, [ADR-0023](../decisions/ADR-0023-interaction-face-generation.md)
  decision 8, [ADR-0010](../decisions/ADR-0010-cli-conventions.md),
  [ADR-0022](../decisions/ADR-0022-rsdl-system-in-the-ir.md) decision 7,
  [ADR-0017](../decisions/ADR-0017-proto3-projection-rules.md),
  [ADR-0019](../decisions/ADR-0019-flatbuffers-projection-rules.md) decision 8
- Design records: [`flatbuffers-codec.md`](flatbuffers-codec.md),
  [`ridl-rt.md`](ridl-rt.md), [`interaction-face.md`](interaction-face.md)
- The reasoning, the plan and the lane:
  [`../archive/2026-09-13-runtime-descriptors-design.md`](../archive/2026-09-13-runtime-descriptors-design.md),
  [`../archive/2026-09-13-catalog-descriptor-plan.md`](../archive/2026-09-13-catalog-descriptor-plan.md)
  and
  [`../archive/2026-10-03-lane-e16-catalog-descriptor-driver.md`](../archive/2026-10-03-lane-e16-catalog-descriptor-driver.md)

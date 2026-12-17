# ADR-0022 — The rsdl system in the IR: its artifact, the build gate, and `ridl diff` at the system

## Status

Accepted — 2026-09-18. Scope: the decisions the rsdl implementation needed that
the rsdl language reference does not settle — where the lowered system lives,
what artifact carries it, which facts of rsdl §13 the IR states and which it
does not, how `ridl build` gates on an error that blocks one deployment only,
and how `ridl diff` reports a change that carries no verdict. It binds the IR
every later consumer reads — including the deployment descriptor of the runtime
descriptors design — the `ridl build` contract, and `ridl diff`.

Written from lane B of the 2026-09-13 step-1 coordination (driftsys/ridl#328),
which built rsdl's parser, checks, lowering and `ridl diff` support (stories
E6.12 to E6.16, E6.18 and E6.19). The reasoning trail and the task-by-task
sequence are
[`docs/archive/2026-09-15-rsdl-plan.md`](../archive/2026-09-15-rsdl-plan.md);
the implementation as built is described in
[the rsdl implementation technote](../technotes/rsdl-implementation.md).

Sebastien delegated the plan's decisions P-B1 to P-B9 to the lane driver on
2026-09-15 and confirmed decision 8 below on 2026-09-17.

Amended 2026-10-04 by story E6.17 (driftsys/ridl#367): the work decision 7
deferred has landed. `Region` carries `bytes hash = 3`, and `ridlc` embeds the
catalog hash in each region (see the second note under decision 7).

Amended 2026-10-09 by the catalog-per-unit design: decisions 6 and 7 name the
unit, not the source package, as the owner of a catalog. A region is keyed on
the `unit` of the interface's IR package, and its interface names are catalog
names (`cluster.SpeedDisplay`), so a unit with several source packages has one
region.

Amended 2026-11-18 by [ADR-0034](ADR-0034-service-declaration-names.md)
decisions 2 and 8: decision 4 no longer tells an implicit component from a
declared one by case, and a service and an interface of one package cannot share
a name (see the note under decision 4).

It does not restate the rsdl language reference: §13 lists the facts the
lowering produces and §14 states the headings: placement changed and composition
changed carry no verdict, and instance number changed is breaking. This record
fixes the engineering choices those sections leave open.
[ADR-0014](ADR-0014-ir-encodings.md) decision 4 carries the artifact naming in
its 2026-09-18 amendment; decision 2 below states why it is written by the IR
dump emits and nothing more.

Amended 2026-10-05 by lane S's design (driftsys/ridl#715): decision 11 adds the
codegen request's deployment section as an emitter over `System`, the declared
sizing values as dedicated fields, and the moved boundary with the engine. It
amends ADR-0015 decision 21, ADR-0018 decision 12 and ADR-0020 decision 9.

Amended 2026-10-06 by the records of story E17.5 (driftsys/ridl#736): the note
under decision 3 is rewritten, because rsdl §13 now lists the declared sizing
values (driftsys/ridl#719). The note no longer states the two `sizing` fields as
a fact that §13 does not list.

Amended 2026-11-02 (driftsys/ridl#1176): decision 11 no longer leaves the system
descriptor unbuilt. Decision 12 records the deployment descriptor as the second
emitter over `System`; the record is
[`docs/design/deployment-descriptor.md`](../design/deployment-descriptor.md).

Amended again 2026-11-02 (driftsys/ridl#1179): decision 12 takes the instance
number from `instances.lock`; the lowered `System` gains `Component.numbers`,
and the codegen deployment section and the deployment descriptor carry `number`
and `provisional` for each instance. Decision 9 gains the heading "instance
number changed", the one system heading that carries a verdict: breaking.

Amended 2026-11-14 (driftsys/ridl#1389): decision 12's file name is lowercase.
The descriptor is written to `<package>.<name>.deployment.binfb` in ASCII
lowercase, or to `<file>.deployment.binfb` when the deployment sets the `file`
attribute (rsdl reference §3.4; RSDL-710 rejects a stem outside
`[a-z0-9]([a-z0-9._-]*[a-z0-9])?`, one that holds `..`, and one whose part
before the first `.` is a Windows reserved device name: `con`, `prn`, `aux`,
`nul`, `com1` to `com9`, `lpt1` to `lpt9`). The lowered `System` gains
`Deployment.file` (field 17), the stem as written, absent when the attribute is
absent. Two deployments whose file names are equal when case is ignored are
RSDL-711. The old mixed-case name is not written as well: on a case-insensitive
file system it is the same file.

Amended 2026-12-17 (driftsys/ridl#1527): decision 12 no longer says that the
descriptor adds only the `offers` and `maps` lists. The descriptor lists the
instances of nested interface members as `interfaces` rows read from the
embedded catalog, and adds their keys to `offers`; `routes` and `links` stay at
the outer interface, and the codegen deployment section does not change. The
record is
[`docs/design/deployment-descriptor.md`](../design/deployment-descriptor.md).

## Context

rsdl §13 states the lowering as facts and leaves their carrier open: "a
runtime's descriptor is an emitter over them and is specified with the runtime".
The toolchain still needed one carrier now, because three consumers already
exist — `ridl build`, `ridl diff` at the system, and the corpus snapshots — and
because
[the runtime descriptors design](../archive/2026-09-13-runtime-descriptors-design.md)
reads the facts rather than the source.

Two properties of the system made the choice harder than "add fields to the
package IR". A system is workspace-wide: one `system` per workspace (rsdl §1.5),
over packages that are each independently published, so it is not a package
fact. And its errors are not all equal: rsdl §13 makes an error in the closure
block every deployment, while an RSDL-7xx error blocks its own deployment only —
a gate `ridl build` did not have, because its rule was that any error writes
nothing.

## Decision

1. **The system facts live in the IR, in a `System` message of their own** (plan
   decision P-B1). `crates/ridl-ir/proto/ridl/ir/v2/system.proto`, package
   `ridl.ir.v2`, compiled by the same `protox` pass as `ir.proto`, with `System`
   as the root message. It is its own artifact beside the package IR, not a
   field of `Package`: a package is published on its own and a system is
   workspace-wide. This follows roadmap epic E6's exit criteria ("the IR carries
   …"); a runtime's system descriptor is a later emitter over this message, not
   a second lowering from source.

2. **The artifact is `<pkg.Name>.system.{json,txtpb,binpb}`, written by the
   three IR dump emits.** No new `--emit` value: `ir-json`, `ir-text` and
   `ir-binary` each write the system in their own encoding when the workspace
   declares one, through a second suffix table (`Emit::system_dump_suffix`)
   beside `Emit::ir_dump_suffix`, with the same wildcard-free `match`. The two
   tables stay separate because the `.system.` infix is load-bearing: `ridl`'s
   snapshot surface reads every `.ir.json` file as a package and `ridl baseline`
   publishes only those, so the infix is what keeps a system out of a baseline.
   The name cannot collide with a package artifact — a package name is lowercase
   and a system's qualified name ends in a CamelCase segment.
   [ADR-0014](ADR-0014-ir-encodings.md) decision 4's 2026-09-18 amendment
   records the naming on the encodings record.

3. **§13's facts and nothing else, with the closure stated once.** The closure
   facts are stated once and the per-deployment facts once per deployment that
   no RSDL-7xx error blocked. §13 lists the producers with the machine of each
   instance; a machine is a placement fact, so a `Producer` names the component
   and its instances and a reader takes the machines from
   `Deployment.placements`, which lists every instance. Nothing is lost and no
   fact is repeated. `tier` and `deprecated` are **not** lowered: they are
   rsdl-owned keys consumed into checks (rsdl §5, RSDL-901), and §13 lists
   neither. The model carries no doc comment for an rsdl declaration, so the
   message has no `doc` field.

   **Note (2026-10-05, decision 11).** `Deployment.sizing` and
   `Placement.sizing` carry the declared `depth`, `slots` and `budget` as
   dedicated fields. rsdl §13 lists them as "the sizing values", so the rule
   reads over §13 as written (driftsys/ridl#719).

4. **Identity in the message is by qualified name, with `inline` beside it.** A
   component is `pkg.Name`, or the owning service's dotted name for the implicit
   component (rsdl §6); the case of the last segment tells the two apart. A
   machine name is bare, scoped to its deployment (rsdl §3.5). Because the
   inline shape of `service cabin` and an `interface cabin` may be spelled the
   same in one package, `InterfaceRef` and `RegionInterface` carry an `inline`
   flag beside the name, which is the same distinction the lock draws with its
   `service:` prefix. A body line of a `system` or a `distribution` is a
   `MemberLine`, not a `Member`: in ridl a member is one typed interaction of an
   interface.

   **Amendment (2026-11-18, ADR-0034 decisions 2 and 8).** A service is declared
   with one `CamelCase` name, so the implicit component of a service is named by
   the service's global name, `pkg.Name`, as a declared component is, and case
   no longer tells the two apart: `Component.implicit` does. A service is a
   symbol of its package, so an inline shape and an interface of one package
   cannot share a name (TYPL-009). The `inline` flag on `InterfaceRef` and
   `RegionInterface` stays, with the lock's `service:` prefix, because it tells
   an inline shape from a declared interface without a lookup.

5. **The routing key is (catalog, interface number, member ordinal), and a
   `reserved` tombstone has no route.** ridl §11 counts a tombstone in the
   ordinal sequence and it holds its ordinal, but it is no member, and rsdl §13
   routes "every member of every interface" — so a tombstone produces no route
   and the member after it keeps its ordinal. A `fixed` member is a member and
   has a route. The routing table is per deployment, because its values are the
   producing instances with their machines, and routes are sorted by the key.
   The number and the provisional flag are read from the lowered package IR
   (`Interface.number`, `Interface.provisional`), never recomputed by rsdl.

6. **The region of an interface is the catalog of the unit that declares it,**
   not the unit of the owning service (rsdl §11). A unit is a manifest and the
   source packages in its tree ([ADR-0002](ADR-0002-module-system.md) §1), so
   the region is named after the unit and holds the interfaces of every source
   package of the unit, each under its catalog name. A region lists its
   interfaces in interface-number order and the regions are in catalog-name
   order. A grant is listed for **every** closure component, with an empty
   region list for a component that requires nothing, so the permission list is
   total over the closure rather than over the consumers.

7. **The region carries no catalog hash yet.** rsdl §13 makes the hash an input,
   computed by ridl over a catalog (a unit) and embedded here; the function that
   computes it (`ridl_descriptor::hash::catalog_hash`, driftsys/ridl#324) does
   not exist yet, so `Region` has **no hash field** and story E6.17 stays open.
   When it lands, the driver embeds the hash — `ridl_sem::rsdl::lower_system`
   must not depend on `ridl-descriptor` — and `Region` gains `bytes hash = 3`.
   The archived plan's Part B4 Task 9 is the record of that deferred work.

   **Note (2026-10-04, story E16.2, driftsys/ridl#378).** The function now
   exists: `ridl_ir::catalog_hash::catalog_hash`, re-exported as
   `ridl_descriptor::hash::catalog_hash` ([ADR-0014](ADR-0014-ir-encodings.md)
   decision 15). Story E6.17 no longer waits on it, and is still open: `Region`
   still has no hash field, and the driver does not yet embed one.

   **Note (2026-10-04, story E6.17, driftsys/ridl#367).** The field and the
   embedding exist. `Region` has `bytes hash = 3`. `ridl_sem::lower_system`
   leaves it empty and does not depend on `ridl-descriptor`. `ridlc` sets each
   region's hash with `ridl_ir::catalog_hash::catalog_hash`, over the same
   packages that `ridl build --emit catalog` gives the catalog descriptor, so a
   region's hash equals the hash in its catalog's descriptor.
   `compile_workspace` (and so `ridl diff`) and the corpus runner lower through
   `ridlc::lower_workspace_system`; `ridl build` lowers the system with
   `lower_system` and embeds the hashes through the same helpers, whenever the
   build runs a code emit or a plugin, is given `--deployment`, or writes a
   system dump. It reuses the `ridl.std` IR when a code emit or a plugin already
   checked it, and checks `ridl.std` itself when a package references it and
   only a deployment or a system dump needs the system
   (`crates/ridlc/src/lib.rs`, `wants_system` and `hash_std`).

8. **`ridl build` writes every artifact when the only errors are RSDL-7xx, and
   still exits 1** (plan decision P-B8, confirmed by Sebastien on 2026-09-17).
   The build's rule was that any error-severity diagnostic writes nothing. rsdl
   §13 narrows it: an RSDL-7xx error blocks the lowering of its own deployment
   only, so every package artifact and the system without that deployment are
   sound and are written. The exit code is unchanged — an error was reported, so
   the run exits 1, and [ADR-0010](ADR-0010-cli-conventions.md)'s `build` row
   still holds. Every other error — a closure error, a typl, ridl or MANI error
   — still writes nothing. `ridl baseline` keeps refusing on any error, so an
   RSDL-7xx error never publishes a baseline.

9. **`ridl diff` compares every package's contracts, then the system, and the
   system changes carry no verdict, except one** (plan decisions P-B5 and P-B9).
   The contract comparison is unchanged: every package of each side, by the ridl
   categories, and they alone decide the verdict and the exit code. Restricting
   it to the closure's reachable contracts would hide a breaking change to a
   published package this workspace does not use. The rsdl changes are listed
   after them under the two rsdl §14 headings — "placement changed" and
   "composition changed" — as a `SystemHeading` in `ridl_diff::system`, beside
   `Category` and never inside it, because a `Category` carries a verdict and
   these do not; `--explain` does not list them. The one exception is the
   heading "instance number changed" (rsdl §14): a changed locked instance
   number carries the verdict `breaking`, which enters the report verdict and
   the exit code. The rsdl reference §14 owns the compared system facts,
   including the registry's reported attributes and added or removed
   distributions. **Both sides must be source trees:** only a compiled workspace
   carries a lowered system, an `.ir.json` snapshot carries none, so
   `ridl diff .ridl/baseline .` lists no system change rather than reporting the
   whole system as added.

10. **The book holds exactly one `system` fence** (plan decision P-B3). The
    book-example harness stages the whole book as one workspace and now compiles
    `rsdl` fences, so an `rsdl` block names services declared in `ridl` blocks
    in any chapter. A workspace declares at most one `system` (RSDL-601), so a
    second `system` fence anywhere in the book fails the harness like any
    unallowed diagnostic — the harness adds no rule of its own. `AGENTS.md` and
    `CONTRIBUTING.md` state the rule for contributors.

11. **The codegen request's deployment section is an emitter over `System`, and
    the layout inputs live in the toolchain** (lane S, 2026-10-05,
    driftsys/ridl#715). A backend plugin computes a deployment's shared-memory
    and socket layouts from its `CodegenRequest` alone, so
    `ridl build --deployment NAME` lowers the selected deployment of `System`
    into `ridl.codegen.v1.Deployment` and attaches it to every package's
    request: the regions with their hash; the instances with their machine, the
    interfaces they offer and the catalogs they map; the channels with their
    producer and their consumer links, each link with its crossing, the encoding
    ADR-0020 decision 2 derives from the crossing, the depth of ADR-0015
    decision 21, and the `slots` and `budget` of rsdl's sizing keys; and the
    frame header and envelope sizes of the bindings the toolchain knows. This is
    the emitter decision 1 anticipated, with a backend rather than a runtime as
    its reader. `System` changes only to carry the declared sizing values,
    `Deployment.sizing` and `Placement.sizing`, as dedicated fields the way
    `instances` and `external` are, not as attribute-map entries. This narrows
    decision 3 (see its note). **The boundary with the engine moves.** The
    store, the seqlock, the ring and the scheduler stay parked as `ridl-engine`;
    the values they are sized from are tabulated here. The system descriptor
    file of the runtime descriptors design stayed unbuilt when this decision was
    taken; decision 12 builds it. The design note is
    `docs/archive/2026-10-05-layout-inputs-design.md`.

12. **The deployment descriptor is the second emitter over `System`**
    (2026-11-02, driftsys/ridl#1176). `--emit deployment` writes one FlatBuffers
    file per lowered deployment, `<package>.<Name>.deployment.binfb` (amended
    2026-11-14: the name is lowercase and the `file` attribute can replace the
    stem; see the amendment above), file identifier `RDLD`, with the catalog
    descriptor of every region embedded unchanged. It is a projection of
    `System`; the rules it adds are the `offers` and `maps` lists of an
    instance, whose outer keys it takes from the codegen deployment section so
    that the two emitters agree on them, and, amended 2026-12-17, the rows of
    the instances of nested interface members, which it reads from the embedded
    catalog, and the keys of those instances in `offers`, which the section does
    not hold. The instance number comes from `instances.lock`, which replaces
    the hand-typed placement key an earlier wording of this decision left to a
    runtime: `Instance` carries `number` and `provisional` in the codegen
    deployment section and in the descriptor, and `System` gains
    `Component.numbers`, one `InstanceNumber { instance, number, provisional }`
    per instance. A deployment that an RSDL-7xx error blocked has no file
    (decision 8). The record is
    [`docs/design/deployment-descriptor.md`](../design/deployment-descriptor.md).

## Consequences

- The IR has two root messages and two artifact families. A tool that reads "the
  IR" must say which: `Package` for contracts, `System` for who produces them,
  where each copy runs and how they link.
- A build whose only errors are RSDL-7xx now leaves artifacts on disk with a
  non-zero exit. Anything that treats exit 1 as "nothing was written" must be
  read again; `ridl baseline` already refuses on any error and is unaffected.
- `ridl diff`'s JSON output gains three optional keys, `placement_changed`,
  `composition_changed` and `instance_number_changed`, each left out when empty,
  so a report without a system change renders byte for byte as before.
- Since story E6.17 landed (2026-10-04), the system artifact carries the catalog
  hash of each region, so a consumer can check it against the hash in the
  catalog's descriptor.

## Open

1. **Story E6.17, the catalog hash per region** (decision 7). Closed 2026-10-04:
   `Region` carries the hash, and `ridlc` embeds it (see the second note under
   decision 7).
2. **Which system changes are breaking, and for whom** — the stability policy's
   question (roadmap E4.5a), which is why decision 9 reports the placement and
   composition changes with no verdict. A changed locked instance number is the
   one system change decision 9 already reports as breaking.
3. **Which backend claims which namespace** — RSDL-804 warns on every backend
   key until a backend can declare the keys it consumes, which waits for the
   plugin contract of
   [ADR-0020](ADR-0020-third-encoding-runtime-layering-and-plugin-system.md).
4. **A baseline that carries a system.** Decision 9 lists no system change when
   either side is a snapshot; a baseline that publishes a `.system.json`
   artifact would change that, and nothing yet requires it.

## Documents amended

| Document                                                                             | Change                                                                                                                                                                                        |
| ------------------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| [ADR-0014](ADR-0014-ir-encodings.md) decision 4                                      | a 2026-09-18 amendment names the system artifact and its three suffixes, and records that the `.system.` infix keeps it out of `.ir.json` snapshot detection (landed with the implementation) |
| [ADR-0015](ADR-0015-qos-absorption-and-rpc-bounds.md) decision 21                    | a 2026-10-05 amendment: the depth is tabulated into the request and declarable as an rsdl override (decision 11)                                                                              |
| [ADR-0018](ADR-0018-runtime-core-and-generated-surface.md) decision 12               | a 2026-10-05 amendment: which depth rule the toolchain evaluates, and the `depth`, `slots` and `budget` sources (decision 11)                                                                 |
| [ADR-0020](ADR-0020-third-encoding-runtime-layering-and-plugin-system.md) decision 9 | a 2026-10-05 amendment: the request carries the deployment section (decision 11)                                                                                                              |
| rsdl language reference §13                                                          | lists the declared sizing values among the lowered facts (decision 11, the note under decision 3); landed with driftsys/ridl#719                                                              |
| [ADR-0010](ADR-0010-cli-conventions.md) the `build` row                              | unchanged by decision 8 — the exit code is still 1 on any error; what is written on an RSDL-7xx error is stated here, since that row never stated what is written                             |

## References

- [`docs/archive/2026-09-15-rsdl-plan.md`](../archive/2026-09-15-rsdl-plan.md) —
  the implementation plan, with decisions P-B1 to P-B9 and the per-task
  decisions this record carries forward; read it as a plan, not as a description
  of the result
- [the rsdl implementation technote](../technotes/rsdl-implementation.md) — the
  checks, the lowering and the diff as built
- [rsdl language reference](../specification/rsdl-language-reference.md) — §13
  the facts, §14 the system headings, §11 grants and regions, §16 the
  diagnostics
- [ADR-0014](ADR-0014-ir-encodings.md) — the three encodings and the artifact
  names
- `crates/ridl-ir/proto/ridl/ir/v2/system.proto`,
  `crates/ridl-sem/src/rsdl/lower.rs`, `crates/ridl-diff/src/system.rs` — the
  message, the lowering and the diff as built

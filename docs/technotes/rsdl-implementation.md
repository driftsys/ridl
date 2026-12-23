# rsdl as built: the checks, the lowering and the diff

How rsdl is implemented in this workspace: the checks, the lowering and the
diff, which landed under the 2026-09-13 step-1 coordination (driftsys/ridl#328).
Informative: the normative records are
[the rsdl language reference](../specification/rsdl-language-reference.md) for
the language, and [ADR-0022](../decisions/ADR-0022-rsdl-system-in-the-ir.md) for
the IR carrier, the build gate and the diff. The plan the implementation
followed, with its task sequence, is
[`docs/archive/2026-09-15-rsdl-plan.md`](../archive/2026-09-15-rsdl-plan.md).

## One workspace-level query, not a per-package pass

`.rsdl` is a third profile of the one family grammar: the parser gains the five
declarations, and the checks are a single salsa query,
`ridl_sem::check_system(db, ws, std)`, over every `.rsdl` file of the workspace.
Every driver that reports diagnostics — `ridlc`, which `ridl check` and the
`ridl_check` MCP tool share, the language server, and the corpus runner — calls
it through `ridl_sem::check_workspace`, which runs this query, so a
workspace-wide diagnostic reaches every face.

It is workspace-level because the closure is (rsdl §3.1): a component declared
in one package offers a service declared in another and is placed by a
`deployment` declared in a third, so no per-package pass can see a closure. The
package checks (`check_package`) are unchanged by rsdl. The dependency between
the two queries runs one way: the rsdl query reads the package resolver to bind
a reference in a member line, and reads the package IR of each interface a
`requires` line names, or of the package of the service an inline-shape line
names (`check_package(..).ir`), for the resolved timing of its events, which is
what the depth warnings RSDL-805 and RSDL-806 compare a declared `depth`
against. `check_package` never reads the rsdl query. The IR read is skipped when
no deployment can be checked — none is declared, or every one is blocked by an
RSDL-7xx error — and salsa memoises it otherwise, so a `.rsdl` edit does not
re-run the package checks of any other package. A `.rsdl` file is a package
file, so an edit re-runs the checks of its own package.

The query returns `CheckedSystem`, the collected model with its diagnostics.
Every entry in the model carries the source site it is written at, which is what
lets the language server report, hover and navigate over the same model the
compiler checks, with no second parse.

Two things in the model are **not** in any source file:

- **the implicit component** (rsdl §6) — a lone service that no `component`
  declares stands for a component of its own, and it exists as a model entry
  with the service's global name as its identity;
- **the unit instance** (rsdl §7) — a component that declares no `instances` has
  exactly one, named `Unit` (`ridl_sem::rsdl::UNIT_INSTANCE`). `Unit` is never
  written in source; a written `Unit` is kept in the model only so that its
  diagnostic, RSDL-307, can report it.

Both are model entries rather than synthesized source, so a diagnostic about
either reports against the line that implies it.

## RSDL-804 is raised by the drivers

`check_system` cannot raise RSDL-804 — a backend key whose namespace no
configured backend claims — because the query does not know which backends are
configured. The check is a separate function,
`ridl_sem::unclaimed_backend_keys(db, system, claimed, sources)`, which takes
the claimed namespaces as a parameter, and each driver calls it: `ridlc`, the
language server, and the corpus runner.

Today every one of them passes the empty set, because no backend declares the
keys it consumes until the plugin contract of
[ADR-0020](../decisions/ADR-0020-third-encoding-runtime-layering-and-plugin-system.md)
exists. So every backend key in an rsdl file draws the warning, and the key is
carried into the IR either way — the warning never blocks (rsdl §13).

## The lowering is a plain function over the checked model

`ridl_sem::lower_system(system: &CheckedSystem, packages: &[&v2::Package],
numbering: &InstanceNumbering) -> Option<v2::System>`
is a plain function, not a salsa query. Only `ridlc` and `ridl diff` lower, once
per command run and after every query has returned; the language server never
lowers, so nothing would reuse a memoized result.

It reads the lowered package IR as its second argument, because rsdl §13's
inputs from outside rsdl live there: each interface's number and provisional
flag (`Interface.number`, `Interface.provisional`, from the unit's lock) and
each member's ordinal (`Decl.ordinal`, ridl §11). Its third argument is the
instance numbering of `number_instances`, which gives each instance its number
and provisional flag (`Component.numbers`). An interface is found by identity
through `Package::shapes()`, the walk that sees an inline shape;
`Package.interfaces` alone misses one.

**Gating** is the function's own, and it is rsdl §13's:

- an error in the closure blocks every deployment, so the function returns
  `None` when `CheckedSystem::closure_has_errors` is set, or when
  `InstanceNumbering::overflow` is not empty (RSDL-315);
- an RSDL-7xx error blocks its own deployment only, which
  `DeploymentPlacement::has_errors` records, as does a deployment whose closure
  was never placed with no RSDL-7xx error raised for it: that deployment is left
  out of `System.deployments`, and the IR carries no marker for it — the
  diagnostic is the record;
- a warning never blocks;
- a workspace that declares no `system` lowers nothing, which is also `None`.

**Orderings are fixed** so that a reordering of the source does not reorder the
IR: placements are listed in closure order then instance order, links in
`requires` order then consumer-instance then producer-instance order, routes by
their key, regions by catalog name and their interfaces by interface number,
installation machines in declaration order, and dependencies by qualified name.

The crossing kind of a link is computed in the lowering, not in the placement
pass: same machine when the two placements name one machine, otherwise off-board
when either machine is `external`, otherwise different machine (rsdl §10). The
surface set holds the link itself with its direction, read from which endpoint's
component is `external` — the flag, not the machine, defines the boundary.

## What the pipeline writes

`ridlc::compile_workspace` lowers the system and returns it on
`WorkspaceOutput::system`, so a consumer of a compiled workspace — `ridl diff` —
reads the facts rather than lowering again.

**The catalog hash per region** (driftsys/ridl#367). rsdl §13 lists the catalog
hash of every catalog in the region map as an input that ridl computes and rsdl
never computes. `ridl_sem::lower_system` therefore leaves `Region.hash` empty
and does not depend on `ridl-descriptor`. `ridlc` sets each region's hash with
`ridl_ir::catalog_hash::catalog_hash` (ADR-0014 decision 15), through one
helper, `embed_catalog_hashes`. `compile_workspace` and the corpus runner lower
through `ridlc::lower_workspace_system`; `ridl build` lowers with `lower_system`
and calls `embed_catalog_hashes` directly, once, whenever the build needs the
system at all — for a code emit, for a plugin, for `--deployment`, or for a
system dump. It reuses the `ridl.std` IR when a code emit already checked it,
and checks `ridl.std` itself when a package references it and no code emit ran.
Every lowered system the toolchain returns or writes therefore carries its
hashes. The hash is computed over the region's unit and the same package list
`ridl build --emit catalog` gives `ridl_descriptor::lower`, built by one helper,
`catalog_scope`: every checked package of the workspace, then `ridl.std` when a
package of the workspace references it. A region's hash therefore equals the
hash in its catalog's descriptor, including in a build that emits only the IR
and so writes no descriptor.

`ridl build` writes the lowered system beside the package IR for each IR dump
emit, under the suffixes `Emit::system_dump_suffix` names
([ADR-0022](../decisions/ADR-0022-rsdl-system-in-the-ir.md) decision 2). The
build gate is `blocks_every_artifact`: an error-severity diagnostic whose code
does not start with `RSDL-7` stops every write, as before; an RSDL-7xx error
alone lets every artifact be written and still exits 1
([ADR-0022](../decisions/ADR-0022-rsdl-system-in-the-ir.md) decision 8).

The corpus entry `rsdl-appendix-a` carries the reviewed snapshot of a lowered
system, `corpus__system@rsdl-appendix-a.snap`; it is the only entry that gets
one, because it is the only clean entry that declares a `system`. The entry is
one unit, `veh`, so its system has one region, named `veh`, whose interfaces are
`adas.CruiseControl`, `adas.LaneAssist` and the inline shape `veh.diag.Access`.

## `ridl diff` at the system

`ridl_diff::system` compares two lowered systems and returns `SystemChange`
values under one of three headings, `PlacementChanged`, `CompositionChanged` and
`InstanceNumberChanged`. They are their own vocabulary rather than `Category`
variants because a `Category` carries a verdict and the first two carry none,
which is also why `--explain` does not list them.

The contract comparison is unchanged and decides the verdict and the exit code,
except that a change under `InstanceNumberChanged` (a changed locked instance
number) makes the verdict breaking. The system changes are rendered after the
contract lines — in text, the heading on its own line, followed by `(breaking)`
for the instance number heading, and one indented `path: before -> after` line
per change with no `[verdict]`; in JSON, the optional keys `placement_changed`,
`composition_changed` and `instance_number_changed`, left out when empty — so a
report with no system change renders byte for byte as it did before.

The region map is not compared, so a changed region hash lists no system change.
A change to an interface or a type the hash covers is reported by the contract
comparison instead. The hash also covers each interface's number and provisional
flag. A frozen number changed by hand, or a frozen number made provisional, is
reported (as a declaration removed and a declaration added). A provisional
number that `ridl lock` freezes in place is reported as `interface_frozen`,
compatible, and a number that changes on an interface matched by name is
reported as `interface_number_changed`, breaking.

Both sides must be source trees. A `.ir.json` snapshot carries no system, so
`ridl diff .ridl/baseline .` lists no system change rather than reporting the
whole system as added.

## rsdl in the book

The book-example harness compiles `rsdl` fences. It stages the whole book as one
workspace and names each staged file by its language word, so an `rsdl` fence
sits beside the `ridl` fences of every chapter and can name the services and
interfaces they declare. Because a workspace declares at most one `system`
(RSDL-601), the book holds exactly one `system` fence and every other `rsdl`
fence declares components, distributions or deployments, or is marked
`rsdl,ignore`. The harness adds no rule of its own here — a second `system` is
simply a diagnostic the fence did not allow. `CONTRIBUTING.md` and `AGENTS.md`
state the rule.

The chapter is [`docs/book/rsdl.md`](../book/rsdl.md), written as built: it says
that no runtime reads the system artifact and what `ridl-loopback` reads from
the deployment descriptor, and every fact it states about the lowered system and
about `ridl diff` is pinned by a test.

## What is not built yet

- **A runtime that delivers along the deployment descriptor.** The
  per-deployment descriptor is built
  ([the deployment descriptor record](../design/deployment-descriptor.md);
  ADR-0022 decision 12). `Node` of `ridl-loopback` reads its machines, instances
  and catalogs; no runtime in this workspace delivers a message between two
  machines from it. A codegen request also reads the lowered system: its
  deployment section is an emitter over it
  ([the codegen plugin design](../design/codegen-plugins.md), "The deployment
  section"). The only plugin that reads that section is the test plugin of
  `crates/ridlc/tests/layout.rs`; no backend of this workspace reads it.
- **Backend namespace claims.** See RSDL-804 above.

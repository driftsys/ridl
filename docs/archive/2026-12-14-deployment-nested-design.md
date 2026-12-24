# Nested interface instances in the deployment descriptor — design

Issue: driftsys/ridl#1527, part of driftsys/ridl#1512. Records:
[ADR-0037](../decisions/ADR-0037-nested-interface-members.md),
[ADR-0038](../decisions/ADR-0038-nested-members-rust-face.md),
[ADR-0022](../decisions/ADR-0022-rsdl-system-in-the-ir.md) decision 12,
[the deployment descriptor record](../design/deployment-descriptor.md).

## Problem

`ridl build --emit deployment` refuses a system that holds a nested interface
member with RIDL-167 (`Emit::accepts_nested_members` in
`crates/ridlc/src/lib.rs`). The catalog already lists each instance as a row of
its own with a `nested_in` back reference (ADR-0038 decision 3), and the attach
table of a component lists one `InterfaceUse::instance` row per instance with
the outer row's role (ADR-0038 decision 9). The deployment descriptor lists
neither: `Deployment.interfaces` holds one row per region interface, and
`Instance.offers` holds the outer interface key only. A reader that admits by
interface number, such as the debug gateway, which filters its member table by
`offers`, does not serve an instance.

## What exists

- The system IR keeps regions, links and routes at the outer interface. The rsdl
  lowering skips a nested member when it builds routes
  (`crates/ridl-sem/src/rsdl/lower.rs`, `routes`), and an instance is never
  wired alone (ADR-0038 decision 9).
- `ridl_descriptor::deployment::lower` already verifies each embedded catalog
  and checks that its hash is the region's hash. The verified catalog view holds
  every instance row, with its name, number, provisional flag and `nested_in`.
- No runtime reads `Deployment.routes` or `Deployment.links` today. The loopback
  node reads `offers` for its catalog name only. The debug gateway reads
  `offers` as (catalog, number) pairs.

## Decisions

1. **One `DeployedInterface` row per instance.** For each row of an embedded
   catalog whose `nested_in.outer` is the number of an interface of that
   catalog's region, the lowering writes a `DeployedInterface` with the
   catalog's name, the instance row's `name`, `number` and `provisional`, the
   outer row's `inline` and `service`, and `nested_in` copied from the catalog
   row. The rows of one catalog are in (number, name) order, as the catalog rows
   and the attach table rows are, so an instance row is not always next to its
   outer row. An instance of an outer interface that no closure service lists is
   not written, as its outer interface is not.

2. **The rows are read from the embedded catalog.** The embedded bytes are the
   bytes the descriptor carries, and the lowering has verified them and checked
   their hash, so the instance rows of `interfaces` equal the catalog's rows by
   construction. The lowering needs no package for them, so a catalog of a
   dependency unit is handled as a local one is.

3. **The schema reuses the catalog's encoding.** `deployment.fbs` gains
   `table NestedOf { outer: uint32; member: string (required); index: uint32 = null; }`
   in namespace `ridl.deployment`, with the field names, order and types of the
   catalog's `NestedOf`, and `DeployedInterface` gains `nested_in: NestedOf`,
   appended last. The field is absent on every other row. The deployment schema
   does not include `catalog.fbs`, for the reason its `EmbeddedCatalog` comment
   gives, so the table is declared again rather than imported.

4. **`offers` lists each instance key.** An instance whose component offers the
   service of an outer interface writes the instances' slots too, so its
   `offers` gains one `InterfaceKey` per instance row of decision 1 whose outer
   key it offers, in (number) order within the catalog. This is the attach
   table's rule: the provider of the outer interface is the provider of each
   instance. The debug gateway then serves an instance on the twin's path with
   no code change. `maps` lists catalogs and does not change. The loopback
   node's grant stops at the catalog and does not change.

5. **Routes and links stay at the outer interface.** `routes` and `links` stay a
   direct projection of the system IR, which wires the outer interface only. The
   lists of a descriptor then split by role: the lists that name what a number
   is and who may write it (`interfaces`, `offers`) are flattened per instance,
   as the catalog and the attach table are; the lists that describe wiring
   (`links`, `routes`) stay at the outer interface, as `Provides` and `Requires`
   stay one impl per outer interface. A reader finds who writes an instance from
   `offers`, and finds the outer interface of an instance from `nested_in`. The
   sentence of ADR-0038 decision 10 that names routes and regions per instance
   is replaced by this decision.

6. **The verifier walks the new field and adds no check.** `walk_fields` reads
   `nested_in`, its `outer`, `member` and `index`. A cross-row check (an `outer`
   that names no row of the catalog) would need a new variant of
   `deployment::VerifyError`, which is an exhaustive enum, so it is left out;
   the lowering writes `nested_in` only from a verified catalog row.

7. **The JSON view prints `nested_in` as the catalog view does.** An instance
   row has a `nested_in` object with `outer`, `member` and, for the indexed
   form, `index`. Another row has no `nested_in` key, so the view of a
   descriptor without nested members does not change.

8. **The refusal is removed for `deployment`.** `Emit::accepts_nested_members`
   returns true for `Emit::Deployment`. `codegen-request`, TypeScript, proto,
   FlatBuffers, podbuf and every plugin stay refused.

## Compatibility

The rule is the "Evolution" section of
[the deployment descriptor record](../design/deployment-descriptor.md#evolution)
and the header comment of `crates/ridl-descriptor/schema/deployment.fbs`: a
field is only appended at the end of its table and never removed, reordered or
retyped, and a reader built against an older schema ignores a field it does not
know. Under that rule:

- `SCHEMA_VERSION` stays 1, and the identifier stays `RDLD`.
- A descriptor written before the change has no `nested_in` and verifies and
  reads as before.
- An older reader ignores `nested_in` and reads an instance row as a plain
  interface row whose service is the outer interface's service.
- A system without nested members gets the same bytes as before.

The Rust API is not additive. The planus struct
`ridl_descriptor::deployment::DeployedInterface` has public fields, so a value
built field by field must add `nested_in`. That is a break of the
`runtime-crates` frozen surface and needs the steps of "Approve a break" in
`freeze/README.md`, as ADR-0038 recorded for the catalog's `Interface`.

The fuzz target `descriptor_verify` reads catalog descriptors only, and no fuzz
target reads a deployment descriptor, so no seed changes.

## Alternatives considered

Where the rows come from (picked: A).

- **A. The verified embedded catalog.** Equal to the catalog by construction;
  works for a dependency unit's catalog.
- B. The packages, through `unit_rows`, as the catalog lowering does. A second
  derivation of the same rows, and it depends on the caller passing every
  package of every region.

Routes (picked: A).

- **A. Routes stay at the outer interface** (decision 5).
- B. One route per instance member, keyed (catalog, instance number, member
  ordinal), with the outer service's producers. Flattens the routing table as
  the catalog flattens rows, but makes `routes` stop being a projection of the
  IR, and an outer interface with no interaction of its own has no route to copy
  producers from, so the lowering would derive producers a second time.
- C. Instance routes in the system IR. Changes the IR, `ridl diff` of a system,
  and ADR-0038 decision 9, for no reader that exists.

Instance rows (picked: A).

- **A. A row per instance with `nested_in`**, as the catalog.
- B. A list of instances under the outer row. Every reader must learn the new
  list; ADR-0038 rejected the same shape for the catalog.

`offers` (picked: A).

- **A. The descriptor adds the instance keys** from the embedded catalog.
- B. `ridl_ir::codegen::lower_deployment` adds them, so that the codegen section
  gains them too. Keeps one rule for both artifacts, but decides the codegen
  section's content while `codegen-request` is still refused. The record's
  statement that the two artifacts share one rule is narrowed to the outer keys
  instead, and the test compares the outer keys.
- C. `offers` unchanged, and a reader expands through `nested_in`. The debug
  gateway would need a change, and the descriptor would disagree with the attach
  table.

## Documents to amend

| Document                                                                    | Change                                                                                                       |
| --------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------ |
| ADR-0038 Status, decisions 1, 9 and 10                                      | dated amendment: `deployment` accepts the member; instance rows, offers, routes and links at the outer level |
| ADR-0037 decision 7 amendment paragraph                                     | `deployment` leaves the list of refused emits                                                                |
| `docs/design/deployment-descriptor.md`                                      | the field table, `nested_in`, `offers`, the JSON view, a decision, the tests table                           |
| ridl reference §14.1 and the RIDL-167 row of §16.4                          | `deployment` leaves the list of refused emits                                                                |
| `docs/book/nested-members.md`, "What is generated"                          | `deployment` accepted; a paragraph on the deployment descriptor                                              |
| `docs/specification/ridl-family-overview.md` decision ledger rows 46 and 47 | `deployment` leaves the list of refused emits in both rows; row 47 names the amendment                       |

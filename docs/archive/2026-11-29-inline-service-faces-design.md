# Descriptors and faces for a service's inline shape — design

Status: approved by the owner on 2026-11-29. Tracks driftsys/ridl#1485.

## Intent

A `service` with an inline body declares an interface without an `interface`
declaration:

```ridl,ignore
package veh.cluster

service HvacCabin {
  signal cabinTemp : Temperature @1s
  command setTarget(t: Temperature)
}
```

The Rust backend emits nothing for that interface today: no descriptor (no
`ridl_rt::contract::Interface` implementation), no size tables and no
interaction face. A program cannot provide or require an inline service from
generated Rust. The generated component attach table is emitted only for a
component whose interfaces all have a generated Rust type, so a system that uses
inline services gets no table for most components and draws RSDL-808.

This change makes the Rust backend emit, for an inline shape, the same items it
emits for a named interface. It lands before the component attach pull request.

## Goals

- For every inline shape, the Rust backend emits the descriptor, the member
  descriptors, the size tables and the face that it emits for a named interface
  with the same body.
- The names of those items follow one rule that a reader can state in one
  sentence.
- The frozen generated crates change by added items only (ADR-0029).
- The book and the design records state what is generated.

## Non-goals

- The TypeScript backend also emits no client class for an inline shape. That is
  a separate issue, filed when this design is approved.
- A partial attach table for a component that has an interface the face cannot
  carry (`__RIDL_NO_FACE_<Name>`). That belongs to the attach design.
- A change to the name of an existing generated item. The induced types of an
  inline shape keep the names they have today (see "Constraints").
- A Rust item for a service in the named form (`service Control: Cabin, Horn`).
  The interfaces it lists already have their items.

## Anti-goals

- A second code path for inline shapes inside the Rust backend. An inline shape
  and a named interface go through the same emitters; the only difference is
  where the name is read from.
- A spelling derived inside a backend. ADR-0016 pins the transforms, and the
  model carries each spelling so that every backend and plugin reads the same
  one.

## Constraints

- **ADR-0029.** `freeze/generated/veh-cluster` has two inline services
  (`HvacCabin` and `Wheels`, both in `veh.cluster`). The generated crates are
  compared with `cargo semver-checks`, which accepts an added item and refuses a
  removed or changed one. `freeze/generated/cabin` has no inline service and
  does not change. The codegen model is a frozen surface too; an added field is
  allowed.
- **Existing induced types keep their names.** The lowering names an induced
  type of an inline shape from the service's global name, for example
  `VehClusterHvacCabinGetBoundsParams`. These are emitted and frozen today, and
  this change does not rename them.
- **`docs/technotes/rust-backend-name-collisions.md`.** Every item the backend
  emits is claimed in the claim tables before the codec runs, and a collision of
  two ridl-derived names is refused at `ridl build` with both sources named.
- **The language already makes the name safe.** A service name is one
  `CamelCase` segment (RIDL-142), and a second declaration of that name in the
  package, of any kind, is TYPL-009. So a package-scope Rust item named by the
  service's declared name cannot collide with the item of a user declaration of
  the same name.

## Approaches

### The Rust name of an inline shape

For `service HvacCabin` in `veh.cluster`, with a member `cabinTemp`:

|                   | A. Declared name (chosen)  | B. Global name                         |
| ----------------- | -------------------------- | -------------------------------------- |
| Descriptor        | `veh::cluster::HvacCabin`  | `veh::cluster::VehClusterHvacCabin`    |
| Face module       | `veh::cluster::hvac_cabin` | `veh::cluster::veh_cluster_hvac_cabin` |
| Member descriptor | `HvacCabinCabinTemp`       | `VehClusterHvacCabinCabinTemp`         |

- **A** gives an inline shape the names that `interface HvacCabin` would have. A
  consumer does not have to know which form the author used. The cost is that
  the descriptor `HvacCabin` sits beside induced types that keep the
  `VehClusterHvacCabin…` prefix.
- **B** matches the induced types, but repeats the package name that the module
  path already states, and makes an inline shape read differently from a named
  interface.

Chosen: **A**. The owner asked for a recommendation and accepted it.

### Where the spellings come from

The backend needs three spellings of the service's declared name: `declared` for
the descriptor, `snake` for the face module and `camel` for the member
descriptor prefix. The model's `Interface.identity` carries `Spellings` for a
named interface and only a `DottedName` for an inline shape.

- **1. The model's `Service` gains `Spellings` (chosen).** One added field. The
  lowering fills it with the pinned transforms, as it does for every other
  spelled name. The Rust backend, the reference plugins and plugins outside this
  repository read the same value.
- **2. The Rust backend derives them** from the last segment of the
  `DottedName`, by calling `ridl_ir::name`. Smaller, and no model change, but a
  backend then spells a name, which ADR-0016 and the comment on
  `face::interface_snake` (driftsys/ridl#450) exist to prevent.

Chosen: **1**. This is the author's call, stated to the owner before writing.

### How the backend stops skipping

- **1. One name helper for every shape (chosen).** `descriptors::declared_name`
  returns `None` for an inline shape, and about ten sites skip on that. It is
  replaced by a helper that returns the `Spellings` of any shape. The skip
  conditions are deleted, and no emitter gains a branch on the kind of shape.
- **2. An inline branch at each site.** Rejected: it is the second code path the
  anti-goals name.

## Design

### The model

`ridl.codegen.v1.Service` gains one field:

```proto
// The spellings of the service's declared name, the last segment of `name`.
Spellings declared = 12;
```

The lowering fills it for every service, in the inline form and in the named
form, so that the field has one meaning. `Interface.identity` does not change:
an inline shape keeps `DottedName service = 11`, and a reader reaches the
spellings through `Interface.inline_of_service`.

The field is additive in the sense the comment on `Spellings.pascal` states: a
lenient reader ignores a key it does not know. The freeze dump of the codegen
protocol gains the field.

### The name helper

In `crates/ridl-backend-rust/src/descriptors.rs`, `declared_name` is replaced by
a helper that takes the context and an interface and returns its `Spellings`:

- for `Identity::Declared`, the spellings the identity carries;
- for `Identity::Service`, `model.services[inline_of_service].declared`.

A model in which an inline shape has no `inline_of_service`, or the index is out
of range, or `declared` is empty, is a malformed model. The helper reports it as
a `GenerateError`, as the backend does for other malformed model input; it does
not derive a spelling as a fallback.

Every current caller of `declared_name`, and each site that matches
`Identity::Declared` itself, reads the helper instead:

| Site                                             | Today          | After                            |
| ------------------------------------------------ | -------------- | -------------------------------- |
| `descriptors::interface_items`                   | skips          | emits                            |
| `descriptors::one_interface_public` (name, docs) | declared name  | helper's `declared`              |
| `face` module walk and `emits_module` filter     | skips          | emits, under the same face rules |
| `face::interface_snake`                          | `""`           | helper's `snake`                 |
| `lib.rs` `generate_face_with`, pipeline filter   | filters out    | no identity filter               |
| `lib.rs` `__RIDL_NO_FACE_` note                  | never reached  | `__RIDL_NO_FACE_HvacCabin`       |
| `claims`                                         | claims nothing | claims every emitted item        |
| `docs` link resolution                           | never resolves | resolves to the face items       |

`face::module_ident` reads `interface_snake`, so its callers in `claims` and
`docs` get the right module name once `interface_snake` reads the helper. The
`faced` and `built` index sets in `lib.rs` keep indexing `Model.interfaces`,
which already holds the inline shapes. The doc strings that hard-code "interface
`X`" (`skipped_interface_note` in `lib.rs`, the descriptor doc and the
`table_doc` calls in `descriptors.rs`) take the kind word from the shape.

`crates/ridl-backend-rust/src/instances.rs` on `main` has no inline condition.
The attach branch adds one (`path_of` returns `None` for an inline key); that
branch removes it when it is rebased onto this change.

### What is emitted

For `service HvacCabin` in `veh.cluster`, the package module `veh::cluster`
gains exactly what `interface HvacCabin` with the same body would give:

- `pub struct HvacCabin;` with its `Interface` implementation and one `Sizes<E>`
  implementation per encoding the manifest names;
- one member descriptor per interaction, named `HvacCabin<Member>` by the
  existing rule (`HvacCabinCabinTemp`, `HvacCabinSetTarget`);
- `pub mod hvac_cabin` with the face items the body allows (`Client`,
  `Publisher`, `serve` and the blocking forms), under the rules that decide them
  for a named interface.

The constants follow the rules of a named interface:

- `Interface::NAME` is the declared name, `"HvacCabin"`. A named interface emits
  its declared name there today, not its catalog name, and no crate of this
  workspace reads `NAME` to match anything (`ridl-rt` documents it as "the
  interface name" and has no consumer of it). One rule for both forms is the
  reason; the catalog name of the shape, `veh.cluster.HvacCabin`, stays in the
  catalog descriptor.
- `NUMBER` and `PROVISIONAL` come from `Interface.number` and
  `Interface.provisional`, which an inline shape already has.
- The visibility is the service's, and a service is always public, so the items
  are `pub`.

The induced `…Params` and `…Reply` types the face methods take and return are
the ones emitted today, under their current names.

When the face cannot carry an inline shape (the cases the CLI reference lists),
the shape gets the `__RIDL_NO_FACE_<Name>` constant with the service's declared
name, and no descriptor and no face, as a named interface does. The
documentation of that constant, and every generated doc comment and claim source
that says "interface `X`" for a named interface, says "service `X`" for an
inline shape.

### Documentation of the generated items

The front end puts the documentation of an inline service on the `Service`
(`lower_service` in `crates/ridl-sem/src/check.rs`), and the inline `Interface`
carries none. So for an inline shape the backend reads `doc`, `links`, `see`,
`since`, `labels` and `deprecated` from `model.services[inline_of_service]`, and
the face module carries them as it carries an `Interface`'s. The descriptor's
doc comment is a generated sentence that reads no doc field, for a named
interface too, and that does not change. The model and the lowering do not
change for this; copying the text onto the `Interface` would change the model
output that existing plugins read. A doc link whose target is the service or one
of its members (`[veh.cluster.HvacCabin.cabinTemp]`) resolves to the generated
item, by the rule `docs.rs` applies to a named interface. The qualified name it
matches is the package, `.` and the declared name, which equals the service's
global name.

### Collisions

The claim tables claim the descriptor (type and value), each member descriptor
and the face module of an inline shape, with a source text that names the
service. The existing rules then apply without change. Two consequences:

- `service HvacCabin { signal temperature … }` beside
  `type HvacCabinTemperature` is refused at `ridl build`. This is the accepted
  risk the technote records for a named interface.
- A workspace that builds today and has such a pair stops building. No such pair
  exists in the corpora of this repository. Workspaces outside it were not
  checked.

Because of the second consequence, the change is declared breaking. The commit
that lands it carries a `BREAKING CHANGE:` footer, and the release note states
the rule with the refused pair as its example: for an inline service `S`, the
package must not declare an item named `S<Member>` for a member of `S` (compared
in CamelCase), and no named interface of the package may have the snake_case
spelling of `S`, which names the face module.

Before the pull request merges, the owner runs `ridl build` from the branch on
their own systems. The claim tables report every such pair with both sources
named, so that run is the check. The pull request stays unmerged until the owner
reports the result.

A member descriptor of an inline shape (`HvacCabin` + `GetBoundsParams`…) cannot
equal an induced type of the same shape, because the induced type starts with
the package segments.

## Tests

- **Model.** A lowering test pins `Service.declared` for an inline service and
  for a named-form service.
- **Backend, emitted source.** For a package with an inline service: the
  descriptor, a member descriptor and the face module are present under the
  names above, and `NAME` is the declared name.
- **Backend, behaviour.** A generated crate with an inline service compiles, and
  a program binds its `Client` and its provider side over `ridl-loopback` and
  completes one round trip per interaction kind the fixture has. This is the
  test that fails if an emitter still skips the shape.
- **Collision.** The refused pair above produces the claim error with both
  sources named.
- **No-face case.** An inline shape the face cannot carry leaves
  `__RIDL_NO_FACE_<Name>` and no descriptor.
- **Tests that assert the skip today change.** In
  `crates/ridl-backend-rust/tests/induced_call_refusals.rs`,
  `an_unbounded_induced_request_of_a_service_shape_refuses_nothing` asserts that
  an inline shape leaves no note; after this change the shape is refused like a
  named interface, and the test asserts the note, and that the `healthy`
  interface of the same package still gets its face.
  `a_bounded_induced_request_of_a_service_shape_is_a_root` passes unchanged.
- **Freeze.** `cargo xtask freeze update` regenerates `veh-cluster`; the diff
  has added lines only, and `just freeze-check` passes.
- `just demo` already lints and documents the `veh-cluster` crate under
  `-D warnings`, so it covers the new items for dead code, clippy and rustdoc
  links.

## Records to update in the same pull request

- `docs/design/interaction-face.md`, "The descriptors": remove the skip, state
  the naming rule and where the documentation is read from. The superseded rule
  5 further down is a historical record and is left as written.
- `docs/book/generated-code.md`: one paragraph that says an inline `service`
  body gets the descriptor and the face of an `interface` with that body. The
  list of interfaces with no generated Rust type, and the advice to declare an
  `interface` to get the attach table, are on the attach branch and not on
  `main`; that branch removes them when it is rebased.
- `docs/design/catalog-descriptor.md`: remove the sentence that says the Rust
  backend emits nothing for an inline shape.
- `docs/design/codegen-plugins.md`: the new model field, where it describes
  `Service`.
- `docs/technotes/rust-backend-name-collisions.md`: the claims of an inline
  shape. Its sentence that the tables reject no package that built becomes false
  and is replaced.
- `xtask/tests/shape_walk.rs` holds justification texts that say the inline
  shape is skipped; they are rewritten.
- The specification text of RSDL-808 and its mention in
  `docs/design/deployment-descriptor.md` are on the attach branch, not on
  `main`. They stay true for the no-face case.

## Left to the builder

- The helper's name and signature, and whether it returns `&Spellings` or a
  small struct.
- How the fixture for the behaviour test is built (an existing loopback test of
  a named interface, extended, or a new one).
- The split into tasks. A natural order is the model field with its lowering
  first, then the helper with descriptors and claims, then the face and doc
  links, then the records and the freeze dump.

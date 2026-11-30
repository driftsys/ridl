# Generated Component Attach Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** `ridl build --emit rust` generates, for each component of a system, an
attach table and typed binds, so that a runtime client and a component's
start-up code read the declared interface set instead of a hand-written list.

**Architecture:** One function in `ridl-ir` computes the provided and required
interfaces of every component, and the codegen deployment section reads it.
`ridl-rt` gains an `attach` module: plain data types for the table, a two-method
`PortSource`, the marker traits `Provides` and `Requires`, and a `Component`
trait whose provided methods are the binds. The Rust backend emits one marker
type per component with the table and the trait implementations; `ridlc`
supplies the catalog descriptor bytes.

**Tech Stack:** Rust (edition 2021 for `ridl-rt`, rust-version 1.88), prost and
protox for the codegen protocol, `quote` in the Rust backend,
`cargo xtask
freeze` for the frozen surfaces.

**Spec:** `docs/wip/2026-11-27-component-attach-tables-design.md`

## Decisions this plan adds to the design

The design leaves names and the form of the binds to the builder. Recon of the
code led to four choices that differ from the design's sketches. The owner
confirms them when reviewing this plan.

1. **The generated items go in the existing `instances` module tree, not in a
   new `components` module.** `ridlc` refuses a package whose first segment is
   the name of a generated top-level module. A new top-level `components` module
   would refuse every existing workspace that has a package named `components`.
   The marker type of component `veh.cabin.Climate` is
   `instances::veh::cabin::climate::Climate`, beside its number constants.
2. **The binds are provided methods of a `Component` trait in `ridl-rt`, generic
   over the face type.** The call is
   `let c: cabin::Client<_> = Panel::require(&source)?;`. The face types have
   bounds that differ per interface, so a bind generic over the interface type
   would need one generated function per interface and per face. With this form
   the backend emits only trait implementations. It needs one new trait, `Face`,
   that names the interface of a face.
3. **The timed bind is not in this plan.** It will be an extension trait in
   `ridl-rt-timed` over `Component`, so the generated crate needs no feature and
   no dependency on the timed crate. It gets its own short plan once
   `ridl-rt-timed` is on `main`.
4. **`ridl-rt-conformance` is not extended.** Its suite tests port contracts
   through a `Factory` that has no notion of a source. The binds are tested in
   `ridl-rt` (with a hand-written component), in `ridl-loopback`, and by the
   cabin example.

The owner confirmed on 2026-11-29 two points of the design that had been
defaults: `--emit rust` embeds the catalog descriptor bytes in the generated
crate, and a component that cannot be attached from Rust draws a lint at `warn`,
not an error.

## Global Constraints

- No name of a private project, runtime or consumer in any file. Use "a runtime
  client" and the cabin example's names.
- No story id, epic name or plan name in code, rustdoc, `docs/book/`,
  `docs/design/` or `docs/technotes/` (`just story-id-check`).
- Prose is plain and literal English: no idioms.
- `ridl-rt` stays `#![no_std]`, `#![forbid(unsafe_code)]`, with no dependencies,
  edition 2021, rust-version 1.88.
- Every change to a frozen surface is additive. `cargo xtask freeze check` must
  pass; regenerate dumps with `cargo xtask freeze update` and commit them.
- Least privilege: the interface set of a component is every interface of each
  service the component offers, plus the interface of each `requires` line.
  Never the whole catalog.
- The table is per system, not per deployment and not per instance.
- Commits follow Conventional Commits with a scope from `.git-std.toml`, and end
  with the attribution trailer the session gives.
- Each task is reviewed before the next one starts (the per-task review gate).
  Implementers run the focused tests named in the task; CI runs the full gate.
- Two pull requests: tasks 1 to 4, then tasks 5 to 8. Both land before the
  release that carries the protocol field.

## Review Focus

1. **A component that uses an interface with no generated Rust type.** The build
   succeeds, that component gets no marker type, and one lint diagnostic names
   the component and the interface. Test in task 4.
2. **An interface that a component both offers and requires.** The table has one
   entry with `Role::Both`, and the marker implements `Provides` and `Requires`
   for it. Tests in tasks 1 and 6.
3. **Two `requires` lines that name the same interface** (different producers).
   The set has one entry, not two. Test in task 1.
4. **An interface of an inline service** (`InterfaceKey.inline` is true). The
   set, the table and the type path are correct for it. Tests in tasks 1 and 4.

   Note, 2026-11-29: inline services now have generated types
   (driftsys/ridl#1485), so a component that uses an inline service the face can
   carry gets its table, and the table names the descriptor by the service's
   declared name. A component gets no table only when an interface it uses has
   no generated type because its face cannot be carried, inline body or not. The
   owner decided that the table stays all-or-nothing: there is no partial table.
5. **A component with no interface at all**, and a `requires` line whose catalog
   has no region. Neither produces an entry, a marker type or a panic. Tests in
   tasks 1 and 4.

---

## File map

| File                                                                     | Responsibility                                  | Task |
| ------------------------------------------------------------------------ | ----------------------------------------------- | ---- |
| `crates/ridl-ir/src/codegen/uses.rs` (new)                               | the interface set of each component             | 1    |
| `crates/ridl-ir/src/codegen/deployment.rs`                               | `instances()` reads the set; fills `requires`   | 1, 2 |
| `crates/ridl-ir/proto/ridl/codegen/v1/deployment.proto`                  | `Instance.requires`                             | 2    |
| `crates/ridl-rt/src/attach.rs` (new)                                     | table types, `PortSource`, markers, `Component` | 3, 5 |
| `crates/ridl-rt/src/face.rs`                                             | `Face` trait                                    | 5    |
| `crates/ridl-backend-rust/src/instances.rs`                              | marker types, tables, trait impls               | 4, 6 |
| `crates/ridl-backend-rust/src/face.rs`                                   | `Face` impl on each generated face              | 6    |
| `crates/ridlc/src/lib.rs`                                                | descriptor bytes for the Rust emit; the lint    | 4    |
| `crates/ridl-core/src/diag.rs`, `docs/book/lints.md`                     | the lint's catalogue entry                      | 4    |
| `crates/ridl-loopback/src/node.rs`                                       | `NodeSource`                                    | 7    |
| `examples/cabin/consumer/src/main.rs`                                    | one round trip through a bind                   | 7    |
| `docs/decisions/ADR-0021-ridl-rt-0.1-api-and-release.md` and design docs | amendment and as-built text                     | 8    |

---

## Pull request 1 — the interface set, the protocol field, the table

### Task 1: The interface set of a component (`ridl-ir`)

**Files:**

- Create: `crates/ridl-ir/src/codegen/uses.rs`
- Modify: `crates/ridl-ir/src/codegen.rs` (declare the module, re-export beside
  the `lower_deployment` re-export at line 85)
- Modify: `crates/ridl-ir/src/codegen/deployment.rs:107` (`fn instances`)
- Test: `mod tests` in `uses.rs`; existing tests in `deployment.rs:471`

**Interfaces:**

- Consumes: `v2::System` (`components`, `regions`, `grants`), `v2::Component`
  (`offers: Vec<Offer>`, `requires: Vec<Require>`, `qualified_name()`),
  `v2::Require.interface: InterfaceRef { catalog, name, inline }`,
  `v2::RegionInterface { name, inline, number, service }`,
  `v1::InterfaceKey { catalog, number, name, inline }`.
- Produces:

  ```rust
  /// One interface a component uses.
  #[derive(Clone, Debug, PartialEq)]
  pub struct UsedInterface {
      pub key: v1::InterfaceKey,
      pub provided: bool,
      pub required: bool,
  }
  /// The interfaces of one component of the closure.
  #[derive(Clone, Debug, PartialEq)]
  pub struct ComponentInterfaces {
      /// The component's qualified name.
      pub component: String,
      pub interfaces: Vec<UsedInterface>,
  }
  /// One entry per component of `system.components`, in that order.
  pub fn component_interfaces(system: &v2::System) -> Vec<ComponentInterfaces>;
  ```

  Rules: an interface is provided when its region entry's `service` is one of
  the component's offered services. It is required when a `requires` line names
  its catalog, name and `inline` flag. Entries are ordered by region order, then
  by interface number, with no duplicate key. A `requires` line that matches no
  region entry gives no entry.

- [ ] **Step 1: Write the failing tests** in `uses.rs`, building `v2::System`
      values by hand as the tests of `deployment.rs` do:

  - `provided_interfaces_are_those_of_the_offered_services`: a region with
    interfaces 1 and 2 of service `Control` and 3 of service `Other`; a
    component that offers `Control` gets keys 1 and 2, `provided == true`,
    `required == false`.
  - `a_required_interface_is_resolved_to_its_number`: a `requires` line with
    `InterfaceRef { catalog: "veh.cabin", name: "Horn", inline: false }` gives
    the key with the region's number, `required == true`.
  - `an_interface_offered_and_required_is_one_entry`: both flags true, one
    entry.
  - `two_requires_lines_for_one_interface_give_one_entry`.
  - `an_inline_interface_keeps_its_flag`: a region entry and a `requires` line
    with `inline: true`; a line with the same name and `inline: false` does not
    match it.
  - `a_requires_line_without_a_region_gives_no_entry`.
  - `a_component_without_interfaces_has_an_empty_list`.
  - `entries_follow_region_order_then_number`.

- [ ] **Step 2: Run** `cargo test -p ridl-ir --locked codegen::uses` — expected:
      compile error, `component_interfaces` not found.
- [ ] **Step 3: Implement** `component_interfaces` in `uses.rs`.
- [ ] **Step 4: Refactor** `fn instances` in `deployment.rs` so that `offers` is
      the provided keys of the placement's component, taken from
      `component_interfaces`. Do not change `maps`.
- [ ] **Step 5: Run** `cargo test -p ridl-ir --locked` and
      `cargo test -p ridl-descriptor --locked --test deployment_lower_content` —
      expected: pass, with no change to an existing assertion.
- [ ] **Step 6: Commit**
      `feat(ridl-ir): compute the interface set of each component`.

### Task 2: `requires` in the codegen deployment section

**Files:**

- Modify: `crates/ridl-ir/proto/ridl/codegen/v1/deployment.proto` (`Instance`)
- Modify: `crates/ridl-ir/src/codegen/deployment.rs` (`fn instances`, tests)
- Modify: every `v1::Instance { .. }` literal that stops compiling
  (`crates/ridl-descriptor/tests/`, `crates/ridl-loopback/tests/node.rs`)
- Modify: `freeze/codegen-protocol.txt` (regenerated)
- Modify: `docs/design/codegen-plugins.md` (section 7, item 3 "Instances"),
  `docs/design/deployment-descriptor.md:38` (the row names `codegen.rs`; the
  file is `codegen/deployment.rs`)

**Interfaces:**

- Consumes: `component_interfaces` (task 1).
- Produces: in `Instance`, after field 9:

  ```proto
  // The interfaces the instance's component requires, one key per interface.
  // `maps` lists the catalogs of these interfaces.
  repeated InterfaceKey requires = 10;
  ```

- [ ] **Step 1: Write the failing test** in `deployment.rs` tests,
      `an_instance_lists_the_interfaces_it_requires`: reuse the system of
      `instances_list_what_they_offer_and_what_they_map` (line 1646); assert
      that the consuming instance's `requires` holds exactly the keys of its
      `requires` lines, and that the catalogs of `offers` union `requires` equal
      the catalogs of `offers` union `maps`.
- [ ] **Step 2: Run** `cargo test -p ridl-ir --locked an_instance_lists` —
      expected: compile error, no field `requires`.
- [ ] **Step 3: Add the proto field and fill it** from the required keys of
      `component_interfaces`. Add `requires: Vec::new()` (or
      `..Default::default()`) to the test literals in other crates.
- [ ] **Step 4: Run**
      `cargo test -p ridl-ir -p ridl-descriptor -p ridl-loopback --locked` —
      expected: pass. The deployment descriptor does not gain the field.
- [ ] **Step 5: Run** `cargo xtask freeze update` then
      `cargo xtask freeze check` — expected: one added line in
      `freeze/codegen-protocol.txt`
      (`ridl.codegen.v1.Instance.requires = 10 repeated ridl.codegen.v1.InterfaceKey`),
      check passes.
- [ ] **Step 6: Update the two design documents.**
- [ ] **Step 7: Commit**
      `feat(ridl-ir): list required interfaces in the codegen deployment section`.

### Task 3: The attach table types (`ridl-rt`)

**Files:**

- Create: `crates/ridl-rt/src/attach.rs`
- Modify: `crates/ridl-rt/src/lib.rs` (`pub mod attach;` beside
  `pub mod contract;`, and one line in the crate docs' module list)

**Interfaces:**

- Consumes: `contract::{CatalogRef, Interface, InterfaceNo, Member}`.
- Produces, all in `ridl_rt::attach`:

  ```rust
  #[derive(Clone, Copy, Debug, PartialEq, Eq)]
  #[non_exhaustive]
  pub enum Role { Provided, Required, Both }

  #[derive(Clone, Copy, Debug)]
  #[non_exhaustive]
  pub struct InterfaceUse {
      pub catalog: &'static CatalogRef,
      pub number: InterfaceNo,
      pub name: &'static str,
      pub members: &'static [Member],
      pub role: Role,
  }
  impl InterfaceUse {
      pub const fn of<I: Interface>(role: Role) -> Self;
  }

  #[derive(Clone, Copy, Debug)]
  #[non_exhaustive]
  pub struct CatalogUse {
      pub catalog: &'static CatalogRef,
      /// The bytes of the catalog descriptor.
      pub descriptor: &'static [u8],
      pub interfaces: &'static [InterfaceUse],
  }
  impl CatalogUse {
      pub const fn new(
          catalog: &'static CatalogRef,
          descriptor: &'static [u8],
          interfaces: &'static [InterfaceUse],
      ) -> Self;
  }

  /// A component of a system, as generated code describes it.
  pub trait Component {
      /// One entry per catalog the component uses.
      const CATALOGS: &'static [CatalogUse];
  }
  ```

  The structs are `#[non_exhaustive]` with `const` constructors because the
  generated crate builds them from another crate and the surface is frozen.
  `name` and `CatalogUse::catalog` are additions to the design's sketch: a
  runtime client needs the catalog reference without reading the first
  interface.

- [ ] **Step 1: Write the failing tests** in `attach.rs`, with a hand-written
      `struct Speed; impl Interface for Speed` (number 7, one member):
  - `an_interface_use_copies_the_interface_constants`:
    `InterfaceUse::of::<Speed>(Role::Required)` has `number == InterfaceNo(7)`,
    `name == Speed::NAME`, `members.len() == 1`, the catalog's name, and the
    role.
  - `a_table_is_usable_in_a_const`: a
    `const T: &[CatalogUse] = &[CatalogUse::new(Speed::CATALOG, b"x", &[InterfaceUse::of::<Speed>(Role::Both)])];`
    compiles and `T[0].interfaces[0].role == Role::Both`.
- [ ] **Step 2: Run** `cargo test -p ridl-rt --locked attach` — expected:
      compile error.
- [ ] **Step 3: Implement** the module, with rustdoc on every public item.
- [ ] **Step 4: Run** `cargo test -p ridl-rt --locked`,
      `cargo test -p ridl-rt --locked --no-default-features` and
      `cargo check -p ridl-rt --no-default-features --target thumbv7em-none-eabihf`
      — expected: pass.
- [ ] **Step 5: Commit** `feat(ridl-rt): add the attach table types`.

### Task 4: Emit the marker type and the table

**Files:**

- Modify: `crates/ridl-backend-rust/src/instances.rs`
- Modify: `crates/ridl-backend-rust/src/lib.rs:52` (re-export)
- Modify: `crates/ridlc/src/lib.rs` (`instances_module_source` near line 2504;
  the build function near lines 1837-1853 that calls `lower_catalogs`;
  `NOT_RAISED_BY_COMPILE` near line 957)
- Modify: `crates/ridl-core/src/diag.rs` (one catalogue entry),
  `docs/book/lints.md` (one table row)
- Modify: `freeze/generated/cabin/__ridl_instances.rs` (regenerated)
- Modify: `docs/book/generated-code.md:30-39`,
  `docs/design/deployment-descriptor.md:142-152`
- Test: unit tests in `instances.rs`; `crates/ridlc/tests/instance_numbers.rs`;
  `crates/ridlc/tests/rust_crate_emit.rs`

**Interfaces:**

- Consumes: `ridl_ir::codegen::component_interfaces` (task 1),
  `ridl_rt::attach::{CatalogUse, InterfaceUse, Role, Component}` (task 3),
  `lower_catalogs` in `ridlc` (returns `BTreeMap<String, Vec<u8>>`, catalog name
  to descriptor bytes).
- Produces:

  ```rust
  /// What the attach part of the `instances` module needs.
  pub struct AttachInputs<'a> {
      /// Every package of the crate, to resolve an interface's Rust type.
      pub packages: &'a [&'a v2::Package],
      /// The descriptor bytes of each catalog, by catalog name.
      pub catalogs: &'a BTreeMap<String, Vec<u8>>,
  }
  /// A component that got no marker type, and the interface that caused it.
  pub struct Unattachable { pub component: String, pub interface: String }
  pub struct InstancesModule { pub generated: Generated, pub unattachable: Vec<Unattachable> }

  pub fn generate_instances_module_with(
      system: &v2::System,
      attach: &AttachInputs<'_>,
  ) -> Result<InstancesModule, GenerateError>;
  ```

  `generate_instances_module(system)` stays, unchanged in output.

  Generated shape, for component `veh.cabin.Panel`, inside the existing
  `pub mod veh { pub mod cabin { pub mod panel { .. } } }`:

  ```rust
  /// The component `veh.cabin.Panel`.
  pub struct Panel;
  impl ::ridl_rt::attach::Component for Panel {
      const CATALOGS: &'static [::ridl_rt::attach::CatalogUse] = &[
          ::ridl_rt::attach::CatalogUse::new(
              <crate::veh::cabin::Cabin as ::ridl_rt::contract::Interface>::CATALOG,
              crate::instances::__CATALOG_VEH_CABIN,
              &[
                  ::ridl_rt::attach::InterfaceUse::of::<crate::veh::cabin::Cabin>(
                      ::ridl_rt::attach::Role::Required),
                  ::ridl_rt::attach::InterfaceUse::of::<crate::veh::cabin::Horn>(
                      ::ridl_rt::attach::Role::Required),
              ],
          ),
      ];
  }
  ```

  and at the root of the `instances` module, one constant per catalog that a
  marker uses:

  ```rust
  #[doc(hidden)]
  pub const __CATALOG_VEH_CABIN: &[u8] = &[ /* the descriptor bytes */ ];
  ```

  Rules:
  - The marker type is named by the component's name in Pascal case
    (`ridl_ir::name`), in the module of the component.
  - A component with an empty interface set gets no marker type.
  - A component that uses an interface with no generated `Interface` type gets
    no marker type and one `Unattachable` entry. Use the same condition the
    backend uses to emit `impl ::ridl_rt::contract::Interface`.
  - A catalog with no entry in `attach.catalogs` is a `GenerateError`.
  - The path of an interface type is the path the backend already gives its
    descriptor struct (`crate::veh::cabin::Cabin` for the cabin example).
  - Two marker types that map to one path are refused with a `GenerateError`
    that names both components, as constants are today.

  `ridlc`: when `Emit::Rust` is requested and the workspace has a system, lower
  the catalogs even when `Emit::Catalog` is not requested, and pass the same map
  to the backend, so the embedded bytes equal the bytes `--emit catalog` writes
  in the same invocation. For each `Unattachable`, raise a new lint.

  The lint: declare it in `diag.rs` with the next free `RSDL-8xx` code, severity
  `Warning`, lint name `component-not-attachable`, message "a component uses an
  interface that has no generated Rust type, so the Rust crate has no attach
  table for the component". Add the code to `NOT_RAISED_BY_COMPILE` and the row
  to `docs/book/lints.md` (`crates/ridl/tests/book_lints.rs` compares the two).

- [ ] **Step 1: Write the failing unit tests** in `instances.rs`:
  - `a_component_gets_a_marker_type_with_its_table`: a system with one provider
    and one consumer; the source contains `pub struct Panel;`,
    `impl ::ridl_rt::attach::Component for Panel`, one `CatalogUse::new`, and
    `Role::Required` for each required interface.
  - `an_offered_and_required_interface_has_the_role_both`.
  - `an_inline_interface_is_named_by_its_generated_type`.
  - `a_component_without_interfaces_has_no_marker_type`.
  - `a_component_with_an_untyped_interface_is_reported_and_skipped`: no
    `pub struct` for it, `unattachable.len() == 1` with both names, and
    `Ok(..)`.
  - `a_catalog_without_descriptor_bytes_is_refused`.
  - `the_descriptor_bytes_are_embedded_once_per_catalog`: two components on one
    catalog give one `__CATALOG_` constant.
- [ ] **Step 2: Run** `cargo test -p ridl-backend-rust --locked instances` —
      expected: compile error.
- [ ] **Step 3: Implement** `generate_instances_module_with`.
- [ ] **Step 4: Run** the same command — expected: pass.
- [ ] **Step 5: Write the failing build tests.** In
      `crates/ridlc/tests/instance_numbers.rs`:
      `the_rust_crate_embeds_the_catalog_descriptor`, which builds the
      `instance-numbers` corpus with `--emit rust,catalog` and asserts that the
      bytes in `__ridl_instances.rs` equal the written `<unit>.catalog.binfb`,
      and that the hash the descriptor carries equals `region.hash` of the
      system IR. In `rust_crate_emit.rs`:
      `a_component_with_an_untyped_interface_draws_the_lint_and_still_builds`.
- [ ] **Step 6: Wire `ridlc`** and declare the lint.
- [ ] **Step 7: Run** `cargo test -p ridlc --locked` and
      `cargo test -p ridl-cli --locked --test book_lints` — expected: pass.
- [ ] **Step 8: Run** `cargo xtask freeze update` then
      `cargo xtask freeze check` — expected: `freeze/generated/cabin/` changes
      only by added items; check passes.
- [ ] **Step 9: Update** `docs/book/generated-code.md` and
      `docs/design/deployment-descriptor.md` to describe the marker type and the
      table as built.
- [ ] **Step 10: Explain the lint where a user looks for it.** A missing table
      is otherwise hard to explain, so write the same three facts in three
      places: what the lint means (the component has no attach table and no
      binds in the Rust crate), why (one of its interfaces has no generated Rust
      type, and which kinds of interface have none), and what to do (give the
      interface a generated type, or set the lint to `allow` for a component
      nothing attaches from Rust, or to `deny` to make it an error).
  - `docs/book/lints.md`: the table row, and a paragraph in the section that
    describes the lints `ridl build` raises.
  - `docs/book/generated-code.md`: a paragraph "When a component has no attach
    table", beside the description of the marker type, that names the lint.
  - The `ridl-authoring` skill under `skills/`: one note where the skill covers
    rsdl components. Read ADR-0035 and `docs/design/authoring-skill.md` first
    and follow the skill's gates; if they require an eval change for a new note,
    make it in this task.
- [ ] **Step 11: Commit**
      `feat(ridl-backend-rust): emit an attach table per component`.

Open pull request 1 after task 4's review.

---

## Pull request 2 — the port source and the binds

### Task 5: `PortSource`, the markers and the binds (`ridl-rt`)

**Files:**

- Modify: `crates/ridl-rt/src/attach.rs`
- Modify: `crates/ridl-rt/src/face.rs` (after `Bind` at line 87)

**Interfaces:**

- Consumes: `face::Bind { type Port; fn new(port: Self::Port) -> Self; }`,
  `contract::{Interface, CatalogRef}`, `attach::Component` (task 3).
- Produces:

  ```rust
  // face.rs
  /// A generated face of one interface.
  pub trait Face { type Interface: Interface; }

  // attach.rs
  /// Hands out ports of something already attached. It does not attach.
  pub trait PortSource {
      type Port;
      type Error;
      /// The port that provides interface `I`.
      fn producer<I: Interface>(&self) -> Result<Self::Port, Self::Error>;
      /// A port that consumes from `catalog`. Each call returns its own port.
      fn consumer(&self, catalog: &CatalogRef) -> Result<Self::Port, Self::Error>;
  }
  /// The system declares that the component provides `I`.
  pub trait Provides<I: Interface> {}
  /// The system declares that the component requires `I`.
  pub trait Requires<I: Interface> {}

  pub trait Component {
      const CATALOGS: &'static [CatalogUse];

      /// Binds a provider face (a publisher) of an interface the component provides.
      fn provide<F, S>(source: &S) -> Result<F, S::Error>
      where S: PortSource, F: Bind<Port = S::Port> + Face, Self: Provides<F::Interface>;

      /// Binds a consumer face (a client) of an interface the component requires.
      fn require<F, S>(source: &S) -> Result<F, S::Error>
      where S: PortSource, F: Bind<Port = S::Port> + Face, Self: Requires<F::Interface>;

      /// The producer port of `I`, for `serve`, which takes the user's provider.
      fn producer_port<I, S>(source: &S) -> Result<S::Port, S::Error>
      where I: Interface, S: PortSource, Self: Provides<I>;

      /// A consumer port for `I`, for code that uses the port traits directly.
      fn consumer_port<I, S>(source: &S) -> Result<S::Port, S::Error>
      where I: Interface, S: PortSource, Self: Requires<I>;
  }
  ```

  The four methods have default bodies. `provide` and `producer_port` call
  `source.producer::<I>()`; `require` and `consumer_port` call
  `source.consumer(I::CATALOG)`; the two face binds pass the port to
  `Bind::new`, which runs the catalog check.

- [ ] **Step 1: Write the failing tests** in `attach.rs`, with a test source
      that counts calls and returns a unit-like port, a hand-written face
      `struct SpeedClient<P>(P)` implementing `Bind` and `Face`, and a marker
      `struct Cruise` with `impl Requires<Speed> for Cruise` and
      `impl Provides<Brake> for Cruise`:
  - `require_asks_the_source_for_a_consumer_port_of_the_catalog`: one call to
    `consumer` with `Speed::CATALOG`, none to `producer`.
  - `provide_asks_the_source_for_the_producer_port_of_the_interface`.
  - `two_requires_get_two_ports`: two binds, two `consumer` calls.
  - `a_source_error_is_returned`: the source fails; the bind returns that error
    and builds no face.
  - `producer_port_and_consumer_port_return_the_raw_port`.
- [ ] **Step 2: Write the compile-fail doctest** on `Component::require`: a
      `compile_fail` block in which `Cruise::require::<BrakeClient<_>, _>(&s)`
      is called and `Cruise` implements only `Provides<Brake>`. Add a second
      doctest, not `compile_fail`, with the valid call, so that the first one
      fails for the bound and not for another error.
- [ ] **Step 3: Run** `cargo test -p ridl-rt --locked attach` — expected:
      compile error.
- [ ] **Step 4: Implement.**
- [ ] **Step 5: Run** `cargo test -p ridl-rt --locked --all-features`,
      `cargo test -p ridl-rt --locked --no-default-features` and
      `cargo xtask freeze check` — expected: pass (additive change).
- [ ] **Step 6: Commit**
      `feat(ridl-rt): add the port source and the component binds`.

### Task 6: Emit `Provides`, `Requires` and `Face`

**Files:**

- Modify: `crates/ridl-backend-rust/src/instances.rs`
- Modify: `crates/ridl-backend-rust/src/face.rs` and `face/*.rs` (where
  `impl ::ridl_rt::face::Bind` is emitted for `Client`, `blocking::Client` and
  `Publisher`)
- Modify: `freeze/generated/` (regenerated)
- Test: unit tests in `instances.rs`;
  `crates/ridl-backend-rust/tests/face_compile.rs`;
  `crates/ridl-backend-rust/tests/face_generation.rs`

**Interfaces:**

- Consumes: `attach::{Provides, Requires}`, `face::Face` (task 5).
- Produces, per marker type, one line per interface of the set:

  ```rust
  impl ::ridl_rt::attach::Requires<crate::veh::cabin::Cabin> for Panel {}
  impl ::ridl_rt::attach::Provides<crate::veh::cabin::Cabin> for Climate {}
  ```

  An interface with `Role::Both` gets both. And beside each emitted
  `impl Bind for <Face>`, with the same generics and where-clause:

  ```rust
  impl<P: /* same bounds */> ::ridl_rt::face::Face for Client<P> {
      type Interface = super::Cabin;
  }
  ```

- [ ] **Step 1: Write the failing tests.** In `instances.rs`:
      `a_marker_implements_requires_for_each_required_interface`,
      `a_marker_implements_provides_for_each_provided_interface`,
      `an_interface_with_the_role_both_gets_both_impls`. In
      `face_generation.rs`: `every_face_names_its_interface` (the generated
      source has one `impl ::ridl_rt::face::Face` per `impl Bind`).
- [ ] **Step 2: Run** `cargo test -p ridl-backend-rust --locked` — expected: the
      new tests fail on the missing text.
- [ ] **Step 3: Implement** both emissions.
- [ ] **Step 4: Run** `cargo test -p ridl-backend-rust --locked` (this includes
      `face_compile.rs`, which compiles the generated source with `-D warnings`,
      with and without `std`) and
      `cargo test -p ridlc --locked --test cabin_example` — expected: pass.
- [ ] **Step 5: Run** `cargo xtask freeze update` then
      `cargo xtask freeze check` — expected: added items only; pass.
- [ ] **Step 6: Commit**
      `feat(ridl-backend-rust): emit the provides and requires impls of each component`.

### Task 7: The loopback source and the cabin round trip

**Files:**

- Modify: `crates/ridl-loopback/src/node.rs`
- Modify: `crates/ridl-loopback/tests/node.rs`
- Modify: `examples/cabin/consumer/src/main.rs`,
  `crates/ridlc/tests/cabin_example.rs`, and the `demo` recipe of the `justfile`
  if it matches the program's output lines
- Modify: `docs/design/ridl-loopback.md`

**Interfaces:**

- Consumes:
  `Node::attach(&self, who: InstanceNo, catalog: &CatalogRef) -> Result<Attachment, AttachError>`,
  `attach::PortSource` (task 5), the generated markers (task 6).
- Produces:

  ```rust
  impl Node {
      /// A port source for the instance `who`.
      pub fn source(&self, who: InstanceNo) -> NodeSource<'_>;
  }
  pub struct NodeSource<'a> { /* private */ }
  impl PortSource for NodeSource<'_> {
      type Port = Attachment;
      type Error = AttachError;
  }
  ```

  `producer::<I>()` attaches to `I::CATALOG`; `consumer(catalog)` attaches to
  `catalog`. The loopback grants per catalog and does not refuse a second
  producer port for one interface; state both in the rustdoc of `NodeSource` and
  in `docs/design/ridl-loopback.md`, as limits a stricter runtime does not have.

- [ ] **Step 1: Write the failing tests** in `tests/node.rs`:
      `a_source_hands_out_a_port_per_call` (two `consumer` calls give two
      attachments that both read a value a producer port wrote) and
      `a_source_refuses_a_catalog_the_instance_has_no_grant_for`
      (`AttachError::CatalogNotGranted`).
- [ ] **Step 2: Run**
      `cargo test -p ridl-loopback --locked --features node --test node` —
      expected: compile error.
- [ ] **Step 3: Implement** `NodeSource`.
- [ ] **Step 4: Run** the same command — expected: pass.
- [ ] **Step 5: Add one round trip to the cabin example.** In
      `examples/cabin/consumer/src/main.rs`, build a `Node` for machine `Hpc` of
      the `Bench` deployment, bind
      `let mut publisher: cabin::Publisher<_> = Climate::provide(&node.source(climate))?;`
      and
      `let mut client: cabin::Client<_> = Panel::require(&node.source(panel))?;`
      with the instance numbers from `instances`, send one temperature through
      them, and print `component bind round trip: <value>`. Make the program
      exit non-zero when the value differs. Add the expected line to
      `crates/ridlc/tests/cabin_example.rs` (and to the `demo` recipe if it
      lists expected lines).
- [ ] **Step 6: Run** `cargo test -p ridlc --locked --test cabin_example` and
      `just demo` — expected: pass, with the new line printed.
- [ ] **Step 7: Commit**
      `feat(ridl-loopback): implement the port source over a node`.

### Task 8: The ADR amendment and the as-built documents

**Files:**

- Modify: `docs/decisions/ADR-0021-ridl-rt-0.1-api-and-release.md`
  (`## Status`), `docs/decisions/README.md` (the ADR-0021 summary line)
- Modify: `docs/design/ridl-rt.md` (a section for the `attach` module),
  `docs/design/interaction-face.md` (the `Face` trait, near the `Bind::new`
  passages at lines 307-329), `docs/book/generated-code.md` (the binds, with the
  cabin example's call),
  `docs/technotes/walking-skeleton-architecture.md:178-184` (name
  `codegen/uses.rs`)
- Move: `docs/wip/2026-11-27-component-attach-tables-design.md` and this plan to
  `docs/archive/`, with an entry in `docs/archive/README.md` and a line in
  `docs/wip/README.md`, following the entries already there. Leave
  `docs/wip/2026-11-29-service-lifecycle-design.md` in place and update the path
  it cites.

**Interfaces:**

- Consumes: everything above, as built.
- Produces: in `## Status` of ADR-0021, a paragraph in the form the record
  already uses:

  > **Amendment (DATE) — decision 1.** Decision 1 says that which connection a
  > catalog is attached to is assigned outside generated code. That stays true:
  > the caller chooses the source. Generated code may now ask a `PortSource` for
  > the ports of something already attached, and the binds of
  > `ridl_rt::attach::Component` do so. `ridl-rt` holds that trait and no
  > attach, session or retry abstraction.

- [ ] **Step 1: Write** the amendment and the design-document sections. State
      what the code does now; name no plan and no story.
- [ ] **Step 2: Check every statement against the code** of tasks 1 to 7: each
      signature quoted in a document must match the source.
- [ ] **Step 3: Archive** the design and the plan.
- [ ] **Step 4: Run** `just check`, `just link-check`, `just doc-path-check`,
      `just story-id-check`, `just book-check` — expected: pass.
- [ ] **Step 5: Commit**
      `docs(docs): record the component attach in ADR-0021 and the design documents`.

Open pull request 2 after task 8's review. Run the whole-branch review once on
each pull request.

---

## After this plan

- The timed bind: an extension trait in `ridl-rt-timed` over `Component`,
  written when that crate is on `main`. It must leave the component a way to
  call `take_error` on the timed port, because a face has no accessor to its
  port.
- The runtime client's change (implement `PortSource`, build its connect
  configuration from `Component::CATALOGS`) is made in the client's own
  repository.
- Service lifecycle: `docs/wip/2026-11-29-service-lifecycle-design.md`.

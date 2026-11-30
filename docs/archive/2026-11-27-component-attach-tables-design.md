# Generated component attach — design

Status: approved by the owner on 2026-11-29. The plan is
`2026-11-29-component-attach-plan.md`.

Order of work, set by the owner on 2026-11-29: the timed producer
(driftsys/ridl#1122) first, then this design, both delivered in one release.
Service lifecycle follows in a second release. The two designs of the first
release stay separate documents; the section "With the timed producer" is where
they meet.

## Intent

A component that attaches to a shared-memory runtime must declare, for each
catalog it uses: the catalog descriptor bytes, the catalog reference, the list
of interfaces it uses (number and members), and its instance number. Today the
component author writes this by hand. One consumer lists 31 interfaces by hand,
and lists the whole catalog because writing the exact set is tedious. After the
attach, each feature asks the runtime for a port by interface type, and nothing
checks at compile time that the system declares that use.

The toolchain already knows every input. It should generate the attach data and
typed bind functions per component, so that start-up code names the component
and nothing else, and a use the system does not declare does not compile.

## Goals

1. **One source for the interface set of a component**, in `ridl-ir`: the
   provided interfaces and the required interfaces, as the system declares them.
   This is least privilege: never the whole catalog.
2. **An attach table per component** in the generated Rust crate: plain data a
   runtime client reads before it connects.
3. **Typed bind functions per component** in the generated Rust crate: one
   marker type per component, and a bind per interface that compiles only for an
   interface the system declares for that component. Each crate of a component
   binds its own interface against a shared source of ports that the runtime
   client implements.
4. **The required set in the codegen deployment section**, so that a codegen
   plugin (the Kotlin plugin is the first reader) can generate the same two
   things without a second protocol revision.

## Non-goals

- No generated attach, connect, retry or session code. Those are
  runtime-specific and stay in the runtime client.
- No TypeScript generation in this work. The section "Other languages" states
  what it would be.
- No change to the Kotlin plugin here; only the protocol field it needs.
- No runtime reading of the deployment descriptor for this purpose.
- No lifecycle tracking (activation, restart, suspend and resume). That is a
  separate design, `2026-11-29-service-lifecycle-design.md`, built after this
  one.

## Anti-goals

- A table or a bind that grants more than the system declares.
- One generated object per component that every crate or task of the component
  must share. Interfaces of one component are independent, and sharing one
  object would force a lock between them. When the generated set and what a
  component needs differ, the system gets fixed.
- A table that depends on one deployment. It must be identical in every
  deployment of the system, like the `instances` module.
- A trait in `ridl-rt` that models a session, an attach or a retry policy.

## Constraints

- **The interface set** of a component is: every interface of each service in
  `component.offers` (provided), and the interface of each line in
  `component.requires` (required). `lower_deployment` in
  `crates/ridl-ir/src/codegen.rs` computes `offers` from services and `maps`
  from the per-catalog grants today; it has no per-interface required set. The
  new helper computes the set, and `lower_deployment` is refactored onto it. The
  catalog set of a component's table equals the catalogs of `offers` union
  `maps`.
- **Types.** `Interface::NUMBER`, `Interface::MEMBERS` and `Interface::CATALOG`
  exist in `ridl_rt::contract`. The table and the binds refer to interfaces
  through their generated types.
- **An interface with no generated type** (internal, no declared identity, only
  unsupported members) cannot be attached from Rust. The backend emits no table
  and no binds for a component that uses one, and reports it as a diagnostic at
  a lint level (ADR-0024), not as a build failure: a system may hold components
  that nothing attaches from Rust.
- **Descriptor bytes.** `--emit catalog` writes them outside the crate today.
  `--emit rust` embeds the same bytes as generated constants, so one command is
  enough. The backend therefore needs the inputs of the catalog lowering,
  including the lock history. The hash inside the embedded bytes must equal
  `Interface::CATALOG.hash` of every listed interface; a test pins it.
- **Per system, not per instance.** A component placed several times has one
  table and one marker type. Instance numbers stay in `instances`, and the
  runtime client takes the number as its own argument.
- **Port state.** The port traits of `ridl-rt` take `&mut self` for
  subscriptions, the event queue and pending calls. Two faces must therefore not
  share one port value. Each bind gets its own port.
- **Frozen surfaces** (ADR-0029): `runtime-crates` (the new `ridl-rt` items),
  `generated-crate` (the new modules), `codegen-protocol` (the new field).
- **Generated whenever the workspace has a system**, as `instances` is.

## Approaches

- **A. Data tables only.** Small and neutral. Features still ask for ports by
  type, so only the runtime checks least privilege, at attach.
- **B. A codegen plugin per runtime** that generates the whole start-up module.
  Runtime-specific, in another repository, and it generates code that needs no
  generation.
- **C. The runtime reads the deployment descriptor.** No compile-time check, and
  the descriptor must ship to the target.
- **D. Generated init over a node trait** (attach included). It fixes a session
  abstraction in a frozen `no_std` crate from one runtime's shape, and a
  per-component attach cannot be merged when one process hosts several
  components under one session.
- **E. Tables plus typed binds over a two-method port source (chosen).** The
  compile-time check of D, without attach in generated code or in `ridl-rt`. Two
  shapes were weighed: one struct per component with a field per interface, and
  one bind per interface. The struct binds every port at once in one place,
  which does not fit a component made of several crates, feature-gated
  interfaces, or features that start at different times. The per-interface bind
  is chosen; the struct can be added later on the same functions.

The owner chose least privilege, then E with the protocol field in the first
change, on 2026-11-27, and the per-interface bind on 2026-11-28 after a review
with a consumer. The owner accepts an ADR amendment and a change to the runtime
client.

## Design

### Layer 1 — the interface set (`ridl-ir`)

One function returns, per component of the closure, an ordered list of (catalog,
interface number, role), where role is `Provided`, `Required` or `Both`.
`lower_deployment`, the deployment descriptor lowering and the backends read it.

The codegen deployment section's `Instance` gains
`repeated InterfaceKey requires`, the required interfaces of the instance's
component. `offers` keeps its meaning. A plugin derives the role from the two
lists.

### Layer 2 — the attach table (Rust backend, `ridl-rt`)

`ridl-rt` gains data types, `no_std`, with no trait:

```rust
pub struct CatalogUse {
    pub descriptor: &'static [u8],
    pub interfaces: &'static [InterfaceUse],
}
pub struct InterfaceUse {
    pub catalog: &'static CatalogRef,
    pub number: InterfaceNo,
    pub members: &'static [Member],
    pub role: Role, // Provided, Required, Both
}
pub const fn uses<I: Interface>(role: Role) -> InterfaceUse;
```

The backend emits a `components` module beside `instances`, with the same path
and collision rules, and `CATALOGS: &[CatalogUse]` per component. A runtime
client builds its connect configuration from `CATALOGS` and an instance number.
Tables of several components concatenate, so one process may attach several
components under one session.

### Layer 3 — the typed binds (Rust backend, `ridl-rt`)

`ridl-rt` gains one trait and two marker traits:

```rust
pub trait PortSource {
    type Port;   // implements the port traits the faces need
    type Error;
    fn producer<I: Interface>(&self) -> Result<Self::Port, Self::Error>;
    fn consumer(&self, catalog: &CatalogRef) -> Result<Self::Port, Self::Error>;
}
pub trait Provides<I: Interface> {}
pub trait Requires<I: Interface> {}
```

`PortSource` hands out ports of something already attached. It does not attach.
A runtime may return independent ports or light handles onto one dispatching
session; the generated code does not depend on which.

The backend emits, per component, a marker type with one `Provides` or
`Requires` implementation per interface of the set, and bind functions bounded
on them. A bind asks the source for one port and builds the existing face
through `Bind::new` (which runs the catalog check):

```rust
let link = client::connect(admin, cruise::CATALOGS, instances::...::UNIT)?;

// in any crate of the component, at any time, against the shared link
let speed = Cruise::publisher::<Speed>(&link)?;   // needs Cruise: Provides<Speed>
let brake = Cruise::client::<Brake>(&link)?;      // needs Cruise: Requires<Brake>
```

A bind for an interface the system does not declare does not compile. A second
producer bind for the same interface is refused by the runtime when the port is
requested, not by the compiler. A provided interface with commands or queries
binds to its raw producer port, because `serve` takes the user's provider
implementation. A crate shared by several components stays generic over the
component with a `Provides<I>` or `Requires<I>` bound.

### Refinements made by the plan

The plan (`2026-11-29-component-attach-plan.md`, section "Decisions this plan
adds to the design") fixes the forms this design leaves open, after a reading of
the code. Where a sketch above differs, the plan holds:

- the generated items are in the `instances` module tree, not in a new
  `components` module, because a new top-level module name would refuse existing
  packages of that name;
- the binds are provided methods of a `Component` trait in `ridl-rt`, generic
  over the face type (`let c: cabin::Client<_> = Panel::require(&source)?;`),
  and the table is `Component::CATALOGS`;
- the timed bind is an extension trait in the timed crate, with no feature in
  the generated crate, and has its own plan;
- `ridl-rt-conformance` is not extended.

### With the timed producer

The timed producer (`2026-11-26-timed-producer-design.md`, a separate design)
wraps a producer port so that the contract's `min` and `max` are met by a timer.
It takes any port and does not know this design. Both designs have the same
grain: one producer port per interface, one timer per interface.

Without help, a provided interface with timing takes three steps: ask the source
for the port, wrap it with `timed::<I>()`, build the face. The backend therefore
emits a second bind that does the three:

```rust
let (speed, timer) = Cruise::timed_publisher::<Speed>(&link)?;
tokio::spawn(timer.run());   // or timer.run_blocking() on a thread the component owns
```

- The bind returns the timer and does not start it. The component chooses the
  executor.
- The bind is behind a feature of the generated crate, because it makes the
  generated crate depend on the timed crate. The plain bind stays for a
  component that does not use the timer.
- The bind calls `timed::<I>()` of `ridl-rt-timed`, which exists on every port
  that implements `Attached + Encoded` and returns the wrapped port and an
  unstarted timer. The `spawn` shortcuts of that crate are on its own pair and
  do not apply to the pair this bind returns.
- The timed port reports a failed deferred send through its own
  `take_error(ordinal)`, not through a later `set` or `raise`. The face owns the
  port, so the bind must leave the component a way to call it: a clone of the
  timed port returned beside the face, or an accessor on the face. The builder
  chooses, and checks whether the publisher face exposes its port today.
- The timed crate's API is used as it is. If writing this bind shows that the
  API must change, that change is made in the timed design, not here.

### The ADR amendment

ADR-0021 decision 1 says which connection a catalog is attached to is assigned
outside generated code. That stays true: the caller chooses the source. The
amendment records that generated code may ask a `PortSource` for ports, and that
`ridl-rt` holds that trait and no attach, session or retry abstraction.

### The loopback

`ridl-loopback` implements `PortSource` over its `Node`, so the test suite and
`ridl-rt-conformance` exercise the generated binds. The loopback grants by
catalog, not by interface, so a test may pass a component a stricter runtime
refuses. This work states the gap in the loopback record; a per-interface grant
in the loopback is separate work.

### Other languages

- **Kotlin plugin.** It sees only the codegen request. With the new `requires`
  field it can emit the table and the binds beside its `Instances.kt`. The
  request carries the catalog hash of a region and not the descriptor bytes;
  whether the request gains the bytes or the application loads the file is
  decided with the plugin's change, and is the one open question below.
- **TypeScript.** Consumer-only today: one session is shared by every client and
  dispatches by interface, so no port source is needed. A later change may emit
  a `bind` function per component that returns one client per required
  interface, with the same `components` path.

## Delivery

1. Layer 1 with the protocol field, and layer 2. This replaces the hand-written
   table.
2. Layer 3 (the marker traits and the binds) with the ADR-0021 amendment and the
   loopback implementation.

Each is one pull request; both land before the release that carries the protocol
field, so that the frozen surfaces change once. The timed bind is part of the
second, or a third small pull request, and needs the timed crate on `main`.

The release holds the timed producer and this design. The timed producer merges
first and depends on nothing here, so the release can be cut with the timed
producer alone if this design is late.

## Open question

- Whether the codegen request should carry the catalog descriptor bytes for
  plugins. Default: not in this work; decide it with the Kotlin plugin change.

Note, 2026-11-29: inline services now have generated types (driftsys/ridl#1485),
so an inline service whose face can be carried is attached like a declared
interface. The owner decided that the attach table stays all-or-nothing: a
component whose interfaces do not all have a generated type gets no table and
the lint, and there is no partial table.

## Left to the builder

- The exact names of modules, types, fields and constants.
- The code and level of the lint for a component that uses an interface with no
  generated type.
- The exact form of the bind functions (inherent functions on the marker type,
  or free functions generic over the component).
- The tests: generated-crate snapshot; agreement of the table with the
  deployment descriptor's `offers` and `maps`; the embedded hash check; the
  agreement of the section's `requires` with the table; a compile-fail check
  that a bind for an undeclared interface does not compile; the `demo` gate.

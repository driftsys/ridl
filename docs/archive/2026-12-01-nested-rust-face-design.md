# Nested interface members: the Rust face and the catalog (stage 1)

Status: draft for the owner's approval, 2026-12-01; the owner's answers of
2026-12-10 are folded in (section 2). Issue: driftsys/ridl#1512. Builds on the
language surface of driftsys/ridl#1084 (pull request #1483,
[ADR-0037](../decisions/ADR-0037-nested-interface-members.md)).

## 1. Intent

A contract declares a fixed set of instances of one interface inside another:
`slot0 : Widget` (the named form) and `slots : [Widget; 5]` (the indexed form).
After #1483 such a contract is checked, locked and diffed, and every generator
refuses it with RIDL-167. Each instance already has its own interface number in
`interfaces.lock`.

The owner's first use is **the runtime client attaching a component that
provides an outer interface with nested members**. The component's Rust code
reaches an instance by a run-time index (`slots[i]`). So the first stage has to
reach from the source to an attached component: the plugin protocol, the catalog
descriptor, the attach table, the rsdl lowering and the Rust face.

## 2. Decisions already taken

- **Option C of #1512** (recorded in ADR-0037, Consequences): a component
  provides and requires the outer interface only, as rsdl wires it. The attach
  binds (`Provides<I>`, `Requires<I>`, `provide`, `require`) do not change. Each
  face reads its interface number from a field, and an instance is reached by a
  run-time index. Checked on main at 0adf7e225: a defaulted associated constant
  on `ridl_rt::contract::Interface` passes the freeze gate, including
  `cargo semver-checks`; the loopback grants a port per catalog, not per
  interface; the descriptor verifiers refuse nothing.
- **Catalog: one ordinary interface row per instance (owner, 2026-12-01, option
  A).** Each instance is an `Interface` row of the catalog descriptor with its
  own number and the members of the nested interface, plus one new optional
  field that names the outer interface, the member and the index. A reader that
  ignores the new field sees plain interfaces, so the runtime client attaches a
  component without a change of its own. ADR-0037 rejected flat rows only
  because no consumer existed to design against; the back reference also keeps a
  later grouping additive.
- **Provider: composition (owner, 2026-12-01, option A).** The outer interface's
  `Provider` trait gets one accessor per nested member that returns a provider
  of the nested interface. The generated dispatch routes a claim to the instance
  by its interface number. One `widget::Provider` implementation serves both a
  top-level `Widget` and a nested one.
- **Ports admit what the attach table lists (owner, 2026-12-10).** The design
  must work with a runtime client that admits on a component's port only the
  interface numbers that the component's attach table lists. The attach table
  lists one row per instance (section 5.6), so such a client serves an instance
  with no change of its own, and a client that admits any number of the catalog
  works too. A loopback test pins the rule (section 3).
- **Several views at once (owner, 2026-12-10).** A client holds views of several
  instances of one outer face at the same time, for example `slots(0)` and
  `slots(2)`. A view borrows the outer face through `&self`.
- **Member kinds of stage 1 (owner, 2026-12-10).** Command, query, signal, event
  and `fixed` members of a nested interface are generated. A stream member (a
  query whose reply is a stream) and an upload (a call with a stream argument)
  of a nested interface are refused with a diagnostic, until driftsys/ridl#1516.
- **A `fixed` member is one member per instance (owner, 2026-12-10).** A `fixed`
  of the nested interface is identified by (instance number, ordinal), so each
  instance has its own provisioned value. A value shared by every instance is
  declared on the outer interface. The Rust face emits no method for a `fixed`
  today, nested or not; stage 1 only lists it in each instance row.
- **The `ridl-descriptor` Rust API break is approved (owner, 2026-12-10).** The
  new field `nested_in` stays on `table Interface`. The planus-owned struct
  `ridl_descriptor::Interface` has public fields, so the field is a break of the
  crate's Rust API (`cargo semver-checks` reports
  `constructible_struct_adds_field` on the `runtime-crates` surface): a Rust
  value of `ridl_descriptor::Interface` built field by field must add
  `nested_in`. The change is approved by the steps of "Approve a break" in
  `freeze/README.md`, and its commit is marked breaking. The wire format stays
  additive.
- **Catalog rows keep number order (owner, 2026-12-10).** Instance rows are
  sorted with every other row by (number, name), as today; `nested_in` says
  which outer interface a row belongs to. `Interface::NESTED` and the attach
  table follow the same order.
- **Orphaned lock keys** (owner, 2026-12-01, #1483): an outer `ridl lock` edit
  exits 2 on a key it cannot classify. Nothing here depends on it.

## 3. Goals, non-goals, anti-goals

Goals (stage 1):

- `ridl build --emit rust` of a unit, and of a system, whose contracts hold
  nested members succeeds, and the generated crate compiles under the same gates
  as today's corpus crates (clippy `-D warnings`, edition 2021 and 2024, 32-bit
  and 64-bit, `thumbv7em-none-eabihf` without default features).
- `ridl build --emit catalog` lists each instance as a row.
- A component that provides `Screen` (with `slots : [Widget; 5]` and
  `slot0 : Widget`) is attachable: its attach table lists the outer interface
  and each instance, and its catalog bytes carry the instance rows.
- Over the loopback, a client and a provider exchange a command, a query, a
  signal and an event on `slots[2]`, and on `slots[0]` at the same time, with no
  cross-talk: a value of one instance never reaches another.
- Over the loopback, a client whose port admits only the interface numbers of
  the component's attach table serves `slots[2]`, and refuses a number that the
  attach table does not list.
- A contract without nested members generates the same crate, the same catalog
  bytes and the same catalog hash as before, except where the number by value
  (§5.4) changes the private helpers of a face module (the `iface` field of
  `Client` and `Publisher`, and the number that the private send, poll, future
  and serve helpers take).

Non-goals (later stages, each its own issue):

- Streams and uploads of a nested interface (driftsys/ridl#1516).
- `ridl-rt-timed` over nested instances: `Timed` and `TimedConsumer` keep
  refusing a write or a read of an instance number. Their plan is keyed by
  ordinal only, and must become keyed by (interface number, ordinal).
- The deployment descriptor, `system.proto` routes and regions per instance.
- TypeScript, proto, FlatBuffers, podbuf, and codegen plugins.
- The bounded form `[Widget; 0..5]`, nesting deeper than one level, and a target
  in another unit (all refused by the surface today).

Anti-goals (a failure even if it works):

- A change of any port trait, or of the port key (interface number, ordinal).
- A change the runtime client must make before it can attach a component.
- A breaking change of `ridl-rt`'s public API, of the catalog wire format or of
  the codegen protocol: each addition must pass `cargo xtask freeze check`. The
  one approved exception is the Rust API of `ridl-descriptor` (section 2): its
  owned `Interface` struct gains the field `nested_in`.
- A `Clone` bound added on a port type.
- One instance's view consuming or dropping an event of another instance.

## 4. Approaches considered

Catalog (picked: A).

- **A. One row per instance, with a back reference.** No change in any reader.
- B. A list of instances under the outer row. Compact, but every catalog reader
  (the runtime client, the loopback, the WebSocket transport) must learn it.

Provider (picked: A).

- **A. Composition**: an accessor per member returning the nested provider.
- B. An index parameter on copies of the nested interface's methods. Duplicated
  generated code, and a `Widget` implementation cannot be reused.

Number in the face (picked: uniform, my call).

- **Every face holds its number in a private field**, set from the type constant
  by `new` and from the instance number for a nested view. The fields of
  `Client` and `Publisher` are private today (`face.rs:843`, `:1390`), so the
  added field is not a public API change. One code shape for every face.
- A field only in faces that can be nested: two code shapes for the same module,
  and a `Widget` used both at top level and nested needs both.

## 5. Design

### 5.1 Refusal by emit

RIDL-167 at the build entry (`crates/ridlc/src/lib.rs:1689`) becomes emit-aware.
The IR dumps are already allowed (`Emit::is_ir_dump`). The refusal stops
refusing `rust`, `catalog` and `codegen-model` (a dump like the IR). It still
refuses `ts`, `proto`, `flatbuffers`, `podbuf`, `deployment`, `codegen-request`
and every plugin, and names the first refused emit. A build that asks for an
allowed and a refused emit at once writes nothing (as today). The message points
at the issue of the stage that lifts it.

A build that emits `rust` refuses a nested interface that declares a stream
member or an upload, with one diagnostic per such member that names the member,
the nested interface and driftsys/ridl#1516. The code is a new one after
RIDL-167, added to the catalogue and to `freeze/diagnostics.txt`.

The rsdl refusal (`crates/ridl-sem/src/rsdl/resolve.rs:92-113`) is lifted: a
closure service may list an interface with nested members. Routes and regions
stay at the outer interface, RSDL-403 and RSDL-408 do not change, and an
instance is never wired alone. `ridl check` and `ridl diff` of a system then
accept it.

### 5.2 Codegen protocol

`InteractionSlot` (`model.proto:556-563`) gains a third occupant, `nested`, a
`NestedSlot` message: the member's name spellings (as an interaction carries
them), the reference to the nested interface, the count (absent for the named
form) and the instances in index order, each with its number, provisional flag
and lock key path (`slots.2`). Additive to the `codegen-protocol` surface.
`codegen/lower.rs:1079-1110` fills it instead of an `Unspecified` interaction.

### 5.3 Catalog descriptor and hash

`catalog.fbs` `table Interface` gains one optional field, `nested_in: NestedOf`,
a table with: `outer` (the outer interface's number), `member` (the member
name), and `index` (absent for the named form). An instance row has:

- `name`: the instance's lock key path after the unit, for example
  `cluster.Screen.slots.2`, or `service:app.Doors.left` for an inline shape (the
  same spelling as its lock key, ADR-0037 decision 4);
- `number` and `provisional`: from the IR's `NestedInstance`;
- `members` and `reserved_ordinals`: those of the nested interface.

Instance rows are sorted with every other row by (number, name), as today
(`ridl-descriptor/src/number.rs`); `nested_in` names the outer interface of a
row, so one member's instance rows need not be next to each other. The outer row
does not list the nested member as a member: its ordinal stays held in the outer
ordinal space and carries no channel. `ridl-descriptor/src/lower.rs` stops
skipping `NestedMember`.

The catalog hash covers the instance rows exactly as the descriptor does: the
hash that `ridl-ir`'s `catalog_hash` computes and the hash of the emitted
descriptor stay equal, and a test pins that for a nested contract. A contract
without nested members keeps its hash.

### 5.4 The Rust face

Per interface module (`face.rs:281 one_interface`); inline service shapes take
the same path.

- **Number by value.** `Client` and `Publisher` hold `iface: InterfaceNo`. `new`
  sets it from `<Interface as Interface>::NUMBER`. Every read of the number on
  the client and publisher side reads the field, or a number passed from it,
  instead of the constant. The reads, in `crates/ridl-backend-rust/src/`:
  `face.rs:620`, `:678`, `:750` and `:830` (Client); `face.rs:1259`, `:1302`,
  `:1334` and `:1349` (Publisher); `poll.rs:25` and `:127` (the send helpers);
  `poll.rs:257` (the event poll); `futures.rs:225` and `:437` (the re-send of a
  call future while the port is busy, so a call future carries the number);
  `futures.rs:732` and `:762` (the event wait); and `upload.rs:50`. `serve` and
  `dispatch` (`serve.rs:43`, `:348` and `:415`; `dispatch.rs:27` and `:332`)
  keep the type constant for the outer number and read each instance number from
  `NESTED`. A test fails if any client or publisher site still reads the
  constant for a nested view.
- **Accessors on the outer client and publisher.** For `slots : [Widget; 5]`:
  `pub const SLOTS: usize = 5;` and
  `fn slots(&self, index: usize) ->
  Option<widget::...>` returning a view on
  the outer face's port with the instance's number; `None` when `index >= 5`.
  For `slot0 : Widget`: `fn
  slot0(&self) -> widget::...`. The view borrows the
  outer face's port through `&self`, so several views of one outer face are open
  at the same time; it adds no `Clone` bound on a port. The mechanism is the
  builder's call (§6), within the anti-goals.
- **Events.** The port's event stream is shared by the outer interface and its
  instances. The outer face's `Event` enum gains one variant per nested member,
  carrying the index (absent for the named form) and the nested interface's
  event, and the outer face's event poll routes an occurrence by its interface
  number. A view does not take events from the port.
- **Provider.** The outer `Provider` trait gains, per member, an associated type
  bounded by the nested `Provider` and an accessor:
  `type Slots:
  widget::Provider; fn slots(&mut self, index: usize) -> &mut Self::Slots;`
  and `type Slot0: widget::Provider; fn slot0(&mut self) -> &mut Self::Slot0;`.
  The generated `serve` registers the outer number and each instance number with
  their ordinals. The generated `dispatch` routes a claim by `claim.iface`: the
  outer number to the outer methods, an instance number to the nested dispatch
  on the provider the accessor returns, with that instance's number.
- **The blocking module** gets the same accessors.
- **`Interface` impl.** `NESTED` lists the instances (§5.5) in the (number,
  name) order of the catalog rows (section 2).

### 5.5 `ridl-rt` additions

All additive:

- `contract::NestedInstance { number: InterfaceNo, name: &'static str,
  members: &'static [Member] }`,
  and `const NESTED: &'static [NestedInstance] =
  &[];` on `Interface`. The
  members are needed by the attach table and by the later timed stage.
- `attach::InterfaceUse::instance(outer: Role, instance: &NestedInstance, ...)`,
  a const constructor for an instance row.
- If the view needs it, a port adaptor that forwards to a borrowed port.

### 5.6 Attach table

`instances.rs` emits, beside each `InterfaceUse::of::<Screen>(role)`, one
`InterfaceUse` per entry of `Screen::NESTED` with the same role. The outer row
and its instance rows are in the (number, name) order of the catalog rows
(section 2). The component's embedded catalog bytes (`__CATALOG_*`) carry the
instance rows.

### 5.7 Readers of the catalog

`ridl-loopback` (timings and the member table, `node.rs:119-142`) and
`ridl-transport-ws` (`MemberTable::from_descriptor`) read instance rows as
ordinary interfaces. A test shows each serving an instance number.
`Loopback::register::<I>` (`crates/ridl-loopback/src/lib.rs:497`) registers `I`
and each entry of `I::NESTED`.

## 6. Left to the builder

- The view mechanism of §5.4 (a borrowing port adaptor in `ridl-rt`, a view type
  per module, or another), within the anti-goals; several views of one outer
  face must be open at the same time, and the RefCell-shared client
  (`face.rs:837`) must work too.
- The exact field ids and the Rust names of the new protobuf and FlatBuffers
  items, following the conventions of the files they join.
- Where the nested example lives: a new corpus under
  `crates/ridlc/tests/corpus/` compiled by `just demo` with the gates of the
  third crate, and a loopback round trip test. Not in
  `xtask/tests/freeze-fixtures/generated/`, so the frozen generated-crate copies
  do not change for a reason other than §5.4.
- The new record: an ADR for this stage (the catalog rows, the provider
  composition, the refusal by emit), amending ADR-0037 decision 7 and ADR-0021
  if the attach table rule changes; the book chapter on nested members and
  `docs/design/interaction-face.md` state what is generated.

## 7. Verification

- The loopback round trip of §3, under `just test`.
- `just demo` and `just compat-check` with the nested corpus crate.
- `cargo xtask freeze check`: additions only in `codegen-protocol` and in
  `ridl-rt`'s part of `runtime-crates`. The catalog schema is frozen through
  `ridl-descriptor`'s Rust API, on the `runtime-crates` surface (the `wire` dump
  does not read `catalog.fbs`); there the change is the approved break of
  section 2.
- A contract without nested members: the catalog bytes and hash are equal to
  main's (a test).
- The emit-aware refusal: each refused emit, alone and with `rust`, writes
  nothing (a test per emit).
- The refusal of a stream member and of an upload of a nested interface (a test
  each), and the attach-table port test of §3.

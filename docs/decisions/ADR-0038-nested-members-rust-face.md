# ADR-0038 — The Rust face and the catalog of nested interface members

## Status

_Accepted_ — 2026-12-10. Written from the design for driftsys/ridl#1512, stage
1, and from the owner's decisions of 2026-12-01 (one catalog row per instance,
the provider by composition) and 2026-12-10 (the ports admit what the attach
table lists, several views at once, the member kinds of stage 1, a `fixed`
member per instance, the approved `ridl-descriptor` Rust API break, and the
(number, name) order of the catalog rows).

**Amended 2026-12-12 (driftsys/ridl#1523, #1524, #1525).** `ridl build` also
accepts a nested member for `--emit proto`, `flatbuffers` and `podbuf`. The
proto3 and FlatBuffers outputs write the `<Interface>Ordinal` table of the
nested interface once, the podbuf output writes the heads of its payload types,
and none of the three writes anything for the member or for an instance of it,
because an instance has the ordinal space of the nested interface (ADR-0037) and
no payload of its own. Decisions 1 and 10 list the emits that stay refused after
this amendment.

`ridl diff` needs no change: its nested categories are independent of the
encoding, and its podbuf rules act only on payload layouts, which a nested
member does not have.

Scope: what `ridl build` generates for a unit or a system that holds a nested
interface member ([ADR-0037](ADR-0037-nested-interface-members.md)): the emits
that accept the member, the codegen model, the catalog descriptor, the
deployment descriptor (2026-12-17), the Rust interaction face, the additions to
`ridl-rt`, the attach table and the rsdl lowering. It amends the Scope, the
Context, decisions 4 and 7, two alternatives and the Consequences of ADR-0037,
and adds amendment 24, and the 2026-12-12 amendment of decision 11, to
[ADR-0021](ADR-0021-ridl-rt-0.1-api-and-release.md). The 2026-12-22 amendment
for driftsys/ridl#1554 also amends decision 8 of ADR-0021.

**Amended 2026-12-12 (driftsys/ridl#1518).** The Rust face gives the view of a
nested instance its own `commit`: it publishes only the changes staged under
that instance, through the new provided method
`SignalWriter::commit_interface(iface)` of `ridl-rt`, which defaults to
`commit`; a port that keeps the default, as `ridl_rt_timed::Timed` does, hands
every staged change to its timing state (amended 2026-12-16 below). A top-level
publisher, the outer one included, still commits every change staged on its
port, those staged through its views too. The outer `Publisher` has `commit`
when its interface declares a signal or any nested member's interface does.
Decision 5 says what changes.

**Amended 2026-12-16 (driftsys/ridl#1528).** `ridl-rt-timed` covers a nested
instance: one `Timed` times the outer interface and every number in
`Interface::NESTED`, and `TimedConsumer` watches them. Decision 10 no longer
lists it as refused. `Timed` keeps the default `commit_interface` because it is
a timing wrapper that commits its whole port, not because it stages under one
number; decision 5 and the Alternatives say so. `Timed::signal_sink_in` and
`Timed::event_sink_in` build the sink of a member of one instance, which writes
under the interface number of the instance (driftsys/ridl#1538). `MemberMargins`
sets the margin of a member of the interface with `member`, and of a member of
one instance of a nested member with `member_in`. The consumer takes the
tolerance of a signal in this order: an entry of `ConsumeOptions::signal::<M>`,
which applies to a signal of the outer interface, or of
`ConsumeOptions::signal_in::<M, N>`, which applies to a signal of one instance
of the nested member `N`; else `ConsumeOptions::tolerance`, which applies to
every watched signal, those of instances included; else the port's tolerance
(`SignalReader::tolerance`) for the interface number of the signal. A `NESTED`
table that repeats a number or lists the outer number keeps the first entry for
that number.

**Amended 2026-12-17 (driftsys/ridl#1522).** `ridl build --emit typescript`
accepts a nested member and generates, in the codec module, an accessor and a
client view of each instance of a nested member whose interface has a client
class; a nested interface with no client method, for example one that has
`fixed` members only, gets no accessor and no view (decisions 4 and 5 of this
record say what the Rust face does, and
[the codec table record](../design/ts-codec-table.md#the-client-class), D-36,
says what the TypeScript output does). The TypeScript client is consumer-side
only. Every client class holds its interface number by value, and a view is the
nested interface's own client class under an instance number. The outer class
holds one view per instance, a static count for the indexed form, and an
accessor that returns `undefined` for an index that is not an instance. `bind`
registers the checks of the signals of a nested interface that have a client
method under each instance number. The outer event type has a variant for the
events of an instance. A view's `onEvent` works on its own, unlike the
`next_event` of a Rust view: the TypeScript session keeps a set of listeners for
each interface number, so a second listener takes no occurrence from the first.
A `typescript` build draws RIDL-168 for a stream member or an upload of a nested
interface, with or without `codec = true` (driftsys/ridl#1516), and for a nested
member whose interface another package declares (driftsys/ridl#1540; amended
2026-12-22 below: that refusal now holds only when the package gets no codec
module). A nested member of an inline service body gets nothing in the
TypeScript output (driftsys/ridl#1486) and draws neither refusal there (decision
1). A nested entry of a member table is
`{ ord, kind: "nested", instances, table }`, where `table` is the table of the
nested interface, so `connect` of `@driftsys/ridl-transport-ws` applies the
limits and kinds of the nested members under each instance number from the outer
table alone. The wasm codec does not change.

**Amended 2026-12-17 (driftsys/ridl#1526).** `--emit codegen-request` accepts a
nested member, and a codegen plugin is sent one when the plugin's table in the
root manifest sets `nested-members = true`. The key is a boolean of
`[backend.<language>]` with the default `false`; a plugin whose table does not
set it keeps the RIDL-167 refusal. The request has no new field and the schema
stays `ridl.codegen.v1` (decision 2). Decisions 1, 2 and 10 carry the dated
change.

**Amended 2026-12-17 (driftsys/ridl#1527).** `ridl build --emit deployment`
accepts a nested member. The deployment descriptor lists one `interfaces` row
per instance of a deployed interface, with a `nested_in` back reference as the
catalog has, and the `offers` of an instance that offers an outer interface also
lists the key of each instance of it. `routes` and `links` stay at the outer
interface: the sentence of decision 10 that named routes and regions per
instance is replaced. Decisions 1, 9 and 10 carry the dated change, and
[the deployment descriptor record](../design/deployment-descriptor.md) states
the content of the descriptor. The change adds a field to the Rust struct
`ridl_descriptor::deployment::DeployedInterface`, a break of the
`runtime-crates` surface that the owner approved.

**Amended 2026-12-19 (driftsys/ridl#1538).** The Rust output emits one marker
type for each nested member, named by the rule of the member descriptors
(interface name, then member name), and the type implements
`ridl_rt::contract::NestedMember`. Decision 9 states the item. The marker types
are additive: no existing item of the generated crate changes. The claim table
of the package holds the name of each marker type, so a declaration or a member
that has the same name is refused.

**Amended 2026-12-22 (driftsys/ridl#1540).** The `typescript` emit generates a
nested member whose interface another package of the unit declares. The codec
module of every package exports the factory of each client class, with a doc
comment that carries `@internal`, and the constructor stays private. The module
of the outer interface imports the codec module of the other package and makes
the views through its factory. RIDL-168 remains for a nested member whose
package gets no codec module, in a `typescript` build with `codec = true`.
Decisions 1 and 10 carry the dated change.

**Amended 2026-12-22 (driftsys/ridl#1516).** The Rust face generates a stream
member and an upload of a nested interface, so RIDL-168 no longer refuses them
in a `rust` build. The outer `Streams` holds one `Streams` of the nested
interface for each instance, and the slots of each instance hold their buffers
whether or not a stream runs, so the same member can stream on two instances at
once and neither answers `Busy`. The outer face reaches that `Streams` through a
generic associated type of `__RidlFace`, because the model does not carry the
payload types of an interface of another package. Each instance drives its
streams under a fresh budget of 32 steps for each poll: one shared budget
starved later instances and claims, and a rotation needs state while the count
of instances is static. The inline buffer of each slot is kept; allocating only
while a stream runs and sharing a pool are alternatives that driftsys/ridl#1554
tracks. A `typescript` build still draws RIDL-168 for them, and the message
links driftsys/ridl#1552, because the scope is Rust only. Decisions 1 and 10
carry the dated change.

**Amended 2026-12-22 (driftsys/ridl#1552).** With `codec = true`, the
`typescript` emit generates a stream member and an upload of a nested interface:
a view sends each stream call under its instance number, and the port of an
outer class includes those of its views. No build raises RIDL-168 for them.
Decisions 1 and 10 carry the dated change.

**Amended 2026-12-22 (driftsys/ridl#1554).** A slot holds no buffer while its
stream does not run. Each slot of a stream, of an upload and of the reply of a
duplex call is an `Option<Box<_>>`: the start of the stream allocates it, and
its end or the drop of the server object frees it. A duplex call keeps the
upload buffer until its reply stream ends. This replaces the sentences of the
driftsys/ridl#1516 amendment above on the buffers of the slots, for an interface
with or without nested members. A shared pool was not taken, because a stream
could be refused as `Busy` because of another instance; boxing the byte buffer
only was not taken, because it keeps the buffer of a named element. The
generated face of an interface with a stream member or an upload therefore needs
`alloc`; `ridl-rt` still allocates nothing.

**Amended 2026-12-23 (driftsys/ridl#1486).** The TypeScript codec module writes
the member table and the client class for the inline body of a service, so the
nested members of an inline body get the entry, the accessor, the views, the
checks and the events that those of a declared interface get. A `typescript`
build with `codec = true` raises RIDL-168 for them on the same terms. This
replaces the sentences of this record that say such a member gets nothing in the
TypeScript output. Decisions 1 and 10 carry the dated change.

**Amended 2026-12-25 (driftsys/ridl#1592).** A view of an instance, and the
items the outer face holds for a nested member, cover the members of the nested
interface that its own face carries, and no others. A member whose streams have
a form the Rust face does not carry, such as a query from bytes to bytes, gets
nothing in the holder, as it gets nothing in the face of its interface; a nested
interface with no member the face carries gets no accessor. So that a backend
can apply this to an interface of another package, `NestedTargetMember` gains
`streams`, a `NestedStreams` message with the form of the reply stream and of
each stream parameter, present when the member has two or more streams. The
field is additive and the schema stays `ridl.codegen.v1`. The `serve` of an
outer face registers, for each nested instance, only the ordinals of the calls
the face carries, which is the set that the `serve` of the nested interface
registers. Before this amendment it also registered the ordinals of the calls
the face does not carry, which no generated client method can send. Decisions 2,
5 and 8 carry the dated change.

With the entries of driftsys/ridl#1522 and #1526 above, every in-tree emit
accepts a nested member from 2026-12-17, and the refusal of a codegen plugin
whose table does not set `nested-members = true` is the only RIDL-167 left.
RIDL-168 belongs to `--emit rust` and `--emit typescript`.

## Context

ADR-0037 shipped the language surface of a nested member: a contract that
declares `slot0 : Widget` or `slots : [Widget; 5]` is checked, locked, lowered
to the IR and diffed, each instance has its own interface number in
`interfaces.lock`, and every generator refused the member with RIDL-167. Its
Consequences chose option C of driftsys/ridl#1512 for the Rust face: a component
provides and requires the outer interface only, as rsdl wires it, and each inner
face reads its interface number from a field.

The first consumer is a runtime client that attaches a component which provides
an outer interface with nested members, and whose Rust code reaches an instance
by a run-time index (`slots[i]`). So the first stage reaches from the source to
an attached component: the codegen model, the catalog descriptor, the attach
table, the rsdl lowering and the Rust face. The design for the stage is
[the archived design](../archive/2026-12-01-nested-rust-face-design.md).

## Decisions

1. **The refusal is decided per emit.** RIDL-167 is raised at the build entry
   point only when the unit or the system holds a nested member and the build
   asks for an emit that does not generate one: `typescript`, `codegen-request`,
   `deployment` or a codegen plugin (amended 2026-12-12: `proto`, `flatbuffers`
   and `podbuf` accept the member; amended 2026-12-17: `typescript` accepts it
   too). The message names the first such emit in request order, or the plugin,
   and still links driftsys/ridl#1512 (amended 2026-12-17: `deployment` accepts
   the member, so the emits that stay refused are `typescript`,
   `codegen-request` and every codegen plugin). The IR dumps, `codegen-model`,
   `catalog` and `rust` accept the member, and so do `proto`, `flatbuffers` and
   `podbuf`, and, since 2026-12-17, `typescript` and `deployment`. A build that
   asks for an accepted and a refused emit at once writes nothing. A build that
   emits `rust` raises the new **RIDL-168** for a stream member or an upload of
   a nested interface, one diagnostic at each such member that names the member,
   the nested interface and driftsys/ridl#1516, and for a nested member whose
   interface the Rust emitter skips, at the nested member with the reason of the
   skip. The build then writes nothing. The refusal of a stream member or an
   upload is raised for a `rust` build whatever the encodings of
   `[backend.rust]`. The refusal of a skipped nested interface is raised only
   when `[backend.rust]` lists an encoding, because without one the emitter
   writes the types only and skips no interface; it is also raised when the
   outer interface has a reason of its own to be skipped.

   **Amended 2026-12-17 (driftsys/ridl#1522).** A build that emits `typescript`
   raises RIDL-168 at a stream member or an upload of a nested interface, with
   the same message as a `rust` build and whatever `[backend.typescript]` sets,
   and at a nested member whose interface another package declares
   (driftsys/ridl#1540). The TypeScript client of a nested interface is a view
   that a factory private to the declaring module makes, so a module of another
   package cannot make one. A nested member of an inline service body draws
   neither refusal in a `typescript` build, because the module writes nothing
   for it; a `rust` build keeps the stream refusal and the skip refusal for it.
   A build that emits both `rust` and `typescript` reports each refusal once.

   **Amended 2026-12-22 (driftsys/ridl#1540).** The refusal of a nested member
   whose interface another package declares applies only when that package gets
   no codec module (it has no payload type, no stream call and no nested member
   of an interface of another package) and the build sets `codec = true`. Any
   other such member is generated, because the factory of each client class is
   exported.

   **Amended 2026-12-22 (driftsys/ridl#1516).** A `rust` build no longer raises
   RIDL-168 for a stream member or an upload of a nested interface, because the
   Rust face generates them; the sentences above that say so describe the
   decision as written. A `typescript` build keeps that refusal for a nested
   member of a declared interface, and its message links driftsys/ridl#1552. A
   build that emits both `rust` and `typescript` draws the same refusal as a
   `typescript` build and writes nothing.

   **Amended 2026-12-22 (driftsys/ridl#1552).** A `typescript` build no longer
   raises RIDL-168 for a stream member or an upload of a nested interface,
   because the TypeScript client generates them.

   **Amended 2026-12-23 (driftsys/ridl#1486).** A `typescript` build writes the
   nested members of an inline service body, so the refusal of the amendment of
   2026-12-22 (driftsys/ridl#1540) applies to them as to those of a declared
   interface.

   **Amended 2026-12-17 (driftsys/ridl#1526).** `codegen-request` accepts the
   member, so `typescript` is the only emit that stays refused. A codegen plugin
   is refused unless its table sets `nested-members = true`: the build names the
   first plugin, in command-line order, whose `[backend.<language>]` table does
   not set the key, where `<language>` is the name in
   `--plugin <language>[=<path>]`, and writes nothing and runs no plugin. A
   build that asks for `typescript` beside a plugin names the emit. The key has
   no effect on an in-tree emit and draws no diagnostic there, because one table
   name serves both the emit and the plugin of that name (`[backend.rust]`
   serves `--emit rust` and `--plugin rust`). RIDL-168 stays bound to
   `--emit rust`: a plugin that cannot generate a part of a nested member
   answers with an error diagnostic of its own, and the host writes no file of
   that response. Files of another emit or plugin of the same build can already
   be written. The key is one line of the `manifest` surface of the stability
   freeze (`freeze/manifest.txt`), and the line is an addition. With the
   amendment of driftsys/ridl#1522 above, `typescript` accepts the member too,
   so every emit accepts it and the plugin refusal is the only RIDL-167 left.
   RIDL-168 then belongs to `--emit rust` and `--emit typescript`, and is not
   raised for a plugin or for `codegen-request`.

2. **The codegen model carries the member as a third occupant of a slot.**
   `InteractionSlot.nested = 12` is a `NestedSlot` message: the member's name
   spellings, a `NestedTarget` (the canonical reference, the package and the
   name of the nested interface, and its members as `NestedTargetMember` entries
   with ordinal, kind, a `streamed` flag and, amended 2026-12-25
   (driftsys/ridl#1592), the stream forms of a member with two or more streams),
   the count (absent for the named form) and the instances in index order as
   `NestedInstanceSlot` entries, each with its number, its provisional flag, its
   lock key path (`slots.2`) and its catalog row name. A nested slot takes no
   row of the outer interface's members. The change is additive to the
   `codegen-protocol` surface.

   **Amended 2026-12-17 (driftsys/ridl#1526).** The request sends these fields
   and adds none: its `model` is the value of `--emit codegen-model`, and
   `schema` stays `ridl.codegen.v1`, because the IR specification (§6) counts a
   new `oneof` member and a message reached only through it as additive, and §7
   reserves a new package for a breaking change. The deployment section of the
   request is unchanged: a `Region` lists the outer interface and no instance,
   and a plugin finds the instance numbers of that interface in the nested slot
   of the model. The host does not add the key to the `options` of the request.
   The book chapter on codegen plugins lists the source of each field of a
   catalog instance row in the request.

3. **The catalog has one ordinary interface row per instance.** An instance row
   has the instance's catalog row name (`cluster.Screen.slots.2`, or
   `service:app.Doors.left` for an inline shape, the spelling of its lock key),
   its own `number` and `provisional`, and the `members` and `reserved_ordinals`
   of the nested interface. `table Interface` gains the optional field
   `nested_in: NestedOf`, with `outer` (the outer interface's number), `member`
   (the member name) and `index` (absent for the named form); it is absent on
   every other row. A reader that ignores the field sees plain interfaces. Every
   row, instance rows included, is sorted by (number, name), so the instance
   rows of one member are not always next to each other or to their outer row.
   The outer row lists no member for the nested ordinal. The catalog hash does
   not change: `reduced_unit` already keeps the outer interface's nested member
   with every instance number, and the hash that `ridl_ir::catalog_hash`
   computes equals the hash in the emitted descriptor. This change keeps the
   catalog bytes and the hash of a contract without nested members.

4. **Every face holds its interface number by value.** `Client` and `Publisher`
   hold a private `iface` field, which `new` sets from the type's `NUMBER`, and
   every read, subscription, send, re-send while the port is busy, event wait,
   signal write and event raise reads that field or a number passed from it. One
   code shape serves a top-level face and a nested view. The change to a face
   without nested members is in private items only.

5. **A nested instance is reached through a view that borrows the outer face.**
   An outer `Client` has an accessor for each nested member whose interface has
   a signal, an event, a command or a query:
   `fn slots(&self, index: usize) -> Option<widget::Client<Borrowed<'_, P>>>`,
   `None` when `index` is the count or more, with an associated constant with
   the count (`Client::<P>::SLOTS`), for the indexed form, and
   `fn slot0(&self) -> widget::Client<Borrowed<'_, P>>`, with no constant, for
   the named form. A nested interface with `fixed` members only has no accessor.
   The outer `Publisher` has the same accessors, returning `widget::Publisher`
   views, for each nested member whose interface has a signal or an event. The
   blocking module, emitted when the outer interface or a nested member's
   interface has an event or a call that has no stream parameter and no streamed
   reply, has the async client's accessors; each returns the nested interface's
   blocking client when that interface has an event or a call, and the async
   view otherwise. An outer face that hands out views holds its port in a
   `RefCell`, so it is not `Sync`. A view is the nested interface's own face
   over `ridl_rt::port::Borrowed`, which borrows the cell for the length of one
   port call, so several views of one face are open at the same time, and no
   port type gains a `Clone` bound. `Borrowed`'s `EventSource::next` returns the
   new `ReadError::Borrowed` and takes nothing, so a view never drops an
   occurrence of another instance. The `commit` of a view publishes only its
   instance when the port overrides `commit_interface` (the default body calls
   `commit`; the loopback overrides it and `ridl_rt_timed::Timed` keeps the
   default, as a timing wrapper that commits its whole port): the view calls
   `SignalWriter::commit_interface` with the instance's interface number, and a
   top-level publisher calls `commit`, which publishes every change staged on
   the port (amended 2026-12-12, driftsys/ridl#1518). The outer `Publisher` has
   `commit` when the outer interface declares a signal of its own or any nested
   member's interface does.

   **Amended 2026-12-22 (driftsys/ridl#1516).** The sentence above on the
   blocking module describes the rule for a nested interface with no stream
   member. The blocking module is emitted when a nested member's interface has
   an event or any call, a stream query included, and, as before, when the outer
   interface has an event, a command or a query with a plain reply; an upload
   with a plain reply adds blocking `serve` only. An accessor returns the nested
   interface's blocking client when that interface has an event or a call that
   has no stream parameter and no streamed reply, and the async view otherwise,
   so a nested interface with a stream query alone has a blocking module whose
   accessor returns the async view.

   **Amended 2026-12-25 (driftsys/ridl#1592).** In this decision, a member that
   a nested interface "has" is a member that the face of that interface carries.
   A nested interface whose members are all outside the face has no accessor.

6. **Events are routed by interface number.** The port's event stream is shared
   by the outer interface and its instances. The outer `Event` enum gains one
   variant per nested member whose interface has an event,
   `Slots(usize, widget::Event)` and `Slot0(widget::Event)`, and the outer event
   poll routes an occurrence by its interface number. An `Event` enum with such
   a variant derives `Debug`, `Clone` and `PartialEq` only. `next_event` waits
   on the outer number and on the number of every instance of a member whose
   interface has an event.

7. **The outer buffers hold the nested payloads.** The outer interface's
   `Sizes::MAX_BUFFER_SIZE` is the largest of its own call payloads and of each
   nested interface's `MAX_BUFFER_SIZE`, and its
   `Sizes::EVENT_SOURCE_BUFFER_SIZE` the largest of its own event payloads and
   of each nested interface's `EVENT_SOURCE_BUFFER_SIZE`, because the outer
   `serve` reads an instance's claim and the outer event poll reads an
   instance's occurrence into the outer buffer. `RESERVATIONS` stays parallel to
   `MEMBERS`.

8. **The provider is a composition.** The outer `Provider` trait, `dispatch` and
   `serve` are emitted when the outer interface has a command, a query or a
   stream member, or a nested member's interface has a command or a query. The
   trait gains, for each nested member whose interface has a command or a query,
   an associated type bounded by the nested `Provider` and an accessor:
   `type Slots: widget::Provider;` with
   `fn slots(&mut self, index: usize) -> &mut Self::Slots;`, and
   `type Slot0: widget::Provider;` with
   `fn slot0(&mut self) -> &mut Self::Slot0;`. One `widget::Provider`
   implementation serves a top-level `Widget` and a nested one. The generated
   `serve` registers the outer number when the outer interface has a call of its
   own, and each instance number of a member whose interface has a call, with
   their ordinals. It calls `Handler::serve` for those numbers in turn and stops
   at the first refusal, which the future resolves to as `ProviderError::Serve`;
   a number served before the refusal stays registered with the handler, because
   `Handler` has no call that withdraws a number. `dispatch` routes a claim by
   `claim.iface` to the outer methods or to the nested dispatch on the provider
   the accessor returns, and answers `UnknownInteraction` for any other number.
   Each face module has a crate-private trait through which the outer face
   reaches an instance's check registration, event decoding and claim dispatch,
   so a generic outer item names one predicate per nested interface and never
   the nested payload types.

   **Amended 2026-12-25 (driftsys/ridl#1592).** In this decision, a command or a
   query of a nested member's interface is one that the face of that interface
   carries. A member whose interface has no such call gets no associated type
   and no accessor, and `serve` registers, for each instance number, only the
   ordinals of the calls the face carries.

9. **The descriptors list the instances, and so does the attach table.**
   `ridl_rt::contract::Interface` gains
   `const NESTED: &'static [NestedInstance] = &[]`, and the generated
   `impl Interface` of an outer interface lists one `NestedInstance` (number,
   catalog row name, members) per instance, in the order of the catalog rows.
   The attach table of a system component lists, beside the row of each outer
   interface it uses, one `InterfaceUse::instance` row per entry of `NESTED`
   with the outer row's role, in (number, name) order with the outer row;
   `Provides` and `Requires` stay one impl per outer interface. A runtime client
   that admits on a port only the numbers of the component's attach table
   therefore serves an instance. The rsdl lowering accepts a system whose
   closure service lists an interface with nested members: routes and regions
   stay at the outer interface, an instance is never wired alone, and RSDL-403
   and RSDL-408 do not change. `ridl check` and `ridl diff` of such a system
   succeed. `Loopback::register` records the timings of each entry of `NESTED`.

   **Amended 2026-12-17 (driftsys/ridl#1527).** The deployment descriptor lists
   the instances in the same way: `interfaces` has one row per instance of a
   deployed interface in (number, name) order with the rows of its catalog, with
   the `inline` and `service` of the outer row and the `nested_in` of the
   catalog row, and `offers` of an instance that offers an outer interface lists
   each instance key of it. The attach table's rule, that the provider of an
   outer interface provides each instance, is the rule for `offers`. `links` and
   `routes` stay at the outer interface, as `Provides` and `Requires` stay one
   impl per outer interface.

   **Amended 2026-12-19 (driftsys/ridl#1538).** The generated crate has one
   marker type for each nested member, emitted wherever `Interface::NESTED` is
   emitted: for `slots` of `Screen`, `ScreenSlots`, and for `slot0`,
   `ScreenSlot0`. It is a unit struct, `pub` under `#[doc(hidden)]` like a
   member descriptor, and `pub(crate)` for a nested member of an `internal`
   interface. It implements `ridl_rt::contract::NestedMember`: `Outer` is the
   descriptor of the interface that declares the member, `Iface` is the
   descriptor of the interface it nests, and `INSTANCES` lists the interface
   numbers of the instances in index order, the numbers that `NESTED` of the
   outer interface holds. The name is claimed in the type and value namespaces
   of the package, beside the descriptors of the interactions, so two members
   whose CamelCase is one name are refused at the descriptor, before the tables
   of a face module see them. No inherent constant is added to an interface
   marker type.

10. **What stays refused, and where it is tracked.** A stream member or an
    upload of a nested interface (RIDL-168, driftsys/ridl#1516), in a `rust`
    build and, for a nested member of a declared interface, in a `typescript`
    build (amended 2026-12-22, driftsys/ridl#1516: the `rust` build generates
    them, and the `typescript` refusal is tracked by driftsys/ridl#1552; amended
    2026-12-22, driftsys/ridl#1552: the `typescript` build with `codec = true`
    generates them too); an interface of another package that gets no codec
    module and that a declared interface nests, in a `typescript` build with
    `codec = true` (RIDL-168; amended 2026-12-22, driftsys/ridl#1540: any other
    interface of another package is generated); a nested member of an inline
    service body in the TypeScript output, which gets nothing and draws no
    diagnostic (driftsys/ridl#1486); the codegen request and every codegen
    plugin (RIDL-167; proto, FlatBuffers and podbuf accept the member since
    2026-12-12 and TypeScript since 2026-12-17, see the Status); and the bounded
    form, nesting deeper than one level, and a target in another unit, which the
    surface refuses. Amended 2026-12-17: `--emit deployment` is no longer
    refused, and the routes and links of a deployment descriptor stay at the
    outer interface, not per instance (decision 9). Amended 2026-12-17
    (driftsys/ridl#1526): `--emit codegen-request` is no longer refused, and a
    codegen plugin is refused only when its table does not set
    `nested-members = true` (decision 1); with the change of driftsys/ridl#1522,
    no in-tree emit is refused. The Rust face emits no method for a `fixed`
    member, nested or not; a `fixed` member of a nested interface is listed once
    in each instance row, keyed by (instance number, ordinal). The sinks of
    `ridl-rt-timed` take the member of an instance through `signal_sink_in` and
    `event_sink_in`, as `MemberMargins::member_in` does: each checks the member
    against the nested member at compile time, and `signal_sink` and
    `event_sink` still require a member of the interface itself
    (driftsys/ridl#1538). Amended 2026-12-23 (driftsys/ridl#1486): a nested
    member of an inline service body is generated in the TypeScript output, and
    draws RIDL-168 on the same terms as one of a declared interface.

## Alternatives considered

Wire schemas of a nested member, amendment of 2026-12-12 (picked: write nothing
for the member). Rejected: an `Ordinal` table or a message per instance. An
instance is addressed by its own interface number and shares the ordinal table
of the nested interface, so a table per instance would repeat the table of
`Widget` once for each instance and give a reader a second name for one
interaction.

Catalog (picked: A).

- **A. One row per instance, with a back reference.** No change in any reader.
- B. A list of instances under the outer row. Compact, but every catalog reader
  (the runtime client, the loopback, the WebSocket transport) must learn it.

Provider (picked: A).

- **A. Composition**: an accessor per member returning the nested provider.
- B. An index parameter on copies of the nested interface's methods. Duplicated
  generated code, and a `Widget` implementation cannot be reused.

Number in the face (picked: uniform).

- **Every face holds its number in a private field**, set from the type constant
  by `new` and from the instance number for a nested view. The fields of
  `Client` and `Publisher` are private, so the added field is not a public API
  change. One code shape for every face.
- A field only in faces that can be nested: two code shapes for the same module,
  and a `Widget` used both at top level and nested needs both.

Per-instance commit (amended 2026-12-12, picked: A, owner 2026-12-11).

- **A. A provided trait method.** `SignalWriter::commit_interface(iface)` has a
  default body that calls `commit`, so a runtime that does not override it still
  compiles and loses no value. The runtimes in this repository override it,
  except `ridl_rt_timed::Timed`, which keeps the default by design: it is a
  timing wrapper that commits its whole port, so a commit through any number
  hands every write that the clone staged to the timing state, which decides
  when each one is sent. Additive: no freeze break and no breaking release.
- B. The same method, required. The compiler enforces the promise, but it is a
  breaking change of `ridl-rt` and breaks every runtime outside this repository.
  Rejected for the cost.
- C. Buffer in the generated views, with no runtime change. Rejected: a `set`
  error would move to `commit`, which cannot fail; the generated crate would
  need allocated buffers in its no-standard-library configuration; and a value
  staged directly on the shared port would still be published by the commit of
  another view.

Timing state of `ridl-rt-timed` over instances (amended 2026-12-16, picked: B).

- **A. One flat core keyed by (number, ordinal).** Every engine type and every
  engine test changes its key, and the drain report has to split the pairs back
  into the outer and the instance counts. Rejected for the cost.
- **B. One unchanged core per interface number**, in subtree order, behind one
  wrapper. The engine and its tests do not change, and each instance's drain
  report and deferred errors stay in its own core, which the additive report
  needs. The walk of the subtree is one level deep, because the language refuses
  deeper nesting (ADR-0037); a deeper walk needs a new field on `NestedInstance`
  first.
- **C. One `Timed` per instance over a shared inner port.** Each view would need
  a wrapper and a timer of its own, and the outer face holds one port. Rejected.

Naming one instance for the timing functions (amended 2026-12-19, picked: B,
owner 2026-12-19, driftsys/ridl#1538). The program has to name one instance of a
nested member, and the compiler has to check two relations: the member type
belongs to the nested interface, and the instance belongs to the wrapped
interface.

- A. A raw interface number, as in `signal_sink_at::<WidgetLevel>(number)`. It
  changes `ridl-rt-timed` only. The program finds the number in `NESTED` by
  position or by a name string such as `"Screen.slots.1"`, and a number of
  another interface is found only when the program runs. The numbers of one
  member are not contiguous and are not ordered by index, so the position in
  `NESTED` is not the index. Rejected.
- **B. A generated marker type per nested member, and a handle built from it and
  an index** (decision 9). The compiler checks both relations, and the spelling
  matches the face accessor (`slots(1)`). The functions of A become the internal
  layer under it: each sink holds the interface number it writes under. It adds
  to `ridl-rt` and to the generated crate, and every addition is additive.
- C. The member name and an index as values, as in
  `signal_sink_in::<WidgetLevel>("slots", 1)`. No change to generation, and a
  wrong name is found only when the program runs. Rejected.

One constraint decided the form of B. No inherent constant is added to an
interface marker type, because `Screen::NAME` would then stop naming
`Interface::NAME` for a nested member called `name`; the marker type of the
member carries the descriptor instead. The change leaves out the behaviour of
timing, which the key of (interface number, ordinal) already handles, any typed
setter in `ridl-loopback` (`Loopback::set_signal_tolerance_at` reaches a nested
signal with the number that `Instance::number` returns), any TypeScript change
(TypeScript has no producer timing, driftsys/ridl#1490), and any change to the
codegen `Model` or to a codegen plugin. A handle names one level, because
nesting is one level deep (ADR-0037).

As built, four points differ from the design that stated B. The `Sink`
implementations of `SignalSink` and `OccurrenceSink` were relaxed in place to
`M: Signal` and `M: Event`, because the sink holds the number it writes under
and the constructors check the member. `ConsumeOptions` and `MemberMargins` key
an entry by (interface number, ordinal), and `member` and `signal` record under
`I::NUMBER`. A package that declares a type named like the marker type of a
nested member is refused by the name claim of the package. `timed_with_margins`
gives `build_plan` the entries of each interface number, where the design says
it passes the entries of the outer interface only.

The commit of the outer `Publisher` (owner ruling 2026-12-11, option (a)):

- **Publish everything staged on the face**, the outer interface's own signals
  and every instance's, in one commit. On a port that stamps at its commit, as
  the loopback does, the publication has one stamp, and a provider can update
  several instances in one coherent publication. Over `ridl_rt_timed::Timed` the
  commit hands every write to the timing state, and each signal is sent when its
  own timing allows: the sends of one commit that go out at once share one inner
  commit and one stamp, and a write that a `min` window or a strict period holds
  is sent later, with a stamp of its own.
- Publishing only the outer interface's own signals would leave a value staged
  through a view unpublished until the view commits, and a provider could not
  publish several instances coherently.

The TypeScript view of a nested interface that another package declares,
amendment of 2026-12-22 (driftsys/ridl#1540; picked: A for the factory, the
whole model of the other package for the facts).

- **A. Every codec module exports the factory of each client class**, marked
  `@internal`. Chosen by the owner. The output of a package does not depend on
  which other packages nest its interfaces, and no model or protocol changes.
- B. Export the factory only where another package nests the interface. Exact
  output, but `ridlc` must pass that set to the backend, the backend's public
  function gains a parameter, and the module of a package changes when a
  consumer starts to nest one of its interfaces.
- C. A registry of factories in `@driftsys/ridl-runtime`, keyed by name. No new
  export, but it changes the runtime package, and a missing entry fails at run
  time instead of at type check.

The codegen model describes a nested interface of another package by the number
and the kind of its members only, which is not enough to know whether it has a
client class, its signal names or its port type. The backend reads the whole
model of each other package from the build (`RawIr::others`) and applies the
rules of its own package to it, so the codegen protocol does not change and the
output of a package depends on the packages it imports, never on its users. One
RIDL-168 refusal remains: a package that has no payload type, no stream call and
no nested member of an interface of another package gets no codec module, so
there is nothing to import. Only an interface with no member reaches it, because
any member that carries a payload or a stream gives the package a codec module.

An earlier draft of the design (section 5.3) placed instance rows after their
outer row. The owner ruled on 2026-12-10 to keep the (number, name) order of
every row, so that the catalog's row order rule does not change; `nested_in`
names the outer interface of a row instead. The archived design records that
ruling (section 2, "Catalog rows keep number order").

The memory of the stream slots, amendment of 2026-12-22 (driftsys/ridl#1554;
picked: A).

- **A. The whole slot on the heap while its stream runs.** Chosen. One rule
  covers bytes, text, named elements, uploads and the reply of a duplex call.
- B. Only the byte buffer on the heap. It saves as much for bytes and text, but
  keeps the buffer of a named element, which can be as large as the limit of the
  member, and the driver of an upload would still move that slot out and back on
  every poll.
- C. A fixed pool shared by the slots. It allocates nothing while a stream runs
  and fits a target that forbids allocation after start, but a stream can be
  refused as `Busy` because of another instance, and the generated code already
  allocates on such a target for strings and lists.
- D. A cargo feature that selects the layout. It gives two layouts to test, for
  a configuration that no target needs, because there is always an allocator.

## Consequences

- **`ridl-descriptor`'s Rust API breaks.** The planus-owned struct
  `ridl_descriptor::Interface` has public fields, so a value built field by
  field must add `nested_in`. The owner approved the break on 2026-12-10 under
  "Approve a break" in [freeze/README.md](../../freeze/README.md): the
  `runtime-crates` row of `freeze/surfaces.toml` is removed, the surface stays
  required, and the row is restored with a new baseline before the next release
  (driftsys/ridl#1519). The catalog wire format stays additive: a file written
  before the field existed verifies and reads as before.
- **`ridl-rt` gains items only.** `NestedInstance`, `Interface::NESTED`,
  `InterfaceUse::instance`, `port::Borrowed` and `ReadError::Borrowed` (ADR-0021
  amendment 24), the trait `NestedMember` and the type `Instance<N>` of
  `ridl_rt::contract`, and the provided method `SignalWriter::commit_interface`
  (the 2026-12-12 amendment of ADR-0021 decision 11). `ReadError` is
  `#[non_exhaustive]`, so the variant is additive.
- **`ridl-rt-timed` gains items only.** `Timed::take_error_of`,
  `DrainReport::nested`, `Timed::signal_sink_in` and `Timed::event_sink_in`,
  `MemberMargins::member_in`, `ConsumeOptions::signal_in`, the `TimedError`
  variants `InstanceRefreshUnmeetable` and `InstancePeriodTooShort`, and the
  `Update` variants `InstanceSample`, `InstanceStale` and `InstanceFresh`. The
  struct and the two enums are `#[non_exhaustive]`, so the additions pass
  `cargo semver-checks` against the baseline of the `runtime-crates` row.
- **A face without nested members changes in private items only**, and this
  change keeps its catalog bytes and hash.
- **The nested corpus is a gate.** `just demo` generates
  `crates/ridlc/tests/corpus/nested-face` into `examples/cabin/generated-nested`
  and checks it with the gates of the other corpus crates, and
  `just compat-check` generates its own copy under
  `target/compat-check/nested-face` and builds it at the minimum Rust version.

## Documents amended

| Document                                                                                                                                                                              | Change                                                                                                                                                                                              |
| ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| [ADR-0037](ADR-0037-nested-interface-members.md) Status, Scope, Context, decisions 4 and 7, Alternatives, Consequences                                                                | dated amendment paragraphs: the refusal by emit, RIDL-168, the catalog rows, the Rust face, the commit of an instance, the `ridl-rt` additions and `deployment` (2026-12-17)                        |
| [ADR-0022](ADR-0022-rsdl-system-in-the-ir.md) Status, decision 12                                                                                                                     | the descriptor's rows of nested instances and their keys in `offers` (2026-12-17)                                                                                                                   |
| [ADR-0021](ADR-0021-ridl-rt-0.1-api-and-release.md) Status, decision 24                                                                                                               | amendments 24 and 25: the `ridl-rt` additions                                                                                                                                                       |
| ADR index, family overview §2 and §5                                                                                                                                                  | the entry and the inventory row of this record; the amendment notes; decision ledger rows 46 and 47                                                                                                 |
| ridl reference §14.1, §16.4                                                                                                                                                           | the emits that accept a nested member, RIDL-167 narrowed, RIDL-168                                                                                                                                  |
| [the book chapter](../book/nested-members.md)                                                                                                                                         | "What is generated"                                                                                                                                                                                 |
| [the codec table record](../design/ts-codec-table.md)                                                                                                                                 | D-8, D-30 to D-35 and the new D-36: the accessors, the views, the checks, the events and the refusals of the TypeScript client                                                                      |
| [the nested members chapter](../book/nested-members.md), [the codec table record](../design/ts-codec-table.md)                                                                        | the import of another package's codec module, the exported factory and the narrowed refusal (2026-12-22)                                                                                            |
| [interaction face](../design/interaction-face.md), "Nested members"                                                                                                                   | the accessors, the views, the events, the provider and the sizes                                                                                                                                    |
| [catalog descriptor](../design/catalog-descriptor.md), [`ridl-rt`](../design/ridl-rt.md)                                                                                              | the instance rows and `nested_in`; `NESTED`, `NestedInstance`, `Borrowed`, `ReadError::Borrowed`                                                                                                    |
| [interaction face](../design/interaction-face.md), "The descriptors", [the name collisions note](../technotes/rust-backend-name-collisions.md)                                        | the marker type of a nested member and its claim (2026-12-19)                                                                                                                                       |
| [`ridl-loopback`](../design/ridl-loopback.md)                                                                                                                                         | the timing registration of each instance in `NESTED`                                                                                                                                                |
| [generated code](../book/generated-code.md), the timed bind                                                                                                                           | the timed bind of an outer face times its views (2026-12-16)                                                                                                                                        |
| [the catalog descriptor chapter](../book/catalog-descriptor.md)                                                                                                                       | the instance rows                                                                                                                                                                                   |
| [the deployment descriptor record](../design/deployment-descriptor.md)                                                                                                                | the instance rows, `nested_in`, the instance keys of `offers`, the decision on nested instances (2026-12-17)                                                                                        |
| [the CLI reference](../book/cli-reference.md)                                                                                                                                         | RIDL-168 for an interface that nests a skipped interface; the face parts that a nested member's interface calls for                                                                                 |
| [generated code](../book/generated-code.md), "The face"                                                                                                                               | the face items that a nested member's interface calls for                                                                                                                                           |
| [`ridl-rt` by example](../technotes/ridl-rt-by-example.md)                                                                                                                            | the interface number held by the client, and `NESTED`                                                                                                                                               |
| [the codegen plugin chapter](../book/codegen-plugins.md), [the design](../design/codegen-plugins.md)                                                                                  | the `nested-members` key, the nested slots of the request and the known limit of `ridlc-gen-rust` (2026-12-17)                                                                                      |
| [ADR-0021](ADR-0021-ridl-rt-0.1-api-and-release.md) Status, decision 24, [`ridl-rt`](../design/ridl-rt.md)                                                                            | `StreamCaller` for `Borrowed`, so a view of an instance sends its stream calls (2026-12-22)                                                                                                         |
| [ADR-0037](ADR-0037-nested-interface-members.md) Status, Consequences                                                                                                                 | the amendment paragraph and the first bullet: the Rust face generates streams and uploads of a nested interface (2026-12-22)                                                                        |
| [interaction face](../design/interaction-face.md), "Nested members", [the book chapter](../book/nested-members.md), [writing a port](../book/writing-a-port.md)                       | the streams and uploads of an instance, the per-instance budget, the memory and the stack of the server object, the blocking accessor of a stream query, the ports an outer face needs (2026-12-22) |
| [the CLI reference](../book/cli-reference.md), ridl reference §14.1, [the codec table record](../design/ts-codec-table.md), [the design of the plugins](../design/codegen-plugins.md) | RIDL-168 for a stream member or an upload of a nested interface only in a `typescript` build, with driftsys/ridl#1552 (2026-12-22)                                                                  |
| ADR-0037, the codec table record, interaction face, the nested members chapter, the CLI reference, ridl §14.1                                                                         | the TypeScript client generates streams and uploads of a nested interface (2026-12-22)                                                                                                              |
| [interaction face](../design/interaction-face.md), "Nested members", [the book chapter](../book/nested-members.md), [writing a codegen plugin](../book/codegen-plugins.md)            | a nested member gets the items its interface's face carries, and `NestedTargetMember.streams` (2026-12-25)                                                                                          |
| [ADR-0021](ADR-0021-ridl-rt-0.1-api-and-release.md) Status, decision 8                                                                                                                | the allocator that a package with a stream or an upload needs (2026-12-22)                                                                                                                          |
| [interaction face](../design/interaction-face.md), [the book chapter](../book/nested-members.md), [generated code](../book/generated-code.md)                                         | the slots on the heap while a stream or an upload runs, the allocator, the stack of a start (2026-12-22)                                                                                            |
| ADR-0034, ADR-0037, the codec table record, the nested members and generated code chapters, the CLI reference, ridl §14.1 and §16                                                     | the TypeScript client of an inline service body, its nested members and RIDL-168 for them (2026-12-23)                                                                                              |

## References

- driftsys/ridl#1512 — the issue.
- driftsys/ridl#1516 — streams and uploads of a nested interface; the Rust face
  generates them since 2026-12-22.
- driftsys/ridl#1552 — streams and uploads of a nested interface in the
  TypeScript output; generated since 2026-12-22.
- driftsys/ridl#1554 — the memory of the stream slots of nested instances.
- driftsys/ridl#1518 — per-instance commit, added 2026-12-12.
- driftsys/ridl#1519 — the restore of the `runtime-crates` freeze row.
- driftsys/ridl#1528 — `ridl-rt-timed` over an instance, added 2026-12-16.
- driftsys/ridl#1527 — the deployment descriptor over an instance, added
  2026-12-17.
- driftsys/ridl#1526 — nested members in the codegen request and in codegen
  plugins, added 2026-12-17.
- driftsys/ridl#1538 — the sinks and `MemberMargins` for a member of an
  instance; `MemberMargins::member_in`, `Timed::signal_sink_in` and
  `Timed::event_sink_in` cover it.
- [ADR-0021](ADR-0021-ridl-rt-0.1-api-and-release.md) decision 10 — what counts
  as a breaking change of `ridl-rt`.
- [ADR-0023](ADR-0023-interaction-face-generation.md) — the interaction face.
- [ADR-0029](ADR-0029-stability-policy.md) — the frozen surfaces.
- [ADR-0037](ADR-0037-nested-interface-members.md) — the language surface.

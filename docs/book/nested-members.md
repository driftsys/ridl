# Nested interface members

A screen that holds five widgets is five instances of one interface, and each
instance has its own channels and its own sequence counter. The language also
gives each instance its own `commit`, and so does the Rust face: the view of an
instance publishes only that instance on a runtime that overrides
`SignalWriter::commit_interface`, which a timed port does not
([driftsys/ridl#1518][i1518], and [What is generated](#what-is-generated) for
the timed bind). A nested member declares them once: a member of an interface
body that names another interface, instead of a signal, an event, a command or a
query. This chapter shows how to write one, what the lock records for it, how a
consumer addresses an instance, what `ridl build` generates for one, and how to
evolve one.

`ridl build` writes the IR dumps, the codegen model, the catalog descriptor, the
deployment descriptor, the Rust face, the TypeScript client, the codegen request
and the proto3, FlatBuffers and podbuf outputs of a unit or a system that holds
a nested member. A codegen plugin is refused unless its table sets
`nested-members = true`. [What is generated](#what-is-generated) lists them.

## Declaring a nested member

A nested member is written as a struct field is, with a name, a colon and a
type. The type is the name of an interface, or `[Interface; N]` for `N`
instances of it, with `N` an integer literal from 1 to 255.

```ridl
package book.nested

/// A fill level, in percent.
type Percent: integer [0..100]

/// One widget of a screen.
interface Widget {
  /// How full the widget is.
  signal data: Percent @[50ms..200ms]
}

/// A screen that holds widgets.
interface Screen {
  /// The widget in the first slot: the named form, one instance.
  slot0 : Widget
  /// Three more widgets, numbered from 0: the indexed form.
  slots : [Widget; 3]
  /// The slot that has focus.
  signal activeSlot: Percent @[100ms..1s]
}
```

A body mixes nested members and interactions freely. A nested member carries no
`@` timing and no attribute block, because those belong to the interactions of
the nested interface (RIDL-161). A service's inline shape takes nested members
as an interface body does. The reference states the whole rule set in
[section 14.1](reference/ridl.md#141-rules), and [ADR-0037][adr-0037] records
the decisions behind it.

Three rules shape what a nested member can name.

- **One level.** The nested interface has no nested member of its own
  (RIDL-159).
- **One unit.** The nested interface belongs to the same unit as the interface
  that nests it (RIDL-166), so that `ridl diff` sees every change that reaches
  the wire.
- **Not internal.** A public interface does not nest an `internal` one
  (RIDL-162).

## What the lock records

Each instance is an interface of the unit, so each gets its own number in
`interfaces.lock`, under the instance key that
[section 11](reference/ridl.md#11-interaction-identity-and-evolution) of the
reference defines. After `ridl lock` the file for the fence above reads:

```text
# interfaces.lock — written by ridl lock; do not edit by hand.
next 7
Screen 1
Screen.slot0 2
Screen.slots.0 3
Screen.slots.1 4
Screen.slots.2 5
Widget 6
```

The numbers are not computed from the index. A count raised later allocates the
next free number, so the locked numbers of one member are neither contiguous nor
ordered by index, and a reader looks them up in the table.

## Addressing an instance

An instance is addressed by the interface number of its entry, and the port key
of a member of the nested interface is that number and the member's ordinal in
`Widget`. The outer interface carries no channel for the member itself: the
member takes an ordinal in `Screen`, which keeps the slot, and nothing else. The
members of `Widget` are not in the scope of `Screen`, so `Screen.data` does not
exist. An insertion in `Widget` renumbers nothing in `Screen`, because the two
ordinal spaces are separate.

A service may list `Widget` as well, so the same interface is both a nested
member of `Screen` and offered on its own. A nested instance does not satisfy an
rsdl `requires Widget`, and it does not count as a listing of `Widget` for the
one-owner rule of the closure.

## What is generated

`ridl build` accepts a unit or a system that holds a nested member for the IR
dumps (`--emit ir-json`, `ir-text`, `ir-binary`), `--emit codegen-model`,
`--emit catalog`, `--emit deployment`, `--emit rust`, `--emit typescript`,
`--emit proto`, `--emit flatbuffers`, `--emit podbuf` and
`--emit codegen-request`. A codegen plugin whose `[backend.<language>]` table
does not set `nested-members = true` is refused with RIDL-167, which names the
member, and the build then writes nothing, also when it asks for an emit beside
the refused plugin. A plugin whose table sets the key is sent the member in its
request, as [Codegen plugins](codegen-plugins.md#nested-members) describes. The
proto3, FlatBuffers and podbuf outputs write nothing for the member or its
instances: the nested interface is written as an interface of its own. The rsdl
lowering accepts a system whose service lists an interface that nests: routes
and regions stay at the outer interface, and an instance is never wired alone.

**The catalog** lists each instance as an interface row of its own, with a
`nested_in` field that names the outer interface;
[The catalog descriptor](catalog-descriptor.md#what-it-contains) states the row.

**The deployment descriptor** lists each instance of a deployed interface as an
`interfaces` row of its own, with the same `nested_in` field, and lists the
instance keys in the `offers` of a component instance that offers the outer
interface. Its `links` and `routes` stay at the outer interface.
[The deployment descriptor](../design/deployment-descriptor.md#what-a-deployment-descriptor-contains)
states the rows.

**The Rust face** is generated when `[backend.rust]` lists an encoding (without
one, `--emit rust` writes the types only). The `Client` of `Screen` reaches an
instance through an accessor, for each nested member whose interface has a
signal, an event, a command or a query that the face of that interface carries;
a nested interface with `fixed` members only has no accessor, and its instances
appear in the descriptors and the catalog only. A view, and the outer
`Provider`, hold what the face of the nested interface holds: a member that face
does not carry, such as a query from bytes to bytes, is absent from both, and a
nested interface with no other member gets no accessor:

```rust,ignore
let screen = screen::Client::new(port);
// The indexed form: `None` for an index of `Client::SLOTS` or more.
// `SLOTS` exists for the indexed form only.
let second = screen.slots(1).expect("slots has three instances");
// The named form.
let first = screen.slot0();
let level = second.data()?;
```

- **Each nested member has a marker type.** The generated crate holds
  `ScreenSlots` for `slots` and `ScreenSlot0` for `slot0`: the interface name,
  then the member name, the rule that names the descriptor of an interaction.
  The type is hidden from the rustdoc and implements
  `ridl_rt::contract::NestedMember`, which lists the interface numbers of the
  instances in index order. A name that a declaration or another member already
  holds is refused at build.
- **A view borrows the outer face.** `slots(i)` returns a
  `widget::Client<Borrowed<'_, P>>`, the nested interface's own client over the
  outer client's port, which it borrows for the length of each port call, and
  which reads, subscribes and calls under the instance's interface number.
  Several views of one face are open at the same time. A face that hands out
  views holds its port in a `RefCell`, so it is not `Sync`.
- **The publisher and the blocking client have accessors too, under
  conditions.** The `Publisher` has an accessor, returning a `widget::Publisher`
  view, for a nested member whose interface has a signal or an event. The
  blocking module is emitted when the outer interface has an event, a command or
  a query with a plain reply (an upload with a plain reply adds blocking `serve`
  only), or a nested member's interface has an event or any call, and its
  `Client` then has the same accessors as the async client; its view is the
  nested interface's blocking client when that interface has an event or a call
  that has no stream parameter and no streamed reply, and the async view
  otherwise. A nested interface with a stream query alone therefore gets a
  blocking module whose accessor returns the async view. For the fence above,
  whose `Widget` has a signal only, `screen::Publisher` has both accessors and
  there is no blocking module.
- **Events arrive on the outer face.** A view takes no occurrence: its
  `next_event` returns `ReadError::Borrowed`. An event of an instance, once a
  view subscribed it, arrives on the outer client's `next_event` as a variant of
  `screen::Event` that carries the nested event, after the index for the indexed
  form: `Event::Slots(1, widget::Event::Moved(..))` or
  `Event::Slot0(widget::Event::Moved(..))` when `Widget` declares an event
  `moved`.
- **A view commits its own instance.** All publisher views of one face stage
  through the one port the face holds. The `commit` of a view publishes only the
  values staged under that instance, and the `commit` of the outer publisher
  publishes everything staged on the port, through the publisher and through
  each of its views. A view of an interface that has a signal has `commit`; the
  outer publisher has it when the outer interface declares a signal of its own
  or any nested member's interface does. A runtime keeps the instances apart
  when it overrides `SignalWriter::commit_interface`; the default publishes
  everything ([driftsys/ridl#1518][i1518]).
- **The timed bind covers the views.** `ridl_rt_timed::Timed`, and the
  `timed_publisher` of a component that provides `Screen`, time the outer
  interface and every instance of `Interface::NESTED` with one wrapper, and
  `ridl_rt_timed::ConsumeExt::consume` watches all of them. A commit of a view
  through a `Timed` hands every write that its clone of the wrapper staged to
  the timing state, which decides when each one is sent. With the `tokio`
  feature of `ridl-rt-timed`, `signal_sink_in` and `event_sink_in` build the
  `futures_sink::Sink` of a member of one instance.
- **The provider is composed.** When the outer interface or a nested member's
  interface has a command or a query, `screen::Provider` and `screen::serve` are
  generated, and the provider has, for each nested member whose interface has a
  command or a query, an associated type that implements `widget::Provider` and
  an accessor that returns it:
  `fn slots(&mut self, index: usize) -> &mut Self::Slots` and
  `fn slot0(&mut self) -> &mut Self::Slot0`. `screen::serve` serves each such
  instance under its number and calls the instance's provider, so one
  `widget::Provider` implementation serves both a top-level `Widget` and a
  nested one. The fence above has no call, so it has no provider.
- **The attach table lists each instance.** A system component that provides or
  requires `Screen` lists, beside `Screen`, one row per instance with the same
  role, and `Screen`'s `Interface::NESTED` lists the instances in the order of
  the catalog rows. The component still provides and requires `Screen` only.

**The TypeScript client** is part of the codec module that the `typescript` emit
writes when `[backend.typescript]` sets `codec = true`, and it is consumer-side
only: there is no publisher and no provider in TypeScript. Its outer class,
`ScreenClient`, reaches an instance through an accessor, for each nested member
whose interface has a client class, in this module or in the codec module of the
package that declares it. A nested interface with `fixed` members only has no
client class, so it has no accessor, and the class of the outer interface says
so in a source comment, when the outer interface has a class:

```ts
const screen = ScreenClient.bind(port, codec);
// The indexed form: `undefined` for an index that is not an integer from 0 to
// `ScreenClient.SLOTS - 1`. `SLOTS` exists for the indexed form only.
const second = screen.slots(1);
// The named form.
const first = screen.slot0();
const level = second?.data();
```

The table `Screen` of the module has one entry for each nested member, which
names the table of the nested interface and the interface numbers of its
instances. `connect({ interfaces: [Screen] })` then applies the payload limits
of `Widget` to each instance of `slots` and `slot0`, and
`session.subscribe(iface, ord)` knows the kind of a member of an instance. The
program lists the tables of the outer interfaces only; nesting is one level
deep.

- **A view is the nested interface's own client class.** `slots(i)` returns a
  `WidgetClient`, the same class that serves a top-level `Widget`. It reads,
  subscribes and calls under the instance's interface number, which the view
  holds by value. The outer constructor makes one view per instance, so an
  accessor returns the same object on every call. The module generates the
  instance numbers as constants of the interface's member table, because they
  are not contiguous and not ordered by index.
- **The nested interface may belong to another package of the unit.** The module
  of the outer interface then imports the codec module of that package, the file
  `demo.parts.codec.ts` for the package `demo.parts`, as a namespace named after
  the package with each `.` replaced by `_` and `_codec` appended
  (`demo_parts_codec`), and uses its table and its client class. That package
  needs a codec module of its own: it has a payload type, a stream call or a
  nested member of an interface of another package.
- **`bind` checks the signals of every instance.** `ScreenClient.bind` registers
  the check of each signal of a nested interface that has a client method under
  each instance number, so a payload received under an instance's number is
  verified as the one of the top-level interface is. The function
  `signalChecks`, which serves a program that uses the transport without a
  client class, returns one entry per instance for each signal of the nested
  interface that has a table entry, with or without a client method.
- **Events arrive on the outer client, and on a view.** An event of an instance,
  once a view subscribed it, arrives on the outer client's `onEvent` as a
  variant of `ScreenEvent` with the member name in `event`, the nested event in
  `inner`, and `index` for the indexed form:
  `{ event: "slots", index: 1, inner: { event: "moved", occurrence } }`, when
  `Widget` declares an event `moved`. A view also has its own `onEvent`, which
  delivers the events of its instance. The Rust view cannot do this, because its
  occurrences come from one shared stream; the TypeScript session calls each
  listener of an interface number, so two listeners lose nothing.
- **An inline service body nests as an interface does.** For
  `service Rack { widget: Widget }` the codec module writes the table `Rack` and
  the class `RackClient` with the accessor `widget()`.

The Rust output generates a stream member and an upload of a nested interface:
the outer face keeps one set of stream slots for each instance, so two instances
of one interface run their streams and uploads at the same time. With
`codec = true`, the TypeScript output generates them as methods of each view,
which send each stream call under the number of the instance; the `bind` of the
outer class then asks for a `StreamCaller` port. A `rust` build refuses a nested
member whose interface the Rust emitter skips, and a `typescript` build with
`codec = true` refuses a nested member whose interface another package declares
when that package gets no codec module (the package has no payload type, no
stream call and no nested member of an interface of another package); both write
nothing. The same two refusals apply to a nested member of an inline service
body. The rest of the generation of nested members is tracked in
[driftsys/ridl#1512][i1512].

A server object holds a buffer for a stream or an upload only while it runs.
Each nested instance has its own slots, and an idle slot is one pointer. The
start of a stream allocates its buffer, sized by the member's limit for bytes or
text (16,128 bytes by default) and for one element for a named element, and its
end frees it. A duplex call keeps the upload buffer until its reply stream ends.
The server therefore needs an allocator.

The start of a stream can also need a stack of about the size of its buffer in
release, and about twice that in debug. In one measured case, a `<bytes>` reply
stream of 16,128 bytes on aarch64 macOS with rustc 1.98.1, the poll that starts
the stream used about 17 KB of stack in release and about 35 KB in debug, and an
idle poll under 1 KB in release. The figures depend on the toolchain, the
profile and the provider. Size the stack of the task that polls the server for
the start of a stream.

## Evolving a nested member

The rules of [Evolving an interface](evolving-an-interface.md) hold, and the
instances add four verdicts. `ridl diff` reports each as one row against the
member, not one row per instance. An instance is a row at its own path, such as
`Screen/slots.2`, when its number changes, and when the change drops its number
without a retired entry; the
[section 11](reference/ridl.md#11-interaction-identity-and-evolution) of the
language reference lists the cases.

- **Raise the count.** Changing `[Widget; 3]` to `[Widget; 4]` and running
  `ridl lock .` allocates one entry. `ridl diff` reports `nested_count_raised`,
  which is compatible.
- **Lower the count.** Lowering `[Widget; 3]` to `[Widget; 2]` leaves a live
  entry with no declaration, which `ridl check`, `ridl diff` and `ridl baseline`
  all report as RIDL-409. Record the removed index with
  `ridl lock . --retire Screen.slots.2`, and `ridl diff` reports
  `nested_count_lowered`, which is compatible. The prefix form
  `--retire Screen.slots` retires the indexes of the member that the source no
  longer declares.
- **Rename the member.** Change the name in the source, then run
  `ridl lock . --rename Screen.slots=Screen.panels`. The prefix form renames
  every index and keeps each number, and `ridl diff` reports
  `nested_member_renamed`, which is compatible on the wire and visible in
  source.
- **Remove the member.** Replace the line with `reserved slot0` in its own
  position, and retire its key with `ridl lock . --retire Screen.slot0`.
  `ridl diff` reports `interaction_retired`, which is compatible. Without the
  tombstone the removal is `interaction_removed`, which is breaking, and without
  the retirement the lock entry stays live, which is RIDL-409.

Renaming or retiring the outer interface acts on the instance keys under it as
well: a rename moves each one that the new outer interface declares as an
instance, and any other key under it with the spelling of an instance key, every
such key under a retired outer interface included, must first be retired with
its own `--retire`, unless a package of the unit declares it as an interface.
[`ridl lock`](cli-reference.md#ridl-lock) states the rule.

Two changes are always breaking. A member that names another interface is
`nested_target_changed`, because the instances then route to a different
interface. A switch between the named and the indexed form is a removal and an
addition, never a rename, because the lock keys differ.

One change is compatible on the wire and still stops a build. Adding the first
nested member to an interface that another interface nests makes the nesting
interface two levels deep, which RIDL-159 refuses. `ridl diff` reports it as
`nested_depth_introduced`, under the heading "compatible on the wire, visible in
source", when it compares two IR snapshots. A comparison with a source tree that
holds the member does not reach that row: the checker raises RIDL-159 on the
source side, and `ridl diff` exits 2 with that error before it compares.

`ridl diff --explain <category>` prints the rule for each category named above.

[adr-0037]: https://github.com/driftsys/ridl/blob/main/docs/decisions/ADR-0037-nested-interface-members.md
[i1512]: https://github.com/driftsys/ridl/issues/1512
[i1518]: https://github.com/driftsys/ridl/issues/1518

# Nested interface members in the TypeScript output — design

Issue: driftsys/ridl#1522 (part of driftsys/ridl#1512). This design also takes
in driftsys/ridl#1524 (the FlatBuffers output), because the TypeScript codec
module cannot be used without it (section "Why the FlatBuffers output is in
scope").

Precedent: [ADR-0038](../decisions/ADR-0038-nested-members-rust-face.md), the
Rust face of nested members. The owner delegated the decisions of this lane and
gave eight rulings; every other decision below is marked **controller call**,
with its reason.

## Intent

A TypeScript program that binds `ScreenClient` reaches each instance of a nested
member of `Screen` the way a Rust program reaches it through `screen::Client`: a
named member through `screen.slot0()`, an indexed member through
`screen.slots(i)`. The view it gets is the nested interface's own client class,
`WidgetClient`, which reads, subscribes and calls under the instance's interface
number. Events of the instances arrive on the outer client's `onEvent`.
`ridl build --emit typescript` and `--emit flatbuffers` accept a unit that holds
a nested member, instead of refusing it with RIDL-167.

## Goals

1. `Emit::TypeScript` and `Emit::Flatbuffers` accept nested members
   (`Emit::accepts_nested_members` in `crates/ridlc/src/lib.rs`).
2. Every generated client class holds its interface number in a private field
   `#iface`, which its constructor sets; every port call reads that field. A
   top-level `bind` passes the interface's own number (ruling 2).
3. An outer client class has one accessor per nested member whose interface has
   a client class: a named member is a method with no parameter that returns the
   view, an indexed member is a method `(index: number)` that returns the view
   or `undefined`, with a static count constant (ruling 3).
4. The instance numbers are generated constants, read from the codegen model's
   `NestedInstanceSlot.number` (ruling 4).
5. Events of instances arrive on the outer `onEvent` as a new variant of
   `<Outer>Event` that carries the member name and, for the indexed form, the
   index (ruling 5).
6. `bind` registers each signal check under each instance number (ruling 6).
7. A stream member or an upload of a nested interface is refused for
   `typescript` with RIDL-168 (ruling 7).
8. The wasm codec does not change (ruling 8; evidence in "The wasm codec").

## Non-goals

- A publisher or a provider in TypeScript (ruling 1). The TypeScript client is
  consumer-side only, nested or not.
- Streams and uploads of a nested interface (driftsys/ridl#1516 for Rust; this
  lane keeps them refused for TypeScript as well).
- The proto3 (driftsys/ridl#1523), podbuf (driftsys/ridl#1525), codegen plugin
  (driftsys/ridl#1526) and deployment descriptor (driftsys/ridl#1527) outputs.
- Per-instance commit (driftsys/ridl#1518): a commit is a publisher concept, and
  the TypeScript output has no publisher.
- A nested member of a service's inline shape: the codec module writes no member
  table and no client class for an inline shape today (`Identity::Service` is
  skipped at `crates/ridl-backend-ts/src/codec.rs:1486`), and this does not
  change, so its instances get no TypeScript surface.
- A wasm end-to-end run of a nested unit (a browser or WebSocket demo). The Deno
  tests run over the runtime's `FakePort` and a scripted codec, as the other
  client tests do.

## Anti-goals

- No second catalog check for a view: a view is not bound, it is made by the
  outer client's constructor (ruling 2).
- No look-up of an instance number at run time from the catalog or from the port
  (ruling 4). The numbers are not contiguous and not ordered by index
  ([the book chapter](../book/nested-members.md#what-the-lock-records)), so a
  computed number would be wrong.
- No public way to construct a client class other than `bind`. The view factory
  stays private to the module.
- No change to a client class that is not nested and does not nest, other than
  the private `#iface` field and the reads of it.
- No change to `@driftsys/ridl-runtime` or `@driftsys/ridl-transport-ws`: the
  port interfaces already take an interface number on every call.

## Why the FlatBuffers output is in scope

The codec module imports the object API that `flatc --ts --gen-object-api`
writes from the package's `.fbs` file, and `ridl build --emit flatbuffers`
writes that file ([generated code](../book/generated-code.md#typescript): "build
the files in two steps", `--emit typescript --emit flatbuffers`). RIDL-167
refuses `flatbuffers` for a nested unit today, so a TypeScript codec module for
a nested unit could not be compiled. Every fixture of `_codec-ts-check` in the
`justfile` runs both emits together.

**Controller call:** this lane accepts `--emit flatbuffers` as well, closing
driftsys/ridl#1524. Reason: the TypeScript goal is not reachable without it, and
the FlatBuffers change is one line plus tests. The FlatBuffers backend already
skips a nested member in the interface identity enum
(`crates/ridl-backend-flatbuffers/src/lib.rs`, `emit_identity_tables`: "A nested
member is no interaction"), so the nested member's ordinal is a gap in
`<Interface>Ordinal`, as a reserved ordinal is. The payload tables of the nested
interface are the tables of its own package, which the backend already writes.
The schema needs nothing per instance: an instance number is an address, not a
type.

## Approaches

**A. The nested interface's client class is the view (chosen).** The outer class
builds one `WidgetClient` per instance in its constructor, with the instance
number in `#iface`, over the outer port and codec, and returns it from the
accessor. One `WidgetClient` serves a top-level `Widget` and a nested one. This
is the Rust shape of ADR-0038 decision 5, and it is what rulings 2 and 3
describe.

**B. Indexed copies of the nested methods on the outer class.**
`screen.slotsLevel(i)`, `screen.subscribeSlotsMoved(i)`. No view object and no
factory, but every method of `Widget` is copied once per nested member, a
collision check is needed for every copied name, and code that works with a
`WidgetClient` cannot work with an instance. ADR-0038 rejected the same shape
for the Rust provider.

**C. A separate view class per nested interface (`WidgetView`).** A second class
with the same methods as `WidgetClient` and a public constructor. Two classes to
keep in step, and a public constructor bypasses `bind`.

A is chosen: one class per interface, no duplicated methods, and the only new
mechanism is a module-private factory.

For events there are two options inside A:

- **A1. The outer `onEvent` delegates to each view's `onEvent` (chosen).** Each
  view listens under its own `#iface` and decodes with its own type ids; the
  outer listener wraps each `WidgetEvent` in the outer variant.
- A2. The outer `onEvent` listens under each instance number itself and decodes
  the occurrence with the nested member table. The outer class would need the
  nested type ids, which are private fields of `WidgetClient`.

A1 needs no access to another class's private fields, and it listens under each
instance number, as ruling 5 asks.

## The design

The sketches use the fixture of the plan: `Widget` has a signal `level`, an
event `moved`, a command `setLevel` and a query `read`; `Screen` has a signal
`brightness`, an event `dimmed`, an indexed member `slots : [Widget; 5]` and a
named member `slot0 : Widget`. The numbers are examples.

### 1. The refusals move (ridlc)

- `Emit::accepts_nested_members` returns `true` for `Emit::TypeScript` and
  `Emit::Flatbuffers`. `proto`, `podbuf`, `codegen-request`, `deployment` and
  every plugin keep RIDL-167.
- RIDL-168 is raised for a build that emits `typescript`, by the same
  `design_lints::nested_stream_refusals` that a `rust` build runs, at each
  stream member and each upload of a nested interface, with the same message.
  The gate in `crates/ridlc/src/lib.rs` (near line 1771) becomes
  `emits.contains(&Emit::Rust) || emits.contains(&Emit::TypeScript)` for the
  stream refusal; the skip refusal (`nested_skip_refusals`) stays Rust only,
  because the TypeScript emitter does not skip an interface for a contract
  clause.
- **Controller call:** the stream refusal is raised for every `typescript`
  build, whether or not `[backend.typescript] codec = true`. Reason: ADR-0038
  decision 1 raises it for every `rust` build "whatever the encodings", and one
  rule per emit is simpler to state and to test than a rule that reads an
  option. A types-only TypeScript build of such a unit is refused although it
  would have no client class; the follow-up driftsys/ridl#1516 removes the
  refusal for both emits.
- **Controller call:** a nested member whose interface is declared in another
  package of the unit is refused for `typescript` with RIDL-168, at the nested
  member, by a new function `design_lints::nested_package_refusals`. Message:
  "`Screen.slots` nests `app.parts.Widget`, which another package declares, and
  the TypeScript output generates a nested member only for an interface of the
  same package, so this build wrote nothing (driftsys/ridl#1522)". Reason: the
  view is constructed by a factory that is private to the module that declares
  `WidgetClient` (section 3); a module of another package cannot reach it, and
  the codegen model of `Widget`'s package does not know that another package
  nests `Widget`, so it cannot decide to export a factory. An exported factory
  would be a new public export of every codec module, which is a public API
  decision this lane does not make. The builder files a follow-up issue for it
  and puts its number in the message and the docs in place of #1522. The same
  case is refused in the emitter as a `GenerateError` as well, so a direct
  caller of `generate_codec` that skips `ridlc` gets an error and not a broken
  import.

### 2. Every client class holds its interface number

```ts
export class WidgetClient {
  readonly #port: $rt.Caller & $rt.SignalReader & $rt.EventSource;
  readonly #codec: $rt.Codec;
  readonly #iface: number;
  readonly #ids: { /* unchanged */ };

  private constructor(port: /* the port type */, codec: $rt.Codec, iface: number) {
    this.#port = port;
    this.#codec = codec;
    this.#iface = iface;
    this.#ids = { /* unchanged */ };
  }

  static bind<P extends /* the port type */>(port: P, codec: $rt.Codec): WidgetClient {
    $rt.checkCatalog(CATALOG_HASH, port, codec);
    const client = new WidgetClient(port, codec, Widget.iface);
    {
      const entry = signalCheck(codec, Widget.level, client.#ids.level.payload);
      port.checkWith(client.#iface, entry.ord, entry.check);
    }
    return client;
  }

  subscribeLevel(opts?: $rt.WaitOptions): Promise<void> {
    return this.#port.subscribe(this.#iface, Widget.level.ord, opts);
  }
  // ... every other port call passes this.#iface
}
```

Every call site that reads `<Interface>.<member>.iface` or `entry.iface` today
reads `this.#iface` instead: the call methods (`codec.rs` near 3186), the stream
methods (near 2746 and 2781), the feed methods (`emit_feed_methods`, the
`target` string near 3328), `onEvent` (near 3279) and the check registration in
`bind` (near 3274). The member tables keep their `iface` field: they are plain
data that `connect` and `signalChecks` read. A class that is never nested gets
the same field, so one code shape serves every class (ADR-0038 decision 4).

### 3. The view factory

A class whose interface is nested by an interface of the same package gets a
module-private factory, assigned in a static block:

```ts
// Declared once, before the first client class of the module.
let newWidgetClientView: (
  port: $rt.Caller & $rt.SignalReader & $rt.EventSource,
  codec: $rt.Codec,
  iface: number,
) => WidgetClient;

export class WidgetClient {
  // ...
  static {
    newWidgetClientView = (port, codec, iface) => new WidgetClient(port, codec, iface);
  }
}
```

The factory is not exported. A class that no interface of the package nests gets
no factory. **Controller call:** the factory name is `new<Interface>ClientView`,
registered in `check_names` so that a declaration that spells it is refused.
Reason: TypeScript has no module-level visibility for a constructor; a static
block is the one place that can call the private constructor and hand the call
to another class of the same module without an export. Static blocks are ES2022,
the target `verify_npm.ts` already checks against.

### 4. The member table entry of a nested member

```ts
export const Screen = {
  iface: 1,
  brightness: { iface: 1, ord: 0, kind: "signal", payload: codecLevel },
  dimmed: { iface: 1, ord: 1, kind: "event", payload: codecLevel },
  slots: { ord: 2, kind: "nested", instances: [3, 4, 5, 6, 7] },
  slot0: { ord: 3, kind: "nested", instances: [2] },
} as const;
```

**Controller call:** a nested member has a member table entry with its ordinal,
the kind `"nested"` and the instance numbers in index order, one element for the
named form. Reason: the table is where the module records every number of the
interface as data; the client reads the instance numbers from it (ruling 4), as
it reads `iface` and `ord` for the other members; and one array shape for both
forms keeps the generated code uniform. The entry has no `iface`, because the
member is not addressed under the outer number.

### 5. The accessors and the count constant

```ts
export class ScreenClient {
  readonly #port: $rt.Caller & $rt.SignalReader & $rt.EventSource;
  readonly #codec: $rt.Codec;
  readonly #iface: number;
  readonly #ids: { /* Screen's own members */ };
  readonly #slots: readonly WidgetClient[];
  readonly #slot0: WidgetClient;

  /** The number of instances of `slots`. */
  static readonly SLOTS = 5;

  private constructor(port: /* the port type */, codec: $rt.Codec, iface: number) {
    // ... own fields
    this.#slots = Screen.slots.instances.map((n) => newWidgetClientView(port, codec, n));
    this.#slot0 = newWidgetClientView(port, codec, Screen.slot0.instances[0]);
  }

  /** The instance `index` of `slots`, or `undefined` when `index` is not an integer from 0 to `SLOTS - 1`. */
  slots(index: number): WidgetClient | undefined {
    return this.#slots[index];
  }

  /** The instance `slot0`. */
  slot0(): WidgetClient {
    return this.#slot0;
  }
}
```

- An accessor exists for a nested member whose interface has a client class in
  this module. **Controller call:** the condition is "the nested interface has a
  client class", not "the nested interface has a signal, an event or a call".
  Reason: the view is the client class, so without one there is nothing to
  return. The two conditions differ only where the codec module already leaves a
  member out with a reason (a signal with an init override or with no init
  function, a query with an inline `T | E` reply, a payload with no finite
  bound), and for a `fixed`-only interface, which has no accessor in Rust
  either. A nested member with no accessor gets a source comment
  `// slots has no accessor: interface Widget has no client class`, as an
  omitted member gets `// x has no method: ...` today.
- The outer class is emitted when its interface has a member with a method or a
  nested member with an accessor. An interface whose only members are nested
  members therefore has a class.
- The outer port type is the intersection of the ports its own members need and
  the port type of each nested interface's class, with `StreamCaller` covering
  `Caller` as today. A nested interface never adds `StreamCaller`, because its
  streams are refused (section 1).
- **Controller call:** the count constant is a static property named with the
  member's SCREAMING_SNAKE_CASE spelling, `ridl_ir::name::snake_case(member)` in
  upper case (`slots` gives `SLOTS`, `rearSlots` gives `REAR_SLOTS`), and its
  value is the count. Reason: it is the name the Rust face gives
  `Client::<P>::SLOTS` (`count_const` in `crates/ridl-backend-rust/src/face.rs`
  upper-cases the snake case method name), so the two outputs spell the constant
  the same. `check_names`, or the class-level collision check of D-35 in
  [the codec table record](../design/ts-codec-table.md#the-client-class),
  refuses two count constants that spell the same name, and an accessor whose
  name equals a `subscribeX`, `readX` or `watchX` of another member. An upper
  case constant cannot equal a built-in static property of a class (`prototype`,
  `length`, `name`), which are lower case.
- **Controller call:** the views are built once, in the outer constructor, and
  the accessor returns the same object on every call. Reason: the constructor of
  `WidgetClient` resolves its type ids with `codec.typeId`; building the views
  once keeps every resolution inside `bind`, as D-31 of the codec table record
  states, and gives a program a stable object to compare or to keep. A view
  holds no state besides the port, the codec, its number and its type ids.
- **Controller call:** `index` is a `number`, and any value that is not an
  integer from 0 to the count minus one (a negative number, a fraction, `NaN`)
  gives `undefined`. Reason: TypeScript has no unsigned integer type; reading
  the array with the index gives exactly this result, with no check written out.

### 6. Signal checks per instance number

```ts
static bind<P extends /* the port type */>(port: P, codec: $rt.Codec): ScreenClient {
  $rt.checkCatalog(CATALOG_HASH, port, codec);
  const client = new ScreenClient(port, codec, Screen.iface);
  {
    const entry = signalCheck(codec, Screen.brightness, client.#ids.brightness.payload);
    port.checkWith(client.#iface, entry.ord, entry.check);
  }
  {
    const level = codec.typeId(Widget.level.payload.type);
    for (const iface of [...Screen.slots.instances, ...Screen.slot0.instances]) {
      const entry = signalCheck(codec, { ...Widget.level, iface }, level);
      port.checkWith(entry.iface, entry.ord, entry.check);
    }
  }
  return client;
}
```

`bind` registers each signal of each nested interface under each instance
number, with the type id resolved once per signal (ruling 6). A view registers
nothing itself.

**Controller call:** `signalChecks(codec)`, the export for a program that uses
the transport without a client class, also returns one entry per signal of a
nested interface per instance number. Reason: the function promises "the check
of each signal of this package"; an instance signal is a signal a session
receives under its own number, and leaving it out would let a program that
follows the documented path receive unchecked instance payloads.

### 7. Events of instances

```ts
export type ScreenEvent =
  | { readonly event: "dimmed"; readonly occurrence: $rt.Occurrence<t.Level> }
  | { readonly event: "slots"; readonly index: number; readonly inner: WidgetEvent }
  | { readonly event: "slot0"; readonly inner: WidgetEvent };

  onEvent(listener: (event: ScreenEvent) => void): () => void {
    const removals = [
      this.#port.listen(this.#iface, (raw) => {
        switch (raw.ord) {
          case Screen.dimmed.ord:
            listener({ event: "dimmed", occurrence: /* as today */ });
            break;
        }
      }),
      ...this.#slots.map((view, index) =>
        view.onEvent((inner) => listener({ event: "slots", index, inner }))
      ),
      this.#slot0.onEvent((inner) => listener({ event: "slot0", inner })),
    ];
    return () => {
      for (const remove of removals) remove();
    };
  }
```

- `<Outer>Event` gets one variant per nested member whose interface's class has
  an `onEvent` (it has an event with a method). The outer `onEvent` exists when
  the outer interface has an event with a method or such a nested member. The
  own `listen` is written only when the outer interface has an event of its own.
- **Controller call:** the variant fields are `event` (the member name, the
  existing discriminant), `index` (indexed form only) and `inner` (the nested
  interface's event). Reason: `event` is already the discriminant of the union,
  so the nested event needs another field name; `inner` names what it holds, and
  the shape mirrors `Event::Slots(usize, widget::Event)` of the Rust face. A
  member name is unique in its interface, so a nested variant's `event` value
  never equals an own event's value.
- **Controller call:** a view's own `onEvent` works: it listens under the
  instance number and delivers `WidgetEvent`. This differs from the Rust face,
  whose view's `next_event` returns `ReadError::Borrowed`. Reason: the Rust
  refusal exists because a pull from a shared event stream by one view would
  take an occurrence of another instance; the TypeScript `EventSource.listen`
  registers a listener per interface number and calls every listener of that
  number (`#listeners` in `packages/ridl-transport-ws/src/session.ts`, a set per
  key), so two listeners lose nothing. A program subscribes an instance event
  through the view (`screen.slots(1)!.subscribeMoved()`), as it subscribes an
  own event through the outer class.

### 8. The wasm codec

The wasm codec needs nothing (ruling 8). The evidence in the code:

- `ridl_verify(type_id, ptr, len)` and `ridl_type_id(name_ptr, name_len)` in
  `crates/ridl-backend-rust/src/wasm.rs` take a payload type and bytes; neither
  takes an interface number or an ordinal. The TypeScript side matches:
  `Codec.typeId(name)` and `Codec.verify(typeId, bytes)` in
  `packages/ridl-runtime/src/calls.ts`.
- The payload types of the module are collected from every package model's
  FlatBuffers roots (`generate_wasm_module`, "every type of `models` that has a
  `Payload<FlatBuffers>` implementation"), by qualified name. `Widget`'s payload
  types are roots of `Widget`'s package whether `Widget` is nested or not.
- `checkCatalog` compares the catalog hash only, and ADR-0038 decision 3 states
  that a nested member does not change the hash.
- A view calls `codec.typeId` with `Widget.<member>.payload.type`, the same
  qualified names `WidgetClient.bind` uses.

The wasm module is built by `--emit rust` (with `wasm = true`, or implied by
`[backend.typescript] codec = true`), which already accepts nested members. The
plan adds one Rust test that pins the first two points for the nested fixture.

### 9. Collision and naming rules

Added to the class-level checks of D-35:

- the accessor of a nested member is the member's name, so a member named `bind`
  or `onEvent` is already refused by the member-name rule, and the rule now also
  covers nested members;
- a nested member whose name equals the `subscribeX`, `readX` or `watchX` of
  another member is refused;
- two count constants that spell the same SCREAMING_SNAKE name are refused;
- the factory name `new<Interface>ClientView` is registered with the module's
  reserved names.

Each refusal is a `GenerateError` that names both sources, as the existing
checks do.

## Tests

Rust, `crates/ridl-backend-ts`:

- A snapshot `codec__nested.snap` of the codec module of the nested fixture.
- No method body of the cabin, common, streams and nested modules names
  `<Interface>.<member>.iface` or `entry.iface`: every port call reads
  `this.#iface`.
- The `instances` of each nested entry equal the `NestedInstanceSlot.number`s of
  the model, in index order, for the indexed and the named form.
- A nested interface with `fixed` members only gives no accessor and the
  comment; an outer interface with nested members only gets a class.
- The refusals of section 9, and a target in another package refused with a
  `GenerateError`.

Rust, `crates/ridl-backend-rust`: the wasm module of the nested fixture lists
the nested interface's payload types (section 8).

Rust, `crates/ridl-backend-flatbuffers`: the schema of a package with a nested
member has an identity enum without an entry for the nested ordinal, and the
nested interface's tables.

CLI, `crates/ridl/tests/nested_refusal.rs`:

- `typescript` and `flatbuffers` leave the `REFUSED` list; a build of the `unit`
  fixture with each writes its files.
- RIDL-168 for `typescript` on the `streamed` fixture, with the same two
  diagnostics as for `rust`.
- RIDL-168 for `typescript` on a fixture whose nested interface is declared in
  another package; the same fixture builds for `rust`.

Deno, a new fixture `crates/ridl-backend-ts/tests/fixtures/codec-nested` in
`_codec-ts-check`, over `FakePort` and a scripted codec:

- a call, a query, a subscription, a held sample and a watch through
  `screen.slots(2)` reach the port under the third instance number, and through
  `screen.slot0()` under the named instance's number;
- `slots(ScreenClient.SLOTS)`, `slots(-1)`, `slots(1.5)` and `slots(NaN)` return
  `undefined`; `ScreenClient.SLOTS` equals the declared count; the accessor
  returns the same object twice;
- `bind` registers a check for each nested signal under each instance number and
  for the own signal under the outer number, and calls `checkCatalog` once;
- the outer `onEvent` delivers an own event, an indexed instance event with its
  index and a named instance event; the returned function removes every
  listener; a view's `onEvent` delivers the instance's events;
- `signalChecks(codec)` holds one entry per instance per nested signal;
- a top-level `WidgetClient.bind` still addresses `Widget.iface`.

## Documents to update

| Document                                                                                                                        | Change                                                                                                                                                                      |
| ------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| [ADR-0038](../decisions/ADR-0038-nested-members-rust-face.md)                                                                   | a dated amendment at the end of `## Status`, and amendment paragraphs under decisions 1 and 10: `typescript` and `flatbuffers` accept the member; RIDL-168 for `typescript` |
| [ADR-0037](../decisions/ADR-0037-nested-interface-members.md)                                                                   | the lists of accepted and refused emits in its 2026-12-10 amendment paragraphs (Status and decision 7)                                                                      |
| [ADR index](../decisions/README.md)                                                                                             | the ADR-0038 summary                                                                                                                                                        |
| [family overview](../specification/ridl-family-overview.md) §2 inventory row and ledger row 47                                  | the accepted and refused emits                                                                                                                                              |
| [ridl reference](../specification/ridl-language-reference.md) §14.1 and §16.4 (RIDL-167, RIDL-168 rows)                         | the accepted emits; RIDL-168 for `typescript`, with the stream and the other-package cases                                                                                  |
| [the book chapter](../book/nested-members.md), "What is generated"                                                              | the accepted emits; a TypeScript part with the accessors, the views and the events                                                                                          |
| [generated code](../book/generated-code.md), "TypeScript"                                                                       | the client class of an interface with nested members only; the accessors                                                                                                    |
| [CLI reference](../book/cli-reference.md)                                                                                       | RIDL-168 for a `typescript` build                                                                                                                                           |
| [the codec table record](../design/ts-codec-table.md)                                                                           | D-30, D-31, D-34, D-35 amended; a new decision D-36 for nested members; the "Known gaps" list (another package, streams)                                                    |
| [the FlatBuffers record](../design/flatbuffers-codec.md)                                                                        | the identity enum leaves the nested ordinal out                                                                                                                             |
| [ROADMAP](../ROADMAP.md), E2.14                                                                                                 | the TypeScript and FlatBuffers outputs landed                                                                                                                               |
| `crates/ridl-backend-ts/src/codec.rs` module docs, `Emit::accepts_nested_members` rustdoc, `design_lints/nested.rs` module docs | the as-built rules                                                                                                                                                          |

## Frozen surfaces

- `diagnostics`: no new code; RIDL-167 and RIDL-168 keep their severities.
  `freeze/diagnostics.txt` lists code and severity only, so it does not change.
- `cli`: no new flag or value.
- `wire`: built from the veh-cluster copy, which has no nested member, so the
  `.fbs` lines do not change.
- `codegen-protocol`, `generated-crate`, `runtime-crates`: unchanged.
- The TypeScript emit and `@driftsys/ridl-runtime` are not frozen surfaces
  ([the codec table record](../design/ts-codec-table.md#frozen-surfaces)).

`just freeze-check` must pass unchanged.

## What is left to the builder

- The exact placement of the factory declarations in the emitted module, as long
  as each is declared before the first class that is emitted.
- Whether `deno lint` (`prefer-const`) accepts a `let` assigned once in a static
  block; if it does not, the builder picks another module-private form that
  passes `deno lint` and `deno check` and needs no export, and records it in
  D-36.
- Whether a class with no own member keeps `#ids` as an empty object or leaves
  the field out, and whether an unused `#iface` draws a lint; the field stays,
  as ruling 2 requires.
- The wording of the new RIDL-168 message for another package, and the number of
  the follow-up issue it links.
- The fixture's names and numbers.

# The generated TypeScript codec table

With `[backend.typescript] codec = true`, `ridl-backend-ts` writes
`<base>.codec.ts` beside `<base>.ts` for every package that gets a codec module,
as [What is generated](#what-is-generated) states, and for `ridl.std` when a
package's codec file imports it. The file gives a TypeScript program the facts
it needs to send and read the payloads of a package through the wasm codec of
[ADR-0020](../decisions/ADR-0020-third-encoding-runtime-layering-and-plugin-system.md)
decision 7: one `encode<Name>` and one `decode<Name>` per payload type, over
plain objects; one table per interface that gives each interaction its address,
its kind and its payload functions; one client class for each interface that has
a member with a method or a nested member with an accessor, with methods for the
interactions that can have them (see [What is generated](#what-is-generated));
and the catalog name, the catalog hash, the payload type names and the rule
texts that the wasm module is loaded with. `@driftsys/ridl-runtime` resolves the
wasm type ids from those names.

In this record an _interface_ is an interface shape: a declared interface, or
the inline body of a `service`. An inline body gets the table, the client class,
the signal checks, the stream and call methods and the nested members that a
declared interface gets, under the service's declared name
([ADR-0034](../decisions/ADR-0034-service-declaration-names.md)), so
`service Climate { ... }` gives the table `Climate` and the class
`ClimateClient`. It cannot be nested, so it has no `new<Name>ClientView`
factory. A model that does not carry the declared name of a shape is refused.

This is the design as built. The code and its tests are the source of truth;
where this record and the code differ, this record is corrected. The original
decisions keep their numbers D-1 to D-15; the stream decisions and the client
class decisions below continue that sequence. The original design is archived as
[`2026-10-22-ts-codec-table-design.md`](../archive/2026-10-22-ts-codec-table-design.md),
with its plan beside it; that note also holds the alternatives considered.
[The generated code chapter](../book/generated-code.md#typescript) is the user's
description.

## Where the code is

| What                                                                                                                                                                                                                  | Where                                                                                                                                 |
| --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------- |
| The codec file generator                                                                                                                                                                                              | `crates/ridl-backend-ts/src/codec.rs`                                                                                                 |
| The backend option                                                                                                                                                                                                    | `crates/ridl-backend-ts/src/contract.rs`                                                                                              |
| The `codec` manifest key, MANI-015 and MANI-019                                                                                                                                                                       | `crates/ridl-core/src/manifest.rs`                                                                                                    |
| The implied `wasm` option                                                                                                                                                                                             | `backend_options` in `crates/ridlc/src/lib.rs`                                                                                        |
| `ridl_type_id` and `type_id_of`                                                                                                                                                                                       | `crates/ridl-backend-rust/src/wasm.rs`                                                                                                |
| `loadCodec`, `Codec.typeId`, `PayloadCodec`, `MemberRef`                                                                                                                                                              | `packages/ridl-runtime/src/codec.ts`, `packages/ridl-runtime/src/errors.ts`                                                           |
| The pin test of the type names and rules                                                                                                                                                                              | `crates/ridlc/tests/codec_table.rs`                                                                                                   |
| The interop, foreign-only, open enum, strict enum, single-component (`codec-single`), nested member (`codec-nested`), renamed name (`codec-escape*`), scalar keyword name (`codec-keyword-names`) and stream fixtures | `crates/ridl-backend-ts/tests/fixtures/codec*/`, checked by the recipe `_codec-ts-check`                                              |
| The `make<Name>` constructors of `<base>.ts` and their checks (`scalar_checks`)                                                                                                                                       | `crates/ridl-backend-ts/src/lib.rs`                                                                                                   |
| The float step lattice that `make<Name>` and the wasm codec share                                                                                                                                                     | `crates/ridl-ir/src/step.rs`, `packages/ridl-runtime/src/step.ts`                                                                     |
| `ConstraintError`, `codePointLength`, `checkWellFormed`, `isWellFormedString`, `offFloatPoints`, `offFloatStep` and the signal check types                                                                            | `packages/ridl-runtime/src/{errors,length,well_formed,step,checks}.ts`                                                                |
| The constructor fixture (`ctor`), which runs without `flatc` or a wasm codec, and the example that writes its number-backed case                                                                                      | `crates/ridl-backend-ts/tests/fixtures/ctor/`, `crates/ridl-backend-ts/examples/constructor_fixture.rs`, checked by `_codec-ts-check` |
| The comparison of `make<Name>` with the wasm codec's `verify`                                                                                                                                                         | `examples/cabin/web/check_test.ts`                                                                                                    |
| The consumer                                                                                                                                                                                                          | `examples/cabin/web`, generated by `_cabin-web-generate`, and `examples/docstore/web`, generated by `_docstore-web-generate`          |

## What is generated

The codec file is written from the request's model (`model.interfaces`,
`model.tuples`, `model.flatbuffers`, `model.catalog`) (D-1). It reads the IR
package for one fact only: which `init<Name>` functions `<base>.ts` exports,
which decides whether a signal gets methods. Every other input is the model, so
the file follows the direction [the codegen plugins record](codegen-plugins.md)
sets for the port of this backend, except for that one fact. The option adds
nothing to `<base>.ts`; its named scalars use `$rt.ConstraintError` and the
check helpers of `@driftsys/ridl-runtime` with or without it. The public
`generate(package)` of the crate does not write the file: only the request's
model carries the catalog hash of the unit that the wasm module is built from.

The codec file and `<base>.ts` write each JavaScript global they use as
`globalThis.<Name>`, as a value and as a type, for example
`globalThis.Uint8Array`, `globalThis.Promise` and `globalThis.undefined`. A
declaration of the package may take such a name — `interface Uint8Array` writes
`export const Uint8Array` — and the qualified form still reads the global;
[Known gaps](#known-gaps) lists the names that still do not type-check. The
fixtures `codec-globals` and `codec-global-types` of the backend are
type-checked with declarations named this way.

Its exports:

- `CATALOG_NAME` and `CATALOG_HASH` (32 bytes) — the unit's catalog.
- `PAYLOAD_TYPES` — the qualified names of the package's payload types, sorted.
- `RULES` — the rule texts of the wasm module, `WASM_RULES`; rule code `n` is at
  index `n - 2`.
- `RuleError` — the error class the converters throw for a value they refuse,
  with the `rule` it breaks (an entry of `RULES`). It is written when the module
  reaches an enum or an enum set.
- `encode<Name>(value: Name): Uint8Array` and
  `decode<Name>(bytes: Uint8Array): Name` for every payload type — every
  FlatBuffers root of the package with a finite bound, the set that has a
  `Payload<FlatBuffers>` impl and an entry in `WASM_PAYLOAD_TYPES` (D-2). `Name`
  is the type `<base>.ts` exports. `flatc`'s classes, builders and `<Name>Box`
  tables never appear in a signature.
- `new<Name>ClientView` for every declared interface that has a client class —
  the factory that makes a view of the class under an instance number, which the
  module of a package that nests the interface imports (D-36). Its doc comment
  carries `@internal`.
- `signalChecks(codec: Codec): readonly SignalCheckEntry[]` — written when at
  least one signal has a table entry. It returns one entry per such signal, and
  one more for each instance of a nested member whose interface has such a
  signal (D-36), for the `checks` option of `connect` in
  `@driftsys/ridl-transport-ws`. Each entry's check calls
  `codec.verify(typeId, bytes)` with a type id that `codec.typeId` resolved
  once, when `signalChecks` ran, and passes the payload when verification
  succeeds. A `malformed` or `unknown-type` result is `"corrupt"`; a `rule`
  result whose text is in `RULES` is `{ rule }`; any other `rule` result throws
  `CodecError`, which the session counts as `"corrupt"` and reports as a
  `check-failed` note. The module uses only `$rt.Codec`, `$rt.SignalCheckEntry`
  and `$rt.CodecError` of `@driftsys/ridl-runtime` for it, and nothing from the
  WebSocket package.
- `export interface <InducedName.rust>` for every induced tuple that is a
  payload type — the parameter list of a call that is not exactly one named
  type, and a tuple reply of a query (D-9). An induced tuple with no field is
  `export type <InducedName.rust> = Record<string, never>`, the same object
  type, because an empty `interface` is a lint finding.
- `export const <Interface>` per interface (D-8): `iface`, the interface number,
  and one entry per live interaction, keyed by the declared name, holding
  `iface`, `ord`, `kind` (`"signal"`, `"event"`, `"command"`, `"query"` or
  `"fixed"`) and the payload codecs of its roles: `payload` for a signal, an
  event and a `fixed`; `request` for a command; `request` and `reply` for a
  query. An entry carries `limit`, the member's payload limit in bytes, when a
  `[limits]` entry of the manifest gives one: its `[limits.interaction]` entry,
  else the entry of its kind in `[limits.kind]`, else `default` clamped to the
  default ceiling of its kind (`Interaction.limit` of the model); absent, the
  member has the default ceiling of its kind. The TypeScript client reads each
  member's limit from these tables
  ([`ridl-transport-ws-ts.md`](ridl-transport-ws-ts.md)). A tombstone has no
  entry. A query with a fallible `T | E` reply has no `reply`. An interaction
  whose payload has no finite bound has no entry, and a comment stands at its
  place. A nested interface member has an entry too,
  `{ ord, kind: "nested", instances, table }`, with no `iface` and no payload,
  because the member is not addressed under the outer number: `instances` lists
  the interface numbers of its instances in index order, one number for the
  named form, and `table` is the table of the nested interface, also when that
  interface has no client class ([D-36](#the-client-class)). The module declares
  the table of a nested interface before the table that names it, because a
  `const` is not readable before its declaration; every other table keeps its
  place in the model. A table entry does not always mean a method: a command, a
  query, a signal, an event and a supported stream member get methods of the
  interface's client class ([D-30 to D-35](#the-client-class) and
  [D-17 and D-18](#stream-functions)), and the exceptions are listed in the
  paragraph on `<Interface>Client` below, which lists: a `fixed` member, a
  signal with a `= value` init override, with an init-less payload or with a
  payload of another package, a query with an inline fallible reply, and an
  `internal` interface have none. Unsupported forms have no entry or method, and
  a comment states the specific reason.

An `internal` payload type is listed in `PAYLOAD_TYPES`, so that the list equals
the package's part of `WASM_PAYLOAD_TYPES`, but gets no `encode` or `decode`,
because `<base>.ts` does not export its type; an interaction whose payload type
is internal is refused (D-2).

The file is written only where it can be used. A package gets one when at least
one of three holds: it has a payload root that gets a codec, local or foreign
(an interface whose one payload type is `ridl.std.Name` is enough); it has a
supported stream call; or it has a nested member whose interface another package
declares (D-36). A raw-only parameterless stream can therefore cause a codec
module to be written without a named payload root, and a nested member can cause
one with no payload root and no stream call; a package with none of the three
gets no file. The file imports the builder, `<base>.ts` and `flatc`'s barrel
only when it has a local payload type, because a package without one has no
table and `flatc` writes no barrel for it. `ridl.std` gets a file only when a
package's codec file imports it, for a payload type that is a `ridl.std` scalar;
`ridlc` asks the backend (`codec_imports`, which applies the same predicate as
`generate_codec`) before it writes the standard package's emits. A private
`codec<Name>` constant, the `PayloadCodec` an interface entry holds, is written
only for a payload type an entry names, so that `deno lint` reports nothing
unused in the file.

The file starts with the generated marker and header that `<base>.ts` carries,
then `/* eslint-disable */`. Payload functions and tables carry a one-sentence
doc comment; the type's rules stay on the type in `<base>.ts` (D-13). Stream
methods carry model-derived interaction and parameter TSDoc (D-18). The imports
are namespaced (`flatbuffers`, `t` for `<base>.ts`, `fb` for `flatc`'s output,
one alias per foreign package, and `$fbObjectT` for `flatc`'s `Object_T`
([Names that `flatc` renames](#names-that-flatc-renames))), and every relative
import carries the `.js` suffix (D-15). The module reaches
`@driftsys/ridl-runtime` only through one namespace import, `$rt`, which is a
type-only import when the module uses no runtime value. `$` cannot occur in a
RIDL name or a package alias, so no declaration can take the binding, and a
declaration may take any name that the runtime exports. Ordinary entries use
only the runtime's `$rt.PayloadCodec` type when needed, plus the value
`$rt.checkWellFormed` when the module writes a string (D-11), and satisfy
`MemberRef` structurally. Stream methods also use the runtime types, helpers and
adapters described in D-17; they import nothing from the WebSocket package. A
module with a signal also uses the runtime's `$rt.Codec`, `$rt.SignalCheckEntry`
and `$rt.CodecError` for `signalChecks`. A module writes `<Interface>Client` for
an interface that has at least one call, stream, signal or event method with a
codec and a finite bound, or at least one accessor of a nested member
([D-36](#the-client-class)), and the class uses the ports its members need
(`$rt.Caller`, `$rt.StreamCaller`, `$rt.SignalReader`, `$rt.EventSource`),
`$rt.CallOptions`, `$rt.WaitOptions`, `$rt.Sample`, `$rt.Occurrence`,
`$rt.Codec` and the values `$rt.checkCatalog`, `$rt.encodeRequest`,
`$rt.decodeReply`, `$rt.decodeSample`, `$rt.decodeOccurrence` and
`$rt.initSample`. It also writes `<Interface>Event` for an interface with an
event of its own, or with a nested member whose interface has an event. A signal
gets methods only when `<base>.ts` exports the `init<Name>` function of its
payload type, which the domain emitter decides, so the sample of a signal with
no value yet can hold an init value. A `fixed` member and a member of an
`internal` interface get no method, and a query with an inline fallible `T | E`
reply has no reply codec and so no method. Three signal cases get none either,
and the class says why in a comment: the signal has a `= value` init override,
its payload type has no init function, or its payload type is declared in
another package. Such a signal is reachable only through `signalChecks` and the
raw port (tracked in driftsys/ridl#1371), and `bind` registers the checks only
of the signals that have methods. A client class name, an event union name or a
method name that another declaration or member takes is refused like any other
collision. The names the file declares are checked before anything is written,
and a second declaration of one is refused with an error that names both: an
interface or an induced tuple named after a reserved name of the file
(`CATALOG_NAME`, `CATALOG_HASH`, `PAYLOAD_TYPES`, `RULES`, `RuleError` when the
module reaches an enum or an enum set, `signalChecks` and `signalCheck` when the
package has a signal, an import alias `flatbuffers`, `t`, `fb`, `<package>` or
`<package>_codec`), two enum sets of other packages whose `pack_<alias>_<Name>`
or `unpack_<alias>_<Name>` functions spell the same (`a.b` / `c_d` and `a.b.c` /
`d`), two foreign payload types whose `codec<Package><Name>` constants spell the
same (`a.b` / `C` and `a` / `BC`), and a local payload type whose `codec<Name>`
spells a foreign one. An interaction named `iface` is refused because it
collides with the interface table metadata key of that name; the error names
both sources.

## The client class

For every interface that is not `internal` and has at least one member with a
method or a nested member with an accessor ([D-36](#the-client-class)), the
module holds `<Interface>Client`. This section records the class as a whole; the
stream members are described by D-17 and D-18, which apply the same rules. A
TypeScript program binds a client to a port and calls its methods; it does not
address a member by interface number and ordinal, and it does not encode or
decode a payload.

**D-30. One class per interface that has a method or an accessor, bound to
ports.** The class is built with `<Interface>Client.bind(port, codec)`, the only
public way to make it. The class holds its interface number in a private field
`#iface`, which its private constructor sets, and every port call reads that
field, so one class serves a top-level interface and a nested instance of it
(D-36). The type parameter of `bind` is the intersection of the ports the
interface's members need: `Caller` for a command or a query, `SignalReader` for
a signal, `EventSource` for an event and `StreamCaller` for a stream member. An
interface with only signals binds over an object that implements `SignalReader`
alone, as `HornClient` of the cabin example does. The ports are the interfaces
of `@driftsys/ridl-runtime`; they carry bytes and addresses and never name a
payload type, a codec or a transport. `Session` of `@driftsys/ridl-transport-ws`
implements all four ([`ridl-transport-ws-ts.md`](ridl-transport-ws-ts.md)), and
a test fake can implement any of them.

**D-31. `bind` is the one place for the checks that run once.** It throws
`CatalogMismatch` when the catalog hash of the port or of the codec differs from
`CATALOG_HASH`. It resolves the type id of every payload with `codec.typeId`,
which throws `UnknownPayloadType` for a name the wasm module does not know, and
it registers the check of each signal that has methods with `port.checkWith`,
under the interface number of the class, and the check of each signal of a
nested interface that has methods under each instance number (D-36). A program
that binds a client therefore does not pass `signalChecks(codec)` to `connect`;
the function stays exported for a program that uses the transport without a
client.

**D-32. A call is verified on both sides and has a bound.** A command or query
method takes the declared parameters in order, typed with the types of
`<base>.ts`, and builds the request object itself: the single named parameter or
the induced tuple. It encodes the request, verifies the bytes with the codec,
and only then calls the port. The generated client passes no limit for a call:
the port refuses a request longer than the member limit (`Session` throws a
`SessionError` of the category `corrupt` before it sends anything), whereas a
stream method passes the limit through the client (D-17). A reply is verified
before it is decoded. The failures are `CallError`s: a rule failure is
`contract` with `invalid-value` and the rule, and malformed bytes are `corrupt`,
as for a stream element (D-20). A failure of the port reaches the caller
unchanged. The last parameter is `opts`. When the member declares a maximum
response time inside the range of a port bound, `opts` is an optional
`Partial<CallOptions>` and `bound` defaults to that maximum, in milliseconds;
otherwise `opts` is a required `CallOptions` with a required `bound`, and a
missing one is a type error. `opts.signal` aborts the call. A provider that
already received a command may still run it, which the TSDoc says. The TSDoc of
a command or query method also lists, under each `@param`, the rules of its
parameter, as ADR-0028 decision 3 requires. The client does not check `require`
or `ensure` clauses: the provider checks the request and answers `contract` when
it refuses it.

**D-33. A signal has four methods and a sample is never empty.** `subscribeX`
subscribes with the port's `WaitOptions`; `x()` returns the held sample at once;
`readX` waits for the next publish; `watchX` calls a listener for every accepted
publish and returns the function that removes it. The sample is `Sample<T>`:
`provenance`, `envelope`, `value` and, when the port or the verification refused
the payload, `detected`. A payload that fails verification becomes provenance
`invalid` with `detected` set. `value` is the decoded live value; under `init`
and `invalid` it is the last good value when there is one, and otherwise the
`init<Name>()` of the payload type from `<base>.ts`, so a program never tests
for an absent value. Before the first publish `x()` returns the init sample, and
after the session ended it returns the init sample again, because the session
clears its held samples when it ends; `readX` and `subscribeX` reject with
`down`. A signal gets methods only when `<base>.ts` exports that init function;
the cases that get none are listed in [What is generated](#what-is-generated).
The client has no method that unsubscribes a signal: a program that subscribes
through the client ends the subscription with `session.unsubscribe(iface, ord)`
on the session, which also clears the held sample.

**D-34. Events reach one listener per interface.** `subscribeX` subscribes to an
event. `onEvent` registers a listener for every accepted occurrence of any
subscribed event of the interface, in arrival order, and returns the function
that removes it. The listener receives `<Interface>Event`, a union discriminated
by `event` (the member name) that holds an `Occurrence<T>`, or, for a nested
member, the event of the instance (D-36). An occurrence that the port refused,
or whose payload fails verification, has `detected` set and no `value`, so no
occurrence is lost without a trace. The client has no method that unsubscribes
an event: a program ends the subscription with `session.unsubscribe(iface, ord)`
on the session.

**D-35. Names and collisions.** The class is `<Interface>Client` and the event
union is `<Interface>Event`. A member named `bind`, `constructor` or `onEvent`,
a member whose `subscribeX`, `readX` or `watchX` equals the name of another
member, a nested member whose accessor name equals one of those names, two
nested members whose count constants spell the same name, and a declaration
named like the class, the union or the factory `new<Interface>ClientView` of
D-36 are refused at generation, with an error that names both sources, as the
other collision checks of the file do. The class keeps its port, codec and type
ids in private fields; the table objects stay plain data that `connect` reads.
They hold no method of the class and no port; the only functions in an entry are
the `encode` and `decode` of its payload codec.

**D-36. Nested interface members.** A nested member of an interface
([ADR-0037](../decisions/ADR-0037-nested-interface-members.md)) is a
consumer-side accessor of the outer class, as the Rust face has one
([ADR-0038](../decisions/ADR-0038-nested-members-rust-face.md) decision 5).
There is no publisher and no provider in TypeScript.

- **The accessor.** For a nested member whose interface has a client class, in
  this module or in the codec module of the package that declares it, the outer
  class has `name(): <Nested>Client` for the named form, and
  `name(index: number): <Nested>Client | undefined` with the static count `NAME`
  (the member's snake case name in upper case) for the indexed form. An index
  that is not an integer from 0 to `NAME - 1` gives `undefined`. A nested
  interface that has `fixed` members only has no client class, so its member has
  no accessor, and the class of the outer interface holds a comment that says
  so. The outer interface has a class when it has an accessor, even with no
  member of its own that has a method; an outer interface that has neither a
  method nor an accessor has no class, so the module holds no comment for its
  nested interface.
- **The view.** The view is the nested interface's own client class, made once
  in the outer constructor under each instance number, read from the `instances`
  of the member table entry, and returned by every call of the accessor. The
  module declares a factory `new<Nested>ClientView` for the class, which the
  class assigns in a static block, because a private constructor cannot be
  reached from another class and the factory is the only way to make a view
  without a public constructor. The module exports the factory, so that the
  module of another package can make a view of a class that this module
  declares; its doc comment carries `@internal`, and the constructor stays
  private.
- **The entry names its table.** A nested entry holds `table`, the table of the
  nested interface, so `connect({ interfaces: [Screen] })` needs the outer table
  only. The entry is a `NestedEntry` of `@driftsys/ridl-transport-ws`, and
  `connect` records each member of `table` under each number of `instances`,
  with the ordinal of the member, for its limit and its kind. It records nothing
  for the nested entry itself. Nesting is one level deep, so the nested entries
  of `table` are not read. A table that the program also lists, such as
  `[Screen, Widget]`, is recorded under its own number too, and the two records
  do not conflict. The alternative, that the program also passes `Widget` and
  the session matches it by number, was rejected: a table left out would give
  the members of the instances the default ceiling with no error.
- **The tables are captured.** The generated code reads a table through
  `const $table_<Interface> = <Interface>`, declared once before the class, and
  not by the interface's bare name. An interface that has no client class gets
  the declaration once before `signalChecks`, and only when it has a signal, or
  when it holds a nested member whose target has a signal, or when it is such a
  target. A RIDL identifier cannot start with `$`, so a parameter or a local of
  the generated code, such as `port`, `codec`, `args`, `raw`, `opts` or
  `listener`, cannot shadow it. The constructor, `bind`, every call, feed and
  `onEvent` method, the lines of the constructor that make the views, and the
  entries of `signalChecks` read the capture. Every client class holds the
  capture, also a class of an interface that nests nothing, so one code shape
  serves every class.
- **Checks.** `bind` resolves the type id of each signal of a nested interface
  that has a client method once, and registers the check under each instance
  number. `signalChecks` returns one entry per instance for each such signal
  that has a table entry, also for the members of an `internal` outer interface,
  which has no class, view or `bind`: a session receives the signals of its
  instances under their own numbers, so a program that uses the transport
  without a class would otherwise receive unchecked payloads. A view registers
  nothing itself, because it is not bound.
- **Events.** `<Outer>Event` has a variant `{ event, index, inner }` for an
  indexed member and `{ event, inner }` for a named one, for each nested member
  whose interface has an `onEvent`; `event` is the member name and `inner` is
  the nested interface's event. The outer `onEvent` listens under its own number
  when the outer interface has an event of its own, and delegates to the
  `onEvent` of each view; an outer interface with no event of its own adds no
  listener of its own. A view's `onEvent` works on its own: the session keeps a
  set of listeners for each interface number, so two listeners lose no
  occurrence. The Rust view's `next_event` returns `ReadError::Borrowed`
  instead, because its occurrences come from one shared stream.
- **A nested interface of another package.** The module of the outer interface
  imports the codec module of that package as `<alias>_codec`, where the alias
  is the package name with each `.` replaced by `_`, and names the table, the
  client class, the event type and the factory of the nested interface through
  it. A read of the other table inside a function body goes through a
  module-level capture `$table_<alias>_<Name>`. The facts of each package come
  from its own model, so two packages that give one number to different
  interfaces do not mix. `generate_codec_with` takes the other packages;
  `generate_codec` has none, so it returns a `GenerateError` for such a member.
- **Streams and uploads.** A stream member or an upload of a nested interface is
  a method of the view, as of any client class (D-17 and D-18), and sends its
  call under the instance number that the view holds. The port of the outer
  class includes those of its views, so `bind` asks for `StreamCaller` when a
  nested interface needs it, also when the outer interface has no call of its
  own.
- **Refusals.** A build that emits `typescript` with `codec = true` draws
  RIDL-168 for a nested interface that another package declares when that
  package gets no codec module, because the module would import a file that is
  not written. The nested members of an inline service body are refused on the
  same terms.
- **The wasm codec does not change.** Its functions take a payload type and
  bytes, never an interface number, and the payload types of the nested
  interface are roots of its own package whether it is nested or not.

### Why a class, and what it replaced

The client class is the TypeScript parallel of `Client<P>` in
[`interaction-face.md`](interaction-face.md): ports in the runtime, a transport
that implements them, and a generated type that is bound to a port. The ports
are Promise-based, not poll-based, but keep the Rust split by interaction kind
and the byte-only boundary (ADR-0020 decision 7).

Decisions that shaped D-30 to D-36:

- **One class per interface.** `bind` is the one place for the catalog check,
  the type-id resolution and the signal check registration, as `Bind::new` is in
  Rust, and the class holds the per-signal listeners.
- **`require` clauses are left to the provider.** The Rust client evaluates them
  before it sends; the TypeScript client does not, and a clause translator for
  TypeScript is tracked by driftsys/ridl#1360.
- **`StreamError` is merged into `CallError`.** A program catches one class for
  any call failure. `StreamError` stays exported as a deprecated alias (D-20).
- **The in-process loopback stays a test fake.** `tests/fake_port.ts` of
  `packages/ridl-runtime` implements the consumer ports for the tests of the
  client and is not exported. Whether it becomes a public in-process loopback
  that connects a client to a provider face is left to the work that adds the
  provider ports (`Handler`, `SignalWriter`, `EventSink`) and a typed `provide`.
- **One breaking change.** The client class replaced the free stream functions
  `<Interface>_<member>`, `StreamSession`, `StreamTransport` and `StreamOptions`
  in the same release as the command, query, signal and event methods. The
  tables, `encode<Name>`, `decode<Name>`, `signalChecks`, the `CATALOG_*`
  constants, `PAYLOAD_TYPES` and `RULES` did not change. No freeze dump covers a
  TypeScript package or a generated TypeScript module (ADR-0029).

Alternatives considered:

| Alternative                                                                     | Verdict  | Why                                                                                                                                                                                                                         |
| ------------------------------------------------------------------------------- | -------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| a small structural interface per generated module, as `StreamTransport` was     | rejected | it gives a provider emulator nothing to implement and tests no in-process path, and every consumer tool would still bind to `Session`                                                                                       |
| free functions with a context, `Cabin_setLevel(ctx, level)`                     | rejected | the catalog check, the type-id resolution and the signal check registration would run on every call or need a separate setup step that a program can forget, and the per-signal listeners would have no object to hold them |
| methods on the table object, `Cabin.setLevel.call(...)`                         | rejected | the table is plain data that `connect` reads; functions in it would change that type and make the table depend on a port                                                                                                    |
| poll-based ports, a literal port of `Caller::command`, `ack` and `forget`       | rejected | TypeScript has Promises and `AbortSignal`, and `Session` already exposes calls as Promises; a poll API would add a loop to every client for no gain                                                                         |
| the stream free functions kept as deprecated wrappers                           | rejected | no published consumer exists outside this repository's examples, and two APIs for one call double the fixture tests                                                                                                         |
| a nullable `value` for `init` and `invalid` samples                             | rejected | it differs from the Rust client, which returns the init value, and every program would write the absent-value branch (D-33)                                                                                                 |
| indexed copies of the nested methods on the outer class, `screen.slotsLevel(i)` | rejected | every method of the nested interface would be copied once per nested member, each copy needs a collision check, and code written for the nested interface's own class could not work with an instance (D-36)                |
| a second view class per nested interface with a public constructor              | rejected | two classes would have to stay in step, and a public constructor bypasses `bind` (D-36)                                                                                                                                     |
| the outer `onEvent` listens under each instance number and decodes the event    | rejected | it needs the type ids of the nested interface, which are private fields of its class; delegating to the `onEvent` of each view needs no access to another class's fields (D-36)                                             |
| keep RIDL-168 for nested streams until a test over a real server exists         | rejected | the fake port shows the interface number of each call, which is the only part that nesting changes, so a server adds nothing (D-36)                                                                                         |

## Stream functions

The heading keeps its name for the links that point to it. The decisions below
describe the stream members, which are methods of the client class of their
interface (`<Interface>Client`), not free functions. D-30 to D-35, which record
the client class as a whole, are in [The client class](#the-client-class) above.

**D-16. The payload rule table changes together with wasm.** The sorted table is
`length, pattern, range, step, unique, utf8, variant`. Codes are 2 plus the
index: `utf8` is 7 and `variant` is 8. Widening the TypeScript rule union and
moving `variant` from 7 to 8 is a breaking change for the next breaking release.
Regenerate the TypeScript module and wasm codec together. These payload ABI
codes are separate from frame detail codes.

**D-17. A bound port and codec supply transport and verification.** A stream
member is a method of the interface's `<Interface>Client`, which is built with
`bind(port, codec)`: the port is a `StreamCaller` of the runtime and the codec a
loaded `Codec`. The application connects its transport and loads wasm
explicitly; there is no global codec or hidden load. The generator calls the
port's methods with their receiver retained. Generated code uses only runtime
names, through the `$rt` namespace import: the types `StreamCaller`,
`CallOptions`, `Codec` and `PayloadCodec`, the helpers `checkCatalog`,
`encodeRequest` and `decodeReply`, and the needed `decodeStream`,
`decodeTextStream`, `encodeUpload`, `byteUpload` or `textUpload` adapters. The
runtime has no dependency on the WebSocket package.

Discovery resolves the non-stream request, named stream elements and any plain
reply through the same finite FlatBuffers payload roots used by ordinary
entries. It includes induced request/reply tuples and foreign scalar roots.
`bind` checks the catalog hash of the port and of the codec and resolves all
named payload ids. Before sending, a method encodes and verifies its request and
refuses one longer than the member limit. Named input elements are encoded and
verified before transmission. Named output elements and plain replies are
verified before decoding into application values. Text replies use fatal UTF-8
decoding per chunk; raw bytes pass through.

**D-18. Methods and tables describe the supported stream forms.** The method
name is the declared member name, for example `docs.fetch(id, opts)` on a
`DocStoreClient`. Non-stream parameters come in declaration order; the final
`opts` carries `bound` in milliseconds, as `CallOptions` does without `signal`.
The bound defaults as it does for a call: when the member declares a maximum
response time inside the range of a port bound, `opts` is optional and `bound`
defaults to that maximum; otherwise `opts` with `bound` is required, and a
missing one is a type error. For a reply stream, with or without an upload, the
bound starts at the request and ends at the first element or at the end of the
stream, not at the end of the transfer; for a query with an upload and a plain
reply it starts when the upload closes and ends at the reply; for a command with
an upload it starts at the request and ends when the provider accepts the
command ([`ridl-transport-ws-ts.md`](ridl-transport-ws-ts.md)). A stream method
does not read `opts.signal`: a stream ends by cancelling the reader or aborting
the upload. The methods return:

- Reply only: `ReadableStream<T>`.
- Command with one upload:
  `{ upload: WritableStream<T>, accepted: Promise<void> }`.
- Query with one upload and a plain reply:
  `{ upload: WritableStream<T>, reply: Promise<R> }`.
- Query with one upload and a streamed reply:
  `{ upload: WritableStream<T>, stream: ReadableStream<R> }`.

Here raw bytes use `Uint8Array`, text uses `string`, and a named element uses
its domain type. The table entry retains `iface`, `ord`, `kind`, `request` and
any explicit `limit`; a plain query result adds `reply`. `streams` is an array
of `{ no, form, element? }`: reply 0 precedes parameter 1, `form` is `bytes`,
`text` or `elements`, and only `elements` carries a `PayloadCodec`. The request
contains non-stream parameters only.

The collision checker registers each stream member's method name in its client
class, with the names the class declares for another purpose and the methods
that other members generate. A collision is a generation error naming both
sources; the generator does not silently rename public methods. Private
parameter and table-capture bindings are allocated without changing public
names.

Stream TSDoc renders the interaction's model doc, links, canonical interaction
rule texts, `@see`, `@since` and `@deprecated`, then model-derived `@param` tags
for non-stream parameters. The `@remarks` Rules list comes from
`Interaction.rules`. Stream-parameter documentation and parameter rules
(`Param.rules`, for both stream and non-stream parameters) are not rendered.
Local domain links name the imported `t` namespace; targets without an emitted
item remain qualified code spans. Private helpers carry no facade docs.

**D-19. Sender adapters preserve the distinction between chunks and elements.**
Raw writes split at the member limit, and text splits only between complete code
points. Text encoding rejects unpaired JavaScript surrogates with the `utf8`
rule. An oversized code point or encoded named element fails locally as corrupt;
a named encoding is never split. Empty byte and text writes remain valid chunks.
Named `bytes` and `string` types remain whole named elements.

**D-20. Local errors are distinct from transport errors.** A local failure is a
`CallError`; `StreamError` of the runtime is the same class under its earlier
name. Its `failure` is `{ category: "corrupt" }` for malformed bytes, an
oversized encoding, or any other exception a generated `encode` or `decode`
throws, or
`{ category: "contract", contract: { category: "invalid-value", rule } }` for a
constraint or UTF-8 violation, including a `RuleError` a generated `encode` or
`decode` throws and the `ConstraintError` with rule `utf8` that a generated
`encode` or `decode` throws for a string that is not well-formed. A `RuleError`
or `ConstraintError` whose rule is not one of the seven payload rules is
`corrupt`. The original exception is kept as the `cause`. Remote errors retain
their original object identity. `CatalogMismatch` and `UnknownPayloadType` are
setup errors of `bind`, before any request. `CodecError` also reports invalid
codec ABI or verifier metadata. Normal pipe cancellation interrupts the raw call
when decoding fails; it does not invent an outbound contract frame. An upload
adapter failure errors the local writer with `CallError` and aborts the
transport. A duplex reply then fails with the transport's interruption, rather
than that local `CallError`. Explicit upload abort preserves the supplied reason
on the native writer; the other direction reports transport interruption.

**D-21. Generated interoperability uses the document example.**
`examples/docstore/web` loads the generated wasm and tables, calls byte
put/fetch, checks 64 exact indexed named download chunks, and exercises duplex
exchange. The existing raw transport fixtures remain transport regressions.
`just ts-e2e` generates and builds the example and runs both those regressions
and the generated consumer against Rust. `just ts-browser-e2e` remains the
transport browser regression; the document example has no browser page.

**D-22. Platform behavior is tested by mutation.** Cancellation and backpressure
already provided by platform streams are retained. Their regression tests may
pass initially; production mutations establish that the tests detect broken
forwarding or credit waiting. They are recorded as platform behavior with
mutation evidence, rather than artificial assertion RED runs.

**D-23. Duplex cancellation follows the transport contract.**
[The transport record, D-23](ridl-transport-ws-ts.md), owns the byte transport
state machine: upload abort sends stream-1 then stream-0 interruption and
forgets the call; reply cancel sends stream 0 only. Successful abort lets the
platform error the native writer. Local reply failure and a blocked write use
the transport interruption error. No frame amendment is required.

**D-24. Ordinary fallible queries retain their previous table shape.** A plain
query with an inline `T | E` result still has no `reply` codec entry. Generated
upload queries whose inline fallible result has no codec are explicitly omitted;
a named result union with a finite codec is supported. This does not change
ordinary-call generation.

**D-25. Upload writers retain native close behavior.** Pending and later writes,
`writer.closed`, and a close queued before remote refusal retain the original
remote error. Calling `close()` after the writer is already errored follows
platform `TypeError` behavior. No writer proxy changes those semantics.

**D-26. Query replies are nonempty language values.** The language rejects a
query result `()` with RIDL-105. Generated upload queries support named unions
and induced tuple replies; no synthetic empty-query result is added.

**D-27. Duplex liveness uses an additional echo.** After the first 64 exact
named echoes, the document consumer sends a 65th valid indexed chunk and
requires its echo before upload close, then requires normal reply end. This
establishes continued progress while upload remains open without a timing probe.
The download validator still expects 64 elements.

**D-28. Provider unit tests belong to the Rust test gate.** `just test`
generates the example's Rust API immediately before running the server workspace
tests. That socket-free provider check needs neither `flatc` nor wasm. The web
generation helper compiles and lints the server and runs the web validator
tests; integration mutations therefore reach the generated TypeScript consumer
instead of stopping in provider unit tests.

**D-29. Single-component packages use a separate `flatc_out` directory.** The
codec module of a single-component package imports `flatc`'s barrel from
`./flatc_out/<package>.js`, and its domain module from `./<package>.js`. The
document fixture's package name `docstore.api` is no longer needed to keep these
paths distinct; the fixture keeps that name and its generated crate
`docstore_api`. Packages with two or more components keep their existing import
paths. The directory is named `flatc_out` because a package name segment holds
only lowercase letters and digits (ADR-0002), so no other package's barrel path
can start with `flatc_out/`; a directory named `flatc` would collide with a
package `flatc.<name>`. This output-directory rule does not change runtime APIs
or wire layout.

The stream fixture `crates/ridl-backend-ts/tests/fixtures/codec-streams` is
checked by `_codec-ts-check`. Rust generator tests cover discovery, metadata,
method names and collisions, all supported return shapes, exact omissions, TSDoc
and deterministic output. Deno tests cover request verification, named and text
decoding, sender splitting, rule failures, remote error identity, backpressure,
cancellation and duplex direction coupling. Compiler integration tests pin
TypeScript/wasm type names and rule codes, including literal payload codes 7
and 8.

## The conversion rules

`decode<Name>` reads the root with `getRootAs<Table>`, calls `unpack()` and
converts the object API tree to the plain object; `encode<Name>` converts the
plain object to the tree and calls `pack(builder)`. One private `pack<Name>` and
`unpack<Name>` pair is written per declaration a payload type reaches (D-3). The
rule per typl kind (D-4):

| typl kind                       | `flatc` object API form                           | Plain object form                                | Conversion                                                                                                                                                                                                                                                                            |
| ------------------------------- | ------------------------------------------------- | ------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| named scalar as a payload       | `<Name>Box` table, `value`                        | the branded scalar                               | unbox or box                                                                                                                                                                                                                                                                          |
| named scalar as a field         | the backing scalar                                | the branded scalar                               | `make<Name>Unchecked` when the domain module has one, otherwise a type assertion                                                                                                                                                                                                      |
| enum                            | numeric enum field (the `.fbs` width is `int`)    | numeric `enum`; `<Name>Value` for an `open` enum | no numeric conversion to pack; to unpack, `unpack<Name>`, which throws a `RuleError` (rule `variant`) for an undeclared value of a strict enum; an `open` enum unpacks an undeclared value to `{ unknown: n }` and refuses an encode outside int32; as a payload, through `<Name>Box` |
| enum set                        | integer field (`bigint` for a 64-bit width)       | branded `number` or `bigint`                     | to unpack, `unpack<Name>`, which throws a `RuleError` (rule `variant`) for an undeclared bit of a strict set; an `open` set keeps every bit and refuses a value outside its width on encode (rule `range`); as a payload, through `<Name>Box`                                         |
| struct                          | `<Name>T` class                                   | `interface` with named fields                    | field by field; the `flatc` member is the lower camel case of `snake_case(declared)`, with the `_` `flatc` appends to a TypeScript keyword (`default_`, `new_`, `class_`)                                                                                                             |
| optional field                  | `null` when absent                                | absent property                                  | `null` to absent, absent to `null`; an optional array, bytes or map field packs as `[]` when absent and reads back as present (known gaps)                                                                                                                                            |
| union                           | `<Name>T { valueType, value }`, scalar arms boxed | `{ kind, value }`                                | `kind` is the arm's declared name; a boxed arm is unboxed                                                                                                                                                                                                                             |
| tuple                           | positional `field_1, field_2, …`                  | object with the declared field names             | position to name, from the model's tuple fields                                                                                                                                                                                                                                       |
| array                           | `T[]`                                             | `readonly T[]`                                   | element by element; an optional element, map key or map value is refused, as the Rust codec refuses it                                                                                                                                                                                |
| map                             | `<path>EntryT[]` with `key` and `value`           | `ReadonlyArray<readonly [K, V]>`                 | entry to pair and pair to entry, in order                                                                                                                                                                                                                                             |
| string, bytes, boolean, float   | `string`, `Uint8Array`, `boolean`, `number`       | the same                                         | none                                                                                                                                                                                                                                                                                  |
| induced tuple of an interaction | positional table named `InducedName.wire`         | `interface <InducedName.rust>`                   | as a tuple                                                                                                                                                                                                                                                                            |

The `.fbs` enum width is fixed `int` (int32). The flatc object API uses numeric
enums, so enum fields and enum boxes need no `BigInt` or `Number` conversion.

### Names that `flatc` renames

`flatc --ts` appends `_` to a name that is in the keyword list of its TypeScript
generator, compared exactly, and the codec file names what `flatc` wrote. The
list is `FLATC_TS_KEYWORDS` in `codec.rs`. It applies to:

- a field member, compared after its conversion to lower camel case;
- a union arm, as the member of `fb.<Name>Union` (the arm name of the `.fbs`);
- the class of a `struct`, `union` or `enum` named `Object`, which is `Object_`.
  A `struct` or `union` also has the object API class `Object_T`. The barrel
  does not export `Object_T`, so the codec file imports it from the table's own
  file, `./<barrel>/object.js`.

The lower camel case of a field member is that of `flatc`, applied to
`snake_case(declared)`: each `_` is dropped and the character after it is upper
case. That character is used up, so of two `_` the second is kept, and a `_`
that ends the name is kept. So `a__b` gives the member `a_b`, `a___b` gives
`a_B`, and `eval_` keeps its name. The fixture `codec-escape` covers these
names.

`flatc` does not rename a name built from a type name, such as `<Name>Box`,
`<Name>Union` or `getRootAs<Name>`. TypeScript matches two enums by their names
and member names, so the codec file packs a strict enum that is named `Object`,
or that has a renamed value, with a type assertion over `number`. The fixtures
`codec-escape`, `codec-escape-enum`, `codec-escape-union` and
`codec-escape-single` cover these names. The `.fbs` and `<base>.ts` keep the
declared names. The codec file does not follow the rename of a lower case type
name that is in the list: a public `struct` or `union` named `arguments` builds,
and its codec file does not type-check. An `internal` one type-checks, because
the codec file does not name its class.

### Refused names

The TypeScript emit refuses some names whose generated TypeScript does not
type-check. Each name is refused under the condition that its item gives. The
conditions of the two lists below are decided from the declaration alone, and
under them the output fails whatever else the package declares. The conditions
of
[Names that fail beside another declaration](#names-that-fail-beside-another-declaration)
depend on a second name of the package. The refusal is a `GenerateError` that
names the package, the declaration and, for a field, the field. It has no
diagnostic code. No other emit refuses these names. The lists are those of
`flatc` 25.12.19. [Known gaps](#known-gaps) lists names that fail and are not
refused.

`<base>.ts` refuses, with or without the codec file, an `internal` declaration
included:

- a `struct`, `union`, `enum`, `enumset` or named scalar with one of these
  names: `any`, `await`, `bigint`, `break`, `catch`, `class`, `continue`,
  `debugger`, `default`, `delete`, `do`, `export`, `extends`, `finally`,
  `implements`, `in`, `instanceof`, `never`, `new`, `null`, `number`, `object`,
  `private`, `protected`, `public`, `return`, `static`, `super`, `switch`,
  `symbol`, `this`, `throw`, `try`, `typeof`, `undefined`, `unknown`, `var`,
  `void`, `while`, `with`, `yield`;
- a declaration of those kinds named `infer`, `keyof`, `readonly` or `unique`,
  when the module writes the name as a type: every `enum` and `enumset`, a named
  scalar that has a constructor, and any declaration that has an `init<Name>`
  function;
- a constant named `arguments`, `await`, `break`, `catch`, `class`, `continue`,
  `debugger`, `default`, `delete`, `do`, `eval`, `export`, `extends`, `finally`,
  `implements`, `in`, `instanceof`, `new`, `null`, `private`, `protected`,
  `public`, `return`, `static`, `super`, `switch`, `this`, `throw`, `try`,
  `typeof`, `var`, `void`, `while`, `with` or `yield`.

When the codec file is generated, it also refuses:

- a `struct` named `bb`, `builder`, `flatbuffers`, `infer`, `keyof`, `obj`,
  `readonly` or `unique`;
- a `union` named `bb`, `builder`, `flatbuffers`, `infer`, `keyof`, `obj`,
  `readonly`, `unique`, `value`, `valueOffset` or `valueType`;
- an `enum` named `flatbuffers`;
- an `enum` that declares the value 0 and is named `builder`, `offset` or
  `value`. With no value 0, `flatc` writes `null` as the default of the box of
  the enum, and the box reads no member of it;
- a `struct` field whose `flatc` member is `await`, `bb`, `builder`,
  `constructor`, `eval`, `pack`, `unpack` or `unpackTo` (the field `unpack_to`
  has the member `unpackTo`). `flatc` keeps a `_` that ends a name, so the field
  `pack_` has the member `pack_` and is not refused. A tuple field and a
  parameter are positional in the `.fbs`, so they take any name;
- an interface or an inline service body named `globalThis` or with a name that
  a constant cannot take, because the file declares its member table as a
  constant.

#### Names that fail beside another declaration

The codec file imports `flatc`'s barrel when the package has a payload type of
its own, and then the codec also refuses the following. The message names both
declarations of a pair. These are rules of the TypeScript generator and the
schema parser of `flatc` 25.12.19, written once in
`crates/ridl-backend-ts/src/codec/clashes.rs`. A _member_ is the name `flatc`
gives a field ([Names that `flatc` renames](#names-that-flatc-renames)). A
_table_ is a struct, the wrapper of a union, or a table the schema generates for
a tuple, a map entry or a box.

- Two fields of a struct with one member, as `a1` and `a_1`, or `new` and
  `new_`.
- A field whose member is `<a>Length`, beside a vector field `a` of the same
  struct (an array, a map or `bytes`). `flatc` refuses the schema or declares
  the method twice.
- A field whose member is `<a>Array`, beside a field `a` that is a vector of
  booleans, of 8 to 32 bit integers, of floats, of enums or of enum sets, or
  `bytes`. A vector of 64-bit integers, strings or structs has no such method.
- A field whose member is the parameter `<a>Offset` of `create<S>`, where `a` is
  a field of the same struct that `flatc` passes as an offset (a string, bytes,
  a table or a vector) and the other field is a number, a boolean or an enum.
  `flatc` writes `create<S>` only when no field after the one of id 0 is a
  table.
- A field with the member of the name of an enum, in a table where a field of
  that enum has a default: the constructor takes every field as a parameter,
  which hides the enum. An optional field and a field of an enum with no value 0
  have no default. One case type-checks and is accepted: the value 0 is named
  `length`, and the hiding parameter is a vector declared before the field of
  the enum.
- A field of a struct `S` that hides the class `S`: a field that is not a
  number, a boolean or an enum and has the member `S` (a local of `pack`), or,
  when `flatc` writes `create<S>`, a parameter of `create<S>` named `S`.
- A field whose name in the schema is the name of a struct or a union that
  `flatc` has declared or referenced before it: `flatc` refuses the schema. This
  includes the fields `value`, `key` and `field_<n>` of the generated tables.
- A struct, union or enum, or a generated table or enum, named `XT` beside a
  table `X`: `flatc` names the object class of `X` `XT`. A struct `S` with a
  tuple field `t` is such a pair, because the table of the tuple is `ST`. A
  table named `Object` is not part of it, because its `Object_T` is not in the
  barrel.
- A struct, union or enum named `Object` beside one named `Object_`, when
  `Object` is an enum, when `Object_` is an enum and `Object` is public, or when
  `Object_` is a struct or a union and is public. `flatc` writes both as the
  type `Object_`.
- Two types whose `flatc` file names are equal, as `AB` and `Ab`, or `FooBar`
  and `Foo_bar`. The types are the tables, the enums, the `<Union>Union` enum of
  each union and the `<Interface>Ordinal` enum of each interface. The inline
  body of a service has the enum of the qualified name of the service:
  `TPSvOrdinal` for the service `Sv` of package `t.p`.
- A struct, union or enum named as a global that the file of a table reads, when
  that table is the declaration or has a field of its type: `BigInt` for a table
  with a 64-bit integer field that is not optional, or a vector of them;
  `Int8Array`, `Int16Array`, `Uint16Array`, `Int32Array`, `Uint32Array`,
  `Float32Array` or `Float64Array` for a table with a vector of that element (a
  boolean is an `Int8Array` and an enum an `Int32Array`); and `Uint8Array` for a
  table with a string, `bytes`, a vector of strings, or a vector of numbers that
  are not 64-bit integers.

`decode<Name>` does not verify a constraint, and `encode<Name>` checks no
constraint but one (D-11): the checks run in the generated Rust, compiled into
the wasm module (ADR-0020 decisions 2 and 7). The one check `encode<Name>` makes
is that every string it writes is well-formed. `flatc` writes a string through
`TextEncoder`, which replaces an unpaired surrogate with U+FFFD without an
error, so the wasm codec could never see the violation. A converter passes each
string (a field, an array element, a map key or a map value, a union arm, and
the value of a string scalar payload) to the runtime's `checkWellFormed`, which
throws a `ConstraintError` with rule `utf8`. Its `type` is the qualified name of
the payload type that holds the string and the path of the position: the field
name, then `[]` for an array element, or `.key` or `.value` for a map. For
example, `veh.common.SensorBounds.meta.value`. A string inside a tuple continues
the path with the name of the tuple's field, as in
`veh.common.Pairs.list[].deep.word`. A string scalar payload has the name of the
type alone. A string with an astral character, written as a surrogate pair, is
well-formed and encodes. The one check `decode<Name>` makes is the declared
values of a strict enum and the declared bits of a strict enum set, because the
converter has to produce a typed value: it throws a `RuleError` whose `rule` is
`variant` for an undeclared value or bit, and a strict enum with no zero member
reports a value the buffer leaves out as absent. An `open` enum keeps an
undeclared value, decodes an absent value to its zero member when it declares
one and to `{ unknown: 0 }` when it does not, and throws the same `variant`
error on encode for a value outside int32. `decode<Name>` is for bytes the codec
has verified, so it builds a named scalar with `make<Name>Unchecked` where the
domain module has one and checks nothing again. Apart from that check,
`encode<Name>` builds what it is given, so that a payload the codec rejects can
be built. The domain module's `make<Name>` checks the well-formedness of a
string scalar, then the range, step, length and pattern of a named scalar, and
throws a `ConstraintError`; `make<Name>Unchecked` does not check. A string is
well-formed when it holds no unpaired surrogate, which `TextEncoder` would
replace with U+FFFD without an error and the wasm codec could not see; the check
is the runtime's `isWellFormedString`, and the `ConstraintError` has rule
`utf8`. A string length counts code points with the runtime's `codePointLength`,
and a bytes length counts bytes (`.length`). A domain module with a check
imports `@driftsys/ridl-runtime` as the namespace `$rt` and calls
`$rt.ConstraintError` and the helpers it uses through it, so a declaration may
take any of those names. `make<Name>Unchecked` exists only for a scalar whose
`make<Name>` checks something, which is every string scalar, and the decoder
keeps a type assertion for the others. An `internal` scalar has neither
constructor, because nothing in the module calls it and the codec module cannot
import it. Each pattern clause has one `RegExp` using the
[generated pattern engine text](../book/generated-code.md#pattern-engine-texts),
tested against the whole value. Every clause must match. These checks agree with
the checker and the Rust `regex` crate used by the wasm codec
([Generated code](../book/generated-code.md)). The test
`examples/cabin/web/check_test.ts` compares `make<Name>` with the wasm codec's
`verify` over the constrained values of `examples/cabin/cabin.ridl` and checks
the generated `makeGlyph` against the `/./` rows of a table shared with the Rust
tests. It independently builds reference `RegExp` wrappers for every table row;
those wrappers check the engine contract and do not exercise the generator.

## Foreign declarations (D-14)

- A payload type that reaches a struct, a union or an enum of another package is
  refused, with a message that names the payload type, the field, arm or element
  (or the interaction) that reaches it, and the foreign declaration.
- A foreign named scalar at a field, arm or element position is converted by
  that package's `make<Name>Unchecked` when its module emits one, and by a type
  assertion otherwise; a foreign enum set is converted by a function of the file
  that checks the value (a strict set refuses an undeclared bit on read, an
  `open` set refuses a value outside its width on encode). The file imports that
  package's `.js` module as a value namespace when it calls such a function, and
  as a type namespace when it does not.
- A foreign named scalar or enum set used as a payload root goes through its own
  package's codec file, because its `<Name>Box` table exists only in that
  package's schema: the file imports `./<package>.codec.js` and its table entry
  calls that module's `encode<Name>` and `decode<Name>`.

`ridl.std` declares named scalars and regex constants only, so a payload that
uses a `ridl.std` type is not refused.

## The wasm type id is resolved by name

`WASM_PAYLOAD_TYPES` is sorted over every package of the crate and `ridl.std`,
while the codec file is generated per package, so a per-package file cannot
compute an index into it (D-5). The file carries qualified names instead, and
the wasm module has one export more:

| Export                                    | Behaviour                                                                                               |
| ----------------------------------------- | ------------------------------------------------------------------------------------------------------- |
| `ridl_type_id(name_ptr, name_len) -> i32` | the index in `WASM_PAYLOAD_TYPES` of the UTF-8 name at `name_ptr`, or -1 when the list does not hold it |

The export is additive. A native `type_id_of(name: &str) -> i32`, under
`#[doc(hidden)]`, is compiled for every target so that a native test checks the
same lookup.

The qualified name is `<package>.<declared name>` for a declaration and
`<package>.<InducedName.rust>` for an induced tuple, in both backends (D-6).
`crates/ridlc/tests/codec_table.rs` pins the agreement: for cabin it compares
`PAYLOAD_TYPES` and `RULES` with `WASM_PAYLOAD_TYPES` and `WASM_RULES`, and for
a two-package fixture it checks that each package's list is an in-order
subsequence of the crate's list and that their concatenation equals it.

`loadCodec` in `@driftsys/ridl-runtime` takes an optional
`payloadTypes: readonly string[]`, resolves every name through `ridl_type_id` at
load, and throws `UnknownPayloadType` naming the first name the module does not
know (D-7). `Codec.typeId(name)` returns the cached id, resolves a name not
given at load on first use, and throws `UnknownPayloadType` for an unknown name.
`verify(typeId, bytes)` is unchanged. A module without the export is a
`CodecError` that names it.

## The manifest option

```toml
[backend.rust]
encodings = ["flatbuffers", "proto3"]

[backend.typescript]
codec = true
```

`codec` is a boolean on a backend table; any other value is MANI-015. `ridlc`
passes it as `BackendOption { key: "codec", value: "true" }` to the backend
whose table carries it; the TypeScript backend accepts it, and a backend that
does not take it refuses it. The codec file is meaningful only against the wasm
module, so `codec = true` implies the wasm codec (D-12):

1. `[backend.rust]` writes no `wasm` key: `ridlc` passes `wasm` to the Rust
   backend with the value `implied`, as if the manifest had written
   `wasm = true`.
2. `[backend.rust]` writes `wasm = false`: MANI-019, an error on the `codec`
   value that names both keys.
3. There is no `[backend.rust]` table: MANI-019, with a message that says there
   is no Rust crate to build the module from.
4. An implied `wasm` whose `[backend.rust] encodings` does not name
   `flatbuffers` is refused by the Rust backend with a message that says the
   module was implied by `codec = true`.

The reverse does not hold: a crate with the wasm module and no codec file is a
valid build. `codec = true` does not require `--emit flatbuffers` in the same
build; the catalog hash checked at load catches a module from another compile.

## `flatc` and the import paths

`ridl` does not run `flatc` (D-10). For a package with two or more name
components, the user runs `flatc --ts --gen-object-api -o <dir> <base>.fbs` with
`<dir>` the directory of the TypeScript emit. The codec file imports `flatc`'s
barrel at `./<package segments joined by '/'>.js` (`./veh/cabin.js` for
`veh.cabin`). For a single-component package, the codec file imports the barrel
at `./flatc_out/<package>.js` (`./flatc_out/single.js` for `single`), and the
user runs:

```sh
mkdir -p <dir>/flatc_out
flatc --ts --gen-object-api -I <dir> -o <dir>/flatc_out <dir>/<package>.fbs
```

The domain module stays at `./<package>.js`, so `flatc` does not overwrite it.
For a `struct` or `union` named `Object`, the codec file also imports
`object.js` from the directory beside the barrel
([Names that `flatc` renames](#names-that-flatc-renames)). When the codec file
imports another package's codec file, `flatc` runs on that package's `.fbs` too,
with its output directory chosen by the same rule: the directory of the emit for
a package with two or more components, and its own run with `-o <dir>/flatc_out`
for a single-component package. No fixture covers a package that imports the
codec file of a single-component package. `flatbuffers` and
`@driftsys/ridl-runtime` are bare specifiers that the user's import map or
`package.json` resolves.

## Frozen surfaces

Under [ADR-0029](../decisions/ADR-0029-stability-policy.md), the `manifest`
surface gains the `codec` key, and `diagnostics` gains MANI-019; both are
additions. The codegen protocol does not change: `BackendOption` carries the
key. The TypeScript emit and `@driftsys/ridl-runtime` are not frozen surfaces.

## Known gaps

- With `codec = true`, a nested interface of another package that gets no codec
  module is refused with RIDL-168 (D-36).
- The client does not check `require` clauses before it sends; the provider
  checks them (D-32). A clause translator for TypeScript is tracked by
  driftsys/ridl#1360.
- Calls with two or more parameter streams are explicitly omitted
  (driftsys/ridl#1224). Inline fallible upload replies without a codec and
  payload roots without a finite FlatBuffers bound are also omitted with a
  reason. Existing refusals for internal payloads and foreign composite roots
  remain. Unsupported stream members are never emitted as ordinary calls.
- The domain type generator still refuses stream types as ordinary typl values;
  only interaction-position streams have generated methods.
- An absent optional array, bytes or map field and an empty one encode the same,
  and both decode as the present empty value (`[]` or an empty `Uint8Array`):
  `flatc`'s object API types a vector as `T[]` and its `pack` always writes it,
  so the file cannot leave the field out of the buffer. The generated Rust codec
  keeps absent and empty apart, so a buffer it wrote with the field absent reads
  as empty in TypeScript.
- Some names are accepted and give a module that does not type-check:
  - `const globalThis` or `enum globalThis`, in `<base>.ts`, when the module
    reads a global. The declaration is a value that hides the object the
    qualified names start from. A `struct`, `union` or `type` named `globalThis`
    type-checks.
  - An `enum` named `arguments`, in `<base>.ts`, when its `init` function reads
    a member that the `arguments` object of a function does not give with a
    fitting type. The `init` function reads the member of value 0, or else the
    member of the lowest value. An enum whose member of that value is named
    `length`, and an `open` enum with no member, type-check in `<base>.ts`. In
    the codec file, every public `enum arguments` that has a member fails.
  - A public `struct` or `union` named `arguments`, in the codec file
    ([Names that `flatc` renames](#names-that-flatc-renames)).
  - An optional field named `constructor`, in `<base>.ts`, when the struct has
    an `init` function.
- Some names fail beside another declaration and are not refused:
  - a struct `<F>Vector` with a vector field `<f>` (an array, a map or `bytes`),
    as `struct AVector { a : [boolean; 0..4] }`: the class declares
    `start<F>Vector` twice, one to start the table and one to start the vector;
  - an `internal` struct or union `Object` beside an enum `Object_`, when one
    table has a field of each, as
    `enum Object_ { A = 0 } internal struct Object { a : boolean } internal struct H { a : Object  b : Object_ }`:
    the file of the table imports both as `Object_`;
  - a field `<a>_byte_vector` or `<a>ByteVector` beside a string field `a`:
    `flatc` refuses the schema.
- The rules of
  [Names that fail beside another declaration](#names-that-fail-beside-another-declaration)
  read the tables of one package. These cases are not probed: imports across
  packages, interface and service names beyond the identity enum, names against
  `<Name>Box` beyond the object class and file name rules, and several packages
  in one output directory.
- A foreign struct, union or enum reached from a payload is refused. The
  designed path is to emit self-contained converters for it into the reaching
  package's file from `model.foreign`, with an import of the foreign package's
  `flatc` output.
- The interop fixture is round-tripped without a wasm module; a round trip of
  the fixture through its own wasm build is not written.

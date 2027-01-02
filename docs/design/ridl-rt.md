# `ridl-rt` — the runtime library

`ridl-rt` 0.1.0 is the `no_std` library that defines what a package generated
from ridl links and a runtime implements: identity, time and the envelope,
samples, the payload traits, the interaction descriptors, the ports, and the
contract and transport errors (ADR-0020 decision 5). It contains no runtime of
its own — nothing in the crate performs I/O — and no engine: the store, the
sans-IO session, the scheduler and the platform traits are `ridl-engine`'s,
parked outside this repository and reopened by rmdl (ADR-0018's 2026-09-12
amendment). A runtime is a separate crate that implements the traits of the
`port` module — [`ridl-loopback`](ridl-loopback.md) is the one in this
workspace; generated code calls those traits without naming the runtime.

The crate carries `#![no_std]` and `#![forbid(unsafe_code)]`, has no dependency
in any feature combination, and, with the `std` feature off, allocates nothing.
This is the architecture as built; the decisions behind the choices that had
more than one reasonable answer are
[ADR-0021](../decisions/ADR-0021-ridl-rt-0.1-api-and-release.md). Read this
record together with the
[ridl language reference](../specification/ridl-language-reference.md), which
every section below cites for the contract it implements.

## Module layout

Ten modules, each public item living in exactly one (ADR-0020 decision 5;
`error` renamed from that decision's original `strata`, amended in place
2026-09-13; `correlate` added by ADR-0021 decision 15; `face` by ADR-0021
decision 19; `trace` by ADR-0021 decision 21), plus four that a cargo feature
adds:

| Module        | Contents                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| ------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `encoding`    | `Encoding` (sealed), `FlatBuffers`, `Proto3`, `Podbuf`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                |
| `payload`     | `Payload<E>`, `check`, `Ref`, `View<'a>`, `Encoded`, `EncodeError`, `VerifyError`, `Malformed`, `Violation`, `Rule`, `TranscodeError`, `transcode`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| `sample`      | `Timestamp`, `Duration`, `Envelope`, `Provenance`, `Cause`, `Detection`, `Freshness`, `Sample`, `Occurrence`, `EventSeqTracker`, `Continuity`, `TrackerFull`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| `contract`    | `Ordinal`, `InterfaceNo`, `CatalogHash`, `InterfaceHash`, `CatalogRef`, `Kind`, `Interface`, `NestedInstance`, `NestedMember`, `Instance`, `Interaction`, `Signal`, `Event`, `Command`, `Query`, `Fixed`, `Member`, `Timing`, `TimingMode`, `Tolerance`, `ToleranceError`, `PayloadInfo`, `Sizes<E>`, `reservation`, `table_budget`; `SIGNAL_EVENT_CEILING`, `CALL_CEILING`, `FIXED_CEILING` and `default_ceiling`, the default ceilings of the catalog rule                                                                                                                                                                                          |
| `port`        | `Attached`, `Encoded`, `Clock`, `Check`, `SignalReader`, `SignalWriter`, `EventSource`, `EventSink`, `EventRaiseAt`, `Caller`, `Handler`, `FixedReader`, `ScannableSignals`, `CoherentSignals`, `SignalWake`, `RawSample`, `RawOccurrence`, `Claim`, `ClaimId`, `ClaimForget`, `Correlation`, `Watermark`, `Changed`, `Borrowed`, `ScopedPort`, `Side`, the port errors                                                                                                                                                                                                                                                                               |
| `correlate`   | since the call-table move: `Table`, `Settled`, `Forgotten`, `Waiters`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| `error`       | `Contract`, `Transport`, `CallError`, `ClientError`, `ProviderError`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| `face`        | since 2026-09-28 (driftsys/ridl#580): `Bind`, `Events`, `Publish`, `Face`, `ProviderFace`, `ConsumerFace`; `Timeout` under the `std` feature — the traits a generated face implements; `Source`, `ByteSource`, `Consumer`, `ByteConsumer` and `Interrupted`, the stream traits and interruption an application supplies — the section "The face traits" below                                                                                                                                                                                                                                                                                         |
| `trace`       | `TraceContext`, the optional trace context a call or an event carries across a port (ADR-0021 decision 21); under the `std` feature, `Propagation`, `AlreadySet`, `set_propagation` and `propagation`, the application's hook (decision 22)                                                                                                                                                                                                                                                                                                                                                                                                           |
| `attach`      | `Role`, `InterfaceUse` with `InterfaceUse::of` and `InterfaceUse::instance`, `CatalogUse` with `CatalogUse::new`, the `Component` trait with its `CATALOGS` constant and its provided methods `provide`, `require`, `producer_port` and `consumer_port`, the `PortSource` trait, and the marker traits `Provides` and `Requires`: the table of the interfaces a component of a system provides and requires, which a runtime client reads before it connects, and the binds that give a component typed faces over the ports of a `PortSource`. The structs are `#[non_exhaustive]` with `const` constructors, because a generated crate builds them. |
| `flatbuffers` | under the feature of the same name, since 2026-09-20: `Builder`, `Pos`, `Field`, `TableField`, `Vector`, the `read_*` scalar reads, `root`, `follow`, `field`, `string`, `vector`; `Builder::push_offset_vector` joined them with the Rust codec emitter                                                                                                                                                                                                                                                                                                                                                                                              |
| `proto3`      | under the feature of the same name, since 2026-10-20: `WireType`, `Value`, `Field`, `Reader`, `Writer`, `Verified`, `varint_len`, `tag_len`, the zigzag functions, `check_capacity`, `read_varint`, `narrow_u32`, `narrow_i32`, `unzigzag32_checked`, `utf8`                                                                                                                                                                                                                                                                                                                                                                                          |
| `podbuf`      | under the feature of the same name: `PREAMBLE_SIZE`, `Preamble`, `Region`, `Desc`, `ArrayDesc`, `tail_range`, `text`, `has_nul`, `scalar_count`, `Writer`, `Aligned`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| `task`        | under the `std` feature, since 2026-09-25: `block_on`, `noop_waker`; `flag_waker` and `WakeFlag` since 2026-09-28 (driftsys/ridl#568)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |

Generated code names every item by its full path and imports none, because
several names here — `Duration`, `Handler`, `Kind` — are also names in `core` or
in application code. A type with more than one codec qualifies its constant too:
`<T as Payload<E>>::MAX_SIZE`, because `Self::MAX_SIZE` is ambiguous once a type
implements `Payload` for two encodings.

## The face traits

`face` holds the traits that a generated face implements to carry its fixed
methods (ADR-0021 decision 19; ADR-0023 decision 7), and the stream traits and
`Interrupted` that an application implements or supplies. Generated code
implements items of other modules too, such as `attach::Component`, and
`attach::Provides` and `attach::Requires` on a component's marker type. Every
generated face implements `Face`, which names the interface of the face, and
`ProviderFace` (a `Publisher`) or `ConsumerFace` (a `Client`), which name its
side. A generated `Client` or `Publisher` has member methods, one per signal,
event, command and query, named after the member, and fixed methods the emitter
owns. Rust gives one type one inherent namespace, so a member whose snake case
was `new`, `commit` or `next_event` could not sit beside a fixed inherent method
of that name (rustc E0592). The fixed methods are therefore methods of these
traits, and the member methods stay inherent, and the trait method stays
reachable through the trait's path. A dot call follows Rust's method probe — the
receiver by value, then by `&`, then by `&mut`, an inherent method before a
trait method at each step — so the member keeps the dot call for every fixed and
derived method but `with_timeout`, whose trait method takes `self` by value and
is found at the first step: beside a member named `withTimeout`,
`client.with_timeout(x)` on a blocking client held by value is the trait method,
and the member is reached through the inherent path
`blocking::Client::with_timeout(&mut client, x)`.

```rust,ignore
pub trait Bind { type Port; fn new(port: Self::Port) -> Self; }
pub trait Events { type Next<'a> where Self: 'a; fn next_event(&mut self) -> Self::Next<'_>; }
#[cfg(feature = "std")]
pub trait Timeout: Sized {
    fn with_timeout(self, timeout: core::time::Duration) -> Self;
    fn set_timeout(&mut self, timeout: Option<core::time::Duration>);
}
pub trait Publish { fn commit(&mut self); }
pub trait Face { type Interface: Interface; }
pub trait ProviderFace: Face {}
pub trait ConsumerFace: Face {}
```

`Bind` is implemented by the async `Client<P>`, `blocking::Client<P>` and
`Publisher<W>`, with `Port` the port type the face is generic over; `Events` by
both clients of an interface that declares an event, with `Next<'a>` the async
client's event future and the blocking client's owned
`Result<Option<Event>, ReadError>` — one trait serves both because the
associated type is generic over the borrow, and it gives `next_event` a
namespace and nothing more, since `Next` carries no bound; `Timeout` by
`blocking::Client<P>` alone, which is why it is under `std` although
`core::time::Duration` would let it compile without; `Publish` by `Publisher<W>`
of an interface that declares a signal; `Face` by every generated face, as a
trait with no method that names the interface of the face; `ProviderFace` by
`Publisher<W>` and `ConsumerFace` by `Client<P>` and `blocking::Client<P>`, as
traits with no method that name the side of the face. The two derived methods a
face adds beside a member, `subscribe_<event>` and `invalidate_<signal>`, are
methods of two traits the emitter generates inside each interface module,
`Subscribe` and `Invalidate`, and each interface module carries a `prelude` that
re-exports the traits here its types implement by name, except `Face`,
`ProviderFace` and `ConsumerFace`, and its own two as `_`; a consumer writes
`use <crate>::<iface>::prelude::*;` for each interface whose face it uses, and
rustc reports a prelude as an unused import when the other imported preludes
already bring every item it would add. No runtime implements anything here, so
`ridl-rt-conformance` does not test it; the generated face's own tests do
(`crates/ridl-backend-rust/tests/face_compile.rs` and `face_generation.rs`).

`Source`, `ByteSource`, `Consumer` and `ByteConsumer` are the traits of the
module an application implements. A `Provider` method for a query whose reply is
a stream of named elements returns a `Source` of those elements, and the
generated `serve` drives it over the `StreamHandler` port, one element per poll:

```rust,ignore
pub trait Source {
    type Item;
    fn poll_next(&mut self, cx: &mut Context<'_>) -> Poll<Option<Result<Self::Item, Interrupted>>>;
}
pub trait ByteSource {
    fn poll_read(&mut self, cx: &mut Context<'_>, buf: &mut [u8]) -> Poll<Result<usize, Interrupted>>;
}
pub trait Consumer {
    type Item;
    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<()>;
    fn accept(&mut self, item: Self::Item);
    fn end(&mut self);
    fn failed(&mut self, e: CallError);
}
pub trait ByteConsumer {
    fn poll_write(&mut self, cx: &mut Context<'_>, buf: &[u8]) -> Poll<usize>;
    fn end(&mut self);
    fn failed(&mut self, e: CallError);
}
pub struct Interrupted;
```

`ByteSource` produces bytes or text into a nonempty buffer supplied by the
driver; `Ready(Ok(0))` ends the stream and `Err(Interrupted)` interrupts it.
`Consumer` takes one checked element after `poll_ready` answers `Ready(())`.
`ByteConsumer` takes a prefix of the bytes offered, at least one when the buffer
is nonempty, and the driver offers the remainder before the next chunk. A
pending poll takes nothing and stores the waker to wake when progress is
possible. The generated `serve` notifies a consumer with `end` when the producer
ends, or `failed` when the stream fails, including an interruption or a refusal
by its own checks. No method is called after either notification. These traits
use only `core` and are object safe. The generated face drives `ByteSource` for
byte and text reply streams, and feeds `Consumer` and `ByteConsumer` for named,
byte and text parameter streams. Commands with one stream parameter and queries
with one stream parameter and a plain or named-element streamed reply run over
`ridl-loopback`. Calls with two or more stream parameters remain outside the
face (driftsys/ridl#1224). The WebSocket server's upload support is recorded in
[D-30](ridl-transport-ws.md); the TypeScript upload methods and their limits are
recorded in [D-23](ridl-transport-ws-ts.md).

`Ready(Some(Ok(item)))` is the next element, `Ready(None)` the end,
`Ready(Some(Err(Interrupted)))` stops the stream before its end, which the
caller reads as `Transport::Interrupted`, and `Pending` stores the waker. The
pull shape keeps a provider method synchronous on a target without `std`: the
task that polls `serve` is the one that waits when the stream's window is full.

## Identity

```rust
pub struct Ordinal(pub u32);          // a member's position in the interface body, from 1 (ridl §11)
pub struct InterfaceNo(pub u32);      // an interface's number in its catalog: frozen, or provisional
pub struct CatalogHash(pub [u8; 32]); // SHA-256 over the catalog's interfaces, their numbers, and the types they reach
pub struct InterfaceHash(pub [u8; 32]);
pub struct CatalogRef { pub name: &'static str, pub hash: CatalogHash }
#[repr(u8)] pub enum Kind { Signal = 1, Event = 2, Command = 3, Query = 4, Fixed = 5 }
```

Neither `Ordinal` nor `InterfaceNo` is ever 0. `CatalogRef` equality compares
the name and the hash together, because two packages with identical contents
could share a hash. An interface number is scoped by its catalog rather than by
a service — there is no `ServiceId` and no catalog slot type — and a provisional
number is marked on the interface's descriptor (`Interface::PROVISIONAL`), not
folded into the type. The widths, the rename from the note's `InterfaceId`, and
why the number is catalog-scoped are
[ADR-0021](../decisions/ADR-0021-ridl-rt-0.1-api-and-release.md) decisions 1
and 2.

## A port is bound to one catalog

```rust
pub trait Attached { fn catalog(&self) -> &CatalogRef; }
```

Every interaction port carries `Attached` as a supertrait. Port methods keep
addressing an interaction by `InterfaceNo` and `Ordinal`, both scoped by the
port's catalog: a generated client compares `port.catalog()` against its
interface's `CATALOG` once, when the client is built, rather than checking a
full `(catalog, interface, ordinal)` key on every call. A provider that spans
two catalogs holds one port set per catalog and commits each; nothing atomic is
lost, because generation is already per interface. The rejected alternatives are
in ADR-0021 decision 3.

`Component::require` and `Component::consumer_port` ask for
`PortSource::consumer_for::<I>()`. Its default calls `consumer(I::CATALOG)`. An
override can inspect `I::HASH`, which `InterfaceUse::of` also copies. The outer
hash covers nested instances, so `InterfaceUse::instance` sets `hash` to `None`.
Older generated interfaces inherit `None`. The loopback node uses the
[interface acceptance rule](../../crates/ridl-descriptor/src/acceptance.rs) for
typed producer and consumer requests. The WebSocket transport still checks the
whole catalog.

After accepting an interface, a runtime can give
`port::ScopedPort::new::<I>(handle, side)` a dedicated handle. The wrapper
reports `I::CATALOG` for the binding check. It accepts numbers from `I::NUMBER`
and `I::NESTED`, including in wake interests. A scan with any other number
leaves all marks unchanged. The consumer side reads signals and fixed values,
subscribes to events and makes calls. The provider side publishes signals,
raises events and handles calls. Both sides preserve the encoding, clock and
wake operations.

Commit, and every operation by correlation or claim ID, such as a reply, a
settlement or `forget`, check only the side. They carry no interface number, so
the runtime must isolate staged writes and call state on the handle.

The wrapper skips an event of another interface, and settles a claim of another
interface with `Contract::UnknownInteraction` before it reads the next one, so a
foreign entry does not end the generated `serve`. These settlements do not count
against the claim budget of `serve`. If such a settlement fails with an error
other than `UnknownClaim`, the wrapper reports `ReadError::Detached`. `Short`
and `ShortClaim` carry no interface number and are forwarded unchanged: a
foreign entry that is longer than the buffer stays first in the queue, and the
generated `serve` settles such a claim `Transport::Corrupt`. To exclude foreign
entries, the runtime gives the wrapper a handle that has served and subscribed
to nothing, and a provider calls `Handler::serve` before it reads a claim, as
the generated `serve` does.

## The interaction descriptors

A descriptor is a zero-sized marker type with constants — the per-member form of
the ordinal table ADR-0013 decision 3 requires, extended with the interface
number and the catalog hash:

```rust
pub trait Interface {
    const HASH: Option<InterfaceHash> = None;
    const CATALOG: &'static CatalogRef;
    const NUMBER: InterfaceNo;
    const PROVISIONAL: bool;
    const NAME: &'static str;
    const MEMBERS: &'static [Member]; // ordinal order; a reserved ordinal has no row
    const NESTED: &'static [NestedInstance] = &[]; // the instances of nested members, in catalog row order
}
#[non_exhaustive]
pub struct NestedInstance { pub number: InterfaceNo, pub name: &'static str, pub members: &'static [Member] }
impl NestedInstance { pub const fn new(number: InterfaceNo, name: &'static str, members: &'static [Member]) -> Self; }
pub trait NestedMember { type Outer: Interface; type Iface: Interface; const INSTANCES: &'static [InterfaceNo]; }
pub struct Instance<N: NestedMember> { /* private */ }
impl<N: NestedMember> Instance<N> {
    pub const fn new(index: usize) -> Option<Self>;
    pub const fn number(self) -> InterfaceNo;
}
pub trait Interaction { type Iface: Interface; const MEMBER: &'static Member; const ROW: usize; }
pub trait Signal:  Interaction { type Payload; fn init() -> Self::Payload; }
pub trait Event:   Interaction { type Payload; }
pub trait Fixed:   Interaction { type Payload; }
pub trait Command: Interaction { type Args; fn require(args: &Self::Args) -> Result<(), ()>; }
pub trait Query: Interaction {
    type Args;
    type Reply;
    fn require(args: &Self::Args) -> Result<(), ()>;
    fn ensure(args: &Self::Args, reply: &Self::Reply) -> Result<(), ()>;
}

pub struct Member {
    pub ordinal: Ordinal,
    pub kind: Kind,
    pub name: &'static str,
    pub timing: Option<Timing>,           // None: no Timing in the IR (a bare call, a fixed)
    pub payloads: &'static [PayloadInfo], // one per payload; two for a query (request, then reply); a fixed has one, and both its size-table row and its model reservation are 0
    pub streams: &'static [StreamInfo],   // one per stream, in ascending `no`; empty for a member with no stream
}
pub enum TimingMode { StrictPeriodic, Range }
pub struct Timing { pub mode: TimingMode, pub min: Option<Duration>, pub max: Option<Duration> }
pub struct PayloadInfo { pub type_name: &'static str }
pub struct StreamNo(pub u8);                 // 0 is the reply stream (`port::REPLY_STREAM`); k from 1 is the k-th stream parameter
#[non_exhaustive] pub enum StreamForm { Elements, Bytes, Text }
pub struct StreamInfo { pub no: StreamNo, pub form: StreamForm, pub element: &'static str } // element: the canonical element type name; "" under Bytes and Text
```

`min` and `max` are each independently optional, because the IR leaves a
half-open side unset (`@[..500ms]` gives only a `max`, `@[20ms..]` only a
`min`); a strict period (`@Xms`) is its own `TimingMode` because both bounds
then hold the same value. `max` is a signal's staleness bound, an event's time
to live, and a call's response bound, depending on the member's `kind`; under a
strict period a signal's staleness bound is twice `max`. That is the bound of
the contract; [the consumer tolerance](#the-consumer-tolerance) adds to it.
`Member`, `PayloadInfo` and `StreamInfo` are not `#[non_exhaustive]`, because
generated code in another crate builds all three as struct literals — which is
why a field added to any of them is a breaking change (ADR-0021 decision 10).
`StreamForm` is `#[non_exhaustive]`, because generated code only constructs it
and never matches it, so a form added later is not a breaking change. `Command`
and `Query` return `Result<(), ()>` from `require`/`ensure`: the value is
decided in ADR-0021 decision 4.

**The default ceilings are values of the catalog rule, not a guard of a codec.**
`SIGNAL_EVENT_CEILING` (3,840 bytes), `CALL_CEILING` (16,128 bytes) and
`FIXED_CEILING` (65,280 bytes) are the default ceiling of each kind
([ADR-0030](../decisions/ADR-0030-transfer-and-bound-limits.md) decision 16),
and `default_ceiling(kind)` is a `const fn` over them. A transport reads them to
resolve the limit of a member whose descriptor row carries none; a runtime with
no descriptor, such as `ridl-loopback`, applies them to every member it is not
given a limit for. `ridl_core::limits` holds the same three values for the
checker, and `crates/ridl-backend-rust/tests/limits_parity.rs` keeps the two
equal. No `encode` or `verify` compares a length with them: the crate has no
`PAYLOAD_CEILING` and no `EncodeError::TooLarge` (ADR-0030 decision 4).

**A payload's size in an encoding is not in `PayloadInfo`**: it is the member's
row of the interface's size table (`Sizes<E>`, "The helpers over the envelope
and the descriptors" below), which derives from `<T as Payload<E>>::MAX_SIZE`.
Until 2026-10-10 `PayloadInfo` carried an `EncodedSizes` row, one `Option<u32>`
per core encoding, which the Rust backend filled in its `flatbuffers` column
only, so a reservation in any other encoding was a run-time `Unsized`. The table
replaced the row so that an encoding the package does not carry is a compile
error instead. A consumer that needs to know which encodings a payload has asks
the catalog descriptor. The Rust backend emits a `Sizes<Podbuf>` table for a
package whose `encodings` list names `podbuf`.

Not carried by a descriptor: the toolchain version (not identity), retired
interfaces and reserved ordinals (a runtime answers
`Contract::UnknownInteraction` for either), and `default_applied` (no runtime
behaviour depends on it).

**A nested member's instances are listed in `NESTED`.** Each instance of a
nested member ([ADR-0038](../decisions/ADR-0038-nested-members-rust-face.md))
has its own interface number, and its members are the nested interface's
`MEMBERS`, so a port reaches a member of an instance by the instance number and
the member's ordinal. `NestedInstance.name` is the instance's catalog row name,
and the generated `impl Interface` of an outer interface lists its instances in
the (number, name) order of the catalog rows. The constant has a default, so it
was added without a break (ADR-0021 decision 24). `contract::NestedMember`
describes one nested member: `Outer` is the interface that declares it, `Iface`
the interface it nests, and `INSTANCES` the interface numbers of its instances
in index order, which are not necessarily contiguous or ordered.
`contract::Instance<N>` is the typed handle of one of them:
`Instance::new(index)` is a `const fn` that returns `None` for an index of
`INSTANCES.len()` or more, and `number` returns the interface number. A value
always holds a number from `N::INSTANCES`, and the type is `Clone`, `Copy` and
`Debug` for every `N`. Generated code implements `NestedMember` once for each
nested member, on a marker type named by the interface name and the member name
(`ScreenSlots` for `slots` of `Screen`).
`attach::InterfaceUse::instance::<I>(instance, role)` builds the attach table
row of one instance, with the catalog of `I`, and the generated attach table
holds one such row per instance beside the row of the outer interface. An outer
interface's `MAX_BUFFER_SIZE` is the largest of its own call payloads and of
each nested interface's `MAX_BUFFER_SIZE`, and its `EVENT_SOURCE_BUFFER_SIZE`
the largest of its own event payloads and of each nested interface's
`EVENT_SOURCE_BUFFER_SIZE`, because the outer face reads an instance's claim and
occurrence into its own buffer.

## Time and the envelope

```rust
pub struct Timestamp(pub i64);  // microseconds since the PTP epoch, TAI (ridl §3.1)
pub struct Duration(pub i64);   // microseconds
pub struct Envelope { pub stamp: Timestamp, pub seq: u64 }

impl Duration {
    pub const fn to_core(self) -> Option<core::time::Duration>;  // None when negative
}
```

`Envelope` carries exactly the sender's timestamp and sequence number, stamped
once at origin and never changed by a relay. Before a signal's first publication
its envelope reads `seq` 0, stamped when the channel was created. On a call,
`seq` is unique per caller, not per channel — how a runtime keys duplicate
suppression from that fact, and the driftsys/ridl#308 disposition behind it, is
ADR-0021 decision 5.

## Provenance, freshness, the sample and the occurrence

```rust
pub enum Provenance { Init, Live, Invalid(Cause) }
pub enum Cause      { Declared, Detected(Detection) }
pub enum Detection  { InvalidValue(Violation), Corrupt }
pub enum Freshness  { Fresh, Stale { by: Duration }, Unbounded }

pub struct Sample<T> {
    pub value: T,
    pub provenance: Provenance,
    pub freshness: Freshness,
    pub envelope: Envelope,
}
impl<T> Sample<T> {
    /// `true` when the provenance is `Live` and the freshness is not `Stale`.
    pub fn usable(&self) -> bool;
}

pub struct Occurrence<T> { pub payload: Result<T, Detection>, pub envelope: Envelope }
```

A sample's `value` is never absent: the init value under `Init`, and the last
good value (or the init value, absent one) under `Invalid`. `Cause` lives inside
`Provenance::Invalid` rather than as a separate optional field, so an invalid
sample with no cause, or a live one with a cause, cannot be built.
`Detection::InvalidValue` is a consumer-side binding's detection of a typl
constraint violation (ridl §10.2); `Detection::Corrupt` is a serialization
failure (§10.3). There is no `Implausible` variant: ridl §3.3 states that
failure to correspond is not invalidity, so `SignalWriter::invalidate` takes no
cause: an invalidation the provider declares arrives as `Cause::Declared`, and
`Cause::Detected` is what the consumer's own binding reports, when its check
finds the payload invalid. `Freshness::Unbounded` is the freshness of a member
whose timing carries no `max` (`@[1s..]` is legal and receives no default upper
bound); a signal with no `@` annotation at all is not unbounded, because it
receives the default range.

`Occurrence<T>` is what a consumer receives from an event: `EventSource::next`
(below) stays unvalidated and returns bytes, and the generated binding runs the
check, so `payload` is `Err(Detection)` when the check fails rather than the
occurrence being silently dropped. The driftsys/ridl#309 disposition behind this
is ADR-0021 decision 6.

## The helpers over the envelope and the descriptors

Four computations every runtime needs are defined once here, so that two
runtimes compute them the same way. Each is `no_std`, allocates nothing and sits
behind no cargo feature. They live beside the types they read — the envelope
helpers in `sample`, the descriptor helpers in `contract` — rather than in a new
module; the one module added after them, `correlate`, holds storage rather than
a computation over an existing type. `sample` now imports `InterfaceNo`,
`Ordinal` and `Timing` from `contract`, which already imported `Duration` from
`sample`, so the two modules depend on each other; Rust accepts a dependency
cycle between modules of one crate. `contract` also imports `Encoding` from
`encoding`, which imports nothing from `contract`.

```rust
impl Freshness {
    pub fn of(envelope: &Envelope, now: Timestamp, timing: Option<Timing>) -> Freshness;
    pub const fn of_with(
        envelope: &Envelope, now: Timestamp, timing: Option<Timing>, tolerance: &Tolerance,
    ) -> Freshness;
}

pub struct EventSeqTracker<const N: usize> { /* private fields */ }
impl<const N: usize> EventSeqTracker<N> {
    pub const fn new() -> Self;
    pub fn observe(&mut self, interface: InterfaceNo, ordinal: Ordinal, seq: u64)
        -> Result<Continuity, TrackerFull>;
    pub fn forget(&mut self, interface: InterfaceNo, ordinal: Ordinal);
}
impl<const N: usize> Default for EventSeqTracker<N>;
pub enum Continuity { First, Next, Lost { count: u64 }, NotNewer { last: u64 } }
pub struct TrackerFull;

impl Member {
    pub fn call_deadline(&self) -> Option<Duration>;
    pub const fn rate_floor(&self) -> Option<Duration>;
    pub const fn staleness_bound(&self) -> Option<Duration>;
    pub const fn staleness_bound_with(&self, tolerance: &Tolerance) -> Option<Duration>;
}
impl Timing {
    pub const fn rate_floor(&self) -> Option<Duration>;       // min
    pub const fn staleness_bound(&self) -> Option<Duration>;  // max, or 2 x period
    pub const fn staleness_bound_with(&self, tolerance: &Tolerance) -> Option<Duration>;
}

pub trait Sizes<E: Encoding>: Interface {
    const RESERVATIONS: &'static [u64];           // one row per member of MEMBERS, in order
    const MAX_BUFFER_SIZE: usize;                 // the largest call payload
    const EVENT_SOURCE_BUFFER_SIZE: usize;        // the largest event payload
    type ClaimBuffer: AsRef<[u8]> + AsMut<[u8]> + Copy;   // [u8; Self::MAX_BUFFER_SIZE]
    type EventBuffer: AsRef<[u8]> + AsMut<[u8]> + Copy;   // [u8; Self::EVENT_SOURCE_BUFFER_SIZE]
    const CLAIM_BUFFER: Self::ClaimBuffer;        // zeroed
    const EVENT_BUFFER: Self::EventBuffer;        // zeroed
}
pub const fn reservation<X: Interaction, E: Encoding>() -> u64 where X::Iface: Sizes<E>;
pub const fn table_budget<I: Sizes<E>, E: Encoding>() -> u64;
```

- **Freshness** (ridl §4, §9;
  [frame specification](../specification/frame-specification.md) §8): with
  `stamp` the envelope's timestamp and `bound` the staleness bound, `Fresh`
  while `now − stamp ≤ bound`, `Stale { by: now − stamp − bound }` past it,
  `Unbounded` when the member has no timing or its timing has no `max`. For
  `Freshness::of` the bound is `max`; under a strict period it is twice the
  period. `Freshness::of_with` adds a tolerance to it (see
  [the consumer tolerance](#the-consumer-tolerance)). The function takes the
  envelope rather than its timestamp, so a call site cannot transpose the stamp
  and `now`. A stamp later than `now` is `Fresh`, which follows from the
  formula; the age subtraction `now − stamp` saturates.
- **Event loss** (ridl §3.1; frame specification §5.2, §7): the tracker holds
  the last accepted `seq` per channel, keyed on `(InterfaceNo, Ordinal)`,
  because the counter is per channel and per provider instance — a per-interface
  tracker would report a loss whenever two channels interleave. One tracker
  serves one session. The first occurrence of a channel reports no loss, because
  a consumer receives only occurrences raised after its subscription (frame
  specification §6.2); a gap reports `Lost` with its width; a `seq` not greater
  than the last reports `NotNewer` and leaves the last in place. The caller
  supplies `N` slots; a channel with no free slot is refused with `TrackerFull`,
  and `forget` frees one.
- **The call deadline** (ridl §9.3): the `max` of the member's timing, `None`
  when the timing or its `max` is absent. It takes no position on what a caller
  does with `None`.
- **The rate floor and the staleness bound** (ridl §9): the `min` and the `max`
  of the member's timing (under a strict period, the staleness bound is twice
  the period), named for their meaning on a signal, so that a producer that runs
  its own debounce or refresh timer reads them without the descriptor path. Each
  is `None` when the timing or that bound is absent, and each is a `const fn`,
  so a bound can be read into a `const` item. Like `call_deadline`, they read
  the field whatever the member's kind.
- **The consumer tolerance** is described in
  [its own section](#the-consumer-tolerance).
- **The size table and the in-flight budget**: no specification defines the
  budget. `Sizes<E>` is the size table of one interface in one encoding, which
  generated code implements once per interface per codec the package carries.
  Every item is a const expression over `<T as Payload<E>>::MAX_SIZE`, never a
  number, so a table cannot drift from its codec; an encoding the package does
  not carry has no table, so naming it is a compile error at the call site
  (`Cabin: Sizes<Podbuf>` is not satisfied, because the package does not list
  `podbuf`), not a run-time error. `RESERVATIONS` is one row per member of
  `Interface::MEMBERS`, in order: the sum, as a `u64`, of `MAX_SIZE` over the
  member's payloads — the request then the reply for a query, `0` for a fixed,
  which is never in flight, and no reply term for a query whose reply is a
  stream, whose chunks the call table does not hold. The codegen model's
  `Interaction.reservation` and `Interface.table_budget` count a fixed member as
  `0` and a streamed reply as nothing for the same reasons, so the model's
  numbers and this table's agree for every interface. `Interaction::ROW` is the
  index of the descriptor's `MEMBER` in `MEMBERS`, which is its row in every
  table of the interface, so `reservation::<X, E>()` reads an interaction's row
  without a scan, and `table_budget::<I, E>()` sums the rows, saturating; both
  are `const fn`, so a runtime whose set of interfaces is known statically sums
  `table_budget::<I, E>()` terms in a `const` and sizes a `static` table from it
  at compile time, with no allocator. A runtime driven by data instead takes
  `<I as Sizes<E>>::RESERVATIONS` — a `&'static [u64]` parallel to `I::MEMBERS`
  — at the one point where the interface type is known, for example
  `runtime.register(Cabin::MEMBERS, <Cabin as Sizes<FlatBuffers>>::RESERVATIONS)`,
  and reaches a row by the member's position from then on. The two buffer types
  are interface-wide because a face fills them before it knows the payload type:
  a server reads a claim into `ClaimBuffer` and then matches the ordinal, and
  `EventSource::next` fills `EventBuffer` and reports the ordinal afterwards;
  each is an associated type because a generic array length is not expressible
  on stable Rust. The Rust backend emits `Sizes<E>` for every interface whose
  descriptors it emits and every encoding the package carries; the two sizes are
  reached only as `<I as Sizes<E>>::MAX_BUFFER_SIZE` and
  `<I as Sizes<E>>::EVENT_SOURCE_BUFFER_SIZE`, the descriptor has no inherent
  constant of either name. `Continuity` is exhaustive, like `Freshness`: it is
  not an error enum, so ADR-0021 decision 9 does not cover it, and a caller is
  meant to handle every case it names. `TrackerFull` is a unit struct with no
  `#[non_exhaustive]`, like the encoding markers, because a caller compares it
  as a value; under ADR-0021 decision 10 a field added to it is a breaking
  change.

These public items are recorded in ADR-0021 decision 17, its 2026-09-26
amendment. That amendment also recorded `Encoding::max_size`,
`Member::reservation`, `table_budget` over `&[Member]` and `Unsized`, which the
size table replaced on 2026-10-10.

## The consumer tolerance

The bound of the contract is `max`, or twice the period under a strict period
(ridl §9.2). A consumer that applies it exactly reports a value `Stale` at the
first microsecond past it, with no room for the scheduling error of the
producer's timer or the delay of the transport. `contract::Tolerance` is what a
consumer adds. It is a plain `Copy` value with no allocation, so it is `no_std`.

```rust
pub struct Tolerance { /* private */ }
impl Tolerance {
    pub const DEFAULT: Tolerance;   // ratio 0.10, floor 10 ms, factor 2
    pub const EXACT: Tolerance;     // ratio 0, floor 0, factor 2
    pub fn allowance_ratio(self, ratio: f32) -> Result<Self, ToleranceError>;
    pub fn allowance_floor(self, floor: Duration) -> Result<Self, ToleranceError>;
    pub fn periodic_factor(self, factor: f32) -> Result<Self, ToleranceError>;
}
#[non_exhaustive]
pub enum ToleranceError { NegativeRatio, NegativeFloor, FactorBelowOne, NotFinite }
```

With `max` the declared upper bound (the period under a strict period):

    allowance = max(allowance_ratio × max, allowance_floor)

| Timing               | Bound of the contract | Bound with a tolerance   |
| -------------------- | --------------------- | ------------------------ |
| `@[min..max]`        | `max`                 | `max + allowance`        |
| strict `@X`          | `2 × X`               | `factor × X + allowance` |
| no `max` (`@[1s..]`) | none                  | none (`Unbounded`)       |

With `Tolerance::DEFAULT`:

| Timing          | Bound of the contract | Bound with the default |
| --------------- | --------------------- | ---------------------- |
| `@[10ms..50ms]` | 50 ms                 | 60 ms                  |
| `@[100ms..1s]`  | 1 s                   | 1.1 s                  |
| strict `@10ms`  | 20 ms                 | 30 ms                  |
| strict `@1s`    | 2 s                   | 2.1 s                  |

- **The two defaults.** The ratio and the floor equal the default `margin_ratio`
  and `margin_floor` of the producer in `ridl-rt-timed`: the producer sends 10 %
  early and the consumer waits 10 % late. The floor is not capped at `max / 2`,
  as the producer's is, because that cap keeps a refresh period above zero and a
  bound has no such limit. Delay and scheduling error do not grow with the
  bound, so the floor is what covers them for a short bound.
- **The factor.** A factor below 1 is refused, because a healthy periodic signal
  would then be stale before each sample. A negative ratio, a negative floor and
  a value that is not finite are refused too. A setter refuses an invalid value
  when it is set and does not adjust it, with one exception: a ratio or a factor
  above 4 294 967.295 is stored as that limit.
- **Rounding.** The ratio and the factor are stored in thousandths and the floor
  in microseconds, so the type is `Eq` and the arithmetic is exact. A setter
  rounds the ratio and the factor to the nearest thousandth, and the check uses
  the rounded factor: 0.9996 becomes 1.000 and is accepted, 0.9994 becomes 0.999
  and is refused. The product of the ratio and `max`, and the product of the
  factor and the period, are truncated to a whole microsecond. `f32::round` is
  not in `core` at the crate's `rust-version`, so a setter rounds with a
  multiplication, an added 0.5 and a cast. Every operation saturates at the ends
  of the `i64` range; none panics.
- **Exact functions.** `Timing::staleness_bound`, `Member::staleness_bound` and
  `Freshness::of` keep their results: they return the bound of the contract
  alone, which the `_with` functions return for `Tolerance::EXACT`. The `_with`
  functions are `const fn`. A runtime outside this repository keeps the exact
  rule until it takes a `Tolerance` in its own configuration and calls
  `Freshness::of_with`.
- **Where it applies.** The tolerance is the consumer's own verdict. It does not
  change `min`, `max` or what a producer must do, and it does not change the
  time to live of an event. The runtimes of this repository hold a default
  tolerance and an override for one signal:
  [`ridl-loopback`](ridl-loopback.md#the-tolerance-of-a-read) for the freshness
  of a read, [`ridl-rt-timed`](../book/generated-code.md#choosing-the-slack) for
  the consumer stream, and [`ridl-transport-ws`](ridl-transport-ws.md) for the
  signals it provides.

## The payload encodings and the proof type

```rust
mod sealed { pub trait Sealed {} }
pub trait Encoding: sealed::Sealed + 'static {
    const NAME: &'static str;
}
pub struct FlatBuffers; // NAME = "flatbuffers"
pub struct Proto3;      // NAME = "proto3"
pub struct Podbuf;        // NAME = "podbuf"

pub trait Payload<E: Encoding>: Sized {
    const MAX_SIZE: usize;
    type Buffer: AsRef<[u8]> + AsMut<[u8]> + Copy; // [u8; MAX_SIZE], as a type so generic code can hold one
    const BUFFER: Self::Buffer;                    // zeroed
    type View<'a>; // what a successful check leaves behind: bytes, an accessor, or a parsed value
    fn encode<'o>(&self, out: &'o mut [u8]) -> Result<Encoded<'o, Self::View<'o>>, EncodeError>;
    fn verify(buf: &[u8]) -> Result<Self::View<'_>, VerifyError>;
    fn decode(r: Ref<'_, Self, E>) -> Self;
}

pub struct Encoded<'a, V> { pub bytes: &'a [u8], pub view: V } // data, not a proof; bytes is a subslice of out

pub trait View<'a> { fn bytes(&self) -> &'a [u8]; } // what a generated view implements; the verified bytes it reads

pub struct Ref<'a, T: Payload<E>, E: Encoding> { /* private fields */ }
impl<'a, T: Payload<E>, E: Encoding> Ref<'a, T, E> {
    pub fn verify(buf: &'a [u8]) -> Result<Self, VerifyError>;    // calls T::verify
    pub fn encode(value: &T, out: &'a mut [u8]) -> Result<Self, EncodeError>; // calls T::encode
    pub fn bytes(&self) -> &'a [u8];
    pub fn view(&self) -> &T::View<'a>;
    pub fn into_view(self) -> T::View<'a>;
    pub fn decode(self) -> T;                                     // calls T::decode
}

#[non_exhaustive] pub enum EncodeError { Capacity { needed: usize, available: usize }, Contract(Violation), Unaligned, Layout { at: usize } }
#[non_exhaustive] pub enum VerifyError { Structure(Malformed), Contract(Violation) }
#[non_exhaustive] pub enum Malformed {
    OutOfBounds, Unaligned, MissingRequired, Utf8, Union, TooDeep, TooManyTables, TooLarge,
    Varint, WireType, Duplicate, // the proto3 codec's, since 2026-10-20
    Preamble, Stride, Terminator, KeyOrder, // the podbuf codec's
}
pub struct Violation { pub type_name: Option<&'static str>, pub rule: Rule }
#[non_exhaustive] pub enum Rule { Range, Step, Length, Pattern, Variant, Unique, Utf8 }
```

`Rule::Unique` reports duplicate map keys (typl §12.2). It was added on
2026-10-02 with driftsys/ridl#469. `Rule` remains `#[non_exhaustive]`; consumers
must retain a fallback arm when matching it. Step failures use `Rule::Step` and
NaN in a declared range uses `Rule::Range`. `Rule::Utf8` reports a text chunk of
a `<string>` stream that is not valid UTF-8 (ADR-0032 decision 12).

`Malformed::Varint`, `WireType` and `Duplicate` were added on 2026-10-20 with
the proto3 codec (ADR-0021 decision 10 as amended); they are not gated by a
feature, so a crate that matches on `Malformed` sees one enum whichever
encodings it enables, and a frame carries the stratum, not the variant. `Varint`
is a varint longer than ten bytes, with a tenth byte above 1, or wider than its
field's scalar; `WireType` is field number 0, a wire type proto3 does not have,
or a wire type the known field's type does not take; `Duplicate` is a field that
is not repeated written twice, or a union message with two arms. The rustdoc of
`Duplicate` states that refusing it deviates on purpose from protobuf's "last
one wins" and merge rules ([the proto3 codec record](proto3-codec.md)).

No codec refuses a payload for its size
([ADR-0030](../decisions/ADR-0030-transfer-and-bound-limits.md) decisions 4 and
19). `verify` applies no length check in any encoding: it reads what the
structure references and ignores the bytes past it. `encode` returns `Capacity`
only for a buffer shorter than the value, and the face's `BUFFER` is never
shorter than the value. `Malformed::TooLarge` stays in the enum, because
removing a variant would change the published API, and no generated codec
returns it. The size of a payload is refused by the transport, against the
interaction's limit from the catalog: on send, by the port, with its
`TooLarge { cap }`, `cap` being the member's limit (the section "The `error`
module and the port errors" below); on receive, by the binding's endpoint,
before `verify`, as the WebSocket provider does for a `request`
([its design record](ridl-transport-ws.md)). `BUFFER` is put on the stack by the
face for a signal, an event, a command and a query; a fixed has no face method,
so no `BUFFER` of its payload is put on the stack. A member that a
`[limits.interaction]` entry raises above 16,128 bytes pays for its own stack
buffer, up to 65,280 bytes (ADR-0030 decision 5).

`Malformed::Preamble`, `Stride`, `Terminator` and `KeyOrder` belong to the
podbuf codec and are not gated by a feature either. `Preamble` is a buffer
shorter than its 8-byte preamble or a `head_size` that is not a multiple of 8 or
reaches past the buffer; `Stride` is an array or map `elem_size` that its
element type does not allow; `Terminator` is a string without its closing NUL or
with a NUL inside; `KeyOrder` is map keys that do not strictly increase. A
string that is not UTF-8 reuses `Utf8`.

`EncodeError::Unaligned` and `EncodeError::Layout { at }` belong to the podbuf
writer. `Unaligned` is an output buffer that does not start on an 8-byte
boundary. `Layout` is a defect of the generated encoder: a head size that is not
a multiple of 8 (`at` is the size), or a store outside the written bytes (`at`
is the offset of the first one, reported by `Writer::finish`; a debug build
panics at the store). Neither is `Capacity`, because a larger buffer does not
repair them.

`Encoding` is sealed: `FlatBuffers`, `Proto3` and `Podbuf` are the only
encodings a payload type can implement, and the marker types carry no cargo
feature of their own, so a runtime can name every encoding without linking a
codec. `Ref`'s fields are private, and `Ref::verify` and `Ref::encode` are the
only functions that build one — each calls the generated `Payload::verify` or
`Payload::encode` and wraps the result — so `Payload::decode` is reachable only
with a proof that the bytes were checked or that the crate's own encoder wrote
them, and code ridl emits needs no `unsafe` to decode. `Ref::encode` delegates
constraint checks to `Payload::encode` and performs no additional verification;
the
[FlatBuffers codec record](flatbuffers-codec.md#encode-verify-decode-max_size)
describes its sender checks. The receiver checks received constraints through
`verify`. The closed encoding set and the proof-type design are ADR-0021
decision 7.

`Payload::View` carries what the check produced — the bytes, an accessor over
them, or an owned parsed value — and has no `Copy` bound, because a parsed value
holding a `String` or a `Vec` is not `Copy`; `Ref` is therefore not `Copy`
either, and `Ref::view` lends the view while `Ref::into_view` moves it out. The
trait `payload::View<'a>` is what a generated accessor view implements: its one
method, `bytes`, hands back the verified buffer, and it is a trait method rather
than an inherent one so that a field whose accessor is named `bytes` does not
meet it (ADR-0021 decision 20, driftsys/ridl#587).

### `transcode`

```rust
#[non_exhaustive] pub enum TranscodeError { Verify(VerifyError), Encode(EncodeError) }
pub fn transcode<'o, T, S, D>(bytes: &[u8], out: &'o mut [u8]) -> Result<Ref<'o, T, D>, TranscodeError>
where T: Payload<S> + Payload<D>, S: Encoding, D: Encoding;
```

`transcode` is the reference path from one payload encoding to another: it
verifies `bytes` under `S`, decodes the value, and encodes it under `D`. It uses
no heap allocation of its own. The result follows `Ref::encode`: the bytes are a
subslice of `out`, and an `out` that is too small is `EncodeError::Capacity`.
Because the input verified under `S`, an `EncodeError::Contract` from the encode
under `D` means that the two codecs disagree on a typl constraint; the function
reports it. `S` cannot be inferred, so a caller writes at least
`transcode::<_, Proto3, _>`. A generated function may call it, and a later body
may replace it with one that gives the same result.

## Features, `no_std`, `alloc` and `wasm32`

The crate root carries `#![no_std]` and `#![forbid(unsafe_code)]`, with no
`extern crate alloc`. The three features `flatbuffers`, `proto3` and `podbuf`
name the payload encodings, and the crate has no dependency in any feature
combination — decided in ADR-0021 decision 8. `just wasm-check` covers
`-p ridl-rt`, because a package's generated Rust links this crate and is
compiled to `wasm32` (ADR-0020 decisions 6 and 7).

**Since 2026-09-20 `flatbuffers` is no longer empty.** It gates the
`flatbuffers` module: the byte-order reads, the vtable walk, and the tail
builder that a generated `Payload<FlatBuffers>` implementation calls. The module
decides no layout: it is handed a slot, an offset and a table size and writes
the bytes they describe. It still takes no dependency: the FlatBuffers runtime
crate ADR-0020 decision 5 permits under this feature is not used, and since that
decision's 2026-10-03 amendment it cannot be planus: the toolchain may depend on
planus, and so may `ridl-transport-ws` under its optional `descriptor` feature,
and `ridl-rt` and every generated package must not.

**Since 2026-10-20 `proto3` is no longer empty.** It gates the `proto3` module:
the varint and zigzag encodings and their lengths, the forward `Writer`, which
fills the caller's slice from the front and records an overflow rather than
panicking, the `Reader`, which yields each field of a message and is finished
after its first error, the narrowing of a varint to the scalar its field
declares, and `Verified<'a>`, the view a generated proto3 `verify` returns,
which holds the verified bytes and has no accessors. Like `flatbuffers`, it
decides no layout: it is handed field numbers, wire types and scalars. It takes
no dependency and allocates nothing. What a generated proto3 codec does with the
module is [the proto3 codec record](proto3-codec.md).

**`podbuf`** gates the `podbuf` module: the preamble check, `Region`, a window
that reads 0 past the size the producer wrote, the two descriptor layouts, the
bounds and alignment check of a descriptor's data (`tail_range`, with checked
arithmetic), the string checks, `Writer`, which fills the caller's slice, zeroes
what the encoder does not write and reports a store outside the written bytes,
and `Aligned`, an 8-byte aligned array wrapper. It decides no layout, takes no
dependency, allocates nothing, and holds a `compile_error!` for a big-endian
target.

**Since 2026-09-25 a fourth feature, `std`, exists, off by default.** It is not
an encoding: it links the standard library and gates the `task` module, whose
two functions are
`block_on(fut, deadline: Option<Instant>) -> Option<F::Output>` — a waker that
unparks the current thread through `std::task::Wake` on an `Arc`,
`thread::park_timeout` until the deadline, one poll per wake, a spurious wake
harmless, `None` once the deadline has passed — and `noop_waker() -> Waker`,
built as `Waker::from(Arc<Noop>)` and meant to be created once per loop and
cloned. The module is for a blocking client written as `block_on` over an async
one, and for a frame loop that polls a future once per frame. It exists because
`Waker::noop()` needed Rust 1.85, above the crate's minimum of 1.83 when the
module was added, and a raw waker needs `unsafe`, which the crate forbids. It
takes no dependency and contains no `unsafe`; the `trace` module also links the
standard library under the feature, for the propagation hook of ADR-0021
decision 22; every other module stays `no_std` with the feature on; and the
feature compiles for `wasm32-unknown-unknown`, which `just wasm-check`'s
`--all-features` line requires, but `block_on` is not usable on that target:
`Instant::now()` panics there and a park does not block the thread, so a frame
loop on wasm polls with `noop_waker` and never calls `block_on`. ADR-0021
decision 8 carries the dated note.

**Since 2026-09-28 (driftsys/ridl#568) the `task` module has a third function,**
`flag_waker() -> (Waker, WakeFlag)`. The waker is `Waker::from(Arc<Flag>)` over
an `AtomicBool`; a wake of it or of a clone, by value or by reference, from any
thread, sets the flag, and `WakeFlag::take(&self) -> bool` reads and clears it.
It is for a frame loop that polls a future which does a bounded amount of work
per poll and wakes itself when work is left — the generated `Serve` takes at
most 32 claims per poll and then wakes its own waker (ADR-0023 decision 6).
Under `noop_waker` that wake is discarded, so such a loop settles at most 32
claims per frame. The pattern with `flag_waker` is: poll, then poll again while
`take` returns `true`, up to the loop's own limit of polls per frame. A wake
that arrived between frames leaves the flag set and costs one extra poll. It
adds no dependency and no `unsafe`, and is additive under ADR-0021 decision 10.
A `no_std` frame loop, where the module does not exist, writes the same small
waker over `alloc::task::Wake` on an `Arc` when it has an allocator; one without
an allocator needs a hand-written `RawWaker`, which needs `unsafe`. ADR-0021
decision 8 carries the dated note.

**A fifth feature, `debug`, exists, off by default.** It gates the debug
identities of `contract::InstanceNo`, the type of an instance number. The type
wraps an `i32` in a private field, so every value is built through
`InstanceNo::new(n)`, which returns `Some` for a positive `n` and `None` for 0
and for a negative `n`, and `get()` returns the signed number. Without the
feature, a value is always positive. With it, `InstanceNo::twin()` returns the
debug twin of a positive instance, the number `-N`, and `None` for a twin or the
listener; `is_twin()` tests for a twin; the constant `InstanceNo::LISTENER` is
`i32::MIN`, and `is_listener()` tests for it. The listener is not the twin of
any instance: `is_twin()` is false for it. Without the feature, none of
`LISTENER`, `twin`, `is_twin` and `is_listener` exists, and a doc test pins that
each fails to compile. The feature implies no other feature: it needs no
allocation, no standard library and no encoding, so a `no_std` crate can enable
it. A generated package has a `debug` feature that forwards `ridl-rt/debug` and
nothing else. What a runtime does with the twin and the listener is the
runtime's: [`ridl-loopback`](ridl-loopback.md) is the one runtime that
implements them, and
[the deployment descriptor record](deployment-descriptor.md) states the attach
rules it applies.

**The Rust codec emitter added one helper and corrected one sentence.**
`Builder::push_offset_vector` writes a vector of `uoffset_t`s naming objects
already written, which is what a vector of strings or of tables needs and what
the module's own documentation said would arrive with the emitter. The corrected
sentence is the one above: that documentation wrote that a field's offset in its
table and the table's size are the projection's facts. They are not. The
projection owns the slot ids, the union discriminant and the size bound, because
two emitters have to agree on those; a field's inline offset is observable only
by the codec, since a `.fbs` schema states none, so `ridl-backend-rust` computes
it. The bound stays sound whatever order is chosen, because it charges one
alignment event per vtable slot and one more for the table's `soffset`, which is
the worst case any order can reach.

Because the workspace resolves this crate with default features, `just test`,
`just lint` and `just wasm-check` each carry a second invocation with
`--all-features` for `-p ridl-rt`; without them the feature-gated modules are
compiled only by `just compat-check`, at the minimum rust-version and against
the packaged crate.

## The ports

A participant that holds both sides of an interface is not excluded from what it
sends ([ADR-0021](../decisions/ADR-0021-ridl-rt-0.1-api-and-release.md) decision
12, 2026-12-23 amendment). The `ridl_rt::port` module documentation states the
rule, and [Writing a port](../book/writing-a-port.md) what it asks of a runtime
author.

Every port method returns without waiting, names no payload type, and takes no
`now` — a runtime reads its own `Clock`. The stamp of `EventRaiseAt::raise_at`
is the time an occurrence was raised, which the caller gives, not `now`. A
method that names one interaction takes an `InterfaceNo` and an `Ordinal`, plus
bytes where it carries a payload.

```rust
pub trait Clock { fn now(&self) -> Timestamp; }   // one per runtime; not Attached

pub trait Encoded { type Encoding: Encoding; }    // the bytes' encoding; not a supertrait of Attached

pub type Check = fn(&[u8]) -> Result<(), Detection>;

pub trait SignalReader: Attached {
    fn check_with(&self, iface: InterfaceNo, ord: Ordinal, check: Check);
    fn read(&self, iface: InterfaceNo, ord: Ordinal, out: &mut [u8]) -> Result<RawSample, ReadError>;
    fn tolerance(&self, iface: InterfaceNo, ordinal: Ordinal) -> Tolerance { Tolerance::EXACT }
}
pub struct RawSample { pub provenance: Provenance, pub freshness: Freshness, pub envelope: Envelope, pub len: usize }

pub trait SignalWriter: Attached {
    fn set(&mut self, iface: InterfaceNo, ord: Ordinal, bytes: &[u8]) -> Result<(), WriteError>;
    fn invalidate(&mut self, iface: InterfaceNo, ord: Ordinal) -> Result<(), WriteError>; // Cause::Declared
    fn touch(&mut self, iface: InterfaceNo, ord: Ordinal) -> Result<(), WriteError>;
    fn commit(&mut self); // cannot fail
    fn commit_interface(&mut self, iface: InterfaceNo) { self.commit() } // provided
}

pub trait EventSource: Attached {
    fn subscribe(&mut self, iface: InterfaceNo, ords: &[Ordinal]) -> Result<(), SubscribeError>;
    fn unsubscribe(&mut self, iface: InterfaceNo, ords: &[Ordinal]);
    fn next(&mut self, out: &mut [u8]) -> Result<Option<RawOccurrence>, ReadError>;
}
pub struct RawOccurrence {
    pub iface: InterfaceNo, pub ord: Ordinal, pub envelope: Envelope,
    pub trace: Option<TraceContext>, pub len: usize,
}

pub trait EventSink: Attached {
    fn raise(&mut self, iface: InterfaceNo, ord: Ordinal, bytes: &[u8],
             trace: Option<TraceContext>) -> Result<(), RaiseError>;
}

// Optional: a runtime that lets a producer give the raise time.
pub trait EventRaiseAt: EventSink {
    fn raise_at(&mut self, iface: InterfaceNo, ord: Ordinal, bytes: &[u8],
                trace: Option<TraceContext>, stamp: Timestamp) -> Result<(), RaiseError>;
}

pub trait Caller: Attached {
    fn command(&mut self, iface: InterfaceNo, ord: Ordinal, args: &[u8],
               trace: Option<TraceContext>) -> Result<Correlation, SendError>;
    fn query(&mut self, iface: InterfaceNo, ord: Ordinal, args: &[u8],
             trace: Option<TraceContext>) -> Result<Correlation, SendError>;
    fn ack(&mut self, c: Correlation) -> Option<Result<(), CallError>>;
    fn reply(&mut self, c: Correlation, out: &mut [u8]) -> Result<Option<Result<usize, CallError>>, ReadError>;
    fn forget(&mut self, c: Correlation);
    fn expire_at(&mut self, c: Correlation, deadline: Timestamp) {}  // provided: ignores it
}
pub struct Correlation(pub u64);

pub trait Handler: Attached {
    fn serve(&mut self, iface: InterfaceNo, ords: &[Ordinal]) -> Result<(), ServeError>;
    fn next_claim(&mut self, out: &mut [u8]) -> Result<Option<Claim>, ReadError>;
    fn settle(&mut self, claim: ClaimId, outcome: Result<&[u8], CallError>) -> Result<(), SettleError>;
}
pub struct Claim {
    pub id: ClaimId, pub iface: InterfaceNo, pub ord: Ordinal,
    pub envelope: Envelope, pub trace: Option<TraceContext>,
    pub remaining: Option<Duration>, pub len: usize,
}
pub struct ClaimId(pub u64);

pub trait FixedReader: Attached {
    fn read_fixed(&self, iface: InterfaceNo, ord: Ordinal, out: &mut [u8]) -> Result<usize, ReadError>;
}

/// Extension: signals in a store a consumer can walk. A runtime may omit it.
pub trait ScannableSignals: SignalReader {
    fn generation(&self, iface: InterfaceNo) -> u64;
    fn scan(&self, marks: &mut [Watermark], out: &mut [Changed]) -> usize;
}
pub struct Watermark { pub iface: InterfaceNo, pub generation: u64 }
pub struct Changed { pub iface: InterfaceNo, pub ord: Ordinal, pub seq: u64 }

/// Extension: reads of several signals of one interface from one publication.
pub trait CoherentSignals: SignalReader {
    fn read_coherent(&self, iface: InterfaceNo, ords: &[Ordinal],
                     out: &mut [u8], samples: &mut [RawSample]) -> Result<usize, ReadError>;
}

/// Extension: a wake when a signal of an interface is published. A waker is
/// woken once, after the next commit that sets or invalidates a signal of the
/// interface, or touches one that has a publication; a waker that `will_wake` of a stored one is not
/// stored again, and `cancel_publish_wake` removes one that has not been woken.
pub trait SignalWake: SignalReader {
    fn wake_on_publish(&self, iface: InterfaceNo, waker: &core::task::Waker);
    fn cancel_publish_wake(&self, iface: InterfaceNo, waker: &core::task::Waker);
}

/// Extension: a port that can wake a task. A runtime that serves a generated
/// async client implements it.
pub trait Wakeable {
    fn wake_on(&self, what: Interest, waker: &core::task::Waker);
}
pub enum Interest {
    Outcome(Correlation), Slot, Event(InterfaceNo), Claim(InterfaceNo),
    Stream(Correlation, StreamNo),    // kept with the call, one waker per stream
    ClaimStream(ClaimId, StreamNo),   // kept with the claim, one waker per stream
}

/// Extension: the streams of a call (ridl §12). A runtime may omit both.
pub const REPLY_STREAM: StreamNo = StreamNo(0);   // StreamNo(k), k >= 1: the k-th stream parameter
pub trait StreamCaller: Caller {
    fn pull(&mut self, c: Correlation, s: StreamNo, out: &mut [u8]) -> Result<Pull, ReadError>;
    fn push(&mut self, c: Correlation, s: StreamNo, chunk: &[u8]) -> Result<usize, PushError>; // chunk.len() or 0
    fn end(&mut self, c: Correlation, s: StreamNo) -> Result<(), PushError>;
    fn abort(&mut self, c: Correlation, s: StreamNo, e: CallError) -> Result<(), PushError>;
}
pub trait StreamHandler: Handler {
    fn pull_claim(&mut self, claim: ClaimId, s: StreamNo, out: &mut [u8]) -> Result<Pull, ReadError>;
    fn push_claim(&mut self, claim: ClaimId, s: StreamNo, chunk: &[u8]) -> Result<usize, PushError>;
    fn end_claim(&mut self, claim: ClaimId, s: StreamNo) -> Result<(), PushError>; // REPLY_STREAM: settles Ok(&[])
    fn abort_claim(&mut self, claim: ClaimId, s: StreamNo, e: CallError) -> Result<(), PushError>;
    fn claim_forget(&self, _claim: ClaimId) -> ClaimForget { ClaimForget::NotForgotten }
    fn wake_on_claim_forget(&self, _claim: ClaimId, _waker: &core::task::Waker) {}
}
#[must_use] pub enum Pull { Chunk(usize), End, Pending, Failed(CallError) }
#[must_use]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ClaimForget { NotForgotten, AfterEnd, Forgotten }
```

`StreamCaller` and `StreamHandler` are extensions, as `Wakeable`,
`ScannableSignals`, `CoherentSignals` and `SignalWake` are: no other port names
them as a bound, so a runtime without streams stays a complete runtime. A stream
is keyed by its call — the `Correlation` on the calling side, the `ClaimId` on
the providing side — and a `StreamNo`. The unit is the chunk: a port never
splits or merges one, so a pull copies one chunk, `ReadError::Short` does not
consume it, and a push takes the whole chunk or nothing, answering
`chunk.len()`, or 0 when the stream's window is full and a non-empty chunk was
not taken. An empty chunk is a chunk and is always taken, whatever the window:
its push answers 0 and the receiver pulls `Pull::Chunk(0)`, so 0 is backpressure
only for a non-empty chunk, and the window bounds the non-empty chunks.
`end_claim` on `REPLY_STREAM` is the claim's settlement, `Ok(&[])`, and
`settle(claim, Err(e))` ends the reply stream with `e` after the chunks already
pushed. A side stops a stream on purpose with `abort` or `abort_claim`; a
producer interrupts with `CallError::Transport(Transport::Interrupted)`, and a
caller's `forget` stops with it every stream of the call that its producer has
not ended, and keeps every stream that was ended. The errors have two layers, as
`Caller::reply`'s do: `ReadError`, and `PushError::Contract` and
`PushError::Detached`, are the port call itself; `Pull::Failed` and
`PushError::Failed` are the other side's verdict on the stream. Before the first
chunk of the reply stream, a call that expired answers
`Pull::Failed(CallError::Transport(Transport::Timeout))`; after the first chunk
the deadline has no effect on the stream. Both traits are implemented for
`&mut P`, and `ridl-loopback` implements both.

**A provider can observe a caller's forget without moving a stream.**
`StreamHandler::claim_forget` consumes no chunk and delivers nothing to the
caller. It answers for every claim the provider can still name, including a
command's claim after its acknowledgment settled it, and a claim only offered
through `ReadError::ShortClaim`. An offered claim that was not forgotten answers
`NotForgotten`. The three answers mean:

- `NotForgotten`: the caller did not forget the call, or the runtime cannot
  tell.
- `AfterEnd`: the caller forgot the call after every named parameter stream
  (`StreamNo >= 1`) was ended by its producer without a stop, and at least one
  parameter stream was named. This classification uses the producer's end and
  stop state, including after the provider reads the end while the claim is
  still known. A command dropped after its sink ended and before its
  acknowledgment also answers `AfterEnd` and keeps its consumer.
- `Forgotten`: the caller forgot with a named parameter stream still open or
  stopped, no parameter stream was named, the call has no parameter stream, or
  the runtime no longer knows the claim.

`wake_on_claim_forget` stores one waker per claim independently of any stream's
state. A new registration replaces the old one, waking the displaced waker
unless `Waker::will_wake` says it wakes the same task. A stored waker is taken
when woken. A registration for a call already forgotten or a claim no longer
known wakes at once. A wake may be spurious: a provider registers first, then
calls `claim_forget` to confirm. A provider that keeps working after `AfterEnd`
does not register again, because a registration is woken at once. It queries
first and, only on `NotForgotten`, registers and queries again, acting on the
second answer. This order prevents a forget during registration from being lost.
This is also the registration to use after a parameter stream ended:
`Interest::ClaimStream` on that stream wakes at once and cannot wait for a later
forget.

Both methods are provided. Their defaults answer `NotForgotten` and store
nothing, preserving the behaviour of a runtime that does not override them.
`ridl-loopback` overrides both on `Loopback<E>` and `HandlerHandle<E>`. The
`StreamHandler for &mut P` implementation forwards both methods. The generated
face releases a reply source or a query's upload consumer on either forgotten
answer without polling it again. A command's upload consumer is released only
for `Forgotten`, because the generated caller normally forgets after
acknowledgment and successful sink end while the provider may still be
processing the ended upload. `AfterEnd` preserves that processing. Once the
command driver has pulled `End`, it no longer checks for a forget.

**Why two methods and three answers.** The query reports state without moving
data, and the separate registration lets a provider wait even when its stream
already ended. Adding a key to exhaustive `Interest` would break existing
runtimes. A boolean cannot distinguish the normal forget after a command's end
from an abandoned upload. Provided methods preserve existing runtimes and let a
face retain its previous push or pull failure path when the runtime supplies no
forget observation.

`Watermark` has no sequence number; see
[ADR-0021](../decisions/ADR-0021-ridl-rt-0.1-api-and-release.md) decision 10's
2026-10-12 amendment. `Changed::seq` carries each signal's own.

`Encoded` (since 2026-10-10) states the payload encoding of the bytes a port
carries. One session has one encoding (the frame specification's rule), so a
transport that serves several encodings hands out one port type per session,
each typed with its own; each transport picks its own default encoding from how
coupled its two ends are, and the construction of the port can override it — the
library takes no position on the default. It is a separate trait, not a
supertrait of `Attached`, so a port that never meets a face, such as a
conformance fixture, is not forced to name an encoding; it is implemented for
`&P` and `&mut P`, so a face reached over a borrowed port reads the same
encoding. `ridl-loopback` implements it on `Loopback<E>` and on each of its six
role handles, and the generated face requires it: a face bounds its port
parameter on `Encoded` and takes every size through `P::Encoding`.

Each transport's default and its override:

| Transport                     | Default     | Override                                                   |
| ----------------------------- | ----------- | ---------------------------------------------------------- |
| `ridl-loopback` (in process)  | FlatBuffers | `Loopback::<E>::with_encoding(catalog)`                    |
| WebSocket (driftsys/ridl#265) | proto3      | `ws::connect_with::<E>(url)`; `ws::connect(url)` is proto3 |
| shared memory (later)         | `podbuf`    | likewise                                                   |

The loopback row is built. The server side of the WebSocket row is built as
`ridl-transport-ws`; its client side (`ws::connect`) and the shared-memory row
are the specification, and the names in their override column are the shape
planned for them, not an API.

`Watermark`'s generation counter field is named `generation`, not `gen`: `gen`
is a reserved keyword in the 2024 edition. The crate is edition 2021, but
`just compat-check` also builds and tests it as edition 2024, so the field name
the crate's earlier working spec used would fail there, and `generation` also
matches the name of `ScannableSignals::generation`, the method that returns the
same counter.

Semantics each implementation presents:

- **`SignalReader::check_with`** registers or replaces a `Check` for a signal.
  From registration on, the runtime calls it on each received `Live` payload
  before replacing the held bytes. A failure keeps the last good bytes (zero
  bytes when there are none), reports `Invalid(Detected(d))`, and takes the
  rejected publication's envelope. A later passing payload restores `Live`.
  Registration also checks a held `Live` value immediately: failure clears its
  bytes and records the detection with its held envelope. Registration advances
  neither the generation nor the sequence number. The function calls no port, so
  the runtime may invoke it while holding its own lock. `payload::check::<T, E>`
  supplies this function from `Ref::<T, E>::verify`: `VerifyError::Contract(v)`
  becomes `Detection::InvalidValue(v)` and every other error becomes
  `Detection::Corrupt`.
- **`SignalReader::read`** copies the slot into `out` and returns the
  provenance, the freshness and the envelope; the runtime resolves both. A
  sample under `Init` or `Invalid(_)` may carry zero bytes; the generated face
  supplies the init value and preserves that provenance.
- **`SignalReader::tolerance`** returns the tolerance the runtime applies to the
  freshness of one signal. A runtime that holds a tolerance returns it, so that
  a consumer built over the port applies the bound its reads apply. The default
  body returns `Tolerance::EXACT`, so a port written before the method existed
  keeps the exact bound. A wrapper that forwards to an inner port forwards this
  method too.
- **`SignalWriter`**: `set` stages a value, `invalidate` stages the ridl §4.5
  invalid transition with `Cause::Declared`, `touch` re-affirms without a new
  value, and `commit` publishes everything staged under one generation increment
  and one timestamp per interface, taken from the runtime's `Clock`. `set`,
  `invalidate` and `touch` fail with `WriteError::Contract` when the ordinal
  names no member and `WriteError::NotOwner` when it names a member this
  provider does not own. The provided method `commit_interface(iface)` publishes
  only the changes staged under `iface`, with the rules of `commit`, and leaves
  the changes staged under other interfaces staged. A conforming runtime
  overrides it. The default body calls `commit` and publishes everything staged,
  so a runtime written before the method still compiles, but it does not
  conform: the conformance test
  `a_commit_of_one_interface_leaves_another_interface_staged` fails for it.
  `ridl_rt_timed::Timed` is the documented exception: it keeps the default by
  design, because it is a timing wrapper that commits its whole port.
- **`EventSource::next`** returns occurrences in order; a gap in `seq` is a
  loss. The time-to-live rule of ridl §5.2 discards an occurrence older than the
  `max` of its member (the frame specification, "What the consumer does"). The
  loopback runtime applies it inside `next`, and a consumer of the loopback sees
  a dropped occurrence as a gap in `seq`. The provided session of the WebSocket
  server applies it when it receives a frame, and it re-raises the occurrences
  it keeps with new local sequence numbers, so no gap shows in `envelope.seq`
  there, though the session records an event gap note when the remote `seq` has
  one. The timed consumer of `ridl-rt-timed` and the test doubles apply no such
  rule.
- **`EventRaiseAt::raise_at`** is `EventSink::raise` with the stamp given by the
  caller, so that a producer that sends an occurrence after it was raised, as
  the timed producer of `ridl-rt-timed` does, gives the time of the raise and
  not the time of the send. `raise` is `raise_at` with `Clock::now` as the
  stamp. The runtime refuses the call with `RaiseError::InvalidStamp`, and
  raises nothing, when `stamp` is later than `now` or earlier than the stamp of
  the previous occurrence on the same event channel. A remote provider's
  occurrence over the WebSocket server is still stamped when the frame arrives
  (driftsys/ridl#1504).
- **The trace context** (ADR-0021 decision 21). `command`, `query` and `raise`
  take a last argument, `trace: Option<TraceContext>`, and `Claim` and
  `RawOccurrence` carry the field of the same name after `envelope`.
  `ReadError::ShortClaim` carries it too, after `needed`, so that a provider
  that settles an oversized claim without reading it still has the caller's
  context; rule 1 applies to it as it does to the `Claim`. The `Envelope` stays
  at two fields. Four rules, stated on `Caller`, `EventSink`, `Handler` and
  `EventSource`:
  1. A runtime that carries the trace context delivers, on the `Claim` that a
     command or a query produces, the value its sender passed, unchanged.
  2. A runtime that carries it delivers, on every `RawOccurrence` that a `raise`
     produces (one for each subscriber), the value its sender passed, unchanged.
  3. A runtime or a transport that does not carry it delivers `None`.
  4. A sender's `None` is delivered as `None`.

  `ridl-loopback` carries the context. The generated Rust face passes `None` and
  does not read `Claim::trace`. `TraceContext` has no place on the frame, so a
  frame transport delivers `None`.
- **`Caller::ack`** reports a command's delivery acknowledgment: `Ok(())`
  accepted, `Err(CallError::Contract(_))` a negative acknowledgment,
  `Err(CallError::Transport(Transport::Corrupt))` when the provider could not
  read the command's argument bytes,
  `Err(CallError::Transport(Transport::Busy))` when the providing runtime
  refused the command at admission, and
  `Err(CallError::Transport(Transport::Undelivered))` when the port decided that
  the call is lost, which is never before the deadline given through
  `expire_at`. It returns `None` for a query's correlation; a query's outcome
  comes from `reply`.
- **`Caller::reply`**'s outer `ReadError` reports the port call itself (`Short`,
  `Detached`, never `Contract`); the inner `CallError` is the outcome from the
  peer or the transport, and it is `Transport::Timeout` when the port decided
  that the call is lost, which is never before the deadline given through
  `expire_at`.
- **`Caller::expire_at`** tells the port the instant, on the port's clock
  (`Clock::now`), after which the outcome of a sent call is the expired one if
  no other outcome is known: `Transport::Undelivered` for a command and
  `Transport::Timeout` for a query. The call is expired when the clock reads
  more than `deadline`, so a call at exactly its deadline is not expired. **The
  port owns the expired outcome.** Once a call is sent, the generated call
  future resolves only to what `ack` or `reply` returns, and the port reports
  the expired outcome when it decides that the call is lost: never before the
  deadline, and possibly later, as a port over a real transport does because an
  outcome that the provider produced inside the bound still needs time to reach
  the caller. A second call for the same correlation replaces the deadline; a
  call for a correlation that is unknown, forgotten or settled does nothing. The
  method has a body that ignores the deadline, so a port that measures its own
  bound, and every `impl Caller` written before the method existed, still
  compiles; the forwarding impl for `&mut P` forwards it, and a wrapper that
  forwards `Caller` has to as well. A port that neither implements it nor
  settles an expired call by itself reports no expired outcome, and a sent call
  over it ends only with the outcome of its provider, with `forget`, or with a
  timeout that the caller applies. The generated futures call it once for a
  member that declares a `max`
  ([the interaction-face record](interaction-face.md#the-consumer-face)).
- **`Handler`** presents each delivered call once through `next_claim`: a
  retransmission of an already-presented call is not presented again and
  receives the cached acknowledgment, and two callers are never merged even
  under the same `seq`. Two calls are presented again: a claim a dropped handler
  held and did not settle, which the runtime returns to the waiting calls so
  that another handler serving the member can take it, the deadline that the
  caller gave the port still expiring the call (ADR-0021 decision 5, amended
  2026-09-26); and a claim offered through `ReadError::ShortClaim`, which stays
  the next call under the same id until it is read or settled (decision 5,
  amended 2026-09-28). Every claim is settled by the handler holding it, or
  returned by that handler's drop — a command settles `Ok(&[])` after its
  arguments and `require` pass and before application code runs; a query settles
  with the reply bytes or the `CallError` outcome. A provider settles
  `CallError::Transport(Transport::Corrupt)` when the argument bytes fail the
  structure check. A claim whose argument bytes do not fit the buffer passed to
  `next_claim` is reported as `ReadError::ShortClaim { claim, needed, trace }`
  and not consumed; `settle` accepts that id with any outcome although the
  arguments were never read, and the generated `serve` settles it
  `Transport::Corrupt` (ADR-0021 decision 5, amended 2026-09-28;
  driftsys/ridl#569).
- **`ScannableSignals::scan`** writes each interface's changes into `out` all
  together or not at all: when an interface's changes do not fit in the rest of
  `out`, none of them is written, that interface's mark is not updated, and
  `scan` returns the number of entries written so far.
- **A `Short` error does not consume.** `next`, `next_claim` and `reply` return
  `Result<Option<_>, ReadError>`, so a caller that receives
  `ReadError::Short { needed }` — or, from `next_claim`,
  `ReadError::ShortClaim { claim, needed, trace }`, the form that also carries
  the claim's id and trace context so that the provider can settle the claim
  unread — resizes and reads the same item again (an event occurrence that a
  runtime applying its time to live finds expired in between is dropped
  instead). `next_claim` never returns `Short` (amended 2026-09-28,
  driftsys/ridl#569).

`ScannableSignals`, `CoherentSignals`, `SignalWake`, `EventRaiseAt` and
`Wakeable` are extensions: they describe mechanisms some runtimes have, not
interaction semantics every runtime must present, so a runtime may omit any of
them.

**`Wakeable` is the extension a face that waits is built on**
([ADR-0021](../decisions/ADR-0021-ridl-rt-0.1-api-and-release.md) decision 13).
No port method waits, so a task calls `wake_on(what, waker)`, reads the port,
and returns when the read finds nothing; the runtime wakes it when the thing
`what` names may have changed, and the task reads again. `Interest` is the key:
`Outcome(c)`, the outcome of one call is known; `Slot`, a slot for a new call is
free; `Event(iface)`, an occurrence of one of the interface's events is waiting;
`Claim(iface)`, a claim on one of the interface's members is waiting. The
contract a runtime presents:

- **One waker per kind of key per handle.** A handle stores one waker for each
  kind — `Slot`, `Event`, `Claim` — and an `Outcome` waker with its call. A
  change to any key of that kind that the handle observes wakes the stored
  waker, so a task that registers `Event(a)` and then `Event(b)` is woken by an
  occurrence of either, and reads the port again to find out which.
- **A refresh or a displacement.** A `wake_on` whose waker `will_wake` the
  stored one is a refresh: it replaces the stored waker without waking it,
  because a task registers on every poll and waking it for its own registration
  would schedule the next poll from every poll. A waker of another task
  displaces the stored one and wakes it, so no task waits on a registration that
  can no longer fire. A second task waiting for the same events holds a second
  handle, and each handle's waiter is woken.
- **Woken at most once, after every change.** A stored waker is woken after
  every change of its kind becomes visible, and is cleared when woken. A
  spurious wake is allowed: a runtime with one unkeyed "something changed"
  source may wake every waiter it holds on any change. A spurious wake costs one
  poll, and a missed one leaves a task waiting.
- **Register, then read.** A task registers on every poll, and before it reads
  the port, so a change between the read and the return still wakes it.

`Event` and `Claim` are keyed per interface, not per member, because
`EventSource::next` and `Handler::next_claim` drain one queue whatever the
ordinal, and the subscription and the served set already filter by member.
`Interest` is exhaustive, because a runtime must handle every key and an unknown
key has no safe default; a new key is a 0.x minor. `Wakeable` has no supertrait,
like `Clock`. The key type is named `Interest`, not `Wake`, because the `task`
module imports `std::task::Wake`. A runtime with no wake source of its own has
none to offer and does not implement the trait;
[`ridl-loopback`](ridl-loopback.md) implements it on every handle.

**Every port trait is implemented for `&mut P`, and the `&self`-only traits also
for `&P`.** For each port trait `T`, the crate provides
`impl<P: T + ?Sized> T for &mut P`; for the traits whose methods all take
`&self`, or that have no methods — `Attached`, `Clock`, `SignalReader`,
`FixedReader`, `ScannableSignals`, `CoherentSignals`, `SignalWake`, `Wakeable`
and `Encoded` — it also provides `impl<P: T + ?Sized> T for &P`. A generated
face holds its port by value
([ADR-0023](../decisions/ADR-0023-interaction-face-generation.md) decision 5),
so these impls are what let it be built over a borrow of a handle. An owned
handle, a `Clone` handle and a wrapper that adds tracing or a test double are
accepted by the face's trait bounds with or without them, because such a type
implements the port traits itself rather than borrowing through them. The impls
are additive, except that the `&P` impl of `Encoded` is recorded as a break for
a downstream impl that overlaps with it (ADR-0021 decision 11, amended
2026-10-12), and need no `alloc`; `Box<P>` is not forwarded, under `std` either,
although that feature brings `alloc` in: nothing needs a boxed port, because a
face holds its port by value or by `&mut`, and an impl nothing uses is not added
(ADR-0021 decision 11, amended 2026-09-26).
[ADR-0021](../decisions/ADR-0021-ridl-rt-0.1-api-and-release.md) decision 11
records them and the reasoning.

**`Borrowed` lets several views share one port.** `port::Borrowed<'a, P>` holds
a `&'a RefCell<P>` and a copy of the port's `CatalogRef`, and implements
`Attached`, `Encoded`, `Clock`, `Wakeable`, `SignalReader`, `SignalWriter`,
`EventSource`, `EventSink`, `Caller` and `StreamCaller` for a `P` that
implements the same trait. `Attached::catalog` returns the copy and borrows
nothing, and `EventSource::next` borrows nothing. Every other method borrows the
cell for the length of the one call it forwards: a shared borrow for a method
that takes `&self` (`now`, `wake_on`, `check_with`, `read`, `tolerance`), and a
mutable borrow for one that takes `&mut self`, as `pull`, `push`, `end` and
`abort` of `StreamCaller` do. Two views over one cell therefore make calls in
turn without a borrow conflict. A call panics, as `RefCell` does, when its
borrow conflicts with one that is held: a mutable borrow while any borrow is
held, or a shared borrow while a mutable one is held. A generated `Client`,
blocking `Client` or `Publisher` of an interface with nested members holds its
port in such a cell and gives each view of an instance a `Borrowed` over it
([ADR-0038](../decisions/ADR-0038-nested-members-rust-face.md) decision 5).
Every port method forwards unchanged, `Caller::expire_at`, the four methods of
`StreamCaller` (driftsys/ridl#1516), `SignalWriter::commit` and
`SignalWriter::commit_interface` included. A view of an instance therefore sends
its stream calls, and commits its signals, through the one port with its
interface number (driftsys/ridl#1518). The exceptions are `Attached::catalog`,
which returns the copy, and `EventSource::next`, which returns
`ReadError::Borrowed` and takes nothing from the queue: the face that owns the
port takes every occurrence and routes it by interface number, so a view never
drops an occurrence of another instance. `Borrowed` implements no other port
trait.

**A runtime presents one handle per port role, and this crate adds no `Send` or
`Sync` bound.** A port role is one port trait. A runtime crate exposes one
handle type per port role it implements rather than one type implementing them
all, and may also offer an aggregate handle covering the port set one
interface's face needs. In a runtime whose handles are used from more than one
thread, a handle whose port traits all take `&self` is `Send + Sync`, because
several threads may read one store at once, and a handle carrying a trait with a
`&mut self` method is `Send` and need not be `Sync`, because one thread drives
each. An aggregate is `Send` or `Sync` exactly when the handles it holds are. A
face is built over one value implementing at least the port traits its interface
needs: the role handle itself when the face needs exactly one, and an aggregate
— the runtime's, or one the application writes over role handles — when it needs
more, because a generated `Client` may be bound over
`SignalReader + EventSource + Caller` at once. Either value reaches
`Client::new` by value, or as a `&mut` borrow of itself under the forwarding
impls above. No port trait in this crate carries `Send` or `Sync` as a
supertrait, so a single-threaded `no_std` runtime whose handles use `Cell` or
`RefCell` internally remains supported; a runtime checks its own handles with a
compile-time assertion, `fn assert_sync<T: Sync>()` applied to a reader handle.
[ADR-0021](../decisions/ADR-0021-ridl-rt-0.1-api-and-release.md) decision 12
records the reasoning and the alternative it rejects, one runtime struct behind
a mutex. The first runtime to this shape is [`ridl-loopback`](ridl-loopback.md):
six handles, a `Send + Sync` reader handle, and an aggregate implementing all
fourteen traits by delegation.

## The correlation table

`correlate` holds the two pieces of storage every runtime with asynchronous
replies would otherwise write alone (ADR-0021 decision 15): the caller-side call
table and the waiter registry a handle keeps behind `Wakeable`. Both are pure
data structures — `no_std`, allocation-free, behind no feature, holding no lock
— and neither wakes anything: every operation that would wake a task returns the
waker, and the runtime wakes it after releasing its own lock.

```rust
// correlate::
pub struct Table<const N: usize> { /* private */ }
impl<const N: usize> Table<N> {
    pub const fn new(budget: Option<u64>) -> Self;       // N <= 65536, checked at compile time
    pub fn insert(&mut self, reservation: u64) -> Option<Correlation>;
    pub fn settle(&mut self, c: Correlation, outcome: Result<(), CallError>) -> Settled;
    pub fn outcome(&self, c: Correlation) -> Option<Result<(), CallError>>;
    pub fn forget(&mut self, c: Correlation) -> Forgotten;
    pub fn wake_on(&mut self, c: Correlation, waker: &Waker) -> Option<Waker>;
    pub fn wake_on_stream(&mut self, c: Correlation, s: StreamNo, waker: &Waker) -> Option<Waker>;
    pub fn take_stream(&mut self, c: Correlation, s: StreamNo) -> Option<Waker>;
    pub fn take_streams(&mut self, slot: usize) -> impl Iterator<Item = Waker> + use<N>;
    pub fn slot(c: Correlation) -> usize;
}
pub const STREAM_WAKERS: usize = 4;                       // stream wakers per slot
#[must_use] pub enum Settled   { Recorded(Option<Waker>), Reclaimed, Unknown }
#[must_use] pub enum Forgotten { Reclaimed, Marked(Option<Waker>), Unknown }

pub struct Waiters { /* one Option<Waker> each for Slot, Event and Claim */ }
impl Waiters {
    pub const fn new() -> Self;                           // and Default
    pub fn register(&mut self, what: Interest, waker: &Waker) -> Option<Waker>;
    pub fn take(&mut self, what: Interest) -> Option<Waker>;
    pub fn take_all(&mut self) -> impl Iterator<Item = Waker> + use<>;
}
```

**A correlation is `(generation << 16) | slot`.** The slot index takes the low
16 bits, so `N` is at most 65536, and an associated `const` assertion refuses a
larger `N` when `Table::new` is instantiated. The generation takes the other 48
bits and wraps to 0 after `2^48 - 1` reclaims of one slot. `insert` takes the
lowest free slot, so a table's correlations are the same on every run.

**`forget` is the one operation that reclaims a slot**: at once for a settled
call, and at the settlement for a call in flight, which `forget` marks.
`outcome` does not reclaim, which is what keeps `Caller::ack` and
`Caller::reply` non-consuming. A reclaim advances the slot's generation, so the
correlation the slot had answers as unknown to `outcome`, `settle`, `forget` and
`wake_on`, and it credits the slot's reservation back to the budget. The budget
is the optional byte budget of `new`, debited at `insert` from the member's
reservation (`reservation`, summed by `table_budget`, both over the size table);
with none, only the slot count bounds the calls in flight, and `insert` does not
read its argument.

**`Settled` and `Forgotten` are how a runtime learns what to do next**, as enums
rather than a waker and a flag, because a runtime must tell the three cases
apart:

| Return                     | Meaning                                                                                                      | What the runtime does                                                     |
| -------------------------- | ------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------- |
| `Settled::Recorded(waker)` | the outcome is recorded; the call's `Outcome` waker, if any, is handed back                                  | stores the reply bytes by slot, wakes the waker                           |
| `Settled::Reclaimed`       | the call had been forgotten in flight; nothing is recorded, and the slot is free                             | drops what it kept for the slot, wakes every `Slot` waiter                |
| `Settled::Unknown`         | no call in flight has the correlation — never issued, already settled, or an old generation; nothing changed | nothing; the first settlement of a call is its outcome                    |
| `Forgotten::Reclaimed`     | the call was settled; the slot is free                                                                       | drops what it kept for the slot, wakes every `Slot` waiter                |
| `Forgotten::Marked(waker)` | the call is in flight and marked; the slot is reclaimed at its settlement                                    | wakes the handed-back `Outcome` waker: no outcome will be readable for it |
| `Forgotten::Unknown`       | no call is held under the correlation, or it was already forgotten                                           | nothing                                                                   |

Both are exhaustive, because they are the transitions of one slot's states —
free, in flight, forgotten in flight, settled — and a runtime's `match` has a
correct arm for each. Both are `#[must_use]`: a waker or a reclaim ignored
leaves a task waiting. `Forgotten::Marked` hands the `Outcome` waker back rather
than dropping it, because no outcome will ever be readable under the correlation
and a task still registered on it would otherwise wait on nothing
(driftsys/ridl#551, which made the same choice in `ridl-loopback` before the
table existed).

**`Table::wake_on` returns the waker to wake**, which is one of three: the
displaced waker, when the call held a waker of another task; nothing, on a
refresh by the same task (`Waker::will_wake`), which replaces the stored waker
without waking it (ADR-0021 decision 13); or `waker` itself, not stored, when no
outcome is still to be recorded — the outcome is already known, the call was
forgotten, or the table holds no call under the correlation. The third case is
why the return is "the waker to wake" rather than only "the displaced waker": a
stored waker under a settled or forgotten call would never be woken. A settled
slot never holds a waker, because its settlement took it, so the three cases
never need two wakers at once.

**A slot holds one `Stream` waker for each of up to `STREAM_WAKERS` (4) streams
of its call**, whatever their numbers — a query's reply stream and three stream
parameters, or four stream parameters of a command — inline, because the table
allocates nothing. `wake_on_stream` follows `wake_on`'s rule for one stream —
the displaced waker of another task, nothing on a refresh, `waker` itself for a
forgotten call or an unknown correlation — with two differences. A settled call
still stores the waker, because a command is settled at its acknowledgment and
its parameter streams go on after it. A registration on a fifth stream of one
call is handed back unstored, so its waiter is woken at once on every
registration, which is a busy loop: the task reads again and registers again,
and does not sleep while all four cells are occupied. A cell stays occupied
until `take_stream` or `take_streams` takes its waker. The cap of four is a
ruling of the port's build, kept because `Table` is fixed-size and allocates
nothing; `ridl check` reports nothing for a member with five streams, so the
cost falls on that member's fifth waiter, which does not sleep. Every slot
carries the four cells, about 96 bytes, in a runtime that implements no stream
extension too, and `insert` clears them: the table has one shape, and a runtime
without streams pays the cells rather than a second table type. `take_stream`
takes one stream's waker, for a chunk, an end or a freed window. A settlement, a
forget and a reclaim stop or change every stream of the call, so after each
`settle` and each `forget` that did not answer `Unknown` the runtime calls
`take_streams(Table::slot(c))` under the same lock and wakes what it returns
after releasing the lock; after `Unknown` it does not, because the slot of a
stale correlation may hold another live call. A runtime that skips the call
leaves that call's stream waiters asleep, and the stream tests of
`ridl-rt-conformance` check that they are woken. The hand-back is an accessor
keyed by the slot index, not a payload of `Settled` or `Forgotten`, so that
those two enums keep their shape, and so that it reaches the wakers of a
reclaimed slot whose correlation already answers as unknown; a reclaim keeps the
stream wakers for `take_streams`, and the slot's next `insert` drops any left.

**`Waiters` holds one waker per kind of key** — `Slot`, `Event`, `Claim` —
whatever interface an `Event` or `Claim` key names, so any key of the kind takes
it (ADR-0021 decision 13). `register` returns the displaced waker of another
task, nothing on a refresh, and, for `Interest::Outcome`, which a `Table` holds,
`waker` itself, not stored: a registration there could never be taken. The same
holds for `Interest::Stream`, which a `Table` holds, and
`Interest::ClaimStream`, which the providing runtime keeps with its claim.
Whether a key's change has already happened is the runtime's to know, so a
runtime registers and then `take`s the waker back when the change is already
visible. `take_all` is for a runtime with one unkeyed "something changed"
source; it clears every kind when it is called, whether or not the iterator is
consumed, and the iterator does not borrow the registry (`+ use<>`, precise
capturing, stable since Rust 1.82 and so within the crate's 1.88 floor), so a
runtime can register again while it still holds the iterator. `Waiters`
implements `Default` beside `new`, as `EventSeqTracker` does, because Clippy's
`new_without_default` lint fails the gate on a public `new` with no argument and
no `Default`.

**What a `Slot` waiter is woken by is the runtime's**: on a reclaim it wakes
every `Slot` waiter it holds, one per handle, and the first to send again takes
the slot while the others find the table full and register again. A queue of
waiters woken one at a time would need storage the allocation-free table cannot
hold (note F-5). `ridl-loopback` is the first runtime on the table, with sixteen
slots and no budget ([its design record](ridl-loopback.md), "A claim is not a
correlation").

## The `error` module and the port errors

```rust
// error::
pub enum Contract  { InvalidValue(Violation), PreconditionFailed, ContractBroken, UnknownInteraction }
#[non_exhaustive] pub enum Transport { Timeout, Undelivered, Down, Corrupt, Busy, Interrupted }
pub enum CallError { Contract(Contract), Transport(Transport) }
#[non_exhaustive] pub enum ClientError   { Send(SendError), Call(CallError), Read(ReadError) }
#[non_exhaustive] pub enum ProviderError { Serve(ServeError), Claim(ReadError) }

// port::
#[non_exhaustive] pub enum ReadError      { Short { needed: usize }, ShortClaim { claim: ClaimId, needed: usize, trace: Option<TraceContext> }, TooFewSamples { needed: usize }, Contract(Contract), Detached, Borrowed }
#[non_exhaustive] pub enum WriteError     { TooLarge { cap: usize }, NotOwner, Contract(Contract), Detached }
#[non_exhaustive] pub enum RaiseError     { Busy, TooLarge { cap: usize }, NotOwner, Contract(Contract), InvalidStamp, Detached }
#[non_exhaustive] pub enum SendError      { Busy, TooLarge { cap: usize }, Contract(Contract), Detached }
#[non_exhaustive] pub enum SubscribeError { Contract(Contract), Detached }
#[non_exhaustive] pub enum ServeError     { Contract(Contract), NotOwner, Detached }
#[non_exhaustive] pub enum SettleError    { UnknownClaim, TooLarge { cap: usize }, Detached }
#[non_exhaustive] pub enum PushError      { TooLarge { cap: usize }, Ended, Failed(CallError), Contract(Contract), Detached }
```

`Contract` is ridl §10.2's four categories; `Transport` is §10.3's detected
infrastructure failures. `Transport::Busy` is the providing runtime refusing a
call at admission — no slot, no budget, or a call faster than the member's `min`
— and the caller may retry later; it crosses the frame as a `response` outcome,
the second `Transport` variant to cross after `Corrupt`
([frame specification](../specification/frame-specification.md) §9.6, ADR-0021
decision 14). `SendError::Busy` is the local case, a refusal before anything is
sent. `Transport::Interrupted` is a stream stopped without its end, on purpose
or because the call was forgotten; no frame carries it yet. The
`TooLarge { cap }` of `WriteError`, `RaiseError`, `SendError`, `SettleError` and
`PushError` is the one refusal of a payload's size on send (ADR-0030 decision
19): the port compares the payload's length with the member's limit — the limit
a `[limits]` entry of the manifest gives it (its `[limits.interaction]` entry,
else the entry of its kind in `[limits.kind]`, else `default` clamped to the
default ceiling of its kind), else the default ceiling of its kind
(`contract::default_ceiling`) — and refuses a longer one with that limit as
`cap`, staging, raising, sending or recording nothing. `Detached` — the runtime
behind the port is gone — is local to the port, not a stratum. Why `Contract`
and `CallError` stay exhaustive while `Transport` and the seven port error enums
that decision names stay `#[non_exhaustive]` is ADR-0021 decision 9;
`PushError`, the eighth, follows the same rule. Every error type here is `Copy`
and owns nothing.

`ClientError` and `ProviderError` compose these into one error per side of a
call (ADR-0021 decision 16, note F-1): a generated client call returns
`Result<T, ClientError>`, and a generated `serve` resolves to
`Result<Infallible, ProviderError>`. Each has a `From` impl for each inner type,
so `?` lands a port error or a call outcome in the variant for its side.
`ClientError::Send` is here rather than in `CallError`, because a send failure
is not a settlement outcome and `CallError` is exhaustive. `ClientError::Read`
is the reply read's port failure; only `ReadError::Detached` reaches it, because
the reply buffer is sized from `MAX_SIZE`, and it is kept as what it is rather
than mapped onto a `Transport` variant, which would give a local failure a
frame-level meaning. Both are `#[non_exhaustive]` under decision 9 and `Copy`.
Generated code returns both since the async client: a call future's output is
`Result<T, ClientError>`, and `serve`'s future resolves to
`Result<Infallible, ProviderError>`.

## What 0.1 leaves out

The original stream gaps are now partly closed: the stream port and WebSocket
reply framing are built, and the generated Rust face carries named, byte and
text reply streams, one stream parameter on a command, and one stream parameter
with a plain or named-element streamed query reply over `ridl-loopback`. Calls
with two or more stream parameters remain outside the face (driftsys/ridl#1224);
the WebSocket server's upload support is recorded in
[D-30](ridl-transport-ws.md), and the TypeScript upload methods and their limits
are recorded in [D-23](ridl-transport-ws-ts.md).

Other omissions are `Inline` payloads; `Constrained` (nothing calls it in 0.1);
`Family` (the IR carries no family field yet); `ServiceId` (dropped, ADR-0021
decision 1); `Encoding::FORMAT` (the frame specification's wire tag values — the
frame specification fixed the values, 1 FlatBuffers, 2 proto3, 3 `podbuf`; the
constant itself is a later 0.x minor); `Access` (the trust constant the Rust
codegen generates once the rsdl lowering exists); the three payload codecs; the
runtimes — `ridl-loopback` is its own crate
([its design record](ridl-loopback.md)) and `ridl-transport-ws` is its own
crate, built; and the engine. `Family` returns as a `Member` field, which is a
breaking change (ADR-0021 decision 10).
[ADR-0032](../decisions/ADR-0032-byte-streams.md) decision 9 fixes the principle
of the stream port — a pull API over caller-supplied buffers that never waits,
keyed by the call — and the port is built to it: `StreamCaller` and
`StreamHandler`, which `ridl-loopback` implements.

## Versioning

`ridl-rt` shares the workspace's single version and travels on the same
`v<version>` tag as every other published crate
([ADR-0007](../decisions/ADR-0007-e1-execution.md) decision 14's 2026-09-21
amendment, [ADR-0021](../decisions/ADR-0021-ridl-rt-0.1-api-and-release.md)
decision 10); the release mechanics, including that the tag is a maintainer act,
are ADR-0007 decision 14. What counts as a breaking 0.x change is
[ADR-0021](../decisions/ADR-0021-ridl-rt-0.1-api-and-release.md) decision 10;
its 2026-10-12 amendment records that the API questions of
[driftsys/ridl#350](https://github.com/driftsys/ridl/issues/350) are settled.

## References

- [ADR-0021](../decisions/ADR-0021-ridl-rt-0.1-api-and-release.md) — the
  decisions behind the choices recorded here, and the alternatives considered
- [ADR-0020](../decisions/ADR-0020-third-encoding-runtime-layering-and-plugin-system.md)
  decisions 1 and 5 — the three payload encodings and the crate's module list
- [ADR-0018](../decisions/ADR-0018-runtime-core-and-generated-surface.md) — the
  layer this crate occupies, and what stays outside it as `ridl-engine`
- [ADR-0013](../decisions/ADR-0013-codegen-backend-scope.md) decision 3 — the
  ordinal table the interaction descriptors extend
- [ridl language reference](../specification/ridl-language-reference.md) — §3.1
  the envelope, §3.3 plausibility, §4.4 and §4.5 last-value and provenance, §5.2
  event time-to-live, §6 and §7 command and query, §8 `fixed`, §9 timing, §10
  the error strata, §11 identity
- `crates/ridl-rt/src/` — the crate as built; each module carries the same
  documentation this record summarises
- `docs/archive/2026-09-13-ridl-rt-v0.1-design.md` — the working spec this
  record and ADR-0021 were gardened from

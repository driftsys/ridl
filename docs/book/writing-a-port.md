# Writing a port

This chapter is for the author of a runtime: a crate that implements the port
traits of `ridl-rt` for a platform or a transport, so that a generated face can
run over it. It names the traits by role, shows how to test an implementation
with the published conformance suite, and lists what a runtime that carries
frames over a transport must decide for itself. The exact signature of every
trait is in the [`ridl_rt::port` documentation][port-docs].

## The runtime and the face

A generated face holds no runtime. Each `Client`, `Publisher` and `serve` of the
face runs over a value that implements some of the traits of `ridl_rt::port`,
and calls only those traits; it never names the runtime that implements them
([Using the generated Rust code](generated-code.md#the-face)). A runtime is a
separate crate that implements those traits.

Three properties hold for every port method. It returns without waiting: a face
that waits registers its interest with the runtime and reads the port again when
the runtime wakes it. It names no payload type: it carries an interface number,
an ordinal and bytes, and the generated code encodes and decodes. It takes no
current time: the runtime reads its own clock. The one exception is the stamp
that `EventRaiseAt::raise_at` takes, which is the time an occurrence was raised,
not the current time.

A runtime exposes one handle type for each port trait it implements, and it may
also offer an aggregate handle that implements every trait one interface's face
needs. `ridl-rt` already implements every port trait for `&mut P`, and the
traits whose methods all take `&self` also for `&P`, so a runtime does not write
those implementations. No port trait has `Send` or `Sync` as a supertrait. A
runtime whose handles are used from more than one thread makes a handle
`Send + Sync` when all its traits take `&self`, and `Send` when one of them has
a `&mut self` method, and checks this itself.

## The port traits

| Trait              | Role                                                             | Used by                                                                 |
| ------------------ | ---------------------------------------------------------------- | ----------------------------------------------------------------------- |
| `Attached`         | names the catalog the port serves                                | the face, when it binds; a supertrait of every interaction port         |
| `Encoded`          | states the encoding of the bytes the port carries                | the face: every port a face is bound to; a conformance fixture need not |
| `Clock`            | gives the time envelopes are stamped with                        | the runtime; a `Client` with calls, to measure a call's bound           |
| `SignalReader`     | reads a signal's current value                                   | the consumer: `Client`                                                  |
| `SignalWriter`     | stages signal changes and publishes them with `commit`           | the producer: `Publisher`                                               |
| `EventSource`      | subscribes to events and takes the next occurrence               | the consumer: `Client`                                                  |
| `EventSink`        | raises an occurrence                                             | the producer: `Publisher`                                               |
| `EventRaiseAt`     | raises an occurrence with a given stamp (extension)              | the producer of `ridl-rt-timed`; no generated face calls it             |
| `Caller`           | sends a command or a query and reads its outcome                 | the consumer: `Client`                                                  |
| `Handler`          | serves members, takes each call, and settles it                  | the provider: `serve`                                                   |
| `FixedReader`      | reads a provisioned `fixed` value                                | the application, directly; the face has no method over it               |
| `ScannableSignals` | walks the signals that changed since a mark (extension)          | a consumer that scans a store; no generated face calls it               |
| `CoherentSignals`  | reads several signals from one publication (extension)           | a consumer that needs one coherent set; no generated face calls it      |
| `SignalWake`       | wakes a waiting task when a signal is published (extension)      | the consumer of `ridl-rt-timed`; no generated face calls it             |
| `Wakeable`         | wakes a waiting task when a port may have changed (extension)    | a `Client` with events or calls, and `serve`                            |
| `StreamCaller`     | pushes, pulls, ends and aborts the streams of a call (extension) | a `Client` with a supported reply or parameter stream                   |
| `StreamHandler`    | the same on the provider's side, keyed by the claim (extension)  | `serve`, for a supported reply or parameter stream                      |

The Rust face carries named-element, byte and text reply streams, commands with
one parameter stream, and queries with one parameter stream and a plain or
named-element streamed reply. Every such client needs `StreamCaller` and every
such `serve` needs `StreamHandler`, in addition to the call ports; so does the
client or `serve` of an interface that nests a member whose interface has one.
Providers use `Source` or `ByteSource` for replies and `Consumer` or
`ByteConsumer` for parameter streams; a duplex provider also implements
`Source`. Calls with two or more parameter streams remain outside the face
(driftsys/ridl#1224).

**`Attached` and `Clock`.** `Attached` has one method, `catalog`, which returns
the `CatalogRef` the port serves; every interaction port has it as a supertrait.
`Clock` has one method, `now`. A runtime has one clock and stamps every envelope
from it. Neither method returns an error.

**`Encoded`.** A port states the encoding of the bytes it carries through one
associated type:

```rust,ignore
use ridl_rt::encoding::FlatBuffers;
use ridl_rt::port::Encoded;

impl Encoded for MyPort {
    type Encoding = FlatBuffers;
}
```

A generated face reads that encoding from the port it is bound to and names no
encoding itself, so every port a face is bound to implements `Encoded`. It is
not a supertrait of `Attached`: a port that never meets a face, such as a
fixture for the conformance suite below, is not forced to name an encoding. One
session carries one encoding, so a transport that serves several hands out one
port type per session, each typed with its own. `ridl-loopback` makes the choice
a type parameter: `Loopback::new(catalog)` carries FlatBuffers, and
`Loopback::<E>::with_encoding(catalog)` carries `E`.

**Signals.** `SignalReader::read` copies a signal's current value into a buffer
and returns its provenance, its freshness and its envelope. `SignalWriter`
stages a change with `set`, `invalidate` or `touch`, and `commit` publishes
every staged change with one timestamp per interface, so that several signals of
one interface updated together appear as one publication. A read fails with
`ReadError`, a staged change with `WriteError`; `commit` cannot fail.

**Events.** `EventSource` subscribes to and unsubscribes from the events of an
interface, and `next` takes the next occurrence of anything subscribed, with its
interface and its ordinal. `EventSink::raise` sends one occurrence; an
occurrence is not staged and has no `commit`. A subscription fails with
`SubscribeError`, `next` with `ReadError`, and `raise` with `RaiseError`.

**Calls.** `Caller` sends a command or a query and returns a `Correlation`, the
identifier of that call to its caller. `ack` reads a command's acknowledgment
and `reply` a query's reply, once each is known, and `forget` releases a
correlation whose outcome the caller no longer needs. `expire_at` tells the port
the instant, on its clock, after which the outcome of a sent call is the expired
one, `Transport::Undelivered` for a command and `Transport::Timeout` for a
query. The port owns that outcome: it reports it when it decides that the call
is lost, never before the instant and possibly later, and a generated call
future resolves a sent call only to what the port returns. The method has a
default body that ignores the instant, which suits a port that measures its own
bound; a type that forwards `Caller` has to forward it too, because the default
drops the deadline. A port that neither implements it nor settles an expired
call by itself reports no expired outcome. `Handler::serve` starts presenting
the calls to the listed members, `next_claim` presents each delivered call once
as a `Claim`, and `settle` gives the claim its outcome: the reply bytes, or the
`CallError` the caller sees. A send fails with `SendError`, a `serve` with
`ServeError`, `next_claim` and `reply` with `ReadError`, and a settlement with
`SettleError`. The outcome of a call is a `CallError` from `ridl_rt::error`, not
a port error.

**One participant, both sides.** A component that requires an interface it
offers provides and consumes it, and it is not excluded from what it sends. A
signal it publishes is readable by a signal reader of its own, and an event it
raises reaches an event source of its own that subscribed. A command or a query
it sends can be presented to a handler of its own that serves the member, on the
same terms as to any other participant's handler, and is presented to it when no
other handler serves the member. This holds also when it holds its provider port
and its consumer port as two separate values of one attached instance, which is
what a `PortSource` hands out. A transport that suppresses a participant's own
messages between its ports does not conform. The rule promises no order between
these sends, and no delivery before the sending call returns.

**Fixed.** `FixedReader::read_fixed` copies a provisioned value into a buffer.
It fails with `ReadError`. How a value is provisioned into the runtime is the
runtime's own API, not a port.

**Extensions.** A runtime may omit `ScannableSignals`, `CoherentSignals`,
`SignalWake`, `EventRaiseAt`, `StreamCaller` and `StreamHandler`, because they
describe mechanisms that some runtimes have. `ScannableSignals` reports a
generation counter for each interface and writes the signals that changed since
a `Watermark`; neither method returns an error. `CoherentSignals::read_coherent`
answers several ordinals of one interface from one publication and fails with
`ReadError`. A runtime whose transport delivers each field separately cannot
present it. `SignalWake::wake_on_publish` stores a waker that the next commit
touching a signal of an interface wakes once, and `cancel_publish_wake` removes
it again; the consumer of `ridl-rt-timed` requires the trait.
`EventRaiseAt::raise_at` raises an occurrence with a stamp the caller gives and
fails with `RaiseError`; the timed producer of `ridl-rt-timed` requires it of
the port it wraps. `Wakeable::wake_on` stores a waker for an `Interest` — a
call's outcome, a free call slot, an event, a claim, or a stream of a call or of
a claim — and wakes it when that interest may have changed. A runtime that
serves a generated async client implements `Wakeable`, because every face future
that waits is bounded on it.

`StreamHandler` also provides `claim_forget` and `wake_on_claim_forget`. A
provider registers first, then queries whether the caller forgot the call,
without pulling or pushing a chunk. The registration is independent of stream
state, so it can wait after a parameter stream ended. `NotForgotten` also means
the runtime cannot tell; `AfterEnd` means a forgotten call had at least one
named parameter stream and all named parameter streams ended without a stop;
`Forgotten` covers other forgotten calls and unknown claims. A command's normal
forget after acknowledgment and sink end must let its provider finish processing
the upload. The defaults answer `NotForgotten` and store no waker. The complete
[port contract](../design/ridl-rt.md#the-ports) defines replacement, immediate
wakes and the generated face's release rules.

The documentation of the event and call traits also states how a runtime
delivers the trace context a sender passes. Every error enum of `ridl_rt::port`
is `#[non_exhaustive]`.

## Testing a port

The crate `ridl-rt-conformance` holds the port contract tests as functions
generic over a runtime. A runtime runs the whole suite from its own tests. Add
it as a dev-dependency at the same version as `ridl-rt`, because its public
surface follows the port contract of that version. A patch release can add tests
to the suite, so a runtime that wants a fixed set of tests pins the crate with
`=`. This `Cargo.toml` fragment is an illustration and is not compiled:

```toml
[dependencies]
ridl-rt = "0.25.0"

[dev-dependencies]
ridl-rt-conformance = "=0.25.0"
```

In the test crate, implement the `Factory` trait on a type of that crate — a
unit struct is enough, and the orphan rule forbids implementing it on the
runtime's own type from outside the runtime. `Runtime` is one value that
implements `Attached`, `Clock`, `SignalReader`, `SignalWriter`, `EventSource`,
`EventSink`, `Caller` and `Handler`: an aggregate handle. `Source`, `Caller` and
`Handler` are a second event source, caller and handler on the same runtime.
`SLOTS` is the number of calls the runtime holds at once, at least 1; the tests
fill the call table, so a runtime with no bound cannot run them. `runtime`
builds a runtime attached to a catalog, with a clock that moves only when
`advance` moves it. `fail_next_settle` makes the next settlement fail once.
`expiry_allowance` is optional and returns `None` by default: it is the time
after a call's deadline by which the runtime has settled a sent call that got no
outcome, zero for a runtime that expires a call exactly after its deadline. With
`Some(d)` the suite also runs the tests of a call settled after its deadline;
with `None` it skips them. The tests that a sent call is not expired at its
deadline run for every factory, and they send to a member that declares no
`max`, so a runtime that applies a bound of its own to such a call has to make
that bound longer than the deadline the test gives.

Then call `suite!`, which writes one `#[test]` per test. The flags after the
semicolon add the tests of the extensions the runtime implements: `scannable`,
`coherent` and `wakeable`, and `trace` for a runtime that carries the trace
context. `suite!(MyFactory)` alone runs the tests of the ports every runtime
presents. This skeleton is an illustration and is not compiled; `MyRuntime` and
the handle types stand for the runtime's own types:

```rust,ignore
use ridl_rt::contract::CatalogRef;
use ridl_rt::sample::Duration;
use ridl_rt_conformance::Factory;

struct MyFactory;

impl Factory for MyFactory {
    type Runtime = MyRuntime;
    type Source = MySource;
    type Caller = MyCaller;
    type Handler = MyHandler;

    const SLOTS: usize = MyRuntime::SLOTS;

    fn runtime(catalog: CatalogRef) -> MyRuntime { /* ... */ }
    fn source(runtime: &MyRuntime) -> MySource { /* ... */ }
    fn caller(runtime: &MyRuntime) -> MyCaller { /* ... */ }
    fn handler(runtime: &MyRuntime) -> MyHandler { /* ... */ }
    fn advance(runtime: &mut MyRuntime, by: Duration) { /* ... */ }
    fn fail_next_settle(runtime: &mut MyRuntime) { /* ... */ }
}

ridl_rt_conformance::suite!(MyFactory; scannable, coherent, signal_wake, wakeable, trace);
```

The `signal_wake` flag requires that the runtime implements `SignalWake`. The
`wakeable` flag also requires that the three role handles implement `Wakeable`,
and that the factory and the handles are `'static`, because one test runs on a
thread of its own. The `streams` flag runs the tests of `StreamCaller` and
`StreamHandler`, and requires that the runtime implements both and `Wakeable`.
The separate `claim_forget` flag tests the provided claim-forget methods for a
runtime that overrides them; a runtime retaining their defaults omits this flag
while still running `streams`. It requires the same stream and wake ports and
adds no requirement to `Factory`. The working example is
[`crates/ridl-loopback/tests/conformance.rs`][loopback-conformance], which runs
the suite over `ridl-loopback` with its seven base extension flags. Of the nine
available flags, `identity` additionally runs with `node`, and `identity_debug`
runs with `debug`.

A runtime that attaches an instance identity to a catalog from a deployment
descriptor can also run two opt-in groups. Implement
`ridl_rt_conformance::identity::IdentityFactory` on the same type, which adds
the `Node`, `Attachment` and `Error` types and the functions `node` and
`attach`, and name a flag: `identity` checks the grant of a positive instance,
and that an instance attached twice receives through one attachment what it
sends through the other, and `identity_debug` checks the twin, the exclusion of
`N` and `-N`, and the listener's read-only access. `identity_debug` requires the
`debug` feature of `ridl-rt-conformance`. The suite supplies the descriptor, so
the runtime needs no compiler dependency. The original `Factory` is unchanged. A
runtime that runs these groups accepts a second attachment of one instance to
one catalog, because generated code takes one port per face.

The suite does not test every case. The one list of what it leaves out is the
section [What the suite leaves out][leaves-out] of the crate documentation; a
runtime that wants one of those cases tested keeps its own test of it.

## What a binding decides

A runtime that carries frames to a second process does so through a _binding_:
the [frame specification](reference/frame.md) carried over one transport. A
binding is written from that specification, the
[`ridl-rt` design record][ridl-rt] for the exact shape of each name, and the
projection record of the encoding its path carries. Its own document states the
ten items of [§10](reference/frame.md#10-what-a-binding-decides), each a choice
the frame leaves to the transport:

1. How a consumer reaches a provider, what opens and ends the session, and what
   an ended session is on that transport, so that `Detached` and
   `Transport::Down` have a cause.
2. The byte layout, order and width of each header field, and how the frame's
   form is carried. An interface number or an ordinal keeps its 32-bit range, or
   the binding refuses it at attach time.
3. Which payload encoding the path carries, as an encoding tag.
4. Where one frame ends and the next starts on a stream, how a payload's length
   is carried, and what happens when that framing is lost.
5. What the provider derives a caller's identity from for duplicate suppression,
   and whether that identity survives a reconnect.
6. How long a settled response is kept for a call that has no response bound.
7. Whether the frames of one commit cross as one unit, and so whether a runtime
   over the binding presents `CoherentSignals`.
8. On a path that maps a buffer instead of sending a frame, which header fields
   are in the mapped region's own layout and which are in a frame beside it. The
   control plane is framed on every binding.
9. The answer to a call that arrives faster than its rate floor, when the
   binding enforces one.
10. Whether the binding carries the `publish` of a `fixed` in `block` frames,
    which needs frame version 2, and if it does, the block size and when the
    sender sends a `fixed` whole and when in blocks.

A binding adds nothing to the frame. It does not change the field set, the
meaning of a field, what a receiver does with a frame, the per-kind presence
rules, the invalid payload rules, or the control-plane operations.
[§11](reference/frame.md#11-the-bindings) names the bindings, and
[§12](reference/frame.md#12-conformance) lists the twenty-four statements a
second implementation — a runtime, a binding, or both — shows with its own tests
to conform.

One binding is built in this repository: the WebSocket binding of
[§11.1](reference/frame.md#111-websocket), whose Rust side is
`ridl-transport-ws`, a server over a `ridl-rt` port set the embedding program
chose. On Android a runtime binds the ports over its own binder contract,
outside this repository. `ridl-loopback` runs in process and speaks no frame.
The frame chapter is a specification, and its As-built note says which of its
rules the transport applies; see the note at the top of
[frame](reference/frame.md).

## Attaching to a catalog

A port attaches to one catalog. The rule for attaching is
[§6.1](reference/frame.md#61-attach-and-attached) of the frame specification.

## Further reading

- [`ridl_rt::port`][port-docs] — the exact shape of every port trait and error.
- [`ridl-rt-conformance`][conformance-docs] — the `Factory` trait, the `suite!`
  macro, and what the suite leaves out.
- [ridl-rt][ridl-rt] — the design record of the runtime library, including its
  ports.

[port-docs]: https://docs.rs/ridl-rt/latest/ridl_rt/port/index.html
[conformance-docs]: https://docs.rs/ridl-rt-conformance/latest/ridl_rt_conformance/
[leaves-out]: https://docs.rs/ridl-rt-conformance/latest/ridl_rt_conformance/#what-the-suite-leaves-out
[loopback-conformance]: https://github.com/driftsys/ridl/blob/main/crates/ridl-loopback/tests/conformance.rs
[ridl-rt]: https://github.com/driftsys/ridl/blob/main/docs/design/ridl-rt.md#the-ports

# Using the generated Rust code

`ridl build --emit rust` turns a package into a Rust crate. This chapter shows
how an application uses that crate: the types it holds, the two ways to call an
interface — async and blocking — the Cargo features that select what the crate
contains, and the failures a call can report. The flag itself is described in
the [CLI reference](cli-reference.md#ridl-build).

Most code snippets in this chapter are taken from
`examples/cabin/consumer/src/main.rs` or, for the timed bind, from
`examples/cabin/timed/src/main.rs`, two programs that the repository's
`just demo` gate builds and runs against the crate generated from
`examples/cabin/cabin.ridl`. A snippet that is taken neither from those programs
nor from that schema is marked as an illustration in the sentence before it, and
is not compiled. The interface the snippets call, and the types it uses, from
that schema:

```ridl,ignore
{{#include ../../examples/cabin/cabin.ridl:schema}}
```

## What the crate contains

The build writes one `<package>.rs` file per package, a `lib.rs` that declares
the module tree, and a `Cargo.toml`. A package `veh.cabin` is the module
`veh::cabin`. The crate is named after the `[package]` name of the `ridl.toml`
manifest, with each `.` replaced by `_`: `examples/cabin` declares the package
`veh.cabin`, so its crate is `veh_cabin`. A `[workspace]` manifest names no
package, and a build from one names the crate `ridl_generated`.

A workspace that declares a `system` adds an `instances` module to the crate,
written to `__ridl_instances.rs`. It holds one `pub const <NAME>: i32` for the
number of each instance of the system, from `instances.lock`, and the marker
types described below. A component is a module, named by its qualified name in
snake case, and an instance is a constant, named by its instance name in
screaming snake case: instance `primary` of component `veh.adas.Cruise` is
`instances::veh::adas::cruise::PRIMARY`. The documentation of a constant names
its key in `instances.lock`, and says so when the number is provisional, which
means that the lock holds no entry for it yet and `ridl lock` writes it. A
package whose first name segment is `instances` makes the build fail, because
the module name is taken.

When `[backend.rust] encodings` names an encoding, the module also holds a
marker type for each component that provides or requires an interface, provided
that every one of those interfaces has a generated Rust type (see
[When a component has no attach table](#when-a-component-has-no-attach-table)).
The marker type is named by the component's name in Pascal case and placed in
the component's module: `instances::veh::cabin::panel::Panel` for the component
`veh.cabin.Panel`. The marker type implements `ridl_rt::attach::Component`, and
its `CATALOGS` constant is the attach table of the component. It also implements
`ridl_rt::attach::Requires<I>` for each interface `I` that the component
requires and `ridl_rt::attach::Provides<I>` for each interface that it provides,
which is both for an interface with the role `Both`. The table has one entry per
catalog that the component uses, and each entry holds the catalog reference, the
bytes of the catalog descriptor, and one `InterfaceUse` for each interface of
that catalog that the component provides or requires. A component provides the
interfaces of the services it offers, and requires the interfaces named by its
`requires` lines. Each nested instance also has a row. An `InterfaceUse` carries
the number, name, members and optional hash of the interface. An instance row
has `hash: None` because the outer hash covers the instance. The component's
`Role` is `Provided`, `Required`, or `Both` when it provides and requires the
same interface, which is a component with a `requires` line for an interface
that a service it offers lists
([Describing a system](rsdl.md#a-component-that-requires-an-interface-it-offers)).
A runtime client reads the table to learn what to attach for the component. The
bytes of a catalog descriptor are the bytes that `--emit catalog` writes for it,
held once for the crate as a constant of the module that is hidden from the
documentation, and the build lowers the catalogs for the table even when
`catalog` is not among the emits. A component that provides and requires no
interface has no marker type.

The cabin program imports the package module as `api`, the face of the interface
`Cabin` as `cabin`, and the face's `prelude`:

```rust,noplayground
{{#include ../../examples/cabin/consumer/src/main.rs:imports}}
```

`prelude` brings into scope the traits that carry the fixed methods of the face:
`ridl_rt::face::Bind` (`new`), `Events` (`next_event`), `Publish` (`commit`),
and, under the crate's `std` feature, `Timeout` (`with_timeout` and
`set_timeout`); and, without a name, the interface's own `Subscribe`
(`subscribe_<event>`) and `Invalidate` (`invalidate_<signal>`) traits. Each
interface's prelude holds only the traits its face implements. Every face also
implements `ridl_rt::face::Face`, whose `Interface` type is the generated
descriptor type of the interface, and a side marker: `ProviderFace` for a
`Publisher`, `ConsumerFace` for a `Client` and a `blocking::Client`. These three
traits carry no method, and the prelude does not re-export them. These methods
are trait methods rather than inherent methods so that a member of the interface
can have one of these names. Without the `use` of the prelude,
`cabin::Client::new` does not compile. The other imports are for the snippets
below: `Loopback` is the runtime, `CatalogRef` and `Interface` name the catalog
the face was generated from, and `Provenance` is read from a signal sample. A
`Loopback` carries FlatBuffers, which is its default encoding; the face takes
the encoding from the port it is bound to and names none itself.

The package module holds:

- **The domain types.** A struct, an enum, an enum set, a union and a named
  scalar each become a Rust type. A constrained type is built with `new`, which
  checks the typl constraints and returns an error when the value breaks one;
  `new_unchecked` skips the check and is for a value already known to satisfy
  them. `get` returns the value of a named scalar. An enum is a `#[repr(i64)]`
  enum with one variant per declared value, built from an integer with
  `TryFrom<i64>`, which returns an error for a value the declaration does not
  name; an enum set is a newtype over `i64` with one constant per declared bit,
  built with `TryFrom<i64>`, which returns an error for a value that carries an
  undeclared bit. Each bit constant keeps its declared spelling, so a bit named
  `FrontLeft` in `Doors` is available as `Doors::FrontLeft`. An `open` enum has,
  after its declared variants, a last variant `Unknown(Unknown<Name>)`, where
  `Unknown<Name>` is a generated type that holds an undeclared value as the
  integer the wire carried and returns it from `raw`; the enum is
  `#[non_exhaustive]`, so a `match` outside the generated crate keeps a wildcard
  arm, and it is built with `From<i64>`, which returns the declared variant for
  every declared value and `Unknown` for every other integer. An `open` enum set
  is built with `From<i64>`, which keeps every bit, and `unknown_bits` returns
  the bits that no declared bit names. In both forms `From<Name> for i64`
  returns the integer, an `Unknown` value's included, so a value read from the
  wire is written back unchanged. The doc of an open declaration says so. Every
  codec the manifest names reads and writes an open declaration this way,
  `podbuf` included.
- **The codecs** of each payload type, one per encoding the manifest names under
  `[backend.rust] encodings`. You can select any combination of `flatbuffers`,
  `proto3` and `podbuf`. Each codec is `encode`, `verify`, `decode` and a
  `MAX_SIZE` bound; with no list the module holds the types only. Each payload
  type also has a `<T as Payload<FlatBuffers>>::Buffer` type and a zeroed
  `BUFFER` value, sized by that type's own `MAX_SIZE`, and the same in `Proto3`
  and `Podbuf`. The podbuf codec and the C header (`--emit podbuf`) refuse
  optional array elements in the heads they emit, even in nested arrays. The C
  header skips zero-size heads. For example, a field of type `[integer; 2]?` has
  a presence bit, but the elements of `[integer?; 2]` have none. Every
  `MAX_SIZE` is finite: a declared type whose encoding has no finite bound, such
  as a `string` with no length bound, is refused for that encoding, and
  `ridl build` fails with an error that names the type and the cause; the
  [proto3 codec record's known gaps][proto3-gaps] give the limit this sets and
  its tracking issue. Under `proto3`, a package whose `.proto` names collide,
  such as a union arm named `value`, an `enum E` beside a `struct EBox`, two
  fields `x1` and `x_1` of one struct, an interaction `unspecified_`, or a
  `struct FooEntry` as the value of a map field `foo`, is refused with the error
  `ridl build --emit proto` gives, unless the Rust backend meets another refusal
  first, as when the generated Rust names collide too. The face calls the codec;
  an application calls it only when it moves payloads by itself.
- **The interaction descriptors**: one unit type per interface (here
  `api::Cabin`) that implements `ridl_rt::contract::Interface` and carries the
  interface's `CATALOG`, `HASH`, `NUMBER` and `NAME`. For both a declared
  interface and an inline service shape, `HASH` holds the model's 32 bytes as
  `Some(InterfaceHash(...))`. Older generated code inherits `None`. Each
  interface also implements `ridl_rt::contract::Sizes<E>` for each encoding the
  package carries, the size table of that codec for the interface: its
  reservations, its largest buffer (`MAX_BUFFER_SIZE`), and the claim and event
  buffers the face holds. Like the codecs, the descriptors are present only when
  the manifest names an encoding under `[backend.rust] encodings`.
- **The face**: one module per interface that has one, named after it (here
  `api::cabin`), present under the same condition. The face is what the
  application calls.

Rust types and constants that retain a declared name carry an item-level
`#[allow(non_camel_case_types)]` or `#[allow(non_upper_case_globals)]` when
their emitted name would draw that lint. Internal types also carry
`#[allow(clippy::upper_case_acronyms)]` when their name or an enum variant name
draws that lint. The allow is on the type item. Generated types derived from
declared names, including interface and member descriptors, follow the same
rules. A struct carries `#[allow(non_snake_case)]` when a field name draws that
lint, since Rust checks the field at the struct level. Methods and functions
carry the allow when their name or a parameter name draws it. Derived names are
checked too. A module whose name draws the lint, a package module of the crate
root included, carries the allow on the module item, covering its contents as
well.

### Binding the faces of a component

The marker type also binds faces. `ridl_rt::attach::Component` has four provided
methods, each of which takes a `ridl_rt::attach::PortSource` and returns what
the source hands out:

- `provide::<F, _>(&source)` returns a face `F` of an interface that the
  component provides, bound to the producer port of that interface. `F` is a
  provider face: a `Publisher`.
- `require::<F, _>(&source)` returns a face `F` of an interface that the
  component requires, bound to a new consumer port for that interface. `F` is a
  consumer face: a `Client` or a `blocking::Client`.
- `producer_port::<I, _>(&source)` returns the producer port of the provided
  interface `I`, for the generated `serve`, which also takes the application's
  provider.
- `consumer_port::<I, _>(&source)` returns a consumer port of the required
  interface `I`, for code that uses the port traits directly.

A method compiles only for an interface that the system declares for the
component: `provide` and `producer_port` need `Provides<I>`, `require` and
`consumer_port` need `Requires<I>`. `provide` and `require` also check the side
of the face. Every generated `Publisher` implements
`ridl_rt::face::ProviderFace`, and every generated `Client` and
`blocking::Client` implements `ridl_rt::face::ConsumerFace`; `provide` accepts
only the first, and `require` only the second, so the other side of a face does
not compile. The cabin example binds a face through each of the first two.
`Climate` provides `Cabin` and `Panel` requires it, so a `Climate::require` or a
`Panel::provide` of the same face does not compile:

```rust,noplayground
{{#include ../../examples/cabin/consumer/src/main.rs:component-bind}}
```

A `PortSource` supplies the provider port through `producer::<I>()`. Both
`require` and `consumer_port` call `consumer_for::<I>()`, so a source can select
a consumer port for that interface. Its default calls `consumer(I::CATALOG)`,
which keeps existing sources working. The source decides whether each call
attaches. A call that cannot hand out a port returns the source's `Error`. A
runtime implements the trait once. The cabin program implements it over its
`Loopback`, where every call attaches a new aggregate to the one store:

```rust,noplayground
{{#include ../../examples/cabin/consumer/src/main.rs:port-source}}
```

The bind chooses the face and the port, never the connection: the caller of
`provide` and `require` chooses the source. `ridl-loopback`'s `Node::source`
returns such a source for one instance of a node, under its `node` feature.

### Binding a provider face with timing

The binds above put no timing on a face. The crate `ridl-rt-timed` adds the bind
that does, as the extension trait `ridl_rt_timed::TimedComponent`, which every
`ridl_rt::attach::Component` implements. The generated crate does not depend on
`ridl-rt-timed`; the application that binds the face does. The cabin workspace
holds a program that uses it, `examples/cabin/timed`, which `just demo` builds
and runs. The program binds the timed face of the interface that `Climate`
provides over the same kind of source as the consumer's, and runs the timer on a
thread of its own:

```rust,noplayground
{{#include ../../examples/cabin/timed/src/main.rs:timed-bind}}

{{#include ../../examples/cabin/timed/src/main.rs:timed-bind-call}}
```

`timed_publisher::<F, S>(&source)` does what `provide` does: it asks the source
for the producer port of the interface, wraps the port in a `Timed` that
enforces the timing of the interface, and builds the provider face `F` over the
wrapper. It returns three values:

- the face, which the application writes through as it writes through a face
  from `provide`;
- a clone of the wrapper, for `Timed::take_error`, which returns the first
  failure of a send that no caller received, and `Timed::report`, which returns
  what was dropped, refused or failed so far. The clone stages its own values,
  so a `commit` on it does not publish what the face staged;
- the `Timer`, which is not started.

A value that the timing holds back is not sent until the timer runs.
`timer.run()` is a future that an executor runs, and needs the `tokio` feature
of `ridl-rt-timed`; `timer.run_blocking()` blocks the calling thread and returns
only after every clone of the wrapper is dropped and the pending sends are done,
or when the inner port is gone. The face and the returned port are clones, so a
thread that holds either while it calls `run_blocking` never returns; the timer
runs on a thread of its own. A timer that is dropped without running makes a
later write on the face return `Detached`. `timed_publisher_with(&source, opts)`
takes a `ridl_rt_timed::TimingOptions` in place of the default options. The call
returns `TimedBindError::Source` when the source hands out no port and
`TimedBindError::Timing` when the wrapper cannot meet a timing of the interface.
The margin of a range signal and of an event with a `max` is the same for every
member of the interface, and of every instance of a nested member, by default.
`timed_publisher_with_margins` takes a `MemberMargins` as well, which sets a
`ridl_rt_timed::Margin` for one member in place of the `margin_ratio` and
`margin_floor` of the options. The member is named by its descriptor struct,
which the generated crate names after the interface and the member
(`CabinWarning` for `warning` of `Cabin`). The cap of the floor at half of `max`
and the checks of the plan apply to the member unchanged. An entry for a strict
signal, a command, a query or a fixed member has no effect, and a second entry
for one member replaces the first. The descriptors of an `internal` interface
are visible only inside the generated crate, so only code in that crate can set
a margin for its members. `TimedExt::timed_with_margins` does the same for a
port that the application wraps itself:

```rust,noplayground
use api::cabin::Publisher;
use api::{Cabin, CabinWarning};
use core::time::Duration;
use ridl_rt_timed::{Margin, MemberMargins, TimedComponent, TimingOptions};
use veh_cabin::instances::veh::cabin::climate::Climate;
use veh_cabin::veh::cabin as api;

let margins = MemberMargins::<Cabin>::default()
    .member::<CabinWarning>(Margin::new(0.25, Duration::from_millis(20)));
let (face, port, timer) = Climate::timed_publisher_with_margins::<Publisher<_>, _>(
    &source,
    TimingOptions::default(),
    margins,
)
.expect("the source hands out a port, and the timing can be met");
```

An interface that nests other interfaces is timed as one unit. The `Timed` that
`timed_publisher` returns also admits and times the writes of the views of the
face, each instance with its own timing state, and `Timed::take_error_of` and
`DrainReport::nested` return the deferred errors and the report of an instance.
`MemberMargins::member` sets the margin of a member of the interface itself and
`MemberMargins::member_in` sets the margin of a member of one instance of a
nested member. The instance is an `ridl_rt::contract::Instance<N>`, where `N` is
the marker type of the nested member, and the entry applies to that instance
only: another instance of the same member, and the member of the interface that
has the same ordinal, keep their own margin: the margin of their own entry, or
the margin of the options when they have none. The call does not compile for a
member that the nested interface does not declare, or for a nested member of
another interface. For an interface `Screen` whose nested member `slots` nests
`Widget`:

```rust,noplayground
use core::time::Duration;
use ridl_rt::contract::Instance;
use ridl_rt_timed::{Margin, MemberMargins};

let first = Instance::<ScreenSlots>::new(0).expect("slots has an instance 0");
let margins = MemberMargins::<Screen>::default()
    .member_in::<WidgetLevel, _>(first, Margin::new(0.5, Duration::ZERO));
```

With the `tokio` feature of `ridl-rt-timed`, `signal_sink` and `event_sink` of
the wrapper cover members of the outer interface. `signal_sink_in` and
`event_sink_in` build the sink of a member of one instance, which writes under
the interface number of that instance:

```rust,noplayground
use ridl_rt::contract::Instance;

let first = Instance::<ScreenSlots>::new(0).expect("slots has an instance 0");
let sink = timed.signal_sink_in::<WidgetLevel, _>(first);
```

The crate documentation of `ridl-rt-timed` states the remaining limits of the
timer.

The cabin program starts the timer with `spawn_thread`, which runs
`run_blocking` on a new thread and returns the wrapper with the handle of the
thread:

```rust,noplayground
{{#include ../../examples/cabin/timed/src/main.rs:timer-thread}}
```

`join` on the handle returns after the program drops the face and every clone of
the wrapper. The program then writes one temperature through the face and reads
it back through a client. `wait_for` is a function of the program that reads the
signal until it holds the expected value or `WAIT`, a `Duration` of 10 s that
the program declares, has passed; `client` is a `Client` that the program binds
with `Panel::require` over the same source:

```rust,noplayground
{{#include ../../examples/cabin/timed/src/main.rs:timed-send}}
```

The `temperature` signal of `cabin.ridl` has a strict period of 10 ms. A strict
signal sends its first write at once and stores every later write; only the
timer sends the stored value, at a tick of the period. So the second value that
the program writes arrives through the timer thread, and the program checks that
it does not arrive before one period, read from the descriptor of the interface,
has passed since the first write. The program does not check the instant of the
send, which the tests of `ridl-rt-timed` pin with a stepped clock. A watchdog
thread ends the program with a non-zero status after 60 s.

The port of the source must implement `Attached` and `Encoded`. A generated
`Publisher` of an interface that has an event, of its own or of a nested
interface, also needs the wrapper to be an `EventSink`, and the wrapper is one
only over a port that implements `EventRaiseAt` and `Clock`, so the port of the
source must implement those two traits as well. A `Publisher` of an interface
that has signals and no event, of its own or of a nested interface, needs
neither.

There is no timed bind for the consumer side. A component that requires an
interface takes its consumer port from the source and wraps it with
`ridl_rt_timed::ConsumeExt`, which reports when the staleness bound of a signal
passes. The next snippet is an illustration, not compiled:

```rust,ignore
use ridl_rt_timed::ConsumeExt;

let port = Panel::consumer_port::<api::Cabin, _>(&source)
    .expect("the source hands out a port");
let consumer = port
    .consume::<api::Cabin>()
    .expect("the port accepts the subscriptions of the interface");
```

`ConsumeExt` is available under the `std` feature of `ridl-rt-timed`, and it
needs a port that implements `SignalReader`, `SignalWake`, `EventSource`,
`Wakeable` and `Clock`.

The consumer applies the tolerance that the port reports through
`SignalReader::tolerance`, so a program sets the tolerance once, on the runtime,
and a read and the consumer give the same verdict. The consumer reads the
tolerance when it is built, so set it on the runtime first: a later change
applies to the reads and not to that consumer. `consume_with` takes a
`ridl_rt_timed::ConsumeOptions` that replaces it for one consumer; the section
below describes the values. `ConsumeOptions::tolerance` covers the signals of
nested instances too, `signal::<M>` names a signal of the outer interface, and
`signal_in::<M, N>` names a signal of one instance of the nested member `N`.

### Choosing the slack

A timing contract (`@[min..max]` or `@X`) states what a producer promises. Two
things stand between that promise and what a consumer observes: the scheduling
error of the producer's timer, and the delay of the transport. The program keeps
slack for both. Each side has its own setting, and the values depend on the
platform, so a program sets them in code, not in the interface.

**The producer margin** belongs to `TimingOptions`. A quiet range signal is
refreshed at `max − margin`, with
`margin = max(margin_ratio × max, min(margin_floor, max / 2))`. The defaults are
a ratio of 0.10 and a floor of 10 ms. The options apply to every member of the
wrapped interface, and `MemberMargins` replaces the two values for one member. A
periodic signal has no margin: its first write is sent at once, and every later
send is on a tick anchored at the first send plus a whole number of periods. A
larger margin sends refreshes more often.

**The consumer tolerance** is a `ridl_rt::contract::Tolerance`: an allowance
ratio, an allowance floor and a periodic factor. With `max` the upper bound of
the timing, or the period `X` of a strict signal, the allowance is
`max(allowance_ratio × max, allowance_floor)`. A signal is stale after
`max + allowance`, or after `factor × X + allowance` under a strict period. The
default tolerance has a ratio of 0.10, a floor of 10 ms and a factor of 2, and
`Tolerance::EXACT` has no allowance: it gives the bound of the contract alone. A
larger allowance or factor reports a dead producer later. The design of
`ridl-rt` owns the bound table and the rounding, in
[the consumer tolerance](../design/ridl-rt.md#the-consumer-tolerance).

Let `J` be the largest lateness of the producer's timer and `D` the largest
delay from the producer's stamp to the consumer's read, which includes any
offset between the two clocks when the sides do not share one. Each rule below
is a sufficient condition for a healthy signal to stay fresh:

- **Range.** `J + D ≤ producer margin + consumer allowance`. This holds when
  `max − margin ≥ min`. Otherwise `min` wins and the refresh waits for the end
  of the `min` window (the `MinBeyondRefresh` warning), so `max − min` takes the
  place of the producer margin, and it can be negative.
- **Periodic.** Ticks are anchored, so lateness does not add up: two stamps are
  at most `X + J` apart, for a lateness below one period. The rule is
  `J + D ≤ (factor − 1) × X + consumer allowance`. Each sample that may be
  missed with no `Stale` report costs one more period of factor.

To choose the values:

1. Measure the scheduling error `J` of the producer's timer on the target
   platform. Give it to the producer margin for a range signal, or to the factor
   for a periodic signal.
2. Measure the delay `D` from the producer's stamp to the consumer's read. Give
   it to the consumer allowance.
3. Prefer the floor for a short bound, because delay and scheduling error do not
   grow with the bound, and the ratio for a long bound.

A single factor is the wrong shape for a periodic signal: `@10ms` gives 20 ms,
which one 10 ms scheduling error plus a transport delay passes, while `@1s`
reports a dead producer after 2 s. The factor is slack that scales with the
period, and the allowance has a floor that does not, so a program may need both.

The next snippet is an illustration, not compiled. It relaxes the consumer on a
slow platform: the producer takes a larger margin, the runtime takes a larger
allowance, and one consumer takes a larger factor. `signal::<M>` replaces the
tolerance for the one signal that the generated marker type `M` names:

```rust,ignore
use ridl_rt::contract::Tolerance;
use ridl_rt::sample::Duration;
use ridl_rt_timed::{ConsumeExt, ConsumeOptions, TimingOptions};

// The margin floor is 20 ms, capped at half of `max`.
let options = TimingOptions::default().margin_floor(std::time::Duration::from_millis(20));

// The loopback applies an allowance of at least 15 ms to every signal it reads.
let platform = Tolerance::DEFAULT
    .allowance_floor(Duration(15_000))
    .expect("a floor that is not negative");
loopback.set_tolerance(platform);

// One consumer waits for three periods of a strict signal, plus the allowance.
let slow_link = Tolerance::DEFAULT
    .periodic_factor(3.0)
    .expect("a factor of at least 1");
let consumer = port
    .consume_with::<api::Cabin>(ConsumeOptions::default().tolerance(slow_link))
    .expect("the port accepts the subscriptions of the interface");
```

A signal of a nested instance takes its own entry. `signal_in::<M, N>` names the
instance with an `ridl_rt::contract::Instance<N>`, where `N` is the marker type
of the nested member, and the entry applies to that instance only: another
instance of the same member, and the signal of the interface that has the same
ordinal, keep the tolerance they would take without it. For the interface
`Screen` whose nested member `slots` nests `Widget`:

```rust,ignore
use ridl_rt::contract::{Instance, Tolerance};
use ridl_rt::sample::Duration;
use ridl_rt_timed::ConsumeOptions;

let first = Instance::<ScreenSlots>::new(0).expect("slots has an instance 0");
let tolerance = Tolerance::DEFAULT
    .allowance_floor(Duration(40_000))
    .expect("a floor that is not negative");
let options = ConsumeOptions::<Screen>::default()
    .signal_in::<WidgetLevel, _>(first, tolerance);
```

As built: `Loopback` of `ridl-loopback` holds a default tolerance, a tolerance
for one interface and an override for one signal; `Node` holds a default
tolerance and an override for one signal. Both apply them to a read;
[their design](../design/ridl-loopback.md#the-tolerance-of-a-read) gives the
lookup order. The consumer of `ridl-rt-timed` takes the tolerance from the port.
The WebSocket server of `ridl-transport-ws` takes a tolerance in its `Config`
for the signals it provides. The producer side takes its margin from
`TimingOptions`, and from `MemberMargins` for one member. The time to live of an
event does not change with a tolerance. The language has no syntax for these
values, and neither `ridl.toml` nor the deployment descriptor holds them.

### When a component has no attach table

A component has a marker type and an attach table only when every interface that
it provides or requires has a generated Rust type, which is a descriptor that
implements `ridl_rt::contract::Interface`. When one of its interfaces has none,
the module holds no marker type for the component, and the build raises the lint
`component-not-attachable` (RSDL-808), which names the component and the
interface. One kind of interface has no generated Rust type: one that the Rust
backend skips because its face cannot carry it, whether it is declared with
`interface` or is the inline body of a `service`. The backend leaves a note
named `__RIDL_NO_FACE_<Name>` in the generated file of its package, with the
reason. An inline service that the face can carry has a descriptor named by the
service's declared name, as a declared interface with the same body has, so a
component that uses it gets its table.

A build whose `[backend.rust]` table names no `encodings` generates no
descriptor at all, so it gets no marker type and raises no warning. The lint is
raised only when the table names at least one encoding, whether or not an
interface of the crate has a generated type.

To get the table, repair the reason that the note gives, so that the interface
gets a generated type. For a component that nothing attaches to from Rust, set
the lint to `allow` in `[lints]`. Set it to `deny` to make it an error, which
stops the build before it writes any artifact, as for every other lint. The
[lints page](lints.md) lists the lint.

## The face

Each interface module holds the parts its own interactions and its nested
members need:

| Item                | Present when the interface carries                | Used by                                           |
| ------------------- | ------------------------------------------------- | ------------------------------------------------- |
| `Client`            | any interaction                                   | the consumer: reads, subscriptions, calls         |
| `Publisher`         | a signal or an event                              | the producer: publishes values, raises events     |
| `Provider` (trait)  | a command or a query                              | the provider: the application implements it       |
| `serve`             | a command or a query                              | the provider: settles the calls waiting on a port |
| `Event` (enum)      | an event                                          | the consumer: one variant per event               |
| `blocking` (module) | an event, a command or a query with a plain reply | a thread that waits: the available blocking calls |

A nested member counts with the interactions of its interface: an outer
interface whose nested member's interface carries a signal, an event or a call
gets the items of this table that those interactions give, beside the items of
its own interactions. So an interface whose only member is a nested member of a
signal-only interface gets a `Client` and a `Publisher`, and no `blocking`
module. A nested member whose interface has a stream query alone gives the outer
interface a `blocking` module with `serve`, and its accessor returns the async
client. [Nested interface members](nested-members.md#what-is-generated) shows
what each item gains for an instance.

An interface that carries only `fixed` declarations gets no face module, and
neither does an `internal` interface, whose descriptors are crate-visible (the
[design record][consumer-face] gives the reason). A signal-only interface gets a
`Client` and a `Publisher` and no `blocking` module, because a signal read
returns at once. Stream members have no blocking client methods. An interface
with only streamed replies, including duplex queries, gets no `blocking` module,
unless a nested member's interface has an event or a call. An upload command or
an upload query with a plain reply adds blocking `serve`, but no blocking client
method. Where the module is emitted, it has a blocking `Client` only when the
interface also has a signal, an event or a plain call.

A `service` with an inline body gets the same descriptor and face as an
`interface` with that body, named by the service's name: `service Panel { ... }`
gives the descriptor `Panel` and the module `panel`, and `Interface::NAME` is
`"Panel"`. A `service` that lists interfaces (`service Control: Cabin, Horn`)
adds no item, because each listed interface has its own. With `codec = true`,
the TypeScript backend also treats an inline body as an interface of the
service's name: the codec module holds the table `Panel` and, when a member has
a method or an accessor, the class `PanelClient`.

An interface the face cannot carry gets none of these items and no interaction
descriptor. In their place, the package module holds a `__RIDL_NO_FACE_<NAME>`
constant whose documentation names the interface (the service, for an inline
service body) and the reason; the [CLI reference](cli-reference.md#ridl-build)
lists the cases.

A call always sends one named type. A command or query with exactly one
parameter of a named type sends that type. Any other parameter list gets an
argument struct that the compiler names `<Interface><Call>Params`, with one
field per parameter in declaration order, each carrying the parameter's
documentation. A call with no parameter sends the same kind of struct with no
field. A query whose reply is a tuple, or that declares no return type, gets a
reply struct named `<Interface><Call>Reply` in the same way. These structs are
generated types of the package module, and the face methods take and return them
like any other payload. For an inline service body the compiler names them from
the service's global name in the same way: the call `getBounds` of the service
`HvacCabin` in package `veh.cluster` gets the argument struct
`VehClusterHvacCabinGetBoundsParams`. The wire backends emit the matching
positional `.proto` messages and `.fbs` tables under the names assigned by
lowering. When an induced payload has no finite bound in an encoding the
manifest names — no finite FlatBuffers bound under `flatbuffers`; no finite
proto3 bound, or a member proto3 cannot represent, under `proto3` — its
interface is skipped with the refusal constant described above rather than
emitting a descriptor that names a missing codec.

The face opens no socket and holds no runtime. Each `Client`, `Publisher` and
`serve` runs over a _port_ that the application passes in, and a port comes from
a runtime. The one runtime in this repository is `ridl-loopback`, which connects
the faces of one process to each other. The cabin program binds every face to
it:

```rust,noplayground
{{#include ../../examples/cabin/consumer/src/main.rs:bind}}
```

`CATALOG` is a constant of the program that holds the catalog the face was
generated from, read from `<api::Cabin as Interface>::CATALOG`. Binding a face
compares the port's catalog with it, and panics when they differ; see
[Failures](#failures). `CLIENT_TIMEOUT` is a `Duration` the program declares,
and `with_timeout` comes from the `Timeout` trait of the prelude.

### Implementing the provider

The application implements one method per command and per query. A command's
method returns nothing, and a query's method returns the reply type:

```rust,noplayground
{{#include ../../examples/cabin/consumer/src/main.rs:provider}}
```

The method is called only with a request that passed every check: the payload
verified, its typl constraints hold, and its `require` clauses are true. For a
query, `serve` evaluates the `ensure` clauses on the reply before it sends it.
The provider does not repeat those checks.

### Contract clause translation

The Rust backend reads the checked expression tree. It translates `&&`, `||`,
`!` and the six comparisons `<`, `<=`, `>`, `>=`, `==` and `!=` where the
operand types allow them. Boolean operators preserve grouping, evaluate from
left to right and short-circuit. Several clauses of one kind form a conjunction
with each clause grouped separately.

A comparison must read the single non-stream parameter, the query's `result` or
a field of its result tuple. The other side can be another such read, a signed
numeric or boolean literal, a local constant or a local enum member. A boolean
read can stand alone. A parameter or result can use a scalar from another
package if the backend receives that package, as `ridl build` does.

The runtime operand determines how to read a constant, including an alias
without a declared type. Integers use `i64` and floats use `f64` regardless of
wire width. Distinct named numeric types do not unify in the checker. The
backend refuses mixed integer and float reads. An integer bound on a float
follows the same exact rounding rule as a decimal. An integer read requires a
bound that represents an exact `i64`. Enum equality uses the integer within the
enum type, including unknown values of an open enum.

A signal, a foreign name outside the scalar exception, `Duration`, arithmetic, a
parameter of a call with several non-stream parameters, an optional value, a
comparison of a value with itself, a negated or compound operand of a
comparison, and a constant or literal used as a predicate are unsupported. One
unsupported expression anywhere in a clause excludes the whole interface and its
descriptors. The generated note gives the reason. Two kinds of clause are not
translated, so they are not evaluated and exclude nothing: an `ensure` on a
streamed reply, and any clause of a call that has no generated `Command` or
`Query` implementation because of its streams.

For a bound on the left the backend reverses the comparison first, so `0.1 <= x`
uses the bound for `x >= 0.1`. Negation applies after rounding. The following
rules apply equally to constants and literals.

Float comparisons follow the exact rational semantics of
[expr-core section 7](reference/expr-core.md#7-evaluation-domains). For literals
whose exact value is at or below `f64::MAX` in magnitude, `<=` and `>` use the
largest finite binary64 value at or below the exact decimal literal; `>=` and
`<` use the smallest finite binary64 value at or above it. This preserves the
comparison for every finite stored `f64`. For example, `x <= 0.1` uses
`x <= 0.09999999999999999`, so the binary64 value written as `0.1f64`, which is
above the exact tenth, fails the clause. NaN fails every comparison except `!=`,
so it satisfies `!(x > 0.1)` and fails `x <= 0.1`. Exactly representable
literals are printed in the shortest form that reads back as the same binary64,
which is always a Rust literal (`0.5` stays `0.5`, `100` becomes `100.0`, and a
spelling only hand-built IR can carry, such as `+0.5` or `.5`, becomes `0.5`).
An exact zero is printed as `0.0`, which every comparison treats like `-0.0`. An
inexact literal on `==` or `!=` is refused because no binary64 value equals it.
A source literal above that limit is refused at compile time with RIDL-306
([expr-core §5.3](reference/expr-core.md#53-operator-rules)). For float
subjects, an out-of-range literal in hand-built IR is refused by the backend
during generation. Exponent spellings occur only in hand-built IR; a literal
whose exponent cannot be read or has magnitude above 10000 is also refused
during generation. This adds no runtime infinity check.

## Async calls

The `Client` methods for a command and a query, `next_event`, and `serve` each
return a named future. The futures are executor-agnostic: they take no
dependency on an async runtime, and any executor can poll them. A call is sent
when the method runs, not when its future is first polled.

Inside an async function, the calls read like this. This snippet is an
illustration and is not compiled; `port` and `handler` stand for ports a runtime
gives the application, and `provider` for a value that implements
`cabin::Provider`:

```rust,noplayground
// Illustration: any executor polls these futures.
let mut client = cabin::Client::new(port);
client.set_level(api::Level::new(42).expect("in range")).await?;
let average = client.average(api::Window::new(10).expect("in range")).await?;

// On the provider side, `serve` settles calls until the handler port fails.
// Its output is `Result<Infallible, ProviderError>`: it never resolves to `Ok`.
let failure = cabin::serve(handler, &mut provider).await;
```

No executor is required either. The cabin program polls the same futures by
hand, the way a frame loop does. `cx` is a `Context` built from the waker
`ridl_rt::task::noop_waker()`, and `poll_once` is a function of the program that
polls a future once with it:

```rust,noplayground
{{#include ../../examples/cabin/consumer/src/main.rs:async-command}}
```

`ridl_rt::task` exists only under `ridl-rt`'s `std` feature, which the generated
crate's own `std` feature turns on. A frame loop built without it uses
`core::task::Waker::noop()` instead, which Rust 1.85 and later provide.

A `serve` future settles at most 32 calls in one poll. When it reaches that
limit, it wakes its own waker and returns `Pending`, so that an executor can run
other tasks before it polls the `serve` future again. Under `noop_waker` that
wake is lost, so a frame loop that polls once per frame settles at most 32 calls
per frame.

The future of a command or a query call, and the `serve` future, panic when they
are polled again after they resolved. The `next_event` future does not: polled
again, it waits for the next occurrence.

## Blocking calls

The `blocking` module holds the same `Client` and `serve` for code that waits on
a thread instead of polling. Each blocking call is `ridl_rt::task::block_on`
over the async call, so the two forms cannot differ in what a call does; the
blocking form only adds the wait and a timeout.

A blocking client takes its timeout with `with_timeout` (or `set_timeout`). The
default is no timeout. A call returns its outcome, or the timeout result when
the timeout passes first. A signal read and a `subscribe_*` call return at once,
as in the async client.

Blocking `serve` takes the handler, the provider and an optional timeout. It
returns `Ok(())` when the timeout passes, so a thread that also does other work
can call it in a loop. `SERVE_PASS` is a `Duration` of 50 ms the program
declares:

```rust,noplayground
{{#include ../../examples/cabin/consumer/src/main.rs:serve-loop}}
```

The cabin program runs that loop on a second thread and calls the blocking
client on the first. `DoneOnDrop` is a type of the program that sets `done` when
it is dropped, so that the serving loop also ends when the first thread panics:

```rust,noplayground
{{#include ../../examples/cabin/consumer/src/main.rs:blocking-command}}
```

With no timeout, a blocking call returns only with its outcome, blocking
`next_event` only with an event or a read failure, and blocking `serve` only
with a failure. At the timeout, blocking `next_event` returns `Ok(None)`.

## Converting a payload between encodings

With `[backend.rust] transcode = true` in the manifest, the generated crate
carries one function for each ordered pair of distinct encodings that
`[backend.rust] encodings` lists, on each payload type that has a `Payload`
implementation under both. The manifest must list at least two encodings.

```toml
[backend.rust]
encodings = ["flatbuffers", "proto3"]
transcode = true
```

The function is named `transcode_<s>_to_<d>`, where `<s>` is the source encoding
and `<d>` the target, spelled as in the manifest with `-` replaced by `_`. For a
type `Speed` the crate holds:

```rust,ignore
impl Speed {
    pub fn transcode_flatbuffers_to_proto3<'o>(
        bytes: &[u8],
        out: &'o mut [u8],
    ) -> Result<
        ridl_rt::payload::Ref<'o, Self, ridl_rt::encoding::Proto3>,
        ridl_rt::payload::TranscodeError,
    >;
    pub fn transcode_proto3_to_flatbuffers<'o>(/* the same parameters */)
        -> Result</* a Ref in the FlatBuffers encoding */, /* the same error */>;
}
```

The function verifies `bytes` under the source encoding, decodes the value, and
encodes it under the target encoding into `out`. It calls
`ridl_rt::payload::transcode`, which allocates no buffer of its own; the type's
`decode` may allocate, as for a `string` field. An `out` that is too small is
`TranscodeError::Encode` with `EncodeError::Capacity`, and bytes that do not
verify are `TranscodeError::Verify`. A function exists only where the type has a
`Payload` implementation under both encodings of the pair.

A podbuf buffer starts on an 8-byte boundary. A caller passes an `out` for a
podbuf target, and `bytes` for a podbuf source, that starts on one: the type's
`<T as Payload<Podbuf>>::BUFFER` is an `Aligned` array, and
`ridl_rt::podbuf::Aligned` wraps any other array. An `out` that is not aligned
is `EncodeError::Unaligned`, and `bytes` that are not aligned do not verify. A
map is written in key order, so a value whose map is in another order decodes
from a podbuf source in key order.

## Cargo features

The generated `Cargo.toml` declares three features; `std` and `validate-pattern`
are on by default and `debug` is off:

| Feature            | Enables                                                                                                                                                                                                                    |
| ------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `std`              | The `blocking` module of every face, the `Timeout` trait in the prelude of each interface that has a `blocking` module, and `ridl-rt/std`. With it off, only the async face remains.                                       |
| `validate-pattern` | The check of a typl `matches` pattern in a constructor, through the `regex` crate. With it on, the crate links the standard library. With it off, `new` does not check patterns; range and length checks are not affected. |
| `debug`            | `ridl-rt/debug`, and nothing else: the twin and the listener identities of `ridl_rt::contract::InstanceNo`. The generated constants stay positive.                                                                         |

With `std` and `validate-pattern` both off, the generated crate and `ridl-rt`
are both `no_std` and build for a target that has no standard library. Its
`lib.rs` declares this with
`#![cfg_attr(not(any(feature = "std", feature = "validate-pattern")), no_std)]`.
The crate still needs an allocator: under the same condition its `lib.rs` links
`alloc` under the name `std` (`extern crate alloc as std;`), because the package
files name `::std::string::String` and `::std::vec::Vec` for strings, bytes,
arrays and maps, and `::std::boxed::Box` for the slot of a running stream or
upload in the server object of a face. Single-file mode writes no `lib.rs`, so
the crate that includes the file decides. A crate that is always `no_std`
declares `extern crate alloc as std;` in its own root. A crate that is `no_std`
only under a condition declares it under the same condition: where the alias is
declared, `::std` names `alloc`, so a path that only the standard library has,
such as `::std::sync::LazyLock`, no longer resolves.

The generated file tests `feature = "std"` and `feature = "validate-pattern"`
with `#[cfg]`, so a crate that includes it declares both features in its own
`Cargo.toml`, with `std` forwarding to `ridl-rt/std` and `validate-pattern`
enabling its `regex` dependency. Without the declarations, rustc reports
`unexpected_cfgs` for each test, and the code under it is left out.

A target where `regex` is too large, or one that does not need the blocking
face, turns the defaults off and selects what it needs. This `Cargo.toml`
fragment is an illustration and is not compiled:

```toml
[dependencies]
veh_cabin = { path = "generated", default-features = false }
```

The generated crate depends on `ridl-rt` with one feature per encoding that the
manifest names under `[backend.rust] encodings` — `flatbuffers`, `proto3`,
`podbuf`, or a combination, which the codecs need — and no feature for a
types-only build. An application that names `ridl-rt` itself, for example to use
`ridl_rt::task::noop_waker` or the error types, selects from its features:

| `ridl-rt` feature | Default | Enables                                                                                                                                                                           |
| ----------------- | ------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `flatbuffers`     | off     | The `flatbuffers` module the generated codec calls.                                                                                                                               |
| `std`             | off     | The standard library; the `task` module: `block_on`, `noop_waker` and `flag_waker`; the `face::Timeout` trait; and the propagation hook of the `trace` module, `set_propagation`. |
| `proto3`          | off     | The `proto3` module the generated proto3 codec calls.                                                                                                                             |
| `podbuf`          | off     | The `podbuf` module the generated podbuf codec calls: the preamble check, the in-place reads, the writer and the `Aligned` buffer type.                                           |

`ridl-rt` has no dependency in any feature combination. It builds for `wasm32`,
and its minimum Rust version is 1.88. The generated crate declares edition 2021
and `rust-version = "1.88"`, and builds with Rust 1.88 or later with every cargo
feature on or with default features off. To keep Rust 1.88, resolve its
dependencies as [Stability](stability.md) describes. When you build the
generated crate as its own workspace root, its edition 2021 selects resolver 2,
which by default does not read `rust-version`. Resolve with
`CARGO_RESOLVER_INCOMPATIBLE_RUST_VERSIONS=fallback`; cargo then selects the
dependency releases that Rust 1.88, the manifest's `rust-version`, supports, as
`just compat-check` does.

### The `wasm-exports` feature

With `[backend.rust] wasm = true` in the manifest, or `codec = true` on another
backend table, which implies it, the generated `Cargo.toml` declares a third
feature, `wasm-exports`, off by default, which turns `std` on. It compiles the
exports of the crate's `wasm` module when the target is `wasm32`, and nothing on
any other target. The manifest declares no crate type, so a Rust program that
depends on the crate links no export. The WebAssembly module is built from the
crate's directory with:

```sh
CARGO_PROFILE_RELEASE_OPT_LEVEL=z CARGO_PROFILE_RELEASE_LTO=true \
CARGO_PROFILE_RELEASE_PANIC=abort \
cargo rustc --release --target wasm32-unknown-unknown --crate-type cdylib \
  --features wasm-exports
```

The module exports `ridl_alloc`, `ridl_free`, `ridl_catalog_hash`, `ridl_verify`
and `ridl_type_id`. `ridl_type_id` returns the type id of a payload type named
by its qualified name. It returns -1 for a name the list does not hold, an empty
name, bytes that are not UTF-8, a null pointer with a length, a length above
`isize::MAX`, and a pointer and length whose sum overflows the address space. A
range past the end of the module's memory traps, as any read past it does.

The three variables are the recommended size settings, and `cargo` reads them
from the environment. The module is
`target/wasm32-unknown-unknown/release/<crate name>.wasm`.

## Failures

A call reports its failure as a value. `ClientError`, `CallError`, `Contract`,
`Transport` and `ProviderError` are in `ridl_rt::error`; the port errors, such
as `SendError` and `ReadError`, are in `ridl_rt::port`.

A command or query call resolves to `Result<_, ClientError>`:

- **`ClientError::Send`** — the call was not sent. A `require` clause that is
  false is reported here, as `SendError::Contract(PreconditionFailed)`, because
  the client evaluates the `require` clauses before it sends anything.
- **`ClientError::Call`** — the call was sent, and its outcome is a failure.
  `CallError::Contract` is a contract error the provider side reported:
  `InvalidValue` (the payload breaks its typl constraints),
  `PreconditionFailed`, `ContractBroken` (an `ensure` clause is false) or
  `UnknownInteraction` (the peers disagree on an interface number or an
  ordinal). `CallError::Transport` is an infrastructure failure: `Timeout`,
  `Undelivered`, `Down`, `Corrupt` or `Busy`.
- **`ClientError::Read`** — the port failed while the reply was read.

A sent call resolves only to the outcome its port returns. The future gives the
port the call's deadline, the member's `max` counted on the port's clock from
the moment the method ran, and the port reports a lost call as
`Transport::Undelivered` for a command and `Transport::Timeout` for a query. It
reports it when it decides that the call is lost, which is never before the
deadline and can be later, and a call whose outcome the port has is never
replaced by the expired one. A call that was not sent before its deadline
resolves to `ClientError::Send(SendError::Busy)`. The manual clock that
`Loopback::new` starts with moves only when the program calls
`Loopback::advance`, and `ridl-loopback` expires a call only when the call is
read after its deadline, so over it a call that is never served resolves only
when the program advances the clock past the deadline and the call is polled
again; the blocking client does that only at its own timeout.

A signal read returns `Result<Sample<T>, ReadError>`. `serve` resolves to
`ProviderError::Serve` when the handler refuses the interface's members, which
it reports on the first poll, and to `ProviderError::Claim` when the handler
port fails while a call is read. The calls it settled before a failure stay
settled.

**A catalog mismatch panics.** Binding a `Client` or a `Publisher`, and starting
`serve`, compare the port's catalog — the unit name and the catalog hash — with
the `CATALOG` the face was generated from. When they differ, the face was
generated from a different version of the unit than the one the runtime serves,
and the bind panics with a message that names the interface and both catalogs. A
program that must not panic compares the two itself before it binds. This
snippet is an illustration and is not compiled; `port` stands for the port the
program is about to bind:

```rust,noplayground
use ridl_rt::contract::Interface; // carries `CATALOG`
use ridl_rt::port::Attached;      // carries `catalog()`

if port.catalog() != <api::Cabin as Interface>::CATALOG {
    // refuse the port
}
```

The catalog and its hash are described in
[The catalog descriptor](catalog-descriptor.md).

## TypeScript

`ridl build --emit typescript` writes the domain types of a package as one `.ts`
file: branded scalars, interfaces, enums, enum sets, discriminated unions and
init functions. This domain module has no interaction face or feature selection.
The TypeScript emit refuses some names that the Rust, proto and FlatBuffers
emits accept, such as a struct named `new` or, with the codec, a field named
`pack` or a struct `X` beside a struct `XT`, because the generated TypeScript
would not type-check; [the codec table record][codec-table] lists them under
"Refused names". The optional codec module also emits a client class for each
interface that has a member with a method, with methods for its commands,
queries, signals, events and supported stream members, and with an accessor for
each nested member whose interface has a client class. An `internal` interface
and an interface with no such member and no such accessor get no class. A
`fixed` member, and a few signals and queries, have a table entry and no method;
[the codec table record][codec-table] lists them.

A workspace that declares a `system` also writes `__ridl_instances.ts`, which
exports an `instances` object with `as const` literal types. Import it from that
file to read a number such as `instances.veh.adas.cruise.PRIMARY`. It is written
even when the codec option is off. The
[deployment descriptor record](../design/deployment-descriptor.md#identifying-an-instance)
defines the names, numbers and documentation shared with the Rust `instances`
module. A build without a system removes an earlier generated instances file; a
hand-written file of that name is preserved and refused when a system would
overwrite it. A standalone file with the stem `__ridl_instances` is refused when
TypeScript emission is requested because the stem is reserved for the generated
instance constants.

With `[backend.typescript] codec = true` it also writes `<base>.codec.ts`, for
every package that gets a codec module (a payload root with a codec, a supported
stream interaction, or a nested interface of another package): one
`encode<Name>` and one `decode<Name>` function per payload type, which take and
return the plain objects of `<base>.ts` and call the object API that `flatc`
generates; one table per interface or inline service body (named by the
service), which gives each interaction its interface number, its ordinal, its
kind and the functions of its payloads; a client class, `<Interface>Client`, for
each interface that has a member with a method or a nested member with an
accessor, and stream metadata for supported stream interactions; for a package
with a signal that has a table entry, `signalChecks(codec)`, which returns one
`SignalCheckEntry` of `@driftsys/ridl-runtime` per signal that has a table
entry, and one more for each instance of a nested member whose interface has
such a signal, for a program that uses the transport without a client class; and
the catalog's name and hash, the payload type names and the rule texts that the
wasm codec takes at load. `ridl` does not run `flatc`. For a package with two or
more name components, build the files in two steps:

```sh
ridl build --emit typescript --emit flatbuffers --out-dir <out-dir>
flatc --ts --gen-object-api -o <out-dir> <out-dir>/<base>.fbs
```

For a package with two or more name components, the codec file imports `flatc`'s
output from `./<package path>.js` (for `veh.cabin`, `./veh/cabin.js`), so
`flatc`'s `-o` is the directory of the TypeScript files, as above. For a
single-component package, it imports `./flatc_out/<package>.js` and keeps the
domain import at `./<package>.js`. Run `flatc` with its output under
`flatc_out/` so it does not overwrite the domain module. For package `single`:

```sh
ridl build --emit typescript --emit flatbuffers --out-dir <out-dir>
mkdir -p <out-dir>/flatc_out
flatc --ts --gen-object-api -I <out-dir> -o <out-dir>/flatc_out <out-dir>/single.fbs
```

When a payload type of an interaction is a named scalar or an enum set of
another package (`ridl.std.Name` as the request of a query, for example), the
codec file goes through that package's own codec file, `<package>.codec.ts`,
which the build writes beside it; `flatc` then runs on that package's schema
too, with the output directory chosen by its package name. When both packages
have two or more components, one run covers both:

```sh
flatc --ts --gen-object-api -o <out-dir> <out-dir>/<base>.fbs <out-dir>/<package>.fbs
```

When the other package has one name component, its codec file imports its barrel
from `./flatc_out/<package>.js`, so its schema needs a run of its own with
`-o <out-dir>/flatc_out`, as for a single-component package above.

A package with no payload root with a codec, no supported stream interaction and
no nested interface of another package gets no codec file; `ridl.std` gets one
only when a codec file imports its module. The converters cover every typl kind:
a union by its `kind` and `value`, a tuple by its named fields, an array, a map
by its entries, an optional field (absent when the buffer leaves it out; an
optional array, bytes or map field reads back as empty, because the object API
cannot leave a vector out of the buffer), and an induced tuple of an
interaction, which the codec file exports as an `interface`
(`export type X = Record<string, never>` for one with no field). An optional
array element, map key or map value is refused, as the Rust codec refuses it. A
named scalar converts through `make<Name>Unchecked` of its domain module when
that module has one, and by a type assertion otherwise; this holds for a named
scalar of another package too. An enum set of another package through a checking
function of the file. A payload type of another package that is a named scalar
or an enum set goes through that package's own codec file; a payload type that
reaches a struct, a union or an enum of another package is refused with an error
that names both. An internal payload type has no `encode`/`decode`, because
`<base>.ts` does not export its type.
[The codec table design record][codec-table] gives the rules in full.

### Calling generated clients

Each interface that has a member with a method, or a nested member with an
accessor, has a client class, `<Interface>Client`, in the codec module. The
inline body of a `service` counts as an interface named by the service:
`service Climate { ... }` gives `ClimateClient`. A program loads the wasm codec,
connects a transport, and binds the class to both with
`<Interface>Client.bind(port, codec)`. The port is any object that implements
the consumer ports of `@driftsys/ridl-runtime` that the interface's members
need: `Caller` for a command or a query, `SignalReader` for a signal,
`EventSource` for an event and `StreamCaller` for a stream member. An interface
with only signals binds over a port that implements `SignalReader` alone. The
`Session` of `@driftsys/ridl-transport-ws` implements all four. Neither the
generated module nor the runtime depends on the WebSocket package.

`bind` throws `CatalogMismatch` when the catalog hash of the port or of the
codec is not the hash the module was generated with, and `UnknownPayloadType`
for a payload type the wasm module does not know. It registers the check of each
signal with the port, so the program does not pass `signalChecks(codec)` to
`connect`. A program never encodes, decodes or addresses a member by number: the
client encodes and verifies a request before it sends it, and verifies a reply
before it decodes it.

For the cabin example, whose interface `Cabin` declares the signal
`temperature`, the event `warning`, the command `setLevel` and the query
`average`, the class has these methods. The executable version is
`examples/cabin/web/main.ts`:

| Member               | Methods                                                                                                |
| -------------------- | ------------------------------------------------------------------------------------------------------ |
| command `setLevel`   | `setLevel(level, opts?): Promise<void>`                                                                |
| query `average`      | `average(window, opts?): Promise<Average>`                                                             |
| signal `temperature` | `subscribeTemperature(opts?)`, `temperature()`, `readTemperature(opts?)`, `watchTemperature(listener)` |
| event `warning`      | `subscribeWarning(opts?)`, and one `onEvent(listener)` for the interface                               |

```typescript
import { loadCodec } from "@driftsys/ridl-runtime";
import { connect } from "@driftsys/ridl-transport-ws";
import {
  Cabin, CabinClient, CATALOG_HASH, CATALOG_NAME, PAYLOAD_TYPES, RULES,
} from "./generated/veh.cabin.codec.js";
import { makeLevel, makeWindow } from "./generated/veh.cabin.js";

const codec = await loadCodec(
  await Deno.readFile("./generated/veh_cabin.wasm"),
  { catalogHash: CATALOG_HASH, payloadTypes: PAYLOAD_TYPES, ruleText: RULES },
);
const session = await connect("ws://127.0.0.1:8080", {
  catalog: { name: CATALOG_NAME, hash: CATALOG_HASH },
  encoding: "flatbuffers",
  interfaces: [Cabin],
});
const cabin = CabinClient.bind(session, codec);

await cabin.setLevel(makeLevel(42));
const average = await cabin.average(makeWindow(10));

await cabin.subscribeTemperature({ bound: 1000 });
const stop = cabin.watchTemperature((sample) => {
  console.log(sample.provenance, sample.value);
});
console.log(cabin.temperature().value); // the held sample, at once
stop();

await cabin.subscribeWarning({ bound: 1000 });
cabin.onEvent((event) => {
  if (event.occurrence.value) console.log(event.event, event.occurrence.value);
});
session.close();
```

**Calls.** A command or query method takes the declared parameters in order,
typed with the types of `<base>.ts`, and `opts` (`bound` in milliseconds, and
`signal`, an `AbortSignal`). When the member declares a maximum response time
inside the range of a port bound, `opts` is an optional `Partial<CallOptions>`
and `bound` defaults to it (50 ms for `setLevel`, 200 ms for `average`);
otherwise `opts` is a required `CallOptions` with a required `bound`, and a
missing one is a type error. Aborting `opts.signal` rejects the call with the
signal's reason, and a provider that already received a command may still run
it. A request that fails verification rejects with a `CallError` of the category
`contract` and sends nothing; a reply that fails it rejects the same way, or
with `corrupt` for malformed bytes. Any other failure is the port's `CallError`,
unchanged. The client does not check `require` clauses; the provider checks them
and answers `contract`.

**Signals.** A `Sample` is `provenance` (`init`, `live` or `invalid`),
`envelope`, `value` and, when a payload was refused, `detected`. `value` is
never absent: under `init` and `invalid` it is the last good value, or the
type's `init<Name>()` value when there is none. `temperature()` returns the held
sample at once and returns the init sample before the first publish;
`readTemperature` waits for the next publish; `watchTemperature` calls the
listener for every accepted publish and returns the function that removes it.
`subscribeTemperature` rejects with a `CallError` of the category `down` when
the session has ended. The client has no method that unsubscribes a signal; call
`session.unsubscribe(iface, ord)` on the session, which also clears the held
sample.

**Events.** `onEvent` registers one listener for every subscribed event of the
interface and delivers a union discriminated by `event`. An occurrence that the
port or the verification refused has `detected` set and no `value`. The client
has no method that unsubscribes an event; call `session.unsubscribe(iface, ord)`
on the session.

**Nested members.** The class of an interface that nests another interface has
an accessor for each nested member whose interface has a client class: `slot0()`
for the named form, and `slots(index)` with the static count
`ScreenClient.SLOTS` for the indexed form. Each returns the nested interface's
own client class, which addresses its instance by number.
[Nested interface members](nested-members.md#what-is-generated) shows the calls
and the events.

[The codec table design record][codec-table] gives the rules in full.

### Calling generated streams

A stream member is a method of the interface's client class,
`<Interface>Client`, named as the member is declared. The method takes the
non-stream parameters in declaration order and `{ bound: number }` options, in
milliseconds. As for a call, the bound defaults to the maximum response time
that the member declares, and `opts` is optional then; a member with no usable
maximum requires `opts.bound`. For a reply stream the bound starts at the
request and ends at the first element or at the end of the stream, not at the
end of the transfer; for a query with an upload and a plain reply it starts when
the upload closes, and for a command with an upload it ends when the provider
accepts the command. A stream method does not read an abort signal, and a stream
ends when its reader is cancelled or its upload is aborted. Load the matching
wasm codec and connect the byte transport, then bind the client to the transport
and the codec with `<Interface>Client.bind(port, codec)`. The port is a
`StreamCaller` of `@driftsys/ridl-runtime`. Generated code and the runtime do
not depend on the WebSocket package; its `Session` is a `StreamCaller`.

For the document example, `docs.fetch` returns `ReadableStream<Uint8Array>`,
`docs.chunks` returns `ReadableStream<DocChunk>`, `docs.put` returns
`{ upload: WritableStream<Uint8Array>, accepted: Promise<void> }`, and
`docs.exchange` returns
`{ upload: WritableStream<DocChunk>, stream: ReadableStream<DocChunk> }`. The
following TypeScript illustration assumes the generated files, wasm and a
running document server; the executable version is
`examples/docstore/web/main.ts`:

```typescript
import { loadCodec } from "@driftsys/ridl-runtime";
import { connect } from "@driftsys/ridl-transport-ws";
import {
  CATALOG_HASH, CATALOG_NAME, PAYLOAD_TYPES, RULES, DocStore, DocStoreClient,
} from "./generated/docstore.api.codec.js";
import type {
  ChunkIndex, DocBlock, DocChunk, DocId, DocSize,
} from "./generated/docstore.api.js";

const codec = await loadCodec(
  await Deno.readFile("./generated/docstore_api.wasm"),
  { catalogHash: CATALOG_HASH, payloadTypes: PAYLOAD_TYPES, ruleText: RULES },
);
const transport = await connect("ws://127.0.0.1:8080", {
  catalog: { name: CATALOG_NAME, hash: CATALOG_HASH },
  encoding: "flatbuffers",
  interfaces: [DocStore],
});
const docs = DocStoreClient.bind(transport, codec);
const id = "manual" as DocId;
const opts = { bound: 1000 };
const bytes = new Uint8Array([1, 2, 3]);
const put = docs.put({
  name: id, size: BigInt(bytes.length) as DocSize,
}, opts);
await put.accepted;
const writer = put.upload.getWriter();
await writer.write(bytes);
await writer.close();
writer.releaseLock();

// This provider waits for explicit upload end before exposing committed data.
for await (const chunk of docs.fetch(id, opts)) {
  console.log(chunk);
}
for await (const chunk of docs.chunks(id, opts)) {
  console.log(chunk.index, chunk.data);
}

const exchange = docs.exchange(id, opts);
const sending = (async () => {
  const writer = exchange.upload.getWriter();
  const chunk: DocChunk = {
    index: 0 as ChunkIndex, data: bytes as DocBlock,
  };
  await writer.write(chunk);
  await writer.close();
  writer.releaseLock();
})();
for await (const echo of exchange.stream) console.log(echo.index);
await sending;
transport.close();
await transport.closed;
```

A query with an upload and a plain reply instead returns
`{ upload: WritableStream<T>, reply: Promise<R> }`. The generated method
verifies that reply before decoding it. `accepted` acknowledges command
acceptance; `writer.close()` confirms local upload transmission. Neither proves
that the provider has consumed the upload's explicit end. A provider-specific
completion barrier is needed when subsequent work depends on consumption; the
document provider makes fetch/chunks wait until the upload is committed.

Named elements are verified by wasm before their decoded values reach
application code, and encoded uploads are verified before sending. Each named
element, including a named byte or string type, is one whole payload; it is
never split. Raw bytes may be divided at the member limit. Text writes split
only at code-point boundaries and reject unpaired JavaScript surrogates; each
received text chunk is decoded as complete UTF-8. An oversized named encoding or
single code point fails locally. Pulling replies replenishes transport credit,
writes await credit, and platform cancellation/abort propagates to the
transport. Duplex upload and reply progress concurrently; consume replies while
writing, so neither direction waits indefinitely for the other's credit. Upload
close leaves the reply open; reply end interrupts an upload still open. The
response bound of a duplex query starts at its request and stops at the first
reply chunk or end, rather than bounding the complete transfer.

A setup failure, such as a mismatched catalog (`CatalogMismatch`) or unknown
payload type (`UnknownPayloadType`), occurs in `bind`, before any request.
`CodecError` also reports invalid or missing codec ABI exports or unknown
verification-rule metadata. Local `CallError.failure` is either
`{ category: "corrupt" }` or
`{ category: "contract", contract: { category: "invalid-value", rule } }`.
Remote transport errors retain their identity, including `SessionError` from the
WebSocket transport. A decode failure cancels the raw reply through normal pipe
propagation; an upload verification failure errors the local writer and
interrupts the transport. In duplex, the other direction receives the transport
interruption rather than the local validation error. Observe both stream
directions and result promises. Pending/later writes and `writer.closed` retain
a remote error, while a new `close()` after the writer has errored follows
native `TypeError` behavior.

The [payload rule ABI][codec-table] defines the rule codes, their release
classification and the codec regeneration requirement.

The supported subset is reply streams and exactly one parameter stream on a
command or query, including duplex. Two or more parameter streams
(driftsys/ridl#1224), inline fallible upload replies without a codec, and
payload roots without a finite FlatBuffers bound have an explicit omission
comment and no method or table entry. Existing internal/foreign composite
payload refusals remain. The `.ts` type generator still refuses a stream as an
ordinary typl value. [The codec table record][codec-table] owns the precise
discovery, naming, metadata and runtime contracts.

An `open` enum keeps its `export enum` and adds the type
`<Name>Value = <Name> | { readonly unknown: number }`; a field of the enum has
that type. The codec decodes a declared value to the member and any other value
to `{ unknown: n }`, and it encodes `{ unknown: n }` as `n`, so a caller who
writes `{ unknown: n }` for a declared `n` gets the member back after a round
trip. A field that the buffer leaves out decodes to `{ unknown: 0 }` when the
enum declares no zero member. The codec refuses an unknown value outside int32
(-2147483648 to 2147483647) on encode, with a `RuleError` whose `rule` is
`variant`. An `open` enum set keeps its branded type, and
`<Name>Bits.unknownBits(value)` returns the bits of `value` that the set does
not declare. The codec refuses an open enum set value that does not fit the
width of the set, on encode, with a `RuleError` whose `rule` is `range`.

The `.proto` and `.fbs` files that the build writes carry one comment line above
each enum that states the rule of its declaration:
`// strict: a value outside this list is not valid` or
`// open: a value outside this list is valid and is kept`. The comment states
the rule, not who enforces it. The Rust codecs and the TypeScript codec refuse a
value outside the list of a strict enum, and a bit outside the declared bits of
a strict enum set, when they read it. The TypeScript codec throws a `RuleError`
whose `rule` is `variant`. The enum type itself is the same in both cases.

The FlatBuffers emit refuses an enum value named `null`, in this exact case, in
two situations, because `flatc` would reject the `.fbs`: the enum declares no
zero member, or a field of it is optional (a struct field, a tuple field or a
map value). The error names the package, the enum and the field. An enum with a
zero member and no optional use of it is accepted, as are `Null`, `NULL`, and an
enum set, a union arm or a struct field named `null`. A source that this emit
refuses for a value named `null` is accepted by the other emits.

The FlatBuffers emit uses the full name for a declaration of another package and
for a struct, enum or union named like a scalar type, such as `bool`, `int` or
`float32`. If `flatc` cannot read that name or would select another declaration,
the emit tries omitting one or more leading package segments that the two
packages share.

For example, `flatc` reads `int` at the start of `int.x.Zed` as a type. From
`int.y`, the emit can write `x.Zed`. From `app`, it refuses the reference and
asks you to rename the package segment `int`. The same rule applies to `string`
and every FlatBuffers scalar type name.

Within `a.b`, a reference to a local `struct int` normally uses `a.b.int`. If
`flatc` can read a different `a.a.b.int` first, the emit can use `b.int` once
the local table is declared. If the schema of `a.a.b` includes the schema of
`a.b`, `flatc` always reads the local table first in this example and the full
name stays. When no spelling selects the intended declaration in every include
order, the emit refuses the reference and identifies the package segment or
declaration to rename.

## Documentation in the generated code

The doc comment of a declaration or a member (see
[Documenting your API](documenting.md)) becomes the doc comment of the item
generated from it: rustdoc in the Rust crate, TSDoc in the TypeScript module.
The generated doc also lists the item's _rules_: the facts the schema states
about the values the item admits and the way it is used. They are the same lines
the editor's hover shows in its **Contract** list.

A generated doc holds these parts, in this order, and leaves out each part that
is empty:

| Part          | Rust                                       | TypeScript                                                                                                                                                                            |
| ------------- | ------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| doc text      | rustdoc with intra-doc links               | the comment's text, then ``Build a value with `make<Name>`.`` for a named scalar that has a constructor; each local link `{@link Name}`, or `{@link t.Name}` in a codec stream method |
| rules         | a `# Rules` section, one bullet per rule   | `@remarks`, then a `Rules:` list                                                                                                                                                      |
| typl tags     | none                                       | `@unit`, `@range`, `@bounds`                                                                                                                                                          |
| `@see`        | a `# See also` section, one bullet each    | one `@see` tag each                                                                                                                                                                   |
| `@since`      | one `Available since <version>.` line each | one `@since` tag each                                                                                                                                                                 |
| `@deprecated` | the `#[deprecated]` attribute              | one `@deprecated` tag                                                                                                                                                                 |

rustdoc compiles a code block that names no language as a Rust doctest, so the
Rust output gives each such block of a doc comment the language `text`, and
writes an indented block as a `text` fence. A fence that names a language keeps
it: a `rust` fence in a doc comment is compiled and run by `cargo test --doc`.

The Rust backend writes `///` lines unless the rendered comment contains a tab
or a bidirectional control character in U+202A through U+202E or U+2066 through
U+2069. It escapes those characters in one `#[doc]` attribute for the whole
comment. Rustdoc receives the original characters, so a tab in a code block
still works as a tab, for example in a Makefile recipe.

A link, or an `@see` target, whose target has no item in the same output is
written as a code span of the target's qualified name, such as
`veh.common.Speed`, so that no doc in the crate or the module that `ridl build`
emits holds a link that does not resolve. Both backends link only to a
declaration of the package itself or to a declaration of another package that
this package reaches through a type. A target that this package does not reach
through a type is written as a code span. In both languages, so is an `internal`
declaration, a constant the backend does not emit (such as a `bytes` constant),
and a member of a named scalar or of a constant, which has no member item. In
Rust it is also the case for an event, a `fixed`, an interface with no face
module, a target whose path Rust spells with a raw identifier (`r#move`), and an
item whose name the module of a child package takes, which a program reaches
only through the hidden `__ridl_package` module. In the TypeScript domain module
it is also the case for an interface, an interaction and a union arm, which that
module holds no item for, and for a declaration of another package that the
module does not import. `@labels` is not rendered.

A Rust link uses the short form `[Speed]` when that text is the target's Rust
name and the target is in the module that holds the doc. When a Markdown
reference definition uses the same label, the generated shortcut uses code
formatting to preserve the resolved target. Other links use an absolute path
from the crate root, such as `crate::veh::common::Speed`, which resolves in the
crate `ridl build` emits. A program that brings a generated file in with
`include!` inside a module of its own moves the items away from those absolute
paths, so rustdoc reports those links as unresolved.

In the Rust face, the doc of an interaction goes on these methods: for a signal,
the method of the async `Client`, of the blocking `Client` and of the
`Publisher`; for a command or a query, the method of the async `Client`, of the
blocking `Client` and of the `Provider` trait; for an event, the
`subscribe_<event>` method of the async and of the blocking `Client`, and the
method of the `Publisher`. The `Client` and `Provider` methods also carry the
interaction's `#[deprecated]`; a `Publisher` method and a `subscribe_<event>`
method carry the doc without `#[deprecated]`. The variant of an event in the
`Event` enum carries only a sentence the backend writes. A method's doc is the
interaction's doc text, then a sentence the backend writes about the method
itself, then the `# Rules` section, then, for a command or a query, a
`# Parameters` section (one bullet per parameter with its name and its doc, and
the parameter's rules as nested bullets), then the `# See also` section and the
`Available since` lines. The doc of an interface goes on its face module, in the
same order around the module's own sentence. In the codec module it goes on the
interface's client class. For a `service` with an inline body, both carry the
doc of the service.

The call methods, the stream methods and the held-sample method of a signal
(`temperature()`) in the codec module's client classes also carry the
interaction's model-derived documentation, canonical rules, `@see`, `@since` and
`@deprecated`. For a stream member, non-stream parameters use `@param`;
stream-parameter documentation and parameter rules are not rendered. For a
command or a query, each `@param` also lists the rules of its parameter. The
[codec table record](../design/ts-codec-table.md#stream-functions) describes the
generated stream TSDoc. Private codec helpers carry no facade docs.

### What the generated code checks

The rules lists state the contract, not what the code checks. On each item the
backend emits, every rule the schema declares is listed, in the same words in
both languages, whether or not the generated code checks it. The one exception
is a TypeScript stream method, whose parameter rules are not rendered (see
above). The sentence the backend writes about a method describes what that
method does, its checks included: the doc of a named scalar's `new` says that it
returns an error for a value that breaks a constraint the generated code checks,
the doc of a `Client` call method says what happens when a `require` clause
fails, and the doc of a query's `Provider` method says that `serve` discards a
reply that breaks an `ensure` clause.

This table records, for each kind of rule, the generated item that checks it:

| Rule             | Rust                                                      | TypeScript                                 |
| ---------------- | --------------------------------------------------------- | ------------------------------------------ |
| range            | checked by `new`, `TryFrom` and `verify`                  | checked by `make<Name>`                    |
| step             | checked by `new`, `TryFrom` and `verify`                  | checked by `make<Name>`                    |
| unit             | not checked                                               | not checked                                |
| length           | `new`, `TryFrom`, `verify`; `encode` for anonymous fields | checked by `make<Name>`                    |
| well-formed text | a `String` always is; `verify` checks the bytes           | checked by `make<Name>` and `encode<Name>` |
| pattern          | checked by `new`, `TryFrom` and `verify`, under a feature | checked by `make<Name>`                    |
| collection bound | checked by `encode` and `verify`                          | not checked                                |
| timing           | not checked                                               | not checked                                |
| response bound   | `max` handed to the port by the future of a `Client` call | not checked                                |
| errors           | not checked                                               | not checked                                |
| `require`        | checked by the call methods of `Client` and by `serve`    | not checked                                |
| `ensure`         | checked by `serve`                                        | not checked                                |

In the Rust column:

- `new` and `TryFrom` are the constructors of a named scalar. `verify` is the
  FlatBuffers codec's check of a received payload. It also checks a field whose
  type is written inline, which has no constructor. `encode` also checks
  anonymous string and byte lengths and variable-length collection counts. Exact
  array counts are enforced by their Rust type. Other field constraints and
  map-key uniqueness are checked by `verify`.
- An enum's and an enum set's set of declared values is not a rule of the table,
  but it is checked the same way: for a strict declaration `TryFrom` and
  `verify` refuse a value the declaration does not name, and for an `open` one
  nothing refuses it (see [What the crate contains](#what-the-crate-contains)).
  The proto3 codec carries an enum as an int32, so its `encode` refuses an
  `Unknown` whose integer does not fit int32 with the range error; such a value
  can only come from another encoding. The podbuf codec carries an enum or enum
  set at the width its declared values infer, so its `encode` refuses with the
  range error an `open` value whose integer does not fit that width when it is
  below 64 bits; at 64 bits the raw value is the bit pattern of the wire
  integer, so every value is written back unchanged. The FlatBuffers codec
  carries an enum as an int32 and an enum set at the width its highest declared
  bit infers, so below 64 bits its `encode` refuses with the range error an
  `open` value whose integer does not fit that width.
- Each pattern clause is checked only when the crate is built with the
  `validate-pattern` feature (see [Cargo features](#cargo-features)). One static
  `regex::Regex` per clause uses the
  [pattern engine text](#pattern-engine-texts). The checker uses the same text.
  The first clause that refuses the value returns `Rule::Pattern`.
- A call's future, in the async and in the blocking `Client`, bounds the wait
  for a free slot by the response bound's `max` and hands the deadline of a sent
  call to the port, which reports the expired outcome (see
  [Failures](#failures)). Its `min` is not checked.
- A query that declares an error type gets no face, so no generated item carries
  the errors rule.
- A `Client` call method evaluates the `require` clauses before it sends.
  `serve` evaluates them before it calls the `Provider`, and evaluates the
  `ensure` clauses on the reply before it sends the reply. The `Client` does not
  evaluate `ensure`.
- `verify` and the face exist only when the manifest names `flatbuffers` or
  `proto3` under `[backend.rust] encodings` (see
  [What the crate contains](#what-the-crate-contains)).

In the TypeScript column, `make<Name>` is the constructor of a named scalar in
the domain module; every named scalar that is not `internal` has one,
constrained or not. It checks the well-formedness of a string, then the range,
step, length and pattern, in that order, stops at the first violation, and
throws a `ConstraintError` from `@driftsys/ridl-runtime`. Its `rule` is `range`,
`step`, `length`, `pattern` or `utf8`, its `type` is the qualified name of the
type, and its message names the value and the constraint. A number-backed
integer must be a safe integer, so a fraction, NaN, an infinity and a value
beyond ±(2^53 − 1) break the `range` rule, bounds or not. A bigint-backed
integer checks the declared bounds intersected with its domain (the `i64`
interval, or `0` through `i64::MAX` for a `u64`). A float checks that it is
finite when it declares a bound or a step. A string is well-formed when it holds
no unpaired surrogate; a JavaScript string may hold one, which is not a Unicode
scalar value and which `TextEncoder` replaces with U+FFFD without an error, so a
string with one breaks the `utf8` rule before any other. A string length counts
Unicode code points, as the Rust `chars().count()` does, so `"😀"` has length 1,
and a bytes length counts bytes. Each clause has one `RegExp`, named
`__ridlPattern<Name>_<index>`, built once for the module with the
[pattern engine text](#pattern-engine-texts). Its `test` checks the whole value,
and every clause must match. Input that holds only the deprecated `pattern`
field gives `__ridlPattern<Name>` with no index, built once with the original
search text and no `u` flag; its check keeps the old search semantics.

For clause-list input, normalisation writes a dot outside a class as `[^\n\r]`,
so the checker, Rust output and TypeScript output give the same verdict; a dot
accepts U+2028 and U+2029, and an astral character counts as one character. See
the
[pattern language](../specification/typl-language-reference.md#27-regex-literals).
Unlike the Rust `new`, the pattern check has no feature switch.

<a id="pattern-engine-texts"></a>

Each output wraps the normalised pattern `P` for whole-value matching:

| Consumer                            | Engine text and operation              |
| ----------------------------------- | -------------------------------------- |
| Checker, Rust output and wasm codec | `Regex::new(r"\A(?:P)\z")`, `is_match` |
| TypeScript output                   | `new RegExp("^(?:P)$", "u")`, `test`   |

`make<Name>Unchecked` returns the value without a check, for a value already
known to satisfy the constraints. It exists only for a scalar whose `make<Name>`
checks something: every integer-backed scalar, a float with a bound or a step,
every string scalar, and a bytes scalar with a length bound that can be broken
(a minimum of 0 and a maximum beyond 2^53 − 1 cannot be broken). The module
imports `@driftsys/ridl-runtime` as the namespace `$rt` when a check needs it,
and `$` cannot occur in a RIDL name, so a declaration may take a name that the
runtime exports, such as `ConstraintError`. The example below is a consumer of
the module:

```typescript
import { ConstraintError } from "@driftsys/ridl-runtime";
import { makeTemperature, makeTemperatureUnchecked } from "./veh.cabin.js";

makeTemperature(20); // 20, typed as Temperature
try {
  makeTemperature(90);
} catch (error) {
  // error instanceof ConstraintError, error.rule === "range"
}
makeTemperatureUnchecked(90); // 90, not checked
```

The generated modules import `@driftsys/ridl-runtime`, and need the release of
that package that matches the release of `ridl` that generated them.

The type assertion `20 as Temperature` still compiles, which is a limit of
TypeScript. The domain module's types, constants, `<Name>Bits` objects, init
functions and struct fields do not validate values; a collection bound and a
unit are not checked. The TypeScript column above describes that domain module.
Optional codec stream methods verify named requests, elements and plain replies
through the wasm codec, so their validation uses the Rust codec's enabled
checks, including pattern checks only when its feature is on. They also enforce
chunk limits and UTF-8 as
[Calling generated streams](#calling-generated-streams) describes. They do not
evaluate interaction `require` or `ensure` clauses. A standalone `encode<Name>`
or `decode<Name>` is a converter, not a full validator. The one check that
`encode<Name>` makes is that every string is well-formed: a JavaScript string
that holds an unpaired surrogate, which is not a Unicode scalar value and which
`TextEncoder` would replace with U+FFFD without an error, makes `encode<Name>`
throw a `ConstraintError` with rule `utf8`, whose `type` is the qualified name
of the payload type and the path of the field.

An item that the generated code needs but a program rarely names carries no doc.
In Rust it is `pub(crate)`, such as the constraint check behind `new` and the
codec's functions for each table, or `pub` under `#[doc(hidden)]` where code
outside the crate must reach it, such as the descriptor of each interaction,
which a runtime reads and a program names only to set the margin or the
tolerance of that member. Two private Rust constants are notes rather than such
items: `__RIDL_NO_FACE_<NAME>`, left where an interface's face was not emitted,
and `__RIDL_FB_NO_CODEC_<Name>`, left where a declaration's FlatBuffers codec
was not emitted. Each carries a doc that says what was not emitted and why, for
a reader of the generated source; rustdoc does not show them.

## Further reading

- [The interaction face][face] — the design record of everything the Rust
  backend emits for an interface.
- [ridl-rt][ridl-rt] — the design record of the runtime library: its ports,
  features and error types.

[face]: https://github.com/driftsys/ridl/blob/main/docs/design/interaction-face.md
[consumer-face]: https://github.com/driftsys/ridl/blob/main/docs/design/interaction-face.md#the-consumer-face
[ridl-rt]: https://github.com/driftsys/ridl/blob/main/docs/design/ridl-rt.md
[proto3-gaps]: https://github.com/driftsys/ridl/blob/main/docs/design/proto3-codec.md#known-gaps
[codec-table]: https://github.com/driftsys/ridl/blob/main/docs/design/ts-codec-table.md

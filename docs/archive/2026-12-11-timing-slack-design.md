# Timing slack — design

Status: approved by the owner on 2026-12-12, with the defaults of this document.
The owner delegated the remaining decisions to the designer; each is recorded in
the decisions table.

Follows the timed producer (driftsys/ridl#1122, `ridl-rt-timed`) and the
consumer-side timing (driftsys/ridl#1489). It replaces decision D2 of the
consumer timing design ("`k = 2` is fixed; no override"), which named a
configurable tolerance as a later, additive change.

## Intent

A timing contract (`@[min..max]` or `@X`) states what a producer promises. Two
things stand between that promise and what a consumer observes: the scheduling
error of the producer's timer, and the delay of the transport. A program keeps
**slack** for them. Today only the producer has a slack setting (the margin of
`TimingOptions`, per interface). The consumer has none: its staleness bound is
`max` for a range signal and `2 × X` for a periodic signal, both fixed.

The owner needs to relax the consumer side on a slow platform or on a transport
with a long propagation time, and to tighten it where `2 × X` is too loose. The
values depend on the platform, not on the interface, so they belong in the
program's code. The owner also needs one default for the whole program and an
override for one signal, on both sides.

## How it works today

- **Contract.** Per signal with the `@` annotation; for every signal and event
  with no annotation, `[defaults].timing` of `ridl.toml` (built-in default
  `@[100ms..1000ms]`). This design does not change the contract.
- **Producer slack.** `ridl-rt-timed` refreshes a quiet range signal at
  `max − margin`, with
  `margin = max(margin_ratio × max, min(margin_floor, max / 2))` (defaults 0.10
  and 10 ms). `TimingOptions` applies to every member of the wrapped interface.
  A periodic signal has no margin: its first write is sent at once, and every
  later send is on a tick anchored at `t0 + n × X`.
- **Consumer rule.** `Timing::staleness_bound()` in `ridl-rt` returns `max`, or
  `2 × X` under a strict period, or nothing when there is no `max`.
  `Freshness::of` measures `now − stamp` against it.
- **Who reads the rule.** The loopback's freshness on read
  (`Loopback::register::<I>()`, and `Node::from_descriptor`, which records the
  timings of the embedded catalogs), and the consumer stream of `ridl-rt-timed`
  (`ConsumeExt::consume::<I>()`), whose deadlines are `stamp + bound`.
- **A second copy of the rule.** The server of `ridl-transport-ws` does not call
  `ridl-rt` for this. Its member table has its own `staleness_bound` (`max`, or
  twice `max` under a strict period, in `server/members.rs`), and
  `server/provided/signals.rs` computes the `Freshness` of a provided signal
  from it.

## The budget

With `J` the largest lateness of the producer's timer and `D` the largest delay
from the producer's stamp to the consumer's read (transport, plus any offset
between the two clocks when the sides do not share one). Each rule below is a
sufficient condition:

- **Range.** The producer sends its refresh at most `max − margin + J` after the
  last publication, and the consumer reads it `D` later. A healthy signal stays
  fresh when `J + D ≤ producer margin + consumer allowance`. This holds when
  `max − margin ≥ min`. Otherwise `min` wins and the refresh waits for the end
  of the `min` window (the `MinBeyondRefresh` warning), so `max − min` takes the
  place of the producer margin, and it can be negative.
- **Periodic.** Ticks are anchored, so lateness does not add up: two stamps are
  at most `X + J` apart, for a lateness below one period. The consumer reads the
  second stamp `D` later. A healthy signal stays fresh when
  `J + D ≤ (factor − 1) × X + consumer allowance`. Each sample that may be
  missed with no `Stale` report costs one more period of factor.

The cost of each side: a larger producer margin sends refreshes more often; a
larger consumer allowance or factor reports a dead producer later
(`bound = max + allowance`, or `factor × X + allowance`, after its last stamp).

The owner's example fits the range rule: the producer sends 10 ms before `max`,
the consumer waits 20 ms after `max`, and together they cover 30 ms of
scheduling error and transport delay.

A single factor is the wrong shape for periodic signals. It is too tight for a
fast signal (`@10ms` gives 20 ms, which one 10 ms scheduling error plus a
transport delay passes) and too loose for a slow one (`@1s` reports a dead
producer after 2 s). The factor is slack that scales with the period; the
allowance has a floor that does not. A program needs both.

The allowance mirrors the producer margin:
`allowance = max(allowance_ratio × max, allowance_floor)`, where `max` is `X`
for a strict signal. Delay and scheduling error do not grow with the bound, so
the floor is what covers them for a short bound. The ratio gives a long bound
more slack at the same relative cost in detection time, and gives the two sides
one mental model: the producer sends 10 % early and the consumer waits 10 %
late.

## Goals, non-goals, anti-goals

Goals:

1. A consumer tolerance with an **allowance** (a ratio and a floor, added to the
   bound of both kinds of signal) and a **periodic factor** (in place of the
   fixed 2).
2. One default per runtime and an override for one signal, set in code.
3. One rule in `ridl-rt` that the freshness on read, the consumer stream, and a
   runtime outside this repository all apply.
4. A producer margin for one signal, beside the existing margin of the
   interface.
5. User documentation that states the budget and how to choose the values.

Non-goals:

- No syntax in `.ridl`, no key in `ridl.toml`, no field in the deployment
  descriptor.
- No change to the time to live of an event (see the open questions).
- No TypeScript or Kotlin change.
- No measurement of the transport delay, and no clock synchronisation.
- Commands and queries.

Anti-goals — the work fails if it does any of these:

- Makes a value that is `Fresh` today `Stale`, for a program that sets nothing.
- Lets the freshness on read and the consumer stream give different verdicts for
  the same sample, the same clock value and the same tolerance.
- Breaks a frozen surface (ADR-0029): `Timing::staleness_bound` and
  `Freshness::of` keep their meaning, and `TimingOptions` stays `Copy`.
- Changes what the producer must do. A tolerance is the consumer's own verdict;
  `min` and `max` still come only from the IR, and producer options still cannot
  loosen them.

## Alternatives considered

Where the values live:

- **A. In code, at the points where a program binds a port (chosen).** The
  values depend on the platform, and one interface is deployed on fast and slow
  platforms. No language change.
- **B. In the model**: an annotation per signal, or a key of `ridl.toml`.
  Rejected: it fixes a platform property in the interface, and it adds syntax
  for a difference between deployments.
- **C. In the deployment**: a delay per link in rsdl, carried by the deployment
  descriptor. It is the natural record of a transport's delay, but it needs
  syntax, a descriptor field and a runtime that reads it. It can be added later
  and feed the defaults of A.

The shape of the periodic rule:

- **Factor only** (the first request: 1.5 or 2.5). Rejected alone, for the
  reason in "The budget".
- **Factor and allowance (chosen).** `bound = factor × X + allowance`.
- **A count of missed samples and an allowance.** Clearer to explain, but it
  cannot express 1.5, which the owner asked for.

The owner chose A on 2026-12-11 and asked for the factor to be configurable and
for a consumer allowance. The combined formula is the designer's proposal.

## Design

### 1. The rule (`ridl-rt`)

One plain value type, `no_std`, with no allocation:

```rust
/// What a consumer adds to the staleness bound of a signal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tolerance { /* private */ }

impl Tolerance {
    /// Allowance ratio 0.10, allowance floor 10 ms, periodic factor 2.
    pub const DEFAULT: Tolerance;
    /// No allowance and periodic factor 2: the rule before this change.
    pub const EXACT: Tolerance;
    /// Refuses a negative value, and a value that is not a number.
    pub fn allowance_ratio(self, ratio: f32) -> Result<Self, ToleranceError>;
    /// Refuses a negative duration.
    pub fn allowance_floor(self, floor: Duration) -> Result<Self, ToleranceError>;
    /// Refuses a factor below 1, and a value that is not a number.
    pub fn periodic_factor(self, factor: f32) -> Result<Self, ToleranceError>;
}

impl Timing {
    pub fn staleness_bound_with(&self, tolerance: &Tolerance) -> Option<Duration>;
}
impl Member {
    pub fn staleness_bound_with(&self, tolerance: &Tolerance) -> Option<Duration>;
}
impl Freshness {
    pub fn of_with(
        envelope: &Envelope, now: Timestamp, timing: Option<Timing>, tolerance: &Tolerance,
    ) -> Freshness;
}
```

`allowance = max(allowance_ratio × max, allowance_floor)`, with `max = X` for a
strict signal.

| Timing               | Bound today | Bound with a tolerance   |
| -------------------- | ----------- | ------------------------ |
| `@[min..max]`        | `max`       | `max + allowance`        |
| strict `@X`          | `2 × X`     | `factor × X + allowance` |
| no `max` (`@[1s..]`) | none        | none (`Unbounded`)       |

With the defaults (ratio 0.10, floor 10 ms, factor 2):

| Timing          | Bound today | Bound with the defaults |
| --------------- | ----------- | ----------------------- |
| `@[10ms..50ms]` | 50 ms       | 60 ms                   |
| `@[100ms..1s]`  | 1 s         | 1.1 s                   |
| strict `@10ms`  | 20 ms       | 30 ms                   |
| strict `@1s`    | 2 s         | 2.1 s                   |

- The default ratio and floor are the default `margin_ratio` and `margin_floor`
  of the producer. The floor is not capped at `max / 2` as the producer's is:
  that cap keeps a refresh period above zero, and a bound has no such limit.
  With both defaults, a range signal whose margin is the floor is healthy while
  the producer's lateness plus the delay to the consumer is at most 20 ms. With
  an allowance of 0 the producer margin alone has to cover both, which is the
  problem this work starts from.
- The existing functions keep their meaning: `Timing::staleness_bound`,
  `Member::staleness_bound` and `Freshness::of` return the bound of the contract
  alone, which is what the `_with` functions return for `Tolerance::EXACT`. The
  runtimes of this repository call the `_with` functions with the tolerance they
  hold. A runtime outside this repository keeps the exact rule until it does the
  same. The example `crates/ridl-rt/examples/read_sample.rs` keeps the exact
  rule and is not changed.
- The value is stored as integers (microseconds, and the factor and the ratio in
  thousandths), so that the type is `Eq` and the arithmetic is exact. Every
  operation saturates, as `staleness_bound` does today.
- A factor below 1 is refused, because a healthy periodic signal would then be
  stale before each sample. A value is refused when it is set and not adjusted,
  with one exception: a ratio or a factor above 4 294 967.295 (`u32::MAX`
  thousandths) is stored as that limit.
- A runtime outside this repository takes a `Tolerance` in its own configuration
  and calls `Freshness::of_with`, so it applies the same rule.

- The three `_with` functions (`Timing::staleness_bound_with`,
  `Member::staleness_bound_with` and `Freshness::of_with`) are `const fn`, as
  the existing bound functions are; the stored integers allow it.
  `Freshness::of` is not a `const fn`. The three setters need not be.
- `ridl-rt` is `no_std`, and `f32::round` is not in `core` at the crate's
  `rust-version`. The rounding is a multiplication, an added 0.5 and a cast.
- The factor is rounded to the nearest thousandth, and the check uses the
  rounded value: 0.9996 becomes 1.000 and is accepted, 0.9994 becomes 0.999 and
  is refused.

### 2. Freshness on read (`ridl-loopback`)

- Every runtime holds one default for all of its signals, which starts as
  `Tolerance::DEFAULT`: `Loopback::set_tolerance(tolerance)`.
- `Loopback::register_with::<I>(tolerance)` records the timings of `I` and a
  tolerance for the signals of `I`. `register::<I>()` records the timings and
  clears no tolerance, so a tolerance that an earlier `register_with::<I>` set
  remains, and the signals of an interface that was never given one follow the
  default of the runtime.
- An override for one signal, named by its generated marker type (`M: Signal`
  gives `M::Iface::NUMBER` and `M::MEMBER.ordinal`):
  `loopback.set_signal_tolerance::<climate::Temperature>(tolerance)`.
- A `Node` records timings from its descriptor with no call, so it takes a
  default for every store (`Node::set_tolerance(tolerance)`) and the same
  override for one signal. It has no setter for the tolerance of one interface.
- The store keeps tolerances apart from timings. A read uses the override of the
  member, else the tolerance of its interface, else the default of the runtime.
  Registering an interface again does not remove an override.

- The override by marker type applies to the signal under `M::Iface::NUMBER`. A
  signal of a nested interface is recorded under the number of each instance,
  and a `NestedInstance` does not name the interface type it instantiates, so a
  marker cannot find those instances. A second form takes
  `(InterfaceNo, Ordinal)` and names one instance.
- A `Node` holds one store per catalog. An override goes to the store of
  `M::Iface::CATALOG`, and is refused with an error when the node holds no store
  for that catalog.
- Every method takes `&self`, as `register` does: the store is behind the mutex
  the loopback already holds, so every handle and attachment of one loopback
  observes the same tolerances.

### 3. The consumer stream (`ridl-rt-timed`)

```rust
let options = ConsumeOptions::<Climate>::default()
    .tolerance(platform)                              // every signal of the interface
    .signal::<climate::Temperature>(slow_link);       // one signal of `Climate`
let mut consumer = port.consume_with::<Climate>(options)?;
```

`consume::<I>()` is `consume_with` with the default options. Each deadline is
`stamp + staleness_bound_with(tolerance of the member)`.

The stream takes the tolerance of a member from the port it reads, so a program
sets the tolerance once, on the runtime. `SignalReader` gains a provided method
that returns the tolerance the port applies to one signal; its default body
returns `Tolerance::EXACT`, so an existing implementation compiles unchanged and
a stream over it keeps the rule its reads apply today. The ports of the loopback
and of a `Node` return what their runtime holds, and every wrapper that forwards
to an inner port (`&P`, `&mut P`, `Borrowed`, the attachment of a `Node`)
forwards this method. This repository ships no Rust client of the WebSocket
binding, so a port of another runtime returns `Tolerance::EXACT` until that
runtime implements the method. A value in `ConsumeOptions` replaces the value of
the port for that stream only. `ConsumeOptions` carries the interface as a type
parameter, and `signal::<M>` requires `M: Signal<Iface = I>`, so a marker of
another interface does not compile.

`consume_with` is a provided method of `ConsumeExt`. The trait has a blanket
implementation, so the method is additive.

### 4. Agreement between the read and the stream

Both read the bound from the same `ridl-rt` function, and the stream reads its
tolerance from the port (part 3), so the two agree with no second setting. They
differ only when the program sets a tolerance in `ConsumeOptions`; the rustdoc
of `ConsumeOptions` says so. A test sets one tolerance on the runtime and checks
the verdict of the read and of the stream at the bound, one microsecond before
it and one after it.

### 5. A producer margin for one signal (`ridl-rt-timed`)

Today `margin_ratio` and `margin_floor` apply to every member of the wrapped
interface. This adds an override of the two values for one member (a signal for
its refresh, an event for its queue admission), named by its marker type. The
existing checks apply to the overridden member unchanged (`RefreshUnmeetable`,
the `MarginBelowFloor` and `MinBeyondRefresh` warnings).

`TimingOptions` is `Copy` and is part of a frozen surface, so the overrides
cannot become a field that allocates. They travel beside it: a new options type,
or a new method next to `timed_with` and `timed_publisher_with`. The builder
chooses the form; it must be additive.

### 6. Documentation

- The ridl reference §9.2 states `2 × period` as the rule for a strict signal.
  It is reworded: `2 × period` is the default of the consumer, and a consumer
  may set a tolerance.
- `docs/design/ridl-rt.md`, `docs/design/ridl-loopback.md` and the book chapter
  that covers `ridl-rt-timed` gain the rule, the budget of this document, and a
  procedure to choose values: measure the producer's scheduling error and give
  it to the producer margin (range) or to the factor (periodic); measure the
  delay to the consumer and give it to the consumer allowance.

### 7. The WebSocket server (`ridl-transport-ws`)

The server's own copy of the rule is removed: `MemberTable::staleness_bound`
keeps its signature and its exact result, and computes it through
`Timing::staleness_bound`, so there is one rule. The freshness of a provided
signal (`server/provided/signals.rs`) is computed with a tolerance. The server
takes a default `Tolerance` and overrides per signal through its `Config`, with
the lookup order signal, then default.

The tolerance of `Config` applies to provided signals only. On the other path
the server reads through the ports of its backend, and the runtime behind those
ports applies its own tolerance. The time to live of an event on the provided
path reads `max` directly and does not change.

## Compatibility

Every change to an API is additive. The `runtime-crates` surface is checked by
`cargo semver-checks` against its baseline, with no dump file: a provided trait
method, new types and new methods all pass as a minor change.

One behaviour changes: with nothing set, a signal becomes `Stale` later than
today (by `max(0.10 × max, 10 ms)`), on the loopback, on a `Node`, on the
consumer stream and on the provided signals of the WebSocket server. The change
only loosens: no value that is `Fresh` today becomes `Stale`. A test that
asserts `Stale` exactly at `max` or at `2 × X` through one of those fails until
it sets `Tolerance::EXACT` on the runtime or moves its assertion by the
allowance. The existing tests of this repository that assert the exact rule set
`Tolerance::EXACT`; new tests cover the default. No check detects this change,
so the release notes need a hand-written line, and the commit carries a
`BREAKING CHANGE` footer.

## Delivery

1. The rule in `ridl-rt`, the loopback, the consumer stream, the WebSocket
   server, and the documentation of the consumer side.
2. The producer margin for one signal.

Each is one pull request. The second does not depend on the first.

## Decisions

| #  | Decision                                                                      | By       |
| -- | ----------------------------------------------------------------------------- | -------- |
| 1  | The values are set in code, not in the model                                  | owner    |
| 2  | One default per runtime and an override per signal, on both sides             | owner    |
| 3  | The periodic factor is configurable (1.5, 2.5)                                | owner    |
| 4  | A consumer allowance exists, for slow platforms and transports                | owner    |
| 5  | `bound = factor × X + allowance`; the allowance also applies to range         | designer |
| 6  | The allowance is `max(ratio × max, floor)`: defaults 10 % and 10 ms, factor 2 | owner    |
| 7  | The factor's lower limit is 1; an invalid value is refused when set           | designer |
| 8  | A signal is named by its generated marker type                                | designer |
| 9  | The stream takes its tolerance from the port; `ConsumeOptions` overrides it   | designer |
| 10 | The WebSocket server uses the same rule and takes a tolerance in its `Config` | designer |
| 11 | The existing bound functions stay exact; the runtimes apply their tolerance   | designer |
| 12 | A marker names the signal of its own interface number; a nested instance is   | designer |
|    | named by `(InterfaceNo, Ordinal)`                                             |          |
| 13 | Existing tests of the exact rule set `Tolerance::EXACT`                       | designer |

## Questions settled on 2026-12-12

The owner accepted the default answer of both.

1. **Events.** The allowance does not extend the time to live of an event. A
   slow transport delays an event too, so this can be reopened; it is not part
   of this work.
2. **The producer margin for one signal** (part 5) ships in the same release as
   the consumer side, as a second pull request.

## Left to the builder

- The names of the types, methods and error.
- The form that carries the per-member producer margins (part 5).
- The tests: the table of part 1 at each bound, one microsecond before and one
  after; `Tolerance::EXACT` equal to the existing functions; a read and a stream
  with one tolerance (part 4); an override that survives a second `register`;
  the refused values; the rounding of the factor; the WebSocket server with a
  tolerance and with none.

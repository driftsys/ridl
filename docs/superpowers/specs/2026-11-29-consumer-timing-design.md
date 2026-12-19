# Consumer-side timing — design

Issue: driftsys/ridl#1489. Follows the producer side, `ridl-rt-timed` (#1484,
design `docs/archive/2026-11-26-timed-producer-design.md`, §11).

## 1. Intent

A consumer program, typically a display, must not show a value that is out of
date. Today it cannot tell: the loopback reports `Freshness::Unbounded` for
every sample, a strict-periodic signal would be reported `Stale` for an instant
before each new sample, and nothing tells a program that a value it already
shows has become stale when the producer stops sending.

Displays work in two ways, and both must be served:

- A display that redraws on a frame timer reads each value on every frame. It
  needs every read to carry a correct `Freshness`.
- A display that redraws only on a change needs to be told when a value becomes
  stale, because no new sample arrives to wake it.

## 2. Goals

- G1. `Freshness::of` gives the correct answer for a strict-periodic signal.
- G2. Every `Sample` a runtime returns carries a `Freshness` computed against
  the member's bound at read time. The loopback is the runtime in this
  workspace.
- G3. A consumer `Stream` yields signal samples, event occurrences, and a
  `Stale` transition for a signal whose bound passed with no new sample, then a
  `Fresh` transition on the next sample.

## 3. Non-goals

- A "raised at" stamp for queued events (D-29 stays a documented deviation).
- A configurable tolerance. It can be added later as additive API.
- TypeScript and Kotlin consumers.
- Signals for the connection or lifecycle state of components.
- The call throttle and the response bound of commands and queries.

## 4. Anti-goals

- A healthy strict-periodic signal must never be reported `Stale` because of
  ordinary transport delay (a display would flicker).
- A dead producer must not leave a display showing its last value as `Fresh`.

## 5. Decisions (owner, 2026-11-29)

- D1. **Approach C.** Freshness is computed on every read (part A), and a
  consumer `Stream` reports stale and fresh transitions (part B). Part A is
  built first; part B reuses its member timing table.
- D2. **Strict-period bound is 2 × period.** A strict `@X` signal is `Fresh`
  while its age is at most `2 × X`, and `Stale` past it: one lost sample is
  tolerated, and the value is stale once the second sample is missing. This is
  the owner's standing convention for periodic signals. `k = 2` is fixed; no
  override.
- D3. **A range signal keeps `max` as its bound.** `max` is already an upper
  limit that includes transport delay.
- D4. **D-29 is documented, not fixed.** A queued event is stamped when sent, so
  the TTL check on the stamp can accept an occurrence up to about `2 × max`
  after it was raised. The `Stream` rustdoc and §9 state this.

## 6. Approaches considered

| Approach                              | Trade-off                                                                       | Outcome    |
| ------------------------------------- | ------------------------------------------------------------------------------- | ---------- |
| A. Check on read only                 | Cheapest; a display that redraws on change never learns that a value went stale | Part of C  |
| B. Stream with stale transitions only | Serves change-driven displays; reads still return wrong freshness               | Part of C  |
| C. Both, A first                      | Serves both kinds of display; A forces the member timing table that B reuses    | **Chosen** |

Tolerance rules considered: `k × period` (chosen, `k = 2`), `period + margin`
(rejected: the margin depends on the transport), `k × period` with a per-member
override (rejected for now: no consumer needs it).

## 7. Design

### 7.1 The bound (`ridl-rt`)

`Freshness::of` (`crates/ridl-rt/src/sample.rs`) computes the bound from the
`Timing`:

- `TimingMode::StrictPeriodic`: bound = `2 × max` (`max` holds the period),
  saturating.
- `TimingMode::Range` with `max`: bound = `max`.
- No `max`, or no timing: `Unbounded`.

`Stale { by }` is measured past that bound. The rustdoc states the rule and its
reason. A helper that returns the bound for a `Timing` (for example
`Timing::staleness_bound()`) is shared by `Freshness::of` and the `Stream`, so
both apply one rule.

Ridl reference §9.2 (the freshness SLO paragraph) states the 2 × period rule for
strict signals. This is a change to the meaning of the contract seen by
consumers; `ridl-rt`'s freeze dump may change if the helper is public.

### 7.2 The member timing table (`ridl-rt`)

A runtime needs the `Timing` of a member to fill `Freshness`. The generated
`Interface` already carries `MEMBERS: &'static [Member]`, each with its
`timing`. The table is a lookup from `(InterfaceNo, Ordinal)` to `Timing`, built
from one or more `Interface::MEMBERS` slices, `no_std` + `alloc`.

### 7.3 Part A — freshness on read (`ridl-loopback`)

The loopback holds a member timing table. `SignalReader::read` computes
`Freshness::of(envelope, clock.now(), timing)` at read time instead of returning
`Unbounded` (today `crates/ridl-loopback/src/node.rs` and `store.rs`). A member
missing from the table stays `Unbounded`, which is today's behaviour, so a
program that registers nothing sees no change.

How the table reaches the loopback (a registration call per interface, or the
consumer face registering its interface when it is built) is left to the
builder; it must be additive.

### 7.4 Part B — the consumer `Stream` (`ridl-rt-timed`)

A consumer wrapper over a port that implements `SignalReader`, `EventSource` and
`Wakeable`, built for an interface `I` from `I::MEMBERS`. It yields one item
type:

- `Sample(member, RawSample)` when a watched signal has a new publication.
- `Occurrence(RawOccurrence)` for each event occurrence the port delivers; the
  port already discards occurrences past their TTL (ridl §5.2).
- `Stale(member)` when a signal's deadline (`last stamp + bound`, from §7.1)
  passes with no new publication.
- `Fresh(member)` on the first publication after `Stale`.

A signal starts with no deadline until its first sample, so a program that
starts before the producer does not see an immediate `Stale` (§9, C5).

The timing machinery (deadline set, condition variable, waker) is the producer's
(`ridl-rt-timed/src/timer.rs`, `shared.rs`), reused, not copied. The `Stream`
has the same two forms as the producer: a blocking iterator under `std`, and a
`futures::Stream` under `tokio`.

## 8. Constraints

- `ridl-rt` stays `no_std`; the table needs `alloc` at most.
- `ridl-rt-timed` keeps its feature split (`std`, `tokio`).
- MSRV and edition 2021 for the published crates (`just compat-check`).
- Public API changes in `ridl-rt` and `ridl-rt-timed` follow ADR-0021 decision
  13 (a 0.x minor) and update the freeze dumps.
- Every timing bound is evaluated on envelope timestamps, never on payload
  content (ridl §9.2).

## 9. Calls made after the builder check (designer, 2026-11-29)

These were settled without the owner; each can be corrected in review.

- C1. **Time base.** Deadlines are kept in the port's clock (`Clock::now`, the
  same base as envelope stamps), never in `Instant`. The `Stream` sleeps for
  `deadline − port.now()` on the shared timer, then re-reads `port.now()` on
  wake and decides from that. A port with a virtual clock is therefore testable:
  the test advances the clock and wakes the `Stream`. No requirement that the
  port clock track real time.
- C2. **Ownership and scope.** The `Stream` takes the port by value (as
  `timed::<I>()` does on the producer side), so its wakers do not conflict with
  another user of the port. It watches every signal and every event of `I`. A
  subset selector is not in scope.
- C3. **New publication.** (Replaced by the plan: an additive `SignalWake`
  extension trait, because a new `Interest` variant breaks the semver check; see
  docs/superpowers/plans/2026-11-29-consumer-timing.md.) Original call: Add
  `Interest::Signal(InterfaceNo)`: woken when any signal of the interface has a
  new publication. It is a 0.x minor under ADR-0021 decision 13; the loopback
  implements it. Polling `generation` is rejected (latency and CPU use for a
  display).
- C4. **What resets a deadline.** Any publication: a new value, a refresh
  (`touch`) and an `invalidate` all carry a new stamp and reset the deadline; a
  publication after `Stale` emits `Fresh`. An `invalidate` yields a `Sample`
  whose provenance is `Invalid`; staleness and validity stay independent, as
  `Sample::usable` already combines them.
- C5. **First value.** The deadline starts at the first sample, not at
  subscription. A value already held when the `Stream` is built yields a
  `Sample` at once; if that value is already past its bound, `Stale` follows
  immediately.
- C6. **Compatibility.** `Freshness::of` has no caller outside
  `crates/ridl-rt/tests/freshness.rs`; the strict-period test cases change to
  the 2 × period rule, intended.
- C7. **Staging.** Part A (§7.1–§7.3) is a standalone, releasable first PR with
  its own freeze-dump update. Part B (§7.4, with `Interest::Signal`) follows in
  a second PR.

## 10. Left to the builder

- How the timing table reaches the loopback (§7.3), additive only.
- Names of the new types and methods.

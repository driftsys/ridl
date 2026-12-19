# `ridl-rt-timed` — the timing contract of signals and events

`ridl-rt-timed` applies the timing bounds of an interface's signals and events
on both sides of a port. On the provider side it wraps an attached port, so a
generated `Publisher` keeps its methods and the wrapper decides when each value
reaches the inner port. On the consumer side it yields what a port publishes and
reports when a signal is stale and when it is fresh again. The crate sits above
the port traits of `ridl-rt` and changes no generated code. The crate itself
adds nothing to `ridl-rt`; `ridl-rt` gained `EventRaiseAt` (#1505) and
`Tolerance` (#1533) for the timing work.

This is the architecture as built. The code and its tests are the source of
truth; where this record and the code differ, this record is corrected. The
runtime actions per timing bound are defined in §9 of
[the ridl language reference](../specification/ridl-language-reference.md). The
port contracts the wrapper keeps are in
[the `ridl-rt` design record](ridl-rt.md) and
[ADR-0021](../decisions/ADR-0021-ridl-rt-0.1-api-and-release.md); the layer the
crate occupies is a row of the table in decision 6 of
[ADR-0020](../decisions/ADR-0020-third-encoding-runtime-layering-and-plugin-system.md).
The consumer tolerance is described with `Tolerance` in
[the `ridl-rt` design record](ridl-rt.md), the timed bind of a component in
[the generated code chapter](../book/generated-code.md), and the nested
instances in [ADR-0038](../decisions/ADR-0038-nested-members-rust-face.md).
Nothing in this record restates those; it records the rules of the timing engine
and the decisions behind them.

The rule that shapes every section below: **the latest value of a signal is
always sent**. Throttling may delay a value; it never loses the last one.

## Scope

In scope: the producer-side actions for `signal` and `event` (throttle at `min`,
refresh a quiet signal before `max`, send a strict-period signal every period,
drop an event past its time to live), the consumer-side staleness check, the
timed bind of a provider face of a component, and the nested instances of an
interface.

Not built, with the tracking issue where there is one: the call throttle of a
`command` or `query` (driftsys/ridl#1493), one wrapper over several interfaces
with one commit (driftsys/ridl#1491), generated per-member sinks
(driftsys/ridl#1492), timing for a TypeScript provider (driftsys/ridl#1490), a
driver for a target with no operating system, and signals that report the
connection or lifecycle state of a component, service or interface. The section
"Not built" lists them.

Anti-goals — the crate fails if it does any of these:

- Loses the latest value of a signal.
- Changes a frozen surface (ADR-0029): the generated face or the `ridl-rt` port
  traits.
- Sends faster than a member's `min`. One stated exception: a strict tick may
  follow a late tick after half a period or more (D-44).
- Drops an event without telling the producer. A drop by the time to live, by
  `drain_limit` or after a refusal by the inner port is told through the drain
  report and `tracing::warn!`, not through the `raise` that queued the
  occurrence.
- Lets options loosen the contract: `min` and `max` come from the member
  descriptors only (D-17).

## Constraints

- The crate compiles with `no_std` and `alloc`. Without the `std` feature it
  exports only `TimingOptions`, `Margin`, `MemberMargins`, `TimedError`,
  `DeferredError` and `DrainReport`; the `std` feature adds the producer side,
  the consumer side and the timed bind, and the `tokio` feature adds the timer
  that runs on tokio, the sinks, and the `Stream` of the consumer. The crate
  documentation lists each item. No build of `ridl-rt` with default features off
  depends on the crate.
- Rust 1.88 and edition 2021, as `ridl-rt`
  ([ADR-0021](../decisions/ADR-0021-ridl-rt-0.1-api-and-release.md) decision
  10). The crate is published on crates.io, because generated crates run outside
  this repository (D-23); a release stays a maintainer act.
- The wrapper is a port: `Timed<I, W>` implements `SignalWriter` and `EventSink`
  and keeps their contracts, including "`commit` reports nothing; a detached
  runtime is reported by a later `set`".

## Approaches considered

- **A. A new crate with a port wrapper (chosen, D-1).** `Timed<I, W>` wraps any
  port `W`, so the generated `Publisher<Timed<I, W>>` works unchanged. A pure
  timing core decides; a thin driver (a tokio task or a thread) waits. No
  codegen change and no frozen-surface change.
- **B. A generated `tokio` module** beside the generated `blocking` module, with
  a typed timer per member. It would change the code generator and a frozen face
  surface, and add a feature to every generated crate.
- **C. A `no_std` timing engine in `ridl-rt` plus a thin driver.** The most
  reusable, but it grows the frozen `ridl-rt` API before the behaviour had been
  used. The pure core of A keeps this open.

The owner chose A: tokio support without touching a frozen surface.

## The producer side

### The wrapper

`TimedExt` is an extension trait with a blanket impl for every port that
implements `Attached` and `Encoded`. `timed::<I>()`, `timed_with::<I>(options)`
and `timed_with_margins::<I>(options, margins)` consume the port and return
`Result<(Timed<I, W>, Timer<W>), TimedError>` (D-10, D-43). The interface type
`I` supplies the member descriptors and the interface number, the same generated
constants the `Publisher` uses; it cannot be inferred from the port, so it is
named. A deployed catalog that differs from the generated constants is the
concern of the face's catalog check, not of the wrapper (D-24).

`Timed<I, W>` implements `Attached` and `Encoded` by forwarding to the inner
port (it keeps its own copy of the `CatalogRef`, which is `Copy`),
`SignalWriter` when `W: SignalWriter`, and `EventSink` when
`W: EventSink`-capable: the event methods need an inner port that implements
`Clock` and `EventRaiseAt` (D-34, as amended by D-29). A role handle that is
only a writer or only a sink can therefore be wrapped.

`Timed` is `Clone + Send` for `W: Send`. Clones share one core and one timer, so
several publishers batch together. Each clone keeps its own staging area (D-32):
`set`, `invalidate` and `touch` stage on the clone, and the clone's `commit`
hands its staged values to the core under the lock. Only committed values are
held or sent, and one clone's `commit` never publishes another clone's staged
values. A `set` or `raise` on an interface number and ordinal that is not a
member of `I` or of a nested instance is refused with the `Contract` error and
never passed through untimed (D-19).

`Timed` keeps the default `SignalWriter::commit_interface`, which calls
`commit`: a commit through the view of one nested instance hands every staged
write, under every interface number, to the timing state. This is the shared
commit of ADR-0038 decision 5. The order in which the sends of different
interface numbers reach the inner port is not specified.

### Options and margins

`TimingOptions` has builder methods and no public fields, so a field can be
added without a breaking change: `margin_ratio` (default 0.10), `margin_floor`
(default 10 ms), `max_queue` (default 64; 0 is treated as 1) and `drain_limit`
(default 5 s). The options only tighten the contract (D-17).

The margin of a member with a `max` is
`max(margin_ratio × max, min(margin_floor,
max / 2))` (D-5). The floor is capped
at half of `max`, so a signal with `max ≥ 2 ms` is not refused by the default
options. The margin covers the lateness of the timer and the transport delay,
including the period at which a WebSocket server reads changes, because the
server sends on its own tick and merges the commits made between two ticks. The
10 ms floor is a conservative default for a loaded Linux host; a real-time
target can lower it.

`MemberMargins<I>` sets a `Margin` (ratio and floor) for single range signals
and events of the outer interface, in place of the margin of the options. This
replaced the earlier rule that one margin applies to every member
(driftsys/ridl#1532). For an event the floor of an entry also sets the delay of
a retry after an inner `Busy` (D-48). An entry for a strict signal, a command, a
query or a fixed member has no effect. `MemberMargins::member` covers the outer
interface only, because the ordinal of a nested member can equal an outer
ordinal. `MemberMargins::member_in` sets the margin for one member of one nested
instance, named by an `Instance<N>` of `ridl-rt`, where `N` is the generated
marker type of the nested member; a member of an instance with no entry uses the
options.

Checks when the wrapper is built:

- `max − margin < 1 ms` for a range signal: `TimedError::RefreshUnmeetable`.
  With the default options this cannot happen for `max ≥ 2 ms`.
- A strict period below 1 ms (the reference accepts `us`) is below the timer
  resolution and returns `TimedError::PeriodTooShort`. A strict period has no
  margin check; its ticks are exact deadlines.
- A margin below `margin_floor` because of the `max / 2` cap, and
  `max − margin < min`, are logged with `tracing::warn!` once when the wrapper
  is built, naming the interface and the member. They are not returned, because
  the caller has nothing to act on (D-43). The second case includes `@[X..X]`,
  which the compiler reports as RIDL-108. Such a log line is not a compiler
  diagnostic, so it takes no lint code.
- For a member of a nested instance the errors are the `Instance*` variants of
  `TimedError`, which name the interface number.

### The timer and its shortcuts

`Timer<W>` is `#[must_use]`. `Timer::run` (feature `tokio`) is a plain `fn` that
marks the timer as started when it is called and returns the future; it is not
an `async fn`, because an `async fn` would mark the flag only on the first poll,
which a busy runtime can delay past guard 3 (D-46). `Timer::run_blocking`
(feature `std`) blocks the calling thread and marks the flag on entry. Each
returns a `DrainReport` after the last clone of the wrapper is dropped and the
pending sends are done (D-14). There is no hidden spawn (D-11).

`TimedPairExt` adds two shortcuts on the returned pair (D-42): `spawn_thread()`
runs `run_blocking` on a thread and needs `std` only, and `spawn()` runs `run`
as a tokio task and, like `tokio::spawn`, panics outside a runtime. Each returns
a handle (`ThreadTimer`, `TaskTimer`) with `join`; the tokio handle also has
`abort`, which abandons what is still held. Dropping a handle without `join`
leaves the timer running. The shortcuts add no rule: the spawn is named in the
call.

`DrainReport` is `#[non_exhaustive]` (D-47) and counts, per member, the
occurrences dropped by the time to live (`ttl_dropped`), the occurrences dropped
by `drain_limit` (`drain_dropped`), the occurrences that `raise` refused with
`Busy` (`refused`) and the sends that the inner port refused, `Busy` excluded
(`send_failed`). `nested` holds one report for each nested instance that has
something to report; the four lists count the outer interface only.
`Timed::report` returns a snapshot while the timer runs.

Draining takes up to one `min` for a held signal value, up to one period for the
unsent value of a strict signal, and up to the queue length times `min` for an
event queue. An occurrence that the inner port keeps refusing with `Busy` is
dropped once its time to live passes; an event with no `max` has no time to
live, so it is dropped after `drain_limit` of refusals (D-41). The timer
therefore always returns. Aborting the task or ending the thread abandons what
is still held.

### A timer that does not run

Three guards turn a forgotten timer into an error instead of a silent loss of
the latest value (D-21):

1. `Timer` is `#[must_use]`.
2. Dropping a `Timer` without running it sets a shared "stopped" flag; the next
   `set`, `invalidate`, `touch` or `raise` returns `Detached`. The flag is also
   set when a running timer stops for any reason, including a panic, and when
   the future that `run` returns is dropped before its first poll.
3. If a deadline falls due while the timer has never started and the wrapper is
   more than 1 s old, the next call returns `Detached`.

`Detached` from guard 3 is sticky (D-40): it does not clear if the timer starts
afterwards, because `run` and `run_blocking` find the flag set and return at
once. The guards report a loss only on a later call. A last write followed by no
call at all, with a timer that never runs, is still lost silently; `#[must_use]`
is the only guard for that case. A timer that runs late is not detached:
lateness is never reported as `Detached`.

### Send errors

The wrapper keeps its own copy of each written value and calls the inner port
only when it publishes. It never stages a held value in the inner port, because
the inner port's next `commit` for another member would publish it early and
break `min`. So the inner port checks a value only when it is sent, and an error
from that send is not returned by a later `set`, `invalidate` or `raise`: the
port contracts say a call that returns `TooLarge` did not stage its value, and a
producer using `?` or retrying on `Err` would lose or repeat a value that was
accepted. The error is logged with `tracing::warn!`, counted in the drain report
and kept per member, in one slot holding the first failure, for
`Timed::take_error(ord)` and `Timed::take_error_of(iface, ord)`. The slot holds
a `DeferredError`, which wraps the `WriteError` or `RaiseError` that the inner
port returned (D-25, D-39 as revised). A failed value is not retried, and a
failed send opens no `min` window, because nothing was published.

When the inner port refuses a value with `TooLarge { cap }`, the wrapper caches
`cap` for that member and checks later values against it at `set` or `raise`,
returning `TooLarge` at once; that value really is refused, so the contract
holds. The wrapper cannot check before the first refusal, because the limit
lives in the runtime, and the cached `cap` assumes the limits do not change
after start. A `raise` sent at once returns the inner port's error directly,
including `Busy`, because the call itself made the send. `Detached` is global
and sticky. `commit` reports nothing; leading-edge sends follow the deferred
rule because they are made inside `commit`.

### The sinks

With the `tokio` feature, `Timed::signal_sink::<M>()` and
`Timed::event_sink::<M>()` consume a `Timed` clone and return a
`futures_sink::Sink` for one member, where `M` is the generated interaction
marker type (D-12). There are two names because one generic name cannot cover
both kinds on stable Rust. The marker carries the member and the payload type,
so the sink encodes the value, knows its ordinal and can see its event queue
without a codegen change. A sink built from a `Publisher` and a setter cannot
work: the `Publisher`'s port is private, so it could not see the queue, and a
`Busy` in `start_send` would lose the value. These two sinks cover members of
the outer interface. `Timed::signal_sink_in::<M, N>(instance)` and
`Timed::event_sink_in::<M, N>(instance)` return the same sinks for one member of
one nested instance.

| `Sink` method | signal          | event                                                |
| ------------- | --------------- | ---------------------------------------------------- |
| `poll_ready`  | always `Ready`  | push the buffered item; `Pending` while it cannot go |
| `start_send`  | stage the set   | put the occurrence in the sink's one-item buffer     |
| `poll_flush`  | `commit`        | push the buffered item; `Ready` once it is admitted  |
| `poll_close`  | as `poll_flush` | as `poll_flush`                                      |

Each event sink has a buffer of one occurrence, so `start_send` never fails
after another sink took the last place between `poll_ready` and `start_send`. A
waiting sink registers its waker in a list kept per event, not in one slot, so
several sinks on the same event are all woken when a place frees (D-41). The
sink is a port clone: dropping it after `poll_close` lets the timer return.

## Signals

### Range signals

The bounds come from the member descriptors by ordinal. An untimed signal has
the default range in the IR already. `@[min..]` throttles and never refreshes;
`@[..max]` refreshes and never throttles. A "write" below is a value handed to
the core by a clone's `commit`.

State machine of one range signal, as built:

| State  | Event                       | Action                                                    | Next   |
| ------ | --------------------------- | --------------------------------------------------------- | ------ |
| Idle   | write                       | send in this `commit`, open the `min` window, set refresh | Window |
| Idle   | refresh due                 | `touch`, open the window, reset refresh                   | Window |
| Idle   | `touch`                     | as a refresh due now                                      | Window |
| Window | write                       | hold it                                                   | Held   |
| Window | `touch`                     | mark the refresh due at the window end                    | Window |
| Window | `min` ends, refresh not due | nothing                                                   | Idle   |
| Window | `min` ends, refresh due     | `touch`, open the window, reset refresh                   | Window |
| Held   | write                       | replace the held value                                    | Held   |
| Held   | `touch`                     | nothing: the held value is newer and will be sent         | Held   |
| Held   | `min` ends                  | send the held value, open the window, reset refresh       | Window |

Rules:

- **Leading edge immediate (D-3).** A write after a quiet period of at least
  `min` is sent inside the caller's `commit`, not by the timer, because a delay
  before the envelope is stamped would be invisible to the consumer's freshness
  check.
- **Trailing edge by the timer.** Writes inside the window are held and only the
  newest is kept. When the window ends the timer sends it, even if no later
  write comes, never earlier than the end of the window.
- **Refresh by `touch` (D-4)** at `max − margin` after the last publication. Any
  publication, including a trailing send and a refresh, restarts the countdown.
- **The refresh never fires inside a window (D-31).** The refresh deadline is
  `max(last publication + max − margin, end of the current window)`. If a value
  is held when the refresh falls due, the held value is sent and that send is
  the refresh. So a refresh can neither break `min` nor replace a held value
  with the old one. When `max − margin < min`, `min` wins: the refresh goes out
  at the end of the window, and the age a consumer sees can pass `max`. The
  build warning reports this case.
- **A refresh opens a `min` window (D-8)**, because `min` is the minimum
  interval between publications.
- **A producer `touch` never replaces a held value (D-38)**, and a `touch`
  before the first write is ignored.
- **A refused refresh is not retried at once (D-49).** It opens no window, and
  the next refresh comes `max − margin` after the refusal. A retryable
  `WriteError`, if one is added, would get the delay of D-48.
- **`invalidate` is a write**, throttled the same way. A write of the same value
  counts as a write (D-13); deciding that a value is unchanged is the producer's
  call.
- **A signal that was never written sends nothing (D-26)**: no refresh and no
  strict period until its first write.
- **A commit can be split (D-22).** Each signal keeps exactly its own `min`: if
  `a` is inside its window and `b` is not, `b` goes now and `a` at the end of
  its window, and a consumer can briefly see the new `b` with the old `a`. The
  owner chose this over holding the whole commit, which would delay a fast
  signal by the slowest `min` in the same commit. Values that must stay
  consistent belong in one signal with a struct payload.

### Strict periodic signals

`@Xms` promises the rate itself: the timer sends the latest committed value
every X ms, and `set` and `invalidate` only stage. There is no leading edge and
no throttle. The first committed write is sent inside that `commit`, and that
send is `t0`; if the inner port refuses it, no `t0` is set and the next
committed write is again a first write. Ticks are anchored at `t0 + n·X` (D-33),
so lateness does not accumulate. When the timer wakes for a due tick it sends
only if at least X/2, rounded up, has passed since the last send; otherwise it
sends nothing and waits for the next anchored tick (D-44, as revised). So two
sends are never closer than X/2, and a timer that is always late still sends
once per period. A tick that is not sent does not move the anchor, and the next
tick index is computed from `now`, so missed ticks are skipped. A tick with no
new value sends a `touch`. The owner's "every X exactly" (D-9) is therefore this
rate: the average interval is X and none is below X/2, which is what an rmdl
base clock needs. On shutdown the timer sends a committed value that was not yet
sent at its next tick, then returns; an unchanged signal sends no final `touch`.
The period is never shortened by a margin, because a consumer may integrate
samples assuming `dt = X`. An author who wants only freshness declares `@[..X]`.

The tolerance a consumer applies to a strict signal is the consumer's own
verdict (see "The consumer side"); it replaced the plan to add a tolerance to
`Freshness::of` for strict signals.

## Events

An event's occurrences are queued, never merged (ridl reference §5: every
occurrence matters). The rules, as built:

- **`raise`** sends at once only when no `min` window is open and the event's
  queue is empty (D-37). Otherwise the occurrence joins the end of a FIFO queue
  for that event and the timer sends one occurrence per `min`. An occurrence
  sent at once while others wait would overtake them and break per-event order.
- **Admission by projected send time (D-15).** The core knows when each queued
  occurrence will be sent: the end of the current window (or of the retry delay
  after an inner `Busy`, or `now` if the timer is late), then one `min` later
  for each place ahead. A `raise` is admitted only if its projected send time is
  at most `raise time + max − margin`; otherwise it returns `RaiseError::Busy`,
  counted in `refused`. A fixed queue length cannot do this, because the head of
  the queue may already have waited part of its `max`. With an empty queue and a
  fresh window this admits `(max − margin) / min` queued occurrences, rounded
  down, which is 0 when `max − margin < min`; the build warns for such an event.
- **`max_queue`** caps the queue length as well. It bounds `@[min..]` (no time
  to live, so no projected-time limit). Memory is at most
  `max_queue ×
  Payload::MAX_SIZE` per event, allocated as the queue fills.
- **No `min`** (`@[..max]`): no throttle and no queue; `raise` goes straight to
  the inner port.
- **No annotation**: an untimed event receives the default `@[100ms..1000ms]` in
  the IR, so the wrapper throttles it at 100 ms. That is the contract, not a
  choice of the wrapper.
- **Trace context (D-27).** A queued occurrence keeps the `TraceContext` passed
  to `raise` and sends it with the occurrence.
- **Time to live at send.** An occurrence that has waited longer than `max` when
  its turn comes is dropped and counted in `ttl_dropped`. In normal operation
  the admission rule prevents this.
- **`Busy` from the inner port at send.** The occurrence stays at the head of
  its queue, no window opens, and it is retried after
  `max(1 ms, min(margin_floor,
  min))` with the same stamp (D-48, as revised,
  replacing D-35). Waiting a full `min` or `margin_floor` could push an
  occurrence past its time to live, and the 1 ms bound stops a retry loop with a
  zero floor. A send refused for any other reason is not sent again and is
  recorded as a deferred error.
- **Order** is kept per event, not across events: each event has its own
  throttle. The reference detects loss per channel (`seq`), so this meets it.
- **The stamp (D-29, resolved).** The first design stamped the envelope when an
  occurrence was sent, because `EventSink::raise` takes no timestamp, so a
  queued occurrence looked fresher to the consumer by up to `max − margin`. As
  built, the wrapper reads the inner port's `Clock` once when the program raises
  the occurrence and sends it with `EventRaiseAt::raise_at` and that time,
  whether it sends at once or after the throttle held it, so the envelope stamp
  is the raise time (driftsys/ridl#1500; the contract is in
  [the `ridl-rt` design record](ridl-rt.md)). The throttle and the time to live
  use the wrapper's own monotonic clock. A consumer-side check of the time to
  live on the stamp is not applied by the consumer of this crate. An occurrence
  that a remote provider raises over the WebSocket server is still stamped on
  arrival (driftsys/ridl#1504).

Example, `@[50ms..500ms]`: the margin is 50 ms. A burst of 11 raises at t = 0
sends the first at once and opens a window to 50 ms. The next 9 are projected at
50, 100, … 450 ms, each at most 0 + 500 − 50, and are queued. The eleventh would
go at 500 ms, past 450 ms, and is refused with `Busy`.

## The core and the timer

```text
producer code (sync thread or tokio task)
          |
          | set / invalidate / touch / raise / commit
          v
+------------------+
| Publisher<Timed> |   generated, unchanged
+------------------+
          |
          v
+------------------+   now / decide    +------------------+
|   Timed handle   | ----------------> |   timing core    |
+------------------+                   +------------------+
          |                                      ^
          | send now                             | asks: due members, next deadline
          | (leading edge)                       |
          v                                      |
+------------------+   due: send       +------------------+
|    inner port    | <---------------- |      Timer       |
+------------------+   + one commit    +------------------+
```

The core (`engine`) is pure code: no clock, no thread, no executor. The time is
an argument, a monotonic count in microseconds. It holds one state per member
(range, strict, event or passive), the held bytes, the event queues, each
member's deferred error and size cap, and it answers `on_commit`, `on_raise`,
`next_deadline` and `due`. It needs only `core` and `alloc`, so a driver for a
target with no operating system can be added later (D-20); none is built. Every
timeline in this record is a test of the core with a fake clock (the engine's
`*_tests` modules).

**The clock base (D-18).** The core uses monotonic time only:
`tokio::time::Instant` when the `tokio` feature is on, for `run` and
`run_blocking` alike, and `std::time::Instant` when it is off. The inner port's
`Clock` (TAI microseconds on the PTP time base) stamps envelopes and is read by
the wrapper only to stamp an event occurrence (D-29). A step of the PTP clock
therefore cannot stall the timer or make a deadline look overdue. If the port's
clock runs at a slightly different rate from the monotonic clock, two sends
exactly `min` apart can show a little less than `min` on the stamps; that
difference is accepted and is not corrected.

**Deadlines are exact (D-36).** The core does not round to a grid. This replaced
the first design's slot grid (D-6, D-30), which snapped deadlines to a step by
decade of the bound. Each kind of deadline may move in one direction:

| Deadline      | May go early                     | May go late             |
| ------------- | -------------------------------- | ----------------------- |
| trailing send | never (breaks `min`)             | by the timer's lateness |
| event release | never (breaks `min`)             | by the timer's lateness |
| refresh       | by up to the early window (D-45) | never by design         |
| strict tick   | never                            | by the timer's lateness |

**Batching by early refreshes (D-7, D-36).** When the timer wakes for any
deadline it also sends every refresh due within the early window of `now`, in
the same inner `commit`. The early window is `min(margin, (max − margin) / 2)`
(D-45), so an early refresh never comes sooner than `(max − margin) / 2` after
the last publication, and never inside an open `min` window. A wake-up by a
notification with no deadline due sends no early refresh. Only refreshes are
sent early in this way. Quiet signals on one port therefore pull their refreshes
together over time. The crate builds no timer wheel: tokio has one, and
deadlines in the same millisecond share one wake-up. The reduction in wake-ups
is an estimate, not a measurement: no benchmark of the core exists.

**One wake-up.** The timer sleeps until `next_deadline()` (`sleep_until` in
`run`, a condition variable with a timeout in `run_blocking`), locks the shared
state, calls `due(now)`, calls `set`, `invalidate` or `touch` on the inner port
for each due signal and `raise_at` for each due event, then one `commit`, and
unlocks. It is woken when a `commit` creates an earlier deadline, when a `raise`
queues the first occurrence, and when the last clone is dropped. The shared
state holds both a condition variable and a waker slot, and these events notify
both, so the same handle works with both features on (D-28). `run` registers its
waker and reads `next_deadline` under the same lock, so a wake-up between the
two cannot be lost.

**Locking.** The clones and the timer share one `std::sync::Mutex` holding the
core and the inner port. Every step under the lock is synchronous, and the lock
is never held across an `.await`. The inner port's `commit` must not block on
I/O; the ports in the workspace meet this. The lock ignores poisoning, as the
loopback's does: a panic in the timer sets the "stopped" flag, and the producer
then sees `Detached`, not a panic of its own. The checks that `set` makes before
staging read only atomics shared by the clones: the stopped flag, the started
flag, the creation time and the earliest deadline, and the member's cached `cap`
(D-40).

**One timer per wrapper.** There is no shared scheduler. Each `timed()` call
returns its own `Timer`. Under tokio a task per wrapper is cheap; in synchronous
code the application chooses which thread runs `run_blocking`.

## Nested instances

An interface whose `Interface::NESTED` lists instances of other interfaces is
timed as one unit by one `Timed` (this replaced D-16 for nested instances only;
D-16 still holds for unrelated interfaces: a second unrelated interface uses its
own `attach()` and its own wrapper). The core keeps one timing state for each
interface number, the outer number and each instance, so a signal of an instance
keeps its `min` window apart from the outer signal with the same ordinal. A
number listed twice, or the outer number, uses its first entry. The decision to
time instances inside the one wrapper is recorded in ADR-0038; this record adds
what the crate does:

- `take_error_of(iface, ord)` returns the deferred error of an instance member;
  `take_error(ord)` covers the outer interface.
- `DrainReport::nested` holds one report per instance that has something to
  report.
- `MemberMargins::member`, `signal_sink`, `event_sink` and
  `ConsumeOptions::signal` apply to the outer interface only. Their siblings
  `member_in`, `signal_sink_in`, `event_sink_in` and `ConsumeOptions::signal_in`
  take an `Instance<N>` and apply to one member of that nested instance. The
  compiler refuses a member that is not of the nested interface and an instance
  that is not of the outer interface.
- The consumer yields the `Update::Instance*` variants for a signal of an
  instance.

## The consumer side

`ConsumeExt::consume::<I>()` takes a port and returns a `TimedConsumer`, which
yields `Update` items: the samples and occurrences of the port, `Update::Stale`
once when the staleness bound of a signal passes with no newer sample, and
`Update::Fresh` before the next newer sample. The consumer has its own small
parker, gate and sleep handling and does not reuse the timer machinery of the
provider side, because that machinery is tied to the plans and held values of a
`Timed`, which a consumer does not have; the two sides share the member
descriptors only. The first design described this side as a later item and
planned a tolerance for strict signals in `Freshness::of`; as built, the bound
is `Member::staleness_bound_with` of a `Tolerance` (an allowance plus, under a
strict period, a factor), which the consumer reads from the port per interface
number (`SignalReader::tolerance`) so that it agrees with a read of the same
port. The default and the rounding rules of `Tolerance` belong to
[the `ridl-rt` design record](ridl-rt.md) (driftsys/ridl#1533). `ConsumeOptions`
replaces the tolerance for one consumer. The deadlines are in the clock of the
port, so a port whose clock does not follow real time, such as the loopback with
its manual clock, never makes a signal stale by waiting. With the `tokio`
feature the consumer is a `futures_core::Stream`.

## The timed bind of a component

`TimedComponent` is an extension trait over a component: `timed_publisher`,
`timed_publisher_with` and `timed_publisher_with_margins` bind a provider face
over a timed producer port taken from a `PortSource`, the way
`Component::provide` binds one over the port itself. Each returns the face, a
clone of the timed port for `take_error` and `report`, and the timer, which it
does not start. The error `TimedBindError` has a `Source` variant for a source
that returns no producer port and a `Timing` variant for a timing that cannot be
met; the cause of a source error is left to its `source()`. The bind over a face
with nested members times its views with no change of call. The generated code
chapter shows the call.

## Decisions

Every id below is kept so records that cite it still resolve. "Replaced" and
"amended" say what changed since the first design.

| #    | Decision                                                                                                                                                   | By                         |
| ---- | ---------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------- |
| D-1  | Approach A: a new crate with a port wrapper                                                                                                                | owner                      |
| D-2  | Producer side, signals and events first; the consumer side and lifecycle signals later (the consumer side has since been built)                            | owner                      |
| D-3  | Leading edge immediate; trailing send by the timer; latest value always sent                                                                               | owner                      |
| D-4  | Refresh by `touch` at `max − margin`                                                                                                                       | owner                      |
| D-5  | Margin = max(10 % of `max`, min(10 ms, `max` / 2)), both overridable; per member since driftsys/ridl#1532 (cap at `max` / 2 added by Claude)               | owner                      |
| D-6  | (replaced by D-36) Slot step by decade of the bound                                                                                                        | owner                      |
| D-7  | No second timer wheel; batching by early refreshes                                                                                                         | owner                      |
| D-8  | A refresh opens a `min` window                                                                                                                             | owner                      |
| D-9  | Strict periodic: send every X exactly, read as the rate; the consumer tolerance is the `Tolerance` of driftsys/ridl#1533                                   | owner                      |
| D-10 | `(port, timer) = inner.timed::<I>()?`; `timed_with`; `TimingOptions` builder; `timed_with_margins` added                                                   | owner                      |
| D-11 | `Timer::run` (tokio) and `Timer::run_blocking` (std); no hidden spawn                                                                                      | owner                      |
| D-12 | Sinks under `tokio`, built from the marker type: `signal_sink::<M>()` and `event_sink::<M>()` (the first design named one `sink::<M>()`)                   | owner                      |
| D-13 | Equal-value writes count as writes                                                                                                                         | owner                      |
| D-14 | The timer finishes the last pending send before it returns                                                                                                 | owner                      |
| D-15 | Events: FIFO queue, admission by projected send time, cap `max_queue`, `Busy` when refused, time-to-live drop at send                                      | owner                      |
| D-16 | One wrapper per interface; a second unrelated interface uses `attach()`. The nested instances of an interface are timed by the wrapper of the outer one    | owner (proposed by Claude) |
| D-17 | Options only tighten the contract                                                                                                                          | owner (proposed by Claude) |
| D-18 | The core runs on monotonic time; the port's `Clock` stamps envelopes                                                                                       | Claude                     |
| D-19 | A non-member `(interface, ordinal)` is refused with `Contract`                                                                                             | Claude                     |
| D-20 | Core written for `core` + `alloc`; no embedded driver now                                                                                                  | Claude                     |
| D-21 | A dropped, stopped or never-started timer surfaces as `Detached`; a late timer does not                                                                    | Claude                     |
| D-22 | A commit can be split per signal; consistency goes in one struct signal                                                                                    | owner                      |
| D-23 | The crate is built to be published on crates.io                                                                                                            | owner                      |
| D-24 | Timing from the generated constants; catalog mismatch is the face's check                                                                                  | Claude                     |
| D-25 | Own copy of values; send errors per member (see D-39 as revised); only `Detached` is global                                                                | Claude                     |
| D-26 | A never-written signal sends nothing until its first write                                                                                                 | Claude                     |
| D-27 | A queued event keeps its `TraceContext`                                                                                                                    | Claude                     |
| D-28 | Condition variable and waker both notified; works with both features on                                                                                    | Claude                     |
| D-29 | (resolved) Queued events were stamped at send; `EventRaiseAt::raise_at` now stamps the raise time (driftsys/ridl#1500)                                     | owner                      |
| D-30 | (replaced by D-36) Keep the slot grid; the refresh is ordered after the window end                                                                         | owner                      |
| D-31 | The refresh never fires inside a window; at the window end a held value is the refresh; `min` wins over the margin                                         | Claude                     |
| D-32 | Staging per clone; only committed values are held or sent                                                                                                  | Claude                     |
| D-33 | Strict ticks anchored at `t0 + n·X`; missed ticks skipped; an unchanged tick sends `touch`                                                                 | Claude                     |
| D-34 | `Timed` forwards `Attached` and `Encoded`; implements `SignalWriter`, and `EventSink` when the inner port has `Clock` and `EventRaiseAt` (amended by D-29) | Claude                     |
| D-35 | (replaced by D-48) An inner `Busy` on a queued event: retry `min` later                                                                                    | Claude                     |
| D-36 | The slot grid is dropped: exact deadlines; early refreshes are sent in any deadline wake-up (window amended by D-45; replaces D-6, D-30)                   | owner                      |
| D-37 | A raise is sent at once only when no window is open and its queue is empty                                                                                 | Claude                     |
| D-38 | A producer `touch` never replaces a held value                                                                                                             | Claude                     |
| D-39 | (revised) A send error is logged, counted and kept for `take_error`, never returned by a later call; `cap` cached after the first `TooLarge`               | owner                      |
| D-40 | Guard-3 `Detached` is sticky; a write with no later call is not reported; atomics for the lock-free checks                                                 | Claude                     |
| D-41 | Event sinks: one-item buffer, a waker list per event; drain bounded by time to live or `drain_limit`                                                       | Claude                     |
| D-42 | Shortcuts `spawn()` (tokio) and `spawn_thread()` (std) on the `(Timed, Timer)` pair                                                                        | owner                      |
| D-43 | Partial-timing warnings go to `tracing::warn!` at build; `timed` returns `Result<(Timed, Timer), TimedError>`                                              | owner                      |
| D-44 | (revised) A due strict tick is sent only if X/2 has passed since the last send; no interval below X/2; a constantly late timer still sends each period     | owner                      |
| D-45 | Early window `min(margin, (max − margin) / 2)`; notification wake-ups send no early refresh                                                                | owner                      |
| D-46 | `run` is a plain `fn` returning a future; it and the spawn shortcuts mark the timer started when called                                                    | owner                      |
| D-47 | `run`, `run_blocking` and `join` return a `#[non_exhaustive]` `DrainReport`                                                                                | owner                      |
| D-48 | (revised) An inner `Busy` on a queued event is retried after `max(1 ms, min(margin_floor, min))` (replaces D-35)                                           | owner                      |
| D-49 | A refused refresh opens no window; next attempt after `max − margin`; a retryable `WriteError` would get the D-48 delay                                    | owner                      |

## Risks the design named, and what exists

- **A refresh reaches a WebSocket client.** A committed `touch` in the loopback
  gets a new envelope and bumps the interface's generation, the loopback's scan
  reports every changed entry without comparing bytes, and the server publishes
  every scanned change, so a touch-only commit reaches a remote client. The
  WebSocket tests cover it (`touch_reaches_client` in
  `crates/ridl-transport-ws/tests/serve.rs`).
- **The clock base** (D-18) and **locking** (no lock across an `.await`) are
  covered by the tokio and blocking tests of the crate.
- **Memory.** One held copy per signal, up to its `Payload::MAX_SIZE`; up to
  `max_queue × Payload::MAX_SIZE` per event.
- **The batching estimate** of the early refreshes has no benchmark.

## Not built

Open items, each with its issue:

- driftsys/ridl#1488 — move the freeze baseline once a release publishes the
  crate. The rest of that issue is done: the two weak tests are tightened,
  `examples/cabin/timed`, which `just demo` runs, exercises a generated
  `Publisher<Timed<I, W>>`, and each of the two sink wake-ups is documented
  where it happens and stays as it is, because each costs at most one poll.
- driftsys/ridl#1490 — timing for a TypeScript provider. No TypeScript code
  applies producer timing, and `Timed` cannot be the `P` of `Providing<P>`,
  which requires `Attached`, `Encoded`, `Clock`, `SignalWriter`, `EventSink` and
  `Handler` for a whole catalog while `Timed` serves one interface. A TypeScript
  provider's data is untimed, and `Providing` discards the remote stamp.
- driftsys/ridl#1491 — one wrapper over several interfaces with one commit.
- driftsys/ridl#1492 — generated per-member sinks, which need a codegen change.
- driftsys/ridl#1493 — the call throttle of a `command` or `query` (reference
  §9.3 `min`).
- driftsys/ridl#1504 — keep a remote producer's event stamp when the clocks are
  synchronized.

Without an issue yet:

- Signals that report the connection or lifecycle state of a component, service
  or interface.
- A thread-free mode (`next_deadline` and `run_due`) for a producer's own loop
  or a target with no operating system.
- A Kotlin version of the wrapper: a `TimedWriter` decorator over the existing
  `SignalWriter` and `EventSink` ports of `ridl-rt-kt`, driven by
  `Member.timing`. Checked on 2026-11-29 against the Kotlin runtime that
  followed ridl 0.22: its producer side has no timing, and its consumer side
  only polls. `Flow` operators such as `debounce`, `sample` and `conflate` each
  drop the leading edge or the last value, so they do not meet D-3.
- Pause and resume, for the service lifecycle design: a started wrapper takes
  **pause** (stop refreshes and strict ticks, hold queued events) and **resume**
  (send every published signal once, then restart the deadlines from that send,
  which also covers a suspend to RAM, during which monotonic time stops).
  Checked to need no API break: `Timed`'s fields are private and `TimedError` is
  `#[non_exhaustive]`, so new methods on `Timed` or a small control handle are
  additive, and the shared state and the condition variable and waker already
  exist for the notification. Two rules remain for that design: a paused wrapper
  is not `Detached` (guard 3 must not count paused time), and what a write or a
  raise does while paused (held as in a window, or refused with `Busy`).

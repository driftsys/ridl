# Timed producer — design

Status: draft for review, 2026-11-26; slot grid removed 2026-11-29 (D-36).
Tracks driftsys/ridl#1122.

## 1. Intent

The ridl reference gives each timing bound a runtime action per interaction kind
([ridl reference](../specification/ridl-language-reference.md) §9). On the
producing side, a signal's `min` is a debounce and its `max` a refresh ceiling;
an event's `min` is a throttle and its `max` a time to live (TTL). None of these
producer-side actions is built: no code in `ridl-rt`, `ridl-loopback` or
`ridl-transport-ws` reads `min`, re-publishes a quiet signal, or throttles an
event. A producer that wants the behaviour reads the member's `timing` and
writes its own timers.

This design adds a library that applies a signal's and an event's timing on the
producing side, for producers written with tokio and for producers written as
plain synchronous code. The producer keeps the generated `Publisher` and its
methods; it wraps the port it passes to `Publisher::new`.

The owner's requirement that shapes every rule below: **the latest value of a
signal is always sent**. Throttling may delay a value; it never loses the last
one.

## 2. Goals, non-goals, anti-goals

Goals:

- Apply the producer-side actions of §9 for `signal` and `event`: throttle at
  `min`, refresh a quiet signal before `max`, send a strict-periodic signal
  every period, drop an event past its TTL.
- One API for async (tokio) and synchronous producers.
- Batch the sends that fall due together into one `commit` per port.

Non-goals (this work):

- The consumer side: a tolerance on `Freshness::of` for strict-periodic signals,
  runtimes filling in freshness (the loopback reports `Unbounded` today), a
  consumer `Stream`. See §11.
- Signals that report the connection or lifecycle state of a component, service
  or interface. See §11.
- The call throttle of a `command` or `query` (§9.3 `min`).
- A driver for a target with no operating system. The core is written so that
  one can be added (§8.1).
- One wrapper over several interfaces with one shared `commit`.

Anti-goals — the work fails if it does any of these, even if it runs:

- Loses the latest value of a signal.
- Changes a frozen surface (ADR-0029): the generated face, the `ridl-rt` port
  traits, `ridl-rt`'s public API.
- Sends faster than a member's `min` (one stated exception: a strict tick may
  follow a late tick after X/2 or more, §6.2), or lets a range signal's age at
  the consumer pass `max` when the transport delay is within the margin.
- Drops an event without the producer being told. A drop by the TTL, by
  `drain_limit` (§5), or after a refusal by the inner port (§5) is told through
  the drain report and `tracing::warn!`, not through the `raise` that queued it.
- Lets options loosen the contract: `min` and `max` come from the IR, and both
  sides read them from the catalog.

## 3. Constraints

- `ridl-rt` is `no_std`-capable and executor-agnostic. The builds with default
  features off for `thumbv7em-none-eabihf` (`just wasm-check`, `just demo`) must
  keep compiling. The new crate is not a dependency of any of them.
- The port contracts are those of `ridl-rt` ([design](../design/ridl-rt.md),
  [ADR-0021](../decisions/ADR-0021-ridl-rt-0.1-api-and-release.md)). The wrapper
  is a port: it implements `SignalWriter` and `EventSink` and keeps their
  contracts, including "`commit` reports nothing; a detached runtime is reported
  by a later `set`".
- The only `SignalWriter` in the workspace is `ridl-loopback`;
  `ridl-transport-ws` serves loopback state to WebSocket clients.
- A new crate lives at `crates/<crate-name>/` (AGENTS.md), is added to the crate
  list in AGENTS.md, and adds its scope to the explicit `scopes` list of
  `.git-std.toml`.
- Rust 1.88 and edition 2021 for a runtime crate (ADR-0021 decision 10 as
  amended). The crate is built to be published on crates.io, like `ridl-rt`,
  because generated crates are used outside this repository and their producers
  need it from there; `just compat-check` is extended to it (its crate lists are
  written out by hand). Publishing a release stays a maintainer act. `just test`
  and `just lint` cover a workspace member already; a feature set other than the
  default needs its own line in `test-features` and in `lint`.
- ADR-0020 decision 6 owns the layering of runtime crates. The crate adds a
  layer above the port traits, so the decision gets a row for it.

## 4. Approaches

- **A. A new crate with a port wrapper (chosen).** `Timed<I, W>` wraps any port
  `W` and implements `SignalWriter` and `EventSink`, so the generated
  `Publisher<Timed<I, W>>` works unchanged. A pure timing core decides; a thin
  driver (tokio task or a thread) waits. No codegen change, no frozen-surface
  change. The pure core keeps C open.
- **B. A generated `tokio` module** beside the existing `blocking` module, with
  a typed timer per member. Reads naturally, but changes the codegen and a
  frozen face surface, and adds a feature to every generated crate.
- **C. A `no_std` timing engine in `ridl-rt` plus a thin driver.** The most
  reusable, but grows the frozen `ridl-rt` API before the behaviour has been
  used.

The owner chose A: tokio support now without touching a frozen surface.

## 5. API

The crate is `ridl-rt-timed` (working name). Feature `tokio` adds the async
timer and the `Sink` adapter; feature `std` adds the blocking timer.

Three alternative forms. In each, the producer keeps one port clone (`errors`)
to read `take_error`, because the `Publisher` owns its port privately; every
clone, that one included, is dropped before `join`. `AppError` stands for the
application's own error type: `WriteError` and `RaiseError` do not implement
`std::error::Error`.

Tokio, one line (feature `tokio`):

```rust
use ridl_rt::face::{Bind, Publish};
use ridl_rt_timed::{TimedExt, TimedPairExt};

async fn produce(loopback: &Loopback<Proto3>, t: Celsius) -> Result<DrainReport, AppError> {
    let (port, handle) = loopback.attach().timed::<Climate>()?.spawn();
    let errors = port.clone();
    let mut publisher = Publisher::new(port);
    publisher.set_temperature(t)?;
    publisher.commit();
    // ... later: errors.take_error(ordinal)
    drop(publisher);
    drop(errors);
    Ok(handle.join().await?) // waits for the drain
}
```

Thread, one line (feature `std`, no tokio):

```rust
let (port, handle) = loopback.attach().timed::<Climate>()?.spawn_thread();
let mut publisher = Publisher::new(port);
publisher.set_temperature(t)?;
publisher.commit();
drop(publisher);
let report = handle.join().expect("timer thread panicked");
```

Long form, with options and a timer the application runs itself:

```rust
use ridl_rt_timed::{TimedExt, TimingOptions};
use core::time::Duration;

let (port, timer) = loopback.attach().timed_with::<Climate>(
    TimingOptions::default().margin_floor(Duration::from_millis(2)),
)?;
let task = tokio::spawn(timer.run()); // or: std::thread::spawn(move || timer.run_blocking())
let mut publisher = Publisher::new(port);
publisher.set_temperature(t)?;
publisher.commit();
drop(publisher);
let report = task.await?; // JoinHandle<DrainReport>
```

- **`TimedExt`** is an extension trait with a blanket impl for every port that
  implements `Attached + Encoded`. `timed::<I>()` and `timed_with::<I>(options)`
  consume the port and return `(Timed<I, W>, Timer<W>)`.
- **What `Timed` implements.** The generated `Publisher<W>` requires
  `W: Encoded`, plus `SignalWriter` when the interface declares a signal and
  `EventSink` when it declares an event, plus `I: Sizes<W::Encoding>`
  (`crates/ridl-backend-rust/src/face.rs`). So `Timed<I, W>` implements
  `Attached` and `Encoded` (forwarded; it keeps its own copy of the
  `CatalogRef`, which is `Copy`, because `Attached::catalog` cannot borrow
  through the lock), `SignalWriter` when `W: SignalWriter`, and `EventSink` when
  `W: EventSink`. A role handle that is only a writer or only a sink (the
  loopback's `writer()` and `sink()`) can therefore be wrapped. The interface
  type `I` gives the timing table (`I::MEMBERS`) and the interface number, the
  same generated constants the `Publisher` uses; it cannot be inferred from the
  port, so it is named. A deployed catalog that differs from the generated
  constants is the concern of the face's existing catalog check, not of the
  wrapper.
- **`Timed<I, W>`** is `Clone + Send` (for `W: Send`). Its clones share one core
  and one timer, so several publishers (one per producer task) batch together.
  Each clone keeps its **own staging area**, as a `SignalWriter` handle does
  (`crates/ridl-loopback/src/handle.rs`): `set`, `invalidate` and `touch` stage
  on the clone without taking the shared lock, and the clone's `commit` hands
  its staged values to the core under the lock. The checks a `set` makes before
  staging read only atomics shared by the clones: the "stopped" flag, the
  "started" flag, the creation time and the earliest deadline (guard 3; the core
  stores its `next_deadline` in that atomic each time it changes), and the
  member's cached `cap`. Only committed values are ever sent or held; one
  clone's `commit` never publishes another clone's staged values. A `set` or
  `raise` on an `(interface, ordinal)` that is not a member of `I` is refused
  with the `Contract` error of `WriteError` or `RaiseError`, never passed
  through without timing.
- **`TimingOptions`** has builder methods, not public fields, so that a field
  can be added later without a breaking change: `margin_ratio` (default 0.10),
  `margin_floor` (default 10 ms), `max_queue` (default 64), `drain_limit`
  (default 5 s).
- **`Timer<W>`** is `#[must_use]`.
  `run(self) -> impl Future<Output = DrainReport>` is a plain `fn` that sets the
  "started" flag when it is called and returns the future (feature `tokio`;
  spawning it needs `W: Send + 'static`). It is not an `async fn`, because an
  `async fn` would set the flag only when the task is first polled, which on a
  busy runtime can be after guard 3's delay (D-46).
  `run_blocking(self) -> DrainReport` blocks the calling thread (feature `std`)
  and sets the flag on entry. Each returns after the last port clone is dropped
  and the last pending sends are done. `DrainReport` is `#[non_exhaustive]` and
  counts, per member, the occurrences dropped by TTL, by `drain_limit` and after
  an inner refusal, and the signal values whose send failed; it exists now so
  that adding fields later is not a breaking change (D-47). The `join` of the
  `spawn` handles returns it too. Draining takes up to one `min` for a held
  signal value and up to queue length × `min` for an event queue. While
  draining, an occurrence that the inner port keeps refusing with `Busy` is
  dropped once its TTL passes; an event with no `max` (`@[min..]`) has no TTL,
  so during the drain it is dropped after `drain_limit` (an option, default 5 s)
  of refusals. The timer therefore always returns. Aborting the task or killing
  the thread abandons what is still held. The names follow tokio's convention:
  the async method has the plain name.
- **`spawn()` and `spawn_thread()`** are shortcuts on the `(Timed, Timer)` pair
  returned by `timed` and `timed_with`, so the common case needs one line:

  ```rust
  let (port, timer) = loopback.attach().timed::<Climate>()?.spawn();        // feature tokio
  let (port, timer) = loopback.attach().timed::<Climate>()?.spawn_thread(); // feature std
  // ...
  drop(publisher);
  timer.join().await?; // or timer.join() for the thread
  ```

  `spawn()` calls `tokio::spawn(timer.run())` and, like `tokio::spawn`, panics
  outside a tokio runtime. `spawn_thread()` calls
  `std::thread::spawn(move || timer.run_blocking())` and needs `std` only, not
  tokio. Each returns a `#[must_use]` handle over the `JoinHandle` with
  `join()`; the tokio handle also has `abort()`, which abandons what is still
  held, as aborting the task does. Dropping a handle without `join` leaves the
  timer running, as a detached task or thread does. The shortcuts add no rule:
  the spawn is named in the call, so D-11 (no hidden spawn) still holds.
- **`sink::<M>()`** (feature `tokio`) returns a `futures_sink::Sink` for one
  member, built from a `Timed` clone and the generated interaction marker type
  `M` (`port.clone().sink::<climate::Temperature>()`). The marker implements
  `ridl_rt::contract::Signal` or `Event`, which carry the member (`MEMBER`) and
  the payload type, so the sink encodes the value, knows its ordinal, and can
  see its event queue. No codegen change. (A sink built from a `Publisher` and a
  setter cannot work: the `Publisher`'s port is private, so it could not see the
  queue, and a `Busy` in `start_send` would lose the value.)

  | `Sink` method | signal          | event                                                |
  | ------------- | --------------- | ---------------------------------------------------- |
  | `poll_ready`  | always `Ready`  | push the buffered item; `Pending` while it cannot go |
  | `start_send`  | stage the set   | put the occurrence in the sink's one-item buffer     |
  | `poll_flush`  | `commit`        | push the buffered item; `Ready` once it is admitted  |
  | `poll_close`  | as `poll_flush` | as `poll_flush`                                      |

  Each event sink has a buffer of one occurrence, so `start_send` never fails
  after another sink took the last place in the queue between `poll_ready` and
  `start_send`; the occurrence waits in the buffer instead. A waiting sink
  registers its waker in a list kept per event, not in one slot, so several
  sinks on the same event are all woken when a place frees. The sink is a port
  clone: dropping it after `poll_close` is what lets the timer return.

**Errors** keep the existing types. `timed` and `timed_with` return a
`TimedError` when a member's timing cannot be met (§6.3).

The wrapper keeps its own copy of each written value and calls the inner port
only when it publishes. It never stages a held value in the inner port, because
the inner port's next `commit` (for another member's leading edge) would publish
it early and break `min`. As a result, the inner port checks a value only when
it is sent. An error from that send is **not** returned by a later `set`,
`invalidate` or `raise`: the port contracts say a call that returns `TooLarge`
did not stage or raise its value, and a producer using `?` or retrying on `Err`
would then lose or repeat a value that was in fact accepted (D-39, as revised).
Instead the error is logged with `tracing::warn!`, counted in the drain report,
and kept per member, in one slot holding the first failure, for
`Timed::take_error(&self, ord: Ordinal) -> Option<DeferredError>`, where
`DeferredError` holds the `WriteError` or `RaiseError` the inner port returned.
A failed value is not retried, and a failed send opens no `min` window, because
nothing was published. A refused refresh (`touch`) follows the same rule: it is
logged, counted in `send_failed` and kept for `take_error`, and the next attempt
comes `max - margin` after the refusal, with no short retry, because no
`WriteError` that a port returns from `touch` can clear (D-49). When the inner
port refuses a value with `TooLarge { cap }`, the wrapper caches `cap` for that
member and checks later values against it at `set` or `raise`, returning
`TooLarge` at once; that value really is refused, so the contract holds. The
wrapper cannot check before the first refusal: the limit lives in the runtime,
and the cached `cap` assumes the runtime's limits do not change after start; the
generated constants give only each payload's `Payload::MAX_SIZE`. A `raise` sent
at once (§7) returns the inner port's error directly, including `Busy`, because
the call itself made the send. `Detached` is different: it is global and sticky,
and every later call on any member returns it. `commit` reports nothing, as
`SignalWriter::commit` specifies. Leading-edge sends follow the same rule,
because they are made inside `commit`. The wrapper checks membership itself at
`set` (a non-member is refused at once). A timing that the wrapper can meet only
in part is logged with `tracing::warn!` once, when the wrapper is built, naming
the interface and the member; it is not returned, because the caller has nothing
to act on (D-43). `tracing` is a dependency with its default features off, so
the core stays `no_std`. Such a log line is not a compiler diagnostic, so it
takes no lint code (ADR-0024 codes are for compiler diagnostics).

`Timed::report(&self) -> DrainReport` returns a snapshot of the counts while the
timer runs, so TTL drops are visible before shutdown. `run` and `run_blocking`
return an empty report at once when they find the "stopped" flag set. The drop
guard of guard 2 lives inside the future returned by `run`, so a future dropped
before its first poll also sets "stopped".

**A timer that does not run.** Three guards turn a forgotten timer into an
error, not into a silent loss of the latest value:

1. `Timer` is `#[must_use]`.
2. Dropping a `Timer` without running it sets a shared "stopped" flag; the next
   `set`, `invalidate`, `touch` or `raise` returns `Detached`.
3. `run` (when called), `run_blocking` (on entry), `spawn()` and
   `spawn_thread()` (before spawning) set a "started" flag. If a deadline falls
   due while the timer has never started, and the wrapper was created more than
   1 s earlier, the next call returns `Detached`.

`Detached` from guard 3 is sticky like any other `Detached`, and does not clear
if the timer starts afterwards: `run` and `run_blocking` find the "stopped" flag
set and return at once. A timer started more than 1 s after the wrapper was
created, with a deadline already due, is a programming error, and this makes it
visible at once rather than intermittently.

The guards report a loss only on a later call. A last write followed by no call
at all (the producer stops writing, and the timer never runs) is still lost
silently; `#[must_use]` is the only guard for that case, and the crate
documentation says so.

A timer that runs late is not detached: lateness is never reported as
`Detached`. The "stopped" flag is also set when a running timer stops for any
reason, including a panic (through a drop guard).

## 6. Signals

### 6.1 Rules

The bounds come from `I::MEMBERS` by ordinal. An untimed signal has the default
range in the IR already (§9.1). `@[min..]` throttles and never refreshes;
`@[..max]` refreshes and never throttles.

A "write" below is a value handed to the core by a clone's `commit`; values
staged on a clone and not yet committed are not seen by the core.

| State  | What happens                | Action                                                    | Next   |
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

**The refresh never fires inside a window.** The refresh deadline is
`max(last publication + max − margin, end of the current window)`. A refresh
that falls due while a window is open waits for the window to end. If a value is
held at that moment, the held value is sent, and that send is the refresh. So a
refresh can neither break `min` nor replace a held value with the old one. When
`max − margin < min`, `min` wins: the refresh goes out at the end of the window,
`min` after the last publication. The age a consumer sees then reaches `min`
plus the transport delay, which is closer to `max` than the margin intends, and
passes `max` when `min ≥ max` or when the transport delay exceeds `max − min`.
§6.3 reports this case as a warning.

- **Leading edge immediate.** A write after a quiet period of at least `min` is
  sent inside the caller's `commit`, not by the timer. `commit` already batches
  one producer cycle, and a delay before the envelope is stamped would be
  invisible to the consumer's freshness check.
- **Trailing edge by the timer.** Writes inside the window are held; only the
  newest is kept. When the window ends, the timer sends it, even if no later
  write comes, at the exact end of the window or later, never earlier. This is
  the rule that keeps the latest value.
- **Refresh by `touch`** at `max − margin` after the last publication. Any
  publication, including a trailing send and a refresh, restarts the countdown.
  The refresh may go early (§8.2), never late.
- **A `touch` by the producer** is a refresh requested now. It never replaces a
  held `set` or `invalidate`: a held value is newer than the last sent one, and
  sending it is the refresh. A `touch` before the first write is ignored.
- **A refused refresh is not retried at once.** A `touch` that the inner port
  refuses opens no `min` window, and the next refresh comes `max - margin` after
  the refusal (D-49). A `WriteError` that is retryable, if one is added later,
  gets the delay of D-48.
- **A refresh is a publication**: it opens a `min` window (§9 defines `min` as
  the minimum interval between publications). A change just after a refresh
  waits up to `min`.
- **`invalidate` is a write**: throttled the same way; a refresh while invalid
  re-affirms the invalid state.
- **A write with the same value counts.** The wrapper does not compare bytes;
  deciding that a value is unchanged is the producer's call.
- **`commit` on the wrapper** sends the members that are outside their window to
  the inner port with one inner `commit`; the others wait for the end of their
  window. The inner port stamps the envelope when it sends.
- **A commit can be split.** Without the wrapper, several `set`s followed by one
  `commit` give one coherent publication (the `SignalWriter` contract). With the
  wrapper, each signal keeps exactly its own `min`: if `a` is inside its window
  and `b` is not, `b` goes now and `a` at the end of its window, and a consumer
  can briefly see the new `b` with the old `a`. The owner chose this over
  holding the whole commit, which would delay a fast signal by the slowest `min`
  in the same commit. Values that must stay consistent belong in one signal with
  a struct payload; the crate documentation says so.
- **A signal that was never written** sends nothing: no refresh and no strict
  period until its first write. The refresh countdown starts at the first
  publication. (The loopback also ignores a `touch` on a channel that was never
  published.)

Example, `@[100ms..1s]`, one column = 10 ms:

```text
time (ms)   0         100       200       300       400
            |----+----|----+----|----+----|----+----|
writes      a  b  c                  d
sent        a         c              d
min window  <--min---><--min--->     <--min--->
```

Same signal, one column = 100 ms, margin 100 ms:

```text
time (ms)   0         1000      2000      3000
            |----+----|----+----|----+----|
publish     a        t        t b        t
```

### 6.2 Strict periodic `@Xms`

The timer sends the latest committed value every X ms; `set` and `invalidate`
only stage. There is no leading edge and no throttle. The first committed `set`
or `invalidate` is sent inside that `commit`, and that send is `t0`. If the
inner port refuses that first send, no `t0` is set and the next committed write
is again a first write; an `invalidate` counts as a first write like a `set`.
Ticks are anchored at `t0 + n·X`, where `t0` is the first send, so lateness does
not accumulate. When the timer wakes for a due tick, it sends if at least X/2
has passed since the last send of that signal; otherwise it sends nothing and
waits for the next anchored tick (D-44, as revised). So two sends are never
closer than X/2, and a timer that is always late (for example 0.7·X late on
every wake-up) still sends once per period. A tick that is not sent does not
move the anchor. A tick with no new value since the previous one sends a
`touch`. Because ticks are anchored, the interval after a late tick is shorter
than X by that tick's lateness; the average rate is exactly X, and no interval
is shorter than X/2. The owner's "every X exactly" (D-9) is read as this rate,
which is what an rmdl base clock needs. On shutdown, the timer sends a committed
value that was not yet sent at its next tick, then returns; an unchanged signal
sends no final `touch`. The period is never shortened by a margin: `@Xms`
promises the rate itself (it drives rmdl base clocks, and a consumer may
integrate samples assuming `dt = X`). The age a consumer sees just before the
next sample is X plus the transport delay; the tolerance for that belongs to the
consumer and is a step-2 item (§11). An author who wants only freshness declares
`@[..X]` instead.

### 6.3 Margin

`margin = max(margin_ratio × max, min(margin_floor, max / 2))`, by default
`max(10 % of max, min(10 ms, max / 2))`. The floor is capped at half of `max`,
so that a signal with `max < 20 ms` is not refused by the default options (with
a plain 10 ms floor, one such signal would make the whole interface a
`TimedError`); for such a signal the margin is smaller than the floor, and
§6.3's warning names it. The margin covers timer lateness and transport delay.
The 10 ms floor is a conservative default for a loaded Linux host; tokio usually
wakes within about 1 ms, and a real-time target can lower the floor.

Checks when the wrapper is built:

- `max − margin < 1 ms` for a range signal: `TimedError` (the refresh would fall
  due again at once). With the default options this cannot happen for
  `max ≥ 2 ms`; options that raise `margin_ratio` or `margin_floor` can cause
  it.
- A margin smaller than `margin_floor` because of the `max / 2` cap: a warning
  in the log.
- `max − margin < min`: a warning in the log (the refresh conflicts with the
  throttle; `min` wins, and the consumer's age can pass `max`, §6.1). This
  includes `@[X..X]`, which the compiler already reports as RIDL-108.

A strict period has no margin check. Its ticks are exact deadlines. A period
below 1 ms (legal: the reference accepts `us`) is below the timer resolution the
crate promises and returns `TimedError`.

The margin also has to cover the period at which the WebSocket server reads
changes, because the server sends on its own tick and merges the commits made
between two ticks.

## 7. Events

An event's occurrences are queued, never merged (§5: "Every occurrence matters;
occurrences are queued, not coalesced").

- **`raise`** sends at once only when no `min` window is open **and** the
  event's queue is empty. Otherwise the occurrence joins the end of a FIFO queue
  for that event, and the timer sends one occurrence per `min`. (An occurrence
  sent at once while others wait would overtake them and break per-event order.)
- **Admission by projected send time.** The core knows when each queued
  occurrence will be sent: the end of the current window, then one `min` later
  for each place ahead. A `raise` is admitted only if its projected send time is
  at most `raise time + max − margin`; otherwise it returns `RaiseError::Busy`
  ("cannot accept now, retryable"). A fixed queue length cannot do this, because
  the head of the queue may already have waited part of its `max` when a new
  occurrence arrives. With an empty queue and a fresh window this admits
  `(max − margin) / min` queued occurrences, rounded down, which is 0 when
  `max − margin < min`; the wrapper logs a warning at build for such an event,
  as §6.3 does for signals. The margin covers the timer's lateness, so an
  admitted occurrence is not expected to expire.
- **`max_queue`** (default 64) caps the queue length as well. It bounds
  `@[min..]` (no TTL, so no projected-time limit) and very large ratios. Memory
  is at most `max_queue × Payload::MAX_SIZE` of the event per event, allocated
  as the queue fills.
- **No `min`** (`@[..max]`): no throttle and no queue; `raise` goes straight to
  the inner port.
- **No annotation**: an untimed event receives the default `@[100ms..1000ms]` in
  the IR (§5.1, §9.1), so the wrapper throttles it at 100 ms. That is the
  contract, not a choice of the wrapper.
- **Trace context**: a queued occurrence keeps the `TraceContext` passed to
  `raise` and sends it with the occurrence. It counts in the memory bound.
- **TTL at send**: an occurrence that has waited longer than `max` when its turn
  comes (a timer far behind, repeated `Busy` from the inner port) is dropped. In
  normal operation the queue size prevents this; a test covers the boundary.
- **`Busy` from the inner port** when the timer sends: the occurrence stays at
  the head of its queue and is retried after
  `max(1 ms, min(margin_floor, min))`: no publication happened, so no window
  applies; waiting a full `min` or `margin_floor` could push an occurrence past
  its TTL, and the 1 ms lower bound stops a retry loop with a zero floor (D-48,
  as revised). Occurrences behind it wait (order is kept), their projected send
  times move, and the TTL applies to each.
- **`Sink`**: `poll_ready` is `Pending` while the queue is full, so a forwarded
  stream waits for room.

Example, `@[50ms..500ms]`: margin 50 ms. A burst of 11 raises at t = 0 sends the
first at once and opens a window to 50 ms. The next 9 are projected at 50, 100,
… 450 ms, each at most 0 + 500 − 50, and are queued. The eleventh would go at
500 ms, past 450 ms, and is refused with `Busy`.

Two consequences:

- **Resolved deviation from §5 and §9 (D-29, resolved 2026-11-30 under
  driftsys/ridl#1500).** The design above stamped the envelope when an
  occurrence was sent, because `EventSink::raise` takes no timestamp, so a
  queued occurrence looked fresher to the consumer than it was, by up to
  `max − margin`. The wrapper now reads the runtime's `Clock` when the program
  raises the occurrence and sends it with `EventRaiseAt::raise_at` and that
  time, so the stamp is the raise time. The consumer-side check of the TTL on
  the stamp is not implemented in this workspace. A remote provider's occurrence
  over the WebSocket server is still stamped on arrival (driftsys/ridl#1504).
- Order is kept per event, not across events: each event has its own throttle.
  The reference detects loss per channel (`seq`), so this meets it.

## 8. Core and timers

```text
producer code (sync thread or tokio task)
          |
          | set_x / invalidate_x / raise_x / commit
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

### 8.1 The core

Pure code: no clock, no thread, no executor. The time is an argument. It holds
each member's state (§6.1), the held bytes, the event queues, each member's
deferred error and size cap (§5), and the deadlines ordered by time. It is
written for `core` plus `alloc`, so that a driver for a target with no operating
system can be added later; no such driver is built now.

```rust
impl Core {
    /// A clone's commit: its staged values become writes (§6.1).
    fn on_commit(&mut self, staged: Staged, now: Instant) -> Sends;
    fn on_raise(&mut self, ord: Ordinal, bytes: &[u8], trace: Option<TraceContext>, now: Instant)
        -> Result<Admit, RaiseError>;
    fn next_deadline(&self) -> Option<Instant>;
    fn due(&mut self, now: Instant) -> Sends;
}
```

The core's time is monotonic (`Instant` here stands for a monotonic count in
microseconds, so that the core needs only `core` and `alloc`).

Every timeline in this document is a test of the core with a fake clock.

### 8.2 Deadlines and batching

Every deadline is exact; the core does not round to a grid (D-36). The timer
wakes at the earliest deadline. Each kind of deadline has one direction it may
move:

| Deadline      | May go early                     | May go late             |
| ------------- | -------------------------------- | ----------------------- |
| trailing send | never (breaks `min`)             | by the timer's lateness |
| event release | never (breaks `min`)             | by the timer's lateness |
| refresh       | by up to the early window (D-45) | never by design         |
| strict tick   | never                            | by the timer's lateness |

Batching uses the one free direction: when the timer wakes for any deadline, it
also sends every refresh due within the early window of `now`, in the same inner
`commit`. The early window is `min(margin, (max − margin) / 2)`, so an early
refresh never comes sooner than `(max − margin) / 2` after the last publication
(D-45). A wake-up by a notification (a commit or a raise), with no deadline due,
sends no early refresh. A refresh sent early is still a publication (it restarts
the countdown and opens a `min` window), and it costs one frame less than a
separate wake-up. Only refreshes ride this way; a trailing send, an event and a
strict tick wait for their own deadline. A refresh is never sent early inside an
open `min` window (§6.1 still holds).

Quiet signals on one port therefore pull their refreshes together over time:
after one early send, their countdowns are within one early window of each
other, and they stay grouped while they stay quiet. Rough estimate, to be
measured (§10): 200 quiet signals with `max = 1 s` (margin 100 ms) settle at
about 10 wake-ups per second instead of 200.

The crate does not build a timer wheel: tokio already has one, and deadlines in
the same millisecond already share one wake-up.

### 8.3 One wake-up

1. The timer sleeps until `next_deadline()`: `tokio::time::sleep_until` in
   `run`, a condition variable with a timeout in `run_blocking`.
2. It locks the shared state and calls `core.due(now)`, with `now` read from
   monotonic time (`tokio::time::Instant` or `std::time::Instant`). The core
   works on monotonic time only; the inner port's `Clock` (TAI microseconds on
   the PTP time base) is used by the inner port to stamp envelopes and is never
   read by the wrapper. A step of the PTP clock therefore cannot stall the timer
   or make a deadline look overdue. The timers never fire early, so a trailing
   send is never inside `min` on monotonic time. The consumer evaluates `min` on
   envelope stamps (§9.2); if the port's clock runs at a slightly different rate
   from the monotonic clock, two sends exactly `min` apart can show a little
   less than `min` on the stamps. That difference is accepted and is not
   corrected by the wrapper.
3. It calls `set(bytes)`, `touch` or `raise` on the inner port for each due
   member and each refresh due within the early window (§8.2, D-45), then one
   `commit`, and unlocks.

The timer is woken when a `commit` creates an earlier deadline, when a `raise`
queues the first occurrence of an event, and when the last clone is dropped (so
that it drains and returns). The shared state holds both a condition variable
(for `run_blocking`) and a waker slot (for `run`), and these three events notify
both, so the same handle works with both features on, whichever way the timer is
run. `run` registers its waker and reads `next_deadline` under the same lock, so
a wake-up between the two cannot be lost.

### 8.4 Locking

The handle clones and the timer share one `std::sync::Mutex` holding the core
and the inner port. Every step under the lock is synchronous; the lock is never
held across an `.await`. The inner port's `commit` must not block on I/O; the
ports in the workspace meet this (the loopback commits in process, and the
WebSocket server sends from its own session). The lock is taken with a helper
that ignores poisoning, as the loopback's `lock` does: a panic in the timer sets
the "stopped" flag (§5), and the producer then sees `Detached`, not a panic of
its own.

### 8.5 One timer per wrapper

There is no shared scheduler object. Each `timed()` call returns its own
`Timer`. Under tokio a task per wrapper is cheap, and deadlines in the same
millisecond already share one wake-up of tokio's timer. In synchronous code the
application decides which thread runs `run_blocking`, so it controls the number
of threads.

## 9. Decisions

| #    | Decision                                                                                                                                                | By                         |
| ---- | ------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------- |
| D-1  | Approach A: a new crate with a port wrapper                                                                                                             | owner                      |
| D-2  | Producer side, signals and events; consumer side and lifecycle signals later                                                                            | owner                      |
| D-3  | Leading edge immediate; trailing send by the timer; latest value always sent                                                                            | owner                      |
| D-4  | Refresh by `touch` at `max − margin`                                                                                                                    | owner                      |
| D-5  | Margin = max(10 % of `max`, min(10 ms, `max` / 2)), both overridable (cap at `max` / 2 added by Claude)                                                 | owner                      |
| D-6  | (replaced by D-36) Slot step by decade of the bound                                                                                                     | owner                      |
| D-7  | No second timer wheel; batching by early refreshes (§8.2)                                                                                               | owner                      |
| D-8  | A refresh opens a `min` window                                                                                                                          | owner                      |
| D-9  | Strict periodic: send every X exactly; consumer tolerance in step 2                                                                                     | owner                      |
| D-10 | `(port, timer) = inner.timed::<I>()?`; `timed_with`; `TimingOptions` builder                                                                            | owner                      |
| D-11 | `Timer::run` (tokio) and `Timer::run_blocking` (std); no hidden spawn                                                                                   | owner                      |
| D-12 | `sink::<M>()` under `tokio`, in this work (was `into_sink(setter)`, which cannot be built)                                                              | owner                      |
| D-13 | Equal-value writes count as writes                                                                                                                      | owner                      |
| D-14 | The timer finishes the last pending send before it returns                                                                                              | owner                      |
| D-15 | Events: FIFO queue, admission by projected send time, cap `max_queue`, `Busy` when refused, TTL drop at send                                            | owner                      |
| D-16 | One wrapper per interface; a second interface uses `attach()`                                                                                           | owner (proposed by Claude) |
| D-17 | Options only tighten the contract                                                                                                                       | owner (proposed by Claude) |
| D-18 | The core runs on monotonic time; the port's `Clock` only stamps envelopes                                                                               | Claude                     |
| D-19 | A non-member `(interface, ordinal)` is refused with `Contract`                                                                                          | Claude                     |
| D-20 | Core written for `core` + `alloc`; no embedded driver now                                                                                               | Claude                     |
| D-21 | A dropped, stopped or never-started timer surfaces as `Detached`; a late timer does not                                                                 | Claude                     |
| D-22 | A commit can be split per signal; consistency goes in one struct signal                                                                                 | owner                      |
| D-23 | The crate is built to be published on crates.io                                                                                                         | owner                      |
| D-24 | Timing from the generated constants; catalog mismatch is the face's check                                                                               | Claude                     |
| D-25 | Own copy of values; send errors per member (see D-39 as revised); only `Detached` is global                                                             | Claude                     |
| D-26 | A never-written signal sends nothing until its first write                                                                                              | Claude                     |
| D-27 | A queued event keeps its `TraceContext`                                                                                                                 | Claude                     |
| D-28 | Condition variable and waker both notified; works with both features on                                                                                 | Claude                     |
| D-29 | (resolved 2026-11-30) Queued events were stamped at send; `EventRaiseAt::raise_at` now stamps the raise time                                            | owner                      |
| D-30 | (replaced by D-36) Keep the slot grid; the refresh is ordered after the window end                                                                      | owner                      |
| D-31 | The refresh never fires inside a window; at the window end a held value is the refresh; `min` wins over the margin                                      | Claude                     |
| D-32 | Staging per clone; only committed values are held or sent                                                                                               | Claude                     |
| D-33 | Strict ticks anchored at `t0 + n·X`; missed ticks skipped; an unchanged tick sends `touch`                                                              | Claude                     |
| D-34 | `Timed` forwards `Attached` and `Encoded`; implements `SignalWriter` or `EventSink` when the inner port does                                            | Claude                     |
| D-35 | (replaced by D-48) An inner `Busy` on a queued event: retry `min` later                                                                                 | Claude                     |
| D-36 | The slot grid is dropped: exact deadlines; early refreshes ride any deadline wake-up (window amended by D-45; replaces D-6, D-30)                       | owner                      |
| D-37 | A raise is sent at once only when no window is open and its queue is empty                                                                              | Claude                     |
| D-38 | A producer `touch` never replaces a held value                                                                                                          | Claude                     |
| D-39 | (revised 2026-11-29) A send error is logged, counted and kept for `take_error`, never returned by a later call; `cap` cached after the first `TooLarge` | owner                      |
| D-40 | Guard-3 `Detached` is sticky; a write with no later call is not reported; atomics for the lock-free checks                                              | Claude                     |
| D-41 | Event sinks: one-item buffer, a waker list per event; drain bounded by TTL or `drain_limit`                                                             | Claude                     |
| D-42 | Shortcuts `spawn()` (tokio) and `spawn_thread()` (std) on the `(Timed, Timer)` pair                                                                     | owner                      |
| D-43 | Partial-timing warnings go to `tracing::warn!` at build; `timed` returns `Result<(Timed, Timer), TimedError>`                                           | owner                      |
| D-44 | (revised) A due strict tick is sent only if X/2 has passed since the last send; no interval below X/2; a constantly late timer still sends each period  | owner                      |
| D-45 | Early window `min(margin, (max − margin) / 2)`; notification wake-ups send no early refresh                                                             | owner                      |
| D-46 | `run` is a plain `fn` returning a future; it and the spawn shortcuts set "started" when called                                                          | owner                      |
| D-47 | `run`, `run_blocking` and `join` return a `#[non_exhaustive]` `DrainReport`                                                                             | owner                      |
| D-48 | (revised) An inner `Busy` on a queued event is retried after `max(1 ms, min(margin_floor, min))` (replaces D-35)                                        | owner                      |
| D-49 | A refused refresh follows the refused-set rule; next attempt after `max - margin`; a retryable `WriteError` would get the D-48 delay                    | owner                      |

## 10. Risks to verify first

1. **That the WebSocket server forwards a refresh.** From the code: a committed
   `touch` in the loopback gets a new envelope and bumps the interface's
   generation (`crates/ridl-loopback/src/store.rs`); the loopback's scan reports
   every entry changed since the last mark without comparing bytes; and the
   server, in scanning mode, publishes every scanned change
   (`crates/ridl-transport-ws/src/server/session.rs`, `poll_signals`). So a
   touch-only commit reaches a remote client. The port-level conformance test
   `touch_republishes_the_current_value_without_changing_it` covers the port; no
   test covers the WebSocket frame. The first task adds that end-to-end test.
   The server sends on its own tick and merges the commits made between two
   ticks, so the margin must also cover that tick (§6.3).
2. **The clock base.** The core uses monotonic time and the envelope uses the
   port's `Clock`. A test steps the port's clock forward and backward and checks
   that the timer neither stalls nor reports `Detached`.
3. **Locking.** No lock held across an `.await`; a test runs a sync producer and
   the tokio timer together.
4. **Memory.** One held copy per signal, up to its `Payload::MAX_SIZE`; up to
   `max_queue × Payload::MAX_SIZE` per event.
5. **The batching estimate** in §8.2 is an estimate until a fake-clock benchmark
   of the core measures wake-ups and frames for quiet signals.

## 11. Later (step 2 and after)

- Consumer side: landed under driftsys/ridl#1489.
- Signals for the connection and lifecycle state of components, services and
  interfaces.
- A "raised at" timestamp for queued events: landed under driftsys/ridl#1500
  (D-29 resolved).
- A Kotlin version of the wrapper: a `TimedWriter` decorator over the existing
  `SignalWriter` and `EventSink` ports of `ridl-rt-kt`, driven by
  `Member.timing` and passed to the generated `<Iface>Publisher(port)`, so no
  generator change and no change to the existing API (checked 2026-11-29 against
  ridlc-gen-kotlin 0.6.1, which follows ridl 0.22.0). Its producer side has no
  timing today, and its consumer side only polls; `Flow` operators such as
  `debounce`, `sample` and `conflate` each drop the leading edge or the last
  value, so they do not meet D-3.
- TypeScript (checked 2026-11-29): no TypeScript code applies producer timing or
  checks freshness, and the generated TS client is consumer-only. A TS producer
  publishes only through the WebSocket provider (`provide`), which reaches a
  Rust runtime through the server's `Providing<P>`. `Timed` cannot be used as
  the `P` of `Providing`. `Providing<P>` requires `P` to implement `Attached`,
  `Encoded`, `Clock`, `SignalWriter`, `EventSink` and `Handler`; `Timed`
  implements only `Attached`, `Encoded`, `SignalWriter` and `EventSink`, for one
  interface, while `Providing` serves a whole catalog. So a TypeScript
  provider's data is untimed: `Providing` discards the remote stamp, and the
  node stamps the commit. Timing for it, if needed, would be a TypeScript
  wrapper over `Provision` (driftsys/ridl#1490).
- One wrapper over several interfaces (`timed::<(A, B)>()`) with one `commit`.
- A thread-free mode (`next_deadline` and `run_due`) for a producer's own loop
  or a target with no operating system.
- Generated per-member sinks (`temperature_sink()`), which need a codegen
  change.
- The call throttle of a `command` or `query`.

### 11.1 Pause and resume: checked to need no API break

The service lifecycle design (a later release) needs a started wrapper to take
two inputs: **pause** (stop refreshes and strict ticks, hold queued events, when
the service deactivates) and **resume** (send every published signal once, then
restart the deadlines from that send, when the service activates or after a
suspend to RAM, during which monotonic time stops). `run` and `run_blocking`
consume the `Timer`, so the input cannot go through it. It can go through the
state that the port clones and the timer already share (§8.4), as additive API
only:

- New methods on `Timed` (for example `pause(&self)` and `resume(&self)`), or a
  small control handle that `Timed` returns. `Timed`'s fields are private and
  `TimedError` is `#[non_exhaustive]`, so neither is a breaking change.
- The core gains a paused state; while paused, `next_deadline` reports no
  refresh, tick or event release. Resume touches every published signal in one
  inner `commit` and resets each refresh countdown and tick anchor from it. The
  core's types are crate-private, so this is internal.
- The timer already wakes on a shared condition variable and a waker (§8.3,
  D-28); pause and resume notify both.

Two rules a later design must settle, not this work: a paused wrapper is not
`Detached` (guard 3 must not count paused time), and what a write or a raise
does while paused (held as in a window, or refused with `Busy`). Nothing in this
work's API needs to change for either.

## 12. Left to the builder

- The crate's final name and its scope in `.git-std.toml`.
- The internal types of the core (`Sends`, `Admit`, the deadline queue).

- Test layout, and where the benchmark lives.

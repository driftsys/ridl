# Raise time of queued events, and the loopback clock — design

Issue: driftsys/ridl#1500 (deviation D-29 of
`docs/archive/2026-11-26-timed-producer-design.md`). Follows #1489
(consumer-side timing) and #1496 (Node timings).

## 1. Intent

A consumer, typically a display, must not treat an event occurrence as current
after its lifetime (`max`, ridl §5.2) has passed. Today the timed producer of
`ridl-rt-timed` queues occurrences to apply the event throttle, and the runtime
stamps each one when it is sent, not when the program raised it. A queued
occurrence therefore looks younger than it is, and a consumer can accept it up
to about 2 × `max` after it was raised.

A second problem was found while designing the fix: the loopback, the runtime of
this workspace, has only a manual clock that starts at 0 and moves on
`Loopback::advance`. A real program on the loopback never sees time pass, so
signal freshness (#1489) and event lifetimes never expire there.

## 2. Goals

- G1. A queued occurrence carries the time at which the program raised it, read
  from the runtime's clock.
- G2. The loopback can stamp from a clock that follows real time, or from a
  clock the runtime implementer supplies, while tests keep the manual clock.

## 3. Non-goals

- Clock synchronization between machines. It belongs to each runtime's
  implementation of `Clock::now`: gPTP, a system clock kept in step by
  `phc2sys`, or any other scheme (§6).
- A rule in ridl for a link whose two ends do not share a time base (a phone, a
  cloud service, a diagnostic tool). The transport for such a link converts
  stamps; that is the transport implementer's work, outside this design.
- TypeScript and Kotlin runtimes. The TypeScript provider applies no timing
  (#1490).

## 4. Anti-goals

- No change to the existing `Clock` contract or to `EventSink::raise`. A runtime
  outside this repository that implements today's traits keeps compiling and
  keeps working.
- No change to the frame (frame specification §8): the envelope stamp is already
  defined as the time the sender raised the occurrence (ridl §3.1).
- A runtime must never accept a stamp later than its own clock, and stamps on
  one event channel must never go backwards.

## 5. Decisions (owner, 2026-11-30)

- D1. **The runtime implementer supplies the clock, as infrastructure.** The
  program never sets or sees it. The existing `Clock` port of `ridl-rt` is that
  supply point, and it stays unchanged: `now()` returns microseconds since the
  PTP epoch on the TAI time scale.
- D2. **Synchronized time is the expected case (A); conversion at the receiver
  is the fallback (B), and both are the implementer's choice.** ridl states no
  tolerance and no fallback protocol. A vehicle with a PTP reference clock
  implements `now()` from its gPTP-synchronized clock, and stamps are then
  directly comparable across machines.
- D3. **`raise_at` is accepted.** One additive extension trait carries the raise
  time from the timed producer to the runtime.
- D4. **A remote producer's occurrence keeps being stamped on arrival** (§8.5).

## 6. What a `Clock` implementation must provide (guidance, not a new contract)

These follow from how stamps are used and are written into the `Clock` rustdoc
as guidance to implementers; the trait itself does not change.

- It does not step backwards. A correction is applied gradually (slewed).
- It is cheap: it is called for every stamp, freshness read and timer.
- It does not block and cannot fail.
- In a vehicle gPTP domain with an arbitrary time scale (no GNSS), the time base
  is the domain's time rather than true TAI. Lifetimes and freshness only use
  differences between times, so they stay correct; only comparison with wall
  clock time is affected.
- Before synchronization, or after it is lost, the implementation chooses what
  to do (hold over on the local oscillator, or report the fault), and still must
  not step backwards.

## 7. Approaches considered

| Approach                                           | Trade-off                                                                                 | Outcome    |
| -------------------------------------------------- | ----------------------------------------------------------------------------------------- | ---------- |
| A. Extension trait `EventRaiseAt` with `raise_at`  | Additive; existing runtimes untouched; the timed producer requires it                     | **Chosen** |
| B. A "raised at" field in the frame                | Redundant: the stamp already means "raised at"; changes the wire format                   | Rejected   |
| C. A provided method on `EventSink` taking a stamp | A runtime that keeps the default ignores the stamp silently, so the defect returns unseen | Rejected   |
| D. The timed producer stops queueing events        | No new trait, but the event throttle is lost                                              | Rejected   |

## 8. Design

### 8.1 `EventRaiseAt` (`ridl-rt`)

```rust
pub trait EventRaiseAt: EventSink {
    fn raise_at(
        &mut self,
        iface: InterfaceNo,
        ord: Ordinal,
        bytes: &[u8],
        trace: Option<TraceContext>,
        stamp: Timestamp,
    ) -> Result<(), RaiseError>;
}
```

- The runtime stamps the occurrence with `stamp` instead of its own `now()`.
  Everything else is as `raise`: the sequence number, the size limit, the owner
  check, delivery and the trace context.
- The runtime refuses, and raises nothing, when `stamp` is later than its
  `now()`, or earlier than the stamp of the previous occurrence on the same
  event channel. A channel is one event, `(interface, ordinal)`, in one runtime;
  the first occurrence on a channel is not constrained; a stamp equal to the
  previous one is accepted (call C3). The refusal is a new variant of
  `RaiseError`, which is `#[non_exhaustive]`, so the addition is not breaking.
  Its name is left to the builder.
- `raise(…)` keeps its meaning: it is `raise_at(…, now())`.

### 8.2 The timed producer (`ridl-rt-timed`)

- When the program raises an occurrence, the producer reads `port.now()` once
  and keeps that time with the occurrence (call C1).
- Every send uses `raise_at` with the kept time: an immediate send as well as a
  throttled release, so stamps on one channel cannot go backwards (call C2).
- The producer's throttle deadlines and its drop of a queued occurrence past its
  lifetime keep their own monotonic clock (`shared.now()`, an `Instant` base),
  as they do now. Both clocks measure the same interval since the raise, each on
  its own base; the stamp is the only value the runtime compares with its clock
  (call C1).
- A refusal of `raise_at` is handled as any other `RaiseError` of a deferred
  send today (`note_refusal`, `DeferredError::Raise`): the occurrence is dropped
  and the error reported. With a clock that does not step backwards it cannot
  happen (call C2).
- The producer's port bound gains `Clock + EventRaiseAt`, as the consumer
  requires `SignalWake`. `ridl-rt-timed` is unreleased, so this breaks no user.

### 8.3 Runtimes in this workspace

- `ridl-loopback` implements `EventRaiseAt`, on the aggregate `Loopback` and on
  the event provider role handle, and on a `Node` attachment.
- `ridl-transport-ws` is unchanged: it has no `EventSink` implementation of its
  own, and its server keeps stamping a remote provider's occurrence on receipt.
  See §8.5.
- `ridl-rt-conformance` gets a flag and tests for `EventRaiseAt`: the stamp is
  delivered unchanged; a future stamp and a stamp older than the previous one
  are refused and raise nothing.

### 8.4 The loopback clock (`ridl-loopback`)

- The existing constructors keep the manual clock, so existing tests and
  programs are unchanged (call C4). New constructors take a clock source: the
  manual clock (today's behaviour, moved by `advance`), a system clock converted
  to TAI, or any `Clock` the runtime implementer supplies (for example one read
  from a gPTP hardware clock).
- System clock to TAI: the standard library gives UTC; TAI is UTC plus the
  current leap-second count (37 s since 2017). The constant and its limit (it
  must be updated if a leap second is added) are documented. The system clock
  can step; the loopback never returns a time earlier than the last one it
  returned.
- `advance` on a source that is not the manual clock panics with a message that
  names the source (call C4).
- The crate already requires `std`, so the system clock needs no feature gate.
- Reads (#1489, #1496) and the timed consumer read the loopback's `now()`, so
  freshness and lifetimes expire in real time on a non-manual source.

### 8.5 A remote producer over WebSocket

The server keeps stamping an occurrence from a remote provider when the frame
arrives (owner, 2026-11-30). The occurrence looks younger than it is by the link
delay; the only remote producer today, the TypeScript one, applies no timing and
sends each occurrence when it is raised. Keeping the producer's stamp where the
clocks are synchronized is tracked as driftsys/ridl#1504.

## 9. Constraints

- `ridl-rt` stays `no_std`; the trait adds no allocation.
- MSRV and edition 2021 for the published crates (`just compat-check`).
- Additive public API in `ridl-rt` follows ADR-0021 decision 13 and updates the
  freeze dumps; cargo-semver-checks must pass.

## 10. Documents to update

- ridl reference §9: remove deviation D-29.
- `docs/archive/2026-11-26-timed-producer-design.md`: mark D-29 resolved.
- `TimedConsumer` rustdoc and `docs/design/ridl-loopback.md`.
- The `Clock` rustdoc: the guidance of §6.
- ADR-0020's documents table if it lists the port traits.

## 11. Calls made after the builder check (designer, 2026-11-30)

- C1. The raise time is read once from `port.now()`; the producer's own
  scheduling stays on its monotonic clock.
- C2. Every send uses `raise_at`; a refusal is handled as an existing deferred
  raise error.
- C3. The ordering rule is per `(interface, ordinal)` in one runtime; the first
  occurrence is free; equal stamps are accepted.
- C4. Existing loopback constructors keep the manual clock; `advance` panics on
  another source.

## 12. Left to the builder

- Names: the trait, its refusal variant, the clock source type and its
  constructors.
- Whether the loopback's clock source is a generic parameter or a boxed trait
  object.
- The staging into PRs, with the loopback clock (§8.4) able to land on its own.

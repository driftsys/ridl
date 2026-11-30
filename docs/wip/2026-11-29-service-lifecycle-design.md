# Service lifecycle — design

Status: draft, 2026-11-29. Awaiting the owner's approval.

Order of work, set by the owner on 2026-11-29: the timed producer
(driftsys/ridl#1122) and the generated component attach
([`2026-11-27-component-attach-tables-design.md`](../archive/2026-11-27-component-attach-tables-design.md))
in a first release, then this design in a second release. This design builds on
the attach design: it uses its `PortSource` object, its `Requires` marker trait
and the `instances` module.

## Intent

A consumer needs one way to tell whether a service it requires is active, and
whether the service stopped, restarted or was suspended since the consumer last
looked. A provider needs one way to say that it is ready or stopping, for one
service and for every service of its process.

## Goals

1. One mechanism that covers a crash, activity, and suspend to RAM followed by
   resume.
2. Calls to activate and to deactivate every service of a process at once.
3. A rule for stamps and freshness across a suspend.

## Non-goals

- No suspend or power policy in `ridl-rt` or in generated code. Suspend is an
  event of the machine; the runtime and the component react to it.
- No syntax in rsdl.
- No TypeScript or Kotlin generation in this work.

## Anti-goals

- Lifecycle state on a port, on an interface or on a per-component object.
- Callbacks or a state machine in `ridl-rt`.

## Design

Today the only lifecycle signal is the `Detached` error of a port operation.
Three concerns need more than that: a crash, activity (a service that is ready,
or stopping), and suspend to RAM followed by resume.

**One counter per service instance**, held by the runtime:

- An odd value means active. An even value means inactive. Zero means never
  activated.
- The provider adds one when it activates and one when it deactivates.
- The runtime adds one when an active provider dies, so the counter of a dead
  service is never odd.
- A consumer reads the counter. The parity says whether the service is active
  now. A difference from the value read before says that the service stopped,
  restarted or was suspended in between, including a restart too short to
  observe as inactive.

**One counter per node**, which the runtime raises when the machine suspends and
when it resumes. A consumer then sees the discontinuity even when a component
did not deactivate before the suspend.

The level is the service, for three reasons. The system declares and grants
services. A consumer requires an interface, and the system wires that interface
to one service instance. The interfaces of one service start and stop together;
two interfaces that need separate lifecycles belong in two services.

| Concern            | Origin                      | Who raises the counter        |
| ------------------ | --------------------------- | ----------------------------- |
| Crash              | the process                 | the runtime, service counter  |
| Ready, stopping    | the provider's code         | the provider, service counter |
| Process shutdown   | the component's entry point | the provider, every service   |
| Suspend and resume | the machine                 | the runtime, node counter     |

`ridl-rt` gains one trait beside `PortSource`. The runtime client implements it
on the same object, which every crate of a component already shares:

```rust
pub trait Lifecycle {
    type Error;
    fn set_active(&self, instance: InstanceNo, active: bool) -> Result<(), Self::Error>;
    fn activation<I: Interface>(&self) -> Result<Activation, Self::Error>;

    // provided: loops over the services this source attached
    fn activate_all(&self) -> Result<(), Self::Error>;
    fn deactivate_all(&self) -> Result<(), Self::Error>;
}
pub struct Activation { pub service: u64, pub node: u64 }
impl Activation {
    pub const fn is_active(&self) -> bool;                 // service is odd
    pub fn same_as(&self, earlier: &Activation) -> bool;   // both counters equal
}
```

`activation::<I>()` answers for the service instance that provides `I` to the
caller. The generated component marker bounds it on `Requires<I>`, like a bind.

`deactivate_all` is correct in every case: suspend, shutdown, a panic handler.
`activate_all` is correct on resume, where every feature still holds its state.
On a cold start it states that every feature has published its first values; a
component whose features start at different times activates each service when
that service is ready.

Activation is separate from attach. A provider that has attached and has not yet
published its first values is not active.

**The clock.** `ridl-rt` computes freshness from `now - stamp`. A clock that
stops during suspend makes a value stamped before a long suspend look fresh
after it. Two rules follow:

- A runtime should stamp with a monotonic clock that counts across suspend
  (`CLOCK_BOOTTIME` on Linux, not `CLOCK_MONOTONIC`). Every member with a
  staleness bound then becomes stale after resume until its provider publishes
  again, with no code in the component. Wall-clock time is not a substitute: it
  is set from outside and can go backwards.
- A stamp is comparable only inside one activation. A consumer treats a value
  from an earlier activation as stale, whatever its stamp. This covers what the
  clock does not: a member with no staleness bound, a call that was in flight,
  an event subscription, and a suspend of one side only, where the two sides do
  not share a clock.

No syntax is added to rsdl: every service has the counter.

**The timers of the timed producer.** A timed port refreshes each signal before
its staleness bound, on monotonic time, and stamps with the port's clock. Two
faults follow once a service can be inactive:

- a timer that keeps running refreshes the signals of an inactive service, so
  they stay fresh;
- monotonic time stops during suspend, so after resume the timer sends its next
  refresh up to one staleness bound late, and the consumer sees stale values
  until then.

A timed port therefore gains two inputs. On deactivation it stops refreshing and
holds its queued events. On activation it sends every signal once, then restarts
its deadlines. The activation calls drive both, so the component writes no extra
code. This is a change to the timed crate, made with this design. The timed
design records (its section 11.1) that the change is additive: the inputs go
through the state that the port and the timer already share, as new methods on
the timed port or a control handle.

Two rules of the timed port are decided here, with that change:

- A paused timed port is not `Detached`. The timed crate reports a stopped timer
  as `Detached`; that guard must not count paused time.
- What a write or a raise does while paused: held until resume, or refused with
  `Busy`. This is an open question below.

## Open questions

To answer with the owners of the runtime client:

- Whether a consumer can read the generation of a service it requires, or only
  the provider can.
- What raises the node generation today, and whether suspend and resume can
  raise it.
- Which clock stamps values, whether it counts across suspend, and whether both
  sides share it when only one side suspends.
- Whether a service always starts and stops as a whole.

- Whether the port's clock on the shared-memory runtime is the TAI clock the
  timed design describes. If it is, stamps already count across a suspend, and
  the rule above about a clock that counts across suspend applies to the timers
  only.

For the owner:

- Whether a write or a raise on a paused timed port is held until resume or
  refused with `Busy`. Default: a signal write is held, newest value only, and
  sent by the resume; an event raise is refused with `Busy`, because an event
  raised while inactive is late by an unknown time.

- Whether TypeScript and Kotlin consumers need the activation read in the same
  release as Rust.

## Left to the builder

- The exact names of the trait, the type and the functions.
- The loopback implementation, and the conformance tests of the trait.

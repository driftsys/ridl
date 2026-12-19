# ridl-rt-timed

The timing contract of an interface, on both sides of a port that implements the
traits of [`ridl-rt`](https://crates.io/crates/ridl-rt). The provider side is a
wrapper that enforces the contract on what a provider writes. The consumer side
is a consumer that yields what a port publishes and reports when the staleness
bound of a signal passes.

`TimedExt::timed::<I>()` takes an attached port and returns a `Timed` wrapper
and a `Timer`. The wrapper reads the timing of every signal and event of the
interface `I` from its member descriptors. A generated `Publisher` can own the
wrapper in place of the port. A signal value that arrives inside its `min`
window is held and sent when the window ends; an event that arrives inside its
window is queued, or refused with `Busy` when the queue holds `max_queue` events
or when its projected send time is later than `max` less the margin. The queued
events are sent one `min` apart, the first when the window ends. The timer sends
the held values: `spawn_thread()` runs it on a thread, and with the `tokio`
feature `spawn()` runs it as a tokio task. Drop every clone of the wrapper, then
wait for the timer with `join`.

One `Timed` also times the nested instances that `Interface::NESTED` lists: it
admits the writes that a generated view makes under the number of an instance,
and keeps the timing state of each number apart. `Timed::take_error_of` and
`DrainReport::nested` return the deferred errors and the report of an instance.
A commit through a view hands every write that the clone staged to the timing
state, which decides when each one is sent. `signal_sink` and `event_sink` cover
members of the outer interface, and `signal_sink_in` and `event_sink_in` cover a
member of one instance. `MemberMargins::member_in` sets the margin of a member
of one instance. The crate documentation has a section "Nested instances".

`TimedComponent::timed_publisher` does what `Component::provide` of `ridl-rt`
does, over a timed port: it takes the producer port of an interface from a
`PortSource`, wraps it, and returns the provider face, a clone of the wrapper
and the timer, which it does not start.

`ConsumeExt::consume::<I>()` takes a port that also implements `SignalWake` and
returns a `TimedConsumer`. It yields `Update::Sample` and `Update::Occurrence`
for what the port publishes, `Update::Stale` once when the staleness bound of a
signal passes with no newer sample, and `Update::Fresh` before the next sample.
The bound includes the tolerance that the port reports for the interface number
of the signal, and `ConsumeExt::consume_with` takes a `ConsumeOptions` that
replaces it for one consumer; `signal` sets one signal of the outer interface
and `signal_in` one signal of one instance of a nested member. A signal of a
nested instance yields `Update::InstanceSample`, `Update::InstanceStale` and
`Update::InstanceFresh`, each with the interface number of the instance.
`try_next` does not wait, `next_blocking` waits on a thread, and with the
`tokio` feature the consumer is a `futures_core::Stream`.

The core compiles with `no_std` and `alloc`; without `std` the crate exports
`TimingOptions`, `Margin`, `MemberMargins`, `TimedError`, `DeferredError` and
`DrainReport`. The crate declares two cargo features. `std` is on by default; it
links the standard library and adds the producer side (`Timed`, `TimedExt`,
`TimedPairExt`, `Timer` and `ThreadTimer`), the consumer side (`ConsumeExt`,
`ConsumeOptions`, `TimedConsumer` and `Update`) and the timed bind of a
component (`TimedComponent`, `TimedBindError`). `tokio` is off by default; it
adds `Timer::run`, `TimedPairExt::spawn` and `TaskTimer`, the
`futures_sink::Sink` adapters `signal_sink`, `event_sink`, `signal_sink_in` and
`event_sink_in` (`SignalSink`, `OccurrenceSink`, `SinkError`) and the `Stream`
implementation of the consumer.

The wrapper needs an inner port that implements `EventRaiseAt` and `Clock` for
its events, those of nested instances included: a queued event is sent with
`raise_at` and the time it was raised, read from the inner port's clock. The
crate documentation states the limits that a producer has to know: a commit can
be split between signals, and a timer that never runs loses a last write with no
error.

# ridl-rt-timed

A wrapper that enforces the timing contract of an interface on the provider
side, for a port that implements the traits of
[`ridl-rt`](https://crates.io/crates/ridl-rt).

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

The core compiles with `no_std` and `alloc`. The crate declares two cargo
features. `std` is on by default; it links the standard library and gates the
wrapper (`Timed`, `TimedExt`, `TimedPairExt`) and the timer (`Timer`), so
without it the crate exports only `TimingOptions` and the error and report
types. `tokio` is off by default; it adds the tokio timer and the
`futures_sink::Sink` adapters `signal_sink` and `event_sink`.

The crate documentation states the limits that a producer has to know: a commit
can be split between signals, a timer that never runs loses a last write with no
error, and the envelope of a queued event is stamped when it is sent.

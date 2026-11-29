# ridl-rt-timed

A wrapper that enforces the timing contract of an interface on the provider
side, for a port that implements the traits of
[`ridl-rt`](https://crates.io/crates/ridl-rt).

`TimedExt::timed::<I>()` takes an attached port and returns a `Timed` wrapper
and a `Timer`. The wrapper reads the timing of every signal and event of the
interface `I` from its member descriptors. A generated `Publisher` can own the
wrapper in place of the port. A signal value that arrives inside its `min`
window is held and sent when the window ends; an event that arrives inside its
window is queued and sent when the window ends. The timer sends the held values:
`spawn_thread()` runs it on a thread, and with the `tokio` feature `spawn()`
runs it as a tokio task. Drop every clone of the wrapper, then wait for the
timer with `join`.

The crate compiles with `no_std` and `alloc`. It declares two cargo features:
`std`, on by default, which links the standard library and adds the blocking
timer, and `tokio`, off by default, which adds the tokio timer and the
`futures_sink::Sink` adapters `signal_sink` and `event_sink`.

The crate documentation states the limits that a producer has to know: a commit
can be split between signals, a timer that never runs loses a last write with no
error, and the envelope of a queued event is stamped when it is sent.

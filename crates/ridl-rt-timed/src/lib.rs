//! The timing contract of an interface, on both sides of a port: the provider
//! side enforces it on what a provider writes, and the consumer side checks the
//! staleness bound of what a consumer reads.
//!
//! The crate reads the timing of every signal and event from the member
//! descriptors of the interface and derives one timing plan per member. It
//! compiles with `no_std` and `alloc`. Without `std` the crate exports
//! `TimingOptions`, `Margin`, `MemberMargins`, `TimedError`, `DeferredError`
//! and `DrainReport`. The `std` feature links the standard library and adds the
//! producer side (`Timed`, `TimedExt`, `TimedPairExt`, `Timer` and
//! `ThreadTimer`), the consumer side (`ConsumeExt`, `ConsumeOptions`,
//! `TimedConsumer` and `Update`) and the timed bind of a component
//! (`TimedComponent` and `TimedBindError`). The `tokio` feature adds
//! `Timer::run`, `TimedPairExt::spawn` and `TaskTimer`, the
//! `futures_sink::Sink` adapters of one signal or one event (`SignalSink`,
//! `OccurrenceSink` and `SinkError`), and the `futures_core::Stream`
//! implementation of `TimedConsumer`. The adapters are built with
//! `Timed::signal_sink::<M>()` and `Timed::event_sink::<M>()`, two names
//! because one generic name cannot cover both kinds on stable Rust, and for a
//! member of one nested instance with `Timed::signal_sink_in` and
//! `Timed::event_sink_in`.
//!
//! # Usage
//!
//! `TimedExt::timed::<I>()` consumes a port and returns the wrapper `Timed`,
//! which a generated `Publisher` can own, and the `Timer`, which sends the
//! values that the wrapper holds. `spawn_thread()` runs the timer on a thread
//! and needs `std` only. Drop every clone of the wrapper, then call `join` to
//! wait for the drain. The example writes raw bytes through the
//! `SignalWriter` trait; a generated `Publisher` calls the same methods.
//!
#![cfg_attr(feature = "std", doc = "```")]
#![cfg_attr(not(feature = "std"), doc = "```ignore")]
//! # use ridl_loopback::Loopback;
//! # use ridl_rt::contract::*;
//! # use ridl_rt::encoding::FlatBuffers;
//! # use ridl_rt::port::{SignalReader, SignalWriter};
//! # use ridl_rt::sample::Duration;
//! use ridl_rt_timed::{TimedExt, TimedPairExt};
//! # const CAT: CatalogRef = CatalogRef { name: "doc", hash: CatalogHash([1; 32]) };
//! # const A: Ordinal = Ordinal(1);
//! # struct Climate;
//! # impl Interface for Climate {
//! #     const CATALOG: &'static CatalogRef = &CAT;
//! #     const NUMBER: InterfaceNo = InterfaceNo(1);
//! #     const PROVISIONAL: bool = false;
//! #     const NAME: &'static str = "Climate";
//! #     const MEMBERS: &'static [Member] = &[Member {
//! #         ordinal: A,
//! #         kind: Kind::Signal,
//! #         name: "temperature",
//! #         timing: Some(Timing {
//! #             mode: TimingMode::Range,
//! #             min: Some(Duration(20_000)),
//! #             max: Some(Duration(200_000)),
//! #         }),
//! #         payloads: &[],
//! #         streams: &[],
//! #     }];
//! # }
//! let loopback: Loopback<FlatBuffers> = Loopback::new(CAT);
//! let (mut port, timer) = loopback
//!     .attach()
//!     .timed::<Climate>()
//!     .expect("every timing can be met")
//!     .spawn_thread();
//! port.set(InterfaceNo(1), A, &[1]).unwrap();
//! port.commit(); // sent at once, opens the window of `min`
//! port.set(InterfaceNo(1), A, &[2]).unwrap();
//! port.commit(); // inside the window: held
//! drop(port);
//! timer.join().expect("the timer thread does not panic");
//! let mut out = [0u8; 16];
//! let sample = loopback.reader().read(InterfaceNo(1), A, &mut out).unwrap();
//! assert_eq!(&out[..sample.len], &[2], "the held value was sent before join returned");
//! ```
//!
//! With the `tokio` feature, `spawn()` runs the timer as a tokio task and
//! `join` is `async`. Like `tokio::spawn`, it panics outside a tokio runtime.
//!
#![cfg_attr(feature = "tokio", doc = "```no_run")]
#![cfg_attr(not(feature = "tokio"), doc = "```ignore")]
//! # use ridl_loopback::Loopback;
//! # use ridl_rt::contract::*;
//! # use ridl_rt::encoding::FlatBuffers;
//! # use ridl_rt::port::SignalWriter;
//! # use ridl_rt::sample::Duration;
//! use ridl_rt_timed::{TimedExt, TimedPairExt};
//! # const CAT: CatalogRef = CatalogRef { name: "doc", hash: CatalogHash([1; 32]) };
//! # const A: Ordinal = Ordinal(1);
//! # struct Climate;
//! # impl Interface for Climate {
//! #     const CATALOG: &'static CatalogRef = &CAT;
//! #     const NUMBER: InterfaceNo = InterfaceNo(1);
//! #     const PROVISIONAL: bool = false;
//! #     const NAME: &'static str = "Climate";
//! #     const MEMBERS: &'static [Member] = &[Member {
//! #         ordinal: A,
//! #         kind: Kind::Signal,
//! #         name: "temperature",
//! #         timing: Some(Timing {
//! #             mode: TimingMode::Range,
//! #             min: Some(Duration(20_000)),
//! #             max: Some(Duration(200_000)),
//! #         }),
//! #         payloads: &[],
//! #         streams: &[],
//! #     }];
//! # }
//! # async fn produce() {
//! let loopback: Loopback<FlatBuffers> = Loopback::new(CAT);
//! let (mut port, task) = loopback.attach().timed::<Climate>().unwrap().spawn();
//! port.set(InterfaceNo(1), A, &[1]).unwrap();
//! port.commit();
//! drop(port); // every clone is dropped before `join`
//! let report = task.join().await.expect("the timer task does not panic");
//! # let _ = report;
//! # }
//! ```
//!
//! `TimedExt::timed_with` takes `TimingOptions`. `TimedExt::timed_with_margins`
//! also takes `MemberMargins`, which set a `Margin` for single range signals
//! and events of the outer interface (`member`) or of one instance of a nested
//! member (`member_in`), in place of the margin of the options; a member with no
//! entry uses the options. The cap at half of `max` and the checks of the plan
//! apply to such a member unchanged.
//! `Timer::run` or `Timer::run_blocking` run a timer that the application
//! spawns itself.
//!
//! `TimedComponent::timed_publisher` binds a provider face of a component over
//! a timed producer port from a `PortSource`, the way `Component::provide`
//! binds one over the port itself. It returns the face, a clone of the timed
//! port for `take_error` and `report`, and the timer, which it does not start.
//!
//! # Nested instances
//!
//! An interface whose `Interface::NESTED` lists instances of other interfaces
//! is timed as one unit. One `Timed` times the outer interface and every
//! number in `NESTED`, so the writes that a generated view makes under the
//! number of an instance are admitted. The timing state of each number is its
//! own: a signal of an instance keeps its `min` window apart from the signal of
//! the outer interface that has the same ordinal. A timing that cannot be met
//! for a member of an instance returns `TimedError::InstanceRefreshUnmeetable`
//! or `TimedError::InstancePeriodTooShort`, which name the number of the
//! instance. If `NESTED` repeats a number or lists the outer number, the first
//! entry for a number is used.
//!
//! `Timed::take_error` returns the deferred error of a member of the outer
//! interface, and `Timed::take_error_of` takes the number as well, so it also
//! returns the error of a member of an instance. The four lists of
//! `DrainReport` count the outer interface only; `DrainReport::nested` holds
//! one report for each instance that has something to report. The consumer
//! yields the `Update::Instance*` variants for a signal of an instance, as
//! [Consumer side](#consumer-side) describes.
//!
//! A commit through a view of an instance hands every write that the clone
//! staged, under every number of the interface, to the timing state, which
//! decides when each one is sent, because `Timed` keeps the default
//! `SignalWriter::commit_interface`. The signal sinks (`Timed::signal_sink` and
//! `Timed::event_sink`) cover members of the outer interface;
//! `Timed::signal_sink_in` and `Timed::event_sink_in` cover a member of one
//! instance and write under the interface number of that instance.
//! `MemberMargins::member_in` sets the margin of a member of one instance.
//!
//! `TimedComponent::timed_publisher` over an outer face times its views with no
//! change of call.
//!
//! # A commit can be split
//!
//! Each signal keeps its own `min`. When one commit holds two signals and one
//! of them is inside its window, the other is sent at once and the first is
//! sent when its window ends. A consumer can read the new value of one signal
//! next to the old value of the other. Values that must stay consistent belong
//! in one signal with a struct payload.
//!
//! # A timer that does not run
//!
//! `Timer` is `#[must_use]`. Dropping a timer without running it, or a timer
//! task that stops for any reason, makes the next `set`, `invalidate`, `touch`
//! or `raise` return `Detached`. The same holds when a deadline is due, the
//! timer has never started and the wrapper is more than 1 s old. This
//! `Detached` is sticky: it does not clear if the timer starts afterwards. A
//! last write that no later call follows is not reported, so a producer that
//! stops writing while its timer never runs loses that write without an error.
//! `#[must_use]` is the only guard for that case. A timer that runs late is
//! not detached.
//!
//! # Event timestamps
//!
//! The event methods of the wrapper need an inner port that implements
//! `Clock` and `EventRaiseAt`; a port that only writes signals is wrapped
//! without them. When the program raises an occurrence, the wrapper reads the
//! inner port's `Clock::now` once and sends the occurrence with
//! `EventRaiseAt::raise_at` and that time, whether it sends at once or after
//! the throttle held it. The envelope stamp is therefore the time of the raise,
//! and a consumer that applies the time to live from it sees the age of the
//! occurrence. The throttle and the time to live of a queued occurrence use the
//! wrapper's own monotonic clock. A `raise_at` that the inner port refuses, for
//! example with `RaiseError::InvalidStamp`, is handled as any other refusal: a
//! send made at once returns it to the caller, and a deferred send records it
//! as described in [Send errors](#send-errors). A deferred send refused with
//! `Busy` is queued again and retried with the same stamp; a deferred send
//! refused for any other reason is not sent again.
//!
//! # Consumer side
//!
//! `ConsumeExt::consume::<I>()` takes a port and returns a `TimedConsumer`,
//! which yields `Update` items: the samples and occurrences of the port,
//! `Update::Stale` once when the staleness bound of a signal passes with no
//! newer sample, and `Update::Fresh` before the next newer sample. The bound is
//! `Member::staleness_bound_with` of the tolerance of the signal: the exact
//! bound of the contract (`Timing::staleness_bound`: `max`, or twice the period
//! under a strict period) plus an allowance; under a strict period the
//! tolerance's periodic factor replaces the 2. The consumer takes the tolerance
//! of each signal from the port (`SignalReader::tolerance`) under the interface
//! number of the signal, so it applies the rule that a read of the same port
//! applies; `ConsumeExt::consume_with` and `ConsumeOptions` replace it for one
//! consumer. A `ConsumeOptions::signal` entry applies to a signal of the outer
//! interface, a `ConsumeOptions::signal_in` entry to a signal of one instance
//! of a nested member, and `ConsumeOptions::tolerance` to every signal, those
//! of nested instances included. The consumer
//! subscribes every event of the interface and of its nested instances and
//! watches every signal of both. An item of a signal of an instance has the
//! interface number of the instance: `Update::InstanceSample`,
//! `Update::InstanceStale` and `Update::InstanceFresh` take the place of the
//! three variants above, and an occurrence carries the number in its envelope.
//! `try_next` does not wait, `next_blocking` waits on a thread, and with the
//! `tokio` feature the consumer is a `futures_core::Stream`, which needs a
//! tokio runtime when a poll arms a staleness deadline. The first scan yields
//! the occurrences that the port holds and then the held samples, so a held
//! occurrence comes before a held sample.
//!
//! The deadlines are in the clock of the port (`Clock::now`). The wait is the
//! distance to the next deadline in microseconds of real time, and each wake
//! decides again from the port's clock. A port whose clock does not follow real
//! time, such as the loopback with its manual clock, never makes a signal stale
//! by waiting: advance
//! its clock and call `try_next`. A `Stream` over such a port under a paused
//! tokio clock polls again at each deadline and does not wait.
//!
#![cfg_attr(feature = "std", doc = "```")]
#![cfg_attr(not(feature = "std"), doc = "```ignore")]
//! # use ridl_loopback::Loopback;
//! # use ridl_rt::contract::*;
//! # use ridl_rt::encoding::FlatBuffers;
//! # use ridl_rt::port::SignalWriter;
//! # use ridl_rt::sample::Duration;
//! use ridl_rt_timed::{ConsumeExt, Update};
//! # const CAT: CatalogRef = CatalogRef { name: "doc", hash: CatalogHash([2; 32]) };
//! # const A: Ordinal = Ordinal(1);
//! # struct Climate;
//! # impl Interface for Climate {
//! #     const CATALOG: &'static CatalogRef = &CAT;
//! #     const NUMBER: InterfaceNo = InterfaceNo(1);
//! #     const PROVISIONAL: bool = false;
//! #     const NAME: &'static str = "Climate";
//! #     const MEMBERS: &'static [Member] = &[Member {
//! #         ordinal: A,
//! #         kind: Kind::Signal,
//! #         name: "temperature",
//! #         timing: Some(Timing {
//! #             mode: TimingMode::Range,
//! #             min: None,
//! #             max: Some(Duration(100_000)),
//! #         }),
//! #         payloads: &[],
//! #         streams: &[],
//! #     }];
//! # }
//! let mut loopback: Loopback<FlatBuffers> = Loopback::new(CAT);
//! let mut port = loopback.attach();
//! let mut consumer = loopback.attach().consume::<Climate>().unwrap();
//! port.set(InterfaceNo(1), A, &[7]).unwrap();
//! port.commit();
//! assert!(matches!(consumer.try_next(), Some(Update::Sample { .. })));
//! // The loopback applies `Tolerance::DEFAULT`: 100 ms plus an allowance of
//! // 10 ms.
//! loopback.advance(Duration(110_001));
//! assert_eq!(consumer.try_next(), Some(Update::Stale { ord: A }));
//! ```
//!
//! The stamp of an event occurrence is the one that
//! [Event timestamps](#event-timestamps) describes.
//!
//! # Send errors
//!
//! An error that the inner port returns for a held value is logged with
//! `tracing::warn!`, counted in the `DrainReport` and kept for
//! `Timed::take_error` (a member of the outer interface) or
//! `Timed::take_error_of` (a member of a nested instance); it is not returned
//! by a later call.

#![no_std]

extern crate alloc;
#[cfg(feature = "std")]
extern crate std;

// Without `std` no wrapper uses the core, so nothing calls it outside tests.
#[cfg(feature = "std")]
mod bind;
#[cfg(feature = "std")]
mod consumer;
#[cfg_attr(not(feature = "std"), allow(dead_code))]
mod engine;
#[cfg_attr(not(feature = "std"), allow(dead_code))]
mod error;
mod options;
#[cfg_attr(not(feature = "std"), allow(dead_code))]
mod plan;
#[cfg(feature = "std")]
mod shared;
#[cfg(feature = "tokio")]
mod sink;
#[cfg(feature = "std")]
mod spawn;
#[cfg(feature = "std")]
mod timed;
#[cfg(feature = "std")]
mod timer;

#[cfg(all(test, feature = "std"))]
mod tests;

pub use crate::engine::{DeferredError, DrainReport};
#[cfg(feature = "std")]
pub use bind::{TimedBindError, TimedComponent};
#[cfg(feature = "std")]
pub use consumer::{ConsumeExt, ConsumeOptions, TimedConsumer, Update};
pub use error::TimedError;
pub use options::{Margin, MemberMargins, TimingOptions};
#[cfg(feature = "tokio")]
pub use sink::{OccurrenceSink, SignalSink, SinkError};
#[cfg(feature = "tokio")]
pub use spawn::TaskTimer;
#[cfg(feature = "std")]
pub use spawn::ThreadTimer;
#[cfg(feature = "std")]
pub use timed::{Timed, TimedExt, TimedPairExt};
#[cfg(feature = "std")]
pub use timer::Timer;

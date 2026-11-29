//! Provider-side enforcement of the timing contract of an interface.
//!
//! The crate reads the timing of every signal and event from the member
//! descriptors of the interface and derives one timing plan per member. It
//! compiles with `no_std` and `alloc`; the `std` feature links the standard
//! library. The `tokio` feature adds `Timer::run`, `TimedPairExt::spawn`
//! and the `futures_sink::Sink` adapters of one signal or one event. The
//! adapters are built with `Timed::signal_sink::<M>()` and
//! `Timed::event_sink::<M>()`, two names because one generic name cannot cover
//! both kinds on stable Rust.

#![no_std]

extern crate alloc;
#[cfg(feature = "std")]
extern crate std;

// Without `std` no wrapper uses the core, so nothing calls it outside tests.
#[cfg_attr(not(feature = "std"), allow(dead_code))]
mod core;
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

pub use crate::core::{DeferredError, DrainReport};
pub use error::TimedError;
pub use options::TimingOptions;
#[cfg(feature = "tokio")]
pub use sink::{EventSink, SignalSink, SinkError};
#[cfg(feature = "tokio")]
pub use spawn::TaskTimer;
#[cfg(feature = "std")]
pub use spawn::ThreadTimer;
#[cfg(feature = "std")]
pub use timed::{Timed, TimedExt, TimedPairExt};
#[cfg(feature = "std")]
pub use timer::Timer;

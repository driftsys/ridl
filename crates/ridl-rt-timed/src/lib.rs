//! Provider-side enforcement of the timing contract of an interface.
//!
//! The crate reads the timing of every signal and event from the member
//! descriptors of the interface and derives one timing plan per member. It
//! compiles with `no_std` and `alloc`; the `std` feature links the standard
//! library.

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
#[cfg(feature = "std")]
mod spawn;
#[cfg(feature = "std")]
mod timed;
#[cfg(feature = "std")]
mod timer;

pub use crate::core::{DeferredError, DrainReport};
pub use error::TimedError;
pub use options::TimingOptions;
#[cfg(feature = "std")]
pub use spawn::ThreadTimer;
#[cfg(feature = "std")]
pub use timed::{Timed, TimedExt, TimedPairExt};
#[cfg(feature = "std")]
pub use timer::Timer;

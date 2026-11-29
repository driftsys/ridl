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

// The core is used by the wrapper that later tasks add.
#[allow(dead_code)]
mod core;
mod error;
mod options;
// The wrapper that later tasks add calls `build_plan`.
#[allow(dead_code)]
mod plan;

pub use error::TimedError;
pub use options::TimingOptions;

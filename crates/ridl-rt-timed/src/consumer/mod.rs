//! The consumer side: the staleness deadlines of the signals of an interface
//! and the items a consumer receives (driftsys/ridl#1489).

// The blocking iterator and the stream that use the core are not built yet.
#[allow(dead_code)]
mod core;

use alloc::vec::Vec;
use ridl_rt::contract::Ordinal;
use ridl_rt::port::{RawOccurrence, RawSample};

#[allow(unused_imports)]
pub(crate) use self::core::Core;

/// One item that a consumer of an interface receives.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Update {
    /// A sample of a signal and its payload bytes.
    Sample {
        /// The ordinal of the signal.
        ord: Ordinal,
        /// The envelope of the sample.
        sample: RawSample,
        /// The payload bytes.
        bytes: Vec<u8>,
    },
    /// An occurrence of an event and its payload bytes.
    Occurrence {
        /// The envelope of the occurrence.
        occurrence: RawOccurrence,
        /// The payload bytes.
        bytes: Vec<u8>,
    },
    /// The staleness bound of a signal passed with no new sample.
    Stale {
        /// The ordinal of the signal.
        ord: Ordinal,
    },
    /// A sample arrived for a signal that was reported stale.
    Fresh {
        /// The ordinal of the signal.
        ord: Ordinal,
    },
}

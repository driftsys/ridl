//! The clock source of a loopback runtime.

use std::time::{SystemTime, UNIX_EPOCH};

use ridl_rt::port::Clock;
use ridl_rt::sample::{Duration, Timestamp};

/// The offset of TAI from UTC: 37 seconds, the offset of TAI from UTC in
/// force since 2017-01-01.
///
/// The system clock reports UTC, so [`ClockSource::System`] adds this constant
/// to read TAI. The constant must be updated if a leap second is added.
pub const TAI_MINUS_UTC: Duration = Duration(37_000_000);

/// Where a loopback runtime reads its time.
///
/// Whatever the source, the runtime never returns a time earlier than the last
/// one it returned, so a source that steps back (a corrected system clock, for
/// example) does not stamp an envelope before one already stamped.
pub enum ClockSource {
    /// A counter that [`Loopback::advance`](crate::Loopback::advance) moves
    /// and nothing else moves. It starts at [`Timestamp`] 0. This is the
    /// source of [`Loopback::new`](crate::Loopback::new).
    Manual,
    /// The system clock, converted from UTC to TAI by adding
    /// [`TAI_MINUS_UTC`]. Time passes by itself, so freshness bounds and
    /// lifetimes expire in real time. `advance` panics on this source.
    System,
    /// A clock the runtime implementer supplies, for example one read from a
    /// gPTP hardware clock. `advance` panics on this source. The runtime reads
    /// the clock once when it is created, and after that while it holds its
    /// own lock, so the clock must not call back into the runtime.
    Supplied(Box<dyn Clock + Send + Sync>),
}

impl ClockSource {
    pub(crate) fn name(&self) -> &'static str {
        match self {
            ClockSource::Manual => "the manual clock",
            ClockSource::System => "the system clock",
            ClockSource::Supplied(_) => "a supplied clock",
        }
    }

    /// The source's own reading, or `None` for the manual counter.
    pub(crate) fn read(&self) -> Option<Timestamp> {
        match self {
            ClockSource::Manual => None,
            ClockSource::System => Some(system_tai()),
            ClockSource::Supplied(clock) => Some(clock.now()),
        }
    }
}

/// The system time as microseconds since the PTP epoch on TAI.
fn system_tai() -> Timestamp {
    let utc = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_micros()).unwrap_or(i64::MAX));
    Timestamp(utc.saturating_add(TAI_MINUS_UTC.0))
}

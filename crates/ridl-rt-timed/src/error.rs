//! The errors and warnings of building a timing plan.

use core::fmt;

use ridl_rt::contract::{InterfaceNo, Ordinal};

/// A timing that the wrapper cannot meet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum TimedError {
    /// A range signal whose refresh would fall due less than 1 ms after the
    /// last publication, because `max` minus the margin is below 1 ms.
    RefreshUnmeetable {
        /// The ordinal of the member.
        ordinal: Ordinal,
    },
    /// A strict period below 1 ms, which is below the timer resolution.
    PeriodTooShort {
        /// The ordinal of the member.
        ordinal: Ordinal,
    },
    /// Like [`TimedError::RefreshUnmeetable`], for a member of a nested
    /// instance.
    InstanceRefreshUnmeetable {
        /// The interface number of the instance.
        iface: InterfaceNo,
        /// The ordinal of the member.
        ordinal: Ordinal,
    },
    /// Like [`TimedError::PeriodTooShort`], for a member of a nested instance.
    InstancePeriodTooShort {
        /// The interface number of the instance.
        iface: InterfaceNo,
        /// The ordinal of the member.
        ordinal: Ordinal,
    },
}

impl fmt::Display for TimedError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TimedError::RefreshUnmeetable { ordinal } => write!(
                f,
                "member {}: the refresh would fall due less than 1 ms after the last publication",
                ordinal.0
            ),
            TimedError::PeriodTooShort { ordinal } => {
                write!(f, "member {}: the strict period is below 1 ms", ordinal.0)
            }
            TimedError::InstanceRefreshUnmeetable { iface, ordinal } => write!(
                f,
                "interface {} member {}: the refresh would fall due less than 1 ms after the last publication",
                iface.0, ordinal.0
            ),
            TimedError::InstancePeriodTooShort { iface, ordinal } => write!(
                f,
                "interface {} member {}: the strict period is below 1 ms",
                iface.0, ordinal.0
            ),
        }
    }
}

#[cfg(feature = "std")]
impl std::error::Error for TimedError {}

/// A timing that the wrapper meets only in part. The wrapper logs it and does
/// not return it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TimedWarning {
    /// `max` minus the margin is below `min`: `min` wins over the refresh.
    MinBeyondRefresh { ordinal: Ordinal },
    /// The margin is below the margin floor, because the floor is capped at
    /// half of `max`.
    MarginBelowFloor { ordinal: Ordinal },
}

impl TimedWarning {
    /// The ordinal of the member that the warning is about.
    pub(crate) fn ordinal(&self) -> Ordinal {
        match self {
            TimedWarning::MinBeyondRefresh { ordinal }
            | TimedWarning::MarginBelowFloor { ordinal } => *ordinal,
        }
    }
}

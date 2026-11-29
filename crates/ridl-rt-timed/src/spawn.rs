//! The handle of a timer that runs on its own thread.

use std::thread::JoinHandle;

use crate::engine::DrainReport;

/// The thread that [`TimedPairExt::spawn_thread`] starts.
///
/// [`TimedPairExt::spawn_thread`]: crate::TimedPairExt::spawn_thread
#[must_use = "a thread timer that is not joined cannot report its drain"]
pub struct ThreadTimer {
    pub(crate) handle: JoinHandle<DrainReport>,
}

impl ThreadTimer {
    /// Waits for the timer thread to return, which happens after every clone of
    /// the wrapper is dropped and the pending sends are done.
    ///
    /// # Errors
    ///
    /// The panic payload, when the timer thread panicked.
    pub fn join(self) -> std::thread::Result<DrainReport> {
        self.handle.join()
    }
}

/// The task that [`TimedPairExt::spawn`] starts.
///
/// Dropping the handle without `join` leaves the timer running, as a detached
/// task does.
///
/// [`TimedPairExt::spawn`]: crate::TimedPairExt::spawn
#[cfg(feature = "tokio")]
#[must_use = "a task timer that is not joined cannot report its drain"]
pub struct TaskTimer {
    pub(crate) handle: tokio::task::JoinHandle<DrainReport>,
}

#[cfg(feature = "tokio")]
impl TaskTimer {
    /// Waits for the timer task to return, which happens after every clone of
    /// the wrapper is dropped and the pending sends are done.
    ///
    /// # Errors
    ///
    /// The [`JoinError`](tokio::task::JoinError) of the task: it panicked or
    /// was aborted.
    pub async fn join(self) -> Result<DrainReport, tokio::task::JoinError> {
        self.handle.await
    }

    /// Aborts the task. What the timer still holds is abandoned, and the
    /// wrapper refuses later calls as `Detached`.
    pub fn abort(&self) {
        self.handle.abort();
    }
}

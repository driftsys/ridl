//! The handle of a timer that runs on its own thread.

use std::thread::JoinHandle;

use crate::core::DrainReport;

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

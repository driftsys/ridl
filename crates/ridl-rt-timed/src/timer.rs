//! The timer that sends held values and queued events when their time comes.

use std::sync::{Arc, PoisonError};
use std::task::Waker;
use std::time::Duration;
use std::vec::Vec;
#[cfg(feature = "tokio")]
use std::{
    boxed::Box,
    future::Future,
    pin::Pin,
    task::{Context, Poll},
};

use crate::engine::DrainReport;
use crate::plan::Micros;
use crate::shared::{lock, Shared, State};

/// The timer of one wrapper.
///
/// A timer that is dropped without running makes the next call on the wrapper
/// return `Detached`. A wrapper whose timer never runs loses the latest value
/// of a signal that the producer wrote last, so run the timer.
#[must_use = "a timer that does not run leaves held values unsent"]
pub struct Timer<W> {
    shared: Arc<Shared<W>>,
}

impl<W> Timer<W> {
    pub(crate) fn new(shared: Arc<Shared<W>>) -> Self {
        Timer { shared }
    }

    /// Marks the timer as started, as `run_blocking` does on entry. The thread
    /// shortcut calls it before it spawns the thread.
    pub(crate) fn mark_started(&self) {
        self.shared.mark_started();
    }

    /// A wake-up for any reason. Sends only when the earliest deadline has
    /// come: a wake-up by a notification with no deadline due sends no early
    /// refresh. Then publishes the next deadline.
    ///
    /// Returns the wakers of the sinks to wake. The caller wakes them after it
    /// releases the lock.
    fn wake(shared: &Shared<W>, state: &mut State<W>, now: Micros) -> Vec<Waker> {
        let queued = state.core.queued();
        if state.core.next_deadline().is_some_and(|d| d <= now) {
            let sends = state.core.due(now);
            shared.apply(state, sends, now);
        }
        shared.publish_deadline(&state.core);
        // A send or a drop frees room in a queue, and a retry time may have
        // come.
        let freed = state.core.queued() < queued;
        state.due_wakers(now, freed)
    }

    /// One wake-up at the monotonic time `now`: sends every member whose
    /// deadline has come, then publishes the next deadline.
    #[cfg(test)]
    pub(crate) fn step(&self, now: Micros) {
        self.shared.mark_started();
        let mut state = lock(&self.shared.state);
        let sends = state.core.due(now);
        self.shared.apply(&mut state, sends, now);
        self.shared.publish_deadline(&state.core);
    }

    /// Starts the drain at the monotonic time `now`, as `run` does when the
    /// last clone of the wrapper is dropped.
    #[cfg(test)]
    pub(crate) fn begin_drain(&self, now: Micros) {
        lock(&self.shared.state).core.begin_drain(now);
    }

    /// Blocks the calling thread and sends held values and queued events when
    /// their time comes. It returns after every clone of the wrapper is
    /// dropped and the pending sends are done, or when the inner port is gone.
    ///
    /// The drain takes up to one `min` for a held signal value, up to one
    /// period for the unsent value of a strict signal, and up to the
    /// queue length times `min` for an event queue. An event with no TTL that
    /// the inner port keeps refusing is dropped after the `drain_limit` of the
    /// options, so the call always returns. The report counts what was not
    /// sent.
    ///
    /// The thread waits on the real clock, with no tokio runtime. Under a
    /// paused tokio clock (`test-util`), use `Timer::run`: `run_blocking` on
    /// a plain thread reads real time and does not follow `advance`.
    pub fn run_blocking(self) -> DrainReport {
        self.shared.mark_started();
        let shared = &self.shared;
        let mut state = lock(&shared.state);
        let mut draining = false;
        let mut ran = false;
        loop {
            if shared.is_stopped() {
                // A stopped wrapper sends nothing more. A wrapper that was
                // already stopped when the timer started has nothing to report;
                // after a run, the report counts what was not sent.
                return if ran {
                    state.core.report().clone()
                } else {
                    DrainReport::default()
                };
            }
            ran = true;
            let now = shared.now();
            if !draining && shared.no_clones() {
                draining = true;
                state.core.begin_drain(now);
            }
            let wakers = Self::wake(shared, &mut state, now);
            if !wakers.is_empty() {
                // Wake the sinks without the lock, then check the state again.
                drop(state);
                wakers.into_iter().for_each(Waker::wake);
                state = lock(&shared.state);
                continue;
            }
            if shared.is_stopped() || (draining && !state.core.has_pending()) {
                break;
            }
            let next = if draining {
                state.core.next_deadline()
            } else {
                state.next_wake()
            };
            state = match next {
                // Nothing can come due, so a draining timer has nothing to wait
                // for.
                None if draining => {
                    debug_assert!(!state.core.has_pending(), "a pending send has a deadline");
                    break;
                }
                None => shared
                    .wake
                    .wait(state)
                    .unwrap_or_else(PoisonError::into_inner),
                Some(deadline) => {
                    let wait = Duration::from_micros(deadline.0.saturating_sub(now.0));
                    shared
                        .wake
                        .wait_timeout(state, wait)
                        .unwrap_or_else(PoisonError::into_inner)
                        .0
                }
            };
        }
        state.core.report().clone()
    }

    /// Sends held values and queued events when their time comes, on the tokio
    /// runtime. It returns the same report as [`Timer::run_blocking`], after
    /// every clone of the wrapper is dropped and the pending sends are done,
    /// or when the wrapper is stopped. A wrapper that was already stopped
    /// before the run gives an empty report at once.
    ///
    /// This is a plain function that returns a future, not an `async fn`: the
    /// timer counts as started when `run` is called, not when the future is
    /// first polled, so a busy runtime that polls it late does not make the
    /// wrapper refuse calls as `Detached`. Dropping the future, before or
    /// after its first poll, stops the wrapper and abandons what is still held.
    ///
    /// The lock of the wrapper is never held across an `.await`. Spawning the
    /// future needs `W: Send + 'static`.
    #[cfg(feature = "tokio")]
    pub fn run(self) -> impl Future<Output = DrainReport> + Send
    where
        W: Send,
    {
        self.shared.mark_started();
        Run {
            timer: self,
            draining: false,
            ran: false,
            sleep: None,
        }
    }

    /// Runs one wake-up that a notification causes, at the monotonic time
    /// `now`: it sends only if a deadline has come.
    #[cfg(test)]
    pub(crate) fn wake_at(&self, now: Micros) {
        self.shared.mark_started();
        let mut state = lock(&self.shared.state);
        let wakers = Self::wake(&self.shared, &mut state, now);
        drop(state);
        wakers.into_iter().for_each(Waker::wake);
    }
}

impl<W> Drop for Timer<W> {
    fn drop(&mut self) {
        self.shared.stop();
    }
}

/// The future that [`Timer::run`] returns. Each poll does what one iteration
/// of `run_blocking` does, and the wait is a tokio sleep and a registered
/// waker instead of a condition variable.
#[cfg(feature = "tokio")]
struct Run<W> {
    timer: Timer<W>,
    draining: bool,
    /// Whether a poll found the wrapper running.
    ran: bool,
    /// The sleep, and the deadline it was last set to.
    sleep: Option<(Pin<Box<tokio::time::Sleep>>, Micros)>,
}

#[cfg(feature = "tokio")]
impl<W> Future for Run<W> {
    type Output = DrainReport;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<DrainReport> {
        let this = &mut *self;
        let shared = Arc::clone(&this.timer.shared);
        loop {
            let deadline = {
                let mut state = lock(&shared.state);
                if shared.is_stopped() {
                    // As in `run_blocking`: nothing to report when the wrapper
                    // was stopped before the run, the counts after it.
                    return Poll::Ready(if this.ran {
                        state.core.report().clone()
                    } else {
                        DrainReport::default()
                    });
                }
                this.ran = true;
                let now = shared.now();
                if !this.draining && shared.no_clones() {
                    this.draining = true;
                    state.core.begin_drain(now);
                }
                let wakers = Timer::wake(&shared, &mut state, now);
                if !wakers.is_empty() {
                    // Wake the sinks without the lock, then check the state
                    // again.
                    drop(state);
                    wakers.into_iter().for_each(Waker::wake);
                    continue;
                }
                if shared.is_stopped() || (this.draining && !state.core.has_pending()) {
                    return Poll::Ready(state.core.report().clone());
                }
                let deadline = if this.draining {
                    state.core.next_deadline()
                } else {
                    state.next_wake()
                };
                if deadline.is_none() && this.draining {
                    debug_assert!(!state.core.has_pending(), "a pending send has a deadline");
                    return Poll::Ready(state.core.report().clone());
                }
                // The waker is registered under the same lock that read the
                // deadline, so a notification between the two is not lost.
                state.waker = Some(cx.waker().clone());
                deadline
            };
            let Some(deadline) = deadline else {
                this.sleep = None;
                return Poll::Pending;
            };
            let at = shared.epoch + Duration::from_micros(deadline.0);
            let (sleep, armed) = this
                .sleep
                .get_or_insert_with(|| (Box::pin(tokio::time::sleep_until(at)), deadline));
            if *armed != deadline {
                sleep.as_mut().reset(at);
                *armed = deadline;
            }
            if sleep.as_mut().poll(cx).is_pending() {
                return Poll::Pending;
            }
            // The deadline has come: send, then wait again.
            this.sleep = None;
        }
    }
}

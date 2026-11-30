//! The consumer as a `futures_core::Stream`, with a tokio sleep for the next
//! staleness deadline. Polling the stream needs a tokio runtime: it reads
//! `tokio::time::Instant::now()` and panics outside one.

use alloc::boxed::Box;
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

use ridl_rt::contract::Interface;
use ridl_rt::port::{Clock, EventSource, SignalReader, SignalWake, Wakeable};

use super::{TimedConsumer, Update};

/// Polling this stream needs a tokio runtime: the sleep for the next
/// staleness deadline reads `tokio::time::Instant::now()`, which panics
/// outside one.
impl<I: Interface, P> futures_core::Stream for TimedConsumer<I, P>
where
    P: SignalReader + SignalWake + EventSource + Wakeable + Clock + Unpin,
{
    type Item = Update;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Update>> {
        let this = &mut *self;
        this.register(cx.waker());
        if let Some(update) = this.try_next() {
            this.sleep = None;
            return Poll::Ready(Some(update));
        }
        let Some((deadline, micros)) = this.next_wait() else {
            this.sleep = None;
            return Poll::Pending;
        };
        let at = tokio::time::Instant::now() + Duration::from_micros(micros);
        let (sleep, armed) = this
            .sleep
            .get_or_insert_with(|| (Box::pin(tokio::time::sleep_until(at)), deadline));
        if *armed != deadline {
            sleep.as_mut().reset(at);
            *armed = deadline;
        }
        if sleep.as_mut().poll(cx).is_ready() {
            // The deadline passed in real time: decide again from the port's
            // clock on the next poll.
            this.sleep = None;
            cx.waker().wake_by_ref();
        }
        Poll::Pending
    }
}

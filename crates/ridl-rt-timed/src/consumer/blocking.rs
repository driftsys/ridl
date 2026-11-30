//! The blocking wait of a consumer: a condition variable that the wakers of
//! the port signal.

use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::task::{Wake, Waker};
use std::time::Duration;

use ridl_rt::contract::Interface;
use ridl_rt::port::{Clock, EventSource, SignalReader, SignalWake, Wakeable};

use super::{TimedConsumer, Update};

/// A flag and a condition variable that a wake sets.
struct Parker {
    woken: Mutex<bool>,
    cv: Condvar,
}

impl Wake for Parker {
    fn wake(self: Arc<Self>) {
        self.wake_by_ref();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        *self.woken.lock().unwrap_or_else(PoisonError::into_inner) = true;
        self.cv.notify_one();
    }
}

impl<I: Interface, P> TimedConsumer<I, P>
where
    P: SignalReader + SignalWake + EventSource + Wakeable + Clock,
{
    /// The next item, waiting for it. The thread sleeps until the port wakes
    /// it or the next staleness deadline comes, and then decides again from
    /// the port's clock.
    pub fn next_blocking(&mut self) -> Update {
        let parker = Arc::new(Parker {
            woken: Mutex::new(false),
            cv: Condvar::new(),
        });
        let waker = Waker::from(Arc::clone(&parker));
        loop {
            self.register(&waker);
            if let Some(update) = self.try_next() {
                return update;
            }
            let mut woken = parker.woken.lock().unwrap_or_else(PoisonError::into_inner);
            if !*woken {
                woken = match self.next_wait() {
                    Some((_, micros)) => {
                        parker
                            .cv
                            .wait_timeout(woken, Duration::from_micros(micros))
                            .unwrap_or_else(PoisonError::into_inner)
                            .0
                    }
                    None => parker
                        .cv
                        .wait(woken)
                        .unwrap_or_else(PoisonError::into_inner),
                };
            }
            *woken = false;
        }
    }
}

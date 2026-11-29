//! The consumer side: the staleness deadlines of the signals of an interface
//! and the items a consumer receives (driftsys/ridl#1489).

mod blocking;
mod core;
#[cfg(feature = "tokio")]
mod stream;

use alloc::collections::VecDeque;
use alloc::vec;
use alloc::vec::Vec;
use std::marker::PhantomData;
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Wake, Waker};

use ridl_rt::contract::{Interface, Kind, Ordinal};
use ridl_rt::port::Interest;
use ridl_rt::port::{
    Clock, EventSource, RawOccurrence, RawSample, ReadError, SignalReader, SignalWake,
    SubscribeError, Wakeable,
};
use ridl_rt::sample::Provenance;

use self::core::Core;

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

/// Wraps a port in a [`Consumer`] of the interface `I`.
pub trait ConsumeExt: SignalReader + SignalWake + EventSource + Wakeable + Clock + Sized {
    /// Subscribes every event of `I` and returns the consumer. The consumer
    /// watches every signal and every event of `I`.
    ///
    /// # Errors
    ///
    /// The [`SubscribeError`] that the port returns for the events.
    fn consume<I: Interface>(mut self) -> Result<Consumer<I, Self>, SubscribeError> {
        let events: Vec<Ordinal> = I::MEMBERS
            .iter()
            .filter(|m| m.kind == Kind::Event)
            .map(|m| m.ordinal)
            .collect();
        if !events.is_empty() {
            self.subscribe(I::NUMBER, &events)?;
        }
        Ok(Consumer::<I, Self>::new(self))
    }
}

impl<P: SignalReader + SignalWake + EventSource + Wakeable + Clock> ConsumeExt for P {}

/// Forwards a wake to the waker of the task or thread that waits now, and
/// records that the registration with the port is used up. The port drops a
/// waker after it wakes it, so the consumer registers again only when this
/// is `false`; a consumer woken by events alone does not add one registration
/// to the port for each wake.
pub(crate) struct Gate {
    armed: std::sync::atomic::AtomicBool,
    target: Mutex<Option<Waker>>,
}

impl Gate {
    fn new() -> Arc<Gate> {
        Arc::new(Gate {
            armed: std::sync::atomic::AtomicBool::new(false),
            target: Mutex::new(None),
        })
    }
}

impl Wake for Gate {
    fn wake(self: Arc<Self>) {
        self.wake_by_ref();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        self.armed.store(false, std::sync::atomic::Ordering::SeqCst);
        let target = self
            .target
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if let Some(target) = target {
            target.wake();
        }
    }
}

/// The last publication of a signal that the consumer yielded.
struct Watched {
    ord: Ordinal,
    seen: Option<(u64, i64)>,
}

/// A consumer of the signals and events of the interface `I` over the port `P`.
///
/// It yields the samples and occurrences of the port, `Update::Stale` once
/// when the staleness bound of a signal passes with no newer sample, and
/// `Update::Fresh` before the next sample. Deadlines are in the clock of the
/// port: the real-time wait is the distance to the deadline in microseconds,
/// and each wake decides again from `Clock::now`.
///
/// A value that the port holds when the consumer is built is yielded as a
/// `Sample` on the first call. A signal with no publication yields nothing.
pub struct Consumer<I, P> {
    port: P,
    core: Core,
    watched: Vec<Watched>,
    queue: VecDeque<Update>,
    buf: Vec<u8>,
    gate: Arc<Gate>,
    #[cfg(feature = "tokio")]
    sleep: Option<(std::pin::Pin<alloc::boxed::Box<tokio::time::Sleep>>, i64)>,
    _interface: PhantomData<fn() -> I>,
}

impl<I: Interface, P> Consumer<I, P>
where
    P: SignalReader + SignalWake + EventSource + Wakeable + Clock,
{
    fn new(port: P) -> Self {
        let watched = I::MEMBERS
            .iter()
            .filter(|m| m.kind == Kind::Signal)
            .map(|m| Watched {
                ord: m.ordinal,
                seen: None,
            })
            .collect();
        Consumer {
            port,
            core: Core::new(I::MEMBERS),
            watched,
            queue: VecDeque::new(),
            buf: vec![0; 64],
            gate: Gate::new(),
            #[cfg(feature = "tokio")]
            sleep: None,
            _interface: PhantomData,
        }
    }

    /// The port.
    pub fn port(&self) -> &P {
        &self.port
    }

    /// The next item that is ready now, or `None`. It drains the event queue,
    /// reads each signal for a newer publication, and reports each signal
    /// whose bound has passed. It does not wait.
    pub fn try_next(&mut self) -> Option<Update> {
        if self.queue.is_empty() {
            self.scan();
        }
        self.queue.pop_front()
    }

    fn scan(&mut self) {
        loop {
            match self.port.next(&mut self.buf) {
                Ok(Some(occurrence)) => {
                    let bytes = self.buf[..occurrence.len].to_vec();
                    self.queue
                        .push_back(Update::Occurrence { occurrence, bytes });
                }
                Err(ReadError::Short { needed }) => self.buf.resize(needed, 0),
                // Any other error ends the drain on purpose: the consumer
                // reads the port again at the next wake.
                Ok(None) | Err(_) => break,
            }
        }
        for i in 0..self.watched.len() {
            let ord = self.watched[i].ord;
            let sample = loop {
                match self.port.read(I::NUMBER, ord, &mut self.buf) {
                    Err(ReadError::Short { needed }) => self.buf.resize(needed, 0),
                    other => break other,
                }
            };
            // A read error other than `Short` skips the signal on purpose: the
            // next scan reads it again.
            let Ok(sample) = sample else { continue };
            if sample.provenance == Provenance::Init {
                continue;
            }
            let stamp = (sample.envelope.seq, sample.envelope.stamp.0);
            if self.watched[i].seen == Some(stamp) {
                continue;
            }
            self.watched[i].seen = Some(stamp);
            if let Some(fresh) = self.core.on_sample(ord, sample.envelope.stamp) {
                self.queue.push_back(fresh);
            }
            let bytes = self.buf[..sample.len].to_vec();
            self.queue.push_back(Update::Sample { ord, sample, bytes });
        }
        let mut stale = Vec::new();
        self.core.due(self.port.now(), &mut stale);
        self.queue.extend(stale);
    }

    /// Registers `target` for the next publication of a signal or an event.
    /// The registration comes before the read, so a change after the read
    /// still wakes `target`.
    fn register(&self, target: &Waker) {
        *self
            .gate
            .target
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(target.clone());
        self.port.wake_on(Interest::Event(I::NUMBER), target);
        if !self
            .gate
            .armed
            .swap(true, std::sync::atomic::Ordering::SeqCst)
        {
            let gate = Waker::from(Arc::clone(&self.gate));
            self.port.wake_on_publish(I::NUMBER, &gate);
        }
    }

    /// The next deadline and the wait until it in microseconds of the port's
    /// clock (at least 1), or `None` when no signal has a deadline.
    fn next_wait(&self) -> Option<(i64, u64)> {
        let deadline = self.core.next_deadline()?.0;
        let now = self.port.now();
        let wait =
            u64::try_from(deadline.saturating_sub(now.0).saturating_add(1)).map_or(1, |w| w.max(1));
        Some((deadline, wait))
    }
}

//! The state that the clones of a `Timed` and its `Timer` share.

use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::task::Waker;
use std::vec::Vec;

use ridl_rt::contract::{InterfaceNo, Ordinal};
use ridl_rt::port::{EventRaiseAt, RaiseError, SignalWriter, WriteError};

use crate::engine::{Cores, DeferredError, Send};
use crate::plan::Micros;

/// The clock the wrapper reads. With the `tokio` feature the wrapper reads
/// tokio's clock, so that a test which pauses the tokio clock moves the
/// timer's `now` and its sleeps together. Without the feature it reads the
/// standard monotonic clock. Outside a paused tokio runtime the two read the
/// same time.
#[cfg(feature = "tokio")]
pub(crate) type Instant = tokio::time::Instant;
#[cfg(not(feature = "tokio"))]
pub(crate) type Instant = std::time::Instant;

/// The deadline atomic holds this value when the core has no deadline.
const NO_DEADLINE: u64 = u64::MAX;

/// The cached cap atomic holds this value until an inner port reports a cap.
const NO_CAP: usize = usize::MAX;

/// A wrapper that no timer started within this time of its creation is
/// detached once a deadline has fallen due.
const START_GRACE: Micros = Micros(1_000_000);

/// Locks a mutex and ignores poisoning, as the loopback's `lock` does: a
/// panic of the timer sets the "stopped" flag, and the producer then sees
/// `Detached`, not a panic of its own.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// How the wrapper sends a signal to a port that is a `SignalWriter`. The
/// functions are stored at the first `commit` of a `Timed`, because `timed`
/// takes a port that has only the `Attached` and `Encoded` capabilities.
pub(crate) struct SignalOps<W> {
    send: fn(&mut W, InterfaceNo, &Send) -> Result<(), WriteError>,
    commit: fn(&mut W),
}

/// How the wrapper sends an event to a port that is an `EventRaiseAt`: with
/// the port time of the raise. The function is stored at the first `raise` of
/// a `Timed`.
pub(crate) struct EventOps<W> {
    send: fn(&mut W, InterfaceNo, &Send) -> Result<(), RaiseError>,
}

impl<W: SignalWriter> SignalOps<W> {
    pub(crate) fn new() -> Self {
        SignalOps {
            send: |port, iface, send| match send {
                Send::Set(ordinal, bytes) => port.set(iface, *ordinal, bytes),
                Send::Invalidate(ordinal) => port.invalidate(iface, *ordinal),
                Send::Touch(ordinal) => port.touch(iface, *ordinal),
                Send::Raise(..) => Ok(()),
            },
            commit: |port| port.commit(),
        }
    }
}

impl<W: EventRaiseAt> EventOps<W> {
    pub(crate) fn new() -> Self {
        EventOps {
            send: |port, iface, send| match send {
                Send::Raise(ordinal, bytes, trace, stamp) => {
                    port.raise_at(iface, *ordinal, bytes, *trace, *stamp)
                }
                _ => Ok(()),
            },
        }
    }
}

/// An interaction of the subtree: its interface number and its ordinal.
pub(crate) type Member = (InterfaceNo, Ordinal);

/// What the lock protects: the core and the inner port.
pub(crate) struct State<W> {
    pub(crate) core: Cores,
    pub(crate) port: W,
    pub(crate) signal: Option<SignalOps<W>>,
    pub(crate) event: Option<EventOps<W>>,
    /// The waker of an async timer that waits for a deadline.
    pub(crate) waker: Option<Waker>,
    /// The wakers of the event sinks that wait for room in the queue of an
    /// event, per interface number and ordinal.
    pub(crate) room_wakers: Vec<(Member, Vec<Waker>)>,
    /// The wakers of the event sinks that wait for a time in `admit_at`, per
    /// interface number and ordinal.
    pub(crate) time_wakers: Vec<(Member, Vec<Waker>)>,
    /// The times at which the sinks of an event try again, per interface
    /// number and ordinal: the time a projected send time admits an
    /// occurrence, or the retry after an inner `Busy`. No queue deadline
    /// covers these cases.
    pub(crate) admit_at: Vec<(Member, Micros)>,
}

/// Adds `waker` to the list of `member`, unless a registered waker wakes the
/// same task.
///
/// A sink that is dropped while it waits leaves its waker in the list until a
/// wake-up drains the list. A list is drained by a timer wake-up or by
/// `Shared::notify`. A timer wake-up drains a time list when the retry time of
/// its member has come. A timer wake-up drains a room list when a queue shrank
/// during that wake-up and the queue of its member has room. `Shared::notify` drains every list when the
/// timer stops, when the last `Timed` clone is dropped, and when a call moves
/// the earliest deadline earlier. A stale waker therefore stays until one of
/// these cases happens, which can take a long time. The wake-up calls the stale
/// waker, which does nothing when the task is gone and costs one poll when the
/// task still exists. Removing the waker at the drop would need a registration
/// handle in the sink.
fn register(lists: &mut Vec<(Member, Vec<Waker>)>, member: Member, waker: &Waker) {
    let index = match lists.iter().position(|(m, _)| *m == member) {
        Some(index) => index,
        None => {
            lists.push((member, Vec::new()));
            lists.len() - 1
        }
    };
    let list = &mut lists[index].1;
    if !list.iter().any(|w| w.will_wake(waker)) {
        list.push(waker.clone());
    }
}

impl<W> State<W> {
    /// Registers the waker of a sink that waits for room in the queue of
    /// `member`.
    pub(crate) fn wait_for_room(&mut self, member: Member, waker: &Waker) {
        register(&mut self.room_wakers, member, waker);
    }

    /// Registers the waker of a sink that waits for a time recorded with
    /// `admit_wake`.
    pub(crate) fn wait_until(&mut self, member: Member, waker: &Waker) {
        register(&mut self.time_wakers, member, waker);
    }

    /// Records that the sinks of `member` try again at `at`. Returns whether
    /// that is earlier than every time the timer already waits for, so that
    /// the caller wakes the timer.
    pub(crate) fn admit_wake(&mut self, member: Member, at: Micros) -> bool {
        let before = self.next_wake();
        match self.admit_at.iter_mut().find(|(m, _)| *m == member) {
            Some((_, slot)) => *slot = (*slot).min(at),
            None => self.admit_at.push((member, at)),
        }
        match (before, self.next_wake()) {
            (Some(before), Some(after)) => after < before,
            (None, Some(_)) => true,
            _ => false,
        }
    }

    /// The earliest time at which the timer has something to do: a deadline
    /// of the core, or a time at which sinks try again.
    pub(crate) fn next_wake(&self) -> Option<Micros> {
        self.admit_at
            .iter()
            .map(|(_, at)| *at)
            .chain(self.core.next_deadline())
            .min()
    }

    /// Takes the wakers of the sinks to wake at `now`: those of an event whose
    /// retry time has come, and, when `freed` is set because a queue shrank
    /// during this wake-up, those of an event whose queue has room. Without
    /// `freed` a sink that waits for a send from the queue is not woken, so
    /// that a refusal that no send can change does not cost a wake-up at every
    /// timer wake. The caller wakes them after it releases the lock.
    pub(crate) fn due_wakers(&mut self, now: Micros, freed: bool) -> Vec<Waker> {
        let mut out = Vec::new();
        let mut due = Vec::new();
        self.admit_at.retain(|(member, at)| {
            let come = *at <= now;
            if come {
                due.push(*member);
            }
            !come
        });
        for (member, list) in &mut self.time_wakers {
            if due.contains(member) {
                out.append(list);
            }
        }
        for ((iface, ordinal), list) in &mut self.room_wakers {
            if freed && !list.is_empty() && self.core.room_freed(*iface, *ordinal) {
                out.append(list);
            }
        }
        out
    }
}

pub(crate) struct Shared<W> {
    pub(crate) state: Mutex<State<W>>,
    /// Wakes a blocking timer.
    pub(crate) wake: Condvar,
    pub(crate) iface: InterfaceNo,
    /// Set when the timer is dropped, stopped, or when the inner port is gone.
    stopped: AtomicBool,
    /// Set when a timer starts running.
    started: AtomicBool,
    /// The number of live `Timed` clones.
    clones: AtomicUsize,
    /// The earliest deadline of the core, for the checks that do not take the
    /// lock.
    next_deadline: AtomicU64,
    /// The cap that the inner port reported for a member, per interface
    /// number and ordinal.
    caps: Vec<(Member, AtomicUsize)>,
    /// The origin of the monotonic clock. The wrapper was created at 0.
    pub(crate) epoch: Instant,
    /// Whether `manual_now` replaces the monotonic clock.
    #[cfg(test)]
    manual: AtomicBool,
    #[cfg(test)]
    manual_now: AtomicU64,
}

impl<W> Shared<W> {
    /// `members` lists every interaction of the subtree, for the cached caps.
    pub(crate) fn new(core: Cores, port: W, iface: InterfaceNo, members: Vec<Member>) -> Self {
        Shared {
            state: Mutex::new(State {
                core,
                port,
                signal: None,
                event: None,
                waker: None,
                room_wakers: Vec::new(),
                time_wakers: Vec::new(),
                admit_at: Vec::new(),
            }),
            wake: Condvar::new(),
            iface,
            stopped: AtomicBool::new(false),
            started: AtomicBool::new(false),
            clones: AtomicUsize::new(1),
            next_deadline: AtomicU64::new(NO_DEADLINE),
            caps: members
                .into_iter()
                .map(|member| (member, AtomicUsize::new(NO_CAP)))
                .collect(),
            epoch: Instant::now(),
            #[cfg(test)]
            manual: AtomicBool::new(false),
            #[cfg(test)]
            manual_now: AtomicU64::new(0),
        }
    }

    /// The monotonic time in microseconds since the wrapper was created.
    pub(crate) fn now(&self) -> Micros {
        #[cfg(test)]
        if self.manual.load(Ordering::Acquire) {
            return Micros(self.manual_now.load(Ordering::Acquire));
        }
        Micros(u64::try_from(self.epoch.elapsed().as_micros()).unwrap_or(u64::MAX))
    }

    /// Replaces the monotonic clock with a value that the caller sets.
    #[cfg(test)]
    pub(crate) fn set_now(&self, now: Micros) {
        self.manual_now.store(now.0, Ordering::Release);
        self.manual.store(true, Ordering::Release);
    }

    pub(crate) fn add_clone(&self) {
        self.clones.fetch_add(1, Ordering::AcqRel);
    }

    /// Counts a dropped clone. The last one wakes the timer, so that it
    /// drains and returns.
    pub(crate) fn drop_clone(&self) {
        if self.clones.fetch_sub(1, Ordering::AcqRel) == 1 {
            self.notify();
        }
    }

    /// Whether every `Timed` clone is dropped.
    pub(crate) fn no_clones(&self) -> bool {
        self.clones.load(Ordering::Acquire) == 0
    }

    /// Whether the timer was dropped or the inner port is gone.
    pub(crate) fn is_stopped(&self) -> bool {
        self.stopped.load(Ordering::Acquire)
    }

    pub(crate) fn mark_started(&self) {
        self.started.store(true, Ordering::Release);
    }

    pub(crate) fn stop(&self) {
        self.stopped.store(true, Ordering::Release);
        self.notify();
    }

    /// Wakes a blocking timer and an async timer, and nothing else.
    pub(crate) fn wake_timer(&self) {
        // The lock is taken before the notification, so that a blocking timer
        // is either before its check of the state, and sees the change, or
        // already waiting, and receives the notification.
        let waker = lock(&self.state).waker.take();
        self.wake.notify_all();
        if let Some(waker) = waker {
            waker.wake();
        }
    }

    /// Wakes the timer and every registered sink, those that wait for room and
    /// those that wait for a time, and empties both kinds of list. A sink sees
    /// a stop at once.
    pub(crate) fn notify(&self) {
        let sinks: Vec<Waker> = {
            let mut state = lock(&self.state);
            let State {
                room_wakers,
                time_wakers,
                ..
            } = &mut *state;
            room_wakers
                .iter_mut()
                .chain(time_wakers.iter_mut())
                .flat_map(|(_, list)| list.drain(..))
                .collect()
        };
        self.wake_timer();
        for sink in sinks {
            sink.wake();
        }
    }

    /// Guards 2 and 3: a call on a stopped wrapper, or on a wrapper whose
    /// timer has never started although a deadline has fallen due more than
    /// 1 s after creation, is refused. The refusal is sticky.
    pub(crate) fn attached(&self) -> bool {
        if self.stopped.load(Ordering::Acquire) {
            return false;
        }
        if !self.started.load(Ordering::Acquire) {
            let deadline = self.next_deadline.load(Ordering::Acquire);
            let now = self.now();
            if deadline != NO_DEADLINE && deadline <= now.0 && now > START_GRACE {
                self.stopped.store(true, Ordering::Release);
                return false;
            }
        }
        true
    }

    /// The cap that an inner port reported for a member, if any.
    pub(crate) fn cap(&self, member: Member) -> Option<usize> {
        let (_, cap) = self.caps.iter().find(|(m, _)| *m == member)?;
        match cap.load(Ordering::Acquire) {
            NO_CAP => None,
            cap => Some(cap),
        }
    }

    fn remember_cap(&self, member: Member, cap: usize) {
        if let Some((_, slot)) = self.caps.iter().find(|(m, _)| *m == member) {
            slot.store(cap, Ordering::Release);
        }
    }

    /// Stores the core's earliest deadline and reports whether it moved
    /// earlier, so that the caller wakes the timer.
    pub(crate) fn publish_deadline(&self, core: &Cores) -> bool {
        let new = core.next_deadline().map_or(NO_DEADLINE, |m| m.0);
        new < self.next_deadline.swap(new, Ordering::AcqRel)
    }

    /// Sends what the cores decided, on the inner port, in order, each with
    /// the number of its core. One inner `commit` follows when a signal was
    /// sent.
    pub(crate) fn apply(&self, state: &mut State<W>, sends: Vec<(InterfaceNo, Send)>, now: Micros) {
        let mut signal_sent = false;
        for (iface, send) in sends {
            let ordinal = match &send {
                Send::Set(o, _) | Send::Invalidate(o) | Send::Touch(o) | Send::Raise(o, ..) => *o,
            };
            if matches!(send, Send::Raise(..)) {
                let Some(ops) = &state.event else { continue };
                match (ops.send)(&mut state.port, iface, &send) {
                    Ok(()) => state.core.on_inner_sent(iface, ordinal),
                    Err(RaiseError::Busy) => state.core.on_inner_busy(iface, ordinal, send, now),
                    Err(err) => {
                        self.failed(state, (iface, ordinal), DeferredError::Raise(err), now)
                    }
                }
            } else {
                let Some(ops) = &state.signal else { continue };
                signal_sent = true;
                if let Err(err) = (ops.send)(&mut state.port, iface, &send) {
                    self.failed(state, (iface, ordinal), DeferredError::Write(err), now);
                }
            }
        }
        if signal_sent {
            if let Some(ops) = &state.signal {
                (ops.commit)(&mut state.port);
            }
        }
    }

    /// The inner port refused the most recent send of a member.
    fn failed(&self, state: &mut State<W>, member: Member, err: DeferredError, now: Micros) {
        let (iface, ordinal) = member;
        tracing::warn!(
            iface = iface.0,
            ordinal = ordinal.0,
            error = ?err,
            "the inner port refused a send"
        );
        self.note_refusal(member, &err);
        state.core.on_send_failed(iface, ordinal, err, now);
    }

    /// Caches a reported cap, and makes a gone runtime sticky.
    pub(crate) fn note_refusal(&self, member: Member, err: &DeferredError) {
        match err {
            DeferredError::Write(WriteError::TooLarge { cap })
            | DeferredError::Raise(RaiseError::TooLarge { cap }) => {
                self.remember_cap(member, *cap);
            }
            DeferredError::Write(WriteError::Detached)
            | DeferredError::Raise(RaiseError::Detached) => {
                self.stopped.store(true, Ordering::Release);
            }
            _ => {}
        }
    }
}

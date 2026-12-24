//! The port wrapper that enforces the timing contract of an interface.

use std::marker::PhantomData;
use std::sync::Arc;
use std::task::Waker;
use std::vec::Vec;

use ridl_rt::contract::{CatalogRef, Interface, InterfaceNo, Kind, Ordinal};
use ridl_rt::error::Contract;
use ridl_rt::port::{
    Attached, Clock, Encoded, EventRaiseAt, EventSink, RaiseError, SignalWriter, WriteError,
};
use ridl_rt::trace::TraceContext;

use crate::engine::{Admit, Cores, DeferredError, DrainReport, Write};
use crate::error::TimedError;
use crate::options::{MemberMargins, TimingOptions};
#[cfg(test)]
use crate::plan::Micros;
use crate::plan::{build_plan, members_of, subtree};
use crate::shared::{lock, EventOps, Shared, SignalOps};
#[cfg(feature = "tokio")]
use crate::spawn::TaskTimer;
use crate::spawn::ThreadTimer;
use crate::timer::Timer;

/// A port that sends the signals and events of interface `I`, and those of
/// each nested instance in `I::NESTED`, through the inner port `W` at the times
/// the timing contract allows. The wrapper keeps one timing core for each
/// interface number, the outer number and the number of each instance.
///
/// A clone shares the core and the timer of the wrapper it came from, and
/// keeps its own staged values. `commit` hands the staged values of that clone
/// to the core, so one clone's `commit` never publishes another clone's staged
/// values.
///
/// A commit can be split: each signal keeps its own `min`, so a signal inside
/// its window waits for the end of the window while another signal of the same
/// commit is sent at once. Values that must stay consistent belong in one
/// signal with a struct payload.
///
/// `Timed` keeps the default `SignalWriter::commit_interface`, which calls
/// `commit`: it is a timing wrapper that commits its whole port. A commit
/// through the view of one nested instance therefore hands every write that
/// the clone staged, under every number of the interface, to the timing state,
/// and the timing decides when each one is sent. A signal write inside its
/// `min` window is held, and a write of a strict-period signal after the first
/// is held for the next tick. The inner `commit` is called once when the
/// commit sent at least one signal, whether or not the inner port accepted
/// that send. This is the shared commit of ADR-0038 decision 5. The order in
/// which the sends of different interface numbers reach the inner port is not
/// specified.
pub struct Timed<I, W> {
    shared: Arc<Shared<W>>,
    staged: Vec<((InterfaceNo, Ordinal), Write)>,
    catalog: CatalogRef,
    interface: PhantomData<fn() -> I>,
}

/// Wraps a port in a [`Timed`] and returns the [`Timer`] that sends its held
/// values.
pub trait TimedExt: Attached + Encoded + Sized {
    /// Wraps the port with the default [`TimingOptions`].
    ///
    /// # Errors
    ///
    /// A [`TimedError`] when a member's timing cannot be met.
    fn timed<I: Interface>(self) -> Result<(Timed<I, Self>, Timer<Self>), TimedError> {
        self.timed_with::<I>(TimingOptions::default())
    }

    /// Wraps the port with `opts`.
    ///
    /// # Errors
    ///
    /// A [`TimedError`] when a member's timing cannot be met.
    fn timed_with<I: Interface>(
        self,
        opts: TimingOptions,
    ) -> Result<(Timed<I, Self>, Timer<Self>), TimedError> {
        self.timed_with_margins::<I>(opts, MemberMargins::default())
    }

    /// Wraps the port with `opts` and the margins of single members. A member
    /// with an entry in `margins` uses it in place of `margin_ratio` and
    /// `margin_floor` of `opts`.
    ///
    /// # Errors
    ///
    /// A [`TimedError`] when a member's timing cannot be met.
    fn timed_with_margins<I: Interface>(
        self,
        opts: TimingOptions,
        margins: MemberMargins<I>,
    ) -> Result<(Timed<I, Self>, Timer<Self>), TimedError> {
        let entries = subtree::<I>();
        let mut planned = Vec::with_capacity(entries.len());
        let mut keys = Vec::new();
        for (number, name, members) in entries {
            // An entry names the interface number it was set under, so a
            // member of an instance is not planned with the margin of the
            // outer member that has the same ordinal.
            let own_margins = margins.entries_of(number);
            let (plan, warnings) = build_plan(members, &opts, &own_margins).map_err(|err| {
                if number == I::NUMBER {
                    return err;
                }
                match err {
                    TimedError::RefreshUnmeetable { ordinal } => {
                        TimedError::InstanceRefreshUnmeetable {
                            iface: number,
                            ordinal,
                        }
                    }
                    TimedError::PeriodTooShort { ordinal } => TimedError::InstancePeriodTooShort {
                        iface: number,
                        ordinal,
                    },
                    other => other,
                }
            })?;
            for warning in warnings {
                let member = members.iter().find(|m| m.ordinal == warning.ordinal());
                tracing::warn!(
                    interface = name,
                    member = member.map(|m| m.name),
                    min = ?member.and_then(|m| m.timing).and_then(|t| t.min),
                    max = ?member.and_then(|m| m.timing).and_then(|t| t.max),
                    ?warning,
                    "a timing is met only in part"
                );
            }
            keys.extend(members.iter().map(|m| (number, m.ordinal)));
            planned.push((number, plan));
        }
        let catalog = *self.catalog();
        let shared = Arc::new(Shared::new(
            Cores::new(planned, &opts),
            self,
            I::NUMBER,
            keys,
        ));
        let timed = Timed {
            shared: Arc::clone(&shared),
            staged: Vec::new(),
            catalog,
            interface: PhantomData,
        };
        Ok((timed, Timer::new(shared)))
    }
}

impl<W: Attached + Encoded> TimedExt for W {}

/// Shortcuts on the pair that [`TimedExt::timed`] returns.
pub trait TimedPairExt {
    /// The wrapper that the pair holds.
    type Port;

    /// Runs the timer on a new thread with [`Timer::run_blocking`] and returns
    /// the wrapper and the handle of the thread. The timer is marked as started
    /// before the thread exists. Drop every clone of the wrapper, then call
    /// [`ThreadTimer::join`] to wait for the drain.
    ///
    /// The thread reads real time. Under a paused tokio clock (`test-util`),
    /// use `TimedPairExt::spawn` or `Timer::run` instead.
    fn spawn_thread(self) -> (Self::Port, ThreadTimer);

    /// Runs the timer as a tokio task with [`Timer::run`] and returns the
    /// wrapper and the handle of the task. The timer is marked as started
    /// before the task is polled. Like `tokio::spawn`, it panics outside a
    /// tokio runtime. Drop every clone of the wrapper, then call
    /// [`TaskTimer::join`] to wait for the drain.
    ///
    /// [`Timer::run`]: crate::Timer::run
    #[cfg(feature = "tokio")]
    fn spawn(self) -> (Self::Port, TaskTimer);
}

/// Marks the timer as started, then runs `body` on a new thread. `body` is
/// `Timer::run_blocking` outside the tests; a test passes a body that waits,
/// to show that the timer counts as started before the thread runs.
pub(crate) fn spawn_thread_with<I, W: Send + 'static>(
    (port, timer): (Timed<I, W>, Timer<W>),
    body: impl FnOnce(Timer<W>) -> DrainReport + Send + 'static,
) -> (Timed<I, W>, ThreadTimer) {
    timer.mark_started();
    let handle = std::thread::spawn(move || body(timer));
    (port, ThreadTimer { handle })
}

impl<I, W: Send + 'static> TimedPairExt for (Timed<I, W>, Timer<W>) {
    type Port = Timed<I, W>;

    fn spawn_thread(self) -> (Timed<I, W>, ThreadTimer) {
        spawn_thread_with(self, Timer::run_blocking)
    }

    #[cfg(feature = "tokio")]
    fn spawn(self) -> (Timed<I, W>, TaskTimer) {
        let (port, timer) = self;
        let handle = tokio::spawn(timer.run());
        (port, TaskTimer { handle })
    }
}

impl<I, W> Timed<I, W> {
    /// The first failure of an inner send of member `ord` of the outer
    /// interface that no caller received, or `None`. The failure is returned
    /// once.
    pub fn take_error(&self, ord: Ordinal) -> Option<DeferredError> {
        self.take_error_of(self.shared.iface, ord)
    }

    /// The first failure of an inner send of member `ord` of the interface
    /// numbered `iface` (the outer interface or a nested instance) that no
    /// caller received, or `None`. The failure is returned once.
    pub fn take_error_of(&self, iface: InterfaceNo, ord: Ordinal) -> Option<DeferredError> {
        lock(&self.shared.state).core.take_error(iface, ord)
    }

    /// What was dropped, refused or failed so far. The lists of the report
    /// count the outer interface; `nested` holds one report per instance that
    /// has something to report.
    pub fn report(&self) -> DrainReport {
        lock(&self.shared.state).core.report()
    }

    /// Sets the monotonic clock of the wrapper to `now`.
    #[cfg(test)]
    pub(crate) fn set_now(&self, now: Micros) {
        self.shared.set_now(now);
    }
}

impl<I: Interface, W> Timed<I, W> {
    /// Whether `(iface, ord)` is a member of `kind` of the outer interface
    /// `I` or of one of its nested instances. The callers check attachment
    /// themselves.
    fn admit(&self, iface: InterfaceNo, ord: Ordinal, kind: Kind) -> bool {
        members_of::<I>(iface)
            .is_some_and(|members| members.iter().any(|m| m.ordinal == ord && m.kind == kind))
    }

    /// Stages a write on this clone, as a `SignalWriter` handle does: a `set`
    /// or an `invalidate` replaces what is staged for the member, and a
    /// `touch` stages only when nothing else is.
    fn stage(&mut self, member: (InterfaceNo, Ordinal), write: Write) {
        let staged = self.staged.iter().any(|(m, _)| *m == member);
        if write == Write::Touch && staged {
            return;
        }
        self.staged.retain(|(m, _)| *m != member);
        self.staged.push((member, write));
    }
}

impl<I, W> Clone for Timed<I, W> {
    fn clone(&self) -> Self {
        self.shared.add_clone();
        Timed {
            shared: Arc::clone(&self.shared),
            staged: Vec::new(),
            catalog: self.catalog,
            interface: PhantomData,
        }
    }
}

impl<I, W> Drop for Timed<I, W> {
    fn drop(&mut self) {
        self.shared.drop_clone();
    }
}

impl<I, W> Attached for Timed<I, W> {
    fn catalog(&self) -> &CatalogRef {
        &self.catalog
    }
}

impl<I, W: Encoded> Encoded for Timed<I, W> {
    type Encoding = W::Encoding;
}

impl<I: Interface, W: SignalWriter> SignalWriter for Timed<I, W> {
    fn set(&mut self, iface: InterfaceNo, ord: Ordinal, bytes: &[u8]) -> Result<(), WriteError> {
        self.check_write(iface, ord)?;
        if let Some(cap) = self.shared.cap((iface, ord)) {
            if bytes.len() > cap {
                return Err(WriteError::TooLarge { cap });
            }
        }
        self.stage((iface, ord), Write::Set(bytes.to_vec()));
        Ok(())
    }

    fn invalidate(&mut self, iface: InterfaceNo, ord: Ordinal) -> Result<(), WriteError> {
        self.check_write(iface, ord)?;
        self.stage((iface, ord), Write::Invalidate);
        Ok(())
    }

    fn touch(&mut self, iface: InterfaceNo, ord: Ordinal) -> Result<(), WriteError> {
        self.check_write(iface, ord)?;
        self.stage((iface, ord), Write::Touch);
        Ok(())
    }

    fn commit(&mut self) {
        if self.staged.is_empty() || !self.shared.attached() {
            self.staged.clear();
            return;
        }
        let staged = core::mem::take(&mut self.staged);
        let mut state = lock(&self.shared.state);
        // The time is read under the lock, so that a wait for another clone
        // does not leave it stale.
        let now = self.shared.now();
        state.signal.get_or_insert_with(SignalOps::new);
        let sends = state.core.on_commit(staged, now);
        self.shared.apply(&mut state, sends, now);
        let earlier = self.shared.publish_deadline(&state.core);
        drop(state);
        // A stop that the inner port caused needs the timer awake as well: it
        // may wait with no deadline.
        if earlier || self.shared.is_stopped() {
            self.shared.notify();
        }
    }
}

impl<I: Interface, W: SignalWriter> Timed<I, W> {
    fn check_write(&self, iface: InterfaceNo, ord: Ordinal) -> Result<(), WriteError> {
        if !self.shared.attached() {
            return Err(WriteError::Detached);
        }
        if !self.admit(iface, ord, Kind::Signal) {
            return Err(WriteError::Contract(Contract::UnknownInteraction));
        }
        Ok(())
    }
}

/// An occurrence is sent with [`EventRaiseAt::raise_at`] and the time that
/// the inner port's [`Clock`] reads when the program raises it, so an
/// occurrence that the throttle holds keeps the time of its raise.
impl<I: Interface, W: EventRaiseAt + Clock> EventSink for Timed<I, W> {
    fn raise(
        &mut self,
        iface: InterfaceNo,
        ord: Ordinal,
        bytes: &[u8],
        trace: Option<TraceContext>,
    ) -> Result<(), RaiseError> {
        self.raise_waiting(iface, ord, bytes, trace, None)
    }
}

impl<I: Interface, W: EventRaiseAt + Clock> Timed<I, W> {
    /// `raise`, and when `waiter` is set and the result is `Busy`, the waker
    /// is registered under the same lock that decided `Busy`, so a place that
    /// frees afterwards wakes it. Nothing frees a place when the refusal is
    /// for time, so the timer also wakes the waker at the time that admits the
    /// occurrence, and after the retry delay when the inner port answered
    /// `Busy` to a send made at once.
    pub(crate) fn raise_waiting(
        &mut self,
        iface: InterfaceNo,
        ord: Ordinal,
        bytes: &[u8],
        trace: Option<TraceContext>,
        waiter: Option<&Waker>,
    ) -> Result<(), RaiseError> {
        if !self.shared.attached() {
            return Err(RaiseError::Detached);
        }
        if !self.admit(iface, ord, Kind::Event) {
            return Err(RaiseError::Contract(Contract::UnknownInteraction));
        }
        if let Some(cap) = self.shared.cap((iface, ord)) {
            if bytes.len() > cap {
                return Err(RaiseError::TooLarge { cap });
            }
        }
        let mut state = lock(&self.shared.state);
        let now = self.shared.now();
        // The port time of the raise, read once: every send of this
        // occurrence carries it. The throttle and the TTL use `now`.
        let stamp = state.port.now();
        state.event.get_or_insert_with(EventOps::new);
        let admitted = match state.core.on_raise(iface, ord, bytes, trace, stamp, now) {
            Ok(admitted) => admitted,
            Err(err) => {
                let mut wake_timer = false;
                if let (RaiseError::Busy, Some(waker)) = (err, waiter) {
                    match state.core.admit_after(iface, ord, now) {
                        Some(at) => {
                            state.wait_until((iface, ord), waker);
                            wake_timer = state.admit_wake((iface, ord), at);
                        }
                        None => state.wait_for_room((iface, ord), waker),
                    }
                }
                drop(state);
                if wake_timer {
                    self.shared.wake_timer();
                }
                return Err(err);
            }
        };
        let mut wake_timer = false;
        let result = match admitted {
            Admit::Queued => Ok(()),
            Admit::SendNow => {
                let sent = state.port.raise_at(iface, ord, bytes, trace, stamp);
                if let Err(err) = sent {
                    state.core.on_raise_refused(iface, ord);
                    self.shared
                        .note_refusal((iface, ord), &DeferredError::Raise(err));
                    if let (RaiseError::Busy, Some(waker)) = (err, waiter) {
                        if let Some(delay) = state.core.inner_retry(iface, ord) {
                            state.wait_until((iface, ord), waker);
                            wake_timer = state.admit_wake((iface, ord), now + delay);
                        }
                    }
                }
                sent
            }
        };
        let earlier = self.shared.publish_deadline(&state.core);
        drop(state);
        // `notify` wakes every registered sink, not only the sinks that this
        // call concerns. A sink that registered in an earlier call after an
        // inner `Busy` is woken here when this call queued an occurrence that
        // moved the earliest deadline earlier, or when the timer has stopped.
        // The sink then retries before its retry time and registers again if
        // the inner port is still busy, which costs one poll. A call that
        // registers a sink after an inner `Busy` queues nothing and moves no
        // deadline, so that call alone wakes no sink unless the timer has
        // stopped.
        if earlier || self.shared.is_stopped() {
            self.shared.notify();
        } else if wake_timer {
            self.shared.wake_timer();
        }
        result
    }
}

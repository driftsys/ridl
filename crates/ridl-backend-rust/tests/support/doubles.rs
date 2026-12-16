//! Port doubles over `ridl-loopback`'s role handles, for the face tests of
//! the async client and of `serve` in `tests/interaction_face.rs` (the async
//! face design, note F-14).
//!
//! [`RecordingPorts`] is the port set a `Client` over an interface with a
//! signal, an event, a call and a streamed reply needs — `Attached`, `Clock`,
//! `SignalReader`, `EventSource`, `Caller`, `StreamCaller` and `Wakeable` —
//! built from one `Loopback`'s role
//! handles rather than from the aggregate. Two things follow. The `Loopback`
//! stays free while a future holds the ports, so a test can `advance` its
//! clock, take a `handler()` for the provider side, and take a `caller()` to
//! fill the call table. And every `Caller` and `Wakeable` call the face makes
//! is recorded, in order, in a log the test reads while the future is alive,
//! which is what shows that a future forgets its call exactly once, and that
//! a poll registers its interest before it reads the port. The `StreamCaller`
//! calls are recorded the same way, for the tests of a stream value in
//! `tests/stream_face.rs`.
//!
//! The `SignalReader` and `EventSource` calls that carry an interface number
//! (`read`, `subscribe` and `unsubscribe`) are recorded too, with the number,
//! as are the number of each `command` and `query`. [`RecordingPublisher`]
//! records `set`, `invalidate` and `raise` with their numbers in the same kind
//! of log. Together they show which interface number a face sends, reads,
//! subscribes, waits on and raises under.
//!
//! [`FailingHandler`] wraps a `HandlerHandle` and fails where the loopback
//! never does: `next_claim` answers `ReadError::Detached` once a set number of
//! claims were presented, or `serve` refuses the members.
//!
//! [`QueuedClaims`] is a handler port with no runtime behind it: it presents
//! a set number of claims, more than the loopback's call table can hold, and
//! counts the claims taken and the settlements it was asked for. It can
//! reject every settlement, which the loopback does only once
//! (`Loopback::fail_next_settle`).

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::task::Waker;

use ridl_loopback::{
    CallerHandle, HandlerHandle, Loopback, ReaderHandle, SinkHandle, SourceHandle, WriterHandle,
};
use ridl_rt::contract::StreamNo;
use ridl_rt::contract::{CatalogRef, InterfaceNo, Ordinal};
use ridl_rt::error::CallError;
use ridl_rt::port::{
    Attached, Caller, Claim, ClaimId, Clock, Correlation, Encoded, EventSink, EventSource, Handler,
    Interest, Pull, PushError, RaiseError, RawOccurrence, RawSample, ReadError, SendError,
    ServeError, SettleError, SignalReader, SignalWriter, StreamCaller, SubscribeError, Wakeable,
    WriteError,
};
use ridl_rt::sample::{Envelope, Timestamp};
use ridl_rt::trace::TraceContext;

/// One port call the face made, with the interface number where the call
/// carries one, and with what the port answered where the answer is what a
/// test asserts on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Command(InterfaceNo, Result<Correlation, SendError>),
    Query(InterfaceNo, Result<Correlation, SendError>),
    Read(InterfaceNo, Ordinal),
    Subscribe(InterfaceNo),
    Unsubscribe(InterfaceNo),
    Set(InterfaceNo, Ordinal),
    Invalidate(InterfaceNo, Ordinal),
    Raise(InterfaceNo, Ordinal),
    Ack(Correlation),
    Reply(Correlation),
    Forget(Correlation),
    WakeOn(Interest),
    Pull(Correlation, StreamNo),
    Push(Correlation, StreamNo),
    End(Correlation, StreamNo),
    Abort(Correlation, StreamNo, CallError),
}

impl Op {
    /// The interface number the call carried: `None` for a call keyed by a
    /// correlation alone, and for a wake registration whose key is not an
    /// interface number.
    pub fn iface(&self) -> Option<InterfaceNo> {
        match *self {
            Op::Command(iface, _)
            | Op::Query(iface, _)
            | Op::Read(iface, _)
            | Op::Subscribe(iface)
            | Op::Unsubscribe(iface)
            | Op::Set(iface, _)
            | Op::Invalidate(iface, _)
            | Op::Raise(iface, _)
            | Op::WakeOn(Interest::Event(iface) | Interest::Claim(iface)) => Some(iface),
            Op::Ack(_)
            | Op::Reply(_)
            | Op::Forget(_)
            | Op::WakeOn(_)
            | Op::Pull(..)
            | Op::Push(..)
            | Op::End(..)
            | Op::Abort(..) => None,
        }
    }
}

/// The log [`RecordingPorts`] writes, shared with the test that reads it.
pub type Log = Rc<RefCell<Vec<Op>>>;

/// Takes every operation logged so far, so a test can assert on what one
/// poll or one drop did, and nothing before it.
pub fn take(log: &Log) -> Vec<Op> {
    std::mem::take(&mut *log.borrow_mut())
}

/// The correlations `forget` was called with, in order, over the whole log.
pub fn forgets(log: &Log) -> Vec<Correlation> {
    log.borrow()
        .iter()
        .filter_map(|op| match op {
            Op::Forget(c) => Some(*c),
            _ => None,
        })
        .collect()
}

/// Failures the loopback never produces, injected into the next port call of
/// their kind and then cleared. Shared with the test, which sets them while a
/// future holds the ports.
#[derive(Default)]
pub struct Faults {
    /// The next `command` or `query` answers this instead of sending.
    pub send: Cell<Option<SendError>>,
    /// The next `EventSource::next` answers this instead of reading.
    pub next: Cell<Option<ReadError>>,
}

/// The consumer-side ports of one `Loopback`, as its role handles, with a
/// log of every `Caller` and `Wakeable` call.
pub struct RecordingPorts {
    reader: ReaderHandle,
    source: SourceHandle,
    caller: CallerHandle,
    log: Log,
    faults: Rc<Faults>,
    /// The waker last registered under `Interest::Outcome`, kept for a test
    /// that wakes the waiting call from another thread the way a runtime
    /// that measures a call's bound would, which `ridl-loopback` does not.
    outcome_waker: Arc<Mutex<Option<Waker>>>,
    /// Every `expire_at` the face made, in order, shared with the test.
    expirations: Rc<RefCell<Vec<(Correlation, Timestamp)>>>,
    /// While `true`, `expire_at` is recorded and not forwarded to the
    /// loopback, so the port never produces an expired outcome by itself.
    hold_expiry: Rc<Cell<bool>>,
}

impl RecordingPorts {
    pub fn new(rt: &Loopback) -> Self {
        RecordingPorts {
            reader: rt.reader(),
            source: rt.source(),
            caller: rt.caller(),
            log: Log::default(),
            faults: Rc::default(),
            outcome_waker: Arc::default(),
            expirations: Rc::default(),
            hold_expiry: Rc::default(),
        }
    }

    /// A handle on the `(correlation, deadline)` of every `expire_at` the face
    /// made, taken before the ports move into a `Client`.
    pub fn expirations(&self) -> Rc<RefCell<Vec<(Correlation, Timestamp)>>> {
        Rc::clone(&self.expirations)
    }

    /// A handle on the switch that makes `expire_at` record and not forward,
    /// taken before the ports move into a `Client`.
    pub fn hold_expiry(&self) -> Rc<Cell<bool>> {
        Rc::clone(&self.hold_expiry)
    }

    /// A handle on the `Outcome` waker slot, taken before the ports move
    /// into a `Client`; `Send`, so another thread can wake the call.
    pub fn outcome_waker(&self) -> Arc<Mutex<Option<Waker>>> {
        Arc::clone(&self.outcome_waker)
    }

    /// A handle on the log, taken before the ports move into a `Client`.
    pub fn log(&self) -> Log {
        Rc::clone(&self.log)
    }

    /// A handle on the injected failures, taken before the ports move into a
    /// `Client`.
    pub fn faults(&self) -> Rc<Faults> {
        Rc::clone(&self.faults)
    }

    fn record(&self, op: Op) {
        self.log.borrow_mut().push(op);
    }
}

impl Attached for RecordingPorts {
    fn catalog(&self) -> &CatalogRef {
        self.reader.catalog()
    }
}

/// The double carries the encoding of the `Loopback` role handles it wraps,
/// which is FlatBuffers, the loopback's default.
impl Encoded for RecordingPorts {
    type Encoding = ridl_rt::encoding::FlatBuffers;
}

impl Clock for RecordingPorts {
    fn now(&self) -> Timestamp {
        self.caller.now()
    }
}

impl SignalReader for RecordingPorts {
    fn check_with(
        &self,
        _: ridl_rt::contract::InterfaceNo,
        _: ridl_rt::contract::Ordinal,
        _: ridl_rt::port::Check,
    ) {
        // This double receives no payload from a peer.
    }
    fn read(
        &self,
        iface: InterfaceNo,
        ord: Ordinal,
        out: &mut [u8],
    ) -> Result<RawSample, ReadError> {
        self.record(Op::Read(iface, ord));
        self.reader.read(iface, ord, out)
    }
}

impl EventSource for RecordingPorts {
    fn subscribe(&mut self, iface: InterfaceNo, ords: &[Ordinal]) -> Result<(), SubscribeError> {
        self.record(Op::Subscribe(iface));
        self.source.subscribe(iface, ords)
    }

    fn unsubscribe(&mut self, iface: InterfaceNo, ords: &[Ordinal]) {
        self.record(Op::Unsubscribe(iface));
        self.source.unsubscribe(iface, ords);
    }

    fn next(&mut self, out: &mut [u8]) -> Result<Option<RawOccurrence>, ReadError> {
        if let Some(failure) = self.faults.next.take() {
            return Err(failure);
        }
        self.source.next(out)
    }
}

impl Caller for RecordingPorts {
    fn command(
        &mut self,
        iface: InterfaceNo,
        ord: Ordinal,
        args: &[u8],
        trace: Option<TraceContext>,
    ) -> Result<Correlation, SendError> {
        let sent = match self.faults.send.take() {
            Some(failure) => Err(failure),
            None => self.caller.command(iface, ord, args, trace),
        };
        self.record(Op::Command(iface, sent));
        sent
    }

    fn query(
        &mut self,
        iface: InterfaceNo,
        ord: Ordinal,
        args: &[u8],
        trace: Option<TraceContext>,
    ) -> Result<Correlation, SendError> {
        let sent = match self.faults.send.take() {
            Some(failure) => Err(failure),
            None => self.caller.query(iface, ord, args, trace),
        };
        self.record(Op::Query(iface, sent));
        sent
    }

    fn ack(&mut self, c: Correlation) -> Option<Result<(), CallError>> {
        self.record(Op::Ack(c));
        self.caller.ack(c)
    }

    fn reply(
        &mut self,
        c: Correlation,
        out: &mut [u8],
    ) -> Result<Option<Result<usize, CallError>>, ReadError> {
        self.record(Op::Reply(c));
        self.caller.reply(c, out)
    }

    fn forget(&mut self, c: Correlation) {
        self.record(Op::Forget(c));
        self.caller.forget(c);
    }

    fn expire_at(&mut self, c: Correlation, deadline: Timestamp) {
        self.expirations.borrow_mut().push((c, deadline));
        if !self.hold_expiry.get() {
            self.caller.expire_at(c, deadline);
        }
    }
}

impl StreamCaller for RecordingPorts {
    fn pull(&mut self, c: Correlation, s: StreamNo, out: &mut [u8]) -> Result<Pull, ReadError> {
        self.record(Op::Pull(c, s));
        self.caller.pull(c, s, out)
    }

    fn push(&mut self, c: Correlation, s: StreamNo, chunk: &[u8]) -> Result<usize, PushError> {
        self.record(Op::Push(c, s));
        self.caller.push(c, s, chunk)
    }

    fn end(&mut self, c: Correlation, s: StreamNo) -> Result<(), PushError> {
        self.record(Op::End(c, s));
        self.caller.end(c, s)
    }

    fn abort(&mut self, c: Correlation, s: StreamNo, e: CallError) -> Result<(), PushError> {
        self.record(Op::Abort(c, s, e));
        self.caller.abort(c, s, e)
    }
}

/// Routes each key as the aggregate does. There is no handler role here, so
/// `Claim` and `ClaimStream` go to the caller handle, which wakes a kind it
/// does not observe at once.
impl Wakeable for RecordingPorts {
    fn wake_on(&self, what: Interest, waker: &Waker) {
        self.record(Op::WakeOn(what));
        match what {
            Interest::Event(_) => self.source.wake_on(what, waker),
            Interest::Outcome(_) => {
                *self.outcome_waker.lock().expect("no poisoned waker slot") = Some(waker.clone());
                self.caller.wake_on(what, waker);
            }
            Interest::Slot
            | Interest::Claim(_)
            | Interest::Stream(..)
            | Interest::ClaimStream(..) => {
                self.caller.wake_on(what, waker);
            }
        }
    }
}

/// The provider-side ports of one `Loopback` a `Publisher` needs, as its
/// writer and sink handles, with a log of every `set`, `invalidate` and
/// `raise` and the interface number each carried.
pub struct RecordingPublisher {
    writer: WriterHandle,
    sink: SinkHandle,
    log: Log,
}

impl RecordingPublisher {
    pub fn new(rt: &Loopback) -> Self {
        RecordingPublisher {
            writer: rt.writer(),
            sink: rt.sink(),
            log: Log::default(),
        }
    }

    /// A handle on the log, taken before the ports move into a `Publisher`.
    pub fn log(&self) -> Log {
        Rc::clone(&self.log)
    }

    fn record(&self, op: Op) {
        self.log.borrow_mut().push(op);
    }
}

impl Attached for RecordingPublisher {
    fn catalog(&self) -> &CatalogRef {
        self.writer.catalog()
    }
}

/// The double carries the encoding of the `Loopback` role handles it wraps,
/// which is FlatBuffers, the loopback's default.
impl Encoded for RecordingPublisher {
    type Encoding = ridl_rt::encoding::FlatBuffers;
}

impl SignalWriter for RecordingPublisher {
    fn set(&mut self, iface: InterfaceNo, ord: Ordinal, bytes: &[u8]) -> Result<(), WriteError> {
        self.record(Op::Set(iface, ord));
        self.writer.set(iface, ord, bytes)
    }

    fn invalidate(&mut self, iface: InterfaceNo, ord: Ordinal) -> Result<(), WriteError> {
        self.record(Op::Invalidate(iface, ord));
        self.writer.invalidate(iface, ord)
    }

    fn touch(&mut self, iface: InterfaceNo, ord: Ordinal) -> Result<(), WriteError> {
        self.writer.touch(iface, ord)
    }

    fn commit(&mut self) {
        self.writer.commit();
    }

    fn commit_interface(&mut self, iface: InterfaceNo) {
        self.writer.commit_interface(iface);
    }
}

impl EventSink for RecordingPublisher {
    fn raise(
        &mut self,
        iface: InterfaceNo,
        ord: Ordinal,
        bytes: &[u8],
        trace: Option<TraceContext>,
    ) -> Result<(), RaiseError> {
        self.record(Op::Raise(iface, ord));
        self.sink.raise(iface, ord, bytes, trace)
    }
}

/// A handler port that fails where `ridl-loopback` never does.
pub struct FailingHandler {
    inner: HandlerHandle,
    /// Claims presented so far, counted from `next_claim`'s `Ok(Some)` and
    /// its `ShortClaim`.
    presented: usize,
    /// `next_claim` answers `ReadError::Detached` once this many claims were
    /// presented. `None` never fails.
    fail_after: Option<usize>,
    /// `serve` answers this refusal instead of registering the members.
    refusal: Option<ServeError>,
    /// The next `settle` calls answer these errors in order, without
    /// settling the claim, until the list is spent.
    settle_refusals: std::collections::VecDeque<SettleError>,
    /// `settle` calls so far, refused or not.
    settles: Arc<std::sync::atomic::AtomicUsize>,
}

impl FailingHandler {
    /// A handler whose `next_claim` fails with `ReadError::Detached` once
    /// `presented` claims were presented, each of which it served normally.
    pub fn failing_after(inner: HandlerHandle, presented: usize) -> Self {
        FailingHandler {
            inner,
            presented: 0,
            fail_after: Some(presented),
            refusal: None,
            settle_refusals: Default::default(),
            settles: Default::default(),
        }
    }

    /// A handler whose `serve` refuses with `refusal`.
    pub fn refusing(inner: HandlerHandle, refusal: ServeError) -> Self {
        FailingHandler {
            inner,
            presented: 0,
            fail_after: None,
            refusal: Some(refusal),
            settle_refusals: Default::default(),
            settles: Default::default(),
        }
    }

    /// A handler whose first `settle` calls refuse with `refusals`, in order,
    /// without settling the claim, and whose later calls reach the runtime.
    pub fn refusing_settles(inner: HandlerHandle, refusals: &[SettleError]) -> Self {
        FailingHandler {
            settle_refusals: refusals.iter().copied().collect(),
            ..FailingHandler::failing_after(inner, usize::MAX)
        }
    }

    /// The `settle` call count, for the test to read while `serve` or
    /// `dispatch` holds the handler.
    pub fn settle_calls(&self) -> Arc<std::sync::atomic::AtomicUsize> {
        Arc::clone(&self.settles)
    }
}

impl Attached for FailingHandler {
    fn catalog(&self) -> &CatalogRef {
        self.inner.catalog()
    }
}

/// The double carries the encoding of the `HandlerHandle` it wraps, which is
/// FlatBuffers, the loopback's default.
impl Encoded for FailingHandler {
    type Encoding = ridl_rt::encoding::FlatBuffers;
}

impl Handler for FailingHandler {
    fn serve(&mut self, iface: InterfaceNo, ords: &[Ordinal]) -> Result<(), ServeError> {
        match self.refusal {
            Some(refusal) => Err(refusal),
            None => self.inner.serve(iface, ords),
        }
    }

    fn next_claim(&mut self, out: &mut [u8]) -> Result<Option<Claim>, ReadError> {
        if self.fail_after.is_some_and(|limit| self.presented >= limit) {
            return Err(ReadError::Detached);
        }
        let claim = self.inner.next_claim(out);
        if matches!(claim, Ok(Some(_)) | Err(ReadError::ShortClaim { .. })) {
            self.presented += 1;
        }
        claim
    }

    fn settle(
        &mut self,
        claim: ClaimId,
        outcome: Result<&[u8], CallError>,
    ) -> Result<(), SettleError> {
        self.settles
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if let Some(refusal) = self.settle_refusals.pop_front() {
            return Err(refusal);
        }
        self.inner.settle(claim, outcome)
    }
}

impl Wakeable for FailingHandler {
    fn wake_on(&self, what: Interest, waker: &Waker) {
        self.inner.wake_on(what, waker);
    }
}

/// A handler port with no runtime behind it, which presents a set number of
/// claims and then none.
///
/// Every claim names ordinal 99 of the interface it is built with, which no
/// member of the fixture's interfaces has, so `dispatch` settles each one
/// `Contract::UnknownInteraction` without calling the provider. `wake_on`
/// stores nothing: a test that counts wakes counts only the wakes the future
/// makes itself.
pub struct QueuedClaims {
    iface: InterfaceNo,
    counts: Rc<ClaimCounts>,
    /// `settle` answers this error instead of accepting.
    refusal: Option<SettleError>,
    /// Once no claim is left, `next_claim` fails with `ReadError::Detached`
    /// instead of answering `None`, so that `serve` resolves.
    fail_when_empty: bool,
    /// Every claim is presented as `ReadError::ShortClaim`, with arguments
    /// that fit no buffer, and never as `Ok(Some)`. As a runtime does, the
    /// double keeps the offered claim the next one until an accepted
    /// settlement takes it: a `next_claim` before that presents the same id
    /// again.
    oversized: bool,
    /// The id of the oversized claim offered and not yet settled.
    offered: Option<u64>,
}

/// What a [`QueuedClaims`] did, shared with the test while `serve` holds
/// the handler.
#[derive(Default)]
pub struct ClaimCounts {
    /// Claims not yet presented.
    pub waiting: Cell<usize>,
    /// Presentations so far, counted from `next_claim`'s `Ok(Some)` and its
    /// `ShortClaim`; an offered claim presented again counts again.
    pub taken: Cell<usize>,
    /// `settle` calls so far, accepted or not.
    pub settles: Cell<usize>,
}

impl QueuedClaims {
    /// A handler with `waiting` claims of interface `iface`, which accepts
    /// every settlement.
    pub fn new(iface: InterfaceNo, waiting: usize) -> Self {
        let counts = ClaimCounts::default();
        counts.waiting.set(waiting);
        QueuedClaims {
            iface,
            counts: Rc::new(counts),
            refusal: None,
            fail_when_empty: false,
            oversized: false,
            offered: None,
        }
    }

    /// The same, but every claim is presented as `ReadError::ShortClaim`
    /// rather than `Ok(Some)`: its arguments fit no buffer.
    pub fn oversized(iface: InterfaceNo, waiting: usize) -> Self {
        QueuedClaims {
            oversized: true,
            ..QueuedClaims::new(iface, waiting)
        }
    }

    /// The same as [`QueuedClaims::oversized`], but `settle` refuses every
    /// settlement with `refusal`, so the offered claim stays the next one.
    pub fn oversized_rejecting(iface: InterfaceNo, waiting: usize, refusal: SettleError) -> Self {
        QueuedClaims {
            refusal: Some(refusal),
            ..QueuedClaims::oversized(iface, waiting)
        }
    }

    /// The same, but `settle` rejects every settlement with
    /// `SettleError::UnknownClaim`.
    pub fn rejecting(iface: InterfaceNo, waiting: usize) -> Self {
        QueuedClaims {
            refusal: Some(SettleError::UnknownClaim),
            ..QueuedClaims::new(iface, waiting)
        }
    }

    /// The same, but once every claim was taken `next_claim` fails with
    /// `ReadError::Detached`, so that a `serve` future over it resolves.
    pub fn failing_when_empty(self) -> Self {
        QueuedClaims {
            fail_when_empty: true,
            ..self
        }
    }

    /// The counts, for the test to read while `serve` holds the handler.
    pub fn counts(&self) -> Rc<ClaimCounts> {
        Rc::clone(&self.counts)
    }
}

/// `QueuedClaims` reports the catalog of the generated fixture face, which
/// `serve` compares with its own and panics on a mismatch (ADR-0023 decision
/// 8). This module is reached from `tests/interaction_face.rs` and
/// `tests/stream_face.rs`, whose crate roots each hold that catalog as
/// `CATALOG`.
impl Attached for QueuedClaims {
    fn catalog(&self) -> &CatalogRef {
        &crate::CATALOG
    }
}

/// The double wraps no handle: it answers claims of its own. It carries the
/// encoding the generated fixture face encodes and decodes with, which is
/// FlatBuffers, the same one the `Loopback` handles of this module carry.
impl Encoded for QueuedClaims {
    type Encoding = ridl_rt::encoding::FlatBuffers;
}

impl Handler for QueuedClaims {
    fn serve(&mut self, _iface: InterfaceNo, _ords: &[Ordinal]) -> Result<(), ServeError> {
        Ok(())
    }

    fn next_claim(&mut self, _out: &mut [u8]) -> Result<Option<Claim>, ReadError> {
        if let Some(id) = self.offered {
            self.counts.taken.set(self.counts.taken.get() + 1);
            return Err(ReadError::ShortClaim {
                claim: ClaimId(id),
                needed: usize::MAX,
                trace: None,
            });
        }
        let waiting = self.counts.waiting.get();
        if waiting == 0 {
            return if self.fail_when_empty {
                Err(ReadError::Detached)
            } else {
                Ok(None)
            };
        }
        self.counts.waiting.set(waiting - 1);
        let taken = self.counts.taken.get() + 1;
        self.counts.taken.set(taken);
        if self.oversized {
            self.offered = Some(taken as u64);
            return Err(ReadError::ShortClaim {
                claim: ClaimId(taken as u64),
                needed: usize::MAX,
                trace: None,
            });
        }
        Ok(Some(Claim {
            id: ClaimId(taken as u64),
            iface: self.iface,
            ord: Ordinal(99),
            envelope: Envelope {
                stamp: Timestamp(0),
                seq: taken as u64,
            },
            trace: None,
            remaining: None,
            len: 0,
        }))
    }

    fn settle(
        &mut self,
        claim: ClaimId,
        _outcome: Result<&[u8], CallError>,
    ) -> Result<(), SettleError> {
        self.counts.settles.set(self.counts.settles.get() + 1);
        if let Some(refusal) = self.refusal {
            return Err(refusal);
        }
        if self.oversized {
            // An accepted settlement of the offered claim takes it; any
            // other id names no claim this double holds.
            if self.offered != Some(claim.0) {
                return Err(SettleError::UnknownClaim);
            }
            self.offered = None;
        }
        Ok(())
    }
}

impl Wakeable for QueuedClaims {
    fn wake_on(&self, _what: Interest, _waker: &Waker) {}
}

//! The six handle types and their port implementations.
//!
//! A **port role** is one port trait, and a runtime presents one handle type
//! per role rather than one type implementing them all (ADR-0021 decision 12).
//! The six here group eleven roles the way that decision derives the
//! threading split: the five roles with a `&mut self` method take a handle
//! each, and the six whose methods all take `&self` share one, because they
//! are exactly the roles several threads may hold at once. `Wakeable`, a
//! port trait outside the eleven roles, is on every handle, because each
//! handle wakes its own waiters, and the two stream extensions are on the
//! caller and the handler handle, beside the role each extends, and `SignalWake`
//! is on the reader handle. Every handle here
//! holds the same `Arc<Mutex<Store>>` and its own copy of the
//! [`CatalogRef`](ridl_rt::contract::CatalogRef) the runtime was built with,
//! so `Attached::catalog` can return a reference without reaching through the
//! lock. Every handle also carries the encoding its runtime's ports carry, as
//! the type parameter `E` it shares with [`Loopback`](crate::Loopback), and
//! implements `Encoded` with it; the parameter is a `PhantomData` field and
//! takes part in no method, because the bytes are opaque to this runtime.
//!
//! Every handle implements `Attached`, which every port trait but `Clock` and
//! `Wakeable` has as a supertrait, `Encoded`, and `Wakeable`. The table lists
//! what each handle adds to them, and the split follows the receiver of those
//! methods, as ADR-0021 decision 12 derives it:
//!
//! | Handle            | Port roles beside `Attached`, `Encoded` and `Wakeable`                                      | Kinds of key it stores                                                                     | Threading     |
//! | ----------------- | ------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------ | ------------- |
//! | [`ReaderHandle`]  | `Clock`, `SignalReader`, `FixedReader`, `ScannableSignals`, `CoherentSignals`, `SignalWake` | `Publish`, one waker for each task, per interface                                          | `Send + Sync` |
//! | [`WriterHandle`]  | `SignalWriter`                                                                              | none                                                                                       | `Send`        |
//! | [`SourceHandle`]  | `EventSource`                                                                               | `Event`, one waker                                                                         | `Send`        |
//! | [`SinkHandle`]    | `Clock`, `EventSink`, `EventRaiseAt`                                                        | none                                                                                       | `Send`        |
//! | [`CallerHandle`]  | `Clock`, `Caller`, `StreamCaller`                                                           | `Outcome` and `Stream`, kept with each call; `Slot`, one waker                             | `Send`        |
//! | [`HandlerHandle`] | `Handler`, `StreamHandler`                                                                  | `Claim`, one waker; `ClaimStream`, kept with each claim's call; one forget waker per claim | `Send`        |
//!
//! A handle stores a waker only under a kind of key one of its roles
//! observes. For `Publish` that is a set of wakers per interface, each one
//! woken once by the next commit that touches the interface, and a waker that
//! wakes the same task as a stored one is not stored again. For `Event` and
//! `Claim` that is one waker per kind, and a
//! change to any key of that kind wakes it (ADR-0021 decision 13). An
//! `Outcome` waker is per call: it is kept with its call, and no change but
//! that call's settlement, its `forget`, or the drop of the caller handle
//! that sent it wakes it; a displacement by another task does, as for every
//! kind. A caller stores one `Slot` waker, woken at once while a slot of the
//! call table is free, and otherwise by the next reclaim of a slot — a
//! `forget`, a settlement of a forgotten call, a caller handle's drop, or a
//! handler handle's drop while it holds a claim whose call was forgotten —
//! which wakes every other caller's `Slot` waker. A `Stream` waker is per
//! stream of a call and a `ClaimStream` waker per stream of a claim, each
//! kept with its call. A registration
//! under any other kind is woken at once, because nothing that handle could
//! read changes under it, and a stored waker would never be woken.
//!
//! Every method on the reader handle takes `&self`, so several threads may
//! read one store at once; every other handle carries a trait with a
//! `&mut self` method and is driven by one thread at a time. Neither property
//! is declared: both are derived by the compiler from the fields, and
//! `crates/ridl-loopback/src/lib.rs` asserts them at compile time.

use std::collections::BTreeMap;
use std::marker::PhantomData;
use std::sync::{Arc, Mutex, MutexGuard};
use std::task::Waker;

use ridl_rt::contract::{CatalogRef, InterfaceNo, Kind, Ordinal, StreamNo, Tolerance};
use ridl_rt::encoding::{Encoding, FlatBuffers};
use ridl_rt::error::{CallError, Contract};
use ridl_rt::port::{
    Attached, Caller, Changed, Claim, ClaimForget, ClaimId, Clock, CoherentSignals, Correlation,
    Encoded, EventRaiseAt, EventSink, EventSource, FixedReader, Handler, Interest, Pull, PushError,
    RaiseError, RawOccurrence, RawSample, ReadError, ScannableSignals, SendError, ServeError,
    SettleError, SignalReader, SignalWake, SignalWriter, StreamCaller, StreamHandler,
    SubscribeError, Wakeable, Watermark, WriteError, REPLY_STREAM,
};
use ridl_rt::sample::Timestamp;
use ridl_rt::trace::TraceContext;

use crate::store::{CallKind, Key, Side, Staged, Store};

/// The shared store, as every handle holds it.
pub(crate) type Shared = Arc<Mutex<Store>>;

/// Takes the one lock.
///
/// A panic while the lock is held poisons it. This runtime recovers the guard
/// rather than propagating the poison, because every critical section here is
/// a read or a write of the maps that leaves them well formed, and a poisoned
/// lock would otherwise turn one panic in one test into a panic in every later
/// port call over the same runtime.
pub(crate) fn lock(shared: &Shared) -> MutexGuard<'_, Store> {
    shared
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Takes the one lock, runs `f` with a list of wakers to wake, releases the
/// lock, and then wakes each waker `f` put on the list.
///
/// A waker runs code the runtime does not control — an executor's scheduling,
/// or a test's own — and that code may call a port method on this runtime. So
/// no waker is woken while the lock is held.
pub(crate) fn locked<R>(shared: &Shared, f: impl FnOnce(&mut Store, &mut Vec<Waker>) -> R) -> R {
    let mut wake = Vec::new();
    let result = {
        let mut store = lock(shared);
        f(&mut store, &mut wake)
    };
    for waker in wake {
        waker.wake();
    }
    result
}

/// `Wakeable` on a handle none of whose roles observes any key: every
/// registration is woken at once.
fn wake_at_once(waker: &Waker) {
    waker.wake_by_ref();
}

// ---------------------------------------------------------------------------
// The reader handle
// ---------------------------------------------------------------------------

/// The `&self` port roles: `Attached`, `Clock`, `SignalReader`,
/// `FixedReader`, and the three signal extensions.
///
/// It is `Send + Sync`, so several threads may hold one and read at once, and
/// a face that needs only `SignalReader` can be built over this handle
/// directly rather than over the aggregate: like every handle, it carries the
/// runtime's encoding `E`, which such a face reads from it.
pub struct ReaderHandle<E: Encoding = FlatBuffers> {
    shared: Shared,
    catalog: CatalogRef,
    encoding: PhantomData<E>,
}

impl<E: Encoding> ReaderHandle<E> {
    pub(crate) fn new(shared: Shared, catalog: CatalogRef) -> Self {
        ReaderHandle {
            shared,
            catalog,
            encoding: PhantomData,
        }
    }
}

impl<E: Encoding> Attached for ReaderHandle<E> {
    fn catalog(&self) -> &CatalogRef {
        &self.catalog
    }
}

impl<E: Encoding> Encoded for ReaderHandle<E> {
    type Encoding = E;
}

impl<E: Encoding> Clock for ReaderHandle<E> {
    fn now(&self) -> Timestamp {
        lock(&self.shared).now()
    }
}

impl<E: Encoding> Wakeable for ReaderHandle<E> {
    fn wake_on(&self, _: Interest, waker: &Waker) {
        wake_at_once(waker);
    }
}

impl<E: Encoding> SignalReader for ReaderHandle<E> {
    fn check_with(&self, iface: InterfaceNo, ord: Ordinal, check: ridl_rt::port::Check) {
        lock(&self.shared).check_with(iface, ord, check);
    }
    fn tolerance(&self, iface: InterfaceNo, ordinal: Ordinal) -> Tolerance {
        lock(&self.shared).tolerance(iface, ordinal)
    }
    fn read(
        &self,
        iface: InterfaceNo,
        ord: Ordinal,
        out: &mut [u8],
    ) -> Result<RawSample, ReadError> {
        lock(&self.shared).read(iface, ord, out)
    }
}

impl<E: Encoding> FixedReader for ReaderHandle<E> {
    fn read_fixed(
        &self,
        iface: InterfaceNo,
        ord: Ordinal,
        out: &mut [u8],
    ) -> Result<usize, ReadError> {
        lock(&self.shared).read_fixed(iface, ord, out)
    }
}

impl<E: Encoding> ScannableSignals for ReaderHandle<E> {
    fn generation(&self, iface: InterfaceNo) -> u64 {
        lock(&self.shared).generation(iface)
    }

    fn scan(&self, marks: &mut [Watermark], out: &mut [Changed]) -> usize {
        lock(&self.shared).scan(marks, out)
    }
}

impl<E: Encoding> CoherentSignals for ReaderHandle<E> {
    fn read_coherent(
        &self,
        iface: InterfaceNo,
        ords: &[Ordinal],
        out: &mut [u8],
        samples: &mut [RawSample],
    ) -> Result<usize, ReadError> {
        lock(&self.shared).read_coherent(iface, ords, out, samples)
    }
}

impl<E: Encoding> SignalWake for ReaderHandle<E> {
    fn wake_on_publish(&self, iface: InterfaceNo, waker: &Waker) {
        lock(&self.shared).wake_on_publish(iface, waker);
    }

    fn cancel_publish_wake(&self, iface: InterfaceNo, waker: &Waker) {
        lock(&self.shared).cancel_publish_wake(iface, waker);
    }
}

// ---------------------------------------------------------------------------
// The writer handle
// ---------------------------------------------------------------------------

/// The `SignalWriter` port role.
///
/// The staged changes and the per channel sequence counters live on the
/// handle, not in the store: staging is one provider's private state until its
/// `commit`, and a sequence number is assigned by the sender (ridl §3.1).
/// `set` reads the store once, for the signal's limit: a value longer than
/// it is refused with `WriteError::TooLarge { cap }` and not staged.
pub struct WriterHandle<E: Encoding = FlatBuffers> {
    shared: Shared,
    catalog: CatalogRef,
    staged: BTreeMap<Key, Staged>,
    seqs: BTreeMap<Key, u64>,
    encoding: PhantomData<E>,
}

impl<E: Encoding> WriterHandle<E> {
    pub(crate) fn new(shared: Shared, catalog: CatalogRef) -> Self {
        WriterHandle {
            shared,
            catalog,
            staged: BTreeMap::new(),
            seqs: BTreeMap::new(),
            encoding: PhantomData,
        }
    }
}

impl<E: Encoding> Attached for WriterHandle<E> {
    fn catalog(&self) -> &CatalogRef {
        &self.catalog
    }
}

impl<E: Encoding> Encoded for WriterHandle<E> {
    type Encoding = E;
}

impl<E: Encoding> SignalWriter for WriterHandle<E> {
    fn set(&mut self, iface: InterfaceNo, ord: Ordinal, bytes: &[u8]) -> Result<(), WriteError> {
        lock(&self.shared)
            .admit((iface, ord), Kind::Signal, bytes.len())
            .map_err(|cap| WriteError::TooLarge { cap })?;
        self.staged
            .insert((iface, ord), Staged::Set(bytes.to_vec()));
        Ok(())
    }

    fn invalidate(&mut self, iface: InterfaceNo, ord: Ordinal) -> Result<(), WriteError> {
        self.staged.insert((iface, ord), Staged::Invalidate);
        Ok(())
    }

    fn touch(&mut self, iface: InterfaceNo, ord: Ordinal) -> Result<(), WriteError> {
        // A touch re-affirms the current value. It stages one only when
        // nothing else is staged for the channel: a `set` or an `invalidate`
        // already staged is itself a publication, and a re-affirmation adds
        // nothing to it. Replacing one here would discard a value this writer
        // staged, which is not what `touch` means. A later `set` or
        // `invalidate` does replace a staged touch, because each is a newer
        // decision about the same channel.
        self.staged.entry((iface, ord)).or_insert(Staged::Touch);
        Ok(())
    }

    fn commit(&mut self) {
        locked(&self.shared, |store, wake| {
            store.commit(&mut self.staged, &mut self.seqs, wake);
        });
    }

    fn commit_interface(&mut self, iface: InterfaceNo) {
        // Split the staged entries before the lock is taken: the entries of
        // `iface` move out, and the entries of every other interface stay
        // staged, a `touch` among them. The publication itself is one locked
        // commit, so the store sees the entries of `iface` as one commit.
        let mut own: BTreeMap<Key, Staged> = {
            let (own, rest) = std::mem::take(&mut self.staged)
                .into_iter()
                .partition(|(key, _)| key.0 == iface);
            self.staged = rest;
            own
        };
        locked(&self.shared, |store, wake| {
            store.commit(&mut own, &mut self.seqs, wake);
        });
    }
}

impl<E: Encoding> Wakeable for WriterHandle<E> {
    fn wake_on(&self, _: Interest, waker: &Waker) {
        wake_at_once(waker);
    }
}

// ---------------------------------------------------------------------------
// The event handles
// ---------------------------------------------------------------------------

/// The `EventSource` port role: one subscription set and one queue, both in
/// the store under this handle's identity.
///
/// Each source handle receives its own copy of every occurrence raised while
/// it is subscribed, so two consumers of one event never consume each other's
/// occurrences.
pub struct SourceHandle<E: Encoding = FlatBuffers> {
    shared: Shared,
    catalog: CatalogRef,
    id: usize,
    encoding: PhantomData<E>,
}

impl<E: Encoding> SourceHandle<E> {
    pub(crate) fn new(shared: Shared, catalog: CatalogRef) -> Self {
        let id = lock(&shared).open_source();
        SourceHandle {
            shared,
            catalog,
            id,
            encoding: PhantomData,
        }
    }
}

/// The source's waker is dropped after the lock is released: it may be the
/// last reference to a task that owns another handle of this runtime, and
/// that handle's own `Drop` takes the lock.
impl<E: Encoding> Drop for SourceHandle<E> {
    fn drop(&mut self) {
        let waiters = lock(&self.shared).close_source(self.id);
        drop(waiters);
    }
}

impl<E: Encoding> Attached for SourceHandle<E> {
    fn catalog(&self) -> &CatalogRef {
        &self.catalog
    }
}

impl<E: Encoding> Encoded for SourceHandle<E> {
    type Encoding = E;
}

impl<E: Encoding> EventSource for SourceHandle<E> {
    fn subscribe(&mut self, iface: InterfaceNo, ords: &[Ordinal]) -> Result<(), SubscribeError> {
        lock(&self.shared).subscribe(self.id, iface, ords);
        Ok(())
    }

    fn unsubscribe(&mut self, iface: InterfaceNo, ords: &[Ordinal]) {
        lock(&self.shared).unsubscribe(self.id, iface, ords);
    }

    fn next(&mut self, out: &mut [u8]) -> Result<Option<RawOccurrence>, ReadError> {
        lock(&self.shared).next_event(self.id, out)
    }
}

/// Stores one `Event` waker, whatever interface it was registered under, woken
/// by any raise that queues an occurrence for this source.
impl<E: Encoding> Wakeable for SourceHandle<E> {
    fn wake_on(&self, what: Interest, waker: &Waker) {
        match what {
            Interest::Event(_) => locked(&self.shared, |store, wake| {
                store.wait_event(self.id, what, waker, wake);
            }),
            Interest::Outcome(_)
            | Interest::Slot
            | Interest::Claim(_)
            | Interest::Stream(..)
            | Interest::ClaimStream(..) => wake_at_once(waker),
        }
    }
}

/// The `EventSink` port role.
///
/// The sequence counters are the handle's own, one per event channel, for the
/// same reason the writer handle's are: ridl §3.1 scopes the number to the
/// channel and has the sender assign it. One counter for the whole handle
/// would make a consumer subscribed to some of this sink's events see a gap in
/// `seq` where nothing was lost, and `EventSource::next` states that a gap is
/// a loss. An occurrence longer than the event's limit is refused with
/// `RaiseError::TooLarge { cap }`, raised to no source, and draws no
/// sequence number.
pub struct SinkHandle<E: Encoding = FlatBuffers> {
    shared: Shared,
    catalog: CatalogRef,
    seqs: BTreeMap<Key, u64>,
    encoding: PhantomData<E>,
}

impl<E: Encoding> SinkHandle<E> {
    pub(crate) fn new(shared: Shared, catalog: CatalogRef) -> Self {
        SinkHandle {
            shared,
            catalog,
            seqs: BTreeMap::new(),
            encoding: PhantomData,
        }
    }
}

impl<E: Encoding> Attached for SinkHandle<E> {
    fn catalog(&self) -> &CatalogRef {
        &self.catalog
    }
}

impl<E: Encoding> Encoded for SinkHandle<E> {
    type Encoding = E;
}

impl<E: Encoding> EventSink for SinkHandle<E> {
    fn raise(
        &mut self,
        iface: InterfaceNo,
        ord: Ordinal,
        bytes: &[u8],
        trace: Option<TraceContext>,
    ) -> Result<(), RaiseError> {
        let seqs = &mut self.seqs;
        locked(&self.shared, |store, wake| {
            let seq = || {
                let counter = seqs.entry((iface, ord)).or_insert(0);
                *counter += 1;
                *counter
            };
            let now = store.now();
            store.raise(iface, ord, bytes, seq, trace, now, wake)
        })
    }
}

impl<E: Encoding> EventRaiseAt for SinkHandle<E> {
    fn raise_at(
        &mut self,
        iface: InterfaceNo,
        ord: Ordinal,
        bytes: &[u8],
        trace: Option<TraceContext>,
        stamp: Timestamp,
    ) -> Result<(), RaiseError> {
        let seqs = &mut self.seqs;
        locked(&self.shared, |store, wake| {
            let seq = || {
                let counter = seqs.entry((iface, ord)).or_insert(0);
                *counter += 1;
                *counter
            };
            store.raise(iface, ord, bytes, seq, trace, stamp, wake)
        })
    }
}

impl<E: Encoding> Clock for SinkHandle<E> {
    fn now(&self) -> Timestamp {
        lock(&self.shared).now()
    }
}

impl<E: Encoding> Wakeable for SinkHandle<E> {
    fn wake_on(&self, _: Interest, waker: &Waker) {
        wake_at_once(waker);
    }
}

// ---------------------------------------------------------------------------
// The call handles
// ---------------------------------------------------------------------------

/// The `Caller` port role.
///
/// One counter for the whole handle, not one per channel: on a call the scope
/// is the caller instance (ADR-0021 decision 5, and driftsys/ridl#308's own
/// report), so every call this caller sends draws from one sequence. That is
/// what keeps two callers on one provider from colliding. Arguments longer
/// than the member's limit are refused with `SendError::TooLarge { cap }`,
/// and, as with `Busy`, nothing is sent and no sequence number is drawn.
///
/// The call table is the runtime's, shared by every caller: with
/// [`Loopback::SLOTS`](crate::Loopback::SLOTS) calls holding a slot, a send
/// answers [`SendError::Busy`] and draws no sequence number, because nothing
/// was sent. A call holds its slot from the send until its `forget`, except
/// that a call forgotten after a handler claimed it keeps the slot until its
/// settlement.
pub struct CallerHandle<E: Encoding = FlatBuffers> {
    shared: Shared,
    catalog: CatalogRef,
    id: usize,
    next_seq: u64,
    encoding: PhantomData<E>,
}

impl<E: Encoding> CallerHandle<E> {
    pub(crate) fn new(shared: Shared, catalog: CatalogRef) -> Self {
        let id = lock(&shared).open_caller();
        CallerHandle {
            shared,
            catalog,
            id,
            next_seq: 0,
            encoding: PhantomData,
        }
    }

    /// Sends one call. The sequence number is drawn only when the table
    /// admits the call.
    fn send(
        &mut self,
        kind: CallKind,
        iface: InterfaceNo,
        ord: Ordinal,
        args: &[u8],
        trace: Option<TraceContext>,
    ) -> Result<Correlation, SendError> {
        let seq = self.next_seq + 1;
        let c = locked(&self.shared, |store, wake| {
            store.send(self.id, kind, (iface, ord), args, seq, trace, wake)
        })?;
        self.next_seq = seq;
        Ok(c)
    }
}

/// A dropped caller's `Slot` waker leaves the store, and every call it sent
/// and did not forget is forgotten, so its slot comes back. The waker is
/// dropped after the lock is released, as the source's is.
impl<E: Encoding> Drop for CallerHandle<E> {
    fn drop(&mut self) {
        let waiters = locked(&self.shared, |store, wake| {
            store.close_caller(self.id, wake)
        });
        drop(waiters);
    }
}

impl<E: Encoding> Attached for CallerHandle<E> {
    fn catalog(&self) -> &CatalogRef {
        &self.catalog
    }
}

impl<E: Encoding> Encoded for CallerHandle<E> {
    type Encoding = E;
}

/// The caller reads the runtime's one clock, so a generated async `Client`
/// can compute a call's deadline over this handle alone.
impl<E: Encoding> Clock for CallerHandle<E> {
    fn now(&self) -> Timestamp {
        lock(&self.shared).now()
    }
}

/// Stores one `Outcome` waker per call, kept with the call and woken by its
/// settlement, its `forget`, the drop of this handle, or a displacement by
/// another task. Stores one `Slot` waker, woken at once while a slot is free
/// and otherwise by the next reclaim. Stores one `Stream` waker per stream of
/// a call, kept with the call and woken by a chunk or the end the provider
/// pushes, an abort, a freed window, the call's settlement, its `forget`, and
/// the drop of the handler that settled it.
impl<E: Encoding> Wakeable for CallerHandle<E> {
    fn wake_on(&self, what: Interest, waker: &Waker) {
        match what {
            Interest::Outcome(c) => locked(&self.shared, |store, wake| {
                store.wait_outcome(c, waker, wake);
            }),
            Interest::Slot => locked(&self.shared, |store, wake| {
                store.wait_slot(self.id, waker, wake);
            }),
            Interest::Stream(c, s) => locked(&self.shared, |store, wake| {
                store.wait_stream(c, s, waker, wake);
            }),
            Interest::Event(_) | Interest::Claim(_) | Interest::ClaimStream(..) => {
                wake_at_once(waker)
            }
        }
    }
}

/// The calling side of a call's streams. The reply stream is the provider's
/// to push and this side's to pull, and a stream parameter the other way
/// round; a push, an end or a pull from the wrong side, and any operation on
/// a correlation the table does not hold or that was forgotten, answers
/// `Contract::UnknownInteraction`.
impl<E: Encoding> StreamCaller for CallerHandle<E> {
    fn pull(&mut self, c: Correlation, s: StreamNo, out: &mut [u8]) -> Result<Pull, ReadError> {
        locked(&self.shared, |store, wake| {
            if s == REPLY_STREAM {
                store.expire_before_reply(c, wake);
            }
            let slot = store
                .caller_slot(c)
                .ok_or(ReadError::Contract(Contract::UnknownInteraction))?;
            store.pull(slot, Side::Caller, s, out, wake)
        })
    }

    fn push(&mut self, c: Correlation, s: StreamNo, chunk: &[u8]) -> Result<usize, PushError> {
        locked(&self.shared, |store, wake| {
            let slot = store.caller_slot(c).ok_or(UNKNOWN)?;
            store.push(slot, Side::Caller, s, chunk, wake)
        })
    }

    fn end(&mut self, c: Correlation, s: StreamNo) -> Result<(), PushError> {
        locked(&self.shared, |store, wake| {
            let slot = store.caller_slot(c).ok_or(UNKNOWN)?;
            store.end(slot, Side::Caller, s, wake)
        })
    }

    fn abort(&mut self, c: Correlation, s: StreamNo, e: CallError) -> Result<(), PushError> {
        locked(&self.shared, |store, wake| {
            let slot = store.caller_slot(c).ok_or(UNKNOWN)?;
            store.abort(slot, Side::Caller, s, e, wake)
        })
    }
}

/// The push error of an operation on a call or a claim the store does not
/// hold.
const UNKNOWN: PushError = PushError::Contract(Contract::UnknownInteraction);

impl<E: Encoding> Caller for CallerHandle<E> {
    fn command(
        &mut self,
        iface: InterfaceNo,
        ord: Ordinal,
        args: &[u8],
        trace: Option<TraceContext>,
    ) -> Result<Correlation, SendError> {
        self.send(CallKind::Command, iface, ord, args, trace)
    }

    fn query(
        &mut self,
        iface: InterfaceNo,
        ord: Ordinal,
        args: &[u8],
        trace: Option<TraceContext>,
    ) -> Result<Correlation, SendError> {
        self.send(CallKind::Query, iface, ord, args, trace)
    }

    fn ack(&mut self, c: Correlation) -> Option<Result<(), CallError>> {
        locked(&self.shared, |store, wake| store.ack(c, wake))
    }

    fn reply(
        &mut self,
        c: Correlation,
        out: &mut [u8],
    ) -> Result<Option<Result<usize, CallError>>, ReadError> {
        locked(&self.shared, |store, wake| store.reply(c, out, wake))
    }

    fn forget(&mut self, c: Correlation) {
        locked(&self.shared, |store, wake| store.forget(c, wake));
    }

    fn expire_at(&mut self, c: Correlation, deadline: Timestamp) {
        lock(&self.shared).expire_at(c, deadline);
    }
}

/// The `Handler` port role.
///
/// A handler that has served nothing is presented every call waiting in the
/// store. Behind a port that a `NodeSource` opened for one interface, it is
/// presented only the calls of that interface and its nested instances. Once it
/// has served anything, it is presented only the members it served, and another
/// handler's calls stay waiting for that handler. A claim belongs to the
/// handler it was presented to, so another handler's `settle` of it answers
/// [`SettleError::UnknownClaim`].
///
/// The empty set meaning no filter is a deliberate deviation from
/// [`Handler::serve`], which says delivery starts at the members listed. The
/// generated `dispatch` never calls `serve`
/// (`crates/ridl-backend-rust/src/face/dispatch.rs`), so a handler that always filtered
/// would be presented nothing at all by it. `serve` with an empty slice
/// records nothing and so leaves the handler unfiltered, the same as never
/// having called it. [`served`](HandlerHandle::served) reads the set back.
///
/// The served set is kept twice: here, for `served` to return a slice, and in
/// the store, where `next_claim` filters by it and a caller's send reads it to
/// know which handler to wake. `serve` is the one method that changes it, and
/// it changes both.
pub struct HandlerHandle<E: Encoding = FlatBuffers> {
    shared: Shared,
    catalog: CatalogRef,
    id: usize,
    served: Vec<Key>,
    encoding: PhantomData<E>,
}

impl<E: Encoding> HandlerHandle<E> {
    pub(crate) fn new(shared: Shared, catalog: CatalogRef) -> Self {
        let id = lock(&shared).open_handler();
        HandlerHandle {
            shared,
            catalog,
            id,
            served: Vec::new(),
            encoding: PhantomData,
        }
    }

    /// Until this handler serves a member, presents it only the calls of
    /// `interfaces`.
    #[cfg(feature = "node")]
    pub(crate) fn scope(&self, interfaces: Vec<InterfaceNo>) {
        lock(&self.shared).scope_handler(self.id, interfaces);
    }

    /// The members `serve` was called with, in the order they were served,
    /// with no duplicate.
    #[must_use]
    pub fn served(&self) -> &[(InterfaceNo, Ordinal)] {
        &self.served
    }
}

/// A claim this handler has taken and not settled returns to the waiting
/// calls, and every handler that serves its member is woken. A claim it was
/// only offered, through `ReadError::ShortClaim`, never left the waiting calls,
/// so it is neither re-inserted nor woken for (driftsys/ridl#569). A claim whose
/// call the caller forgot is withdrawn instead: its slot is reclaimed, and no
/// handler is presented it again or woken for it. A taken claim on which this
/// handler moved a stream is not returned: its unfinished streams stop with
/// `Transport::Interrupted` and the call settles with that error. The
/// handler's waker is dropped after the lock is released, as the source's is.
impl<E: Encoding> Drop for HandlerHandle<E> {
    fn drop(&mut self) {
        let waiters = locked(&self.shared, |store, wake| {
            store.close_handler(self.id, wake)
        });
        drop(waiters);
    }
}

impl<E: Encoding> Attached for HandlerHandle<E> {
    fn catalog(&self) -> &CatalogRef {
        &self.catalog
    }
}

impl<E: Encoding> Encoded for HandlerHandle<E> {
    type Encoding = E;
}

impl<E: Encoding> Handler for HandlerHandle<E> {
    fn serve(&mut self, iface: InterfaceNo, ords: &[Ordinal]) -> Result<(), ServeError> {
        for ord in ords {
            if !self.served.contains(&(iface, *ord)) {
                self.served.push((iface, *ord));
            }
        }
        locked(&self.shared, |store, wake| {
            store.serve(self.id, iface, ords, wake);
        });
        Ok(())
    }

    fn next_claim(&mut self, out: &mut [u8]) -> Result<Option<Claim>, ReadError> {
        lock(&self.shared).next_claim(self.id, out)
    }

    fn settle(
        &mut self,
        claim: ClaimId,
        outcome: Result<&[u8], CallError>,
    ) -> Result<(), SettleError> {
        locked(&self.shared, |store, wake| {
            store.settle(self.id, claim, outcome, wake)
        })
    }
}

/// Stores one `Claim` waker, whatever interface it was registered under, woken
/// by a send of a member this handler serves, by a `serve` that admits a call
/// already waiting, or by another handler's drop that returns a claim this
/// handler serves. Stores one `ClaimStream` waker per stream of a claim, kept
/// with the claim's call and woken by a chunk or the end the caller pushes,
/// an abort, a freed window, the caller's `forget` and a settlement that
/// releases a stream parameter.
impl<E: Encoding> Wakeable for HandlerHandle<E> {
    fn wake_on(&self, what: Interest, waker: &Waker) {
        match what {
            Interest::Claim(_) => locked(&self.shared, |store, wake| {
                store.wait_claim(self.id, what, waker, wake);
            }),
            Interest::ClaimStream(claim, s) => locked(&self.shared, |store, wake| {
                store.wait_claim_stream(self.id, claim, s, waker, wake);
            }),
            Interest::Outcome(_) | Interest::Slot | Interest::Event(_) | Interest::Stream(..) => {
                wake_at_once(waker)
            }
        }
    }
}

/// The providing side of a call's streams, by the claim this handler was
/// presented: a claim it holds, or one it settled whose call the caller has
/// not forgotten yet. Except for `claim_forget` and `wake_on_claim_forget`,
/// any other claim, and a push, an end or a pull from the wrong side, answers
/// `Contract::UnknownInteraction`.
impl<E: Encoding> StreamHandler for HandlerHandle<E> {
    fn claim_forget(&self, claim: ClaimId) -> ClaimForget {
        lock(&self.shared).claim_forget(claim)
    }

    fn wake_on_claim_forget(&self, claim: ClaimId, waker: &Waker) {
        locked(&self.shared, |store, wake| {
            store.wait_claim_forget(claim, waker, wake)
        });
    }

    fn pull_claim(
        &mut self,
        claim: ClaimId,
        s: StreamNo,
        out: &mut [u8],
    ) -> Result<Pull, ReadError> {
        locked(&self.shared, |store, wake| {
            let slot = store
                .claim_slot(self.id, claim)
                .ok_or(ReadError::Contract(Contract::UnknownInteraction))?;
            store.pull(slot, Side::Provider, s, out, wake)
        })
    }

    fn push_claim(
        &mut self,
        claim: ClaimId,
        s: StreamNo,
        chunk: &[u8],
    ) -> Result<usize, PushError> {
        locked(&self.shared, |store, wake| {
            let slot = store.claim_slot(self.id, claim).ok_or(UNKNOWN)?;
            store.push(slot, Side::Provider, s, chunk, wake)
        })
    }

    fn end_claim(&mut self, claim: ClaimId, s: StreamNo) -> Result<(), PushError> {
        locked(&self.shared, |store, wake| {
            store.end_claim(self.id, claim, s, wake)
        })
    }

    fn abort_claim(&mut self, claim: ClaimId, s: StreamNo, e: CallError) -> Result<(), PushError> {
        locked(&self.shared, |store, wake| {
            store.abort_claim(self.id, claim, s, e, wake)
        })
    }
}

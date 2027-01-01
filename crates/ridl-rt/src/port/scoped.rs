use super::*;
use crate::contract::{Interface, NestedInstance};

/// The operations available on a scoped port.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// Reads, subscriptions and calls.
    Consumer,
    /// Publications and call handling.
    Provider,
}

/// A port for one interface, its nested instances and one side.
///
/// The runtime first verifies the interface, then gives this wrapper a handle
/// of its own: one that no other code uses, and that has served and subscribed
/// to nothing yet. The wrapper reports the program's catalog for the generated
/// binding check. It performs no hash comparison.
///
/// An operation that names an interface is forwarded only for this interface
/// and its instances, and only on its side. A wake interest in an event or a
/// claim is the exception: its interface is checked, its side is not. An
/// operation that names no interface, such as a commit, a settlement or an
/// operation by correlation, checks only the side, because only the handle knows which calls and staged writes
/// it affects. [`Clock::now`] and the wake interests that name no interface
/// are forwarded on both sides.
///
/// [`EventSource::next`] skips an occurrence of another interface.
/// [`Handler::next_claim`] settles a claim of another interface with
/// [`Contract::UnknownInteraction`], so that its caller can finish, and reads
/// the next one. Neither returns the bytes it skipped. When the settlement fails
/// and the claim may still be open, `next_claim` reports
/// [`ReadError::Detached`], and the runtime must close the handle.
///
/// [`ReadError::Short`] and [`ReadError::ShortClaim`] are forwarded as they
/// are: they name no interface, so the wrapper cannot tell a foreign entry from
/// one of its own until the caller retries with enough space. A handle that has
/// served and subscribed only through this wrapper holds no foreign entry. A
/// port may present every waiting call to a handler that has served nothing,
/// so call [`Handler::serve`] before [`Handler::next_claim`], as the generated
/// `serve` does.
pub struct ScopedPort<P> {
    inner: P,
    side: Side,
    catalog: &'static CatalogRef,
    number: InterfaceNo,
    nested: &'static [NestedInstance],
}

impl<P> ScopedPort<P> {
    /// Restricts this handle to the specified side of `I`.
    pub fn new<I: Interface>(inner: P, side: Side) -> Self {
        Self {
            inner,
            side,
            catalog: I::CATALOG,
            number: I::NUMBER,
            nested: I::NESTED,
        }
    }

    fn allows(&self, iface: InterfaceNo) -> bool {
        iface == self.number || self.nested.iter().any(|entry| entry.number == iface)
    }
}

impl<P: Attached> Attached for ScopedPort<P> {
    fn catalog(&self) -> &CatalogRef {
        self.catalog
    }
}

impl<P: Encoded> Encoded for ScopedPort<P> {
    type Encoding = P::Encoding;
}

impl<P: Clock> Clock for ScopedPort<P> {
    fn now(&self) -> Timestamp {
        self.inner.now()
    }
}

impl<P: SignalReader> SignalReader for ScopedPort<P> {
    fn check_with(&self, iface: InterfaceNo, ord: Ordinal, check: Check) {
        if self.side != Side::Consumer || !self.allows(iface) {
            return;
        }
        self.inner.check_with(iface, ord, check);
    }
    fn tolerance(&self, iface: InterfaceNo, ordinal: Ordinal) -> Tolerance {
        if self.side != Side::Consumer || !self.allows(iface) {
            return Tolerance::EXACT;
        }
        self.inner.tolerance(iface, ordinal)
    }
    fn read(
        &self,
        iface: InterfaceNo,
        ord: Ordinal,
        out: &mut [u8],
    ) -> Result<RawSample, ReadError> {
        if self.side != Side::Consumer || !self.allows(iface) {
            return Err(ReadError::Contract(Contract::UnknownInteraction));
        }
        self.inner.read(iface, ord, out)
    }
}

impl<P: SignalWriter> SignalWriter for ScopedPort<P> {
    fn set(&mut self, iface: InterfaceNo, ord: Ordinal, bytes: &[u8]) -> Result<(), WriteError> {
        if self.side != Side::Provider || !self.allows(iface) {
            return Err(WriteError::Contract(Contract::UnknownInteraction));
        }
        self.inner.set(iface, ord, bytes)
    }
    fn invalidate(&mut self, iface: InterfaceNo, ord: Ordinal) -> Result<(), WriteError> {
        if self.side != Side::Provider || !self.allows(iface) {
            return Err(WriteError::Contract(Contract::UnknownInteraction));
        }
        self.inner.invalidate(iface, ord)
    }
    fn touch(&mut self, iface: InterfaceNo, ord: Ordinal) -> Result<(), WriteError> {
        if self.side != Side::Provider || !self.allows(iface) {
            return Err(WriteError::Contract(Contract::UnknownInteraction));
        }
        self.inner.touch(iface, ord)
    }
    fn commit(&mut self) {
        if self.side != Side::Provider {
            return;
        }
        self.inner.commit();
    }
    fn commit_interface(&mut self, iface: InterfaceNo) {
        if self.side != Side::Provider || !self.allows(iface) {
            return;
        }
        self.inner.commit_interface(iface);
    }
}

impl<P: EventSource> EventSource for ScopedPort<P> {
    fn subscribe(&mut self, iface: InterfaceNo, ords: &[Ordinal]) -> Result<(), SubscribeError> {
        if self.side != Side::Consumer || !self.allows(iface) {
            return Err(SubscribeError::Contract(Contract::UnknownInteraction));
        }
        self.inner.subscribe(iface, ords)
    }
    fn unsubscribe(&mut self, iface: InterfaceNo, ords: &[Ordinal]) {
        if self.side != Side::Consumer || !self.allows(iface) {
            return;
        }
        self.inner.unsubscribe(iface, ords);
    }
    fn next(&mut self, out: &mut [u8]) -> Result<Option<RawOccurrence>, ReadError> {
        if self.side != Side::Consumer {
            return Err(ReadError::Contract(Contract::UnknownInteraction));
        }
        // Each turn takes one entry off the queue.
        while let Some(item) = self.inner.next(out)? {
            if self.allows(item.iface) {
                return Ok(Some(item));
            }
            out.fill(0);
        }
        Ok(None)
    }
}

impl<P: EventSink> EventSink for ScopedPort<P> {
    fn raise(
        &mut self,
        iface: InterfaceNo,
        ord: Ordinal,
        bytes: &[u8],
        trace: Option<TraceContext>,
    ) -> Result<(), RaiseError> {
        if self.side != Side::Provider || !self.allows(iface) {
            return Err(RaiseError::Contract(Contract::UnknownInteraction));
        }
        self.inner.raise(iface, ord, bytes, trace)
    }
}

impl<P: EventRaiseAt> EventRaiseAt for ScopedPort<P> {
    fn raise_at(
        &mut self,
        iface: InterfaceNo,
        ord: Ordinal,
        bytes: &[u8],
        trace: Option<TraceContext>,
        stamp: Timestamp,
    ) -> Result<(), RaiseError> {
        if self.side != Side::Provider || !self.allows(iface) {
            return Err(RaiseError::Contract(Contract::UnknownInteraction));
        }
        self.inner.raise_at(iface, ord, bytes, trace, stamp)
    }
}

impl<P: Caller> Caller for ScopedPort<P> {
    fn command(
        &mut self,
        iface: InterfaceNo,
        ord: Ordinal,
        args: &[u8],
        trace: Option<TraceContext>,
    ) -> Result<Correlation, SendError> {
        if self.side != Side::Consumer || !self.allows(iface) {
            return Err(SendError::Contract(Contract::UnknownInteraction));
        }
        self.inner.command(iface, ord, args, trace)
    }
    fn query(
        &mut self,
        iface: InterfaceNo,
        ord: Ordinal,
        args: &[u8],
        trace: Option<TraceContext>,
    ) -> Result<Correlation, SendError> {
        if self.side != Side::Consumer || !self.allows(iface) {
            return Err(SendError::Contract(Contract::UnknownInteraction));
        }
        self.inner.query(iface, ord, args, trace)
    }
    fn ack(&mut self, c: Correlation) -> Option<Result<(), CallError>> {
        if self.side != Side::Consumer {
            return Some(Err(CallError::Contract(Contract::UnknownInteraction)));
        }
        self.inner.ack(c)
    }
    fn reply(
        &mut self,
        c: Correlation,
        out: &mut [u8],
    ) -> Result<Option<Result<usize, CallError>>, ReadError> {
        if self.side != Side::Consumer {
            return Ok(Some(Err(CallError::Contract(Contract::UnknownInteraction))));
        }
        self.inner.reply(c, out)
    }
    fn forget(&mut self, c: Correlation) {
        if self.side != Side::Consumer {
            return;
        }
        self.inner.forget(c);
    }
    fn expire_at(&mut self, c: Correlation, deadline: Timestamp) {
        if self.side != Side::Consumer {
            return;
        }
        self.inner.expire_at(c, deadline);
    }
}

impl<P: Handler> Handler for ScopedPort<P> {
    fn serve(&mut self, iface: InterfaceNo, ords: &[Ordinal]) -> Result<(), ServeError> {
        if self.side != Side::Provider || !self.allows(iface) {
            return Err(ServeError::Contract(Contract::UnknownInteraction));
        }
        self.inner.serve(iface, ords)
    }
    fn next_claim(&mut self, out: &mut [u8]) -> Result<Option<Claim>, ReadError> {
        if self.side != Side::Provider {
            return Err(ReadError::Contract(Contract::UnknownInteraction));
        }
        // Each turn takes one claim off the queue.
        while let Some(item) = self.inner.next_claim(out)? {
            if self.allows(item.iface) {
                return Ok(Some(item));
            }
            out.fill(0);
            let reason = Err(CallError::Contract(Contract::UnknownInteraction));
            match self.inner.settle(item.id, reason) {
                Ok(()) | Err(SettleError::UnknownClaim) => {}
                Err(_) => return Err(ReadError::Detached),
            }
        }
        Ok(None)
    }
    fn settle(
        &mut self,
        claim: ClaimId,
        outcome: Result<&[u8], CallError>,
    ) -> Result<(), SettleError> {
        if self.side != Side::Provider {
            return Err(SettleError::UnknownClaim);
        }
        self.inner.settle(claim, outcome)
    }
}

impl<P: StreamCaller> StreamCaller for ScopedPort<P> {
    fn pull(&mut self, c: Correlation, s: StreamNo, out: &mut [u8]) -> Result<Pull, ReadError> {
        if self.side != Side::Consumer {
            return Err(ReadError::Contract(Contract::UnknownInteraction));
        }
        self.inner.pull(c, s, out)
    }
    fn push(&mut self, c: Correlation, s: StreamNo, chunk: &[u8]) -> Result<usize, PushError> {
        if self.side != Side::Consumer {
            return Err(PushError::Contract(Contract::UnknownInteraction));
        }
        self.inner.push(c, s, chunk)
    }
    fn end(&mut self, c: Correlation, s: StreamNo) -> Result<(), PushError> {
        if self.side != Side::Consumer {
            return Err(PushError::Contract(Contract::UnknownInteraction));
        }
        self.inner.end(c, s)
    }
    fn abort(&mut self, c: Correlation, s: StreamNo, e: CallError) -> Result<(), PushError> {
        if self.side != Side::Consumer {
            return Err(PushError::Contract(Contract::UnknownInteraction));
        }
        self.inner.abort(c, s, e)
    }
}

impl<P: StreamHandler> StreamHandler for ScopedPort<P> {
    fn claim_forget(&self, claim: ClaimId) -> ClaimForget {
        if self.side != Side::Provider {
            return ClaimForget::Forgotten;
        }
        self.inner.claim_forget(claim)
    }
    fn wake_on_claim_forget(&self, claim: ClaimId, waker: &Waker) {
        if self.side != Side::Provider {
            return;
        }
        self.inner.wake_on_claim_forget(claim, waker)
    }
    fn pull_claim(
        &mut self,
        claim: ClaimId,
        s: StreamNo,
        out: &mut [u8],
    ) -> Result<Pull, ReadError> {
        if self.side != Side::Provider {
            return Err(ReadError::Contract(Contract::UnknownInteraction));
        }
        self.inner.pull_claim(claim, s, out)
    }
    fn push_claim(
        &mut self,
        claim: ClaimId,
        s: StreamNo,
        chunk: &[u8],
    ) -> Result<usize, PushError> {
        if self.side != Side::Provider {
            return Err(PushError::Contract(Contract::UnknownInteraction));
        }
        self.inner.push_claim(claim, s, chunk)
    }
    fn end_claim(&mut self, claim: ClaimId, s: StreamNo) -> Result<(), PushError> {
        if self.side != Side::Provider {
            return Err(PushError::Contract(Contract::UnknownInteraction));
        }
        self.inner.end_claim(claim, s)
    }
    fn abort_claim(&mut self, claim: ClaimId, s: StreamNo, e: CallError) -> Result<(), PushError> {
        if self.side != Side::Provider {
            return Err(PushError::Contract(Contract::UnknownInteraction));
        }
        self.inner.abort_claim(claim, s, e)
    }
}

impl<P: FixedReader> FixedReader for ScopedPort<P> {
    fn read_fixed(
        &self,
        iface: InterfaceNo,
        ord: Ordinal,
        out: &mut [u8],
    ) -> Result<usize, ReadError> {
        if self.side != Side::Consumer || !self.allows(iface) {
            return Err(ReadError::Contract(Contract::UnknownInteraction));
        }
        self.inner.read_fixed(iface, ord, out)
    }
}

impl<P: ScannableSignals> ScannableSignals for ScopedPort<P> {
    fn generation(&self, iface: InterfaceNo) -> u64 {
        if self.side != Side::Consumer || !self.allows(iface) {
            return 0;
        }
        self.inner.generation(iface)
    }
    fn scan(&self, marks: &mut [Watermark], out: &mut [Changed]) -> usize {
        if self.side != Side::Consumer || marks.iter().any(|mark| !self.allows(mark.iface)) {
            return 0;
        }
        self.inner.scan(marks, out)
    }
}

impl<P: CoherentSignals> CoherentSignals for ScopedPort<P> {
    fn read_coherent(
        &self,
        iface: InterfaceNo,
        ords: &[Ordinal],
        out: &mut [u8],
        samples: &mut [RawSample],
    ) -> Result<usize, ReadError> {
        if self.side != Side::Consumer || !self.allows(iface) {
            return Err(ReadError::Contract(Contract::UnknownInteraction));
        }
        self.inner.read_coherent(iface, ords, out, samples)
    }
}

impl<P: SignalWake> SignalWake for ScopedPort<P> {
    fn wake_on_publish(&self, iface: InterfaceNo, waker: &Waker) {
        if self.side != Side::Consumer || !self.allows(iface) {
            return;
        }
        self.inner.wake_on_publish(iface, waker);
    }
    fn cancel_publish_wake(&self, iface: InterfaceNo, waker: &Waker) {
        if self.side != Side::Consumer || !self.allows(iface) {
            return;
        }
        self.inner.cancel_publish_wake(iface, waker);
    }
}

impl<P: Wakeable> Wakeable for ScopedPort<P> {
    fn wake_on(&self, what: Interest, waker: &Waker) {
        match what {
            Interest::Event(iface) | Interest::Claim(iface) => {
                if self.allows(iface) {
                    self.inner.wake_on(what, waker);
                }
            }
            Interest::Outcome(_)
            | Interest::Slot
            | Interest::Stream(..)
            | Interest::ClaimStream(..) => {
                self.inner.wake_on(what, waker);
            }
        }
    }
}

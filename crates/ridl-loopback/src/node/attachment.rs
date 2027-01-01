//! Restricted port delegation for a descriptor attachment.
use super::Reservation;
use crate::Loopback;
use ridl_rt::contract::{CatalogRef, InterfaceNo, Ordinal, Tolerance};
use ridl_rt::encoding::FlatBuffers;
use ridl_rt::error::CallError;
use ridl_rt::port::*;
use ridl_rt::sample::Timestamp;
use ridl_rt::trace::TraceContext;
use std::task::Waker;

/// One reserved identity and its ports for one granted catalog.
/// No raw handles can be extracted or duplicated. A listener can read,
/// subscribe and call, but cannot publish, raise, serve or take a claim. A
/// port for one interface permits only the operations of its interface and
/// side, for a listener too.
pub struct Attachment {
    pub(super) ports: Ports,
    pub(super) _reservation: Reservation,
    pub(super) listener: bool,
}

pub(super) enum Ports {
    Plain(Loopback),
    Scoped(ScopedPort<Loopback>),
}

// Keep listener checks outside the choice of port.
macro_rules! delegate {
    ($ports:expr, $method:ident($($arg:expr),*)) => {
        match $ports {
            Ports::Plain(port) => port.$method($($arg),*),
            Ports::Scoped(port) => port.$method($($arg),*),
        }
    };
}

impl Attached for Attachment {
    fn catalog(&self) -> &CatalogRef {
        delegate!(&self.ports, catalog())
    }
}

impl Encoded for Attachment {
    type Encoding = FlatBuffers;
}

impl Clock for Attachment {
    fn now(&self) -> Timestamp {
        delegate!(&self.ports, now())
    }
}

impl SignalReader for Attachment {
    fn check_with(&self, iface: InterfaceNo, ord: Ordinal, check: ridl_rt::port::Check) {
        delegate!(&self.ports, check_with(iface, ord, check));
    }
    fn tolerance(&self, iface: InterfaceNo, ordinal: Ordinal) -> Tolerance {
        delegate!(&self.ports, tolerance(iface, ordinal))
    }
    fn read(
        &self,
        iface: InterfaceNo,
        ord: Ordinal,
        out: &mut [u8],
    ) -> Result<RawSample, ReadError> {
        delegate!(&self.ports, read(iface, ord, out))
    }
}

impl FixedReader for Attachment {
    fn read_fixed(
        &self,
        iface: InterfaceNo,
        ord: Ordinal,
        out: &mut [u8],
    ) -> Result<usize, ReadError> {
        delegate!(&self.ports, read_fixed(iface, ord, out))
    }
}

impl ScannableSignals for Attachment {
    fn generation(&self, iface: InterfaceNo) -> u64 {
        delegate!(&self.ports, generation(iface))
    }

    fn scan(&self, marks: &mut [Watermark], out: &mut [Changed]) -> usize {
        delegate!(&self.ports, scan(marks, out))
    }
}

impl CoherentSignals for Attachment {
    fn read_coherent(
        &self,
        iface: InterfaceNo,
        ords: &[Ordinal],
        out: &mut [u8],
        samples: &mut [RawSample],
    ) -> Result<usize, ReadError> {
        delegate!(&self.ports, read_coherent(iface, ords, out, samples))
    }
}

impl SignalWake for Attachment {
    fn wake_on_publish(&self, iface: InterfaceNo, waker: &Waker) {
        delegate!(&self.ports, wake_on_publish(iface, waker));
    }

    fn cancel_publish_wake(&self, iface: InterfaceNo, waker: &Waker) {
        delegate!(&self.ports, cancel_publish_wake(iface, waker));
    }
}

impl SignalWriter for Attachment {
    fn set(&mut self, iface: InterfaceNo, ord: Ordinal, bytes: &[u8]) -> Result<(), WriteError> {
        if self.listener {
            return Err(WriteError::NotOwner);
        }
        delegate!(&mut self.ports, set(iface, ord, bytes))
    }

    fn invalidate(&mut self, iface: InterfaceNo, ord: Ordinal) -> Result<(), WriteError> {
        if self.listener {
            return Err(WriteError::NotOwner);
        }
        delegate!(&mut self.ports, invalidate(iface, ord))
    }

    fn touch(&mut self, iface: InterfaceNo, ord: Ordinal) -> Result<(), WriteError> {
        if self.listener {
            return Err(WriteError::NotOwner);
        }
        delegate!(&mut self.ports, touch(iface, ord))
    }

    fn commit(&mut self) {
        if !self.listener {
            delegate!(&mut self.ports, commit());
        }
    }

    fn commit_interface(&mut self, iface: InterfaceNo) {
        if !self.listener {
            delegate!(&mut self.ports, commit_interface(iface));
        }
    }
}

impl EventSource for Attachment {
    fn subscribe(&mut self, iface: InterfaceNo, ords: &[Ordinal]) -> Result<(), SubscribeError> {
        delegate!(&mut self.ports, subscribe(iface, ords))
    }

    fn unsubscribe(&mut self, iface: InterfaceNo, ords: &[Ordinal]) {
        delegate!(&mut self.ports, unsubscribe(iface, ords));
    }

    fn next(&mut self, out: &mut [u8]) -> Result<Option<RawOccurrence>, ReadError> {
        delegate!(&mut self.ports, next(out))
    }
}

impl EventSink for Attachment {
    fn raise(
        &mut self,
        iface: InterfaceNo,
        ord: Ordinal,
        bytes: &[u8],
        trace: Option<TraceContext>,
    ) -> Result<(), RaiseError> {
        if self.listener {
            return Err(RaiseError::NotOwner);
        }
        delegate!(&mut self.ports, raise(iface, ord, bytes, trace))
    }
}

impl EventRaiseAt for Attachment {
    fn raise_at(
        &mut self,
        iface: InterfaceNo,
        ord: Ordinal,
        bytes: &[u8],
        trace: Option<TraceContext>,
        stamp: Timestamp,
    ) -> Result<(), RaiseError> {
        if self.listener {
            return Err(RaiseError::NotOwner);
        }
        delegate!(&mut self.ports, raise_at(iface, ord, bytes, trace, stamp))
    }
}

impl Caller for Attachment {
    fn command(
        &mut self,
        iface: InterfaceNo,
        ord: Ordinal,
        args: &[u8],
        trace: Option<TraceContext>,
    ) -> Result<Correlation, SendError> {
        delegate!(&mut self.ports, command(iface, ord, args, trace))
    }

    fn query(
        &mut self,
        iface: InterfaceNo,
        ord: Ordinal,
        args: &[u8],
        trace: Option<TraceContext>,
    ) -> Result<Correlation, SendError> {
        delegate!(&mut self.ports, query(iface, ord, args, trace))
    }

    fn ack(&mut self, c: Correlation) -> Option<Result<(), CallError>> {
        delegate!(&mut self.ports, ack(c))
    }

    fn reply(
        &mut self,
        c: Correlation,
        out: &mut [u8],
    ) -> Result<Option<Result<usize, CallError>>, ReadError> {
        delegate!(&mut self.ports, reply(c, out))
    }

    fn forget(&mut self, c: Correlation) {
        delegate!(&mut self.ports, forget(c));
    }

    fn expire_at(&mut self, c: Correlation, deadline: Timestamp) {
        delegate!(&mut self.ports, expire_at(c, deadline));
    }
}

impl Handler for Attachment {
    fn serve(&mut self, iface: InterfaceNo, ords: &[Ordinal]) -> Result<(), ServeError> {
        if self.listener {
            return Err(ServeError::NotOwner);
        }
        delegate!(&mut self.ports, serve(iface, ords))
    }

    fn next_claim(&mut self, out: &mut [u8]) -> Result<Option<Claim>, ReadError> {
        if self.listener {
            Ok(None)
        } else {
            delegate!(&mut self.ports, next_claim(out))
        }
    }

    fn settle(
        &mut self,
        claim: ClaimId,
        outcome: Result<&[u8], CallError>,
    ) -> Result<(), SettleError> {
        delegate!(&mut self.ports, settle(claim, outcome))
    }
}

impl Wakeable for Attachment {
    fn wake_on(&self, what: Interest, waker: &Waker) {
        delegate!(&self.ports, wake_on(what, waker));
    }
}

const _: () = {
    const fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<Attachment>();
};

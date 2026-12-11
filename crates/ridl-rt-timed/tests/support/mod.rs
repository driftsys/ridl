//! A port that runs a hook right after a read, shared by the consumer tests.
#![allow(dead_code)]

use std::sync::Mutex;
use std::task::Waker;

use ridl_loopback::Loopback;
use ridl_rt::contract::{CatalogRef, InterfaceNo, Ordinal, Tolerance};
use ridl_rt::encoding::FlatBuffers;
use ridl_rt::port::{
    Attached, Check, Clock, EventSource, Interest, RawOccurrence, RawSample, ReadError,
    SignalReader, SignalWake, SubscribeError, Wakeable,
};
use ridl_rt::sample::Timestamp;

type Action = Box<dyn FnOnce() + Send>;

/// A loopback attachment whose next read of the signal `on` runs `action`
/// after it has read, so the action's commit lands after the value that the
/// read returned.
pub struct AfterRead {
    inner: Loopback<FlatBuffers>,
    on: Ordinal,
    action: Mutex<Option<Action>>,
}

impl AfterRead {
    pub fn new(
        inner: Loopback<FlatBuffers>,
        on: Ordinal,
        action: impl FnOnce() + Send + 'static,
    ) -> Self {
        AfterRead {
            inner,
            on,
            action: Mutex::new(Some(Box::new(action))),
        }
    }
}

impl Attached for AfterRead {
    fn catalog(&self) -> &CatalogRef {
        self.inner.catalog()
    }
}

impl Clock for AfterRead {
    fn now(&self) -> Timestamp {
        self.inner.now()
    }
}

impl SignalReader for AfterRead {
    fn check_with(&self, iface: InterfaceNo, ord: Ordinal, check: Check) {
        self.inner.check_with(iface, ord, check);
    }

    fn tolerance(&self, iface: InterfaceNo, ord: Ordinal) -> Tolerance {
        self.inner.tolerance(iface, ord)
    }

    fn read(
        &self,
        iface: InterfaceNo,
        ord: Ordinal,
        out: &mut [u8],
    ) -> Result<RawSample, ReadError> {
        let read = self.inner.read(iface, ord, out);
        if ord == self.on {
            let action = self.action.lock().unwrap().take();
            if let Some(action) = action {
                action();
            }
        }
        read
    }
}

impl EventSource for AfterRead {
    fn subscribe(&mut self, iface: InterfaceNo, ords: &[Ordinal]) -> Result<(), SubscribeError> {
        self.inner.subscribe(iface, ords)
    }

    fn unsubscribe(&mut self, iface: InterfaceNo, ords: &[Ordinal]) {
        self.inner.unsubscribe(iface, ords);
    }

    fn next(&mut self, out: &mut [u8]) -> Result<Option<RawOccurrence>, ReadError> {
        self.inner.next(out)
    }
}

impl Wakeable for AfterRead {
    fn wake_on(&self, what: Interest, waker: &Waker) {
        self.inner.wake_on(what, waker);
    }
}

impl SignalWake for AfterRead {
    fn wake_on_publish(&self, iface: InterfaceNo, waker: &Waker) {
        self.inner.wake_on_publish(iface, waker);
    }

    fn cancel_publish_wake(&self, iface: InterfaceNo, waker: &Waker) {
        self.inner.cancel_publish_wake(iface, waker);
    }
}

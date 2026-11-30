//! `EventRaiseAt` forwards through a mutable borrow of a port, and its refusal
//! variant exists.

#![forbid(unsafe_code)]

use ridl_rt::contract::{CatalogHash, CatalogRef, InterfaceNo, Ordinal};
use ridl_rt::port::{Attached, EventRaiseAt, EventSink, RaiseError};
use ridl_rt::sample::Timestamp;
use ridl_rt::trace::TraceContext;

const CATALOG: CatalogRef = CatalogRef {
    name: "vehicle",
    hash: CatalogHash([0; 32]),
};

#[derive(Default)]
struct Recorder {
    stamp: Option<Timestamp>,
}

impl Attached for Recorder {
    fn catalog(&self) -> &CatalogRef {
        &CATALOG
    }
}

impl EventSink for Recorder {
    fn raise(
        &mut self,
        _iface: InterfaceNo,
        _ord: Ordinal,
        _bytes: &[u8],
        _trace: Option<TraceContext>,
    ) -> Result<(), RaiseError> {
        Ok(())
    }
}

impl EventRaiseAt for Recorder {
    fn raise_at(
        &mut self,
        _iface: InterfaceNo,
        _ord: Ordinal,
        _bytes: &[u8],
        _trace: Option<TraceContext>,
        stamp: Timestamp,
    ) -> Result<(), RaiseError> {
        self.stamp = Some(stamp);
        Ok(())
    }
}

fn raise_through<P: EventRaiseAt>(mut port: P, stamp: Timestamp) -> Result<(), RaiseError> {
    port.raise_at(InterfaceNo(1), Ordinal(1), &[], None, stamp)
}

#[test]
fn a_borrowed_port_forwards_raise_at() {
    let mut port = Recorder::default();
    raise_through(&mut port, Timestamp(42)).unwrap();
    assert_eq!(port.stamp, Some(Timestamp(42)));
}

#[test]
fn an_invalid_stamp_is_a_distinct_refusal() {
    assert_ne!(RaiseError::InvalidStamp, RaiseError::Busy);
}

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

/// What the recorder received from its last `raise_at`.
type Call = (
    InterfaceNo,
    Ordinal,
    Vec<u8>,
    Option<TraceContext>,
    Timestamp,
);

#[derive(Default)]
struct Recorder {
    call: Option<Call>,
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
        iface: InterfaceNo,
        ord: Ordinal,
        bytes: &[u8],
        trace: Option<TraceContext>,
        stamp: Timestamp,
    ) -> Result<(), RaiseError> {
        self.call = Some((iface, ord, bytes.to_vec(), trace, stamp));
        Ok(())
    }
}

const TRACE: TraceContext = TraceContext {
    trace_id: [7; 16],
    span_id: [3; 8],
    flags: 1,
};

fn raise_through<P: EventRaiseAt>(mut port: P, stamp: Timestamp) -> Result<(), RaiseError> {
    port.raise_at(InterfaceNo(2), Ordinal(3), &[4, 5], Some(TRACE), stamp)
}

#[test]
fn a_borrowed_port_forwards_raise_at() {
    let mut port = Recorder::default();
    raise_through(&mut port, Timestamp(42)).unwrap();
    assert_eq!(
        port.call,
        Some((
            InterfaceNo(2),
            Ordinal(3),
            vec![4, 5],
            Some(TRACE),
            Timestamp(42)
        ))
    );
}

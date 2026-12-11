//! `port::Borrowed`: a view of a port held in a `RefCell`. Every call is
//! forwarded to the port with the interface number it is given, except
//! `EventSource::next`, which takes nothing and returns
//! `ReadError::Borrowed`. Two views over one cell make calls in turn.

#![forbid(unsafe_code)]

use std::cell::RefCell;
use std::collections::VecDeque;
use std::task::Waker;

use ridl_rt::contract::{CatalogHash, CatalogRef, InterfaceNo, Ordinal};
use ridl_rt::encoding::{Encoding, Podbuf};
use ridl_rt::error::{CallError, Transport};
use ridl_rt::port::{
    Attached, Borrowed, Caller, Check, Clock, Correlation, Encoded, EventSink, EventSource,
    Interest, RaiseError, RawOccurrence, RawSample, ReadError, SendError, SignalReader,
    SignalWriter, SubscribeError, Wakeable, WriteError,
};
use ridl_rt::sample::{Envelope, Freshness, Provenance, Timestamp};
use ridl_rt::trace::TraceContext;

const CATALOG: CatalogRef = CatalogRef {
    name: "borrowed-test",
    hash: CatalogHash([5; 32]),
};

const ENVELOPE: Envelope = Envelope {
    stamp: Timestamp(0),
    seq: 0,
};

/// One port call as the recorder received it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Call {
    Now,
    WakeOn(Interest),
    CheckWith(InterfaceNo, Ordinal),
    Read(InterfaceNo, Ordinal),
    Set(InterfaceNo, Ordinal),
    Invalidate(InterfaceNo, Ordinal),
    Touch(InterfaceNo, Ordinal),
    Commit,
    CommitInterface(InterfaceNo),
    Subscribe(InterfaceNo),
    Unsubscribe(InterfaceNo),
    Next,
    Raise(InterfaceNo, Ordinal),
    Command(InterfaceNo, Ordinal),
    Query(InterfaceNo, Ordinal),
    Ack(Correlation),
    Reply(Correlation),
    Forget(Correlation),
    ExpireAt(Correlation, Timestamp),
}

/// A port that logs every call with its interface number, numbers its calls
/// from 1, and holds a queue of event occurrences.
#[derive(Default)]
struct Recorder {
    log: RefCell<Vec<Call>>,
    queue: VecDeque<RawOccurrence>,
    sent: u64,
}

impl Recorder {
    fn with_queued_occurrence(iface: InterfaceNo) -> Self {
        let mut r = Recorder::default();
        r.queue.push_back(RawOccurrence {
            iface,
            ord: Ordinal(1),
            envelope: ENVELOPE,
            trace: None,
            len: 0,
        });
        r
    }

    fn queued(&self) -> usize {
        self.queue.len()
    }

    /// The acknowledgment this port reports for `c`: accepted for an odd
    /// correlation, refused as busy for an even one, so two calls have
    /// different outcomes.
    fn ack_of(&self, c: Correlation) -> Option<Result<(), CallError>> {
        if c.0 % 2 == 1 {
            Some(Ok(()))
        } else {
            Some(Err(CallError::Transport(Transport::Busy)))
        }
    }

    fn push(&self, call: Call) {
        self.log.borrow_mut().push(call);
    }

    fn log(&self) -> Vec<Call> {
        self.log.borrow().clone()
    }

    fn send(&mut self) -> Correlation {
        self.sent += 1;
        Correlation(self.sent)
    }
}

impl Attached for Recorder {
    fn catalog(&self) -> &CatalogRef {
        &CATALOG
    }
}

impl Encoded for Recorder {
    type Encoding = Podbuf;
}

impl Clock for Recorder {
    fn now(&self) -> Timestamp {
        self.push(Call::Now);
        Timestamp(42)
    }
}

impl Wakeable for Recorder {
    fn wake_on(&self, what: Interest, _: &Waker) {
        self.push(Call::WakeOn(what));
    }
}

impl SignalReader for Recorder {
    fn check_with(&self, iface: InterfaceNo, ord: Ordinal, _: Check) {
        self.push(Call::CheckWith(iface, ord));
    }
    fn read(&self, iface: InterfaceNo, ord: Ordinal, _: &mut [u8]) -> Result<RawSample, ReadError> {
        self.push(Call::Read(iface, ord));
        Ok(RawSample {
            provenance: Provenance::Init,
            freshness: Freshness::Unbounded,
            envelope: ENVELOPE,
            len: 0,
        })
    }
}

impl SignalWriter for Recorder {
    fn set(&mut self, iface: InterfaceNo, ord: Ordinal, _: &[u8]) -> Result<(), WriteError> {
        self.push(Call::Set(iface, ord));
        Ok(())
    }
    fn invalidate(&mut self, iface: InterfaceNo, ord: Ordinal) -> Result<(), WriteError> {
        self.push(Call::Invalidate(iface, ord));
        Ok(())
    }
    fn touch(&mut self, iface: InterfaceNo, ord: Ordinal) -> Result<(), WriteError> {
        self.push(Call::Touch(iface, ord));
        Ok(())
    }
    fn commit(&mut self) {
        self.push(Call::Commit);
    }
    fn commit_interface(&mut self, iface: InterfaceNo) {
        self.push(Call::CommitInterface(iface));
    }
}

impl EventSource for Recorder {
    fn subscribe(&mut self, iface: InterfaceNo, _: &[Ordinal]) -> Result<(), SubscribeError> {
        self.push(Call::Subscribe(iface));
        Ok(())
    }
    fn unsubscribe(&mut self, iface: InterfaceNo, _: &[Ordinal]) {
        self.push(Call::Unsubscribe(iface));
    }
    fn next(&mut self, _: &mut [u8]) -> Result<Option<RawOccurrence>, ReadError> {
        self.push(Call::Next);
        Ok(self.queue.pop_front())
    }
}

impl EventSink for Recorder {
    fn raise(
        &mut self,
        iface: InterfaceNo,
        ord: Ordinal,
        _: &[u8],
        _: Option<TraceContext>,
    ) -> Result<(), RaiseError> {
        self.push(Call::Raise(iface, ord));
        Ok(())
    }
}

impl Caller for Recorder {
    fn command(
        &mut self,
        iface: InterfaceNo,
        ord: Ordinal,
        _: &[u8],
        _: Option<TraceContext>,
    ) -> Result<Correlation, SendError> {
        self.push(Call::Command(iface, ord));
        Ok(self.send())
    }
    fn query(
        &mut self,
        iface: InterfaceNo,
        ord: Ordinal,
        _: &[u8],
        _: Option<TraceContext>,
    ) -> Result<Correlation, SendError> {
        self.push(Call::Query(iface, ord));
        Ok(self.send())
    }
    fn ack(&mut self, c: Correlation) -> Option<Result<(), CallError>> {
        self.push(Call::Ack(c));
        self.ack_of(c)
    }
    fn reply(
        &mut self,
        c: Correlation,
        _: &mut [u8],
    ) -> Result<Option<Result<usize, CallError>>, ReadError> {
        self.push(Call::Reply(c));
        Ok(Some(Ok(3)))
    }
    fn forget(&mut self, c: Correlation) {
        self.push(Call::Forget(c));
    }
    fn expire_at(&mut self, c: Correlation, deadline: Timestamp) {
        self.push(Call::ExpireAt(c, deadline));
    }
}

/// Reads the encoding through the trait alone, as a generated face does.
fn encoding_of<Q: Encoded>(_: &Q) -> &'static str {
    Q::Encoding::NAME
}

#[test]
fn borrowed_next_takes_nothing() {
    let cell = RefCell::new(Recorder::with_queued_occurrence(InterfaceNo(3)));
    let mut view = Borrowed::new(&cell);
    let mut buf = [0u8; 8];
    assert_eq!(
        EventSource::next(&mut view, &mut buf),
        Err(ReadError::Borrowed)
    );
    assert_eq!(cell.borrow().queued(), 1, "the occurrence stays queued");
    assert!(
        !cell.borrow().log().contains(&Call::Next),
        "the port's next is not called"
    );
}

#[test]
fn borrowed_forwards_each_call_with_its_interface_number() {
    const NO: InterfaceNo = InterfaceNo(7);
    const ORD: Ordinal = Ordinal(2);
    let cell = RefCell::new(Recorder::default());
    let mut view = Borrowed::new(&cell);
    let mut out = [0u8; 8];

    assert_eq!(Clock::now(&view), Timestamp(42));
    Wakeable::wake_on(&view, Interest::Event(NO), Waker::noop());
    SignalReader::check_with(&view, NO, ORD, |_| Ok(()));
    SignalReader::read(&view, NO, ORD, &mut out).expect("read");
    SignalWriter::set(&mut view, NO, ORD, &[1]).expect("set");
    SignalWriter::invalidate(&mut view, NO, ORD).expect("invalidate");
    SignalWriter::touch(&mut view, NO, ORD).expect("touch");
    SignalWriter::commit(&mut view);
    EventSource::subscribe(&mut view, NO, &[ORD]).expect("subscribe");
    EventSource::unsubscribe(&mut view, NO, &[ORD]);
    EventSink::raise(&mut view, NO, ORD, &[1], None).expect("raise");
    let command = Caller::command(&mut view, NO, ORD, &[1], None).expect("command");
    let query = Caller::query(&mut view, NO, ORD, &[1], None).expect("query");
    assert_eq!(Caller::ack(&mut view, command), Some(Ok(())));
    assert_eq!(Caller::reply(&mut view, query, &mut out), Ok(Some(Ok(3))));
    Caller::expire_at(&mut view, query, Timestamp(99));
    Caller::forget(&mut view, command);

    assert_eq!(
        cell.borrow().log(),
        vec![
            Call::Now,
            Call::WakeOn(Interest::Event(NO)),
            Call::CheckWith(NO, ORD),
            Call::Read(NO, ORD),
            Call::Set(NO, ORD),
            Call::Invalidate(NO, ORD),
            Call::Touch(NO, ORD),
            Call::Commit,
            Call::Subscribe(NO),
            Call::Unsubscribe(NO),
            Call::Raise(NO, ORD),
            Call::Command(NO, ORD),
            Call::Query(NO, ORD),
            Call::Ack(command),
            Call::Reply(query),
            Call::ExpireAt(query, Timestamp(99)),
            Call::Forget(command),
        ]
    );
}

#[test]
fn borrowed_forwards_commit_interface_not_commit() {
    let cell = RefCell::new(Recorder::default());
    let mut view = Borrowed::new(&cell);
    SignalWriter::commit_interface(&mut view, InterfaceNo(7));
    assert_eq!(
        cell.borrow().log(),
        vec![Call::CommitInterface(InterfaceNo(7))]
    );
}

#[test]
fn two_borrowed_ports_interleave() {
    let cell = RefCell::new(Recorder::default());
    let (mut a, mut b) = (Borrowed::new(&cell), Borrowed::new(&cell));
    let ca = Caller::command(&mut a, InterfaceNo(7), Ordinal(2), &[1], None).unwrap();
    let cb = Caller::command(&mut b, InterfaceNo(9), Ordinal(2), &[2], None).unwrap();
    assert_ne!(ca, cb);
    // Each call borrows the cell for its own length only, so the two views
    // reach the port in turn without a `BorrowMutError` panic.
    assert_eq!(Caller::ack(&mut b, cb), cell.borrow().ack_of(cb));
    assert_eq!(Caller::ack(&mut a, ca), cell.borrow().ack_of(ca));
    assert_ne!(cell.borrow().ack_of(ca), cell.borrow().ack_of(cb));
    assert_eq!(
        cell.borrow().log(),
        vec![
            Call::Command(InterfaceNo(7), Ordinal(2)),
            Call::Command(InterfaceNo(9), Ordinal(2)),
            Call::Ack(cb),
            Call::Ack(ca),
        ]
    );
}

#[test]
fn the_catalog_is_the_borrowed_ports() {
    let cell = RefCell::new(Recorder::default());
    let view = Borrowed::new(&cell);
    assert_eq!(Attached::catalog(&view), cell.borrow().catalog());
}

#[test]
fn the_encoding_is_the_borrowed_ports() {
    let cell = RefCell::new(Recorder::default());
    let view = Borrowed::new(&cell);
    assert_eq!(encoding_of(&view), "podbuf");
}

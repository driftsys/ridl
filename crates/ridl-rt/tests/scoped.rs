//! One recording port checks the arguments of every forwarded method.
use ridl_rt::contract::{
    CatalogHash, CatalogRef, Interface, InterfaceNo, Member, NestedInstance, Ordinal, Tolerance,
};
use ridl_rt::error::{CallError, Contract};
use ridl_rt::port::Side::*;
use ridl_rt::port::*;
use ridl_rt::sample::{Duration, Envelope, Timestamp};
use ridl_rt::trace::TraceContext;
use std::cell::RefCell;
use std::task::Waker;

const PROGRAM: CatalogRef = CatalogRef {
    name: "test",
    hash: CatalogHash([1; 32]),
};
const STORE: CatalogRef = CatalogRef {
    hash: CatalogHash([2; 32]),
    ..PROGRAM
};
const OUTER: InterfaceNo = InterfaceNo(1);
const NESTED: InterfaceNo = InterfaceNo(2);
const OTHER: InterfaceNo = InterfaceNo(3);
const CHANGED: Changed = Changed {
    iface: OUTER,
    ord: Ordinal(7),
    seq: 2,
};
const TRACE: Option<TraceContext> = Some(TraceContext {
    trace_id: [1; 16],
    span_id: [2; 8],
    flags: 1,
});
const UNKNOWN: Contract = Contract::UnknownInteraction;
const FAILURE: CallError = CallError::Contract(Contract::ContractBroken);
const ENVELOPE: Envelope = Envelope {
    stamp: Timestamp(5),
    seq: 6,
};

struct Outer;
impl Interface for Outer {
    const CATALOG: &'static CatalogRef = &PROGRAM;
    const NUMBER: InterfaceNo = OUTER;
    const PROVISIONAL: bool = false;
    const NAME: &'static str = "Outer";
    const MEMBERS: &'static [Member] = &[];
    const NESTED: &'static [NestedInstance] = &[NestedInstance::new(NESTED, "Outer.inner", &[])];
}
struct Other;
impl Interface for Other {
    const CATALOG: &'static CatalogRef = &PROGRAM;
    const NUMBER: InterfaceNo = OTHER;
    const PROVISIONAL: bool = false;
    const NAME: &'static str = "Other";
    const MEMBERS: &'static [Member] = &[];
}

fn check(bytes: &[u8]) -> Result<(), ridl_rt::sample::Detection> {
    assert_eq!(bytes, [42]);
    Ok(())
}

struct Recorder<'a> {
    calls: &'a RefCell<Vec<&'static str>>,
    iface: InterfaceNo,
}

fn event(iface: InterfaceNo) -> RawOccurrence {
    RawOccurrence {
        iface,
        ord: Ordinal(7),
        envelope: ENVELOPE,
        trace: TRACE,
        len: 1,
    }
}
fn claim_data(iface: InterfaceNo) -> Claim {
    Claim {
        id: ClaimId(9),
        iface,
        ord: Ordinal(7),
        envelope: ENVELOPE,
        trace: TRACE,
        len: 1,
        remaining: None,
    }
}
impl Attached for Recorder<'_> {
    fn catalog(&self) -> &CatalogRef {
        self.calls.borrow_mut().push("catalog");
        &STORE
    }
}

impl Encoded for Recorder<'_> {
    type Encoding = ridl_rt::encoding::FlatBuffers;
}

impl Clock for Recorder<'_> {
    fn now(&self) -> Timestamp {
        self.calls.borrow_mut().push("now");
        Timestamp(12)
    }
}

impl SignalReader for Recorder<'_> {
    fn check_with(&self, iface: InterfaceNo, ord: Ordinal, check: Check) {
        self.calls.borrow_mut().push("check_with");
        assert_eq!(iface, self.iface);
        assert_eq!(ord, Ordinal(7));
        check(&[42]).unwrap();
    }
    fn tolerance(&self, iface: InterfaceNo, ordinal: Ordinal) -> Tolerance {
        self.calls.borrow_mut().push("tolerance");
        assert_eq!(iface, self.iface);
        assert_eq!(ordinal, Ordinal(7));
        Tolerance::EXACT.allowance_floor(Duration(2)).unwrap()
    }
    fn read(
        &self,
        iface: InterfaceNo,
        ord: Ordinal,
        out: &mut [u8],
    ) -> Result<RawSample, ReadError> {
        self.calls.borrow_mut().push("read");
        assert_eq!(iface, self.iface);
        assert_eq!(ord, Ordinal(7));
        assert_eq!(out, [11]);
        Err(ReadError::Borrowed)
    }
}

impl SignalWriter for Recorder<'_> {
    fn set(&mut self, iface: InterfaceNo, ord: Ordinal, bytes: &[u8]) -> Result<(), WriteError> {
        self.calls.borrow_mut().push("set");
        assert_eq!(iface, self.iface);
        assert_eq!(ord, Ordinal(7));
        assert_eq!(bytes, &[42]);
        Ok(())
    }
    fn invalidate(&mut self, iface: InterfaceNo, ord: Ordinal) -> Result<(), WriteError> {
        self.calls.borrow_mut().push("invalidate");
        assert_eq!(iface, self.iface);
        assert_eq!(ord, Ordinal(7));
        Ok(())
    }
    fn touch(&mut self, iface: InterfaceNo, ord: Ordinal) -> Result<(), WriteError> {
        self.calls.borrow_mut().push("touch");
        assert_eq!(iface, self.iface);
        assert_eq!(ord, Ordinal(7));
        Ok(())
    }
    fn commit(&mut self) {
        self.calls.borrow_mut().push("commit");
    }
    fn commit_interface(&mut self, iface: InterfaceNo) {
        self.calls.borrow_mut().push("commit_interface");
        assert_eq!(iface, self.iface);
    }
}

impl EventSource for Recorder<'_> {
    fn subscribe(&mut self, iface: InterfaceNo, ords: &[Ordinal]) -> Result<(), SubscribeError> {
        self.calls.borrow_mut().push("subscribe");
        assert_eq!(iface, self.iface);
        assert_eq!(ords, &[Ordinal(7)]);
        Ok(())
    }
    fn unsubscribe(&mut self, iface: InterfaceNo, ords: &[Ordinal]) {
        self.calls.borrow_mut().push("unsubscribe");
        assert_eq!(iface, self.iface);
        assert_eq!(ords, &[Ordinal(7)]);
    }
    fn next(&mut self, out: &mut [u8]) -> Result<Option<RawOccurrence>, ReadError> {
        self.calls.borrow_mut().push("next");
        assert_eq!(out, [11]);
        out[0] = 42;
        Ok(Some(event(self.iface)))
    }
}

impl EventSink for Recorder<'_> {
    fn raise(
        &mut self,
        iface: InterfaceNo,
        ord: Ordinal,
        bytes: &[u8],
        trace: Option<TraceContext>,
    ) -> Result<(), RaiseError> {
        self.calls.borrow_mut().push("raise");
        assert_eq!(iface, self.iface);
        assert_eq!(ord, Ordinal(7));
        assert_eq!(bytes, &[42]);
        assert_eq!(trace, TRACE);
        Ok(())
    }
}

impl EventRaiseAt for Recorder<'_> {
    fn raise_at(
        &mut self,
        iface: InterfaceNo,
        ord: Ordinal,
        bytes: &[u8],
        trace: Option<TraceContext>,
        stamp: Timestamp,
    ) -> Result<(), RaiseError> {
        self.calls.borrow_mut().push("raise_at");
        assert_eq!(iface, self.iface);
        assert_eq!(ord, Ordinal(7));
        assert_eq!(bytes, &[42]);
        assert_eq!(trace, TRACE);
        assert_eq!(stamp, Timestamp(5));
        Ok(())
    }
}

impl Caller for Recorder<'_> {
    fn command(
        &mut self,
        iface: InterfaceNo,
        ord: Ordinal,
        args: &[u8],
        trace: Option<TraceContext>,
    ) -> Result<Correlation, SendError> {
        self.calls.borrow_mut().push("command");
        assert_eq!(iface, self.iface);
        assert_eq!(ord, Ordinal(7));
        assert_eq!(args, &[42]);
        assert_eq!(trace, TRACE);
        Ok(Correlation(21))
    }
    fn query(
        &mut self,
        iface: InterfaceNo,
        ord: Ordinal,
        args: &[u8],
        trace: Option<TraceContext>,
    ) -> Result<Correlation, SendError> {
        self.calls.borrow_mut().push("query");
        assert_eq!(iface, self.iface);
        assert_eq!(ord, Ordinal(7));
        assert_eq!(args, &[42]);
        assert_eq!(trace, TRACE);
        Ok(Correlation(22))
    }
    fn ack(&mut self, c: Correlation) -> Option<Result<(), CallError>> {
        self.calls.borrow_mut().push("ack");
        assert_eq!(c, Correlation(8));
        Some(Ok(()))
    }
    fn reply(
        &mut self,
        c: Correlation,
        out: &mut [u8],
    ) -> Result<Option<Result<usize, CallError>>, ReadError> {
        self.calls.borrow_mut().push("reply");
        assert_eq!(c, Correlation(8));
        assert_eq!(out, [11]);
        Ok(Some(Ok(1)))
    }
    fn forget(&mut self, c: Correlation) {
        self.calls.borrow_mut().push("forget");
        assert_eq!(c, Correlation(8));
    }
    fn expire_at(&mut self, c: Correlation, deadline: Timestamp) {
        self.calls.borrow_mut().push("expire_at");
        assert_eq!(c, Correlation(8));
        assert_eq!(deadline, Timestamp(19));
    }
}

impl Handler for Recorder<'_> {
    fn serve(&mut self, iface: InterfaceNo, ords: &[Ordinal]) -> Result<(), ServeError> {
        self.calls.borrow_mut().push("serve");
        assert_eq!(iface, self.iface);
        assert_eq!(ords, &[Ordinal(7)]);
        Ok(())
    }
    fn next_claim(&mut self, out: &mut [u8]) -> Result<Option<Claim>, ReadError> {
        self.calls.borrow_mut().push("next_claim");
        assert_eq!(out, [11]);
        out[0] = 42;
        Ok(Some(claim_data(self.iface)))
    }
    fn settle(
        &mut self,
        claim: ClaimId,
        outcome: Result<&[u8], CallError>,
    ) -> Result<(), SettleError> {
        self.calls.borrow_mut().push("settle");
        assert_eq!(claim, ClaimId(9));
        assert_eq!(outcome, Err(FAILURE));
        Ok(())
    }
}

impl StreamCaller for Recorder<'_> {
    fn pull(&mut self, c: Correlation, s: StreamNo, out: &mut [u8]) -> Result<Pull, ReadError> {
        self.calls.borrow_mut().push("pull");
        assert_eq!(c, Correlation(8));
        assert_eq!(s, StreamNo(2));
        assert_eq!(out, [11]);
        Ok(Pull::Pending)
    }
    fn push(&mut self, c: Correlation, s: StreamNo, chunk: &[u8]) -> Result<usize, PushError> {
        self.calls.borrow_mut().push("push");
        assert_eq!(c, Correlation(8));
        assert_eq!(s, StreamNo(2));
        assert_eq!(chunk, &[42]);
        Ok(1)
    }
    fn end(&mut self, c: Correlation, s: StreamNo) -> Result<(), PushError> {
        self.calls.borrow_mut().push("end");
        assert_eq!(c, Correlation(8));
        assert_eq!(s, StreamNo(2));
        Ok(())
    }
    fn abort(&mut self, c: Correlation, s: StreamNo, e: CallError) -> Result<(), PushError> {
        self.calls.borrow_mut().push("abort");
        assert_eq!(c, Correlation(8));
        assert_eq!(s, StreamNo(2));
        assert_eq!(e, FAILURE);
        Ok(())
    }
}

impl StreamHandler for Recorder<'_> {
    fn claim_forget(&self, claim: ClaimId) -> ClaimForget {
        self.calls.borrow_mut().push("claim_forget");
        assert_eq!(claim, ClaimId(9));
        ClaimForget::AfterEnd
    }
    fn wake_on_claim_forget(&self, claim: ClaimId, waker: &Waker) {
        self.calls.borrow_mut().push("wake_on_claim_forget");
        assert_eq!(claim, ClaimId(9));
        assert!(waker.will_wake(Waker::noop()));
    }
    fn pull_claim(
        &mut self,
        claim: ClaimId,
        s: StreamNo,
        out: &mut [u8],
    ) -> Result<Pull, ReadError> {
        self.calls.borrow_mut().push("pull_claim");
        assert_eq!(claim, ClaimId(9));
        assert_eq!(s, StreamNo(2));
        assert_eq!(out, [11]);
        Ok(Pull::End)
    }
    fn push_claim(
        &mut self,
        claim: ClaimId,
        s: StreamNo,
        chunk: &[u8],
    ) -> Result<usize, PushError> {
        self.calls.borrow_mut().push("push_claim");
        assert_eq!(claim, ClaimId(9));
        assert_eq!(s, StreamNo(2));
        assert_eq!(chunk, &[42]);
        Ok(1)
    }
    fn end_claim(&mut self, claim: ClaimId, s: StreamNo) -> Result<(), PushError> {
        self.calls.borrow_mut().push("end_claim");
        assert_eq!(claim, ClaimId(9));
        assert_eq!(s, StreamNo(2));
        Ok(())
    }
    fn abort_claim(&mut self, claim: ClaimId, s: StreamNo, e: CallError) -> Result<(), PushError> {
        self.calls.borrow_mut().push("abort_claim");
        assert_eq!(claim, ClaimId(9));
        assert_eq!(s, StreamNo(2));
        assert_eq!(e, FAILURE);
        Ok(())
    }
}

impl FixedReader for Recorder<'_> {
    fn read_fixed(
        &self,
        iface: InterfaceNo,
        ord: Ordinal,
        out: &mut [u8],
    ) -> Result<usize, ReadError> {
        self.calls.borrow_mut().push("read_fixed");
        assert_eq!(iface, self.iface);
        assert_eq!(ord, Ordinal(7));
        assert_eq!(out, [11]);
        Ok(1)
    }
}

impl ScannableSignals for Recorder<'_> {
    fn generation(&self, iface: InterfaceNo) -> u64 {
        self.calls.borrow_mut().push("generation");
        assert_eq!(iface, self.iface);
        12
    }
    fn scan(&self, marks: &mut [Watermark], out: &mut [Changed]) -> usize {
        self.calls.borrow_mut().push("scan");
        assert_eq!(
            marks[0],
            Watermark {
                iface: self.iface,
                generation: 3
            }
        );
        assert_eq!(out, &[CHANGED]);
        1
    }
}

impl CoherentSignals for Recorder<'_> {
    fn read_coherent(
        &self,
        iface: InterfaceNo,
        ords: &[Ordinal],
        out: &mut [u8],
        samples: &mut [RawSample],
    ) -> Result<usize, ReadError> {
        self.calls.borrow_mut().push("read_coherent");
        assert_eq!(iface, self.iface);
        assert_eq!(ords, &[Ordinal(7)]);
        assert_eq!(out, [11]);
        assert!(samples.is_empty());
        Ok(1)
    }
}

impl SignalWake for Recorder<'_> {
    fn wake_on_publish(&self, iface: InterfaceNo, waker: &Waker) {
        self.calls.borrow_mut().push("wake_on_publish");
        assert_eq!(iface, self.iface);
        assert!(waker.will_wake(Waker::noop()));
    }
    fn cancel_publish_wake(&self, iface: InterfaceNo, waker: &Waker) {
        self.calls.borrow_mut().push("cancel_publish_wake");
        assert_eq!(iface, self.iface);
        assert!(waker.will_wake(Waker::noop()));
    }
}

impl Wakeable for Recorder<'_> {
    fn wake_on(&self, what: Interest, waker: &Waker) {
        self.calls.borrow_mut().push("wake_on");
        match what {
            Interest::Event(i) => assert_eq!(i, self.iface),
            Interest::Claim(i) => {
                assert_eq!(i, self.iface);
                *self.calls.borrow_mut().last_mut().unwrap() = "claim_wake";
            }
            _ => panic!("unexpected interest"),
        }
        assert!(waker.will_wake(Waker::noop()));
    }
}

#[test]
fn forwarding_table() {
    for side in [Provider, Consumer] {
        for iface in [OUTER, NESTED, OTHER] {
            let port_iface = if iface == OTHER { OUTER } else { iface };
            let calls = RefCell::default();
            let mut port = ScopedPort::new::<Outer>(
                Recorder {
                    calls: &calls,
                    iface: port_iface,
                },
                side,
            );
            fn encoding(_: &impl Encoded<Encoding = ridl_rt::encoding::FlatBuffers>) {}
            encoding(&port);
            assert_eq!(port.now(), Timestamp(12));
            assert_eq!(calls.take(), ["now"]);
            let consumer = side == Consumer;
            let provider = side == Provider;
            let known = iface != OTHER;
            // Each row gives the admission condition, invocation, forwarded
            // result and refusal. The recorder also checks each argument.
            macro_rules! row {
                ($allowed:expr, $method:ident($($arg:expr),*), $yes:expr, $no:expr) => {{
                    let allowed = $allowed;
                    let actual = port.$method($($arg),*);
                    if allowed {
                        assert_eq!(actual,$yes);
                        assert_eq!(calls.take(),[stringify!($method)]);
                    } else {
                        assert!(calls.borrow().is_empty(), "{}",stringify!($method));
                        assert_eq!(actual,$no);
                    }
                }};
            }
            row!(
                consumer && known,
                check_with(iface, Ordinal(7), check),
                (),
                ()
            );
            row!(
                consumer && known,
                tolerance(iface, Ordinal(7)),
                Tolerance::EXACT.allowance_floor(Duration(2)).unwrap(),
                Tolerance::EXACT
            );
            row!(
                consumer && known,
                read(iface, Ordinal(7), &mut [11]),
                Err(ReadError::Borrowed),
                Err(ReadError::Contract(UNKNOWN))
            );
            row!(
                provider && known,
                set(iface, Ordinal(7), &[42]),
                Ok(()),
                Err(WriteError::Contract(UNKNOWN))
            );
            row!(
                provider && known,
                invalidate(iface, Ordinal(7)),
                Ok(()),
                Err(WriteError::Contract(UNKNOWN))
            );
            row!(
                provider && known,
                touch(iface, Ordinal(7)),
                Ok(()),
                Err(WriteError::Contract(UNKNOWN))
            );
            row!(provider, commit(), (), ());
            row!(provider && known, commit_interface(iface), (), ());
            row!(
                consumer && known,
                subscribe(iface, &[Ordinal(7)]),
                Ok(()),
                Err(SubscribeError::Contract(UNKNOWN))
            );
            row!(consumer && known, unsubscribe(iface, &[Ordinal(7)]), (), ());
            row!(
                consumer,
                next(&mut [11]),
                Ok(Some(event(port_iface))),
                Err(ReadError::Contract(UNKNOWN))
            );
            row!(
                provider && known,
                raise(iface, Ordinal(7), &[42], TRACE),
                Ok(()),
                Err(RaiseError::Contract(UNKNOWN))
            );
            row!(
                provider && known,
                raise_at(iface, Ordinal(7), &[42], TRACE, Timestamp(5)),
                Ok(()),
                Err(RaiseError::Contract(UNKNOWN))
            );
            row!(
                consumer && known,
                command(iface, Ordinal(7), &[42], TRACE),
                Ok(Correlation(21)),
                Err(SendError::Contract(UNKNOWN))
            );
            row!(
                consumer && known,
                query(iface, Ordinal(7), &[42], TRACE),
                Ok(Correlation(22)),
                Err(SendError::Contract(UNKNOWN))
            );
            row!(
                consumer,
                ack(Correlation(8)),
                Some(Ok(())),
                Some(Err(CallError::Contract(UNKNOWN)))
            );
            row!(
                consumer,
                reply(Correlation(8), &mut [11]),
                Ok(Some(Ok(1))),
                Ok(Some(Err(CallError::Contract(UNKNOWN))))
            );
            row!(consumer, forget(Correlation(8)), (), ());
            row!(consumer, expire_at(Correlation(8), Timestamp(19)), (), ());
            row!(
                provider && known,
                serve(iface, &[Ordinal(7)]),
                Ok(()),
                Err(ServeError::Contract(UNKNOWN))
            );
            row!(
                provider,
                next_claim(&mut [11]),
                Ok(Some(claim_data(port_iface))),
                Err(ReadError::Contract(UNKNOWN))
            );
            row!(
                provider,
                settle(ClaimId(9), Err(FAILURE)),
                Ok(()),
                Err(SettleError::UnknownClaim)
            );
            row!(
                consumer,
                pull(Correlation(8), StreamNo(2), &mut [11]),
                Ok(Pull::Pending),
                Err(ReadError::Contract(UNKNOWN))
            );
            row!(
                consumer,
                push(Correlation(8), StreamNo(2), &[42]),
                Ok(1),
                Err(PushError::Contract(UNKNOWN))
            );
            row!(
                consumer,
                end(Correlation(8), StreamNo(2)),
                Ok(()),
                Err(PushError::Contract(UNKNOWN))
            );
            row!(
                consumer,
                abort(Correlation(8), StreamNo(2), FAILURE),
                Ok(()),
                Err(PushError::Contract(UNKNOWN))
            );
            row!(
                provider,
                claim_forget(ClaimId(9)),
                ClaimForget::AfterEnd,
                ClaimForget::Forgotten
            );
            row!(
                provider,
                wake_on_claim_forget(ClaimId(9), Waker::noop()),
                (),
                ()
            );
            row!(
                provider,
                pull_claim(ClaimId(9), StreamNo(2), &mut [11]),
                Ok(Pull::End),
                Err(ReadError::Contract(UNKNOWN))
            );
            row!(
                provider,
                push_claim(ClaimId(9), StreamNo(2), &[42]),
                Ok(1),
                Err(PushError::Contract(UNKNOWN))
            );
            row!(
                provider,
                end_claim(ClaimId(9), StreamNo(2)),
                Ok(()),
                Err(PushError::Contract(UNKNOWN))
            );
            row!(
                provider,
                abort_claim(ClaimId(9), StreamNo(2), FAILURE),
                Ok(()),
                Err(PushError::Contract(UNKNOWN))
            );
            row!(
                consumer && known,
                read_fixed(iface, Ordinal(7), &mut [11]),
                Ok(1),
                Err(ReadError::Contract(UNKNOWN))
            );
            row!(consumer && known, generation(iface), 12, 0);
            row!(
                consumer && known,
                scan(
                    &mut [Watermark {
                        iface,
                        generation: 3
                    }],
                    &mut [CHANGED]
                ),
                1,
                0
            );
            row!(
                consumer && known,
                read_coherent(iface, &[Ordinal(7)], &mut [11], &mut []),
                Ok(1),
                Err(ReadError::Contract(UNKNOWN))
            );
            row!(
                consumer && known,
                wake_on_publish(iface, Waker::noop()),
                (),
                ()
            );
            row!(
                consumer && known,
                cancel_publish_wake(iface, Waker::noop()),
                (),
                ()
            );
            row!(
                known,
                wake_on(Interest::Event(iface), Waker::noop()),
                (),
                ()
            );
            port.wake_on(Interest::Claim(iface), Waker::noop());
            if known {
                assert_eq!(calls.take(), ["claim_wake"]);
            } else {
                assert!(calls.borrow().is_empty());
            }
        }
    }
}

#[test]
fn another_interface_excludes_the_nested_number() {
    let calls = RefCell::default();
    let port = ScopedPort::new::<Other>(
        Recorder {
            calls: &calls,
            iface: NESTED,
        },
        Consumer,
    );
    assert_eq!(port.generation(NESTED), 0);
    assert!(calls.borrow().is_empty());
}

#[test]
fn reports_the_program_catalog() {
    let calls = RefCell::default();
    for side in [Consumer, Provider] {
        let port = ScopedPort::new::<Outer>(
            Recorder {
                calls: &calls,
                iface: OUTER,
            },
            side,
        );
        assert_eq!(port.catalog(), &PROGRAM);
        assert!(calls.borrow().is_empty());
    }
}

/// What one read of a [`Queue`] gives: an entry of an interface with an id and
/// a length, or an error, which consumes nothing of the output.
type Entry = Result<(InterfaceNo, u64, usize), ReadError>;

/// A port that gives `entries` in order. An entry fills its own length of the
/// output with 42.
struct Queue {
    entries: Vec<Entry>,
    settled: Vec<(ClaimId, Result<usize, CallError>)>,
    settlement: Result<(), SettleError>,
}

fn queue(entries: &[Entry]) -> Queue {
    Queue {
        entries: entries.to_vec(),
        settled: Vec::new(),
        settlement: Ok(()),
    }
}

impl Queue {
    fn take(&mut self, out: &mut [u8]) -> Result<Option<(InterfaceNo, u64, usize)>, ReadError> {
        if self.entries.is_empty() {
            return Ok(None);
        }
        let entry = self.entries.remove(0)?;
        out[..entry.2].fill(42);
        Ok(Some(entry))
    }
}

impl Attached for &mut Queue {
    fn catalog(&self) -> &CatalogRef {
        &STORE
    }
}

impl EventSource for &mut Queue {
    fn subscribe(&mut self, _: InterfaceNo, _: &[Ordinal]) -> Result<(), SubscribeError> {
        unreachable!()
    }
    fn unsubscribe(&mut self, _: InterfaceNo, _: &[Ordinal]) {}
    fn next(&mut self, out: &mut [u8]) -> Result<Option<RawOccurrence>, ReadError> {
        Ok(self.take(out)?.map(|(iface, _, len)| RawOccurrence {
            len,
            ..event(iface)
        }))
    }
}

impl Handler for &mut Queue {
    fn serve(&mut self, _: InterfaceNo, _: &[Ordinal]) -> Result<(), ServeError> {
        unreachable!()
    }
    fn next_claim(&mut self, out: &mut [u8]) -> Result<Option<Claim>, ReadError> {
        Ok(self.take(out)?.map(|(iface, id, len)| Claim {
            id: ClaimId(id),
            len,
            ..claim_data(iface)
        }))
    }
    fn settle(
        &mut self,
        claim: ClaimId,
        outcome: Result<&[u8], CallError>,
    ) -> Result<(), SettleError> {
        self.settled.push((claim, outcome.map(<[u8]>::len)));
        self.settlement
    }
}

/// The settlement that refuses the foreign claim `id`.
fn refused(id: u64) -> (ClaimId, Result<usize, CallError>) {
    (ClaimId(id), Err(CallError::Contract(UNKNOWN)))
}

const SHORT: ReadError = ReadError::Short { needed: 3 };
const SHORT_CLAIM: ReadError = ReadError::ShortClaim {
    claim: ClaimId(9),
    needed: 3,
    trace: TRACE,
};

/// Foreign entries of two bytes around one-byte entries of the scope.
const MIXED: [Entry; 5] = [
    Ok((OTHER, 1, 2)),
    Ok((OTHER, 2, 2)),
    Ok((NESTED, 3, 1)),
    Ok((OUTER, 4, 1)),
    Ok((OTHER, 5, 2)),
];

#[test]
fn a_foreign_event_is_skipped_and_its_bytes_are_cleared() {
    let mut inner = queue(&MIXED);
    let mut port = ScopedPort::new::<Outer>(&mut inner, Consumer);
    let mut out = [11; 2];
    assert_eq!(port.next(&mut out), Ok(Some(event(NESTED))));
    assert_eq!(out, [42, 0]);
    assert_eq!(port.next(&mut out), Ok(Some(event(OUTER))));
    assert_eq!(port.next(&mut out), Ok(None));
    assert_eq!(out, [0; 2]);
}

/// A claim that is no longer open is as good as settled: its caller is done.
#[test]
fn a_foreign_claim_is_settled_and_the_next_claim_is_read() {
    for settlement in [Ok(()), Err(SettleError::UnknownClaim)] {
        let mut inner = queue(&MIXED);
        inner.settlement = settlement;
        let mut port = ScopedPort::new::<Outer>(&mut inner, Provider);
        let mut out = [11; 2];
        let claim = port.next_claim(&mut out).unwrap().unwrap();
        assert_eq!((claim.id, claim.iface), (ClaimId(3), NESTED));
        assert_eq!(out, [42, 0]);
        let claim = port.next_claim(&mut out).unwrap().unwrap();
        assert_eq!((claim.id, claim.iface), (ClaimId(4), OUTER));
        assert_eq!(port.next_claim(&mut out), Ok(None));
        assert_eq!(out, [0; 2]);
        assert_eq!(inner.settled, [1, 2, 5].map(refused));
    }
}

#[test]
fn a_failed_settlement_of_a_foreign_claim_reports_a_detached_port() {
    for failure in [SettleError::Detached, SettleError::TooLarge { cap: 1 }] {
        let mut inner = queue(&MIXED);
        inner.settlement = Err(failure);
        let mut port = ScopedPort::new::<Outer>(&mut inner, Provider);
        let mut out = [11; 2];
        assert_eq!(port.next_claim(&mut out), Err(ReadError::Detached));
        assert_eq!(out, [0; 2]);
        assert_eq!(inner.settled, [refused(1)]);
        assert_eq!(inner.entries, MIXED[1..]);
    }
}

/// An error of the wrapped port is passed on as it is, on the first read and
/// after a foreign entry. The output is not touched by the error.
#[test]
fn an_error_of_the_wrapped_port_is_forwarded() {
    for error in [SHORT, SHORT_CLAIM, ReadError::Detached] {
        for (entries, bytes) in [
            (vec![Err(error)], [11; 2]),
            (vec![Ok((OTHER, 1, 2)), Err(error)], [0; 2]),
        ] {
            let mut out = [11; 2];
            let mut inner = queue(&entries);
            let mut port = ScopedPort::new::<Outer>(&mut inner, Consumer);
            assert_eq!(port.next(&mut out), Err(error));
            assert_eq!(out, bytes);

            out = [11; 2];
            let mut inner = queue(&entries);
            let mut port = ScopedPort::new::<Outer>(&mut inner, Provider);
            assert_eq!(port.next_claim(&mut out), Err(error));
            assert_eq!(out, bytes);
            assert_eq!(inner.settled.len(), entries.len() - 1);
        }
    }
}

/// The interests that name no interface reach the port on both sides.
#[test]
fn an_interest_without_an_interface_is_forwarded() {
    struct Wakes<'a>(&'a RefCell<Vec<Interest>>);
    impl Wakeable for Wakes<'_> {
        fn wake_on(&self, what: Interest, waker: &Waker) {
            assert!(waker.will_wake(Waker::noop()));
            self.0.borrow_mut().push(what);
        }
    }
    let interests = [
        Interest::Outcome(Correlation(8)),
        Interest::Slot,
        Interest::Stream(Correlation(8), StreamNo(2)),
        Interest::ClaimStream(ClaimId(9), StreamNo(2)),
    ];
    for side in [Consumer, Provider] {
        let wakes = RefCell::default();
        let port = ScopedPort::new::<Outer>(Wakes(&wakes), side);
        for interest in interests {
            port.wake_on(interest, Waker::noop());
        }
        assert_eq!(wakes.take(), interests);
    }
}

#[test]
fn a_mixed_scan_is_refused_before_any_mark_is_updated() {
    let calls = RefCell::default();
    let port = ScopedPort::new::<Outer>(
        Recorder {
            calls: &calls,
            iface: OUTER,
        },
        Consumer,
    );
    for order in [[OUTER, OTHER], [OTHER, OUTER]] {
        let mut marks = order.map(|iface| Watermark {
            iface,
            generation: 3,
        });
        let original = marks;
        assert_eq!(port.scan(&mut marks, &mut [CHANGED]), 0);
        assert_eq!(marks, original);
    }
    assert!(calls.borrow().is_empty());
}

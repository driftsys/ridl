//! The conformance factory drives both sides through one aggregate.
//! Each side has its own scoped attachment to the same loopback store.
use ridl_loopback::{CallerHandle, HandlerHandle, Loopback, SourceHandle};
use ridl_rt::contract::{
    CatalogHash, CatalogRef, Interface, InterfaceNo, Member, NestedInstance, Ordinal, Tolerance,
};
use ridl_rt::error::CallError;
use ridl_rt::port::*;
use ridl_rt::sample::{Duration, Timestamp};
use ridl_rt::trace::TraceContext;
use ridl_rt_conformance::Factory;
use std::task::Waker;

struct Demo;
impl Interface for Demo {
    const CATALOG: &'static CatalogRef = &CatalogRef {
        name: "face.demo",
        hash: CatalogHash([0; 32]),
    };
    const NUMBER: InterfaceNo = InterfaceNo(1);
    const NAME: &'static str = "Demo";
    const PROVISIONAL: bool = false;
    const MEMBERS: &'static [Member] = &[];
    // The scan tests use three interfaces. The wake tests also serve number 99.
    const NESTED: &'static [NestedInstance] = &[
        NestedInstance::new(InterfaceNo(2), "Demo.second", &[]),
        NestedInstance::new(InterfaceNo(3), "Demo.third", &[]),
        NestedInstance::new(InterfaceNo(99), "Demo.probe", &[]),
    ];
}

struct Pair {
    store: Loopback,
    consumer: ScopedPort<Loopback>,
    provider: ScopedPort<Loopback>,
}

struct ScopedFactory;
impl Factory for ScopedFactory {
    type Runtime = Pair;
    type Source = ScopedPort<SourceHandle>;
    type Caller = ScopedPort<CallerHandle>;
    type Handler = ScopedPort<HandlerHandle>;
    const SLOTS: usize = Loopback::SLOTS;
    fn runtime(catalog: CatalogRef) -> Pair {
        assert_eq!(&catalog, Demo::CATALOG);
        let store = Loopback::new(catalog);
        Pair {
            consumer: ScopedPort::new::<Demo>(store.attach(), Side::Consumer),
            provider: ScopedPort::new::<Demo>(store.attach(), Side::Provider),
            store,
        }
    }
    fn source(rt: &Pair) -> Self::Source {
        ScopedPort::new::<Demo>(rt.store.source(), Side::Consumer)
    }
    fn caller(rt: &Pair) -> Self::Caller {
        ScopedPort::new::<Demo>(rt.store.caller(), Side::Consumer)
    }
    fn handler(rt: &Pair) -> Self::Handler {
        ScopedPort::new::<Demo>(rt.store.handler(), Side::Provider)
    }
    fn advance(rt: &mut Pair, by: Duration) {
        rt.store.advance(by);
    }
    fn fail_next_settle(rt: &mut Pair) {
        rt.store.fail_next_settle();
    }
    fn expiry_allowance() -> Option<Duration> {
        Some(Duration(0))
    }
}

impl Wakeable for Pair {
    fn wake_on(&self, what: Interest, waker: &Waker) {
        match what {
            Interest::Claim(_) | Interest::ClaimStream(..) => self.provider.wake_on(what, waker),
            _ => self.consumer.wake_on(what, waker),
        }
    }
}

macro_rules! route {
    ($side:ident, $port:ident { $(fn $method:ident($this:ident: $receiver:ty $(, $arg:ident: $ty:ty)*) $(-> $ret:ty)?;)* }) => {
        impl $port for Pair {
            $(fn $method($this: $receiver $(, $arg: $ty)*) $(-> $ret)? {
                $this.$side.$method($($arg),*)
            })*
        }
    };
}

route!(consumer, Attached {
    fn catalog(self: &Self) -> &CatalogRef;
});
route!(consumer, Clock {
    fn now(self: &Self) -> Timestamp;
});
route!(consumer, SignalReader {
    fn check_with(self: &Self, iface: InterfaceNo, ord: Ordinal, check: Check);
    fn tolerance(self: &Self, iface: InterfaceNo, ordinal: Ordinal) -> Tolerance;
    fn read(self: &Self, iface: InterfaceNo, ord: Ordinal, out: &mut [u8]) -> Result<RawSample, ReadError>;
});
route!(provider, SignalWriter {
    fn set(self: &mut Self, iface: InterfaceNo, ord: Ordinal, bytes: &[u8]) -> Result<(), WriteError>;
    fn invalidate(self: &mut Self, iface: InterfaceNo, ord: Ordinal) -> Result<(), WriteError>;
    fn touch(self: &mut Self, iface: InterfaceNo, ord: Ordinal) -> Result<(), WriteError>;
    fn commit(self: &mut Self);
    fn commit_interface(self: &mut Self, iface: InterfaceNo);
});
route!(consumer, EventSource {
    fn subscribe(self: &mut Self, iface: InterfaceNo, ords: &[Ordinal]) -> Result<(), SubscribeError>;
    fn unsubscribe(self: &mut Self, iface: InterfaceNo, ords: &[Ordinal]);
    fn next(self: &mut Self, out: &mut [u8]) -> Result<Option<RawOccurrence>, ReadError>;
});
route!(provider, EventSink {
    fn raise(self: &mut Self, iface: InterfaceNo, ord: Ordinal, bytes: &[u8], trace: Option<TraceContext>) -> Result<(), RaiseError>;
});
route!(provider, EventRaiseAt {
    fn raise_at(self: &mut Self, iface: InterfaceNo, ord: Ordinal, bytes: &[u8], trace: Option<TraceContext>, stamp: Timestamp) -> Result<(), RaiseError>;
});
route!(consumer, Caller {
    fn command(self: &mut Self, iface: InterfaceNo, ord: Ordinal, args: &[u8], trace: Option<TraceContext>) -> Result<Correlation, SendError>;
    fn query(self: &mut Self, iface: InterfaceNo, ord: Ordinal, args: &[u8], trace: Option<TraceContext>) -> Result<Correlation, SendError>;
    fn ack(self: &mut Self, c: Correlation) -> Option<Result<(), CallError>>;
    fn reply(self: &mut Self, c: Correlation, out: &mut [u8]) -> Result<Option<Result<usize, CallError>>, ReadError>;
    fn forget(self: &mut Self, c: Correlation);
    fn expire_at(self: &mut Self, c: Correlation, deadline: Timestamp);
});
route!(provider, Handler {
    fn serve(self: &mut Self, iface: InterfaceNo, ords: &[Ordinal]) -> Result<(), ServeError>;
    fn next_claim(self: &mut Self, out: &mut [u8]) -> Result<Option<Claim>, ReadError>;
    fn settle(self: &mut Self, claim: ClaimId, outcome: Result<&[u8], CallError>) -> Result<(), SettleError>;
});
route!(consumer, StreamCaller {
    fn pull(self: &mut Self, c: Correlation, s: StreamNo, out: &mut [u8]) -> Result<Pull, ReadError>;
    fn push(self: &mut Self, c: Correlation, s: StreamNo, chunk: &[u8]) -> Result<usize, PushError>;
    fn end(self: &mut Self, c: Correlation, s: StreamNo) -> Result<(), PushError>;
    fn abort(self: &mut Self, c: Correlation, s: StreamNo, e: CallError) -> Result<(), PushError>;
});
route!(provider, StreamHandler {
    fn claim_forget(self: &Self, claim: ClaimId) -> ClaimForget;
    fn wake_on_claim_forget(self: &Self, claim: ClaimId, waker: &Waker);
    fn pull_claim(self: &mut Self, claim: ClaimId, s: StreamNo, out: &mut [u8]) -> Result<Pull, ReadError>;
    fn push_claim(self: &mut Self, claim: ClaimId, s: StreamNo, chunk: &[u8]) -> Result<usize, PushError>;
    fn end_claim(self: &mut Self, claim: ClaimId, s: StreamNo) -> Result<(), PushError>;
    fn abort_claim(self: &mut Self, claim: ClaimId, s: StreamNo, e: CallError) -> Result<(), PushError>;
});
route!(consumer, ScannableSignals {
    fn generation(self: &Self, iface: InterfaceNo) -> u64;
    fn scan(self: &Self, marks: &mut [Watermark], out: &mut [Changed]) -> usize;
});
route!(consumer, CoherentSignals {
    fn read_coherent(self: &Self, iface: InterfaceNo, ords: &[Ordinal], out: &mut [u8], samples: &mut [RawSample]) -> Result<usize, ReadError>;
});
route!(consumer, SignalWake {
    fn wake_on_publish(self: &Self, iface: InterfaceNo, waker: &Waker);
    fn cancel_publish_wake(self: &Self, iface: InterfaceNo, waker: &Waker);
});

ridl_rt_conformance::suite!(ScopedFactory; scannable, coherent, signal_wake, raise_at, wakeable, trace, streams, claim_forget);

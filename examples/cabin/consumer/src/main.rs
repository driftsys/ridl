//! An application against the crate `ridl build --emit rust` writes for
//! `cabin.ridl`, written the way one outside this workspace would be: it
//! names the generated face and `ridl-loopback`, and nothing of the compiler
//! that produced the crate.
//!
//! `crates/ridlc/tests/cabin_example.rs` compiles this with plain `rustc`
//! against the emitted crate and runs it. Every `assert` below is part of
//! that proof: the program exits non-zero if a round trip does not hold, and
//! the test fails with its output.
//!
//! Each line it prints carries the value that round trip carried, rather than
//! the bare word `ok`. That is what `just demo` matches, so the gate checks
//! the value that travelled and not merely that a line was printed: a codec
//! or a face returning a wrong value fails the match even if the `assert`
//! above it were weakened. Keep the value in the line when editing one of
//! these — a line rewritten to a bare literal would still match, and would
//! be checking nothing.
//!
//! It is also `just demo`'s program. `examples/cabin/Cargo.toml` is a cargo
//! workspace — this crate, the generated one, and a second generated crate
//! that `just demo` only checks — outside the repository's own workspace,
//! which excludes `examples`. So this file is
//! built two ways from one source: by `cargo` for the demo, and by a bare
//! `rustc` for the test. The crate name is `veh_cabin` in both, because that
//! is the package name `ridlc` writes into the generated `Cargo.toml`.
//!
//! The consumer side is the generated client, in both of its forms. Round trips
//! 1 to 4 use the async `Client`: the signal read of round trip 1 returns at
//! once, and `next_event` (round trip 2), the command (3) and the query (4)
//! return a named future, polled here by hand with `ridl_rt::task::noop_waker`,
//! the way a frame loop polls; the provider side of 3 and 4 is the generated
//! `serve`, polled once per step. No executor is involved: each round trip is a
//! fixed sequence of polls, and the result of each poll is asserted, so a
//! future that resolved on the wrong poll fails the proof the way a wrong value
//! does. Round trips 5 and 6 make the command and the query again through
//! `blocking::Client`, which is `ridl_rt::task::block_on` over the async client
//! and parks this thread until the outcome or its timeout; the provider side is
//! `blocking::serve` on a second thread, called in a loop with a timeout, the
//! way a thread that also does other work serves. The generated crate's `std`
//! feature, on by default, is what carries the `blocking` module.
//!
//! Round trip 7 sends a value through the generated podbuf codec without a
//! runtime. The first six round trips share one runtime, and every face over it
//! is held for the whole program, which is the shape an application has
//! (driftsys/ridl#488).
//! The `Publisher`, the async `Client` and the `blocking::Client` each own an
//! aggregate from `Loopback::attach`, and the provider side serves over one
//! handler from `Loopback::handler`. The store is shared, so what one round
//! trip leaves in it is still there for the next: the temperature of round
//! trip 1 stays published, and the async client stays subscribed to
//! `warning` after round trip 2. So the round trips are checked against what
//! each one did, not only against what arrived. Round trip 2 checks that the
//! occurrence it raised is the only one waiting. Each call is settled by the
//! `serve` of its own round trip, so no call is left for a later one to
//! find. The provider, which also lives for the whole program, keeps the
//! level of every command, and the blocking round trips send and reply with
//! values of their own (43 and 9, not the 42 and 7 of round trips 3 and 4),
//! so a value left over from an earlier round trip is not mistaken for this
//! one's.
//!
//! Round trip 8 binds a `Publisher` and a `Client` through the component
//! markers of the generated `instances` tree, over a `PortSource` of the same
//! loopback, and sends one temperature through them.
//!
//! Round trips 1 to 4 are blocks, and 5 and 6 are `thread::scope` closures,
//! so that each one's futures and borrows end with it: a call's future
//! borrows its client, and a `serve` future borrows the handler and the
//! provider, until it is dropped.
//!
//! Every value the program sends or replies with is built with `new`, which
//! checks the type's typl constraints, never with `new_unchecked`, which is
//! for a value already known to satisfy them (driftsys/ridl#484). The
//! provider holds its reply as an `Average`, so the value a query replies
//! with was checked when it was built.

use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Poll};
use std::time::Duration;

// ANCHOR: imports
use api::cabin;
use api::cabin::prelude::*;
use ridl_loopback::Loopback;
use ridl_rt::contract::{CatalogRef, Interface};
use ridl_rt::encoding::Podbuf;
use ridl_rt::payload::{Payload, Ref};
use ridl_rt::sample::Provenance;
use veh_cabin::veh::cabin as api;
// ANCHOR_END: imports

// Used by round trip 8 only, so the book's imports listing leaves them out.
use ridl_rt::attach::{Component, PortSource};
use veh_cabin::instances::veh::cabin::climate::Climate;
use veh_cabin::instances::veh::cabin::panel::Panel;

// ANCHOR: port-source
/// The ports of one `Loopback`, as a [`PortSource`]: every call attaches a new
/// aggregate to the one store, whichever interface or catalog it is asked for.
/// A runtime implements `PortSource` once; `ridl-loopback` has `NodeSource`
/// for a `Node`, which grants ports per instance.
struct LoopbackSource<'a>(&'a Loopback);

impl PortSource for LoopbackSource<'_> {
    type Port = Loopback;
    type Error = std::convert::Infallible;

    fn producer<I: Interface>(&self) -> Result<Loopback, Self::Error> {
        Ok(self.0.attach())
    }

    fn consumer(&self, _catalog: &CatalogRef) -> Result<Loopback, Self::Error> {
        Ok(self.0.attach())
    }
}
// ANCHOR_END: port-source

/// The catalog the runtime is attached to: the one the face was generated
/// from. The face's `Bind::new` and `serve` compare the port's catalog with
/// it and panic on a mismatch (ADR-0023 decision 8).
const CATALOG: CatalogRef = *<api::Cabin as Interface>::CATALOG;

// ANCHOR: provider
struct Cabin {
    levels: Vec<i64>,
    average: api::Average,
}

impl cabin::Provider for Cabin {
    fn set_level(&mut self, level: &api::Level) {
        self.levels.push(level.get());
    }
    fn average(&mut self, _window: &api::Window) -> api::Average {
        self.average
    }
}
// ANCHOR_END: provider

/// Polls `future` once, the way a frame loop does.
fn poll_once<F: Future + Unpin>(future: &mut F, cx: &mut Context<'_>) -> Poll<F::Output> {
    Pin::new(future).poll(cx)
}

/// How long a blocking call may wait for the serving thread. It is reached
/// only when the round trip is broken, so it is long enough that a loaded
/// machine cannot reach it by delay alone.
const CLIENT_TIMEOUT: Duration = Duration::from_secs(10);

/// Each pass of the serving loop returns after this long with nothing
/// served, so the loop reads its `done` flag between passes.
const SERVE_PASS: Duration = Duration::from_millis(50);

/// Sets `done` when it is dropped, so the serving loop ends when the round
/// trip on the other thread panics before it sets the flag itself; without
/// it `thread::scope` would wait on a loop that never ends, and the panic
/// would never be reported.
struct DoneOnDrop<'a>(&'a AtomicBool);

impl Drop for DoneOnDrop<'_> {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Release);
    }
}

// ANCHOR: serve-loop
/// Serves `provider` over `handler` on the calling thread until `done` is
/// set: `blocking::serve` returns `Ok(())` at each pass's timeout, and the
/// loop calls it again. A failure of the handler port ends the loop with it.
fn serve_until_done(
    handler: &mut ridl_loopback::HandlerHandle,
    provider: &mut Cabin,
    done: &AtomicBool,
) -> Result<(), ridl_rt::error::ProviderError> {
    while !done.load(Ordering::Acquire) {
        cabin::blocking::serve(&mut *handler, &mut *provider, Some(SERVE_PASS))?;
    }
    Ok(())
}
// ANCHOR_END: serve-loop

fn main() {
    let waker = ridl_rt::task::noop_waker();
    let mut cx = Context::from_waker(&waker);

    // ANCHOR: bind
    let rt = Loopback::new(CATALOG);
    let mut publisher = cabin::Publisher::new(rt.attach());
    let mut client = cabin::Client::new(rt.attach());
    let mut blocking_client =
        cabin::blocking::Client::new(rt.attach()).with_timeout(CLIENT_TIMEOUT);
    let mut handler = rt.handler();
    let mut provider = Cabin {
        levels: Vec::new(),
        average: api::Average::new(7).expect("7 is inside Average's range"),
    };
    // ANCHOR_END: bind

    // 1 — signal
    // ANCHOR: signal
    {
        publisher
            .temperature(api::Temperature::new(21).expect("21 is inside Temperature's range"))
            .expect("publish temperature");
        publisher.commit();
        let sample = client.temperature().expect("read temperature");
        assert_eq!(sample.value.get(), 21);
        assert_eq!(sample.provenance, Provenance::Live);
        println!("signal ok {}", sample.value.get());
    }
    // ANCHOR_END: signal

    // 2 — event
    {
        client.subscribe_warning().expect("subscribe");
        publisher
            .warning(api::Warning {
                code: api::Level::new(5).expect("5 is inside Level's range"),
                health: api::Health::Warn,
            })
            .expect("raise warning");
        let mut next = client.next_event();
        let Poll::Ready(event) = poll_once(&mut next, &mut cx) else {
            panic!("an occurrence is waiting, so next_event is ready on its first poll");
        };
        let code = match event.expect("next_event") {
            cabin::Event::Warning(occurrence) => {
                let warning = occurrence.payload.expect("payload verifies");
                assert_eq!(warning.code.get(), 5);
                assert!(matches!(warning.health, api::Health::Warn));
                warning.code.get()
            }
        };
        drop(next);
        // The occurrence taken above was the only one waiting.
        assert!(poll_once(&mut client.next_event(), &mut cx).is_pending());
        println!("event ok {}", code);
    }

    // 3 — command
    // ANCHOR: async-command
    {
        let mut serve = cabin::serve(&mut handler, &mut provider);
        let mut call = client.set_level(api::Level::new(42).expect("42 is inside Level's range"));
        // Step 1: the call was sent when `set_level` ran, and nothing has
        // served it yet.
        assert!(poll_once(&mut call, &mut cx).is_pending());
        // Step 2: one pass of the provider side settles it.
        assert!(poll_once(&mut serve, &mut cx).is_pending());
        // Step 3: the acknowledgment is taken.
        assert_eq!(poll_once(&mut call, &mut cx), Poll::Ready(Ok(())));
    }
    // ANCHOR_END: async-command
    assert_eq!(provider.levels, vec![42]);
    println!("command ok {}", provider.levels[0]);

    // 4 — query
    {
        let mut serve = cabin::serve(&mut handler, &mut provider);
        let mut call = client.average(api::Window::new(10).expect("10 is inside Window's range"));
        assert!(poll_once(&mut call, &mut cx).is_pending());
        assert!(poll_once(&mut serve, &mut cx).is_pending());
        let reply = match poll_once(&mut call, &mut cx) {
            Poll::Ready(Ok(average)) => average,
            other => panic!("the reply is known after one pass of serve, not {other:?}"),
        };
        assert_eq!(reply.get(), 7);
        println!("query ok {}", reply.get());
    }

    // 5 — command, through the blocking client. `set_level` parks this
    // thread until the serving thread settles the call; `done` then ends
    // that thread's loop, and the scope joins it.
    // ANCHOR: blocking-command
    let done = AtomicBool::new(false);
    let served = std::thread::scope(|scope| {
        let serving = scope.spawn(|| serve_until_done(&mut handler, &mut provider, &done));
        let _ends_the_loop = DoneOnDrop(&done);
        let acknowledged =
            blocking_client.set_level(api::Level::new(43).expect("43 is inside Level's range"));
        done.store(true, Ordering::Release);
        assert_eq!(acknowledged, Ok(()));
        serving.join().expect("the serving thread does not panic")
    });
    // ANCHOR_END: blocking-command
    assert_eq!(served, Ok(()));
    // The command of round trip 3 is the first entry; this one is the second.
    assert_eq!(provider.levels, vec![42, 43]);
    println!("blocking command ok {}", provider.levels[1]);

    // 6 — query, through the blocking client, with a reply other than
    // round trip 4's.
    provider.average = api::Average::new(9).expect("9 is inside Average's range");
    let done = AtomicBool::new(false);
    let (reply, served) = std::thread::scope(|scope| {
        let serving = scope.spawn(|| serve_until_done(&mut handler, &mut provider, &done));
        let _ends_the_loop = DoneOnDrop(&done);
        let reply =
            blocking_client.average(api::Window::new(10).expect("10 is inside Window's range"));
        done.store(true, Ordering::Release);
        let served = serving.join().expect("the serving thread does not panic");
        (reply, served)
    });
    assert_eq!(served, Ok(()));
    let reply = reply.expect("the query is served within the timeout");
    assert_eq!(reply.get(), 9);
    println!("blocking query ok {}", reply.get());

    // 7 — podbuf codec
    // The value goes through the generated podbuf codec alone, outside the
    // loopback: encoded into the type's own buffer, verified, and decoded.
    // 21.5 is a half degree, which `Temperature` (an integer) cannot hold.
    {
        let setpoint = api::Setpoint::new(21.5).expect("21.5 is inside Setpoint's range");
        let mut buf = <api::Setpoint as Payload<Podbuf>>::BUFFER;
        let encoded = Ref::<api::Setpoint, Podbuf>::encode(&setpoint, buf.as_mut())
            .expect("the setpoint is encoded");
        let verified =
            Ref::<api::Setpoint, Podbuf>::verify(encoded.bytes()).expect("the bytes verify");
        let decoded = verified.decode();
        assert_eq!(decoded.get(), 21.5);
        println!("podbuf round trip: {}", decoded.get());
    }

    // 8 — component bind
    // The faces are bound through the component markers of the generated
    // `instances` tree: `Climate` provides the cabin interface and `Panel`
    // requires it. The compiler checks, for each bind, that the marker
    // implements `Provides` or `Requires` for the interface and that the face
    // is a provider face or a consumer face. At run time the value goes
    // through the bound publisher and the bound client. `LoopbackSource` hands
    // out a port of the one store whichever interface or catalog it is asked
    // for, so the output does not tell a bind from a face built directly over
    // `rt.attach()`; 33 differs from the 21 that round trip 1 left published,
    // so a client that read the older value fails here.
    {
        let source = LoopbackSource(&rt);
        // ANCHOR: component-bind
        let mut publisher: cabin::Publisher<_> =
            Climate::provide(&source).expect("the source hands out a port");
        let client: cabin::Client<_> =
            Panel::require(&source).expect("the source hands out a port");
        // ANCHOR_END: component-bind
        publisher
            .temperature(api::Temperature::new(33).expect("33 is inside Temperature's range"))
            .expect("publish temperature");
        publisher.commit();
        let sample = client.temperature().expect("read temperature");
        assert_eq!(sample.value.get(), 33);
        println!("component bind round trip: {}", sample.value.get());
    }
}

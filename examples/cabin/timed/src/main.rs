//! The timed bind of a component, against the crate that `ridl build --emit
//! rust` writes for `cabin.ridl`.
//!
//! `Climate::timed_publisher` binds the generated `Publisher` over a port that
//! `ridl-rt-timed` wraps, so the timing that `cabin.ridl` declares for the
//! `temperature` signal (`@10ms`, a strict period) applies to what the
//! publisher writes. A timer sends what the wrapper holds. This program runs
//! the timer on a thread of its own, sends one temperature through the face,
//! reads it back through a `Panel::require` client over the same loopback, and
//! ends the timer by dropping every clone of the wrapper.
//!
//! `just demo` runs it and matches the line that it prints, which carries the
//! value that travelled. The program exits non-zero when the value does not
//! arrive or is not the one that was sent.

use std::thread::sleep;
use std::time::{Duration, Instant};

// ANCHOR: timed-bind
use api::cabin::prelude::*;
use api::cabin::{Client, Publisher};
use ridl_rt::attach::{Component, PortSource};
use ridl_rt::contract::{CatalogRef, Interface};
use ridl_rt_timed::{TimedComponent, TimedPairExt};
use veh_cabin::instances::veh::cabin::climate::Climate;
use veh_cabin::instances::veh::cabin::panel::Panel;
use veh_cabin::veh::cabin as api;
// ANCHOR_END: timed-bind
use ridl_loopback::Loopback;

/// The ports of one `Loopback`, as a [`PortSource`]: every call attaches a new
/// aggregate to the one store. It is the same source as the one in
/// `examples/cabin/consumer`.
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

/// The period that `cabin.ridl` declares for `temperature` (`@10ms`).
const PERIOD: Duration = Duration::from_millis(10);

/// Reads the temperature until it is `expected`, for at most `limit`. The
/// timer sends a value on its own thread, so the read can run before the send.
fn wait_for(client: &Client<Loopback>, expected: i64, limit: Duration) -> Option<i64> {
    let start = Instant::now();
    loop {
        let seen = client.temperature().ok().map(|sample| sample.value.get());
        if seen == Some(expected) || start.elapsed() > limit {
            return seen;
        }
        sleep(Duration::from_millis(1));
    }
}

fn main() {
    let rt = Loopback::new(*<api::Cabin as Interface>::CATALOG);
    let source = LoopbackSource(&rt);

    // ANCHOR: timed-bind-call
    let (mut publisher, port, timer) = Climate::timed_publisher::<Publisher<_>, _>(&source)
        .expect("the source hands out a port, and the timing can be met");
    // ANCHOR_END: timed-bind-call
    // ANCHOR: timer-thread
    // The timer runs on its own thread. `spawn_thread` returns the wrapper and
    // the handle of the thread; `join` returns after every clone of the
    // wrapper is dropped.
    let (port, timer_thread) = (port, timer).spawn_thread();
    // ANCHOR_END: timer-thread
    let client: Client<_> = Panel::require(&source).expect("the source hands out a port");

    // ANCHOR: timed-send
    let value = 47;
    let first_write = Instant::now();
    publisher
        .temperature(api::Temperature::new(value).expect("47 is inside Temperature's range"))
        .expect("stage temperature");
    publisher.commit();
    let seen = wait_for(&client, value, Duration::from_secs(5));
    assert_eq!(
        seen,
        Some(value),
        "the temperature sent through the timed face arrives"
    );
    println!("timed bind round trip: {value}");
    // ANCHOR_END: timed-send

    // The strict period of 10 ms holds back a second value written inside the
    // period: the client still reads the first value right after the commit,
    // and reads the second after the period, when the timer thread sends it.
    // The check of the held value applies only when the commit and the read
    // both happened inside the period, which a stalled machine can miss.
    let held = -12;
    publisher
        .temperature(api::Temperature::new(held).expect("-12 is inside Temperature's range"))
        .expect("stage temperature");
    publisher.commit();
    let right_after = client.temperature().ok().map(|sample| sample.value.get());
    if first_write.elapsed() < PERIOD {
        assert_eq!(
            right_after,
            Some(value),
            "a value written inside the period is held"
        );
    }
    let seen = wait_for(&client, held, Duration::from_secs(5));
    assert_eq!(seen, Some(held), "the held value arrives after the period");

    // Ends the timer: every clone of the wrapper is dropped, then the thread
    // is joined.
    drop(publisher);
    drop(port);
    let report = timer_thread
        .join()
        .expect("the timer thread does not panic");
    let _ = report;
}

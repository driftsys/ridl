//! The timed bind of a component, against the crate that `ridl build --emit
//! rust` writes for `cabin.ridl`.
//!
//! `Climate::timed_publisher` binds the generated `Publisher` over a port that
//! `ridl-rt-timed` wraps, so the timing that `cabin.ridl` declares for the
//! `temperature` signal (`@10ms`, a strict period) applies to what the
//! publisher writes. A timer sends what the wrapper holds. This program runs
//! the timer on a thread of its own, sends two temperatures through the face,
//! reads them back through a `Panel::require` client over the same loopback,
//! and ends the timer by dropping every clone of the wrapper and joining its
//! thread. A watchdog thread ends the program with a non-zero status after 60 s.
//!
//! `just demo` runs it and matches the line that it prints, which carries the
//! value that travelled. The program exits non-zero when a value does not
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
use ridl_rt_timed::DrainReport;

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

/// How long the program waits for a value to arrive. It is the bound that the
/// consumer program uses for its blocking calls, long enough that a loaded
/// machine does not reach it by delay alone.
const WAIT: Duration = Duration::from_secs(10);

/// How long the whole program may run before the watchdog ends it.
const WATCHDOG: Duration = Duration::from_secs(60);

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

/// The period of the `temperature` signal, read from the descriptor of the
/// generated interface, where `cabin.ridl` declares it as `@10ms`.
fn temperature_period() -> Duration {
    let timing = <api::Cabin as Interface>::MEMBERS
        .iter()
        .find(|member| member.name == "temperature")
        .and_then(|member| member.timing)
        .expect("temperature declares a timing");
    timing
        .max
        .and_then(|period| period.to_core())
        .expect("a strict period is positive")
}

fn main() {
    // A program that does not end by itself fails here: the watchdog is a
    // detached thread that ends the process with a non-zero status, so a timer
    // thread that never joins cannot hold `just demo` for ever.
    std::thread::spawn(|| {
        sleep(WATCHDOG);
        eprintln!("timed: no result after {} s", WATCHDOG.as_secs());
        std::process::exit(1);
    });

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
    let before_first = Instant::now();
    publisher
        .temperature(api::Temperature::new(value).expect("47 is inside Temperature's range"))
        .expect("stage temperature");
    publisher.commit();
    let seen = wait_for(&client, value, WAIT);
    assert_eq!(
        seen,
        Some(value),
        "the temperature sent through the timed face arrives"
    );
    println!("timed bind round trip: {value}");
    // ANCHOR_END: timed-send

    // A strict signal sends its first write at once and stores every later
    // write; only the timer sends the stored value, at a tick of the period
    // that is anchored at the first send. So the second value arrives only
    // through the timer thread, and not before one period has passed since the
    // first write. The program checks both. It does not check the instant of
    // the send: it runs on real time, and the unit tests of `ridl-rt-timed` pin
    // that with a stepped clock.
    let second = -12;
    publisher
        .temperature(api::Temperature::new(second).expect("-12 is inside Temperature's range"))
        .expect("stage temperature");
    publisher.commit();
    let seen = wait_for(&client, second, WAIT);
    assert_eq!(
        seen,
        Some(second),
        "the timer thread delivers the second value"
    );
    // A stall of this thread can only lengthen the elapsed time, so a correct
    // run cannot fail this check.
    assert!(
        before_first.elapsed() >= temperature_period(),
        "the second value arrived before one period passed"
    );

    // Ends the timer: every clone of the wrapper is dropped, then the thread
    // is joined.
    drop(publisher);
    drop(port);
    let report = timer_thread
        .join()
        .expect("the timer thread does not panic");
    assert_eq!(
        report,
        DrainReport::default(),
        "the timer dropped, refused or failed a send"
    );
}

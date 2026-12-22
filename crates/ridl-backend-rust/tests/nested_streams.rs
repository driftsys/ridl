//! The streams and uploads of a nested interface member over `ridl-loopback`.
//!
//! It brings in the checked-in generated face of
//! `tests/fixtures/nested_streams.ridl`, where `Screen` nests two indexed
//! `Widget` instances, `slots`, and one named instance, `other`, and `Widget`
//! has a stream of named elements, a byte stream, a text stream, a byte upload
//! and a command. The provider numbers its instances 0 and 1 for `slots` and 2
//! for `other`, and the instance `i` sends the values `i * 10 + k`, so a value
//! that reaches the wrong caller shows in the test's assertion.

use std::cell::{Cell, RefCell};
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context, Poll, Wake, Waker};

use ridl_loopback::Loopback;
use ridl_rt::contract::{CatalogRef, Interface};
use ridl_rt::error::{CallError, ClientError, Transport};
use ridl_rt::face::{ByteConsumer, ByteSource, Interrupted, Source};

/// The checked-in output of `generate_face_with` over
/// `tests/fixtures/nested_streams.ridl`. It is `include!`d, never hand-edited;
/// `tests/interaction_face_regeneration.rs` compares it byte-for-byte against
/// a fresh `generate_face_with` call.
#[allow(
    dead_code,
    reason = "not every generated item is named from this file's own tests; \
              the byte-equality guard is what pins the emitter's output"
)]
#[allow(
    unused_imports,
    reason = "each interface module's `prelude` is a set of `pub use` re-exports, which \
              rustc reports as unused inside this private module when this file's tests \
              glob-import no prelude of that interface"
)]
mod generated {
    include!("generated/nested_streams.rs");
}

use generated::screen::prelude::*;
use generated::{Level, Reading};

/// The catalog the runtime is built with: the generated `CATALOG` of the
/// fixture's package.
const CATALOG: CatalogRef = *<generated::Screen as Interface>::CATALOG;

fn loopback() -> Loopback {
    Loopback::new(CATALOG)
}

fn level(value: i64) -> Level {
    Level::new(value).expect("a legal level")
}

/// Polls `future` once with the no-op waker.
fn poll_once<F: Future + Unpin>(future: &mut F) -> Poll<F::Output> {
    let waker = ridl_rt::task::noop_waker();
    let mut cx = Context::from_waker(&waker);
    Pin::new(future).poll(&mut cx)
}

/// Polls `serve`, then `step`, until `step` is ready, at most 50 times. The
/// loopback has no thread of its own, so a test that waits on a reply or on
/// an element gives `serve` a turn between its polls.
fn until<T, S: Future + Unpin>(serve: &mut S, mut step: impl FnMut() -> Poll<T>) -> T {
    for _ in 0..50 {
        let _ = poll_once(serve);
        if let Poll::Ready(value) = step() {
            return value;
        }
    }
    panic!("nothing was ready after 50 turns of serve");
}

/// What one instance of `Widget` saw: the sources it started and dropped, and
/// the bytes its upload received.
#[derive(Default)]
struct Seen {
    started: Cell<usize>,
    dropped: Cell<usize>,
    uploaded: RefCell<Vec<u8>>,
    ended: Cell<usize>,
    /// The polls of the sources of the instance, of all its streams.
    polled: Cell<usize>,
}

/// The values instance `index` sends.
fn value(index: usize, k: usize) -> i64 {
    i64::try_from(index * 10 + k).expect("a small value")
}

/// A stream of `Reading`: `left` elements, the value of the `k`th is
/// `index * 10 + k`.
struct Readings {
    index: usize,
    next: usize,
    left: usize,
    /// A source that never has an element and stores no waker.
    stuck: bool,
    seen: Rc<Seen>,
}

impl Source for Readings {
    type Item = Reading;

    fn poll_next(&mut self, _: &mut Context<'_>) -> Poll<Option<Result<Reading, Interrupted>>> {
        self.seen.polled.set(self.seen.polled.get() + 1);
        if self.stuck {
            return Poll::Pending;
        }
        if self.left == 0 {
            return Poll::Ready(None);
        }
        let element = Reading {
            level: level(value(self.index, self.next)),
        };
        self.next += 1;
        self.left -= 1;
        Poll::Ready(Some(Ok(element)))
    }
}

impl Drop for Readings {
    fn drop(&mut self) {
        self.seen.dropped.set(self.seen.dropped.get() + 1);
    }
}

/// A byte or text source that sends `data`, one byte at a time.
struct Chunks {
    data: Vec<u8>,
    at: usize,
    seen: Rc<Seen>,
}

impl ByteSource for Chunks {
    fn poll_read(
        &mut self,
        _: &mut Context<'_>,
        buf: &mut [u8],
    ) -> Poll<Result<usize, Interrupted>> {
        self.seen.polled.set(self.seen.polled.get() + 1);
        if self.at == self.data.len() {
            return Poll::Ready(Ok(0));
        }
        buf[0] = self.data[self.at];
        self.at += 1;
        Poll::Ready(Ok(1))
    }
}

impl Drop for Chunks {
    fn drop(&mut self) {
        self.seen.dropped.set(self.seen.dropped.get() + 1);
    }
}

/// The consumer of an upload: it keeps the bytes in the instance's `Seen`.
struct Receiver(Rc<Seen>);

impl ByteConsumer for Receiver {
    fn poll_write(&mut self, _: &mut Context<'_>, bytes: &[u8]) -> Poll<usize> {
        self.0.uploaded.borrow_mut().extend_from_slice(bytes);
        Poll::Ready(bytes.len())
    }

    fn end(&mut self) {
        self.0.ended.set(self.0.ended.get() + 1);
    }

    fn failed(&mut self, _: CallError) {}
}

/// The provider of one instance of `Widget`.
struct WidgetProvider {
    index: usize,
    stuck: bool,
    seen: Rc<Seen>,
}

impl generated::widget::Provider for WidgetProvider {
    type Put = Receiver;
    type History = Readings;
    type Raw = Chunks;
    type Log = Chunks;

    fn put(&mut self, _: &generated::WidgetPutParams) -> Receiver {
        Receiver(Rc::clone(&self.seen))
    }

    fn set_level(&mut self, _: &Level) {}

    fn history(&mut self, count: &Level) -> Readings {
        self.seen.started.set(self.seen.started.get() + 1);
        Readings {
            index: self.index,
            next: 0,
            left: usize::try_from(count.get()).expect("a count"),
            stuck: self.stuck,
            seen: Rc::clone(&self.seen),
        }
    }

    fn raw(&mut self, count: &Level) -> Chunks {
        let data = (0..usize::try_from(count.get()).expect("a count"))
            .map(|k| u8::try_from(value(self.index, k)).expect("a byte"))
            .collect();
        Chunks {
            data,
            at: 0,
            seen: Rc::clone(&self.seen),
        }
    }

    fn log(&mut self, count: &Level) -> Chunks {
        let data = (0..usize::try_from(count.get()).expect("a count"))
            .map(|k| value(self.index, k).to_string())
            .collect::<String>()
            .into_bytes();
        Chunks {
            data,
            at: 0,
            seen: Rc::clone(&self.seen),
        }
    }
}

/// The provider of `Screen`: instances 0 and 1 of `slots`, then `other`.
struct ScreenProvider {
    slots: [WidgetProvider; 2],
    other: WidgetProvider,
}

impl ScreenProvider {
    fn new() -> Self {
        let make = |index| WidgetProvider {
            index,
            stuck: false,
            seen: Rc::default(),
        };
        ScreenProvider {
            slots: [make(0), make(1)],
            other: make(2),
        }
    }

    fn seen(&self, index: usize) -> Rc<Seen> {
        match index {
            0 | 1 => Rc::clone(&self.slots[index].seen),
            _ => Rc::clone(&self.other.seen),
        }
    }
}

impl generated::screen::Provider for ScreenProvider {
    type Slots = WidgetProvider;
    type Other = WidgetProvider;

    fn slots(&mut self, index: usize) -> &mut WidgetProvider {
        &mut self.slots[index]
    }

    fn other(&mut self) -> &mut WidgetProvider {
        &mut self.other
    }
}

/// The next element of `stream`, with `serve` given a turn before each poll.
macro_rules! next_reading {
    ($serve:expr, $stream:expr) => {{
        let waker = ridl_rt::task::noop_waker();
        let mut cx = Context::from_waker(&waker);
        until($serve, || $stream.poll_next(&mut cx))
    }};
}

/// The stream a call resolved to.
macro_rules! open {
    ($serve:expr, $call:expr) => {
        until($serve, || poll_once(&mut $call)).unwrap_or_else(|error| panic!("{error:?}"))
    };
}

fn read(element: Option<Result<Reading, ClientError>>) -> Option<i64> {
    element.map(|element| element.expect("an element").level.get())
}

#[test]
fn two_instances_stream_at_the_same_time() {
    let rt = loopback();
    let mut provider = ScreenProvider::new();
    let mut serve = generated::screen::serve(rt.handler(), &mut provider);
    let client = generated::screen::Client::new(rt.caller());
    let mut first = client.slots(0).expect("instance 0");
    let mut second = client.slots(1).expect("instance 1");
    let mut call0 = first.history(level(3));
    let mut call1 = second.history(level(3));
    let mut stream0 = open!(&mut serve, call0);
    let mut stream1 = open!(&mut serve, call1);
    let mut got0 = Vec::new();
    let mut got1 = Vec::new();
    loop {
        let a = read(next_reading!(&mut serve, stream0));
        let b = read(next_reading!(&mut serve, stream1));
        match (a, b) {
            (Some(a), Some(b)) => {
                got0.push(a);
                got1.push(b);
            }
            (None, None) => break,
            other => panic!("the streams are the same length: {other:?}"),
        }
    }
    assert_eq!(got0, [0, 1, 2]);
    assert_eq!(got1, [10, 11, 12]);
}

#[test]
fn a_stream_and_an_upload_run_on_two_instances() {
    let rt = loopback();
    let mut provider = ScreenProvider::new();
    let seen0 = provider.seen(0);
    let seen1 = provider.seen(1);
    let mut serve = generated::screen::serve(rt.handler(), &mut provider);
    let client = generated::screen::Client::new(rt.caller());
    let mut reader = client.slots(0).expect("instance 0");
    let mut writer = client.slots(1).expect("instance 1");
    let mut call = reader.history(level(3));
    let mut stream = open!(&mut serve, call);
    let (mut ack, mut sink) = writer.put(generated::WidgetPutParams {});
    until(&mut serve, || poll_once(&mut ack)).expect("the upload is acknowledged");
    let mut got = Vec::new();
    for chunk in [&b"ab"[..], b"cde", b"f"] {
        let waker = ridl_rt::task::noop_waker();
        let mut cx = Context::from_waker(&waker);
        let taken = until(&mut serve, || sink.poll_write(&mut cx, chunk)).expect("a write");
        assert_eq!(taken, chunk.len());
        got.push(read(next_reading!(&mut serve, stream)).expect("an element"));
    }
    let waker = ridl_rt::task::noop_waker();
    let mut cx = Context::from_waker(&waker);
    until(&mut serve, || sink.poll_end(&mut cx)).expect("the end");
    for _ in 0..4 {
        let _ = poll_once(&mut serve);
    }
    assert_eq!(got, [0, 1, 2]);
    assert_eq!(*seen1.uploaded.borrow(), b"abcdef");
    assert_eq!(seen1.ended.get(), 1);
    assert!(seen0.uploaded.borrow().is_empty());
    assert_eq!(seen0.ended.get(), 0);
}

#[test]
fn each_stream_form_reaches_the_named_instance() {
    let rt = loopback();
    let mut provider = ScreenProvider::new();
    let mut serve = generated::screen::serve(rt.handler(), &mut provider);
    let client = generated::screen::Client::new(rt.caller());
    let mut other = client.other();
    let waker = ridl_rt::task::noop_waker();
    let mut cx = Context::from_waker(&waker);

    let mut values = Vec::new();
    {
        let mut call = other.history(level(3));
        let mut stream = open!(&mut serve, call);
        while let Some(element) = next_reading!(&mut serve, stream) {
            values.push(element.expect("an element").level.get());
        }
    }
    assert_eq!(values, [20, 21, 22]);

    let mut bytes = Vec::new();
    {
        let mut call = other.raw(level(3));
        let mut stream = open!(&mut serve, call);
        loop {
            let mut buf = [0u8; 8];
            let n = until(&mut serve, || stream.poll_read(&mut cx, &mut buf)).expect("a read");
            if n == 0 {
                break;
            }
            bytes.extend_from_slice(&buf[..n]);
        }
    }
    assert_eq!(bytes, [20, 21, 22]);

    let mut text = String::new();
    {
        let mut call = other.log(level(3));
        let mut stream = open!(&mut serve, call);
        while let Some(chunk) = until(&mut serve, || {
            stream
                .poll_next(&mut cx)
                .map(|chunk| chunk.map(|chunk| chunk.expect("a chunk").to_owned()))
        }) {
            text.push_str(&chunk);
        }
    }
    assert_eq!(text, "202122");
}

#[test]
fn a_second_stream_of_one_instance_is_busy() {
    let rt = loopback();
    let mut provider = ScreenProvider::new();
    let seen0 = provider.seen(0);
    let mut serve = generated::screen::serve(rt.handler(), &mut provider);
    let client = generated::screen::Client::new(rt.caller());
    let mut first = client.slots(0).expect("instance 0");
    let mut again = client.slots(0).expect("instance 0 again");
    let mut other = client.slots(1).expect("instance 1");
    let mut call = first.history(level(50));
    let mut running = open!(&mut serve, call);
    assert_eq!(read(next_reading!(&mut serve, running)), Some(0));

    let mut second = again.history(level(3));
    let refused = until(&mut serve, || {
        poll_once(&mut second).map(|outcome| outcome.map(|_| ()))
    });
    assert_eq!(
        refused,
        Err(ClientError::Call(CallError::Transport(Transport::Busy)))
    );
    assert_eq!(seen0.started.get(), 1, "the provider was not called for it");

    let mut third = other.history(level(3));
    let mut stream = open!(&mut serve, third);
    assert_eq!(read(next_reading!(&mut serve, stream)), Some(10));
}

#[test]
fn forgetting_one_stream_keeps_the_other() {
    let rt = loopback();
    let mut provider = ScreenProvider::new();
    let seen0 = provider.seen(0);
    let seen1 = provider.seen(1);
    let mut serve = generated::screen::serve(rt.handler(), &mut provider);
    let client = generated::screen::Client::new(rt.caller());
    let mut first = client.slots(0).expect("instance 0");
    let mut second = client.slots(1).expect("instance 1");
    let mut call0 = first.history(level(50));
    let mut call1 = second.history(level(5));
    let mut stream0 = open!(&mut serve, call0);
    let mut stream1 = open!(&mut serve, call1);
    assert_eq!(read(next_reading!(&mut serve, stream0)), Some(0));
    assert_eq!(read(next_reading!(&mut serve, stream1)), Some(10));
    drop(stream0);
    for _ in 0..4 {
        let _ = poll_once(&mut serve);
    }
    assert_eq!(seen0.dropped.get(), 1, "the forgotten source is dropped");
    let mut rest = Vec::new();
    while let Some(element) = next_reading!(&mut serve, stream1) {
        rest.push(element.expect("an element").level.get());
    }
    assert_eq!(rest, [11, 12, 13, 14]);
    assert_eq!(seen1.started.get(), 1);
}

/// The last poll of `stream` after the drop of `serve`: the stream reads its
/// elements still queued, then the outcome the drop settled it with, or
/// `Pending` when the drop settled nothing.
fn last_outcome(
    stream: &mut generated::widget::HistoryStream<
        '_,
        ridl_rt::port::Borrowed<'_, ridl_loopback::CallerHandle>,
    >,
) -> Poll<Option<Result<Reading, ClientError>>> {
    let waker = ridl_rt::task::noop_waker();
    let mut cx = Context::from_waker(&waker);
    loop {
        match stream.poll_next(&mut cx) {
            Poll::Ready(Some(Ok(_))) => {}
            other => break other,
        }
    }
}

/// The outcome of a stream the drop of `serve` interrupted.
fn interrupted() -> Poll<Option<Result<Reading, ClientError>>> {
    Poll::Ready(Some(Err(ClientError::Call(CallError::Transport(
        Transport::Interrupted,
    )))))
}

/// The drop of `serve` stops the streams of every kind of instance: two
/// indexed ones and the named one, each read by its own code.
#[test]
fn dropping_serve_interrupts_every_instance() {
    let rt = loopback();
    let mut provider = ScreenProvider::new();
    let seen0 = provider.seen(0);
    let seen1 = provider.seen(1);
    let seen2 = provider.seen(2);
    // The handler is lent, so it outlives `serve`: a stream is interrupted
    // only if the drop of `serve` aborts it.
    let mut handler = rt.handler();
    let mut serve = generated::screen::serve(&mut handler, &mut provider);
    let client = generated::screen::Client::new(rt.caller());
    let mut first = client.slots(0).expect("instance 0");
    let mut second = client.slots(1).expect("instance 1");
    let mut named = client.other();
    let mut call0 = first.history(level(50));
    let mut call1 = second.history(level(50));
    let mut call2 = named.history(level(50));
    let mut stream0 = open!(&mut serve, call0);
    let mut stream1 = open!(&mut serve, call1);
    let mut stream2 = open!(&mut serve, call2);
    assert_eq!(read(next_reading!(&mut serve, stream0)), Some(0));
    assert_eq!(read(next_reading!(&mut serve, stream1)), Some(10));
    assert_eq!(read(next_reading!(&mut serve, stream2)), Some(20));
    drop(serve);
    assert_eq!(last_outcome(&mut stream0), interrupted());
    assert_eq!(last_outcome(&mut stream1), interrupted());
    assert_eq!(last_outcome(&mut stream2), interrupted());
    assert_eq!(seen0.dropped.get(), 1);
    assert_eq!(seen1.dropped.get(), 1);
    assert_eq!(seen2.dropped.get(), 1);
}

/// The drop of `serve` also stops the streams of the instances of a member
/// that has many: the tiles of `Wall`.
#[test]
fn dropping_serve_interrupts_the_streams_of_the_tiles_of_a_wall() {
    // The future holds the slots of sixteen instances inline, which is more
    // than the default stack of a test thread holds.
    std::thread::Builder::new()
        .stack_size(64 << 20)
        .spawn(dropping_a_wall)
        .expect("a thread")
        .join()
        .expect("the thread finished");
}

fn dropping_a_wall() {
    let rt = loopback();
    let make = |index| WidgetProvider {
        index,
        stuck: false,
        seen: Rc::default(),
    };
    let mut provider = WallProvider {
        tiles: (0..16).map(make).collect(),
    };
    let seen0 = Rc::clone(&provider.tiles[0].seen);
    let seen8 = Rc::clone(&provider.tiles[8].seen);
    let mut handler = rt.handler();
    let mut serve = generated::wall::serve(&mut handler, &mut provider);
    let client = generated::wall::Client::new(rt.caller());
    let mut first = client.tiles(0).expect("tile 0");
    let mut eighth = client.tiles(8).expect("tile 8");
    let mut call0 = first.history(level(50));
    let mut call8 = eighth.history(level(50));
    let mut stream0 = open!(&mut serve, call0);
    let mut stream8 = open!(&mut serve, call8);
    assert_eq!(read(next_reading!(&mut serve, stream0)), Some(0));
    assert_eq!(read(next_reading!(&mut serve, stream8)), Some(80));
    drop(serve);
    assert_eq!(last_outcome(&mut stream0), interrupted());
    assert_eq!(last_outcome(&mut stream8), interrupted());
    assert_eq!(seen0.dropped.get(), 1);
    assert_eq!(seen8.dropped.get(), 1);
}

#[test]
fn serve_wakes_for_an_outer_interface_with_no_call_of_its_own() {
    let rt = loopback();
    let mut provider = ScreenProvider::new();
    let mut serve = generated::screen::serve(rt.handler(), &mut provider);
    let (waker, woken) = ridl_rt::task::flag_waker();
    let mut cx = Context::from_waker(&waker);
    assert!(Pin::new(&mut serve).poll(&mut cx).is_pending());
    assert!(!woken.take(), "nothing was sent yet");
    let client = generated::screen::Client::new(rt.caller());
    let mut view = client.slots(1).expect("instance 1");
    let mut call = view.history(level(1));
    let _ = poll_once(&mut call);
    assert!(woken.take(), "a call to an instance wakes serve");
}

/// A waker that counts its wakes.
#[derive(Default)]
struct CountWakes(AtomicUsize);

impl Wake for CountWakes {
    fn wake(self: Arc<Self>) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

/// The wakes of the poll of `serve` that takes the one claim a call to the
/// named instance sent. `send` sends the call through that instance's view.
fn wakes_of_the_poll_that_takes_a_claim(
    instance: Option<usize>,
    send: impl FnOnce(
        &mut generated::widget::Client<ridl_rt::port::Borrowed<'_, ridl_loopback::CallerHandle>>,
    ),
) -> usize {
    let rt = loopback();
    let mut provider = ScreenProvider::new();
    let mut serve = generated::screen::serve(rt.handler(), &mut provider);
    let wakes = Arc::new(CountWakes::default());
    let waker = Waker::from(Arc::clone(&wakes));
    let mut cx = Context::from_waker(&waker);
    assert!(Pin::new(&mut serve).poll(&mut cx).is_pending());
    let client = generated::screen::Client::new(rt.caller());
    let mut view = match instance {
        Some(index) => client.slots(index).expect("an instance"),
        None => client.other(),
    };
    send(&mut view);
    let before = wakes.0.load(Ordering::SeqCst);
    assert!(Pin::new(&mut serve).poll(&mut cx).is_pending());
    wakes.0.load(Ordering::SeqCst) - before
}

/// A stream the poll started has not been polled yet, and no waker is
/// registered for its source, so the poll that starts it wakes the future
/// again. A command settles in the same poll and starts nothing. The named
/// instance and an instance of the indexed member are both checked, because
/// each is read by its own code.
#[test]
fn a_stream_started_on_an_instance_wakes_serve_again() {
    for instance in [None, Some(0), Some(1)] {
        let started = wakes_of_the_poll_that_takes_a_claim(instance, |view| {
            let mut call = view.history(level(3));
            let _ = poll_once(&mut call);
            std::mem::forget(call);
        });
        let settled = wakes_of_the_poll_that_takes_a_claim(instance, |view| {
            let mut call = view.set_level(level(3));
            let _ = poll_once(&mut call);
            std::mem::forget(call);
        });
        assert_eq!(started, settled + 1, "instance {instance:?}");
    }
}

/// The provider of `Wall`: sixteen widgets.
struct WallProvider {
    tiles: Vec<WidgetProvider>,
}

impl generated::wall::Provider for WallProvider {
    type Tiles = WidgetProvider;

    fn tiles(&mut self, index: usize) -> &mut WidgetProvider {
        &mut self.tiles[index]
    }
}

/// A loopback handler with claims of its own added behind the runtime's:
/// once the runtime has no claim waiting, it presents `extra` claims of
/// ordinal 99 under the number of `Wall`, which no member has, so `dispatch`
/// settles each `Contract::UnknownInteraction`. The loopback's call table holds
/// 16 calls, fewer than the budget of one poll, so the budget is reached
/// through these. It stores no `Interest::Claim` waker.
struct Crowded {
    inner: ridl_loopback::HandlerHandle,
    extra: Rc<Cell<usize>>,
    taken: Rc<Cell<usize>>,
}

/// The ids of the added claims, far above any id the loopback gives.
const CROWD: u64 = 1 << 40;

impl ridl_rt::port::Attached for Crowded {
    fn catalog(&self) -> &CatalogRef {
        self.inner.catalog()
    }
}

impl ridl_rt::port::Encoded for Crowded {
    type Encoding = ridl_rt::encoding::FlatBuffers;
}

impl ridl_rt::port::Handler for Crowded {
    fn serve(
        &mut self,
        iface: ridl_rt::contract::InterfaceNo,
        ords: &[ridl_rt::contract::Ordinal],
    ) -> Result<(), ridl_rt::port::ServeError> {
        self.inner.serve(iface, ords)
    }

    fn next_claim(
        &mut self,
        out: &mut [u8],
    ) -> Result<Option<ridl_rt::port::Claim>, ridl_rt::port::ReadError> {
        if let Some(claim) = self.inner.next_claim(out)? {
            return Ok(Some(claim));
        }
        if self.extra.get() == 0 {
            return Ok(None);
        }
        self.extra.set(self.extra.get() - 1);
        self.taken.set(self.taken.get() + 1);
        Ok(Some(ridl_rt::port::Claim {
            id: ridl_rt::port::ClaimId(CROWD + self.taken.get() as u64),
            iface: <generated::Wall as Interface>::NUMBER,
            ord: ridl_rt::contract::Ordinal(99),
            envelope: ridl_rt::sample::Envelope {
                stamp: ridl_rt::sample::Timestamp(0),
                seq: 0,
            },
            trace: None,
            remaining: None,
            len: 0,
        }))
    }

    fn settle(
        &mut self,
        claim: ridl_rt::port::ClaimId,
        outcome: Result<&[u8], CallError>,
    ) -> Result<(), ridl_rt::port::SettleError> {
        if claim.0 > CROWD {
            return Ok(());
        }
        self.inner.settle(claim, outcome)
    }
}

impl ridl_rt::port::StreamHandler for Crowded {
    fn claim_forget(&self, claim: ridl_rt::port::ClaimId) -> ridl_rt::port::ClaimForget {
        self.inner.claim_forget(claim)
    }

    fn wake_on_claim_forget(&self, claim: ridl_rt::port::ClaimId, waker: &std::task::Waker) {
        self.inner.wake_on_claim_forget(claim, waker);
    }

    fn pull_claim(
        &mut self,
        claim: ridl_rt::port::ClaimId,
        s: ridl_rt::contract::StreamNo,
        out: &mut [u8],
    ) -> Result<ridl_rt::port::Pull, ridl_rt::port::ReadError> {
        self.inner.pull_claim(claim, s, out)
    }

    fn push_claim(
        &mut self,
        claim: ridl_rt::port::ClaimId,
        s: ridl_rt::contract::StreamNo,
        chunk: &[u8],
    ) -> Result<usize, ridl_rt::port::PushError> {
        self.inner.push_claim(claim, s, chunk)
    }

    fn end_claim(
        &mut self,
        claim: ridl_rt::port::ClaimId,
        s: ridl_rt::contract::StreamNo,
    ) -> Result<(), ridl_rt::port::PushError> {
        self.inner.end_claim(claim, s)
    }

    fn abort_claim(
        &mut self,
        claim: ridl_rt::port::ClaimId,
        s: ridl_rt::contract::StreamNo,
        e: CallError,
    ) -> Result<(), ridl_rt::port::PushError> {
        self.inner.abort_claim(claim, s, e)
    }
}

impl ridl_rt::port::Wakeable for Crowded {
    fn wake_on(&self, what: ridl_rt::port::Interest, waker: &std::task::Waker) {
        if !matches!(what, ridl_rt::port::Interest::Claim(_)) {
            self.inner.wake_on(what, waker);
        }
    }
}

/// Sixteen instances stream at once, each with a source that always has an
/// element, and the caller reads every stream between two polls of `serve`.
/// One poll of `serve` has a budget of 32 for its claims. The sources of the
/// instances are driven under budgets of their own, so a poll still takes 32
/// further claims; a budget shared with the sources would leave 16 of them. The
/// loopback's call table holds 16 calls, so that is as many instances as it can
/// run: the first 32 instances could not be starved by a smaller number.
#[test]
fn the_streams_of_sixteen_instances_do_not_spend_the_budget_of_the_claims() {
    // The future holds the slots of sixteen instances inline, which is more
    // than the default stack of a test thread holds.
    std::thread::Builder::new()
        .stack_size(64 << 20)
        .spawn(sixteen_instances)
        .expect("a thread")
        .join()
        .expect("the thread finished");
}

fn sixteen_instances() {
    let rt = loopback();
    let extra = Rc::new(Cell::new(0));
    let taken = Rc::new(Cell::new(0));
    let handler = Crowded {
        inner: rt.handler(),
        extra: Rc::clone(&extra),
        taken: Rc::clone(&taken),
    };
    let mut provider = WallProvider {
        tiles: (0..16)
            .map(|_| WidgetProvider {
                index: 0,
                stuck: false,
                seen: Rc::default(),
            })
            .collect(),
    };
    let mut serve = generated::wall::serve(handler, &mut provider);
    let client = generated::wall::Client::new(rt.caller());
    let mut views: Vec<_> = (0..16)
        .map(|index| client.tiles(index).expect("an instance"))
        .collect();
    let waker = ridl_rt::task::noop_waker();
    let mut cx = Context::from_waker(&waker);
    let mut streams = Vec::new();
    for view in views.iter_mut() {
        let mut call = view.history(level(100));
        let mut opened = None;
        for _ in 0..4 {
            let _ = poll_once(&mut serve);
            if let Poll::Ready(outcome) = poll_once(&mut call) {
                opened = Some(outcome.unwrap_or_else(|error| panic!("{error:?}")));
                break;
            }
        }
        streams.push(opened.expect("the call was taken"));
    }
    // Every source has an element ready, and the caller reads them all.
    let mut read = vec![0usize; 16];
    for _ in 0..3 {
        let _ = poll_once(&mut serve);
        for (index, stream) in streams.iter_mut().enumerate() {
            while let Poll::Ready(Some(element)) = stream.poll_next(&mut cx) {
                element.expect("an element");
                read[index] += 1;
            }
        }
    }
    assert!(read.iter().all(|count| *count > 0), "{read:?}");
    extra.set(40);
    taken.set(0);
    let _ = poll_once(&mut serve);
    assert_eq!(
        taken.get(),
        32,
        "the sources spent none of the claims' budget"
    );
}

/// The consumer and the source of one call of `Pump`: it keeps the bytes it
/// is written in the instance's `Seen`, and answers three readings with the
/// instance's values before the upload ends.
struct PumpIo {
    index: usize,
    sent: usize,
    seen: Rc<Seen>,
}

impl ByteConsumer for PumpIo {
    fn poll_write(&mut self, _: &mut Context<'_>, bytes: &[u8]) -> Poll<usize> {
        self.seen.uploaded.borrow_mut().extend_from_slice(bytes);
        Poll::Ready(bytes.len())
    }

    fn end(&mut self) {
        self.seen.ended.set(self.seen.ended.get() + 1);
    }

    fn failed(&mut self, _: CallError) {}
}

impl Source for PumpIo {
    type Item = Reading;

    fn poll_next(&mut self, _: &mut Context<'_>) -> Poll<Option<Result<Reading, Interrupted>>> {
        if self.sent < 3 {
            let element = Reading {
                level: level(value(self.index, self.sent)),
            };
            self.sent += 1;
            return Poll::Ready(Some(Ok(element)));
        }
        if self.seen.ended.get() > 0 {
            Poll::Ready(None)
        } else {
            Poll::Pending
        }
    }
}

struct PumpProvider {
    index: usize,
    seen: Rc<Seen>,
}

impl PumpProvider {
    fn io(&self) -> PumpIo {
        PumpIo {
            index: self.index,
            sent: 0,
            seen: Rc::clone(&self.seen),
        }
    }
}

impl generated::pump::Provider for PumpProvider {
    type Sum = PumpIo;
    type Pipe = PumpIo;

    fn sum(&mut self, _: &generated::PumpSumParams) -> PumpIo {
        self.io()
    }

    fn sum_reply(&mut self, upload: PumpIo) -> Level {
        level(i64::try_from(upload.seen.uploaded.borrow().len()).expect("a length"))
    }

    fn pipe(&mut self, _: &generated::PumpPipeParams) -> PumpIo {
        self.io()
    }
}

struct HubProvider {
    pumps: [PumpProvider; 2],
}

impl HubProvider {
    fn new() -> Self {
        let make = |index| PumpProvider {
            index,
            seen: Rc::default(),
        };
        HubProvider {
            pumps: [make(0), make(1)],
        }
    }
}

impl generated::hub::Provider for HubProvider {
    type Pumps = PumpProvider;

    fn pumps(&mut self, index: usize) -> &mut PumpProvider {
        &mut self.pumps[index]
    }
}

/// Writes `bytes` to `sink`, giving `serve` a turn when the sink is not ready.
macro_rules! write_all {
    ($serve:expr, $sink:expr, $bytes:expr) => {{
        let waker = ridl_rt::task::noop_waker();
        let mut cx = Context::from_waker(&waker);
        let taken = until($serve, || $sink.poll_write(&mut cx, $bytes)).expect("a write");
        assert_eq!(taken, $bytes.len());
    }};
}

/// Writes `text` to a text sink.
macro_rules! write_text {
    ($serve:expr, $sink:expr, $text:expr) => {{
        let waker = ridl_rt::task::noop_waker();
        let mut cx = Context::from_waker(&waker);
        let taken = until($serve, || $sink.poll_write_str(&mut cx, $text)).expect("a write");
        assert_eq!(taken, $text.len());
    }};
}

macro_rules! end {
    ($serve:expr, $sink:expr) => {{
        let waker = ridl_rt::task::noop_waker();
        let mut cx = Context::from_waker(&waker);
        until($serve, || $sink.poll_end(&mut cx)).expect("the end");
    }};
}

#[test]
fn a_query_upload_runs_on_two_instances_and_no_chunk_crosses() {
    let rt = loopback();
    let mut provider = HubProvider::new();
    let seen0 = Rc::clone(&provider.pumps[0].seen);
    let seen1 = Rc::clone(&provider.pumps[1].seen);
    let mut serve = generated::hub::serve(rt.handler(), &mut provider);
    let client = generated::hub::Client::new(rt.caller());
    let mut first = client.pumps(0).expect("instance 0");
    let mut second = client.pumps(1).expect("instance 1");
    let (mut call0, mut sink0) = first.sum(generated::PumpSumParams {});
    let (mut call1, mut sink1) = second.sum(generated::PumpSumParams {});
    write_all!(&mut serve, sink0, b"ab");
    write_all!(&mut serve, sink1, b"xyz");
    write_all!(&mut serve, sink0, b"c");
    end!(&mut serve, sink0);
    end!(&mut serve, sink1);
    let reply0 = until(&mut serve, || poll_once(&mut call0)).expect("a reply");
    let reply1 = until(&mut serve, || poll_once(&mut call1)).expect("a reply");
    assert_eq!(reply0.get(), 3);
    assert_eq!(reply1.get(), 3);
    assert_eq!(*seen0.uploaded.borrow(), b"abc");
    assert_eq!(*seen1.uploaded.borrow(), b"xyz");
}

#[test]
fn a_duplex_query_runs_on_two_instances_and_no_chunk_crosses() {
    let rt = loopback();
    let mut provider = HubProvider::new();
    let seen0 = Rc::clone(&provider.pumps[0].seen);
    let seen1 = Rc::clone(&provider.pumps[1].seen);
    let mut serve = generated::hub::serve(rt.handler(), &mut provider);
    let client = generated::hub::Client::new(rt.caller());
    let mut first = client.pumps(0).expect("instance 0");
    let mut second = client.pumps(1).expect("instance 1");
    let (mut call0, mut sink0) = first.pipe(generated::PumpPipeParams {});
    let (mut call1, mut sink1) = second.pipe(generated::PumpPipeParams {});
    write_text!(&mut serve, sink0, "hi");
    write_text!(&mut serve, sink1, "there");
    let mut reply0 = until(&mut serve, || poll_once(&mut call0)).expect("a reply stream");
    let mut reply1 = until(&mut serve, || poll_once(&mut call1)).expect("a reply stream");
    // The replies arrive while both uploads are open.
    let mut got0 = Vec::new();
    let mut got1 = Vec::new();
    for _ in 0..3 {
        got0.push(read(next_reading!(&mut serve, reply0)).expect("an element"));
        got1.push(read(next_reading!(&mut serve, reply1)).expect("an element"));
    }
    end!(&mut serve, sink0);
    end!(&mut serve, sink1);
    assert!(next_reading!(&mut serve, reply0).is_none());
    assert!(next_reading!(&mut serve, reply1).is_none());
    assert_eq!(got0, [0, 1, 2]);
    assert_eq!(got1, [10, 11, 12]);
    assert_eq!(*seen0.uploaded.borrow(), b"hi");
    assert_eq!(*seen1.uploaded.borrow(), b"there");
}

/// The provider of `Panel`: a stream of its own, `note`, whose values are 50
/// and up, and two widgets.
struct PanelProvider {
    note: Rc<Seen>,
    widgets: [WidgetProvider; 2],
}

impl generated::panel::Provider for PanelProvider {
    type Note = Readings;
    type Widgets = WidgetProvider;

    fn note(&mut self, count: &Level) -> Readings {
        Readings {
            index: 5,
            next: 0,
            left: usize::try_from(count.get()).expect("a count"),
            stuck: false,
            seen: Rc::clone(&self.note),
        }
    }

    fn widgets(&mut self, index: usize) -> &mut WidgetProvider {
        &mut self.widgets[index]
    }
}

/// An outer interface with a stream of its own and widgets that stream: both
/// kinds run in the same polls of `serve`, and neither waits for the other.
#[test]
fn an_own_stream_and_a_nested_stream_run_together() {
    let rt = loopback();
    let make = |index| WidgetProvider {
        index,
        stuck: false,
        seen: Rc::default(),
    };
    let mut provider = PanelProvider {
        note: Rc::default(),
        widgets: [make(0), make(1)],
    };
    let mut serve = generated::panel::serve(rt.handler(), &mut provider);
    let mut client = generated::panel::Client::new(rt.caller());
    let widget_client = generated::panel::Client::new(rt.caller());
    let mut view = widget_client.widgets(1).expect("instance 1");
    let mut own_call = client.note(level(3));
    let mut nested_call = view.history(level(3));
    let mut own = open!(&mut serve, own_call);
    let mut nested = open!(&mut serve, nested_call);
    let mut own_values = Vec::new();
    let mut nested_values = Vec::new();
    for _ in 0..3 {
        own_values.push(read(next_reading!(&mut serve, own)).expect("an element"));
        nested_values.push(read(next_reading!(&mut serve, nested)).expect("an element"));
    }
    assert_eq!(own_values, [50, 51, 52]);
    assert_eq!(nested_values, [10, 11, 12]);
}

/// A caller that forgets its call before the source has an element: the
/// check of the claim drops the source and frees the slot of that instance,
/// though the source stays `Pending` and is never polled again.
#[test]
fn a_forgotten_call_frees_the_slot_of_a_pending_source_of_an_instance() {
    let rt = loopback();
    let mut provider = ScreenProvider::new();
    provider.slots[0].stuck = true;
    let seen0 = provider.seen(0);
    let mut serve = generated::screen::serve(rt.handler(), &mut provider);
    let client = generated::screen::Client::new(rt.caller());
    let mut view = client.slots(0).expect("instance 0");
    let mut call = view.history(level(3));
    assert!(poll_once(&mut call).is_pending());
    for _ in 0..3 {
        let _ = poll_once(&mut serve);
    }
    assert_eq!(seen0.started.get(), 1);
    assert_eq!(seen0.dropped.get(), 0, "the source is pending");
    drop(call);
    for _ in 0..3 {
        let _ = poll_once(&mut serve);
    }
    assert_eq!(seen0.dropped.get(), 1, "the forgotten source is dropped");
}

/// The provider of `Spout`: its one nested interface has a stream query and
/// nothing else.
struct SpoutProvider {
    tap: TapProvider,
}

struct TapProvider {
    seen: Rc<Seen>,
}

impl generated::tap::Provider for TapProvider {
    type Tail = Readings;

    fn tail(&mut self, count: &Level) -> Readings {
        Readings {
            index: 3,
            next: 0,
            left: usize::try_from(count.get()).expect("a count"),
            stuck: false,
            seen: Rc::clone(&self.seen),
        }
    }
}

impl generated::spout::Provider for SpoutProvider {
    type Tap = TapProvider;

    fn tap(&mut self) -> &mut TapProvider {
        &mut self.tap
    }
}

/// A nested interface with a stream query alone, under an outer interface
/// with no call of its own: `serve` registers the instance's number and its
/// ordinal, so the call is served, and the poll wakes for the call. The
/// loopback serves every member of a handler that registered none, so the test
/// reads what the handler registered.
#[test]
fn serve_registers_and_wakes_for_a_nested_interface_with_only_a_stream_query() {
    let rt = loopback();
    let mut provider = SpoutProvider {
        tap: TapProvider {
            seen: Rc::default(),
        },
    };
    let mut handler = rt.handler();
    let mut serve = generated::spout::serve(&mut handler, &mut provider);
    let (waker, woken) = ridl_rt::task::flag_waker();
    let mut cx = Context::from_waker(&waker);
    assert!(Pin::new(&mut serve).poll(&mut cx).is_pending());
    assert!(!woken.take(), "nothing was sent yet");
    let client = generated::spout::Client::new(rt.caller());
    let mut view = client.tap();
    let mut call = view.tail(level(2));
    let _ = poll_once(&mut call);
    assert!(woken.take(), "a call to the instance wakes serve");
    let mut stream = open!(&mut serve, call);
    assert_eq!(read(next_reading!(&mut serve, stream)), Some(30));
    assert_eq!(read(next_reading!(&mut serve, stream)), Some(31));
    assert!(next_reading!(&mut serve, stream).is_none());
    drop(serve);
    assert_eq!(
        handler.served(),
        [(
            <generated::SpoutTap as ridl_rt::contract::NestedMember>::INSTANCES[0],
            ridl_rt::contract::Ordinal(1)
        )],
        "the number of the nested instance and the ordinal of its stream query"
    );
}

/// The wakes of the second poll of `serve` after one call to the named
/// instance of `Screen`, or to instance `index` of its indexed member,
/// started a stream: the first poll takes the claim and starts the source, the
/// second drives it. `stuck` makes the source answer `Pending` without storing
/// a waker.
fn wakes_of_the_poll_that_drives_a_source(instance: Option<usize>, stuck: bool) -> usize {
    let rt = loopback();
    let mut provider = ScreenProvider::new();
    match instance {
        Some(index) => provider.slots[index].stuck = stuck,
        None => provider.other.stuck = stuck,
    }
    let mut serve = generated::screen::serve(rt.handler(), &mut provider);
    let wakes = Arc::new(CountWakes::default());
    let waker = Waker::from(Arc::clone(&wakes));
    let mut cx = Context::from_waker(&waker);
    assert!(Pin::new(&mut serve).poll(&mut cx).is_pending());
    let client = generated::screen::Client::new(rt.caller());
    let mut view = match instance {
        Some(index) => client.slots(index).expect("an instance"),
        None => client.other(),
    };
    let mut call = view.history(level(3));
    let _ = poll_once(&mut call);
    assert!(Pin::new(&mut serve).poll(&mut cx).is_pending());
    let before = wakes.0.load(Ordering::SeqCst);
    assert!(Pin::new(&mut serve).poll(&mut cx).is_pending());
    let wakes = wakes.0.load(Ordering::SeqCst) - before;
    std::mem::forget(call);
    wakes
}

/// A source that gave an element the window took may have the next one ready
/// and has stored no waker, so the poll that drives it wakes the future again;
/// a source that is `Pending` leaves the wake to the source. The named
/// instance and the instances of the indexed member are read by different
/// code, so each is checked.
#[test]
fn a_poll_that_drives_a_ready_source_of_an_instance_wakes_serve_again() {
    for instance in [None, Some(0), Some(1)] {
        assert!(
            wakes_of_the_poll_that_drives_a_source(instance, false) > 0,
            "a ready source on instance {instance:?}"
        );
        assert_eq!(
            wakes_of_the_poll_that_drives_a_source(instance, true),
            0,
            "a pending source on instance {instance:?}"
        );
    }
}

/// The number of instances of `Hall`: one more than the budget of a poll.
const HALL: usize = 33;

/// The provider of `Hall`.
struct HallProvider {
    tiles: Vec<WidgetProvider>,
}

impl generated::hall::Provider for HallProvider {
    type Tiles = WidgetProvider;

    fn tiles(&mut self, index: usize) -> &mut WidgetProvider {
        &mut self.tiles[index]
    }
}

/// A handler that presents the claims of three loopbacks as one, so that more
/// calls than the call table of one loopback holds are open at once. A claim
/// id carries the number of its loopback above bit 40.
struct Fan {
    inners: Vec<ridl_loopback::HandlerHandle>,
}

const FAN: u64 = 1 << 40;

fn outer(inner: usize, claim: ridl_rt::port::ClaimId) -> ridl_rt::port::ClaimId {
    ridl_rt::port::ClaimId(inner as u64 * FAN + claim.0)
}

fn split(claim: ridl_rt::port::ClaimId) -> (usize, ridl_rt::port::ClaimId) {
    (
        usize::try_from(claim.0 / FAN).expect("an index"),
        ridl_rt::port::ClaimId(claim.0 % FAN),
    )
}

impl ridl_rt::port::Attached for Fan {
    fn catalog(&self) -> &CatalogRef {
        self.inners[0].catalog()
    }
}

impl ridl_rt::port::Encoded for Fan {
    type Encoding = ridl_rt::encoding::FlatBuffers;
}

impl ridl_rt::port::Handler for Fan {
    fn serve(
        &mut self,
        iface: ridl_rt::contract::InterfaceNo,
        ords: &[ridl_rt::contract::Ordinal],
    ) -> Result<(), ridl_rt::port::ServeError> {
        for inner in &mut self.inners {
            inner.serve(iface, ords)?;
        }
        Ok(())
    }

    fn next_claim(
        &mut self,
        out: &mut [u8],
    ) -> Result<Option<ridl_rt::port::Claim>, ridl_rt::port::ReadError> {
        for (index, inner) in self.inners.iter_mut().enumerate() {
            match inner.next_claim(out) {
                Ok(Some(mut claim)) => {
                    claim.id = outer(index, claim.id);
                    return Ok(Some(claim));
                }
                Ok(None) => {}
                Err(ridl_rt::port::ReadError::ShortClaim {
                    claim,
                    needed,
                    trace,
                }) => {
                    return Err(ridl_rt::port::ReadError::ShortClaim {
                        claim: outer(index, claim),
                        needed,
                        trace,
                    });
                }
                Err(error) => return Err(error),
            }
        }
        Ok(None)
    }

    fn settle(
        &mut self,
        claim: ridl_rt::port::ClaimId,
        outcome: Result<&[u8], CallError>,
    ) -> Result<(), ridl_rt::port::SettleError> {
        let (index, claim) = split(claim);
        self.inners[index].settle(claim, outcome)
    }
}

impl ridl_rt::port::StreamHandler for Fan {
    fn claim_forget(&self, claim: ridl_rt::port::ClaimId) -> ridl_rt::port::ClaimForget {
        let (index, claim) = split(claim);
        self.inners[index].claim_forget(claim)
    }

    fn wake_on_claim_forget(&self, claim: ridl_rt::port::ClaimId, waker: &Waker) {
        let (index, claim) = split(claim);
        self.inners[index].wake_on_claim_forget(claim, waker);
    }

    fn pull_claim(
        &mut self,
        claim: ridl_rt::port::ClaimId,
        s: ridl_rt::contract::StreamNo,
        out: &mut [u8],
    ) -> Result<ridl_rt::port::Pull, ridl_rt::port::ReadError> {
        let (index, claim) = split(claim);
        self.inners[index].pull_claim(claim, s, out)
    }

    fn push_claim(
        &mut self,
        claim: ridl_rt::port::ClaimId,
        s: ridl_rt::contract::StreamNo,
        chunk: &[u8],
    ) -> Result<usize, ridl_rt::port::PushError> {
        let (index, claim) = split(claim);
        self.inners[index].push_claim(claim, s, chunk)
    }

    fn end_claim(
        &mut self,
        claim: ridl_rt::port::ClaimId,
        s: ridl_rt::contract::StreamNo,
    ) -> Result<(), ridl_rt::port::PushError> {
        let (index, claim) = split(claim);
        self.inners[index].end_claim(claim, s)
    }

    fn abort_claim(
        &mut self,
        claim: ridl_rt::port::ClaimId,
        s: ridl_rt::contract::StreamNo,
        e: CallError,
    ) -> Result<(), ridl_rt::port::PushError> {
        let (index, claim) = split(claim);
        self.inners[index].abort_claim(claim, s, e)
    }
}

impl ridl_rt::port::Wakeable for Fan {
    fn wake_on(&self, what: ridl_rt::port::Interest, waker: &Waker) {
        match what {
            ridl_rt::port::Interest::ClaimStream(claim, stream) => {
                let (index, claim) = split(claim);
                self.inners[index]
                    .wake_on(ridl_rt::port::Interest::ClaimStream(claim, stream), waker);
            }
            other => {
                for inner in &self.inners {
                    inner.wake_on(other, waker);
                }
            }
        }
    }
}

/// The instances of a member each have a budget of their own for one poll.
/// `Hall` has 33 instances that stream at once from sources that always have an
/// element, one more than the budget of 32 of a poll. After the caller reads
/// every stream, one poll gives each instance an element, the last one
/// included; a budget shared by the instances would be spent before it. The call
/// table of one loopback holds 16 calls, so the claims of three loopbacks reach
/// the future through `Fan`.
#[test]
fn the_instances_of_a_member_do_not_share_one_budget() {
    // The future holds the slots of 33 instances inline, which is more than
    // the default stack of a test thread holds.
    std::thread::Builder::new()
        .stack_size(128 << 20)
        .spawn(thirty_three_instances)
        .expect("a thread")
        .join()
        .expect("the thread finished");
}

fn thirty_three_instances() {
    let loopbacks: Vec<Loopback> = (0..3).map(|_| loopback()).collect();
    let handler = Fan {
        inners: loopbacks.iter().map(Loopback::handler).collect(),
    };
    let mut provider = HallProvider {
        tiles: (0..HALL)
            .map(|_| WidgetProvider {
                index: 0,
                stuck: false,
                seen: Rc::default(),
            })
            .collect(),
    };
    let mut serve = generated::hall::serve(handler, &mut provider);
    let clients: Vec<_> = loopbacks
        .iter()
        .map(|rt| generated::hall::Client::new(rt.caller()))
        .collect();
    let mut views: Vec<_> = (0..HALL)
        .map(|index| clients[index / 16].tiles(index).expect("an instance"))
        .collect();
    let waker = ridl_rt::task::noop_waker();
    let mut cx = Context::from_waker(&waker);
    let mut streams = Vec::new();
    for view in views.iter_mut() {
        let mut call = view.history(level(100));
        let mut opened = None;
        for _ in 0..4 {
            let _ = poll_once(&mut serve);
            if let Poll::Ready(outcome) = poll_once(&mut call) {
                opened = Some(outcome.unwrap_or_else(|error| panic!("{error:?}")));
                break;
            }
        }
        streams.push(opened.expect("the call was taken"));
    }
    let mut drain = |streams: &mut [generated::widget::HistoryStream<'_, _>]| {
        let mut counts = vec![0usize; HALL];
        for (index, stream) in streams.iter_mut().enumerate() {
            while let Poll::Ready(Some(element)) = stream.poll_next(&mut cx) {
                element.expect("an element");
                counts[index] += 1;
            }
        }
        counts
    };
    for _ in 0..3 {
        let _ = poll_once(&mut serve);
        let _ = drain(&mut streams);
    }
    let _ = poll_once(&mut serve);
    let counts = drain(&mut streams);
    assert!(
        counts.iter().all(|count| *count == 1),
        "each instance sent one element in the poll: {counts:?}"
    );
}

/// The drop of `serve` stops the stream of the outer interface itself next to
/// the streams of its instances.
#[test]
fn dropping_serve_interrupts_the_own_stream_of_the_outer_interface() {
    let rt = loopback();
    let make = |index| WidgetProvider {
        index,
        stuck: false,
        seen: Rc::default(),
    };
    let note = Rc::<Seen>::default();
    let mut provider = PanelProvider {
        note: Rc::clone(&note),
        widgets: [make(0), make(1)],
    };
    let mut handler = rt.handler();
    let mut serve = generated::panel::serve(&mut handler, &mut provider);
    let mut client = generated::panel::Client::new(rt.caller());
    let mut own_call = client.note(level(50));
    let mut own = open!(&mut serve, own_call);
    assert_eq!(read(next_reading!(&mut serve, own)), Some(50));
    drop(serve);
    let waker = ridl_rt::task::noop_waker();
    let mut cx = Context::from_waker(&waker);
    let outcome = loop {
        match own.poll_next(&mut cx) {
            Poll::Ready(Some(Ok(_))) => {}
            other => break other,
        }
    };
    assert_eq!(outcome, interrupted());
    assert_eq!(note.dropped.get(), 1);
}

/// The wakes of the poll of `serve` that takes the one claim of a call to
/// `Panel`: a stream of its own, or a command to its first widget.
fn wakes_of_a_panel_claim(own_stream: bool) -> usize {
    let rt = loopback();
    let make = |index| WidgetProvider {
        index,
        stuck: false,
        seen: Rc::default(),
    };
    let mut provider = PanelProvider {
        note: Rc::default(),
        widgets: [make(0), make(1)],
    };
    let mut serve = generated::panel::serve(rt.handler(), &mut provider);
    let wakes = Arc::new(CountWakes::default());
    let waker = Waker::from(Arc::clone(&wakes));
    let mut cx = Context::from_waker(&waker);
    assert!(Pin::new(&mut serve).poll(&mut cx).is_pending());
    let mut client = generated::panel::Client::new(rt.caller());
    let widgets = generated::panel::Client::new(rt.caller());
    let mut view = widgets.widgets(0).expect("instance 0");
    if own_stream {
        let mut call = client.note(level(3));
        let _ = poll_once(&mut call);
        std::mem::forget(call);
    } else {
        let mut call = view.set_level(level(3));
        let _ = poll_once(&mut call);
        std::mem::forget(call);
    }
    let before = wakes.0.load(Ordering::SeqCst);
    assert!(Pin::new(&mut serve).poll(&mut cx).is_pending());
    wakes.0.load(Ordering::SeqCst) - before
}

/// A stream of the outer interface itself, started in a poll, wakes the future
/// again as a stream of an instance does.
#[test]
fn an_own_stream_started_beside_nested_ones_wakes_serve_again() {
    assert_eq!(
        wakes_of_a_panel_claim(true),
        wakes_of_a_panel_claim(false) + 1
    );
}

/// Prints the size in bytes of the server object of `Widget` and of the
/// interfaces that nest it, as the records quote it: `size_of_val` of what
/// `serve` returns, over the handler of `ridl-loopback` and the providers of
/// this file. The sizes follow the target and the provider types, so the test
/// asserts nothing. Run it with
/// `cargo test -p ridl-backend-rust --test nested_streams -- --ignored --nocapture server_object_sizes`.
#[test]
#[ignore = "prints the sizes of the server objects"]
fn server_object_sizes() {
    // Building a server object needs stack space of about its size.
    std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(|| {
            let rt = loopback();
            let make = |index| WidgetProvider {
                index,
                stuck: false,
                seen: Rc::default(),
            };
            let mut widget = make(0);
            let serve = generated::widget::serve(rt.handler(), &mut widget);
            println!("Widget: {}", std::mem::size_of_val(&serve));
            drop(serve);
            let mut screen = ScreenProvider::new();
            let serve = generated::screen::serve(rt.handler(), &mut screen);
            println!("Screen (3 widgets): {}", std::mem::size_of_val(&serve));
            drop(serve);
            let mut wall = WallProvider {
                tiles: (0..16).map(make).collect(),
            };
            let serve = generated::wall::serve(rt.handler(), &mut wall);
            println!("Wall (16 widgets): {}", std::mem::size_of_val(&serve));
            drop(serve);
            let mut hall = HallProvider {
                tiles: (0..HALL).map(make).collect(),
            };
            let serve = generated::hall::serve(rt.handler(), &mut hall);
            println!("Hall ({HALL} widgets): {}", std::mem::size_of_val(&serve));
        })
        .expect("a thread")
        .join()
        .expect("the thread finished");
}

/// The wakes of the poll of `serve` that takes the one claim of a call to tile
/// 5 of `Wall`: a stream, or a command that settles in the same poll.
fn wakes_of_a_wall_claim(stream: bool) -> usize {
    let rt = loopback();
    let mut provider = WallProvider {
        tiles: (0..16)
            .map(|index| WidgetProvider {
                index,
                stuck: false,
                seen: Rc::default(),
            })
            .collect(),
    };
    let mut serve = generated::wall::serve(rt.handler(), &mut provider);
    let wakes = Arc::new(CountWakes::default());
    let waker = Waker::from(Arc::clone(&wakes));
    let mut cx = Context::from_waker(&waker);
    assert!(Pin::new(&mut serve).poll(&mut cx).is_pending());
    let client = generated::wall::Client::new(rt.caller());
    let mut view = client.tiles(5).expect("tile 5");
    if stream {
        let mut call = view.history(level(3));
        let _ = poll_once(&mut call);
        std::mem::forget(call);
    } else {
        let mut call = view.set_level(level(3));
        let _ = poll_once(&mut call);
        std::mem::forget(call);
    }
    let before = wakes.0.load(Ordering::SeqCst);
    assert!(Pin::new(&mut serve).poll(&mut cx).is_pending());
    wakes.0.load(Ordering::SeqCst) - before
}

/// A stream started on a tile of a member that has many instances wakes the
/// future again, as on the instances of `Screen`.
#[test]
fn a_stream_started_on_a_tile_of_a_wall_wakes_serve_again() {
    std::thread::Builder::new()
        .stack_size(64 << 20)
        .spawn(|| {
            assert_eq!(
                wakes_of_a_wall_claim(true),
                wakes_of_a_wall_claim(false) + 1
            );
        })
        .expect("a thread")
        .join()
        .expect("the thread finished");
}

/// The three streams of one instance of `Screen` advance together: the poll
/// that takes the three claims starts the three sources, and the next poll
/// polls each of them once, so the budget of an instance is no smaller than
/// its number of stream slots.
fn three_streams_advance_together(instance: Option<usize>) {
    let rt = loopback();
    let mut provider = ScreenProvider::new();
    let seen = provider.seen(instance.unwrap_or(2));
    let mut serve = generated::screen::serve(rt.handler(), &mut provider);
    let client = generated::screen::Client::new(rt.caller());
    let view = || match instance {
        Some(index) => client.slots(index).expect("an instance"),
        None => client.other(),
    };
    let (mut first, mut second, mut third) = (view(), view(), view());
    let mut history = first.history(level(50));
    let mut raw = second.raw(level(50));
    let mut log = third.log(level(50));
    assert!(poll_once(&mut history).is_pending());
    assert!(poll_once(&mut raw).is_pending());
    assert!(poll_once(&mut log).is_pending());
    let _ = poll_once(&mut serve);
    assert_eq!(seen.started.get(), 1, "the history source started");
    let before = seen.polled.get();
    let _ = poll_once(&mut serve);
    assert_eq!(
        seen.polled.get() - before,
        3,
        "each source was polled once, instance {instance:?}"
    );
    std::mem::forget((history, raw, log));
}

#[test]
fn one_poll_advances_the_three_streams_of_an_instance_together() {
    for instance in [None, Some(0)] {
        three_streams_advance_together(instance);
    }
}

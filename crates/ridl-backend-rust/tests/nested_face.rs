//! The round trip of a nested interface member over `ridl-loopback`.
//!
//! It brings in the checked-in generated face of
//! `tests/fixtures/nested_face.ridl`, where `Screen` nests five indexed
//! `Widget` instances, `slots`, and one named instance, `slot0`. The tests
//! read, call and subscribe through the views the outer `Client` hands out,
//! and check that each view works under its own instance's number.

#[path = "support/ir.rs"]
mod ir;
#[allow(
    dead_code,
    reason = "this file uses `RecordingPorts` and its log, not every double of the module"
)]
mod support;

use std::future::Future;
use std::task::{Context, Poll};

use ridl_loopback::Loopback;
use ridl_rt::contract::{CatalogRef, Interaction, Interface, InterfaceNo, Ordinal};
use ridl_rt::encoding::FlatBuffers;
use ridl_rt::error::Contract;
use ridl_rt::payload::Ref;
use ridl_rt::port::{Clock, EventSink, Handler, Interest, ReadError, SignalWriter};
use ridl_rt::sample::{Duration, Timestamp};

use support::doubles::{Op, RecordingPorts};

/// The checked-in output of `generate_face_with` over
/// `tests/fixtures/nested_face.ridl`. It is `include!`d, never hand-edited;
/// `tests/interaction_face_regeneration.rs` compares it byte-for-byte
/// against a fresh `generate_face_with` call.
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
    include!("generated/nested_face.rs");
}

use generated::screen::prelude::*;
use generated::{Level, Pair};

/// `start` moved forward by `by`.
fn later(start: Timestamp, by: i64) -> Timestamp {
    Timestamp(start.0 + by)
}

/// The catalog the runtime is built with: the generated `CATALOG` of the
/// fixture's package. `support::doubles` reads it as `crate::CATALOG`.
const CATALOG: CatalogRef = *<generated::Screen as Interface>::CATALOG;

/// The interface number of the outer interface.
const SCREEN: InterfaceNo = <generated::Screen as Interface>::NUMBER;

/// The interface number of the instance at row `row` of `Screen::NESTED`.
fn instance(row: usize) -> InterfaceNo {
    <generated::Screen as Interface>::NESTED[row].number
}

/// The interface number of instance `index` of `slots`, found by its catalog
/// row name, not by its row: the rows are in the order of the numbers.
fn slot(index: usize) -> InterfaceNo {
    let name = format!("Screen.slots.{index}");
    <generated::Screen as Interface>::NESTED
        .iter()
        .find(|instance| instance.name == name)
        .unwrap_or_else(|| panic!("no instance named {name}"))
        .number
}

/// The interface number of `slot0`.
fn slot0() -> InterfaceNo {
    <generated::Screen as Interface>::NESTED
        .iter()
        .find(|instance| instance.name == "Screen.slot0")
        .expect("an instance named Screen.slot0")
        .number
}

/// The marker type of `slots` lists its instances in index order, and an
/// `Instance` of it holds the number of the instance at that index. The rows of
/// `Screen::NESTED` are in the order of the numbers, so the test finds each
/// instance's row by its catalog row name, as `slot` does.
#[test]
fn a_nested_member_marker_lists_its_instances_in_index_order() {
    use ridl_rt::contract::{Instance, NestedMember};
    for (index, number) in <generated::ScreenSlots as NestedMember>::INSTANCES
        .iter()
        .enumerate()
    {
        let row = <generated::Screen as Interface>::NESTED
            .iter()
            .find(|n| n.number == *number)
            .unwrap();
        assert_eq!(row.name, format!("Screen.slots.{index}"));
        assert_eq!(
            Instance::<generated::ScreenSlots>::new(index)
                .unwrap()
                .number(),
            *number
        );
        assert_eq!(*number, slot(index));
    }
    assert_eq!(<generated::ScreenSlots as NestedMember>::INSTANCES.len(), 5);
    assert!(Instance::<generated::ScreenSlots>::new(5).is_none());
}

/// The named form has one instance.
#[test]
fn the_named_form_has_one_instance() {
    use ridl_rt::contract::{Instance, NestedMember};
    let only = Instance::<generated::ScreenSlot0>::new(0).unwrap().number();
    let row = <generated::Screen as Interface>::NESTED
        .iter()
        .find(|n| n.number == only)
        .unwrap();
    assert_eq!(row.name, "Screen.slot0");
    assert_eq!(<generated::ScreenSlot0 as NestedMember>::INSTANCES.len(), 1);
}

fn loopback() -> Loopback {
    Loopback::new(CATALOG)
}

fn level(value: i64) -> Level {
    Level::new(value).expect("a legal level")
}

fn pair(a: i64) -> Pair {
    Pair {
        a: level(a),
        b: level(0),
        c: level(0),
    }
}

/// Polls `future` once with the no-op waker.
fn poll_once<F: Future + Unpin>(future: &mut F) -> Poll<F::Output> {
    let waker = ridl_rt::task::noop_waker();
    let mut cx = Context::from_waker(&waker);
    std::pin::Pin::new(future).poll(&mut cx)
}

/// Writes `value` to signal `level` under interface number `iface`, through
/// the raw writer.
fn write_level(rt: &Loopback, iface: InterfaceNo, value: i64) {
    let mut buf = [0u8; 64];
    let encoded = Ref::<Level, FlatBuffers>::encode(&level(value), &mut buf).expect("encode");
    let mut writer = rt.writer();
    writer
        .set(
            iface,
            <generated::WidgetLevel as Interaction>::MEMBER.ordinal,
            encoded.bytes(),
        )
        .expect("set");
    writer.commit();
}

/// Raises `moved` with `a` under interface number `iface`, through the raw
/// sink.
fn raise_moved(rt: &Loopback, iface: InterfaceNo, a: i64) {
    let mut buf = [0u8; 128];
    let encoded = Ref::<Pair, FlatBuffers>::encode(&pair(a), &mut buf).expect("encode");
    rt.sink()
        .raise(
            iface,
            <generated::WidgetMoved as Interaction>::MEMBER.ordinal,
            encoded.bytes(),
            None,
        )
        .expect("raise");
}

/// Raises `dimmed` with `value` under `Screen`'s number, through the raw
/// sink.
fn raise_dimmed(rt: &Loopback, value: i64) {
    let mut buf = [0u8; 64];
    let encoded = Ref::<Level, FlatBuffers>::encode(&level(value), &mut buf).expect("encode");
    rt.sink()
        .raise(
            SCREEN,
            <generated::ScreenDimmed as Interaction>::MEMBER.ordinal,
            encoded.bytes(),
            None,
        )
        .expect("raise");
}

#[test]
fn the_outer_and_the_nested_interface_have_their_own_numbers() {
    assert_ne!(
        <generated::Screen as Interface>::NUMBER,
        <generated::Widget as Interface>::NUMBER
    );
}

/// The instances are listed in the order of their numbers, and each member's
/// instances carry the nested interface's members.
#[test]
fn the_instances_are_listed_by_number_with_the_nested_members() {
    let nested = <generated::Screen as Interface>::NESTED;
    assert_eq!(nested.len(), 6);
    for pair in nested.windows(2) {
        assert!(pair[0].number < pair[1].number, "{nested:?}");
    }
    for instance in nested {
        assert!(std::ptr::eq(
            instance.members,
            <generated::Widget as Interface>::MEMBERS
        ));
        assert_ne!(instance.number, SCREEN);
        assert_ne!(instance.number, <generated::Widget as Interface>::NUMBER);
    }
}

#[test]
fn a_view_reads_the_signal_of_its_instance() {
    let mut rt = loopback();
    write_level(&rt, slot(2), 30);
    write_level(&rt, slot(0), 10);
    write_level(&rt, slot0(), 70);
    let screen = generated::screen::Client::new(&mut rt);
    let two = screen.slots(2).expect("index 2");
    let zero = screen.slots(0).expect("index 0");
    let named = screen.slot0();
    assert_eq!(two.level().expect("read").value.get(), 30);
    assert_eq!(zero.level().expect("read").value.get(), 10);
    assert_eq!(named.level().expect("read").value.get(), 70);
    // An instance that was never written reads its init value.
    let one = screen.slots(1).expect("index 1");
    assert_eq!(
        one.level().expect("read").provenance,
        ridl_rt::sample::Provenance::Init
    );
}

#[test]
fn a_view_calls_under_its_instance_number() {
    let rt = loopback();
    let set_level = <generated::WidgetSetLevel as Interaction>::MEMBER.ordinal;
    let mut handler = rt.handler();
    handler.serve(slot(2), &[set_level]).expect("serve");
    handler.serve(slot0(), &[set_level]).expect("serve");
    let screen = generated::screen::Client::new(RecordingPorts::new(&rt));
    let mut two = screen.slots(2).expect("index 2");
    let mut named = screen.slot0();
    let _first = two.set_level(level(5));
    let _second = named.set_level(level(6));
    let mut buf = [0u8; 256];
    let first = handler
        .next_claim(&mut buf)
        .expect("read")
        .expect("a claim");
    assert_eq!((first.iface, first.ord), (slot(2), set_level));
    let second = handler
        .next_claim(&mut buf)
        .expect("read")
        .expect("a claim");
    assert_eq!((second.iface, second.ord), (slot0(), set_level));
}

#[test]
fn an_instance_event_reaches_the_outer_event_enum() {
    let mut rt = loopback();
    let mut screen = generated::screen::Client::new(RecordingPorts::new(&rt));
    screen.subscribe_dimmed().expect("subscribe");
    {
        use generated::widget::Subscribe as _;
        screen
            .slots(2)
            .expect("index 2")
            .subscribe_moved()
            .expect("subscribe");
        screen.slot0().subscribe_moved().expect("subscribe");
    }
    raise_moved(&rt, slot(2), 12);
    raise_dimmed(&rt, 40);
    raise_moved(&rt, slot0(), 13);
    let mut next = screen.next_event();
    match poll_once(&mut next) {
        Poll::Ready(Ok(generated::screen::Event::Slots(
            2,
            generated::widget::Event::Moved(occurrence),
        ))) => {
            assert_eq!(occurrence.payload.expect("a valid payload"), pair(12));
        }
        other => panic!("expected Slots(2, Moved), got {other:?}"),
    }
    match poll_once(&mut next) {
        Poll::Ready(Ok(generated::screen::Event::Dimmed(occurrence))) => {
            assert_eq!(occurrence.payload.expect("a valid payload").get(), 40);
        }
        other => panic!("expected Dimmed, got {other:?}"),
    }
    match poll_once(&mut next) {
        Poll::Ready(Ok(generated::screen::Event::Slot0(generated::widget::Event::Moved(
            occurrence,
        )))) => {
            assert_eq!(occurrence.payload.expect("a valid payload"), pair(13));
        }
        other => panic!("expected Slot0(Moved), got {other:?}"),
    }
    assert!(poll_once(&mut next).is_pending());
    drop(next);
    let _ = &mut rt;
}

#[test]
fn a_view_takes_no_event() {
    let rt = loopback();
    let mut screen = generated::screen::Client::new(RecordingPorts::new(&rt));
    {
        use generated::widget::Subscribe as _;
        screen
            .slots(0)
            .expect("index 0")
            .subscribe_moved()
            .expect("subscribe");
    }
    raise_moved(&rt, slot(0), 3);
    {
        let mut view = screen.slots(0).expect("index 0");
        let mut next = view.next_event();
        assert!(matches!(
            poll_once(&mut next),
            Poll::Ready(Err(ReadError::Borrowed))
        ));
    }
    let mut next = screen.next_event();
    assert!(matches!(
        poll_once(&mut next),
        Poll::Ready(Ok(generated::screen::Event::Slots(
            0,
            generated::widget::Event::Moved(_)
        )))
    ));
}

#[test]
fn an_index_past_the_count_is_none() {
    let mut rt = loopback();
    let screen = generated::screen::Client::new(&mut rt);
    assert_eq!(generated::screen::Client::<&mut Loopback>::SLOTS, 5);
    assert!(screen.slots(4).is_some());
    assert!(screen.slots(5).is_none());
    assert!(screen.slots(usize::MAX).is_none());
}

#[test]
fn next_event_waits_on_every_instance_number() {
    let rt = loopback();
    let ports = RecordingPorts::new(&rt);
    let log = ports.log();
    let mut screen = generated::screen::Client::new(ports);
    let mut next = screen.next_event();
    assert!(poll_once(&mut next).is_pending());
    let waits: Vec<InterfaceNo> = log
        .borrow()
        .iter()
        .filter_map(|op| match op {
            Op::WakeOn(Interest::Event(number)) => Some(*number),
            _ => None,
        })
        .collect();
    let mut expected: Vec<InterfaceNo> = vec![SCREEN];
    expected.extend((0..6).map(instance));
    let mut sorted = waits.clone();
    sorted.sort();
    expected.sort();
    assert_eq!(sorted, expected, "one wait per number, got {waits:?}");
}

/// The event read of the nested face, called directly with a number other
/// than its type's own: it decodes an occurrence under that number and
/// refuses one under the type's own number, which is another interface's.
#[test]
fn the_nested_event_read_checks_the_number_it_is_given() {
    let mut rt = loopback();
    let widget = <generated::Widget as Interface>::NUMBER;
    let moved = <generated::WidgetMoved as Interaction>::MEMBER.ordinal;
    let mut source = rt.source();
    ridl_rt::port::EventSource::subscribe(&mut source, slot(1), &[moved]).expect("subscribe");
    ridl_rt::port::EventSource::subscribe(&mut source, widget, &[moved]).expect("subscribe");
    raise_moved(&rt, slot(1), 8);
    raise_moved(&rt, widget, 9);
    match generated::widget::poll_next_event(&mut source, slot(1)) {
        Ok(Some(generated::widget::Event::Moved(occurrence))) => {
            assert_eq!(occurrence.payload.expect("a valid payload"), pair(8));
        }
        other => panic!("expected Moved, got {other:?}"),
    }
    assert!(matches!(
        generated::widget::poll_next_event(&mut source, slot(1)),
        Err(ReadError::Contract(Contract::UnknownInteraction))
    ));
    let _ = (&mut rt, Ordinal(0));
}

/// The outer buffers are at least as large as the nested interface's, and
/// strictly larger than `Screen`'s own payloads need, because `Pair` is the
/// largest payload of the fixture. The sizes are constants, so the checks are
/// evaluated when this file compiles.
#[test]
fn the_outer_buffers_hold_the_nested_payloads() {
    use ridl_rt::contract::Sizes;
    use ridl_rt::payload::Payload;
    type S = generated::Screen;
    type W = generated::Widget;
    const {
        assert!(
            <S as Sizes<FlatBuffers>>::MAX_BUFFER_SIZE
                >= <W as Sizes<FlatBuffers>>::MAX_BUFFER_SIZE
        );
        assert!(
            <S as Sizes<FlatBuffers>>::EVENT_SOURCE_BUFFER_SIZE
                >= <W as Sizes<FlatBuffers>>::EVENT_SOURCE_BUFFER_SIZE
        );
        assert!(
            <S as Sizes<FlatBuffers>>::EVENT_SOURCE_BUFFER_SIZE
                > <Level as Payload<FlatBuffers>>::MAX_SIZE
        );
    }
}

/// Writes `level` with `value` under interface number `iface` as raw bytes:
/// the encoding of 37 with that byte replaced, so a value outside `Level`'s
/// range can be written past the encoder, which refuses it.
fn write_raw_level(rt: &Loopback, iface: InterfaceNo, value: u8) {
    let mut buf = [0u8; 64];
    let encoded = Ref::<Level, FlatBuffers>::encode(&level(37), &mut buf).expect("encode");
    let mut bytes = encoded.bytes().to_vec();
    let at: Vec<usize> = (0..bytes.len()).filter(|&i| bytes[i] == 37).collect();
    assert_eq!(at.len(), 1, "one byte holds the value: {bytes:?}");
    bytes[at[0]] = value;
    let mut writer = rt.writer();
    writer
        .set(
            iface,
            <generated::WidgetLevel as Interaction>::MEMBER.ordinal,
            &bytes,
        )
        .expect("set");
    writer.commit();
}

/// The outer `Bind::new` registers the signal checks of every instance under
/// the instance's number. A value outside `Level`'s range under one instance
/// is then caught by the port, which keeps the instance's last good value and
/// reports the detection: the view reads the last good value under
/// `Provenance::Invalid`. Another instance reads its own value, live.
#[test]
fn each_instance_has_its_signal_checks() {
    use ridl_rt::sample::{Cause, Detection, Provenance};
    let mut rt = loopback();
    let writer_rt = rt.attach();
    {
        let screen = generated::screen::Client::new(&mut rt);
        write_level(&writer_rt, slot(2), 30);
        write_level(&writer_rt, slot(3), 40);
        write_raw_level(&writer_rt, slot(2), 200);
        let two = screen.slots(2).expect("index 2").level().expect("read");
        assert_eq!(two.value.get(), 30, "the last good value is kept");
        assert!(
            matches!(
                two.provenance,
                Provenance::Invalid(Cause::Detected(Detection::InvalidValue(_)))
            ),
            "{:?}",
            two.provenance
        );
        let three = screen.slots(3).expect("index 3").level().expect("read");
        assert_eq!(three.value.get(), 40);
        assert_eq!(three.provenance, Provenance::Live);
    }
}

// ---------------------------------------------------------------------------
// The provider side
// ---------------------------------------------------------------------------

/// The provider of one `Widget` instance: it records the levels its
/// `set_level` is given, and answers `read` with a `Pair` whose `a` is its own
/// index and whose `b` is the level it was asked at.
struct WidgetImpl {
    index: i64,
    levels: Vec<i64>,
}

impl WidgetImpl {
    fn new(index: i64) -> Self {
        WidgetImpl {
            index,
            levels: Vec::new(),
        }
    }
}

impl generated::widget::Provider for WidgetImpl {
    fn set_level(&mut self, level: &Level) {
        self.levels.push(level.get());
    }

    fn read(&mut self, at: &Level) -> Pair {
        Pair {
            a: level(self.index),
            b: *at,
            c: level(0),
        }
    }
}

/// The index `slot0`'s provider answers `read` with.
const SLOT0_INDEX: i64 = 50;

/// The provider of `Screen`: five `WidgetImpl`s for `slots`, indexed 0 to 4,
/// and one for `slot0`.
struct ScreenImpl {
    slots: Vec<WidgetImpl>,
    slot0: WidgetImpl,
}

impl ScreenImpl {
    fn new() -> Self {
        ScreenImpl {
            slots: (0..5).map(WidgetImpl::new).collect(),
            slot0: WidgetImpl::new(SLOT0_INDEX),
        }
    }
}

impl generated::screen::Provider for ScreenImpl {
    type Slots = WidgetImpl;

    fn slots(&mut self, index: usize) -> &mut WidgetImpl {
        &mut self.slots[index]
    }

    type Slot0 = WidgetImpl;

    fn slot0(&mut self) -> &mut WidgetImpl {
        &mut self.slot0
    }
}

/// Polls `serve` until it settled every waiting claim: a few polls, each of
/// which takes what the handler has.
fn serve_settled<F: Future + Unpin>(serve: &mut F) {
    for _ in 0..4 {
        assert!(
            poll_once(serve).is_pending(),
            "serve resolves only on a failure"
        );
    }
}

#[test]
fn a_command_and_a_query_reach_the_instance_they_name() {
    let rt = loopback();
    let mut provider = ScreenImpl::new();
    {
        let mut serve = generated::screen::serve(rt.handler(), &mut provider);
        let screen = generated::screen::Client::new(RecordingPorts::new(&rt));
        let mut two = screen.slots(2).expect("index 2");
        let mut zero = screen.slots(0).expect("index 0");
        let mut named = screen.slot0();
        let mut sent_two = two.set_level(level(30));
        let mut sent_zero = zero.set_level(level(10));
        let mut sent_named = named.set_level(level(5));
        serve_settled(&mut serve);
        assert!(matches!(poll_once(&mut sent_two), Poll::Ready(Ok(()))));
        assert!(matches!(poll_once(&mut sent_zero), Poll::Ready(Ok(()))));
        assert!(matches!(poll_once(&mut sent_named), Poll::Ready(Ok(()))));
        drop((sent_two, sent_zero, sent_named));
        let mut read = two.read(level(1));
        serve_settled(&mut serve);
        match poll_once(&mut read) {
            Poll::Ready(Ok(reply)) => assert_eq!(
                reply,
                Pair {
                    a: level(2),
                    b: level(1),
                    c: level(0),
                }
            ),
            other => panic!("expected the reply of instance 2, got {other:?}"),
        }
    }
    assert_eq!(provider.slots[2].levels, [30]);
    assert_eq!(provider.slots[0].levels, [10]);
    assert_eq!(provider.slot0.levels, [5]);
    for index in [1, 3, 4] {
        assert!(
            provider.slots[index].levels.is_empty(),
            "instance {index} was not called"
        );
    }
}

/// A claim of an interface outside the scope of a `ScopedPort` is refused to
/// its caller, and the generated `serve` goes on with its own interface. The
/// handler served the other interface before it was wrapped.
#[test]
fn a_foreign_claim_does_not_end_serve_over_a_scoped_port() {
    use ridl_rt::error::CallError;
    use ridl_rt::port::{Caller, ScopedPort, Side};
    let rt = loopback();
    let foreign = InterfaceNo(99);
    let mut handler = rt.handler();
    handler.serve(foreign, &[Ordinal(1)]).unwrap();
    let handler = ScopedPort::new::<generated::Screen>(handler, Side::Provider);
    let mut stranger = rt.caller();
    let mut provider = ScreenImpl::new();
    {
        let mut serve = generated::screen::serve(handler, &mut provider);
        serve_settled(&mut serve);
        let call = stranger.command(foreign, Ordinal(1), &[1], None).unwrap();
        let screen = generated::screen::Client::new(RecordingPorts::new(&rt));
        let mut two = screen.slots(2).expect("index 2");
        let mut sent = two.set_level(level(30));
        serve_settled(&mut serve);
        assert!(matches!(poll_once(&mut sent), Poll::Ready(Ok(()))));
        assert_eq!(
            stranger.ack(call),
            Some(Err(CallError::Contract(Contract::UnknownInteraction)))
        );
    }
    assert_eq!(provider.slots[2].levels, [30]);
}

#[test]
fn two_views_call_at_the_same_time() {
    let rt = loopback();
    let mut provider = ScreenImpl::new();
    let mut serve = generated::screen::serve(rt.handler(), &mut provider);
    let screen = generated::screen::Client::new(RecordingPorts::new(&rt));
    let mut two = screen.slots(2).expect("index 2");
    let mut zero = screen.slots(0).expect("index 0");
    let mut named = screen.slot0();
    let mut read_two = two.read(level(1));
    let mut read_zero = zero.read(level(1));
    let mut read_named = named.read(level(7));
    assert!(poll_once(&mut read_two).is_pending());
    assert!(poll_once(&mut read_zero).is_pending());
    serve_settled(&mut serve);
    let reply = |poll: Poll<Result<Pair, ridl_rt::error::ClientError>>| match poll {
        Poll::Ready(Ok(reply)) => (reply.a.get(), reply.b.get()),
        other => panic!("expected a reply, got {other:?}"),
    };
    assert_eq!(reply(poll_once(&mut read_zero)), (0, 1));
    assert_eq!(reply(poll_once(&mut read_two)), (2, 1));
    assert_eq!(reply(poll_once(&mut read_named)), (SLOT0_INDEX, 7));
}

#[test]
fn a_signal_and_an_event_of_an_instance_reach_only_that_instance() {
    use generated::widget::Subscribe as _;
    let rt = loopback();
    let ports = support::doubles::RecordingPublisher::new(&rt);
    let published = ports.log();
    let mut publisher = generated::screen::Publisher::new(ports);
    let mut screen = generated::screen::Client::new(RecordingPorts::new(&rt));
    screen
        .slots(2)
        .expect("index 2")
        .subscribe_moved()
        .expect("subscribe");
    screen
        .slots(0)
        .expect("index 0")
        .subscribe_moved()
        .expect("subscribe");
    publisher
        .slots(2)
        .expect("index 2")
        .level(level(30))
        .expect("set");
    publisher
        .slots(0)
        .expect("index 0")
        .level(level(10))
        .expect("set");
    publisher.commit();
    publisher
        .slots(2)
        .expect("index 2")
        .moved(pair(12))
        .expect("raise");
    assert_eq!(
        published.borrow().as_slice(),
        [
            Op::Set(
                slot(2),
                <generated::WidgetLevel as Interaction>::MEMBER.ordinal
            ),
            Op::Set(
                slot(0),
                <generated::WidgetLevel as Interaction>::MEMBER.ordinal
            ),
            Op::Raise(
                slot(2),
                <generated::WidgetMoved as Interaction>::MEMBER.ordinal
            ),
        ],
        "each view writes and raises under its instance's number"
    );
    let two = screen.slots(2).expect("index 2").level().expect("read");
    let zero = screen.slots(0).expect("index 0").level().expect("read");
    assert_eq!((two.value.get(), zero.value.get()), (30, 10));
    let mut next = screen.next_event();
    match poll_once(&mut next) {
        Poll::Ready(Ok(generated::screen::Event::Slots(
            2,
            generated::widget::Event::Moved(occurrence),
        ))) => assert_eq!(occurrence.payload.expect("a valid payload"), pair(12)),
        other => panic!("expected Slots(2, Moved), got {other:?}"),
    }
    assert!(
        poll_once(&mut next).is_pending(),
        "nothing was raised under instance 0"
    );
}

/// A commit through one view publishes the values staged under that
/// instance and no others; the outer commit then publishes the rest.
#[test]
fn a_view_commit_publishes_only_its_instance() {
    use ridl_rt::sample::Provenance;
    let mut rt = loopback();
    let mut provider = rt.attach();
    let mut publisher = generated::screen::Publisher::new(&mut provider);
    {
        let mut zero = publisher.slots(0).expect("index 0");
        let mut two = publisher.slots(2).expect("index 2");
        zero.level(level(10)).expect("set");
        two.level(level(30)).expect("set");
        zero.commit();
    }
    {
        let screen = generated::screen::Client::new(&mut rt);
        let zero = screen.slots(0).expect("index 0").level().expect("read");
        assert_eq!((zero.value.get(), zero.provenance), (10, Provenance::Live));
        let two = screen.slots(2).expect("index 2").level().expect("read");
        assert_eq!(
            two.provenance,
            Provenance::Init,
            "the instance that was not committed still reads its init value"
        );
    }
    publisher.commit();
    let screen = generated::screen::Client::new(&mut rt);
    let two = screen.slots(2).expect("index 2").level().expect("read");
    assert_eq!((two.value.get(), two.provenance), (30, Provenance::Live));
}

/// A view commit does not publish a signal that the outer interface itself
/// has staged: that one waits for the outer commit.
#[test]
fn a_view_commit_leaves_the_outer_interfaces_own_signal_staged() {
    use ridl_rt::sample::Provenance;
    let mut rt = loopback();
    let mut provider = rt.attach();
    let mut publisher = generated::screen::Publisher::new(&mut provider);
    publisher.brightness(level(70)).expect("set");
    {
        let mut zero = publisher.slots(0).expect("index 0");
        zero.level(level(10)).expect("set");
        zero.commit();
    }
    {
        let screen = generated::screen::Client::new(&mut rt);
        assert_eq!(
            screen.brightness().expect("read").provenance,
            Provenance::Init,
            "the view commit leaves the outer signal staged"
        );
    }
    publisher.commit();
    let screen = generated::screen::Client::new(&mut rt);
    let read = screen.brightness().expect("read");
    assert_eq!((read.value.get(), read.provenance), (70, Provenance::Live));
}

/// An invalidation that the outer interface staged stays staged through a
/// view commit, and the outer commit publishes it.
#[test]
fn a_view_commit_leaves_an_invalidation_of_another_interface_staged() {
    use ridl_rt::sample::Provenance;
    let mut rt = loopback();
    let mut provider = rt.attach();
    let mut publisher = generated::screen::Publisher::new(&mut provider);
    publisher.brightness(level(70)).expect("set");
    publisher.commit();
    publisher.invalidate_brightness().expect("staged");
    {
        let mut zero = publisher.slots(0).expect("index 0");
        zero.level(level(10)).expect("set");
        zero.commit();
    }
    {
        let screen = generated::screen::Client::new(&mut rt);
        assert_eq!(
            screen.brightness().expect("read").provenance,
            Provenance::Live,
            "the view commit does not publish the invalidation"
        );
    }
    publisher.commit();
    let screen = generated::screen::Client::new(&mut rt);
    assert!(matches!(
        screen.brightness().expect("read").provenance,
        Provenance::Invalid(_)
    ));
}

/// The outer commit publishes every staged instance, and the instances
/// carry the same stamp.
#[test]
fn the_outer_commit_publishes_every_instance_with_one_stamp() {
    use ridl_rt::sample::Provenance;
    let mut rt = loopback();
    let mut provider = rt.attach();
    let mut publisher = generated::screen::Publisher::new(&mut provider);
    publisher
        .slots(1)
        .expect("index 1")
        .level(level(11))
        .expect("set");
    publisher
        .slots(3)
        .expect("index 3")
        .level(level(33))
        .expect("set");
    // The clock moves after the values are staged, so a stamp read at the
    // staging would differ from the stamp of the commit.
    let staged_at = rt.now();
    rt.advance(Duration(500));
    publisher.commit();
    let screen = generated::screen::Client::new(&mut rt);
    let one = screen.slots(1).expect("index 1").level().expect("read");
    let three = screen.slots(3).expect("index 3").level().expect("read");
    assert_eq!((one.value.get(), one.provenance), (11, Provenance::Live));
    assert_eq!(
        (three.value.get(), three.provenance),
        (33, Provenance::Live)
    );
    assert_eq!(
        one.envelope.stamp, three.envelope.stamp,
        "one commit, one stamp"
    );
    assert_eq!(
        one.envelope.stamp,
        later(staged_at, 500),
        "the stamp is the time of the commit, not of the staging"
    );
}

/// A view commit stamps the values it publishes with the time of the
/// commit, not of the staging.
#[test]
fn a_view_commit_stamps_at_commit_time() {
    let mut rt = loopback();
    let mut provider = rt.attach();
    let publisher = generated::screen::Publisher::new(&mut provider);
    {
        let mut zero = publisher.slots(0).expect("index 0");
        zero.level(level(10)).expect("set");
        let staged_at = rt.now();
        rt.advance(Duration(500));
        zero.commit();
        let screen = generated::screen::Client::new(&mut rt);
        let read = screen.slots(0).expect("index 0").level().expect("read");
        assert_eq!(read.envelope.stamp, later(staged_at, 500));
    }
}

/// A view commit through a publisher over `RecordingPublisher` still
/// publishes only that instance: the recorder forwards `commit_interface`.
#[test]
fn a_view_commit_through_a_recording_publisher_publishes_only_its_instance() {
    use ridl_rt::sample::Provenance;
    let rt = loopback();
    let publisher =
        generated::screen::Publisher::new(support::doubles::RecordingPublisher::new(&rt));
    {
        let mut zero = publisher.slots(0).expect("index 0");
        let mut two = publisher.slots(2).expect("index 2");
        zero.level(level(10)).expect("set");
        two.level(level(30)).expect("set");
        zero.commit();
    }
    let screen = generated::screen::Client::new(RecordingPorts::new(&rt));
    let zero = screen.slots(0).expect("index 0").level().expect("read");
    assert_eq!((zero.value.get(), zero.provenance), (10, Provenance::Live));
    let two = screen.slots(2).expect("index 2").level().expect("read");
    assert_eq!(two.provenance, Provenance::Init);
}

/// A publisher of one interface keeps the commit of the whole port: a value
/// staged directly under a second interface of the same port is published
/// by it too.
#[test]
fn a_top_level_publisher_commit_publishes_every_interface_of_its_port() {
    use ridl_rt::sample::Provenance;
    let mut rt = loopback();
    let mut provider = rt.attach();
    let mut buf = [0u8; 64];
    let encoded = Ref::<Level, FlatBuffers>::encode(&level(44), &mut buf).expect("encode");
    SignalWriter::set(
        &mut provider,
        slot(0),
        <generated::WidgetLevel as Interaction>::MEMBER.ordinal,
        encoded.bytes(),
    )
    .expect("set");
    let mut publisher = generated::widget::Publisher::new(&mut provider);
    publisher.level(level(55)).expect("set");
    publisher.commit();
    let widget = generated::widget::Client::new(&mut rt);
    let own = widget.level().expect("read");
    assert_eq!((own.value.get(), own.provenance), (55, Provenance::Live));
    let screen = generated::screen::Client::new(&mut rt);
    let other = screen.slots(0).expect("index 0").level().expect("read");
    assert_eq!(
        (other.value.get(), other.provenance),
        (44, Provenance::Live)
    );
}

/// An outer interface with no signal of its own, whose nested member has a
/// signal, has `commit`, and it publishes the instance's value.
#[test]
fn an_outer_publisher_without_own_signals_has_commit() {
    use ridl_rt::sample::Provenance;
    let mut rt = loopback();
    let mut provider = rt.attach();
    let mut publisher = generated::panel::Publisher::new(&mut provider);
    publisher.widget().level(level(66)).expect("set");
    publisher.commit();
    let panel = generated::panel::Client::new(&mut rt);
    let read = panel.widget().level().expect("read");
    assert_eq!((read.value.get(), read.provenance), (66, Provenance::Live));
}

/// The publisher view of the named member `slot0` writes and raises under
/// `slot0`'s number, and the client reads back what it wrote. The outer
/// `Bind::new` registers `slot0`'s signal checks under that number too: a
/// value outside `Level`'s range is caught, and the view reads the last good
/// value under `Provenance::Invalid`.
#[test]
fn the_named_member_publishes_and_is_checked_under_its_own_number() {
    use generated::widget::Subscribe as _;
    use ridl_rt::sample::{Cause, Detection, Provenance};
    let rt = loopback();
    let ports = support::doubles::RecordingPublisher::new(&rt);
    let published = ports.log();
    let mut publisher = generated::screen::Publisher::new(ports);
    let mut screen = generated::screen::Client::new(RecordingPorts::new(&rt));
    screen.slot0().subscribe_moved().expect("subscribe");
    publisher.slot0().level(level(15)).expect("set");
    publisher.commit();
    publisher.slot0().moved(pair(5)).expect("raise");
    assert_eq!(
        published.borrow().as_slice(),
        [
            Op::Set(
                slot0(),
                <generated::WidgetLevel as Interaction>::MEMBER.ordinal
            ),
            Op::Raise(
                slot0(),
                <generated::WidgetMoved as Interaction>::MEMBER.ordinal
            ),
        ],
        "the view of `slot0` writes and raises under `slot0`'s number"
    );
    let read = screen.slot0().level().expect("read");
    assert_eq!((read.value.get(), read.provenance), (15, Provenance::Live));
    match poll_once(&mut screen.next_event()) {
        Poll::Ready(Ok(generated::screen::Event::Slot0(generated::widget::Event::Moved(
            occurrence,
        )))) => assert_eq!(occurrence.payload.expect("a valid payload"), pair(5)),
        other => panic!("expected Slot0(Moved), got {other:?}"),
    }
    drop(screen);
    let mut rt = loopback();
    let writer_rt = rt.attach();
    let screen = generated::screen::Client::new(&mut rt);
    write_level(&writer_rt, slot0(), 20);
    write_raw_level(&writer_rt, slot0(), 200);
    let read = screen.slot0().level().expect("read");
    assert_eq!(read.value.get(), 20, "the last good value is kept");
    assert!(
        matches!(
            read.provenance,
            Provenance::Invalid(Cause::Detected(Detection::InvalidValue(_)))
        ),
        "{:?}",
        read.provenance
    );
}

/// A view of the blocking client carries the client's timeout: a sent command
/// that no provider serves returns `Transport::Undelivered` at that timeout,
/// through an indexed and through the named view. `ridl-loopback` wakes nobody when a
/// call's bound passes, so a view with no timeout would wait forever; the
/// calls run on a second thread, and the test gives up after 10 s. The two
/// calls together wait at least twice the timeout and well under one second,
/// so a view that waits a timeout of its own fails too.
#[test]
fn a_blocking_view_returns_at_the_clients_timeout() {
    use ridl_rt::error::{CallError, ClientError, Transport};
    use ridl_rt::face::Timeout as _;
    const SHORT: std::time::Duration = std::time::Duration::from_millis(20);
    let rt = loopback();
    let (sent, answered) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let client = generated::screen::blocking::Client::new(rt).with_timeout(SHORT);
        let started = std::time::Instant::now();
        let indexed = client.slots(1).expect("index 1").set_level(level(5));
        let named = client.slot0().set_level(level(6));
        let _ = sent.send((indexed, named, started.elapsed()));
    });
    let (indexed, named, waited) = answered
        .recv_timeout(std::time::Duration::from_secs(10))
        .expect("each view returned at the client's timeout");
    assert!(
        waited >= 2 * SHORT && waited < std::time::Duration::from_secs(1),
        "the two calls waited the client's timeout each, not another bound: {waited:?}"
    );
    let undelivered = Err(ClientError::Call(CallError::Transport(
        Transport::Undelivered,
    )));
    assert_eq!(indexed, undelivered);
    assert_eq!(named, undelivered);
}

/// A handler port over the loopback's that logs each `Handler::serve` with
/// its members and each `Interest::Claim` registered with it.
struct LoggingHandler {
    inner: ridl_loopback::HandlerHandle,
    log: std::rc::Rc<std::cell::RefCell<Vec<Served>>>,
}

#[derive(Debug, PartialEq, Eq)]
enum Served {
    Serve(InterfaceNo, Vec<Ordinal>),
    WaitClaim(InterfaceNo),
}

impl ridl_rt::port::Attached for LoggingHandler {
    fn catalog(&self) -> &CatalogRef {
        self.inner.catalog()
    }
}

impl ridl_rt::port::Encoded for LoggingHandler {
    type Encoding = FlatBuffers;
}

impl Handler for LoggingHandler {
    fn serve(
        &mut self,
        iface: InterfaceNo,
        ords: &[Ordinal],
    ) -> Result<(), ridl_rt::port::ServeError> {
        self.log
            .borrow_mut()
            .push(Served::Serve(iface, ords.to_vec()));
        self.inner.serve(iface, ords)
    }

    fn next_claim(&mut self, out: &mut [u8]) -> Result<Option<ridl_rt::port::Claim>, ReadError> {
        self.inner.next_claim(out)
    }

    fn settle(
        &mut self,
        claim: ridl_rt::port::ClaimId,
        outcome: Result<&[u8], ridl_rt::error::CallError>,
    ) -> Result<(), ridl_rt::port::SettleError> {
        self.inner.settle(claim, outcome)
    }
}

impl ridl_rt::port::Wakeable for LoggingHandler {
    fn wake_on(&self, what: Interest, waker: &std::task::Waker) {
        if let Interest::Claim(number) = what {
            self.log.borrow_mut().push(Served::WaitClaim(number));
        }
        self.inner.wake_on(what, waker);
    }
}

#[test]
fn serve_waits_on_every_instance_number() {
    let rt = loopback();
    let log = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let handler = LoggingHandler {
        inner: rt.handler(),
        log: std::rc::Rc::clone(&log),
    };
    let mut provider = ScreenImpl::new();
    let mut serve = generated::screen::serve(handler, &mut provider);
    let calls = vec![
        <generated::WidgetSetLevel as Interaction>::MEMBER.ordinal,
        <generated::WidgetRead as Interaction>::MEMBER.ordinal,
    ];
    let instances: Vec<InterfaceNo> = (0..6).map(instance).collect();
    let mut served: Vec<InterfaceNo> = Vec::new();
    for entry in log.borrow_mut().drain(..) {
        match entry {
            Served::Serve(number, ords) => {
                assert_eq!(ords, calls, "{number:?} is served with Widget's calls");
                served.push(number);
            }
            Served::WaitClaim(number) => panic!("a wait before the first poll: {number:?}"),
        }
    }
    served.sort();
    assert_eq!(
        served, instances,
        "one `Handler::serve` per instance number, and none for Screen, which has no call"
    );
    assert!(poll_once(&mut serve).is_pending());
    let mut waits: Vec<InterfaceNo> = log
        .borrow()
        .iter()
        .map(|entry| match entry {
            Served::WaitClaim(number) => *number,
            Served::Serve(number, _) => panic!("a serve during a poll: {number:?}"),
        })
        .collect();
    waits.sort();
    assert_eq!(waits, instances, "one claim wait per instance number");
}

/// A refusal of the served set by the handler, at any number, is the
/// future's first outcome.
#[test]
fn a_refused_instance_serve_is_the_futures_outcome() {
    let rt = loopback();
    let handler = support::doubles::FailingHandler::refusing(
        rt.handler(),
        ridl_rt::port::ServeError::NotOwner,
    );
    let mut provider = ScreenImpl::new();
    let mut serve = generated::screen::serve(handler, &mut provider);
    assert!(matches!(
        poll_once(&mut serve),
        Poll::Ready(Err(ridl_rt::error::ProviderError::Serve(
            ridl_rt::port::ServeError::NotOwner
        )))
    ));
}

/// A claim under a number that is neither `Screen`'s nor an instance's is
/// settled `UnknownInteraction`; so is one under `Widget`'s own number, which
/// is not an instance of `Screen`. No instance's provider is called.
#[test]
fn a_claim_for_no_known_number_is_unknown() {
    let mut rt = loopback();
    let set_level = <generated::WidgetSetLevel as Interaction>::MEMBER.ordinal;
    let widget = <generated::Widget as Interface>::NUMBER;
    let mut handler = rt.handler();
    handler
        .serve(InterfaceNo(999), &[set_level])
        .expect("serve");
    handler.serve(widget, &[set_level]).expect("serve");
    let mut provider = ScreenImpl::new();
    {
        let mut serve = generated::screen::serve(handler, &mut provider);
        let mut buf = [0u8; 64];
        let encoded = Ref::<Level, FlatBuffers>::encode(&level(9), &mut buf).expect("encode");
        let bytes = encoded.bytes().to_vec();
        let unknown =
            ridl_rt::port::Caller::command(&mut rt, InterfaceNo(999), set_level, &bytes, None)
                .expect("send");
        let own =
            ridl_rt::port::Caller::command(&mut rt, widget, set_level, &bytes, None).expect("send");
        serve_settled(&mut serve);
        for (number, correlation) in [(InterfaceNo(999), unknown), (widget, own)] {
            assert_eq!(
                ridl_rt::port::Caller::ack(&mut rt, correlation),
                Some(Err(ridl_rt::error::CallError::Contract(
                    Contract::UnknownInteraction
                ))),
                "{number:?}"
            );
        }
    }
    assert!(provider.slots.iter().all(|widget| widget.levels.is_empty()));
    assert!(provider.slot0.levels.is_empty());
}

/// The provider of `Panel`: it records the levels its own `dim` is given,
/// answers its own `glow` with the level it was asked at plus one, and holds
/// one `WidgetImpl` for its named `widget`.
struct PanelImpl {
    dims: Vec<i64>,
    widget: WidgetImpl,
}

impl generated::panel::Provider for PanelImpl {
    fn dim(&mut self, level: &Level) {
        self.dims.push(level.get());
    }

    fn glow(&mut self, at: &Level) -> Level {
        level(at.get() + 1)
    }

    type Widget = WidgetImpl;

    fn widget(&mut self) -> &mut WidgetImpl {
        &mut self.widget
    }
}

/// An outer interface with calls of its own next to an instance's calls:
/// one `serve` answers both, the outer's own under its own number and the
/// instance's under the instance's number, and neither reaches the other's
/// provider.
#[test]
fn one_serve_answers_the_outer_calls_and_the_instance_calls() {
    let rt = loopback();
    let mut provider = PanelImpl {
        dims: Vec::new(),
        widget: WidgetImpl::new(SLOT0_INDEX),
    };
    {
        let mut serve = generated::panel::serve(rt.handler(), &mut provider);
        let mut panel = generated::panel::Client::new(RecordingPorts::new(&rt));
        let mut dimmed = panel.dim(level(3));
        serve_settled(&mut serve);
        assert!(matches!(poll_once(&mut dimmed), Poll::Ready(Ok(()))));
        drop(dimmed);
        let mut glow = panel.glow(level(20));
        serve_settled(&mut serve);
        match poll_once(&mut glow) {
            Poll::Ready(Ok(reply)) => assert_eq!(reply.get(), 21),
            other => panic!("expected the reply of Panel's own query, got {other:?}"),
        }
        drop(glow);
        let mut setter = panel.widget();
        let mut reader = panel.widget();
        let mut set = setter.set_level(level(4));
        let mut read = reader.read(level(6));
        serve_settled(&mut serve);
        assert!(matches!(poll_once(&mut set), Poll::Ready(Ok(()))));
        match poll_once(&mut read) {
            Poll::Ready(Ok(reply)) => assert_eq!((reply.a.get(), reply.b.get()), (SLOT0_INDEX, 6)),
            other => panic!("expected the reply of the instance, got {other:?}"),
        }
    }
    assert_eq!(provider.dims, [3], "Panel's own command reached Panel");
    assert_eq!(
        provider.widget.levels,
        [4],
        "the instance's command reached it"
    );
}

// ---------------------------------------------------------------------------
// A port that admits only the numbers of an attach table
// ---------------------------------------------------------------------------

use ridl_rt::attach::{InterfaceUse, Role};

/// A port that admits only the interface numbers of an attach table, as a
/// runtime may: `Handler::serve` refuses a number the table does not list with
/// `ServeError::NotOwner`, and `Caller::command` and `Caller::query` refuse it
/// with `SendError::Contract(Contract::UnknownInteraction)`. Every other call
/// is forwarded to `inner`.
struct Admitted<P> {
    inner: P,
    listed: &'static [InterfaceUse],
}

impl<P> Admitted<P> {
    fn admits(&self, iface: InterfaceNo) -> bool {
        self.listed.iter().any(|row| row.number == iface)
    }
}

impl<P: ridl_rt::port::Attached> ridl_rt::port::Attached for Admitted<P> {
    fn catalog(&self) -> &CatalogRef {
        self.inner.catalog()
    }
}

impl<P: ridl_rt::port::Encoded> ridl_rt::port::Encoded for Admitted<P> {
    type Encoding = P::Encoding;
}

impl<P: ridl_rt::port::Clock> ridl_rt::port::Clock for Admitted<P> {
    fn now(&self) -> ridl_rt::sample::Timestamp {
        self.inner.now()
    }
}

impl<P: ridl_rt::port::Wakeable> ridl_rt::port::Wakeable for Admitted<P> {
    fn wake_on(&self, what: Interest, waker: &std::task::Waker) {
        self.inner.wake_on(what, waker);
    }
}

impl<P: ridl_rt::port::SignalReader> ridl_rt::port::SignalReader for Admitted<P> {
    fn check_with(&self, iface: InterfaceNo, ord: Ordinal, check: ridl_rt::port::Check) {
        self.inner.check_with(iface, ord, check);
    }

    fn read(
        &self,
        iface: InterfaceNo,
        ord: Ordinal,
        out: &mut [u8],
    ) -> Result<ridl_rt::port::RawSample, ReadError> {
        self.inner.read(iface, ord, out)
    }
}

impl<P: ridl_rt::port::EventSource> ridl_rt::port::EventSource for Admitted<P> {
    fn subscribe(
        &mut self,
        iface: InterfaceNo,
        ords: &[Ordinal],
    ) -> Result<(), ridl_rt::port::SubscribeError> {
        self.inner.subscribe(iface, ords)
    }

    fn unsubscribe(&mut self, iface: InterfaceNo, ords: &[Ordinal]) {
        self.inner.unsubscribe(iface, ords);
    }

    fn next(&mut self, out: &mut [u8]) -> Result<Option<ridl_rt::port::RawOccurrence>, ReadError> {
        self.inner.next(out)
    }
}

impl<P: ridl_rt::port::Caller> ridl_rt::port::Caller for Admitted<P> {
    fn command(
        &mut self,
        iface: InterfaceNo,
        ord: Ordinal,
        args: &[u8],
        trace: Option<ridl_rt::trace::TraceContext>,
    ) -> Result<ridl_rt::port::Correlation, ridl_rt::port::SendError> {
        if !self.admits(iface) {
            return Err(ridl_rt::port::SendError::Contract(
                Contract::UnknownInteraction,
            ));
        }
        self.inner.command(iface, ord, args, trace)
    }

    fn query(
        &mut self,
        iface: InterfaceNo,
        ord: Ordinal,
        args: &[u8],
        trace: Option<ridl_rt::trace::TraceContext>,
    ) -> Result<ridl_rt::port::Correlation, ridl_rt::port::SendError> {
        if !self.admits(iface) {
            return Err(ridl_rt::port::SendError::Contract(
                Contract::UnknownInteraction,
            ));
        }
        self.inner.query(iface, ord, args, trace)
    }

    fn ack(
        &mut self,
        c: ridl_rt::port::Correlation,
    ) -> Option<Result<(), ridl_rt::error::CallError>> {
        self.inner.ack(c)
    }

    fn reply(
        &mut self,
        c: ridl_rt::port::Correlation,
        out: &mut [u8],
    ) -> Result<Option<Result<usize, ridl_rt::error::CallError>>, ReadError> {
        self.inner.reply(c, out)
    }

    fn forget(&mut self, c: ridl_rt::port::Correlation) {
        self.inner.forget(c);
    }

    fn expire_at(&mut self, c: ridl_rt::port::Correlation, deadline: ridl_rt::sample::Timestamp) {
        self.inner.expire_at(c, deadline);
    }
}

impl<P: Handler> Handler for Admitted<P> {
    fn serve(
        &mut self,
        iface: InterfaceNo,
        ords: &[Ordinal],
    ) -> Result<(), ridl_rt::port::ServeError> {
        if !self.admits(iface) {
            return Err(ridl_rt::port::ServeError::NotOwner);
        }
        self.inner.serve(iface, ords)
    }

    fn next_claim(&mut self, out: &mut [u8]) -> Result<Option<ridl_rt::port::Claim>, ReadError> {
        self.inner.next_claim(out)
    }

    fn settle(
        &mut self,
        claim: ridl_rt::port::ClaimId,
        outcome: Result<&[u8], ridl_rt::error::CallError>,
    ) -> Result<(), ridl_rt::port::SettleError> {
        self.inner.settle(claim, outcome)
    }
}

/// The attach table of a component that provides and requires `Screen`,
/// written by hand in the shape the `instances` module emits: the rows of
/// `Screen` and of its six instances. The fixture's lock-free numbers put
/// `Screen` (3) before every instance (4 to 9). That the generated module
/// writes its rows in (number, name) order is pinned by
/// `a_component_lists_each_instance_in_number_order` in `src/attach.rs`,
/// not by this table.
const TABLE: &[InterfaceUse] = &[
    InterfaceUse::of::<generated::Screen>(Role::Both),
    InterfaceUse::instance::<generated::Screen>(
        &<generated::Screen as Interface>::NESTED[0],
        Role::Both,
    ),
    InterfaceUse::instance::<generated::Screen>(
        &<generated::Screen as Interface>::NESTED[1],
        Role::Both,
    ),
    InterfaceUse::instance::<generated::Screen>(
        &<generated::Screen as Interface>::NESTED[2],
        Role::Both,
    ),
    InterfaceUse::instance::<generated::Screen>(
        &<generated::Screen as Interface>::NESTED[3],
        Role::Both,
    ),
    InterfaceUse::instance::<generated::Screen>(
        &<generated::Screen as Interface>::NESTED[4],
        Role::Both,
    ),
    InterfaceUse::instance::<generated::Screen>(
        &<generated::Screen as Interface>::NESTED[5],
        Role::Both,
    ),
];

/// The hand-written table lists `Screen` and each instance once, so the
/// tests below admit every number of the face and no other.
#[test]
fn the_table_lists_the_outer_interface_and_each_instance_once() {
    let numbers: Vec<InterfaceNo> = TABLE.iter().map(|row| row.number).collect();
    let mut expected = vec![SCREEN];
    expected.extend((0..6).map(instance));
    assert_eq!(numbers, expected);
}

#[test]
fn a_port_that_admits_the_attach_table_serves_an_instance() {
    let rt = loopback();
    let mut provider = ScreenImpl::new();
    {
        let handler = Admitted {
            inner: rt.handler(),
            listed: TABLE,
        };
        let mut serve = generated::screen::serve(handler, &mut provider);
        let screen = generated::screen::Client::new(Admitted {
            inner: RecordingPorts::new(&rt),
            listed: TABLE,
        });
        let mut two = screen.slots(2).expect("index 2");
        let mut sent = two.set_level(level(30));
        serve_settled(&mut serve);
        assert!(matches!(poll_once(&mut sent), Poll::Ready(Ok(()))));
    }
    assert_eq!(provider.slots[2].levels, [30]);
}

#[test]
fn a_port_that_admits_the_attach_table_refuses_an_unlisted_number() {
    let rt = loopback();
    let mut handler = Admitted {
        inner: rt.handler(),
        listed: TABLE,
    };
    let set_level = <generated::WidgetSetLevel as Interaction>::MEMBER.ordinal;
    assert_eq!(
        handler.serve(InterfaceNo(999), &[set_level]),
        Err(ridl_rt::port::ServeError::NotOwner)
    );
    // `Widget`'s own number is not a row of the table either: a component
    // that uses `Screen` does not use `Widget`.
    assert_eq!(
        handler.serve(<generated::Widget as Interface>::NUMBER, &[set_level]),
        Err(ridl_rt::port::ServeError::NotOwner)
    );
    assert_eq!(handler.serve(slot(2), &[set_level]), Ok(()));
}

/// An attach table that lists every instance of `Screen` but the second one
/// `serve` registers, instance 1 of `slots` at row 2 of `NESTED`.
const ALL_BUT_SECOND: &[InterfaceUse] = &[
    InterfaceUse::instance::<generated::Screen>(
        &<generated::Screen as Interface>::NESTED[0],
        Role::Both,
    ),
    InterfaceUse::instance::<generated::Screen>(
        &<generated::Screen as Interface>::NESTED[1],
        Role::Both,
    ),
    InterfaceUse::instance::<generated::Screen>(
        &<generated::Screen as Interface>::NESTED[3],
        Role::Both,
    ),
    InterfaceUse::instance::<generated::Screen>(
        &<generated::Screen as Interface>::NESTED[4],
        Role::Both,
    ),
    InterfaceUse::instance::<generated::Screen>(
        &<generated::Screen as Interface>::NESTED[5],
        Role::Both,
    ),
];

/// `serve` calls `Handler::serve` once per instance number, and stops at the
/// first refusal: here the second call, for instance 1 of `slots`, is refused,
/// no later number is served although the port admits it, and the future's
/// first outcome is that refusal. The number served before it, instance 0's,
/// stays registered with the runtime: `Handler` has no call that withdraws
/// it.
#[test]
fn a_refusal_of_a_later_instance_serve_leaves_the_earlier_numbers_registered() {
    assert_eq!(
        <generated::Screen as Interface>::NESTED[1].number,
        slot(0),
        "the first number served"
    );
    assert_eq!(
        <generated::Screen as Interface>::NESTED[2].number,
        slot(1),
        "the second number served"
    );
    let rt = loopback();
    let log = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let handler = Admitted {
        inner: LoggingHandler {
            inner: rt.handler(),
            log: std::rc::Rc::clone(&log),
        },
        listed: ALL_BUT_SECOND,
    };
    let mut provider = ScreenImpl::new();
    let mut serve = generated::screen::serve(handler, &mut provider);
    assert_eq!(
        log.borrow().as_slice(),
        [Served::Serve(
            slot(0),
            vec![
                <generated::WidgetSetLevel as Interaction>::MEMBER.ordinal,
                <generated::WidgetRead as Interaction>::MEMBER.ordinal,
            ]
        )],
        "only the number before the refusal reached the runtime"
    );
    assert!(matches!(
        poll_once(&mut serve),
        Poll::Ready(Err(ridl_rt::error::ProviderError::Serve(
            ridl_rt::port::ServeError::NotOwner
        )))
    ));
}

/// The prelude of an outer interface whose only signals are nested re-exports
/// `Publish`, so `commit` is in scope through the module's own prelude.
#[test]
fn the_prelude_of_an_outer_interface_with_nested_signals_exports_publish() {
    mod only_panel_prelude {
        use super::generated::panel::prelude::*;
        pub fn commit_through_the_prelude(
            publisher: &mut super::generated::panel::Publisher<&mut ridl_loopback::Loopback>,
        ) {
            publisher.commit();
        }
    }
    let rt = loopback();
    let mut provider = rt.attach();
    let mut publisher = generated::panel::Publisher::new(&mut provider);
    only_panel_prelude::commit_through_the_prelude(&mut publisher);
}

/// The wasm module lists the payload types of the nested interface, because
/// they are roots of the package that declares it, whether or not an outer
/// interface nests it. The module takes a type name and bytes, and no
/// interface number, so it needs nothing per instance.
#[test]
fn the_wasm_module_lists_the_nested_interface_payload_types() {
    let package = ir::compile_fixture("nested_face.ridl");
    let model = ridl_ir::codegen::lower(&package, &[]);
    let source = ridl_backend_rust::generate_wasm_module(&[0; 32], &[&model])
        .expect("the module generates")
        .rust_source;
    let dense: String = source.split_whitespace().collect();
    let head = "WASM_PAYLOAD_TYPES:&[&str]=&[";
    let start = dense.find(head).expect("the list") + head.len();
    let end = start + dense[start..].find(']').expect("the list ends");
    let names: Vec<&str> = dense[start..end]
        .split(',')
        .map(|name| name.trim_matches('"'))
        .filter(|name| !name.is_empty())
        .collect();
    assert_eq!(names, ["face.nested.Level", "face.nested.Pair"]);
}

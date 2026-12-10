//! The round trip of a nested interface member over `ridl-loopback`.
//!
//! It brings in the checked-in generated face of
//! `tests/fixtures/nested_face.ridl`, where `Screen` nests five indexed
//! `Widget` instances, `slots`, and one named instance, `slot0`. The tests
//! read, call and subscribe through the views the outer `Client` hands out,
//! and check that each view works under its own instance's number.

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
use ridl_rt::port::{EventSink, Handler, Interest, ReadError, SignalWriter};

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

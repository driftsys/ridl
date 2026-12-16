//! A registered waker is woken once when a commit publishes a signal of its
//! interface, and not by a commit that touches another interface.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::task::{Wake, Waker};

use ridl_loopback::Loopback;
use ridl_rt::contract::{CatalogHash, CatalogRef, InterfaceNo, Ordinal};
use ridl_rt::port::{SignalWake, SignalWriter};

const CAT: CatalogRef = CatalogRef {
    name: "signal-wake-test",
    hash: CatalogHash([9; 32]),
};

const NO: InterfaceNo = InterfaceNo(3);
const OTHER_NO: InterfaceNo = InterfaceNo(4);
const ORD: Ordinal = Ordinal(1);

#[derive(Default)]
struct Count(AtomicUsize);

impl Wake for Count {
    fn wake(self: Arc<Self>) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

fn counting() -> (Arc<Count>, Waker) {
    let count = Arc::new(Count::default());
    let waker = Waker::from(count.clone());
    (count, waker)
}

fn woken(count: &Count) -> usize {
    count.0.load(Ordering::SeqCst)
}

#[test]
fn commit_wakes_a_registered_waker() {
    let mut rt = Loopback::new(CAT);
    let (count, waker) = counting();
    rt.wake_on_publish(NO, &waker);
    rt.set(NO, ORD, &[1]).unwrap();
    assert_eq!(woken(&count), 0, "a staged change is not published yet");
    rt.commit();
    assert_eq!(woken(&count), 1);
}

#[test]
fn touch_and_invalidate_wake() {
    let mut rt = Loopback::new(CAT);
    rt.set(NO, ORD, &[1]).unwrap();
    rt.commit();

    let (count, waker) = counting();
    rt.wake_on_publish(NO, &waker);
    rt.touch(NO, ORD).unwrap();
    rt.commit();
    assert_eq!(woken(&count), 1);

    rt.wake_on_publish(NO, &waker);
    rt.invalidate(NO, ORD).unwrap();
    rt.commit();
    assert_eq!(woken(&count), 2);
}

#[test]
fn other_interface_does_not_wake() {
    let mut rt = Loopback::new(CAT);
    let (count, waker) = counting();
    rt.wake_on_publish(NO, &waker);
    rt.set(OTHER_NO, ORD, &[1]).unwrap();
    rt.commit();
    assert_eq!(woken(&count), 0);
}

#[test]
fn waker_fires_once() {
    let mut rt = Loopback::new(CAT);
    let (count, waker) = counting();
    rt.wake_on_publish(NO, &waker);
    rt.set(NO, ORD, &[1]).unwrap();
    rt.commit();
    rt.set(NO, ORD, &[2]).unwrap();
    rt.commit();
    assert_eq!(woken(&count), 1);
}

#[test]
fn dropped_touch_does_not_wake() {
    let mut rt = Loopback::new(CAT);
    let (count, waker) = counting();
    rt.wake_on_publish(NO, &waker);
    rt.touch(NO, ORD).unwrap();
    rt.commit();
    assert_eq!(woken(&count), 0);
}

#[test]
fn two_wakers_are_both_woken() {
    let mut rt = Loopback::new(CAT);
    let (first, first_waker) = counting();
    let (second, second_waker) = counting();
    rt.wake_on_publish(NO, &first_waker);
    rt.wake_on_publish(NO, &second_waker);
    rt.set(NO, ORD, &[1]).unwrap();
    rt.commit();
    assert_eq!(woken(&first), 1);
    assert_eq!(woken(&second), 1);
}

#[test]
fn registering_the_same_waker_twice_stores_one() {
    let mut rt = Loopback::new(CAT);
    let (count, waker) = counting();
    rt.wake_on_publish(NO, &waker);
    rt.wake_on_publish(NO, &waker.clone());
    // The caller's `Arc`, the waker and the one copy in the store; the clone
    // of the second call is dropped and was not stored.
    assert_eq!(Arc::strong_count(&count), 3);
    rt.set(NO, ORD, &[1]).unwrap();
    rt.commit();
    assert_eq!(woken(&count), 1, "one waker is stored and woken once");
}

#[test]
fn a_cancelled_waker_is_not_held_or_woken() {
    let mut rt = Loopback::new(CAT);
    let (kept, kept_waker) = counting();
    let (gone, gone_waker) = counting();
    rt.wake_on_publish(NO, &kept_waker);
    rt.wake_on_publish(NO, &gone_waker);
    rt.cancel_publish_wake(NO, &gone_waker);
    assert_eq!(
        Arc::strong_count(&gone),
        2,
        "only the caller's `Arc` and the waker remain"
    );
    rt.cancel_publish_wake(OTHER_NO, &kept_waker);
    rt.cancel_publish_wake(NO, &gone_waker);
    rt.set(NO, ORD, &[1]).unwrap();
    rt.commit();
    assert_eq!(woken(&gone), 0);
    assert_eq!(
        woken(&kept),
        1,
        "a cancel on another interface or a repeated cancel removes nothing else"
    );
}

#[test]
fn commit_interface_wakes_only_the_wakers_of_its_interface() {
    let mut rt = Loopback::new(CAT);
    let (own, own_waker) = counting();
    let (other, other_waker) = counting();
    rt.wake_on_publish(NO, &own_waker);
    rt.wake_on_publish(OTHER_NO, &other_waker);
    rt.set(NO, ORD, &[1]).unwrap();
    rt.set(OTHER_NO, ORD, &[2]).unwrap();
    rt.commit_interface(NO);
    assert_eq!(woken(&own), 1);
    assert_eq!(
        woken(&other),
        0,
        "the interface that stays staged is not woken"
    );
    rt.commit();
    assert_eq!(woken(&other), 1);
}

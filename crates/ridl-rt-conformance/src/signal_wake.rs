//! `SignalWake`: which commit wakes a registered waker, and what a
//! registration and a cancellation leave behind.
//!
//! The contract is the trait's own documentation: a waker is woken once, after
//! the next commit that publishes a signal of its interface, and is dropped
//! after it wakes; a waker that `will_wake` of a stored one is not stored
//! again; `cancel_publish_wake` removes a waker that was not woken.
//!
//! A runtime may omit the extension, so every test here requires it of
//! `F::Runtime`, and `suite!` writes these tests only when asked for
//! `signal_wake`. A spurious wake is allowed, so a test asserts that a waker
//! is not woken only where the contract rules the wake out: before the commit
//! that publishes, after the waker woke and was cleared, and after it was
//! cancelled.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::task::{Wake, Waker};

use ridl_rt::port::{SignalWake, SignalWriter};

use crate::{runtime, Factory, IFACE, ORD};

/// A waker that counts its wakes. Each `Count` stands for a task, and a clone
/// of its waker is the same task.
struct Count(AtomicUsize);

impl Wake for Count {
    fn wake(self: Arc<Self>) {
        self.wake_by_ref();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

fn task() -> (Arc<Count>, Waker) {
    let count = Arc::new(Count(AtomicUsize::new(0)));
    (Arc::clone(&count), Waker::from(count))
}

fn wakes(count: &Count) -> usize {
    count.0.load(Ordering::SeqCst)
}

fn publish<R: SignalWriter>(rt: &mut R, value: u8) {
    rt.set(IFACE, ORD, &[value]).expect("set");
    rt.commit();
}

/// A commit wakes a registered waker once, a staged change that is not
/// committed wakes nothing, and the waker is dropped after it wakes.
pub fn a_commit_wakes_a_publish_waker_once<F: Factory>()
where
    F::Runtime: SignalWake,
{
    let mut rt = runtime::<F>();
    let (count, waker) = task();
    rt.wake_on_publish(IFACE, &waker);
    rt.set(IFACE, ORD, &[1]).expect("set");
    assert_eq!(wakes(&count), 0, "a staged change is not published yet");
    rt.commit();
    assert_eq!(wakes(&count), 1);
    publish(&mut rt, 2);
    assert_eq!(wakes(&count), 1, "the waker was cleared when it woke");
}

/// A waker registered twice, as the same task, is woken once.
pub fn the_same_wakers_second_registration_adds_nothing<F: Factory>()
where
    F::Runtime: SignalWake,
{
    let mut rt = runtime::<F>();
    let (count, waker) = task();
    rt.wake_on_publish(IFACE, &waker);
    rt.wake_on_publish(IFACE, &waker.clone());
    publish(&mut rt, 1);
    assert_eq!(wakes(&count), 1);
}

/// A cancelled waker is not woken, and the cancel leaves another task's waker
/// registered.
pub fn a_cancelled_publish_waker_is_not_woken<F: Factory>()
where
    F::Runtime: SignalWake,
{
    let mut rt = runtime::<F>();
    let (kept, kept_waker) = task();
    let (gone, gone_waker) = task();
    rt.wake_on_publish(IFACE, &kept_waker);
    rt.wake_on_publish(IFACE, &gone_waker);
    rt.cancel_publish_wake(IFACE, &gone_waker);
    rt.cancel_publish_wake(IFACE, &gone_waker);
    publish(&mut rt, 1);
    assert_eq!(wakes(&gone), 0);
    assert_eq!(wakes(&kept), 1);
}

/// One commit wakes every waker registered for the interface, not only the
/// first.
pub fn one_commit_wakes_every_registered_waker<F: Factory>()
where
    F::Runtime: SignalWake,
{
    let mut rt = runtime::<F>();
    let tasks: Vec<_> = (0..3).map(|_| task()).collect();
    for (_, waker) in &tasks {
        rt.wake_on_publish(IFACE, waker);
    }
    publish(&mut rt, 1);
    for (count, _) in &tasks {
        assert_eq!(wakes(count), 1);
    }
}

/// A touch of a signal that has a publication, and an invalidation of it, each
/// wake a registered waker.
pub fn a_touch_and_an_invalidation_wake_a_publish_waker<F: Factory>()
where
    F::Runtime: SignalWake,
{
    let mut rt = runtime::<F>();
    publish(&mut rt, 1);
    let (count, waker) = task();
    rt.wake_on_publish(IFACE, &waker);
    rt.touch(IFACE, ORD).expect("touch");
    rt.commit();
    assert_eq!(wakes(&count), 1, "a touch");
    rt.wake_on_publish(IFACE, &waker);
    rt.invalidate(IFACE, ORD).expect("invalidate");
    rt.commit();
    assert_eq!(wakes(&count), 2, "an invalidation");
}

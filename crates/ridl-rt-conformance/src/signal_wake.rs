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
//! `signal_wake`. A spurious wake is allowed, so no test asserts that a
//! change leaves a waker unwoken except right after its cancellation.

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

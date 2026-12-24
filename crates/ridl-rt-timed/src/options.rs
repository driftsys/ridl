//! The options of the wrapper.

use alloc::vec::Vec;
use core::marker::PhantomData;
use core::time::Duration;

use ridl_rt::contract::{Instance, Interaction, Interface, InterfaceNo, NestedMember, Ordinal};

use crate::plan::Micros;

/// The tunable parameters of the wrapper.
///
/// The options cannot change `min` or `max` of a member: those come only from
/// the member descriptors. A larger margin only makes refreshes earlier, so the
/// margin builders accept any value, and building the plan refuses a result
/// that cannot be met.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimingOptions {
    pub(crate) margin_ratio: f32,
    pub(crate) margin_floor: Micros,
    pub(crate) max_queue: usize,
    pub(crate) drain_limit: Micros,
}

impl Default for TimingOptions {
    /// A margin ratio of 0.10, a margin floor of 10 ms, a queue of 64 events
    /// and a drain limit of 5 s.
    fn default() -> Self {
        TimingOptions {
            margin_ratio: 0.10,
            margin_floor: Micros::from_duration(Duration::from_millis(10)),
            max_queue: 64,
            drain_limit: Micros::from_duration(Duration::from_secs(5)),
        }
    }
}

impl TimingOptions {
    /// Sets the share of `max` that the margin takes at least.
    pub fn margin_ratio(mut self, ratio: f32) -> Self {
        self.margin_ratio = ratio;
        self
    }

    /// Sets the least margin, which is capped at half of `max`. The floor is
    /// also the longest delay of an event's retry after the inner port answered
    /// `Busy`, which is shortened to `min` and is at least 1 ms.
    pub fn margin_floor(mut self, floor: Duration) -> Self {
        self.margin_floor = Micros::from_duration(floor);
        self
    }

    /// Sets the number of events that one queue holds. A value of 0 is
    /// treated as 1, because a queue that holds nothing would refuse every
    /// occurrence that arrives inside a `min` window.
    pub fn max_queue(mut self, max_queue: usize) -> Self {
        self.max_queue = max_queue.max(1);
        self
    }

    /// Sets how long the drain keeps the queue of an event that has no TTL
    /// after the inner port refused an occurrence with `Busy`. The queue that
    /// remains after that time is dropped and counted in the report. An event
    /// with a TTL is bounded by its TTL, not by this limit.
    pub fn drain_limit(mut self, limit: Duration) -> Self {
        self.drain_limit = Micros::from_duration(limit);
        self
    }
}

impl TimingOptions {
    /// The margin of the interface: the ratio and the floor of the options.
    pub(crate) fn margin(&self) -> Margin {
        Margin {
            ratio: self.margin_ratio,
            floor: self.margin_floor,
        }
    }
}

/// The margin of one member: the share of `max` that it takes at least, and
/// the least margin, which is capped at half of `max`.
///
/// It has the meaning of `TimingOptions::margin_ratio` and
/// `TimingOptions::margin_floor` for the one member that it is set for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Margin {
    pub(crate) ratio: f32,
    pub(crate) floor: Micros,
}

impl Margin {
    /// A margin of `ratio` times `max`, and at least `floor`, which is capped
    /// at half of `max`.
    pub fn new(ratio: f32, floor: Duration) -> Self {
        Margin {
            ratio,
            floor: Micros::from_duration(floor),
        }
    }
}

/// The margins of single members of interface `I`, which replace the margin of
/// the [`TimingOptions`] for those members.
///
/// An entry applies to a range signal and to an event. For a signal, and for
/// an event that has a `max`, it sets the margin. For every event it also sets
/// the floor of the delay of a retry after the inner port answered `Busy`. An
/// entry for a strict signal, a command, a query or a fixed member has no
/// effect. A second entry for one member replaces the first.
/// `TimingOptions::max_queue` and `TimingOptions::drain_limit` are not per
/// member.
///
/// `member` sets the margin of a member of the interface itself. `member_in`
/// sets the margin of a member of one instance of a nested member. A member of
/// an instance with no entry uses the margin and the floor of the options; an
/// entry for a member of the interface does not reach the member of an instance
/// that has the same ordinal.
pub struct MemberMargins<I: Interface> {
    entries: Vec<(InterfaceNo, Ordinal, Margin)>,
    interface: PhantomData<fn() -> I>,
}

impl<I: Interface> Default for MemberMargins<I> {
    /// No entry: every member keeps the margin of the options.
    fn default() -> Self {
        MemberMargins {
            entries: Vec::new(),
            interface: PhantomData,
        }
    }
}

impl<I: Interface> Clone for MemberMargins<I> {
    fn clone(&self) -> Self {
        MemberMargins {
            entries: self.entries.clone(),
            interface: PhantomData,
        }
    }
}

impl<I: Interface> core::fmt::Debug for MemberMargins<I> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("MemberMargins")
            .field("entries", &self.entries)
            .finish()
    }
}

impl<I: Interface> MemberMargins<I> {
    /// Sets the margin of the member `M` of the interface.
    pub fn member<M: Interaction<Iface = I>>(self, margin: Margin) -> Self {
        self.set(I::NUMBER, M::MEMBER.ordinal, margin)
    }

    /// Sets the margin of the member `M` of one instance of the nested member
    /// `N` of the interface. The margin applies to that instance only: another
    /// instance of `N`, and the member of the interface that has the same
    /// ordinal, keep their own margin: the margin of their own entry, or the
    /// margin of the options when they have none.
    ///
    /// The same call compiles when the member belongs to the nested interface
    /// and the nested member belongs to `I`:
    ///
    /// ```
    /// # use ridl_rt_timed::{Margin, MemberMargins};
    /// # use ridl_rt::contract::{Instance, Interaction, Interface, NestedMember};
    /// # fn check<I: Interface, N, M>(slot: Instance<N>)
    /// # where N: NestedMember<Outer = I>, M: Interaction<Iface = N::Iface> {
    /// let _ = MemberMargins::<I>::default()
    ///     .member_in::<M, N>(slot, Margin::new(0.5, core::time::Duration::ZERO));
    /// # }
    /// ```
    ///
    /// ```compile_fail,E0271
    /// # use ridl_rt_timed::{Margin, MemberMargins};
    /// # use ridl_rt::contract::{Instance, Interaction, NestedMember};
    /// # fn check<I: ridl_rt::contract::Interface, N, M>(slot: Instance<N>)
    /// # where N: NestedMember<Outer = I>, M: Interaction<Iface = I> {
    /// // `M` is a member of the outer interface, not of the nested one.
    /// let _ = MemberMargins::<I>::default()
    ///     .member_in::<M, N>(slot, Margin::new(0.5, core::time::Duration::ZERO));
    /// # }
    /// ```
    ///
    /// ```compile_fail,E0271
    /// # use ridl_rt_timed::{Margin, MemberMargins};
    /// # use ridl_rt::contract::{Instance, Interaction, Interface, NestedMember};
    /// # fn check<I: Interface, O: Interface, N, M>(slot: Instance<N>)
    /// # where N: NestedMember<Outer = O>, M: Interaction<Iface = N::Iface> {
    /// // `N` is a nested member of another outer interface.
    /// let _ = MemberMargins::<I>::default()
    ///     .member_in::<M, N>(slot, Margin::new(0.5, core::time::Duration::ZERO));
    /// # }
    /// ```
    pub fn member_in<M, N>(self, instance: Instance<N>, margin: Margin) -> Self
    where
        N: NestedMember<Outer = I>,
        M: Interaction<Iface = N::Iface>,
    {
        self.set(instance.number(), M::MEMBER.ordinal, margin)
    }

    fn set(mut self, number: InterfaceNo, ordinal: Ordinal, margin: Margin) -> Self {
        self.entries
            .retain(|(n, o, _)| !(*n == number && *o == ordinal));
        self.entries.push((number, ordinal, margin));
        self
    }

    /// The entries, one per member and interface number.
    #[cfg(test)]
    pub(crate) fn entries(&self) -> &[(InterfaceNo, Ordinal, Margin)] {
        &self.entries
    }

    /// The entries for the members of the interface number `number`.
    #[cfg(any(feature = "std", test))]
    pub(crate) fn entries_of(&self, number: InterfaceNo) -> Vec<(Ordinal, Margin)> {
        self.entries
            .iter()
            .filter(|(n, _, _)| *n == number)
            .map(|(_, o, m)| (*o, *m))
            .collect()
    }
}
